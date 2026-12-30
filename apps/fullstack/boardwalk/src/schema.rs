//! Tables, created on boot, plus the nightly wipe the demo runs.

use toxi::db::{Database, DatabaseType, DbPool};
use toxi::prelude::*;

use crate::state::{now_ms, AppState};

const TABLES: &[&str] = &[
    "users (
        id {ID},
        username TEXT NOT NULL UNIQUE,
        pass_hash TEXT NOT NULL,
        created_at BIGINT NOT NULL)",
    "sessions (
        token TEXT PRIMARY KEY,
        user_id BIGINT NOT NULL,
        created_at BIGINT NOT NULL)",
    "boards (
        id {ID},
        owner_id BIGINT NOT NULL,
        name TEXT NOT NULL,
        created_at BIGINT NOT NULL)",
    "notes (
        id {ID},
        board_id BIGINT NOT NULL,
        user_id BIGINT NOT NULL,
        author TEXT NOT NULL,
        body TEXT NOT NULL,
        created_at BIGINT NOT NULL)",
    "uploads (
        id {ID},
        board_id BIGINT NOT NULL,
        user_id BIGINT NOT NULL,
        original TEXT NOT NULL,
        stored TEXT NOT NULL,
        bytes BIGINT NOT NULL,
        created_at BIGINT NOT NULL)",
];

fn fail(e: impl std::fmt::Display) -> Error {
    Error::InternalServerError(format!("migration: {e}"))
}

pub async fn migrate(db: &DbPool) -> Result<()> {
    // the one spelling SQLite and Postgres disagree on
    let id = match db.db_type() {
        DatabaseType::Sqlite => "INTEGER PRIMARY KEY AUTOINCREMENT",
        _ => "BIGSERIAL PRIMARY KEY",
    };
    for t in TABLES {
        let sql = format!("CREATE TABLE IF NOT EXISTS {}", t.replace("{ID}", id));
        db.execute(&sql).await.map_err(fail)?;
    }
    for idx in [
        "CREATE INDEX IF NOT EXISTS notes_board_idx ON notes (board_id)",
        "CREATE INDEX IF NOT EXISTS uploads_board_idx ON uploads (board_id)",
    ] {
        db.execute(idx).await.map_err(fail)?;
    }
    seed(db).await
}

/// A board to land on, so the demo is never empty.
async fn seed(db: &DbPool) -> Result<()> {
    let row = db
        .fetch_one_sql(toxi::db::query("SELECT count(*) AS n FROM boards"))
        .await
        .map_err(Error::internal)?;
    let n = row.map(|r| r.get::<i64, _>("n")).unwrap_or(0);
    if n == 0 {
        db.execute_sql(
            toxi::db::query("INSERT INTO boards (owner_id, name, created_at) VALUES (?, ?, ?)")
                .bind(0i64)
                .bind("Welcome")
                .bind(now_ms()),
        )
        .await
        .map_err(Error::internal)?;
    }
    Ok(())
}

/// Delete every row and every uploaded file, then seed again.
pub async fn wipe(st: &AppState) -> Result<()> {
    for t in ["sessions", "notes", "uploads", "boards", "users"] {
        st.db
            .execute(&format!("DELETE FROM {t}"))
            .await
            .map_err(Error::internal)?;
    }
    if let Ok(mut dir) = tokio::fs::read_dir(&st.upload_dir).await {
        while let Ok(Some(entry)) = dir.next_entry().await {
            let _ = tokio::fs::remove_file(entry.path()).await;
        }
    }
    seed(&st.db).await
}

/// Seconds from `now` until the next `hour`:00 UTC.
pub fn secs_until(hour: u32, now: u64) -> u64 {
    let day = 86_400;
    let target = u64::from(hour % 24) * 3600;
    let into_day = now % day;
    if into_day < target {
        target - into_day
    } else {
        day - into_day + target
    }
}

pub fn spawn_nightly_wipe(st: std::sync::Arc<AppState>) {
    let Some(hour) = st.limits.reset_hour else { return };
    tokio::spawn(async move {
        loop {
            let now = (now_ms() / 1000) as u64;
            tokio::time::sleep(std::time::Duration::from_secs(secs_until(hour, now))).await;
            match wipe(&st).await {
                Ok(()) => log::info!("demo data wiped"),
                Err(e) => log::error!("wipe failed: {e}"),
            }
            st.writes.cleanup().await;
            st.auth.cleanup().await;
        }
    });
}
