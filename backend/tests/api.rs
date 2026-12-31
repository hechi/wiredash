//! End-to-end API tests against an in-memory database and a mocked Headscale server.

use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, Method, Request, StatusCode},
    routing::{delete, get, post},
    Json, Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;
use wiredash_backend::{app, auth, config::Config, db, headscale::Headscale, state::AppState};

#[derive(Default)]
struct Mock {
    nodes: Vec<Value>,
    policy: Option<Value>,
    key_requests: Vec<Value>,
    deleted: Vec<String>,
    approved: Vec<(String, Value)>,
    renamed: Vec<(String, String)>,
    next_key: u32,
}

type Shared = Arc<Mutex<Mock>>;

async fn spawn_mock() -> (String, Shared) {
    let shared: Shared = Arc::default();
    let router = Router::new()
        .route("/api/v1/health", get(|| async { Json(json!({ "databaseConnectivity": true })) }))
        .route("/version", get(|| async { Json(json!({ "version": "v0.29.9" })) }))
        .route(
            "/api/v1/user",
            get(|| async { Json(json!({ "users": [{ "id": "1", "name": "wiredash" }] })) }),
        )
        .route("/api/v1/node", get(|State(s): State<Shared>| async move {
            Json(json!({ "nodes": s.lock().unwrap().nodes.clone() }))
        }))
        .route("/api/v1/node/:id", delete(|State(s): State<Shared>, Path(id): Path<String>| async move {
            s.lock().unwrap().deleted.push(id);
            Json(json!({}))
        }))
        .route(
            "/api/v1/node/:id/rename/:name",
            post(|State(s): State<Shared>, Path((id, name)): Path<(String, String)>| async move {
                let mut m = s.lock().unwrap();
                m.renamed.push((id.clone(), name.clone()));
                for n in m.nodes.iter_mut().filter(|n| n["id"] == id.as_str()) {
                    n["givenName"] = json!(name);
                }
                Json(json!({}))
            }),
        )
        .route(
            "/api/v1/node/:id/approve_routes",
            post(|State(s): State<Shared>, Path(id): Path<String>, Json(b): Json<Value>| async move {
                let mut m = s.lock().unwrap();
                m.approved.push((id.clone(), b["routes"].clone()));
                for n in m.nodes.iter_mut().filter(|n| n["id"] == id.as_str()) {
                    n["approvedRoutes"] = b["routes"].clone();
                }
                Json(json!({}))
            }),
        )
        .route(
            "/api/v1/preauthkey",
            get(|| async { Json(json!({ "preAuthKeys": [] })) }).post(
                |State(s): State<Shared>, Json(b): Json<Value>| async move {
                    let mut m = s.lock().unwrap();
                    m.next_key += 1;
                    let n = m.next_key;
                    m.key_requests.push(b);
                    Json(json!({ "preAuthKey": {
                        "id": n.to_string(), "key": format!("key-{n}"), "expiration": "2099-01-01T00:00:00Z"
                    }}))
                },
            ),
        )
        .route("/api/v1/preauthkey/expire", post(|| async { Json(json!({})) }))
        .route(
            "/api/v1/policy",
            get(|State(s): State<Shared>| async move {
                let text = s.lock().unwrap().policy.as_ref().map(|p| p.to_string()).unwrap_or_default();
                Json(json!({ "policy": text }))
            })
            .put(|State(s): State<Shared>, Json(b): Json<Value>| async move {
                let text = b["policy"].as_str().unwrap().to_string();
                s.lock().unwrap().policy = Some(serde_json::from_str(&text).unwrap());
                Json(json!({}))
            }),
        )
        .with_state(shared.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    (url, shared)
}

struct Harness {
    router: Router,
    mock: Shared,
    state: AppState,
}

async fn harness() -> Harness {
    let (url, mock) = spawn_mock().await;
    let cfg = Config {
        port: 0,
        database_path: String::new(),
        frontend_dir: "/nonexistent".into(),
        headscale_url: url.clone(),
        headscale_public_url: "https://vpn.example.com".into(),
        headscale_api_key: "test-key".into(),
        headscale_user: "wiredash".into(),
        base_domain: "net.example.com".into(),
        admin_email: Some("admin@example.com".into()),
        admin_password: Some("admin-password-123".into()),
        secure_cookies: false,
    };
    let pool = db::connect_memory().await.unwrap();
    let hs = Headscale::new(&url, "test-key", "wiredash");
    let state = AppState::new(pool, hs, cfg);
    auth::bootstrap_admin(&state).await.unwrap();
    Harness {
        router: app(state.clone()),
        mock,
        state,
    }
}

struct Session<'a> {
    h: &'a Harness,
    cookie: Option<String>,
}

