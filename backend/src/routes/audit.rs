use crate::{auth::AuthUser, error::AppResult, state::AppState};
use axum::{
    extract::{Query, State},
    Json,
};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct AuditQuery {
    /// One of: clients, networks, policy, auth. Everything else means all events.
    kind: Option<String>,
    limit: Option<i64>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct AuditRow {
    id: i64,
    ts: i64,
    actor: String,
    event: String,
    details: String,
}

pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<AuditQuery>,
) -> AppResult<Json<Vec<AuditRow>>> {
    user.require_admin()?;
    let (pattern, alt) = match q.kind.as_deref() {
        Some("clients") => ("CLIENT_%", "CLIENT_%"),
        Some("networks") => ("NETWORK_%", "SUBNET_%"),
        Some("policy") => ("FULL_TUNNEL_%", "POLICY_%"),
        Some("auth") => ("LOGIN%", "LOGIN%"),
        _ => ("%", "%"),
    };
    let rows = sqlx::query_as::<_, AuditRow>(
        "SELECT id, ts, actor, event, details FROM audit WHERE (event LIKE ? OR event LIKE ?) ORDER BY id DESC LIMIT ?",
    )
    .bind(pattern)
    .bind(alt)
    .bind(q.limit.unwrap_or(100).clamp(1, 500))
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}
