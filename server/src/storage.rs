use std::path::Path;
use std::str::FromStr;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use crate::config::DatabaseConfig;
use crate::error::Result;

#[derive(Debug, Clone)]
pub struct SqliteDatabase {
    pool: SqlitePool,
}

impl SqliteDatabase {
    pub async fn open(config: &DatabaseConfig) -> Result<Self> {
        let options = match config {
            DatabaseConfig::Path(path) => path_options(path)?,
            DatabaseConfig::InMemory => SqliteConnectOptions::from_str("sqlite::memory:")?,
        }
        .create_if_missing(true)
        .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(match config {
                DatabaseConfig::InMemory => 1,
                DatabaseConfig::Path(_) => 8,
            })
            .connect_with(options)
            .await?;
        let database = Self { pool };

        database.initialize_schema().await?;

        Ok(database)
    }

    pub async fn in_memory() -> Result<Self> {
        Self::open(&DatabaseConfig::InMemory).await
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    async fn initialize_schema(&self) -> Result<()> {
        initialize_schema(&self.pool).await
    }
}

fn path_options(path: &Path) -> Result<SqliteConnectOptions> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }

    Ok(SqliteConnectOptions::new().filename(path))
}

async fn initialize_schema(pool: &SqlitePool) -> Result<()> {
    let statements = [
        r#"
        PRAGMA foreign_keys = ON
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS accounts (
            id TEXT PRIMARY KEY,
            display_name TEXT NOT NULL,
            account_type TEXT NOT NULL DEFAULT 'user',
            created_at_ms INTEGER NOT NULL,
            disabled_at_ms INTEGER
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS device_keys (
            id TEXT PRIMARY KEY,
            account_id TEXT NOT NULL,
            public_key BLOB NOT NULL,
            fingerprint TEXT NOT NULL,
            created_at_ms INTEGER NOT NULL,
            revoked_at_ms INTEGER,
            FOREIGN KEY(account_id) REFERENCES accounts(id) ON DELETE CASCADE
        )
        "#,
        r#"
        CREATE UNIQUE INDEX IF NOT EXISTS idx_device_keys_active_primary
            ON device_keys(account_id)
            WHERE revoked_at_ms IS NULL
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS messages (
            sequence INTEGER PRIMARY KEY AUTOINCREMENT,
            id TEXT UNIQUE,
            topic_id TEXT NOT NULL,
            target_bot_account_id TEXT,
            sender_account_id TEXT NOT NULL,
            body TEXT NOT NULL,
            created_at_ms INTEGER NOT NULL
        )
        "#,
    ];

    for statement in statements {
        sqlx::query(statement).execute(pool).await?;
    }

    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_messages_topic_sequence
            ON messages(topic_id, sequence)
        "#,
    )
    .execute(pool)
    .await?;

    Ok(())
}
