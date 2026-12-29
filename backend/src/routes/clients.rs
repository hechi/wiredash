use super::common::{can_access_network, node_status, not_found_network, valid_client_name};
use crate::{
    auth::AuthUser,
    db,
    error::{AppError, AppResult},
    headscale::{rfc3339, Node},
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const NAME_RULE: &str = "client name may use lowercase letters, digits and dashes (max 63), and must start and end with a letter or digit";

#[derive(Serialize)]
pub struct ClientOut {
    id: i64,
    name: String,
    network: String,
    network_id: i64,
    full_tunnel: bool,
    owner: String,
    address: Option<String>,
    status: &'static str,
    last_seen: Option<String>,
}

#[derive(Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    all: bool,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    name: String,
    preauth_key_id: String,
    network: String,
    network_id: i64,
    full_tunnel: i64,
    owner: String,
}

pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<ClientOut>>> {
    let all = q.all && user.is_admin();
    let sql = format!(
        "SELECT c.id, c.name, c.preauth_key_id, n.name AS network, n.id AS network_id, n.full_tunnel, u.name AS owner \
         FROM clients c JOIN networks n ON n.id = c.network_id JOIN users u ON u.id = c.owner_id \
         {} ORDER BY c.id",
        if all { "" } else { "WHERE c.owner_id = ?" }
    );
    let mut query = sqlx::query_as::<_, Row>(&sql);
    if !all {
        query = query.bind(user.id);
    }
    let rows = query.fetch_all(&state.db).await?;
    let nodes = state.hs.list_nodes().await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| {
                let node = find_node(&nodes, &r.preauth_key_id);
                ClientOut {
                    id: r.id,
                    name: r.name,
                    network: r.network,
                    network_id: r.network_id,
                    full_tunnel: r.full_tunnel != 0,
                    owner: r.owner,
                    address: node.and_then(|n| n.ip_addresses.first().cloned()),
                    status: node_status(node),
                    last_seen: node.and_then(|n| n.last_seen.clone()),
                }
            })
            .collect(),
    ))
}

pub fn find_node<'a>(nodes: &'a [Node], key_id: &str) -> Option<&'a Node> {
    nodes
        .iter()
        .find(|n| n.pre_auth_key.as_ref().is_some_and(|k| k.id == key_id))
}

#[derive(Deserialize)]
pub struct CreateClient {
    name: String,
    network_id: i64,
    /// Admin only: the client becomes the subnet router for this subnet of the network.
    advertise_subnet_id: Option<i64>,
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<CreateClient>,
) -> AppResult<Json<Value>> {
    let name = body.name.trim().to_string();
    if !valid_client_name(&name) {
        return Err(AppError::BadRequest(NAME_RULE.into()));
    }
    if !can_access_network(&state, &user, body.network_id).await? {
        return Err(not_found_network());
    }
    let (net_name, tag): (String, String) =
        sqlx::query_as("SELECT name, tag FROM networks WHERE id = ?")
            .bind(body.network_id)
            .fetch_optional(&state.db)
            .await?
            .ok_or_else(not_found_network)?;
    let advertise: Option<String> = match body.advertise_subnet_id {
        None => None,
        Some(sid) => {
            user.require_admin()?;
            let cidr: Option<String> = sqlx::query_scalar(
                "SELECT cidr FROM network_subnets WHERE id = ? AND network_id = ?",
            )
            .bind(sid)
            .bind(body.network_id)
            .fetch_optional(&state.db)
            .await?;
            Some(cidr.ok_or(AppError::BadRequest(
                "that subnet does not belong to this network".into(),
            ))?)
        }
    };
    let exists: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM clients WHERE owner_id = ? AND network_id = ? AND name = ?",
    )
    .bind(user.id)
    .bind(body.network_id)
    .bind(&name)
    .fetch_optional(&state.db)
    .await?;
    if exists.is_some() {
        return Err(AppError::Conflict(
            "you already have a client with this name in this network".into(),
        ));
    }
    let ttl = state.preauth_expiry_secs().await;
    let key = state
        .hs
        .create_preauth_key(std::slice::from_ref(&tag), ttl)
        .await?;
    let res = sqlx::query(
        "INSERT INTO clients (name, network_id, owner_id, preauth_key_id, created_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(&name)
    .bind(body.network_id)
    .bind(user.id)
    .bind(&key.id)
    .bind(db::now())
    .execute(&state.db)
    .await?;
    db::audit(
        &state.db,
        &user.email,
        "CLIENT_CREATED",
        &format!("{name} in {net_name}"),
    )
    .await;
    let mut command = format!(
        "tailscale up --login-server {} --authkey {} --hostname {} --accept-routes",
        state.cfg.headscale_public_url, key.key, name
    );
    if let Some(cidr) = &advertise {
        command.push_str(&format!(" --advertise-routes={cidr}"));
    }
    Ok(Json(json!({
        "id": res.last_insert_rowid(),
        "name": name,
        "network": net_name,
        "tag": tag,
        "auth_key": key.key,
        "login_server": state.cfg.headscale_public_url,
        "command": command,
        "advertise_routes": advertise,
        "expires_at": key.expiration.unwrap_or_else(|| rfc3339(db::now() + ttl)),
    })))
}

