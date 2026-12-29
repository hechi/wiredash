use crate::{
    auth::{self, AuthUser, COOKIE, MIN_PASSWORD, SESSION_SECS},
    db,
    error::{AppError, AppResult},
    state::AppState,
};
use axum::{
    extract::{Query, State},
    Json,
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::LazyLock;

pub const MAX_FAILURES: i64 = 10;
pub const WINDOW_SECS: i64 = 15 * 60;

#[derive(Deserialize)]
pub struct Login {
    email: String,
    password: String,
}

fn session_cookie(state: &AppState, token: String, max_age: i64) -> Cookie<'static> {
    Cookie::build((COOKIE, token))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(state.cfg.secure_cookies)
        .max_age(time::Duration::seconds(max_age))
        .build()
}

/// Failed logins are counted in the database so a restart does not reset the limit.
async fn too_many_attempts(state: &AppState, email: &str) -> AppResult<bool> {
    let count: Option<i64> =
        sqlx::query_scalar("SELECT count FROM login_failures WHERE email = ? AND since > ?")
            .bind(email)
            .bind(db::now() - WINDOW_SECS)
            .fetch_optional(&state.db)
            .await?;
    Ok(count.unwrap_or(0) >= MAX_FAILURES)
}

async fn record_failure(state: &AppState, email: &str) -> AppResult<()> {
    let now = db::now();
    // Start a new window when the old one has passed, otherwise count up.
    sqlx::query(
        "INSERT INTO login_failures (email, count, since) VALUES (?, 1, ?) \
         ON CONFLICT(email) DO UPDATE SET \
           count = CASE WHEN since <= ? THEN 1 ELSE count + 1 END, \
           since = CASE WHEN since <= ? THEN excluded.since ELSE since END",
    )
    .bind(email)
    .bind(now)
    .bind(now - WINDOW_SECS)
    .bind(now - WINDOW_SECS)
    .execute(&state.db)
    .await?;
    Ok(())
}

pub async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(body): Json<Login>,
) -> AppResult<(CookieJar, Json<Value>)> {
    let email = body.email.trim().to_lowercase();
    if too_many_attempts(&state, &email).await? {
        return Err(AppError::BadRequest(
            "too many failed attempts, try again later".into(),
        ));
    }
    let row: Option<(i64, String, String, String, Option<String>)> =
        sqlx::query_as("SELECT id, email, name, role, password_hash FROM users WHERE email = ?")
            .bind(&email)
            .fetch_optional(&state.db)
            .await?;
    // Verify against a dummy hash for unknown users so timing does not reveal accounts.
    static DUMMY: LazyLock<String> =
        LazyLock::new(|| auth::hash_password("dummy-password").expect("hash dummy password"));
    let hash = row.as_ref().and_then(|r| r.4.clone());
    let ok = auth::verify_password(&body.password, hash.as_deref().unwrap_or(DUMMY.as_str()));
    let Some((id, _, name, role, Some(_))) = row.filter(|_| ok) else {
        record_failure(&state, &email).await?;
        return Err(AppError::Unauthorized);
    };
    let token = auth::random_token();
    sqlx::query("INSERT INTO sessions (token_hash, user_id, expires_at) VALUES (?, ?, ?)")
        .bind(auth::token_hash(&token))
        .bind(id)
        .bind(db::now() + SESSION_SECS)
        .execute(&state.db)
        .await?;
    sqlx::query("UPDATE users SET last_login = ? WHERE id = ?")
        .bind(db::now())
        .bind(id)
        .execute(&state.db)
        .await?;
    sqlx::query("DELETE FROM login_failures WHERE email = ?")
        .bind(&email)
        .execute(&state.db)
        .await?;
    db::audit(&state.db, &email, "LOGIN", "").await;
    let jar = jar.add(session_cookie(&state, token, SESSION_SECS));
    Ok((
        jar,
        Json(json!({ "id": id, "email": email, "name": name, "role": role })),
    ))
}

pub async fn logout(
    State(state): State<AppState>,
    jar: CookieJar,
) -> AppResult<(CookieJar, Json<Value>)> {
    if let Some(c) = jar.get(COOKIE) {
        sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
            .bind(auth::token_hash(c.value()))
            .execute(&state.db)
            .await?;
    }
    Ok((
        jar.add(session_cookie(&state, String::new(), 0)),
        Json(json!({ "ok": true })),
    ))
}

pub async fn me(user: AuthUser) -> Json<AuthUser> {
    Json(user)
}

#[derive(Deserialize)]
pub struct InviteQuery {
    token: String,
}