impl<'a> Session<'a> {
    fn anon(h: &'a Harness) -> Self {
        Self { h, cookie: None }
    }

    async fn login(h: &'a Harness, email: &str, password: &str) -> Self {
        let mut s = Self::anon(h);
        let (status, _, headers) = s
            .raw(
                Method::POST,
                "/api/auth/login",
                Some(json!({ "email": email, "password": password })),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "login failed for {email}");
        let set = headers
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        s.cookie = Some(set.split(';').next().unwrap().to_string());
        s
    }

    async fn raw(
        &self,
        method: Method,
        uri: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value, axum::http::HeaderMap) {
        let mut req = Request::builder().method(method).uri(uri);
        if let Some(c) = &self.cookie {
            req = req.header(header::COOKIE, c);
        }
        let req = match body {
            Some(b) => req
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(b.to_string())),
            None => req.body(Body::empty()),
        }
        .unwrap();
        let resp = self.h.router.clone().oneshot(req).await.unwrap();
        let status = resp.status();
        let headers = resp.headers().clone();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let value = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(Value::Null)
        };
        (status, value, headers)
    }

    async fn call(&self, method: Method, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
        let (s, v, _) = self.raw(method, uri, body).await;
        (s, v)
    }
    async fn get(&self, uri: &str) -> (StatusCode, Value) {
        self.call(Method::GET, uri, None).await
    }
    async fn post(&self, uri: &str, body: Value) -> (StatusCode, Value) {
        self.call(Method::POST, uri, Some(body)).await
    }
    async fn patch(&self, uri: &str, body: Value) -> (StatusCode, Value) {
        self.call(Method::PATCH, uri, Some(body)).await
    }
    async fn delete(&self, uri: &str) -> (StatusCode, Value) {
        self.call(Method::DELETE, uri, None).await
    }
}

async fn admin(h: &Harness) -> Session<'_> {
    Session::login(h, "admin@example.com", "admin-password-123").await
}

