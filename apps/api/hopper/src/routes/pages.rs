use std::sync::atomic::Ordering;

use toxi::prelude::*;
use toxi::template::Context;

use crate::state::AppState;

const APP_JS: &str = include_str!("../../public/app.js");
const APP_CSS: &str = include_str!("../../public/app.css");

pub async fn dashboard(State(st): State<AppState>) -> Result<Response> {
    let c = &st.core.counters;
    let mut ctx = Context::new();
    ctx.set("accepted", c.accepted.load(Ordering::Relaxed));
    ctx.set("ran", c.ran.load(Ordering::Relaxed));
    ctx.set("failed", c.failed.load(Ordering::Relaxed));
    ctx.set("dead", c.dead.load(Ordering::Relaxed));
    ctx.set("demo", st.limits.demo);
    ctx.set("max_grind_ms", st.limits.max_grind_ms);
    let html = st
        .templates
        .render("dashboard.html", &ctx)
        .map_err(|e| Error::InternalServerError(format!("render: {e}")))?;
    Ok(Response::html(html))
}

pub async fn app_js() -> Result<Response> {
    Ok(Response::stream("text/javascript; charset=utf-8", Body::from(APP_JS)))
}

pub async fn app_css() -> Result<Response> {
    Ok(Response::stream("text/css; charset=utf-8", Body::from(APP_CSS)))
}
