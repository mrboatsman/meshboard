pub mod channels;
pub mod links;
pub mod messages;
pub mod nodes;
pub mod packets;
pub mod positions;
pub mod settings;
pub mod telemetry;
pub mod tokens;
pub mod traceroutes;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;
use std::str::FromStr;

use crate::error::AppResult;

pub async fn init_db(path: &str) -> AppResult<SqlitePool> {
    let options = SqliteConnectOptions::from_str(&format!("sqlite:{}", path))
        .map_err(crate::error::AppError::Db)?
        .create_if_missing(true);

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    // Enable WAL mode for concurrent reads during writes
    sqlx::query("PRAGMA journal_mode=WAL")
        .execute(&pool)
        .await?;

    // Run all pending migrations from the migrations/ directory.
    // sqlx tracks applied migrations in the `_sqlx_migrations` table.
    // Only unapplied migrations are executed.
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .map_err(|e| crate::error::AppError::Db(sqlx::Error::Migrate(Box::new(e))))?;

    tracing::info!("Database initialized at {path}");
    Ok(pool)
}
