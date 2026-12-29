use crate::{
    db,
    error::{AppError, AppResult},
    headscale::Node,
    state::AppState,
};
use axum::{extract::State, Json};
use serde_json::{json, Value};

pub async fn health(State(state): State<AppState>) -> Json<Value> {
    Json(json!({ "ok": true, "headscale": state.hs.health().await }))
}

/// Small summary for the top bar, available to every signed-in user.
pub async fn status(State(state): State<AppState>, _user: crate::auth::AuthUser) -> Json<Value> {
    let ok = state.hs.health().await;
    let nodes = if ok {
        state.hs.list_nodes().await.unwrap_or_default()
    } else {
        vec![]
    };
    let exits: Vec<_> = nodes.iter().filter(|n| n.advertises_exit()).collect();
    let up = exits
        .iter()
        .filter(|n| n.online && n.exit_approved())
        .count();
    let headscale_version = if ok { state.hs.version().await } else { None };
    Json(json!({
        "headscale": ok,
        "exit_nodes_up": up,
        "exit_nodes_total": exits.len(),
        "wiredash_version": env!("CARGO_PKG_VERSION"),
        "headscale_version": headscale_version,
    }))
}

/// A device is idle when it is offline but was seen recently.
const IDLE_SECS: i64 = 15 * 60;

pub fn node_status(node: Option<&Node>) -> &'static str {
    match node {
        None => "pending",
        Some(n) if n.online => "online",
        Some(n) => match n.last_seen.as_deref().and_then(parse_ts) {
            Some(ts) if db::now() - ts < IDLE_SECS => "idle",
            _ => "offline",
        },
    }
}

/// Parses `YYYY-MM-DDTHH:MM:SS...Z` into unix seconds.
pub fn parse_ts(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 {
        return None;
    }
    let num = |a: usize, z: usize| s.get(a..z)?.parse::<i64>().ok();
    let (y, m, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hh, mm, ss) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3600 + mm * 60 + ss)
}

pub fn valid_network_name(name: &str) -> bool {
    let b = name.as_bytes();
    (2..=31).contains(&b.len())
        && b[0].is_ascii_alphanumeric()
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/// Client names become the device's MagicDNS name, so they must be valid DNS labels.
pub fn valid_client_name(name: &str) -> bool {
    let b = name.as_bytes();
    (1..=63).contains(&b.len())
        && b[0].is_ascii_alphanumeric()
        && b[b.len() - 1].is_ascii_alphanumeric()
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

pub fn valid_email(email: &str) -> bool {
    email.len() <= 254
        && email.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty() && domain.contains('.') && !email.contains(char::is_whitespace)
        })
}

/// Whether the user may see or use the network.
pub async fn can_access_network(
    state: &AppState,
    user: &crate::auth::AuthUser,
    network_id: i64,
) -> AppResult<bool> {
    if user.is_admin() {
        return Ok(true);
    }
    let found: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM network_members WHERE network_id = ? AND user_id = ?")
            .bind(network_id)
            .bind(user.id)
            .fetch_optional(&state.db)
            .await?;
    Ok(found.is_some())
}

pub fn not_found_network() -> AppError {
    AppError::NotFound("network not found")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_timestamps() {
        assert_eq!(parse_ts("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_ts("2023-11-14T22:13:20.123Z"), Some(1_700_000_000));
        assert_eq!(parse_ts("nope"), None);
    }

    #[test]
    fn validates_names() {
        assert!(valid_network_name("tyrell-corp"));
        assert!(!valid_network_name("Tyrell"));
        assert!(!valid_network_name("a"));
        assert!(!valid_network_name("-bad"));
        assert!(valid_client_name("roy-laptop-2"));
        assert!(valid_client_name("a"));
        assert!(!valid_client_name("roy-laptop.2"));
        assert!(!valid_client_name("Roy"));
        assert!(!valid_client_name("trailing-"));
        assert!(!valid_client_name("bad name"));
        assert!(!valid_client_name(""));
        assert!(valid_email("a@b.co"));
        assert!(!valid_email("a@b"));
    }

    #[test]
    fn status_mapping() {
        assert_eq!(node_status(None), "pending");
        let online = Node {
            online: true,
            ..Default::default()
        };
        assert_eq!(node_status(Some(&online)), "online");
        let gone = Node {
            last_seen: Some("2001-01-01T00:00:00Z".into()),
            ..Default::default()
        };
        assert_eq!(node_status(Some(&gone)), "offline");
    }
}
