use crate::{
    auth::AuthUser,
    db,
    error::{AppError, AppResult},
    state::AppState,
};
use axum::{extract::State, Json};
use serde::Deserialize;
use serde_json::{json, Value};

pub async fn get(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Value>> {
    user.require_admin()?;
    Ok(Json(json!({
        "headscale_url": state.cfg.headscale_public_url,
        "api_key_hint": mask(&state.cfg.headscale_api_key),
        "base_domain": state.cfg.base_domain,
        "preauth_expiry_hours": state.preauth_expiry_secs().await / 3600,
        "registration_open": false,
        "full_tunnel_default": false,
        "oidc_configured": false,
    })))
}

fn mask(key: &str) -> String {
    let n = key.chars().count();
    if n <= 4 {
        "*".repeat(n)
    } else {
        format!(
            "{}{}",
            "*".repeat(n.min(16) - 4),
            key.chars().skip(n - 4).collect::<String>()
        )
    }
}

#[derive(Deserialize)]
pub struct UpdateSettings {
    preauth_expiry_hours: i64,
}

pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<UpdateSettings>,
) -> AppResult<Json<Value>> {
    user.require_admin()?;
    if !(1..=168).contains(&body.preauth_expiry_hours) {
        return Err(AppError::BadRequest(
            "expiry must be between 1 and 168 hours".into(),
        ));
    }
    db::set_setting(
        &state.db,
        "preauth_expiry_hours",
        &body.preauth_expiry_hours.to_string(),
    )
    .await?;
    db::audit(
        &state.db,
        &user.email,
        "SETTINGS_CHANGED",
        &format!("preauth expiry {}h", body.preauth_expiry_hours),
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
#[cfg(test)]
mod tests {
    use super::mask;

    #[test]
    fn masks_api_key() {
        let masked = mask("abcdefgh12345678xyz");
        assert!(masked.ends_with("8xyz"));
        assert!(!masked.contains("abcd"));
        assert_eq!(mask("abc"), "***");
    }
}
