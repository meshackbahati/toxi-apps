//! Settings from the environment. `BW_DEMO=1` is the public demo profile.

pub fn env_or(key: &str, fallback: &str) -> String {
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
    pub db_url: String,
    pub root: String,
    pub uploads: String,
    pub host: String,
    pub port: u16,
    pub h2_port: u16,
    pub tls_port: u16,
    pub h3_port: u16,
    pub workers: usize,
    pub skip_h2: bool,
    pub skip_tls: bool,
    pub cert: String,
    pub key: String,
    pub limits: Limits,
}

#[derive(Clone, Debug)]
pub struct Limits {
    pub demo: bool,
    pub probes: bool,
    pub secure_cookie: bool,
    pub max_users: i64,
    pub max_boards: i64,
    pub max_notes_per_board: i64,
    pub max_uploads: i64,
    pub upload_bytes: usize,
    pub note_len: usize,
    pub name_len: usize,
    pub writes_per_minute: u32,
    pub auth_per_minute: u32,
    pub max_sockets: usize,
    pub session_days: i64,
    /// Wipe everything daily at this UTC hour. None keeps data forever.
    pub reset_hour: Option<u32>,
}

impl Limits {
    pub fn new(demo: bool) -> Self {
        Self {
            demo,
            probes: env_or("BW_PROBES", if demo { "0" } else { "1" }) == "1",
            secure_cookie: env_or("BW_SECURE_COOKIE", "0") == "1",
            max_users: env_num("BW_MAX_USERS", if demo { 500 } else { i64::MAX }),
            max_boards: env_num("BW_MAX_BOARDS", if demo { 40 } else { i64::MAX }),
            max_notes_per_board: env_num("BW_MAX_NOTES", if demo { 200 } else { 10_000 }),
            max_uploads: env_num("BW_MAX_UPLOADS", if demo { 300 } else { i64::MAX }),
            upload_bytes: env_num("BW_UPLOAD_BYTES", if demo { 2 << 20 } else { 10 << 20 }),
            note_len: 500,
            name_len: 60,
            writes_per_minute: env_num("BW_WRITES_PER_MINUTE", if demo { 30 } else { 10_000 }),
            auth_per_minute: env_num("BW_AUTH_PER_MINUTE", if demo { 10 } else { 1_000 }),
            max_sockets: env_num("BW_MAX_SOCKETS", if demo { 300 } else { 100_000 }),
            session_days: env_num("BW_SESSION_DAYS", 7),
            reset_hour: std::env::var("BW_RESET_UTC_HOUR")
                .ok()
                .and_then(|v| v.parse().ok())
                .or(if demo { Some(3) } else { None }),
        }
    }
}

pub fn load() -> Settings {
    let root = env_or("BW_ROOT", env!("CARGO_MANIFEST_DIR"));
    Settings {
        db_url: env_or("DATABASE_URL", "sqlite://boardwalk.db?mode=rwc"),
        host: env_or("BW_HOST", "127.0.0.1"),
        port: env_num("BW_PORT", 9750),
        h2_port: env_num("BW_H2_PORT", 9751),
        tls_port: env_num("BW_TLS_PORT", 9752),
        h3_port: env_num("BW_H3_PORT", env_num("BW_TLS_PORT", 9752)),
        workers: env_num("BW_WORKERS", 4),
        skip_h2: env_or("BW_SKIP_H2", "0") == "1",
        skip_tls: env_or("BW_SKIP_TLS", "0") == "1",
        cert: env_or("BW_CERT", &format!("{root}/certs/cert.pem")),
        key: env_or("BW_KEY", &format!("{root}/certs/key.pem")),
        limits: Limits::new(env_or("BW_DEMO", "0") == "1"),
        uploads: env_or("BW_UPLOADS", &format!("{root}/uploads")),
        root,
    }
}
