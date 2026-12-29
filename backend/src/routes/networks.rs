use super::common::{can_access_network, node_status, not_found_network, valid_network_name};
use crate::{
    auth::AuthUser,
    db,
    error::{AppError, AppResult},
    headscale::Node,
    policy,
    state::AppState,
};
use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(sqlx::FromRow)]
struct NetworkRow {
    id: i64,
    name: String,
    tag: String,
    full_tunnel: i64,
    exit_node: Option<String>,
    created_at: i64,
    created_by_name: Option<String>,
}

const SELECT: &str = "SELECT n.id, n.name, n.tag, n.full_tunnel, n.exit_node, n.created_at, \
     (SELECT name FROM users WHERE id = n.created_by) AS created_by_name FROM networks n";

#[derive(Serialize)]
pub struct NetworkSummary {
    id: i64,
    name: String,
    tag: String,
    full_tunnel: bool,
    exit_node: Option<String>,
    clients: usize,
    online: usize,
    /// `ok` or `exit_node_down` when full tunnel needs an exit node that is offline.
    health: &'static str,
}

fn tagged<'a>(nodes: &'a [Node], tag: &'a str) -> impl Iterator<Item = &'a Node> {
    nodes
        .iter()
        .filter(move |n| n.tags.iter().any(|t| t == tag))
}

fn health(row: &NetworkRow, nodes: &[Node]) -> &'static str {
    if row.full_tunnel != 0 {
        if let Some(exit) = &row.exit_node {
            if !nodes.iter().any(|n| &n.id == exit && n.online) {
                return "exit_node_down";
            }
        }
    }
    "ok"
}

pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<Vec<NetworkSummary>>> {
    let sql = if user.is_admin() {
        format!("{SELECT} ORDER BY n.id")
    } else {
        format!("{SELECT} JOIN network_members m ON m.network_id = n.id WHERE m.user_id = ? ORDER BY n.id")
    };
    let mut q = sqlx::query_as::<_, NetworkRow>(&sql);
    if !user.is_admin() {
        q = q.bind(user.id);
    }
    let rows = q.fetch_all(&state.db).await?;
    let nodes = state.hs.list_nodes().await?;
    Ok(Json(
        rows.iter()
            .map(|r| {
                let members: Vec<&Node> = tagged(&nodes, &r.tag).collect();
                NetworkSummary {
                    id: r.id,
                    name: r.name.clone(),
                    tag: r.tag.clone(),
                    full_tunnel: r.full_tunnel != 0,
                    exit_node: r.exit_node.clone(),
                    clients: members.len(),
                    online: members.iter().filter(|n| n.online).count(),
                    health: health(r, &nodes),
                }
            })
            .collect(),
    ))
}

#[derive(Serialize)]
struct MemberOut {
    id: i64,
    name: String,
    email: String,
}

#[derive(Serialize)]
struct ClientOut {
    id: i64,
    name: String,
    owner: String,
    address: Option<String>,
    status: &'static str,
}

#[derive(Serialize)]
struct SubnetOut {
    id: i64,
    cidr: String,
    router: Option<RouterOut>,
    /// `approved`, `waiting` (advertised but not approved) or `not_advertised`.
    route: &'static str,
    access: String,
}

#[derive(Serialize)]
struct RouterOut {
    node_id: String,
    name: String,
    address: Option<String>,
}

async fn subnets_of(
    state: &AppState,
    network_id: i64,
    tag: &str,
    nodes: &[Node],
) -> AppResult<Vec<SubnetOut>> {
    let rows: Vec<(i64, String)> =
        sqlx::query_as("SELECT id, cidr FROM network_subnets WHERE network_id = ? ORDER BY id")
            .bind(network_id)
            .fetch_all(&state.db)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(id, cidr)| {
            let router = tagged(nodes, tag).find(|n| n.available_routes.contains(&cidr));
            let route = match router {
                None => "not_advertised",
                Some(n) if n.approved_routes.contains(&cidr) => "approved",
                Some(_) => "waiting",
            };
            SubnetOut {
                id,
                access: format!("{tag} \u{2192} {cidr}:*"),
                router: router.map(|n| RouterOut {
                    node_id: n.id.clone(),
                    name: n.display_name().to_string(),
                    address: n.ip_addresses.first().cloned(),
                }),
                route,
                cidr,
            }
        })
        .collect())
}

