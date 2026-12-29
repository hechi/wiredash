use crate::{config::Config, db, headscale::Headscale, policy};
use sqlx::SqlitePool;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub hs: Arc<Headscale>,
    pub cfg: Arc<Config>,
}

impl AppState {
    pub fn new(db: SqlitePool, hs: Headscale, cfg: Config) -> Self {
        Self {
            db,
            hs: Arc::new(hs),
            cfg: Arc::new(cfg),
        }
    }

    /// Regenerates the ACL policy from the networks in the database and pushes it to Headscale.
    pub async fn sync_policy(&self) -> Result<(), crate::error::AppError> {
        let rows: Vec<(String, i64)> =
            sqlx::query_as("SELECT tag, full_tunnel FROM networks ORDER BY id")
                .fetch_all(&self.db)
                .await?;
        let subnet_rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT n.tag, s.cidr FROM network_subnets s JOIN networks n ON n.id = s.network_id ORDER BY s.id",
        )
        .fetch_all(&self.db)
        .await?;
        let networks: Vec<policy::NetworkPolicy> = rows
            .into_iter()
            .map(|(tag, full)| policy::NetworkPolicy {
                subnets: subnet_rows
                    .iter()
                    .filter(|(t, _)| *t == tag)
                    .map(|(_, c)| c.clone())
                    .collect(),
                tag,
                full_tunnel: full != 0,
            })
            .collect();
        let owner = format!("{}@", self.hs.user_name());
        // Make sure the owning Headscale user exists before the policy refers to it.
        self.hs.user_id().await?;
        let doc = policy::build(&owner, &networks);
        let text = serde_json::to_string_pretty(&doc)
            .map_err(|e| crate::error::AppError::Internal(e.into()))?;
        self.hs.set_policy(&text).await
    }

    pub async fn preauth_expiry_secs(&self) -> i64 {
        let hours = db::get_setting(&self.db, "preauth_expiry_hours")
            .await
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|h| (1..=168).contains(h))
            .unwrap_or(1);
        hours * 3600
    }
}
