pub mod messages;
pub mod nodes;
pub mod settings;
pub mod telemetry;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;
use std::str::FromStr;

use crate::error::AppResult;

const MIGRATION_SQL: &str = include_str!("../../migrations/001_initial.sql");

pub async fn init_db(path: &str) -> AppResult<SqlitePool> {
    let options = SqliteConnectOptions::from_str(&format!("sqlite:{}", path))
        .map_err(|e| crate::error::AppError::Db(e))?
        .create_if_missing(true);

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    // Enable WAL mode
    sqlx::query("PRAGMA journal_mode=WAL")
        .execute(&pool)
        .await?;

    // Run migrations using sqlx's raw execute which handles multiple statements
    sqlx::raw_sql(MIGRATION_SQL).execute(&pool).await?;

    tracing::info!("Database initialized at {}", path);
    Ok(pool)
}
