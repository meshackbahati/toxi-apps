use std::sync::Arc;
use std::time::Instant;

use toxi::db::DbPool;
use toxi::middleware::{RateLimitConfig, RateLimiter};
use toxi::realtime::WebSocketManager;
use toxi::template::{StaticFiles, TemplateContext};

use crate::config::Limits;

pub struct AppState {
    pub db: DbPool,
    pub hub: Arc<WebSocketManager>,
    pub templates: TemplateContext,
    pub assets: StaticFiles,
    pub uploads: StaticFiles,
    pub upload_dir: String,
    pub started: Instant,
    pub limits: Limits,
    pub writes: RateLimiter,
    pub auth: RateLimiter,
}

fn limiter(per_minute: u32) -> RateLimiter {
    RateLimiter::new(RateLimitConfig {
        requests_per_minute: per_minute,
        requests_per_hour: Some(per_minute.saturating_mul(10)),
    })
}

impl AppState {
    pub fn new(db: DbPool, root: &str, upload_dir: &str, limits: Limits) -> Self {
        let upload_dir = upload_dir.to_string();
        Self {
            db,
            hub: Arc::new(WebSocketManager::new()),
            templates: TemplateContext::new(format!("{root}/templates")),
            assets: StaticFiles::new(format!("{root}/static"), Some("/static".to_string())),
            // uploads are many and small; keep the in-memory cache modest
            uploads: StaticFiles::new(upload_dir.clone(), Some("/files".to_string()))
                .with_cache_budget(8 << 20),
            upload_dir,
            started: Instant::now(),
            writes: limiter(limits.writes_per_minute),
            auth: limiter(limits.auth_per_minute),
            limits,
        }
    }
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
