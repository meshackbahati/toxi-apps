//! Hopper: jobs go in over HTTP, a worker pool runs them off a Postgres
//! queue, failures retry and end in a dead letter queue, and progress
//! comes back as server-sent events.

mod config;
mod jobs;
mod routes;
mod runner;
mod state;
mod throttle;

#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::time::Duration;

use toxi::db::sqlx::postgres::PgPoolOptions;
use toxi::middleware::{RateLimitConfig, RateLimiter};
use toxi::prelude::*;
use toxi::queue::PostgresBackend;
use toxi::template::TemplateContext;

use state::{AppState, Core};

pub fn build_router(st: AppState) -> Router {
    let mut router = Router::new();
    router.with_state(st);
    routes::register(&mut router);
    router
}

pub fn limiter(per_minute: u32) -> Arc<RateLimiter> {
    Arc::new(RateLimiter::new(RateLimitConfig {
        requests_per_minute: per_minute,
        requests_per_hour: Some(per_minute.saturating_mul(20)),
    }))
}

/// Puts back jobs a dead worker left running, and trims old dead letters.
fn spawn_sweeper(st: AppState) {
    tokio::spawn(async move {
        loop {
            // longer than the slowest job, or a live one gets handed out twice
            match st.core.queue.reclaim(Duration::from_secs(120)).await {
                Ok(0) => {}
                Ok(n) => log::warn!("reclaimed {n} stranded jobs"),
                Err(e) => log::warn!("reclaim: {e}"),
            }
            let trimmed = routes::trim_dlq(&st).await;
            if trimmed > 0 {
                log::info!("trimmed {trimmed} old dead letters");
            }
            st.limiter.cleanup().await;
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    });
}

#[tokio::main]
async fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let cfg = config::load();

    let pool = PgPoolOptions::new()
        .max_connections(cfg.db_pool)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&cfg.db)
        .await
        .map_err(|e| Error::InternalServerError(format!("db connect: {e}")))?;
    let backend = PostgresBackend::new(pool.clone(), &cfg.table)
        .await
        .map_err(|e| Error::InternalServerError(format!("queue init: {e}")))?;
    let core = Core::new(Arc::new(Queue::new(Arc::new(backend))));

    let templates = Arc::new(TemplateContext::new(cfg.templates.clone()));
    // fail at boot, not on the first page view
    templates
        .reload()
        .map_err(|e| Error::InternalServerError(format!("templates: {e}")))?;

    let st = AppState {
        core: core.clone(),
        pool,
        table: cfg.table.clone(),
        limits: Arc::new(cfg.limits.clone()),
        limiter: limiter(cfg.limits.writes_per_minute),
        templates,
    };

    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
    let workers = tokio::spawn(
        runner::Runner::new(core, cfg.workers, Duration::from_millis(200)).run(stop_rx),
    );
    spawn_sweeper(st.clone());

    log::info!(
        "hopper on {}:{}, {} workers, table {}, demo {}",
        cfg.host, cfg.port, cfg.workers, cfg.table, cfg.limits.demo
    );
    let mut server = Server::new(build_router(st)).with_body_limit(cfg.limits.body_limit);
    if cfg.http2_only {
        server = server.with_http_version(HttpVersion::Http2);
    }
    let served = server.listen((cfg.host.as_str(), cfg.port)).await;

    let _ = stop_tx.send(true);
    let _ = tokio::time::timeout(Duration::from_secs(20), workers).await;
    served
}
