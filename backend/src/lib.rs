pub mod auth;
pub mod cidr;
pub mod config;
pub mod db;
pub mod error;
pub mod headscale;
pub mod policy;
pub mod routes;
pub mod state;

use axum::{routing::get, Router};
use state::AppState;
use tower_http::{
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};

/// Builds the full application: `/healthz`, the JSON API under `/api` and the static frontend for everything else.
pub fn app(state: AppState) -> Router {
    let dir = state.cfg.frontend_dir.clone();
    let index = format!("{dir}/index.html");
    let not_found = format!("{dir}/404.html");
    let static_files = ServeDir::new(&dir)
        .append_index_html_on_directories(true)
        .not_found_service(ServeFile::new(
            if std::path::Path::new(&not_found).exists() {
                not_found
            } else {
                index
            },
        ));
    Router::new()
        .route("/healthz", get(routes::health))
        .nest("/api", routes::api())
        .fallback_service(static_files)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// Removes expired sessions, reset links and login-failure counters once an hour.
pub async fn cleanup_loop(state: AppState) {
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(3600));
    loop {
        tick.tick().await;
        if let Err(e) = db::cleanup(&state.db, routes::LOGIN_WINDOW_SECS).await {
            tracing::warn!(error = %e, "cleanup failed");
        }
    }
}

/// Records how many clients are online so the dashboard can chart it.
pub async fn sample_loop(state: AppState) {
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(60));
    loop {
        tick.tick().await;
        let Ok(nodes) = state.hs.list_nodes().await else {
            continue;
        };
        let tagged: Vec<_> = nodes
            .iter()
            .filter(|n| n.tags.iter().any(|t| t != policy::EXIT_TAG))
            .collect();
        let online = tagged.iter().filter(|n| n.online).count() as i64;
        let now = db::now();
        let _ = sqlx::query("INSERT OR REPLACE INTO samples (ts, online, total) VALUES (?, ?, ?)")
            .bind(now)
            .bind(online)
            .bind(tagged.len() as i64)
            .execute(&state.db)
            .await;
        let _ = sqlx::query("DELETE FROM samples WHERE ts < ?")
            .bind(now - 8 * 24 * 3600)
            .execute(&state.db)
            .await;
    }
}
