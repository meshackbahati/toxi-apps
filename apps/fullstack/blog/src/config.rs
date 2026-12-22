//! App settings from `toxi.toml`, `.env`, and OS env, in that order.

use toxi::config::Config;
use toxi_core::{Error, Result};

/// Resolved settings for the blog.
pub struct Settings {
    pub host: String,
    pub port: u16,
    pub db_url: String,
    pub jwt_secret: String,
}

/// Load settings. `Config::load` merges `toxi.toml`, `.env`, and the
/// environment; every value below comes through it, including secrets.
pub fn load() -> Result<Settings> {
    let config =
        Config::load().map_err(|e| Error::InternalServerError(format!("config: {e}")))?;
    Ok(Settings {
        host: config.server.host.clone(),
        port: config.server.port,
        db_url: config.database.url.clone(),
        jwt_secret: jwt_secret(&config)?,
    })
}

/// The signing key. A development default is a convenience locally and a
/// published secret anywhere else, so production has to set it.
fn jwt_secret(config: &Config) -> Result<String> {
    match config.var("BLOG_JWT") {
        Some(secret) => Ok(secret),
        None if config.is_production() => Err(Error::InternalServerError(
            "BLOG_JWT is not set".to_string(),
        )),
        None => Ok("blog-dev-secret".to_string()),
    }
}