pub async fn remove(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<Value>> {
    let row: Option<(String, String, i64, String)> = sqlx::query_as(
        "SELECT c.name, c.preauth_key_id, c.owner_id, n.name FROM clients c \
         JOIN networks n ON n.id = c.network_id WHERE c.id = ?",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?;
    let (name, key_id, owner_id, net) = row.ok_or(AppError::NotFound("client not found"))?;
    if owner_id != user.id && !user.is_admin() {
        return Err(AppError::NotFound("client not found"));
    }
    let nodes = state.hs.list_nodes().await?;
    if let Some(node) = find_node(&nodes, &key_id) {
        state.hs.delete_node(&node.id).await?;
    } else {
        // Not joined yet: make sure the one-time key cannot be used any more.
        let _ = state.hs.expire_preauth_key(&key_id).await;
    }
    sqlx::query("DELETE FROM clients WHERE id = ?")
        .bind(id)
        .execute(&state.db)
        .await?;
    db::audit(
        &state.db,
        &user.email,
        "CLIENT_REVOKED",
        &format!("{name} in {net}"),
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

/// Headscale reports `0001-01-01T00:00:00Z` or nothing when a key never expires.
fn real_time(value: Option<&String>) -> Option<String> {
    value
        .filter(|v| !v.is_empty() && !v.starts_with("0001-"))
        .cloned()
}

#[derive(sqlx::FromRow)]
struct OwnedClient {
    name: String,
    preauth_key_id: String,
    owner_id: i64,
    owner: String,
    network: String,
    network_id: i64,
    tag: String,
    created_at: i64,
}

/// The client, if the user owns it or is an admin. Everyone else gets 404.
async fn owned_client(state: &AppState, user: &AuthUser, id: i64) -> AppResult<OwnedClient> {
    let row: Option<OwnedClient> = sqlx::query_as(
        "SELECT c.name, c.preauth_key_id, c.owner_id, u.name AS owner, n.name AS network, n.id AS network_id, \
         n.tag, c.created_at FROM clients c JOIN networks n ON n.id = c.network_id \
         JOIN users u ON u.id = c.owner_id WHERE c.id = ?",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?;
    match row {
        Some(r) if r.owner_id == user.id || user.is_admin() => Ok(r),
        _ => Err(AppError::NotFound("client not found")),
    }
}

pub async fn detail(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<Value>> {
    let OwnedClient {
        name,
        preauth_key_id: key_id,
        owner,
        network,
        network_id,
        tag,
        created_at,
        ..
    } = owned_client(&state, &user, id).await?;
    let nodes = state.hs.list_nodes().await?;
    let node = find_node(&nodes, &key_id);
    let ipv4 = node.and_then(|n| n.ip_addresses.iter().find(|a| !a.contains(':')).cloned());
    let ipv6 = node.and_then(|n| n.ip_addresses.iter().find(|a| a.contains(':')).cloned());
    Ok(Json(json!({
        "id": id,
        "name": name,
        "owner": owner,
        "network": network,
        "network_id": network_id,
        "tag": tag,
        "status": node_status(node),
        "ipv4": ipv4,
        "ipv6": ipv6,
        "magic_dns": node.map(|n| format!("{}.{}", n.display_name(), state.cfg.base_domain)),
        "last_seen": node.and_then(|n| real_time(n.last_seen.as_ref())),
        "key_expiry": node.and_then(|n| real_time(n.expiry.as_ref())),
        "joined_at": node.and_then(|n| real_time(n.created_at.as_ref())),
        "created_at": created_at,
    })))
}

#[derive(Deserialize)]
pub struct Rename {
    name: String,
}

/// Renames the client in Wiredash and, once it has joined, in Headscale (its MagicDNS name).
pub async fn rename(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Json(body): Json<Rename>,
) -> AppResult<Json<Value>> {
    let new_name = body.name.trim().to_string();
    if !valid_client_name(&new_name) {
        return Err(AppError::BadRequest(NAME_RULE.into()));
    }
    let OwnedClient {
        name: old_name,
        preauth_key_id: key_id,
        owner_id,
        network,
        network_id,
        ..
    } = owned_client(&state, &user, id).await?;
    if new_name == old_name {
        return Ok(Json(json!({ "ok": true, "name": new_name })));
    }
    let taken: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM clients WHERE owner_id = ? AND network_id = ? AND name = ? AND id != ?",
    )
    .bind(owner_id)
    .bind(network_id)
    .bind(&new_name)
    .bind(id)
    .fetch_optional(&state.db)
    .await?;
    if taken.is_some() {
        return Err(AppError::Conflict(
            "a client with this name already exists in this network".into(),
        ));
    }
    let nodes = state.hs.list_nodes().await?;
    if let Some(node) = find_node(&nodes, &key_id) {
        state.hs.rename_node(&node.id, &new_name).await?;
    }
    sqlx::query("UPDATE clients SET name = ? WHERE id = ?")
        .bind(&new_name)
        .bind(id)
        .execute(&state.db)
        .await?;
    db::audit(
        &state.db,
        &user.email,
        "CLIENT_RENAMED",
        &format!("{old_name} to {new_name} in {network}"),
    )
    .await;
    Ok(Json(json!({ "ok": true, "name": new_name })))
}
