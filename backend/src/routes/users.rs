use super::common::valid_email;
use crate::{
    auth::{self, AuthUser},
    db,
    error::{AppError, AppResult},
    state::AppState,
};
use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Serialize, sqlx::FromRow)]
pub struct UserRow {
    id: i64,
    email: String,
    name: String,
    role: String,
    last_login: Option<i64>,
    pending_invite: bool,
    invite_expires_at: Option<i64>,
    clients: i64,
}

pub async fn list(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Vec<UserRow>>> {
    user.require_admin()?;
    let rows = sqlx::query_as::<_, UserRow>(
        "SELECT u.id, u.email, u.name, u.role, u.last_login, \
                (u.password_hash IS NULL) AS pending_invite, u.invite_expires_at, \
                (SELECT COUNT(*) FROM clients c WHERE c.owner_id = u.id) AS clients \
         FROM users u ORDER BY u.id",
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
pub struct Invite {
    email: String,
    name: Option<String>,
    role: String,
}

pub async fn invite(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<Invite>,
) -> AppResult<Json<Value>> {
    user.require_admin()?;
    let email = body.email.trim().to_lowercase();
    if !valid_email(&email) {
        return Err(AppError::BadRequest("invalid email".into()));
    }
    if body.role != "admin" && body.role != "member" {
        return Err(AppError::BadRequest("role must be admin or member".into()));
    }
    let name = body
        .name
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| email.split('@').next().unwrap_or("user").to_string());
    let token = auth::random_token();
    let res = sqlx::query(
        "INSERT INTO users (email, name, role, invite_token_hash, invite_expires_at, created_at) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&email)
    .bind(name.trim())
    .bind(&body.role)
    .bind(auth::token_hash(&token))
    .bind(db::now() + auth::INVITE_SECS)
    .bind(db::now())
    .execute(&state.db)
    .await?;
    db::audit(
        &state.db,
        &user.email,
        "USER_INVITED",
        &format!("{email} as {}", body.role),
    )
    .await;
    Ok(Json(
        json!({ "id": res.last_insert_rowid(), "email": email, "invite_token": token }),
    ))
}

#[derive(Deserialize)]
pub struct UpdateUser {
    role: String,
}

pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Json(body): Json<UpdateUser>,
) -> AppResult<Json<Value>> {
    user.require_admin()?;
    if body.role != "admin" && body.role != "member" {
        return Err(AppError::BadRequest("role must be admin or member".into()));
    }
    if id == user.id && body.role != "admin" {
        return Err(AppError::BadRequest(
            "you cannot remove your own admin role".into(),
        ));
    }
    let res = sqlx::query("UPDATE users SET role = ? WHERE id = ?")
        .bind(&body.role)
        .bind(id)
        .execute(&state.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("user not found"));
    }
    db::audit(
        &state.db,
        &user.email,
        "USER_ROLE_CHANGED",
        &format!("user {id} is now {}", body.role),
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

pub async fn remove(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<Value>> {
    user.require_admin()?;
    if id == user.id {
        return Err(AppError::BadRequest("you cannot delete yourself".into()));
    }
    // Remove the user's devices from Headscale as well.
    let keys: Vec<String> =
        sqlx::query_scalar("SELECT preauth_key_id FROM clients WHERE owner_id = ?")
            .bind(id)
            .fetch_all(&state.db)
            .await?;
    if !keys.is_empty() {
        let nodes = state.hs.list_nodes().await?;
        for node in nodes.iter().filter(|n| {
            n.pre_auth_key
                .as_ref()
                .is_some_and(|k| keys.contains(&k.id))
        }) {
            state.hs.delete_node(&node.id).await?;
        }
        for key in &keys {
            // Best effort: the key may already be used or expired.
            let _ = state.hs.expire_preauth_key(key).await;
        }
    }
    let res = sqlx::query("DELETE FROM users WHERE id = ?")
        .bind(id)
        .execute(&state.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("user not found"));
    }
    db::audit(
        &state.db,
        &user.email,
        "USER_DELETED",
        &format!("user {id}"),
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

/// Issues a new invite link for a user who has not accepted yet. The old link stops working.
pub async fn resend_invite(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<Value>> {
    user.require_admin()?;
    let token = auth::random_token();
    let expires = db::now() + auth::INVITE_SECS;
    let email: Option<String> = sqlx::query_scalar(
        "UPDATE users SET invite_token_hash = ?, invite_expires_at = ? WHERE id = ? AND password_hash IS NULL RETURNING email",
    )
    .bind(auth::token_hash(&token))
    .bind(expires)
    .bind(id)
    .fetch_optional(&state.db)
    .await?;
    let email = email.ok_or(AppError::BadRequest("this user has no open invite".into()))?;
    db::audit(&state.db, &user.email, "USER_INVITE_RESENT", &email).await;
    Ok(Json(
        json!({ "invite_token": token, "expires_at": expires, "email": email }),
    ))
}

/// Creates a one-time password reset link and signs the user out everywhere.
pub async fn reset_password(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<Value>> {
    user.require_admin()?;
    if id == user.id {
        return Err(AppError::BadRequest(
            "use Change password for your own account".into(),
        ));
    }
    let row: Option<(String, Option<String>)> =
        sqlx::query_as("SELECT email, password_hash FROM users WHERE id = ?")
            .bind(id)
            .fetch_optional(&state.db)
            .await?;
    let (email, hash) = row.ok_or(AppError::NotFound("user not found"))?;
    if hash.is_none() {
        return Err(AppError::BadRequest(
            "this user has not accepted the invite yet, resend it instead".into(),
        ));
    }
    let token = auth::random_token();
    let expires = db::now() + auth::RESET_SECS;
    let mut tx = state.db.begin().await?;
    // Only the newest link is valid.
    sqlx::query("DELETE FROM password_resets WHERE user_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO password_resets (token_hash, user_id, expires_at) VALUES (?, ?, ?)")
        .bind(auth::token_hash(&token))
        .bind(id)
        .bind(expires)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    db::audit(&state.db, &user.email, "PASSWORD_RESET_CREATED", &email).await;
    Ok(Json(
        json!({ "reset_token": token, "expires_at": expires, "email": email }),
    ))
}