/// The rules Wiredash wants for this network, and whether Headscale already has them.
async fn config_of(state: &AppState, row: &NetworkRow, subnets: &[SubnetOut]) -> Value {
    let desired = policy::build(
        &format!("{}@", state.hs.user_name()),
        &[policy::NetworkPolicy {
            tag: row.tag.clone(),
            full_tunnel: row.full_tunnel != 0,
            subnets: subnets.iter().map(|s| s.cidr.clone()).collect(),
        }],
    );
    let wanted: Vec<(String, String)> = pairs(&desired, &row.tag);
    let actual: Option<Vec<(String, String)>> = match state.hs.get_policy().await {
        Ok(text) => serde_json::from_str::<Value>(&text)
            .ok()
            .map(|v| pairs(&v, &row.tag)),
        Err(_) => None,
    };
    let rules: Vec<Value> = wanted
        .iter()
        .map(|(from, to)| {
            let kind = if to.starts_with("autogroup:internet") {
                "internet"
            } else if to.contains('/') {
                "subnet"
            } else {
                "peers"
            };
            json!({
                "kind": kind,
                "from": from,
                "to": to,
                "applied": actual.as_ref().is_some_and(|a| a.contains(&(from.clone(), to.clone()))),
            })
        })
        .collect();
    let sync = match &actual {
        None => "unknown",
        Some(a) if a.len() == wanted.len() && wanted.iter().all(|w| a.contains(w)) => "in_sync",
        Some(_) => "out_of_sync",
    };
    json!({ "sync": sync, "rules": rules })
}

/// All (source, destination) rules of a policy whose source is the given tag.
fn pairs(policy: &Value, tag: &str) -> Vec<(String, String)> {
    policy["acls"]
        .as_array()
        .map(|acls| {
            acls.iter()
                .filter(|r| {
                    r["src"]
                        .as_array()
                        .is_some_and(|s| s.iter().any(|x| x == tag))
                })
                .flat_map(|r| {
                    r["dst"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|d| d.as_str().map(|d| (tag.to_string(), d.to_string())))
                })
                .collect()
        })
        .unwrap_or_default()
}

