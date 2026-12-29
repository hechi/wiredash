use wiredash_backend::{
    app, auth, cleanup_loop, config::Config, db, headscale::Headscale, sample_loop, state::AppState,
};

/// `wiredash healthcheck`: used by the Docker HEALTHCHECK, so the image needs no curl.
async fn healthcheck() -> anyhow::Result<()> {
    let port = std::env::var("PORT").unwrap_or_else(|_| "4817".into());
    let resp = reqwest::get(format!("http://127.0.0.1:{port}/api/health")).await?;
    anyhow::ensure!(resp.status().is_success(), "unhealthy: {}", resp.status());
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        return healthcheck().await;
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,sqlx=warn".into()),
        )
        .init();

    let cfg = Config::from_env()?;
    let pool = db::connect(&cfg.database_path).await?;
    let hs = Headscale::new(
        &cfg.headscale_url,
        &cfg.headscale_api_key,
        &cfg.headscale_user,
    );
    let port = cfg.port;
    let state = AppState::new(pool, hs, cfg);
    auth::bootstrap_admin(&state).await?;

    // Push the current policy once Headscale is reachable.
    let sync_state = state.clone();
    tokio::spawn(async move {
        for attempt in 1..=30 {
            match sync_state.sync_policy().await {
                Ok(()) => {
                    tracing::info!("headscale policy synced");
                    return;
                }
                Err(e) => {
                    tracing::warn!(attempt, error = %e, "waiting for headscale");
                    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                }
            }
        }
        tracing::error!("could not sync the headscale policy");
    });
    tokio::spawn(sample_loop(state.clone()));
    tokio::spawn(cleanup_loop(state.clone()));

    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    tracing::info!(port, "wiredash listening");
    axum::serve(listener, app(state)).await?;
    Ok(())
}
