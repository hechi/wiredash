use super::common::node_status;
use crate::{auth::AuthUser, db, error::AppResult, headscale::Node, state::AppState};
use axum::{extract::State, Json};
use serde_json::{json, Value};

pub async fn get(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Value>> {
    let nets: Vec<(i64, String, String, i64)> = if user.is_admin() {
        sqlx::query_as("SELECT id, name, tag, full_tunnel FROM networks ORDER BY id")
            .fetch_all(&state.db)
            .await?
    } else {
        sqlx::query_as(
            "SELECT n.id, n.name, n.tag, n.full_tunnel FROM networks n \
             JOIN network_members m ON m.network_id = n.id WHERE m.user_id = ? ORDER BY n.id",
        )
        .bind(user.id)
        .fetch_all(&state.db)
        .await?
    };
    let headscale_ok = state.hs.health().await;
    let nodes: Vec<Node> = if headscale_ok {
        state.hs.list_nodes().await.unwrap_or_default()
    } else {
        vec![]
    };
    let in_scope: Vec<&Node> = nodes
        .iter()
        .filter(|n| {
            n.tags
                .iter()
                .any(|t| nets.iter().any(|(_, _, tag, _)| tag == t))
        })
        .collect();
    let online = in_scope.iter().filter(|n| n.online).count();
    let idle = in_scope
        .iter()
        .filter(|n| node_status(Some(n)) == "idle")
        .count();
    let pending_keys = if headscale_ok && user.is_admin() {
        state.hs.unused_key_count().await.unwrap_or(0)
    } else {
        0
    };
    let exits: Vec<&Node> = nodes.iter().filter(|n| n.advertises_exit()).collect();
    let exits_up = exits
        .iter()
        .filter(|n| n.online && n.exit_approved())
        .count();

    let network_list: Vec<Value> = nets
        .iter()
        .map(|(id, name, tag, full)| {
            let members: Vec<&Node> = nodes.iter().filter(|n| n.tags.iter().any(|t| t == tag)).collect();
            json!({ "id": id, "name": name, "tag": tag, "full_tunnel": *full != 0, "clients": members.len() })
        })
        .collect();

    let since = db::now() - 24 * 3600;
    let samples: Vec<(i64, i64)> =
        sqlx::query_as("SELECT ts, online FROM samples WHERE ts > ? ORDER BY ts")
            .bind(since)
            .fetch_all(&state.db)
            .await?;
    let activity: Vec<(i64, String, String, String)> = if user.is_admin() {
        sqlx::query_as("SELECT ts, actor, event, details FROM audit ORDER BY id DESC LIMIT 5")
            .fetch_all(&state.db)
            .await?
    } else {
        sqlx::query_as(
            "SELECT ts, actor, event, details FROM audit WHERE actor = ? ORDER BY id DESC LIMIT 5",
        )
        .bind(&user.email)
        .fetch_all(&state.db)
        .await?
    };

    Ok(Json(json!({
        "headscale_ok": headscale_ok,
        "networks": network_list,
        "full_tunnel_off": nets.iter().filter(|n| n.3 == 0).count(),
        "clients_total": in_scope.len(),
        "clients_online": online,
        "clients_idle": idle,
        "pending_keys": pending_keys,
        "exit_nodes_total": exits.len(),
        "exit_nodes_up": exits_up,
        "online_series": samples.iter().map(|(ts, o)| json!({ "ts": ts, "online": o })).collect::<Vec<_>>(),
        "activity": activity.iter().map(|(ts, actor, event, details)| json!({
            "ts": ts, "actor": actor, "event": event, "details": details
        })).collect::<Vec<_>>(),
    })))
}