/// Invites a member through the API and returns a logged-in session plus the user id.
async fn member<'a>(h: &'a Harness, a: &Session<'_>, email: &str) -> (Session<'a>, i64) {
    let (st, v) = a
        .post(
            "/api/users/invite",
            json!({ "email": email, "role": "member" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let id = v["id"].as_i64().unwrap();
    let token = v["invite_token"].as_str().unwrap();
    let anon = Session::anon(h);
    let (st, _) = anon
        .post(
            "/api/auth/accept-invite",
            json!({ "token": token, "password": "member-password-1" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    (Session::login(h, email, "member-password-1").await, id)
}

fn exit_node(id: &str, approved: bool) -> Value {
    let routes = json!(["0.0.0.0/0", "::/0"]);
    json!({
        "id": id, "name": format!("exit-{id}"), "givenName": format!("exit-{id}"),
        "online": true, "ipAddresses": ["100.64.0.9"],
        "availableRoutes": routes, "approvedRoutes": if approved { routes } else { json!([]) },
        "tags": ["tag:exit-node"],
    })
}

#[tokio::test]
async fn requires_authentication() {
    let h = harness().await;
    let anon = Session::anon(&h);
    assert_eq!(anon.get("/api/networks").await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(anon.get("/api/me").await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(anon.get("/api/health").await.0, StatusCode::OK);
}

#[tokio::test]
async fn healthz_is_public_and_reports_headscale() {
    let h = harness().await;
    let (st, body) = Session::anon(&h).get("/healthz").await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(body["ok"], true);
    assert_eq!(body["headscale"], true);
}

#[tokio::test]
async fn login_logout_and_bad_password() {
    let h = harness().await;
    let anon = Session::anon(&h);
    let (st, _) = anon
        .post(
            "/api/auth/login",
            json!({ "email": "admin@example.com", "password": "nope" }),
        )
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    let a = admin(&h).await;
    let (st, me) = a.get("/api/me").await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(me["role"], "admin");

    let (st, _) = a.post("/api/auth/logout", json!({})).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(a.get("/api/me").await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn failed_logins_are_rate_limited() {
    let h = harness().await;
    let anon = Session::anon(&h);
    for _ in 0..10 {
        let (st, _) = anon
            .post(
                "/api/auth/login",
                json!({ "email": "admin@example.com", "password": "wrong" }),
            )
            .await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);
    }
    // Even the right password is refused during the lockout window.
    let (st, _) = anon
        .post(
            "/api/auth/login",
            json!({ "email": "admin@example.com", "password": "admin-password-123" }),
        )
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn admin_creates_network_and_policy_is_pushed() {
    let h = harness().await;
    let a = admin(&h).await;
    let (st, v) = a
        .post("/api/networks", json!({ "name": "tyrell-corp" }))
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["tag"], "tag:tyrell-corp");

    let policy = h.mock.lock().unwrap().policy.clone().unwrap();
    assert_eq!(policy["acls"][0]["src"][0], "tag:tyrell-corp");
    assert_eq!(policy["acls"][0]["dst"][0], "tag:tyrell-corp:*");
    assert_eq!(policy["tagOwners"]["tag:tyrell-corp"][0], "wiredash@");

    assert_eq!(
        a.post("/api/networks", json!({ "name": "tyrell-corp" }))
            .await
            .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        a.post("/api/networks", json!({ "name": "Bad Name" }))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn members_only_see_and_use_assigned_networks() {
    let h = harness().await;
    let a = admin(&h).await;
    let (m, member_id) = member(&h, &a, "roy@nexus.lab").await;
    let (_, net_a) = a
        .post(
            "/api/networks",
            json!({ "name": "alpha", "member_ids": [member_id] }),
        )
        .await;
    let (_, net_b) = a.post("/api/networks", json!({ "name": "beta" })).await;
    let (a_id, b_id) = (net_a["id"].as_i64().unwrap(), net_b["id"].as_i64().unwrap());

    // Members cannot create networks.
    assert_eq!(
        m.post("/api/networks", json!({ "name": "mine" })).await.0,
        StatusCode::FORBIDDEN
    );

    let (_, list) = m.get("/api/networks").await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["name"], "alpha");
    assert_eq!(
        m.get(&format!("/api/networks/{b_id}")).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        m.get(&format!("/api/networks/{a_id}")).await.0,
        StatusCode::OK
    );

    // Clients can only be created in assigned networks.
    let (st, _) = m
        .post(
            "/api/clients",
            json!({ "name": "phone", "network_id": b_id }),
        )
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, c) = m
        .post(
            "/api/clients",
            json!({ "name": "phone", "network_id": a_id }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{c}");
    assert_eq!(c["auth_key"], "key-1");
    assert!(c["command"]
        .as_str()
        .unwrap()
        .contains("--login-server https://vpn.example.com --authkey key-1"));

    // The key is single use, tagged with the network and not reusable.
    let req = h.mock.lock().unwrap().key_requests[0].clone();
    assert_eq!(req["aclTags"], json!(["tag:alpha"]));
    assert_eq!(req["reusable"], false);

    // Members can create as many clients as they like.
    for n in ["laptop", "tablet", "watch"] {
        let (st, _) = m
            .post("/api/clients", json!({ "name": n, "network_id": a_id }))
            .await;
        assert_eq!(st, StatusCode::OK);
    }
    assert_eq!(m.get("/api/clients").await.1.as_array().unwrap().len(), 4);
    // Same name twice in one network is rejected.
    assert_eq!(
        m.post(
            "/api/clients",
            json!({ "name": "phone", "network_id": a_id })
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
}

#[tokio::test]
async fn full_tunnel_is_admin_only_and_needs_an_approved_exit_node() {
    let h = harness().await;
    let a = admin(&h).await;
    let (m, member_id) = member(&h, &a, "roy@nexus.lab").await;
    let (_, net) = a
        .post(
            "/api/networks",
            json!({ "name": "alpha", "member_ids": [member_id] }),
        )
        .await;
    let id = net["id"].as_i64().unwrap();
    let uri = format!("/api/networks/{id}");

    // Off by default.
    assert_eq!(a.get(&uri).await.1["full_tunnel"], false);
    // A member can never change it.
    assert_eq!(
        m.patch(&uri, json!({ "full_tunnel": true, "exit_node": "7" }))
            .await
            .0,
        StatusCode::FORBIDDEN
    );

    // Admin needs an exit node first, and it must be approved.
    assert_eq!(
        a.patch(&uri, json!({ "full_tunnel": true })).await.0,
        StatusCode::BAD_REQUEST
    );
    h.mock.lock().unwrap().nodes.push(exit_node("7", false));
    assert_eq!(
        a.patch(&uri, json!({ "full_tunnel": true, "exit_node": "7" }))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        a.post("/api/exit-nodes/7/approve", json!({})).await.0,
        StatusCode::OK
    );
    assert_eq!(
        m.post("/api/exit-nodes/7/approve", json!({})).await.0,
        StatusCode::FORBIDDEN
    );

    let (st, v) = a
        .patch(&uri, json!({ "full_tunnel": true, "exit_node": "7" }))
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let policy = h.mock.lock().unwrap().policy.clone().unwrap();
    let internet: Vec<_> = policy["acls"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["dst"][0] == "autogroup:internet:*")
        .collect();
    assert_eq!(internet.len(), 1);
    assert_eq!(internet[0]["src"][0], "tag:alpha");

    // Turning it off removes the rule again.
    assert_eq!(
        a.patch(&uri, json!({ "full_tunnel": false })).await.0,
        StatusCode::OK
    );
    let policy = h.mock.lock().unwrap().policy.clone().unwrap();
    assert!(policy["acls"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["dst"][0] != "autogroup:internet:*"));
}

#[tokio::test]
async fn clients_belong_to_their_owner() {
    let h = harness().await;
    let a = admin(&h).await;
    let (m1, id1) = member(&h, &a, "one@example.com").await;
    let (m2, id2) = member(&h, &a, "two@example.com").await;
    let (_, net) = a
        .post(
            "/api/networks",
            json!({ "name": "alpha", "member_ids": [id1, id2] }),
        )
        .await;
    let nid = net["id"].as_i64().unwrap();
    let (_, c) = m1
        .post(
            "/api/clients",
            json!({ "name": "phone", "network_id": nid }),
        )
        .await;
    let cid = c["id"].as_i64().unwrap();

    // Another member cannot revoke it, and does not see it in their list.
    assert_eq!(
        m2.delete(&format!("/api/clients/{cid}")).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(m2.get("/api/clients").await.1.as_array().unwrap().len(), 0);

    // The owner can; an unjoined client expires its key instead of deleting a node.
    assert_eq!(
        m1.delete(&format!("/api/clients/{cid}")).await.0,
        StatusCode::OK
    );
    assert_eq!(m1.get("/api/clients").await.1.as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn joined_client_shows_address_and_revoke_deletes_the_node() {
    let h = harness().await;
    let a = admin(&h).await;
    let (_, net) = a.post("/api/networks", json!({ "name": "alpha" })).await;
    let nid = net["id"].as_i64().unwrap();
    let (_, c) = a
        .post(
            "/api/clients",
            json!({ "name": "laptop", "network_id": nid }),
        )
        .await;
    let cid = c["id"].as_i64().unwrap();
    h.mock.lock().unwrap().nodes.push(json!({
        "id": "42", "name": "laptop", "online": true, "ipAddresses": ["100.64.0.5"],
        "tags": ["tag:alpha"], "preAuthKey": { "id": "1" },
    }));

    let (_, list) = a.get("/api/clients").await;
    assert_eq!(list[0]["address"], "100.64.0.5");
    assert_eq!(list[0]["status"], "online");

    assert_eq!(
        a.delete(&format!("/api/clients/{cid}")).await.0,
        StatusCode::OK
    );
    assert_eq!(h.mock.lock().unwrap().deleted, vec!["42".to_string()]);
}

#[tokio::test]
async fn invite_flow() {
    let h = harness().await;
    let a = admin(&h).await;
    let (st, v) = a
        .post(
            "/api/users/invite",
            json!({ "email": "new@example.com", "role": "member" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let token = v["invite_token"].as_str().unwrap().to_string();
    let anon = Session::anon(&h);

    let (st, info) = anon.get(&format!("/api/auth/invite?token={token}")).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(info["email"], "new@example.com");

    let (st, _) = anon
        .post(
            "/api/auth/accept-invite",
            json!({ "token": token, "password": "short" }),
        )
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = anon
        .post(
            "/api/auth/accept-invite",
            json!({ "token": token, "password": "long-enough-pw" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    // The link works once.
    let (st, _) = anon
        .post(
            "/api/auth/accept-invite",
            json!({ "token": token, "password": "another-long-pw" }),
        )
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    // Invited users cannot log in before accepting, and can afterwards.
    Session::login(&h, "new@example.com", "long-enough-pw").await;

    assert_eq!(
        a.post(
            "/api/users/invite",
            json!({ "email": "new@example.com", "role": "member" })
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        a.post(
            "/api/users/invite",
            json!({ "email": "bad", "role": "member" })
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn admin_pages_reject_members() {
    let h = harness().await;
    let a = admin(&h).await;
    let (m, _) = member(&h, &a, "roy@nexus.lab").await;
    for uri in [
        "/api/users",
        "/api/audit",
        "/api/settings",
        "/api/exit-nodes",
    ] {
        assert_eq!(m.get(uri).await.0, StatusCode::FORBIDDEN, "{uri}");
        assert_eq!(a.get(uri).await.0, StatusCode::OK, "{uri}");
    }
    assert_eq!(
        m.post(
            "/api/users/invite",
            json!({ "email": "x@y.zz", "role": "admin" })
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        m.post("/api/exit-nodes/register", json!({})).await.0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn audit_log_records_changes() {
    let h = harness().await;
    let a = admin(&h).await;
    a.post("/api/networks", json!({ "name": "alpha" })).await;
    let (_, rows) = a.get("/api/audit?kind=networks").await;
    assert_eq!(rows[0]["event"], "NETWORK_CREATED");
    assert_eq!(rows[0]["actor"], "admin@example.com");
    let (_, rows) = a.get("/api/audit?kind=auth").await;
    assert!(rows
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["event"].as_str().unwrap().starts_with("LOGIN")));
    let _ = &h.state;
}

#[tokio::test]
async fn deleting_a_network_removes_nodes_and_policy() {
    let h = harness().await;
    let a = admin(&h).await;
    let (_, net) = a.post("/api/networks", json!({ "name": "alpha" })).await;
    let nid = net["id"].as_i64().unwrap();
    h.mock
        .lock()
        .unwrap()
        .nodes
        .push(json!({ "id": "9", "name": "x", "tags": ["tag:alpha"] }));
    assert_eq!(
        a.delete(&format!("/api/networks/{nid}")).await.0,
        StatusCode::OK
    );
    assert_eq!(h.mock.lock().unwrap().deleted, vec!["9".to_string()]);
    let policy = h.mock.lock().unwrap().policy.clone().unwrap();
    assert!(policy["acls"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn subnets_are_validated_admin_only_and_reach_the_policy() {
    let h = harness().await;
    let a = admin(&h).await;
    let (m, member_id) = member(&h, &a, "roy@nexus.lab").await;
    let (_, alpha) = a
        .post(
            "/api/networks",
            json!({ "name": "alpha", "member_ids": [member_id] }),
        )
        .await;
    let (_, beta) = a.post("/api/networks", json!({ "name": "beta" })).await;
    let (aid, bid) = (alpha["id"].as_i64().unwrap(), beta["id"].as_i64().unwrap());
    let uri = format!("/api/networks/{aid}/subnets");

    assert_eq!(
        m.post(&uri, json!({ "cidr": "192.168.10.0/24" })).await.0,
        StatusCode::FORBIDDEN
    );
    for bad in [
        "8.8.8.0/24",
        "0.0.0.0/0",
        "192.168.10.5/24",
        "nope",
        "100.64.0.0/10",
    ] {
        assert_eq!(
            a.post(&uri, json!({ "cidr": bad })).await.0,
            StatusCode::BAD_REQUEST,
            "{bad}"
        );
    }
    let (st, v) = a.post(&uri, json!({ "cidr": "192.168.10.0/24" })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let sid = v["id"].as_i64().unwrap();

    // The same or an overlapping range cannot be claimed by another network.
    assert_eq!(
        a.post(
            &format!("/api/networks/{bid}/subnets"),
            json!({ "cidr": "192.168.10.0/24" })
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        a.post(
            &format!("/api/networks/{bid}/subnets"),
            json!({ "cidr": "192.168.0.0/16" })
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        a.post(
            &format!("/api/networks/{bid}/subnets"),
            json!({ "cidr": "192.168.20.0/24" })
        )
        .await
        .0,
        StatusCode::OK
    );

    // Only the owning network gets a rule for it.
    let policy = h.mock.lock().unwrap().policy.clone().unwrap();
    let rules: Vec<_> = policy["acls"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["dst"][0] == "192.168.10.0/24:*")
        .collect();
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0]["src"][0], "tag:alpha");

    // Not advertised yet.
    let detail = format!("/api/networks/{aid}");
    let (_, d) = a.get(&detail).await;
    assert_eq!(d["subnets"][0]["route"], "not_advertised");
    assert_eq!(d["config"]["sync"], "in_sync");
    assert!(d["config"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["applied"] == true));
    // Members never see the Headscale config.
    assert!(m.get(&detail).await.1["config"].is_null());

    // Creating a subnet router client: admin only, and only for a subnet of that network.
    let router = json!({ "name": "lab-gw", "network_id": aid, "advertise_subnet_id": sid });
    assert_eq!(
        m.post("/api/clients", router.clone()).await.0,
        StatusCode::FORBIDDEN
    );
    let wrong = json!({ "name": "lab-gw", "network_id": bid, "advertise_subnet_id": sid });
    assert_eq!(
        a.post("/api/clients", wrong).await.0,
        StatusCode::BAD_REQUEST
    );
    let (st, c) = a.post("/api/clients", router).await;
    assert_eq!(st, StatusCode::OK, "{c}");
    assert!(c["command"]
        .as_str()
        .unwrap()
        .contains("--advertise-routes=192.168.10.0/24"));
    assert_eq!(c["advertise_routes"], "192.168.10.0/24");
    // Normal clients accept routes but never advertise them.
    let (_, plain) = m
        .post(
            "/api/clients",
            json!({ "name": "phone", "network_id": aid }),
        )
        .await;
    assert!(plain["command"]
        .as_str()
        .unwrap()
        .contains("--accept-routes"));
    assert!(!plain["command"]
        .as_str()
        .unwrap()
        .contains("--advertise-routes"));

    // The router joins and advertises the route: waiting until an admin approves it.
    h.mock.lock().unwrap().nodes.push(json!({
        "id": "21", "name": "lab-gw", "online": true, "ipAddresses": ["100.64.0.7"],
        "tags": ["tag:alpha"], "availableRoutes": ["192.168.10.0/24"], "approvedRoutes": [],
    }));
    assert_eq!(a.get(&detail).await.1["subnets"][0]["route"], "waiting");
    let approve = format!("{uri}/{sid}/approve");
    assert_eq!(m.post(&approve, json!({})).await.0, StatusCode::FORBIDDEN);
    assert_eq!(a.post(&approve, json!({})).await.0, StatusCode::OK);
    assert_eq!(
        h.mock.lock().unwrap().approved.last().unwrap().1,
        json!(["192.168.10.0/24"])
    );
    let (_, d) = a.get(&detail).await;
    assert_eq!(d["subnets"][0]["route"], "approved");
    assert_eq!(d["subnets"][0]["router"]["name"], "lab-gw");

    // Drift in Headscale is detected, and a re-sync fixes it.
    h.mock.lock().unwrap().policy = Some(json!({ "tagOwners": {}, "acls": [] }));
    assert_eq!(a.get(&detail).await.1["config"]["sync"], "out_of_sync");
    assert_eq!(
        m.post("/api/policy/resync", json!({})).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        a.post("/api/policy/resync", json!({})).await.0,
        StatusCode::OK
    );
    assert_eq!(a.get(&detail).await.1["config"]["sync"], "in_sync");

    // Removing the subnet removes its rule.
    assert_eq!(a.delete(&format!("{uri}/{sid}")).await.0, StatusCode::OK);
    let policy = h.mock.lock().unwrap().policy.clone().unwrap();
    assert!(policy["acls"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["dst"][0] != "192.168.10.0/24:*"));
}

#[tokio::test]
async fn approving_a_subnet_without_a_router_fails() {
    let h = harness().await;
    let a = admin(&h).await;
    let (_, net) = a.post("/api/networks", json!({ "name": "alpha" })).await;
    let nid = net["id"].as_i64().unwrap();
    let (_, s) = a
        .post(
            &format!("/api/networks/{nid}/subnets"),
            json!({ "cidr": "10.50.0.0/16" }),
        )
        .await;
    let sid = s["id"].as_i64().unwrap();
    let (st, _) = a
        .post(
            &format!("/api/networks/{nid}/subnets/{sid}/approve"),
            json!({}),
        )
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn status_reports_versions() {
    let h = harness().await;
    let a = admin(&h).await;
    let (st, v) = a.get("/api/status").await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["wiredash_version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(v["headscale_version"], "v0.29.9");
    assert_eq!(
        Session::anon(&h).get("/api/status").await.0,
        StatusCode::UNAUTHORIZED
    );
}

async fn invite_token(a: &Session<'_>, email: &str) -> (i64, String) {
    let (st, v) = a
        .post(
            "/api/users/invite",
            json!({ "email": email, "role": "member" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    (
        v["id"].as_i64().unwrap(),
        v["invite_token"].as_str().unwrap().to_string(),
    )
}

#[tokio::test]
async fn invites_expire_and_can_be_resent_or_revoked() {
    let h = harness().await;
    let a = admin(&h).await;
    let anon = Session::anon(&h);

    let (id, old) = invite_token(&a, "late@example.com").await;
    let (_, users) = a.get("/api/users").await;
    let row = users
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["id"] == id)
        .unwrap()
        .clone();
    let expires = row["invite_expires_at"].as_i64().unwrap();
    assert!((expires - db::now() - 7 * 24 * 3600).abs() < 5, "7 days");

    // Expired links are refused.
    sqlx::query("UPDATE users SET invite_expires_at = ? WHERE id = ?")
        .bind(db::now() - 1)
        .bind(id)
        .execute(&h.state.db)
        .await
        .unwrap();
    assert_eq!(
        anon.get(&format!("/api/auth/invite?token={old}")).await.0,
        StatusCode::NOT_FOUND
    );
    let accept = json!({ "token": old, "password": "long-enough-pw" });
    assert_eq!(
        anon.post("/api/auth/accept-invite", accept).await.0,
        StatusCode::NOT_FOUND
    );

    // Resending creates a new link and the old one stays dead.
    let uri = format!("/api/users/{id}/resend-invite");
    let (m, _) = member(&h, &a, "roy@nexus.lab").await;
    assert_eq!(m.post(&uri, json!({})).await.0, StatusCode::FORBIDDEN);
    let (st, v) = a.post(&uri, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let new = v["invite_token"].as_str().unwrap();
    assert_ne!(new, old);
    assert_eq!(
        anon.get(&format!("/api/auth/invite?token={old}")).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        anon.get(&format!("/api/auth/invite?token={new}")).await.0,
        StatusCode::OK
    );

    // Accepted users have no invite to resend.
    let (_, roy) = a.get("/api/users").await;
    let roy_id = roy
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["email"] == "roy@nexus.lab")
        .unwrap()["id"]
        .as_i64()
        .unwrap();
    assert_eq!(
        a.post(&format!("/api/users/{roy_id}/resend-invite"), json!({}))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );

    // Revoking an invite deletes the pending user, so the link stops working.
    let (pid, ptoken) = invite_token(&a, "never@example.com").await;
    assert_eq!(
        a.delete(&format!("/api/users/{pid}")).await.0,
        StatusCode::OK
    );
    assert_eq!(
        anon.get(&format!("/api/auth/invite?token={ptoken}"))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn change_password_keeps_this_session_and_ends_others() {
    let h = harness().await;
    let a1 = admin(&h).await;
    let a2 = admin(&h).await;
    let uri = "/api/me/password";
    assert_eq!(
        Session::anon(&h)
            .post(uri, json!({ "current": "x", "new": "y" }))
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    let wrong = json!({ "current": "nope", "new": "brand-new-password" });
    assert_eq!(a1.post(uri, wrong).await.0, StatusCode::BAD_REQUEST);
    let short = json!({ "current": "admin-password-123", "new": "short" });
    assert_eq!(a1.post(uri, short).await.0, StatusCode::BAD_REQUEST);
    let ok = json!({ "current": "admin-password-123", "new": "brand-new-password" });
    assert_eq!(a1.post(uri, ok).await.0, StatusCode::OK);

    assert_eq!(
        a1.get("/api/me").await.0,
        StatusCode::OK,
        "current session stays"
    );
    assert_eq!(
        a2.get("/api/me").await.0,
        StatusCode::UNAUTHORIZED,
        "other session ends"
    );
    let anon = Session::anon(&h);
    let old = json!({ "email": "admin@example.com", "password": "admin-password-123" });
    assert_eq!(
        anon.post("/api/auth/login", old).await.0,
        StatusCode::UNAUTHORIZED
    );
    Session::login(&h, "admin@example.com", "brand-new-password").await;
}

#[tokio::test]
async fn admin_password_reset_link_works_once() {
    let h = harness().await;
    let a = admin(&h).await;
    let (m, mid) = member(&h, &a, "roy@nexus.lab").await;
    let uri = format!("/api/users/{mid}/reset-password");

    assert_eq!(m.post(&uri, json!({})).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        a.post("/api/users/1/reset-password", json!({})).await.0,
        StatusCode::BAD_REQUEST,
        "not for yourself"
    );
    let (pending, _) = invite_token(&a, "pending@example.com").await;
    assert_eq!(
        a.post(&format!("/api/users/{pending}/reset-password"), json!({}))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );

    let (st, v) = a.post(&uri, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let token = v["reset_token"].as_str().unwrap().to_string();
    assert!(
        (v["expires_at"].as_i64().unwrap() - db::now() - 24 * 3600).abs() < 5,
        "24 hours"
    );
    assert_eq!(
        m.get("/api/me").await.0,
        StatusCode::UNAUTHORIZED,
        "member is signed out"
    );

    let anon = Session::anon(&h);
    let (st, info) = anon.get(&format!("/api/auth/reset?token={token}")).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(info["email"], "roy@nexus.lab");
    assert_eq!(
        anon.post(
            "/api/auth/reset",
            json!({ "token": token, "password": "short" })
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        anon.post(
            "/api/auth/reset",
            json!({ "token": token, "password": "a-new-password-1" })
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        anon.post(
            "/api/auth/reset",
            json!({ "token": token, "password": "another-pass-12" })
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    Session::login(&h, "roy@nexus.lab", "a-new-password-1").await;

    // A second reset replaces the first link; expired links are refused.
    let (_, v1) = a.post(&uri, json!({})).await;
    let (_, v2) = a.post(&uri, json!({})).await;
    let (t1, t2) = (
        v1["reset_token"].as_str().unwrap(),
        v2["reset_token"].as_str().unwrap(),
    );
    assert_eq!(
        anon.get(&format!("/api/auth/reset?token={t1}")).await.0,
        StatusCode::NOT_FOUND
    );
    sqlx::query("UPDATE password_resets SET expires_at = ?")
        .bind(db::now() - 1)
        .execute(&h.state.db)
        .await
        .unwrap();
    assert_eq!(
        anon.get(&format!("/api/auth/reset?token={t2}")).await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn login_failures_are_stored_in_the_database() {
    let h = harness().await;
    let anon = Session::anon(&h);
    for _ in 0..3 {
        anon.post(
            "/api/auth/login",
            json!({ "email": "admin@example.com", "password": "bad" }),
        )
        .await;
    }
    let count: i64 =
        sqlx::query_scalar("SELECT count FROM login_failures WHERE email = 'admin@example.com'")
            .fetch_one(&h.state.db)
            .await
            .unwrap();
    assert_eq!(count, 3);
    // A successful login clears the counter.
    Session::login(&h, "admin@example.com", "admin-password-123").await;
    let left: Option<i64> =
        sqlx::query_scalar("SELECT count FROM login_failures WHERE email = 'admin@example.com'")
            .fetch_optional(&h.state.db)
            .await
            .unwrap();
    assert!(left.is_none());
}

#[tokio::test]
async fn client_detail_and_rename() {
    let h = harness().await;
    let a = admin(&h).await;
    let (m1, id1) = member(&h, &a, "one@example.com").await;
    let (m2, id2) = member(&h, &a, "two@example.com").await;
    let (_, net) = a
        .post(
            "/api/networks",
            json!({ "name": "alpha", "member_ids": [id1, id2] }),
        )
        .await;
    let nid = net["id"].as_i64().unwrap();
    let (_, c) = m1
        .post(
            "/api/clients",
            json!({ "name": "laptop", "network_id": nid }),
        )
        .await;
    let cid = c["id"].as_i64().unwrap();
    m1.post(
        "/api/clients",
        json!({ "name": "phone", "network_id": nid }),
    )
    .await;
    let uri = format!("/api/clients/{cid}");

    // Before the device joins.
    let (st, d) = m1.get(&uri).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(d["status"], "pending");
    assert!(d["ipv4"].is_null() && d["magic_dns"].is_null());

    // Rename before joining only changes Wiredash.
    assert_eq!(
        m1.patch(&uri, json!({ "name": "work-laptop" })).await.0,
        StatusCode::OK
    );
    assert!(h.mock.lock().unwrap().renamed.is_empty());

    h.mock.lock().unwrap().nodes.push(json!({
        "id": "33", "name": "work-laptop", "givenName": "work-laptop", "online": true,
        "ipAddresses": ["100.64.0.5", "fd7a:115c:a1e0::5"], "tags": ["tag:alpha"],
        "preAuthKey": { "id": "1" }, "expiry": "0001-01-01T00:00:00Z",
        "createdAt": "2025-06-14T14:05:00Z", "lastSeen": "2025-06-14T14:06:00Z",
    }));
    let (_, d) = m1.get(&uri).await;
    assert_eq!(d["name"], "work-laptop");
    assert_eq!(d["ipv4"], "100.64.0.5");
    assert_eq!(d["ipv6"], "fd7a:115c:a1e0::5");
    assert_eq!(d["magic_dns"], "work-laptop.net.example.com");
    assert!(d["key_expiry"].is_null(), "never expires");
    assert_eq!(d["joined_at"], "2025-06-14T14:05:00Z");
    assert_eq!(d["owner"], "one");

    // Rename after joining also renames the Headscale node.
    assert_eq!(
        m1.patch(&uri, json!({ "name": "roy-laptop" })).await.0,
        StatusCode::OK
    );
    assert_eq!(
        h.mock.lock().unwrap().renamed,
        vec![("33".to_string(), "roy-laptop".to_string())]
    );
    assert_eq!(
        m1.get(&uri).await.1["magic_dns"],
        "roy-laptop.net.example.com"
    );

    // Validation and conflicts.
    for bad in ["Roy Laptop", "roy.laptop", "-x", ""] {
        assert_eq!(
            m1.patch(&uri, json!({ "name": bad })).await.0,
            StatusCode::BAD_REQUEST,
            "{bad}"
        );
    }
    assert_eq!(
        m1.patch(&uri, json!({ "name": "phone" })).await.0,
        StatusCode::CONFLICT
    );

    // Other members cannot see or rename it; admins can.
    assert_eq!(m2.get(&uri).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        m2.patch(&uri, json!({ "name": "stolen" })).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(a.get(&uri).await.0, StatusCode::OK);
    assert_eq!(
        a.patch(&uri, json!({ "name": "admin-named" })).await.0,
        StatusCode::OK
    );
}
