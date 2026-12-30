//! Per-client write limits. The app sits behind a proxy on the demo, so
//! the client is the last X-Forwarded-For hop the proxy wrote.

use toxi::prelude::*;

use crate::state::AppState;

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

pub async fn check(st: &AppState, ip: &ClientIp, what: &str) -> Result<()> {
    if st.limiter.check(&ip.0, what).await {
        Ok(())
    } else {
        Err(Error::RateLimited("slow down, try again in a minute".into()))
    }
}
