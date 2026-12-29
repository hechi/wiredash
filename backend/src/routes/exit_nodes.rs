use crate::{
    auth::AuthUser,
    db,
    error::{AppError, AppResult},
    headscale::{rfc3339, Node},
    policy::EXIT_TAG,
    state::AppState,
};
use axum::{
    extract::{Path, State},
    Json,
};
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Serialize)]
pub struct ExitNodeOut {
    id: String,
    name: String,
    address: Option<String>,
    approved: bool,
    online: bool,
    last_seen: Option<String>,
    routes: Vec<String>,
    networks: Vec<String>,
    status: &'static str,
}

fn is_exit(n: &Node) -> bool {
    n.advertises_exit() || n.tags.iter().any(|t| t == EXIT_TAG)
}

pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<Vec<ExitNodeOut>>> {
    user.require_admin()?;
    let nodes = state.hs.list_nodes().await?;
    let uses: Vec<(String, String)> = sqlx::query_as(
        "SELECT exit_node, name FROM networks WHERE exit_node IS NOT NULL AND full_tunnel = 1",
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        nodes
            .iter()
            .filter(|n| is_exit(n))
            .map(|n| ExitNodeOut {
                id: n.id.clone(),
                name: n.display_name().to_string(),
                address: n.ip_addresses.first().cloned(),
                approved: n.exit_approved(),
                online: n.online,
                last_seen: n.last_seen.clone(),
                routes: n.available_routes.clone(),
                networks: uses
                    .iter()
                    .filter(|(id, _)| *id == n.id)
                    .map(|(_, name)| name.clone())
                    .collect(),
                status: match (n.advertises_exit(), n.online) {
                    (false, _) => "waiting",
                    (true, true) => "online",
                    (true, false) => "offline",
                },
            })
            .collect(),
    ))
}

/// Creates a one-time key and the command that turns a machine into an exit node.
pub async fn register(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Value>> {
    user.require_admin()?;
    let ttl = state.preauth_expiry_secs().await;
    // Make sure the exit tag is known to the policy before a key refers to it.
    state.sync_policy().await?;
    let key = state
        .hs
        .create_preauth_key(&[EXIT_TAG.to_string()], ttl)
        .await?;
    db::audit(&state.db, &user.email, "EXIT_NODE_KEY_CREATED", EXIT_TAG).await;
    let command = format!(
        "tailscale up --login-server {} --authkey {} --advertise-exit-node",
        state.cfg.headscale_public_url, key.key
    );
    Ok(Json(json!({
        "auth_key": key.key,
        "command": command,
        "expires_at": key.expiration.unwrap_or_else(|| rfc3339(db::now() + ttl)),
    })))
}

pub async fn approve(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<Value>> {
    user.require_admin()?;
    let nodes = state.hs.list_nodes().await?;
    let node = nodes
        .iter()
        .find(|n| n.id == id && n.advertises_exit())
        .ok_or(AppError::NotFound("exit node not found"))?;
    let mut routes: Vec<&str> = node.approved_routes.iter().map(String::as_str).collect();
    for r in ["0.0.0.0/0", "::/0"] {
        if !routes.contains(&r) {
            routes.push(r);
        }
    }
    state.hs.approve_routes(&id, &routes).await?;
    db::audit(
        &state.db,
        &user.email,
        "EXIT_NODE_APPROVED",
        node.display_name(),
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}
