//! Subnets that a network may reach through a subnet router.

use super::common::not_found_network;
use crate::{
    auth::AuthUser,
    cidr::Cidr,
    db,
    error::{AppError, AppResult},
    state::AppState,
};
use axum::{
    extract::{Path, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct AddSubnet {
    cidr: String,
}

pub async fn add(
    State(state): State<AppState>,
    user: AuthUser,
    Path(network_id): Path<i64>,
    Json(body): Json<AddSubnet>,
) -> AppResult<Json<Value>> {
    user.require_admin()?;
    let cidr = Cidr::parse(&body.cidr).map_err(|e| AppError::BadRequest(e.to_string()))?;
    let (name,): (String,) = sqlx::query_as("SELECT name FROM networks WHERE id = ?")
        .bind(network_id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(not_found_network)?;

    // A subnet can belong to one network only, and ranges may not overlap.
    let existing: Vec<(String, String)> = sqlx::query_as(
        "SELECT s.cidr, n.name FROM network_subnets s JOIN networks n ON n.id = s.network_id",
    )
    .fetch_all(&state.db)
    .await?;
    for (other, owner) in existing {
        if Cidr::parse(&other).is_ok_and(|o| o.overlaps(&cidr)) {
            return Err(AppError::Conflict(format!(
                "overlaps {other}, which belongs to network {owner}"
            )));
        }
    }

    let text = cidr.to_string();
    let res =
        sqlx::query("INSERT INTO network_subnets (network_id, cidr, created_at) VALUES (?, ?, ?)")
            .bind(network_id)
            .bind(&text)
            .bind(db::now())
            .execute(&state.db)
            .await?;
    let id = res.last_insert_rowid();
    if let Err(e) = state.sync_policy().await {
        sqlx::query("DELETE FROM network_subnets WHERE id = ?")
            .bind(id)
            .execute(&state.db)
            .await?;
        return Err(e);
    }
    db::audit(
        &state.db,
        &user.email,
        "SUBNET_ADDED",
        &format!("{text} on {name}"),
    )
    .await;
    Ok(Json(json!({ "id": id, "cidr": text })))
}

pub async fn remove(
    State(state): State<AppState>,
    user: AuthUser,
    Path((network_id, subnet_id)): Path<(i64, i64)>,
) -> AppResult<Json<Value>> {
    user.require_admin()?;
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT s.cidr, n.name FROM network_subnets s JOIN networks n ON n.id = s.network_id \
         WHERE s.id = ? AND s.network_id = ?",
    )
    .bind(subnet_id)
    .bind(network_id)
    .fetch_optional(&state.db)
    .await?;
    let (cidr, name) = row.ok_or(AppError::NotFound("subnet not found"))?;
    sqlx::query("DELETE FROM network_subnets WHERE id = ?")
        .bind(subnet_id)
        .execute(&state.db)
        .await?;
    state.sync_policy().await?;
    db::audit(
        &state.db,
        &user.email,
        "SUBNET_REMOVED",
        &format!("{cidr} from {name}"),
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

/// Approves the route on the router node of this network that advertises the subnet.
pub async fn approve(
    State(state): State<AppState>,
    user: AuthUser,
    Path((network_id, subnet_id)): Path<(i64, i64)>,
) -> AppResult<Json<Value>> {
    user.require_admin()?;
    let row: Option<(String, String, String)> = sqlx::query_as(
        "SELECT s.cidr, n.name, n.tag FROM network_subnets s JOIN networks n ON n.id = s.network_id \
         WHERE s.id = ? AND s.network_id = ?",
    )
    .bind(subnet_id)
    .bind(network_id)
    .fetch_optional(&state.db)
    .await?;
    let (cidr, name, tag) = row.ok_or(AppError::NotFound("subnet not found"))?;
    let nodes = state.hs.list_nodes().await?;
    let router = nodes
        .iter()
        .find(|n| n.tags.contains(&tag) && n.available_routes.contains(&cidr))
        .ok_or_else(|| {
            AppError::BadRequest("no device in this network advertises this subnet yet".into())
        })?;
    let mut routes: Vec<&str> = router.approved_routes.iter().map(String::as_str).collect();
    if !routes.contains(&cidr.as_str()) {
        routes.push(&cidr);
    }
    state.hs.approve_routes(&router.id, &routes).await?;
    db::audit(
        &state.db,
        &user.email,
        "SUBNET_ROUTE_APPROVED",
        &format!("{cidr} on {name} via {}", router.display_name()),
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

/// Pushes the policy again, for when Headscale drifted from what Wiredash expects.
pub async fn resync(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Value>> {
    user.require_admin()?;
    state.sync_policy().await?;
    db::audit(&state.db, &user.email, "POLICY_RESYNCED", "").await;
    Ok(Json(json!({ "ok": true })))
}
