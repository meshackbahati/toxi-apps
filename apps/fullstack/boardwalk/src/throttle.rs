//! Who is asking, for rate limits. Behind the demo's proxy that is the last
//! X-Forwarded-For hop, which the proxy wrote itself.

use toxi::prelude::*;
use toxi::middleware::RateLimiter;

use crate::error::BoardError;

pub struct ClientIp(pub String);

impl FromRequest for ClientIp {
    async fn from_request(req: &mut Request) -> Result<Self> {
        let h = req.headers();
        let ip = h
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit(',').next())
            .or_else(|| h.get("x-real-ip").and_then(|v| v.to_str().ok()))
            .map(|v| v.trim().to_string())
            .unwrap_or_else(|| "direct".to_string());
        Ok(ClientIp(ip))
    }
}

pub async fn check(limiter: &RateLimiter, ip: &ClientIp, what: &str) -> Result<(), BoardError> {
    if limiter.check(&ip.0, what).await {
        Ok(())
    } else {
        Err(BoardError::TooFast)
    }
}
