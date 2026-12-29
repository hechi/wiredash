//! Thin client for the Headscale REST API (`/api/v1`).

use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::Mutex;

pub struct Headscale {
    base: String,
    api_key: String,
    user_name: String,
    http: reqwest::Client,
    user_id: Mutex<Option<String>>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Node {
    pub id: String,
    pub name: String,
    pub given_name: String,
    pub ip_addresses: Vec<String>,
    pub online: bool,
    pub last_seen: Option<String>,
    pub tags: Vec<String>,
    pub approved_routes: Vec<String>,
    pub available_routes: Vec<String>,
    pub pre_auth_key: Option<PreAuthKeyRef>,
    /// Key expiry; Headscale reports `0001-01-01T00:00:00Z` (or nothing) for "never".
    pub expiry: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default)]
pub struct PreAuthKeyRef {
    pub id: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct User {
    id: String,
    name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CreatedKey {
    pub id: String,
    pub key: String,
    pub expiration: Option<String>,
}

impl Node {
    pub fn display_name(&self) -> &str {
        if self.given_name.is_empty() {
            &self.name
        } else {
            &self.given_name
        }
    }

    pub fn advertises_exit(&self) -> bool {
        self.available_routes
            .iter()
            .any(|r| r == "0.0.0.0/0" || r == "::/0")
    }

    pub fn exit_approved(&self) -> bool {
        self.approved_routes.iter().any(|r| r == "0.0.0.0/0")
            && self.approved_routes.iter().any(|r| r == "::/0")
    }
}

impl Headscale {
    pub fn new(base: &str, api_key: &str, user_name: &str) -> Self {
        Self {
            base: base.trim_end_matches('/').to_string(),
            api_key: api_key.to_string(),
            user_name: user_name.to_string(),
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .expect("http client"),
            user_id: Mutex::new(None),
        }
    }

    async fn send(&self, req: reqwest::RequestBuilder) -> AppResult<serde_json::Value> {
        let resp = req
            .bearer_auth(&self.api_key)
            .send()
            .await
            .map_err(|e| AppError::Upstream(e.to_string()))?;
        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| AppError::Upstream(e.to_string()))?;
        if !status.is_success() {
            return Err(AppError::Upstream(format!("{status}: {text}")));
        }
        if text.is_empty() {
            return Ok(json!({}));
        }
        serde_json::from_str(&text).map_err(|e| AppError::Upstream(e.to_string()))
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api/v1{}", self.base, path)
    }

    pub async fn health(&self) -> bool {
        self.send(self.http.get(self.url("/health"))).await.is_ok()
    }

    /// Headscale's version string, from `/version` (outside `/api/v1`).
    pub async fn version(&self) -> Option<String> {
        let resp = self
            .http
            .get(format!("{}/version", self.base))
            .bearer_auth(&self.api_key)
            .send()
            .await
            .ok()?;
        let v: serde_json::Value = resp.json().await.ok()?;
        v.get("version")
            .and_then(|s| s.as_str())
            .map(str::to_string)
    }

    pub async fn list_nodes(&self) -> AppResult<Vec<Node>> {
        let v = self.send(self.http.get(self.url("/node"))).await?;
        serde_json::from_value(v.get("nodes").cloned().unwrap_or_else(|| json!([])))
            .map_err(|e| AppError::Upstream(e.to_string()))
    }

    pub async fn rename_node(&self, id: &str, new_name: &str) -> AppResult<()> {
        self.send(
            self.http
                .post(self.url(&format!("/node/{id}/rename/{new_name}"))),
        )
        .await?;
        Ok(())
    }

    pub async fn delete_node(&self, id: &str) -> AppResult<()> {
        self.send(self.http.delete(self.url(&format!("/node/{id}"))))
            .await?;
        Ok(())
    }

    pub async fn approve_routes(&self, id: &str, routes: &[&str]) -> AppResult<()> {
        self.send(
            self.http
                .post(self.url(&format!("/node/{id}/approve_routes")))
                .json(&json!({ "routes": routes })),
        )
        .await?;
        Ok(())
    }

    /// Returns the id of the Headscale user that owns every pre-auth key,
    /// creating the user on first use.
    pub async fn user_id(&self) -> AppResult<String> {
        let mut cached = self.user_id.lock().await;
        if let Some(id) = cached.as_ref() {
            return Ok(id.clone());
        }
        let v = self
            .send(
                self.http
                    .get(self.url("/user"))
                    .query(&[("name", self.user_name.as_str())]),
            )
            .await?;
        let users: Vec<User> =
            serde_json::from_value(v.get("users").cloned().unwrap_or_else(|| json!([])))
                .map_err(|e| AppError::Upstream(e.to_string()))?;
        let id = match users.into_iter().find(|u| u.name == self.user_name) {
            Some(u) => u.id,
            None => {
                let v = self
                    .send(
                        self.http
                            .post(self.url("/user"))
                            .json(&json!({ "name": self.user_name })),
                    )
                    .await?;
                serde_json::from_value::<User>(v.get("user").cloned().unwrap_or_default())
                    .map_err(|e| AppError::Upstream(e.to_string()))?
                    .id
            }
        };
        *cached = Some(id.clone());
        Ok(id)
    }

    pub fn user_name(&self) -> &str {
        &self.user_name
    }

    /// Creates a single-use pre-auth key that tags the node it registers.
    pub async fn create_preauth_key(
        &self,
        tags: &[String],
        expires_in_secs: i64,
    ) -> AppResult<CreatedKey> {
        let user = self.user_id().await?;
        let expiration = rfc3339(crate::db::now() + expires_in_secs);
        let v = self
            .send(self.http.post(self.url("/preauthkey")).json(&json!({
                "user": user,
                "reusable": false,
                "ephemeral": false,
                "expiration": expiration,
                "aclTags": tags,
            })))
            .await?;
        serde_json::from_value(v.get("preAuthKey").cloned().unwrap_or_default())
            .map_err(|e| AppError::Upstream(e.to_string()))
    }

    pub async fn expire_preauth_key(&self, id: &str) -> AppResult<()> {
        self.send(
            self.http
                .post(self.url("/preauthkey/expire"))
                .json(&json!({ "id": id })),
        )
        .await?;
        Ok(())
    }

    /// Returns the ids of pre-auth keys that have not been used yet and not expired.
    pub async fn unused_key_count(&self) -> AppResult<usize> {
        let v = self.send(self.http.get(self.url("/preauthkey"))).await?;
        let keys = v
            .get("preAuthKeys")
            .and_then(|k| k.as_array())
            .cloned()
            .unwrap_or_default();
        let now = rfc3339(crate::db::now());
        Ok(keys
            .iter()
            .filter(|k| !k.get("used").and_then(|u| u.as_bool()).unwrap_or(false))
            .filter(|k| {
                k.get("expiration")
                    .and_then(|e| e.as_str())
                    .map(|e| e > now.as_str())
                    .unwrap_or(false)
            })
            .count())
    }

    /// The policy text that Headscale currently holds.
    pub async fn get_policy(&self) -> AppResult<String> {
        let v = self.send(self.http.get(self.url("/policy"))).await?;
        Ok(v.get("policy")
            .and_then(|p| p.as_str())
            .unwrap_or_default()
            .to_string())
    }

    pub async fn set_policy(&self, policy: &str) -> AppResult<()> {
        self.send(
            self.http
                .put(self.url("/policy"))
                .json(&json!({ "policy": policy })),
        )
        .await?;
        Ok(())
    }
}

/// Formats unix seconds as an RFC 3339 UTC timestamp.
pub fn rfc3339(ts: i64) -> String {
    let days = ts.div_euclid(86_400);
    let secs = ts.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

// Howard Hinnant's days -> civil date algorithm.
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_unix_time() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(1_700_000_000), "2023-11-14T22:13:20Z");
        assert_eq!(rfc3339(951_782_400), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn detects_exit_nodes() {
        let node = Node {
            available_routes: vec!["0.0.0.0/0".into(), "::/0".into()],
            approved_routes: vec!["0.0.0.0/0".into(), "::/0".into()],
            ..Default::default()
        };
        assert!(node.advertises_exit());
        assert!(node.exit_approved());
        let pending = Node {
            available_routes: node.available_routes.clone(),
            ..Default::default()
        };
        assert!(pending.advertises_exit());
        assert!(!pending.exit_approved());
    }
}
