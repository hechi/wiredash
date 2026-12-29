use crate::{
    db,
    error::{AppError, AppResult},
    state::AppState,
};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{async_trait, extract::FromRequestParts, http::request::Parts};
use axum_extra::extract::cookie::CookieJar;
use rand::RngCore;
use serde::Serialize;
use sha2::{Digest, Sha256};

pub const COOKIE: &str = "wd_session";
pub const SESSION_SECS: i64 = 7 * 24 * 3600;
pub const MIN_PASSWORD: usize = 10;
pub const INVITE_SECS: i64 = 7 * 24 * 3600;
pub const RESET_SECS: i64 = 24 * 3600;

pub fn hash_password(password: &str) -> AppResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(anyhow::anyhow!(e.to_string())))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|parsed| {
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
        })
        .unwrap_or(false)
}

pub fn random_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn token_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AuthUser {
    pub id: i64,
    pub email: String,
    pub name: String,
    pub role: String,
}

impl AuthUser {
    pub fn is_admin(&self) -> bool {
        self.role == "admin"
    }

    pub fn require_admin(&self) -> AppResult<()> {
        if self.is_admin() {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }
}

#[async_trait]
impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let jar = CookieJar::from_headers(&parts.headers);
        let token = jar
            .get(COOKIE)
            .ok_or(AppError::Unauthorized)?
            .value()
            .to_string();
        let row: Option<(i64, String, String, String)> = sqlx::query_as(
            "SELECT u.id, u.email, u.name, u.role FROM sessions s JOIN users u ON u.id = s.user_id \
             WHERE s.token_hash = ? AND s.expires_at > ?",
        )
        .bind(token_hash(&token))
        .bind(db::now())
        .fetch_optional(&state.db)
        .await?;
        row.map(|(id, email, name, role)| AuthUser {
            id,
            email,
            name,
            role,
        })
        .ok_or(AppError::Unauthorized)
    }
}

/// Creates the first admin from the environment when the database has no users.
pub async fn bootstrap_admin(state: &AppState) -> anyhow::Result<()> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(&state.db)
        .await?;
    if count > 0 {
        return Ok(());
    }
    let (Some(email), Some(password)) = (&state.cfg.admin_email, &state.cfg.admin_password) else {
        tracing::warn!(
            "no users exist and WIREDASH_ADMIN_EMAIL/WIREDASH_ADMIN_PASSWORD are not set"
        );
        return Ok(());
    };
    if password.len() < MIN_PASSWORD {
        anyhow::bail!("WIREDASH_ADMIN_PASSWORD must have at least {MIN_PASSWORD} characters");
    }
    let hash = hash_password(password).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    sqlx::query("INSERT INTO users (email, name, role, password_hash, created_at) VALUES (?, ?, 'admin', ?, ?)")
        .bind(email.to_lowercase())
        .bind(email.split('@').next().unwrap_or("admin"))
        .bind(hash)
        .bind(db::now())
        .execute(&state.db)
        .await?;
    tracing::info!(%email, "created initial admin");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_roundtrip() {
        let h = hash_password("correct horse battery").unwrap();
        assert!(verify_password("correct horse battery", &h));
        assert!(!verify_password("wrong", &h));
    }

    #[test]
    fn tokens_are_unique_and_hashed() {
        let a = random_token();
        let b = random_token();
        assert_ne!(a, b);
        assert_eq!(a.len(), 64);
        assert_ne!(token_hash(&a), a);
    }
}