pub async fn invite_info(
    State(state): State<AppState>,
    Query(q): Query<InviteQuery>,
) -> AppResult<Json<Value>> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT email, name FROM users WHERE invite_token_hash = ? AND password_hash IS NULL \
         AND (invite_expires_at IS NULL OR invite_expires_at > ?)",
    )
    .bind(auth::token_hash(&q.token))
    .bind(db::now())
    .fetch_optional(&state.db)
    .await?;
    let (email, name) = row.ok_or(AppError::NotFound(
        "invite not found, expired or already used",
    ))?;
    Ok(Json(json!({ "email": email, "name": name })))
}

#[derive(Deserialize)]
pub struct AcceptInvite {
    token: String,
    password: String,
}

pub async fn accept_invite(
    State(state): State<AppState>,
    Json(body): Json<AcceptInvite>,
) -> AppResult<Json<Value>> {
    if body.password.len() < MIN_PASSWORD {
        return Err(AppError::BadRequest(format!(
            "password needs at least {MIN_PASSWORD} characters"
        )));
    }
    let hash = auth::hash_password(&body.password)?;
    let res = sqlx::query(
        "UPDATE users SET password_hash = ?, invite_token_hash = NULL, invite_expires_at = NULL \
         WHERE invite_token_hash = ? AND password_hash IS NULL AND (invite_expires_at IS NULL OR invite_expires_at > ?)",
    )
    .bind(hash)
    .bind(auth::token_hash(&body.token))
    .bind(db::now())
    .execute(&state.db)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound(
            "invite not found, expired or already used",
        ));
    }
    Ok(Json(json!({ "ok": true })))
}

fn check_new_password(password: &str) -> AppResult<()> {
    if password.len() < MIN_PASSWORD {
        return Err(AppError::BadRequest(format!(
            "password needs at least {MIN_PASSWORD} characters"
        )));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct ChangePassword {
    current: String,
    new: String,
}

/// Changes the signed-in user's password and signs out their other sessions.
pub async fn change_password(
    State(state): State<AppState>,
    user: AuthUser,
    jar: CookieJar,
    Json(body): Json<ChangePassword>,
) -> AppResult<Json<Value>> {
    check_new_password(&body.new)?;
    let hash: Option<String> = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = ?")
        .bind(user.id)
        .fetch_one(&state.db)
        .await?;
    if !hash.is_some_and(|h| auth::verify_password(&body.current, &h)) {
        return Err(AppError::BadRequest("current password is wrong".into()));
    }
    sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?")
        .bind(auth::hash_password(&body.new)?)
        .bind(user.id)
        .execute(&state.db)
        .await?;
    let current = jar
        .get(COOKIE)
        .map(|c| auth::token_hash(c.value()))
        .unwrap_or_default();
    sqlx::query("DELETE FROM sessions WHERE user_id = ? AND token_hash != ?")
        .bind(user.id)
        .bind(current)
        .execute(&state.db)
        .await?;
    db::audit(&state.db, &user.email, "PASSWORD_CHANGED", "").await;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct ResetQuery {
    token: String,
}

pub async fn reset_info(
    State(state): State<AppState>,
    Query(q): Query<ResetQuery>,
) -> AppResult<Json<Value>> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT u.email, u.name FROM password_resets r JOIN users u ON u.id = r.user_id \
         WHERE r.token_hash = ? AND r.expires_at > ?",
    )
    .bind(auth::token_hash(&q.token))
    .bind(db::now())
    .fetch_optional(&state.db)
    .await?;
    let (email, name) = row.ok_or(AppError::NotFound(
        "reset link not found, expired or already used",
    ))?;
    Ok(Json(json!({ "email": email, "name": name })))
}

#[derive(Deserialize)]
pub struct ResetPassword {
    token: String,
    password: String,
}

/// Sets a new password from a one-time reset link and signs out every session of that user.
pub async fn reset_password(
    State(state): State<AppState>,
    Json(body): Json<ResetPassword>,
) -> AppResult<Json<Value>> {
    check_new_password(&body.password)?;
    let mut tx = state.db.begin().await?;
    let row: Option<(i64, String)> = sqlx::query_as(
        "DELETE FROM password_resets WHERE token_hash = ? AND expires_at > ? \
         RETURNING user_id, (SELECT email FROM users WHERE id = user_id)",
    )
    .bind(auth::token_hash(&body.token))
    .bind(db::now())
    .fetch_optional(&mut *tx)
    .await?;
    let (user_id, email) = row.ok_or(AppError::NotFound(
        "reset link not found, expired or already used",
    ))?;
    sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?")
        .bind(auth::hash_password(&body.password)?)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM password_resets WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    db::audit(&state.db, &email, "PASSWORD_RESET_USED", "").await;
    Ok(Json(json!({ "ok": true })))
}
