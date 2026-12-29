use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub database_path: String,
    pub frontend_dir: String,
    pub headscale_url: String,
    /// Public URL that clients use as `--login-server`.
    pub headscale_public_url: String,
    pub headscale_api_key: String,
    pub headscale_user: String,
    pub base_domain: String,
    pub admin_email: Option<String>,
    pub admin_password: Option<String>,
    pub secure_cookies: bool,
}

fn var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|v| !v.trim().is_empty())
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let headscale_url = var("HEADSCALE_URL").unwrap_or_else(|| "http://headscale:8080".into());
        Ok(Self {
            port: var("PORT").map(|p| p.parse()).transpose()?.unwrap_or(4817),
            database_path: var("DATABASE_PATH").unwrap_or_else(|| "/data/wiredash.db".into()),
            frontend_dir: var("FRONTEND_DIR").unwrap_or_else(|| "/app/public".into()),
            headscale_public_url: var("HEADSCALE_PUBLIC_URL")
                .unwrap_or_else(|| headscale_url.clone()),
            headscale_url,
            headscale_api_key: read_api_key()?,
            headscale_user: var("HEADSCALE_USER").unwrap_or_else(|| "wiredash".into()),
            base_domain: var("HEADSCALE_BASE_DOMAIN").unwrap_or_else(|| "net.example.com".into()),
            admin_email: var("WIREDASH_ADMIN_EMAIL"),
            admin_password: var("WIREDASH_ADMIN_PASSWORD"),
            secure_cookies: var("SECURE_COOKIES").map(|v| v == "true").unwrap_or(false),
        })
    }
}

/// The API key comes from `HEADSCALE_API_KEY` or from the file named by
/// `HEADSCALE_API_KEY_FILE` (written by the bootstrap container).
fn read_api_key() -> anyhow::Result<String> {
    if let Some(key) = var("HEADSCALE_API_KEY") {
        return Ok(key);
    }
    if let Some(path) = var("HEADSCALE_API_KEY_FILE") {
        return Ok(std::fs::read_to_string(path)?.trim().to_string());
    }
    anyhow::bail!("set HEADSCALE_API_KEY or HEADSCALE_API_KEY_FILE")
}