pub async fn detail(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<Value>> {
    if !can_access_network(&state, &user, id).await? {
        return Err(not_found_network());
    }
    let row = sqlx::query_as::<_, NetworkRow>(&format!("{SELECT} WHERE n.id = ?"))
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(not_found_network)?;
    let nodes = state.hs.list_nodes().await?;
    let clients: Vec<(i64, String, String, String)> = sqlx::query_as(
        "SELECT c.id, c.name, c.preauth_key_id, u.name FROM clients c JOIN users u ON u.id = c.owner_id \
         WHERE c.network_id = ? ORDER BY c.id",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    let clients: Vec<ClientOut> = clients
        .into_iter()
        .map(|(cid, name, key, owner)| {
            let node = nodes
                .iter()
                .find(|n| n.pre_auth_key.as_ref().is_some_and(|k| k.id == key));
            ClientOut {
                id: cid,
                name,
                owner,
                address: node.and_then(|n| n.ip_addresses.first().cloned()),
                status: node_status(node),
            }
        })
        .collect();
    let members: Vec<MemberOut> = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT u.id, u.name, u.email FROM network_members m JOIN users u ON u.id = m.user_id WHERE m.network_id = ?",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?
    .into_iter()
    .map(|(id, name, email)| MemberOut { id, name, email })
    .collect();
    let subnets = subnets_of(&state, id, &row.tag, &nodes).await?;
    let config = if user.is_admin() {
        config_of(&state, &row, &subnets).await
    } else {
        Value::Null
    };
    Ok(Json(json!({
        "subnets": subnets,
        "config": config,
        "id": row.id,
        "name": row.name,
        "tag": row.tag,
        "full_tunnel": row.full_tunnel != 0,
        "exit_node": row.exit_node,
        "exit_node_name": row.exit_node.as_ref().and_then(|id| {
            nodes.iter().find(|n| &n.id == id).map(|n| n.display_name().to_string())
        }),
        "health": health(&row, &nodes),
        "created_at": row.created_at,
        "created_by": row.created_by_name,
        "magic_dns": format!("{}.{}", row.name, state.cfg.base_domain),
        "members": if user.is_admin() { json!(members) } else { json!([]) },
        "clients": clients,
    })))
}

#[derive(Deserialize)]
pub struct CreateNetwork {
    name: String,
    #[serde(default)]
    member_ids: Vec<i64>,
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<CreateNetwork>,
) -> AppResult<Json<Value>> {
    user.require_admin()?;
    let name = body.name.trim().to_lowercase();
    if !valid_network_name(&name) {
        return Err(AppError::BadRequest(
            "name must be 2-31 characters: lowercase letters, digits and dashes".into(),
        ));
    }
    let mut tx = state.db.begin().await?;
    let res =
        sqlx::query("INSERT INTO networks (name, tag, created_by, created_at) VALUES (?, ?, ?, ?)")
            .bind(&name)
            .bind(format!("tag:{name}"))
            .bind(user.id)
            .bind(db::now())
            .execute(&mut *tx)
            .await
            .map_err(|e| match AppError::from(e) {
                AppError::Conflict(_) => {
                    AppError::Conflict("a network with this name already exists".into())
                }
                other => other,
            })?;
    let id = res.last_insert_rowid();
    for uid in &body.member_ids {
        sqlx::query("INSERT OR IGNORE INTO network_members (network_id, user_id) SELECT ?, id FROM users WHERE id = ?")
            .bind(id)
            .bind(uid)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    if let Err(e) = state.sync_policy().await {
        // Keep the database consistent with Headscale: undo the network.
        sqlx::query("DELETE FROM networks WHERE id = ?")
            .bind(id)
            .execute(&state.db)
            .await?;
        return Err(e);
    }
    db::audit(
        &state.db,
        &user.email,
        "NETWORK_CREATED",
        &format!("{name} (tag:{name})"),
    )
    .await;
    Ok(Json(
        json!({ "id": id, "name": name, "tag": format!("tag:{name}") }),
    ))
}

#[derive(Deserialize)]
pub struct UpdateNetwork {
    full_tunnel: Option<bool>,
    /// Headscale node id of the exit node; `Some(None)` is not expressible, use full_tunnel=false instead.
    exit_node: Option<String>,
    member_ids: Option<Vec<i64>>,
}

pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Json(body): Json<UpdateNetwork>,
) -> AppResult<Json<Value>> {
    user.require_admin()?;
    let row = sqlx::query_as::<_, NetworkRow>(&format!("{SELECT} WHERE n.id = ?"))
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(not_found_network)?;

    if let Some(exit) = &body.exit_node {
        let nodes = state.hs.list_nodes().await?;
        let ok = nodes
            .iter()
            .any(|n| &n.id == exit && n.advertises_exit() && n.exit_approved());
        if !ok {
            return Err(AppError::BadRequest(
                "exit node must be approved first".into(),
            ));
        }
        sqlx::query("UPDATE networks SET exit_node = ? WHERE id = ?")
            .bind(exit)
            .bind(id)
            .execute(&state.db)
            .await?;
    }
    if let Some(full) = body.full_tunnel {
        if full {
            let exit_node = body.exit_node.clone().or(row.exit_node.clone());
            if exit_node.is_none() {
                return Err(AppError::BadRequest(
                    "choose an approved exit node before enabling full tunnel".into(),
                ));
            }
        }
        sqlx::query("UPDATE networks SET full_tunnel = ? WHERE id = ?")
            .bind(full as i64)
            .bind(id)
            .execute(&state.db)
            .await?;
        state.sync_policy().await?;
        let event = if full {
            "FULL_TUNNEL_ON"
        } else {
            "FULL_TUNNEL_OFF"
        };
        db::audit(&state.db, &user.email, event, &row.name).await;
    }
    if let Some(members) = body.member_ids {
        let mut tx = state.db.begin().await?;
        sqlx::query("DELETE FROM network_members WHERE network_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        for uid in members {
            sqlx::query("INSERT OR IGNORE INTO network_members (network_id, user_id) SELECT ?, id FROM users WHERE id = ?")
                .bind(id)
                .bind(uid)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        db::audit(&state.db, &user.email, "NETWORK_MEMBERS_CHANGED", &row.name).await;
    }
    Ok(Json(json!({ "ok": true })))
}

pub async fn remove(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<Value>> {
    user.require_admin()?;
    let row = sqlx::query_as::<_, NetworkRow>(&format!("{SELECT} WHERE n.id = ?"))
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(not_found_network)?;
    let nodes = state.hs.list_nodes().await?;
    for node in tagged(&nodes, &row.tag) {
        state.hs.delete_node(&node.id).await?;
    }
    let keys: Vec<String> =
        sqlx::query_scalar("SELECT preauth_key_id FROM clients WHERE network_id = ?")
            .bind(id)
            .fetch_all(&state.db)
            .await?;
    for key in keys {
        let _ = state.hs.expire_preauth_key(&key).await;
    }
    sqlx::query("DELETE FROM networks WHERE id = ?")
        .bind(id)
        .execute(&state.db)
        .await?;
    state.sync_policy().await?;
    db::audit(&state.db, &user.email, "NETWORK_DELETED", &row.name).await;
    Ok(Json(json!({ "ok": true })))
}
