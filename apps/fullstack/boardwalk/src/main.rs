//! Boardwalk: a shared sticky-note board on Toxi. Accounts and sessions,
//! REST over SQLite or Postgres, live updates over WebSocket, image
//! uploads served back as static files.

mod auth;
mod config;
mod error;
mod listeners;
mod routes;
mod schema;
mod state;
mod throttle;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use toxi::db::{DbPool, PoolOptions};
use toxi::prelude::*;

use state::AppState;

pub async fn boot(cfg: &config::Settings, max_conns: u32) -> Result<Arc<AppState>> {
    let mut opts = PoolOptions::default().with_retries(5, std::time::Duration::from_secs(1));
    opts.max_connections = max_conns;
    let pool = DbPool::connect_with_options(&cfg.db_url, opts)
        .await
        .map_err(|e| Error::InternalServerError(format!("database: {e}")))?;
    schema::migrate(&pool).await?;
    tokio::fs::create_dir_all(&cfg.uploads)
        .await
        .map_err(Error::internal)?;
    Ok(Arc::new(AppState::new(pool, &cfg.root, &cfg.uploads, cfg.limits.clone())))
}

#[tokio::main]
async fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let cfg = config::load();
    let max_conns = config::env_or("BW_DB_POOL", "8").parse().unwrap_or(8);

    let st = boot(&cfg, max_conns).await?;
    schema::spawn_nightly_wipe(st.clone());
    let router = routes::build(st);
    listeners::spawn_extra(&cfg, &router);

    log::info!("boardwalk on {}:{}, demo {}", cfg.host, cfg.port, cfg.limits.demo);
    Server::new(router)
        .with_body_limit(cfg.limits.upload_bytes + (64 << 10))
        .with_body_idle_timeout(std::time::Duration::from_secs(15))
        .workers(cfg.workers)
        .listen((cfg.host.as_str(), cfg.port))
        .await
}
