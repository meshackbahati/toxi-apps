//! Everything comes from the environment, and everything has a default.

use std::time::Duration;

fn env_or(key: &str, fallback: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| fallback.to_string())
}

fn env_num<T: std::str::FromStr>(key: &str, fallback: T) -> T {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(fallback)
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub db: String,
    pub table: String,
    pub host: String,
    pub port: u16,
    pub workers: usize,
    pub db_pool: u32,
    pub http2_only: bool,
    pub templates: String,
    pub limits: Limits,
}

/// What a caller is allowed to ask for. `HOPPER_DEMO=1` is the public demo:
/// no outbound delivery, no cron, tighter caps.
#[derive(Clone, Debug)]
pub struct Limits {
    pub demo: bool,
    pub allow_deliver: bool,
    pub allow_cron: bool,
    pub max_grind_ms: u64,
    pub max_delay_secs: u64,
    pub max_fail_times: u32,
    pub max_pending: u64,
    pub max_bulk_lines: u64,
    pub max_export_rows: u64,
    pub body_limit: usize,
    pub writes_per_minute: u32,
    pub dlq_keep: Duration,
}

impl Limits {
    pub fn from_env() -> Self {
        Self::new(env_or("HOPPER_DEMO", "0") == "1")
    }

    pub fn new(demo: bool) -> Self {
        Self {
            demo,
            allow_deliver: env_or("HOPPER_DELIVER", if demo { "0" } else { "1" }) == "1",
            allow_cron: !demo,
            max_grind_ms: env_num("HOPPER_MAX_GRIND_MS", if demo { 20_000 } else { 600_000 }),
            max_delay_secs: env_num("HOPPER_MAX_DELAY_SECS", if demo { 60 } else { 86_400 }),
            max_fail_times: env_num("HOPPER_MAX_FAIL_TIMES", 9),
            max_pending: env_num("HOPPER_MAX_PENDING", if demo { 300 } else { 1_000_000 }),
            max_bulk_lines: env_num("HOPPER_MAX_BULK", if demo { 50 } else { 1_000_000 }),
            max_export_rows: env_num("HOPPER_MAX_EXPORT", if demo { 10_000 } else { 10_000_000 }),
            body_limit: env_num("HOPPER_BODY_LIMIT", if demo { 64 * 1024 } else { 64 * 1024 * 1024 }),
            writes_per_minute: env_num("HOPPER_WRITES_PER_MINUTE", if demo { 30 } else { 100_000 }),
            dlq_keep: Duration::from_secs(env_num("HOPPER_DLQ_KEEP_HOURS", 24u64) * 3600),
        }
    }
}

pub fn load() -> Settings {
    Settings {
        db: env_or("HOPPER_DB", "postgres://hop:hop@127.0.0.1:5432/hop"),
        table: env_or("HOPPER_TABLE", "hopper_jobs"),
        host: env_or("HOPPER_HOST", "127.0.0.1"),
        port: env_num("HOPPER_PORT", 9860),
        workers: env_num("HOPPER_WORKERS", 4),
        db_pool: env_num("HOPPER_DB_POOL", 8),
        http2_only: env_or("HOPPER_H2", "0") == "1",
        templates: env_or(
            "HOPPER_TEMPLATES",
            concat!(env!("CARGO_MANIFEST_DIR"), "/templates"),
        ),
        limits: Limits::from_env(),
    }
}
