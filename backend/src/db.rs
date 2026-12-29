use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
    SqlitePool,
};
use std::str::FromStr;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS users (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    email TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('admin','member')),
    password_hash TEXT,
    invite_token_hash TEXT,
    created_at INTEGER NOT NULL,
    last_login INTEGER
);
CREATE TABLE IF NOT EXISTS sessions (
    token_hash TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS networks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    tag TEXT NOT NULL UNIQUE,
    full_tunnel INTEGER NOT NULL DEFAULT 0,
    exit_node TEXT,
    created_by INTEGER REFERENCES users(id) ON DELETE SET NULL,
    created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS network_members (
    network_id INTEGER NOT NULL REFERENCES networks(id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    PRIMARY KEY (network_id, user_id)
);
CREATE TABLE IF NOT EXISTS network_subnets (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    network_id INTEGER NOT NULL REFERENCES networks(id) ON DELETE CASCADE,
    cidr TEXT NOT NULL UNIQUE,
    created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS clients (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    network_id INTEGER NOT NULL REFERENCES networks(id) ON DELETE CASCADE,
    owner_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    preauth_key_id TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS audit (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ts INTEGER NOT NULL,
    actor TEXT NOT NULL,
    event TEXT NOT NULL,
    details TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS password_resets (
    token_hash TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS login_failures (
    email TEXT PRIMARY KEY,
    count INTEGER NOT NULL,
    since INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS samples (
    ts INTEGER PRIMARY KEY,
    online INTEGER NOT NULL,
    total INTEGER NOT NULL
);
"#;

pub async fn connect(path: &str) -> anyhow::Result<SqlitePool> {
    let opts = SqliteConnectOptions::from_str(&format!("sqlite://{path}"))?
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal);
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(opts)
        .await?;
    migrate(&pool).await?;
    Ok(pool)
}

/// In-memory database for tests. A single connection keeps the data alive.
pub async fn connect_memory() -> anyhow::Result<SqlitePool> {
    let opts = SqliteConnectOptions::from_str("sqlite::memory:")?.foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(opts)
        .await?;
    migrate(&pool).await?;
    Ok(pool)
}

/// Columns added after the first release. SQLite has no `ADD COLUMN IF NOT EXISTS`.
const ADDED_COLUMNS: &[(&str, &str, &str)] = &[("users", "invite_expires_at", "INTEGER")];

async fn migrate(pool: &SqlitePool) -> anyhow::Result<()> {
    sqlx::raw_sql(SCHEMA).execute(pool).await?;
    for (table, column, kind) in ADDED_COLUMNS {
        let exists: Option<i64> = sqlx::query_scalar(&format!(
            "SELECT 1 FROM pragma_table_info('{table}') WHERE name = ?"
        ))
        .bind(column)
        .fetch_optional(pool)
        .await?;
        if exists.is_none() {
            sqlx::query(&format!("ALTER TABLE {table} ADD COLUMN {column} {kind}"))
                .execute(pool)
                .await?;
        }
    }
    Ok(())
}

/// Deletes expired sessions, reset links and old login-failure counters.
pub async fn cleanup(pool: &SqlitePool, failure_window_secs: i64) -> Result<(), sqlx::Error> {
    let now = now();
    sqlx::query("DELETE FROM sessions WHERE expires_at <= ?")
        .bind(now)
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM password_resets WHERE expires_at <= ?")
        .bind(now)
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM login_failures WHERE since <= ?")
        .bind(now - failure_window_secs)
        .execute(pool)
        .await?;
    Ok(())
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub async fn audit(pool: &SqlitePool, actor: &str, event: &str, details: &str) {
    let res = sqlx::query("INSERT INTO audit (ts, actor, event, details) VALUES (?, ?, ?, ?)")
        .bind(now())
        .bind(actor)
        .bind(event)
        .bind(details)
        .execute(pool)
        .await;
    if let Err(e) = res {
        tracing::error!(error = %e, "could not write audit entry");
    }
}

pub async fn get_setting(pool: &SqlitePool, key: &str) -> Option<String> {
    sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key = ?")
        .bind(key)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
}

pub async fn set_setting(pool: &SqlitePool, key: &str, value: &str) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value")
        .bind(key)
        .bind(value)
        .execute(pool)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn cleanup_removes_only_expired_rows() {
        let pool = connect_memory().await.unwrap();
        sqlx::query(
            "INSERT INTO users (email, name, role, created_at) VALUES ('a@b.co', 'a', 'admin', 0)",
        )
        .execute(&pool)
        .await
        .unwrap();
        for (token, exp) in [("old", now() - 10), ("new", now() + 1000)] {
            sqlx::query("INSERT INTO sessions (token_hash, user_id, expires_at) VALUES (?, 1, ?)")
                .bind(token)
                .bind(exp)
                .execute(&pool)
                .await
                .unwrap();
            sqlx::query(
                "INSERT INTO password_resets (token_hash, user_id, expires_at) VALUES (?, 1, ?)",
            )
            .bind(token)
            .bind(exp)
            .execute(&pool)
            .await
            .unwrap();
        }
        sqlx::query(
            "INSERT INTO login_failures (email, count, since) VALUES ('x', 3, ?), ('y', 3, ?)",
        )
        .bind(now() - 3600)
        .bind(now())
        .execute(&pool)
        .await
        .unwrap();
        cleanup(&pool, 900).await.unwrap();
        let sessions: Vec<String> = sqlx::query_scalar("SELECT token_hash FROM sessions")
            .fetch_all(&pool)
            .await
            .unwrap();
        let resets: Vec<String> = sqlx::query_scalar("SELECT token_hash FROM password_resets")
            .fetch_all(&pool)
            .await
            .unwrap();
        let failures: Vec<String> = sqlx::query_scalar("SELECT email FROM login_failures")
            .fetch_all(&pool)
            .await
            .unwrap();
        assert_eq!(sessions, vec!["new"]);
        assert_eq!(resets, vec!["new"]);
        assert_eq!(failures, vec!["y"]);
    }

    #[tokio::test]
    async fn migration_adds_columns_to_old_databases() {
        let opts = SqliteConnectOptions::from_str("sqlite::memory:").unwrap();
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .unwrap();
        // The users table as it was in the first release.
        sqlx::raw_sql(
            "CREATE TABLE users (id INTEGER PRIMARY KEY AUTOINCREMENT, email TEXT NOT NULL UNIQUE, name TEXT NOT NULL, \
             role TEXT NOT NULL, password_hash TEXT, invite_token_hash TEXT, created_at INTEGER NOT NULL, last_login INTEGER)",
        )
        .execute(&pool)
        .await
        .unwrap();
        migrate(&pool).await.unwrap();
        migrate(&pool).await.unwrap(); // idempotent
        let found: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM pragma_table_info('users') WHERE name = 'invite_expires_at'",
        )
        .fetch_optional(&pool)
        .await
        .unwrap();
        assert!(found.is_some());
    }
}
