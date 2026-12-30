mod admin;
mod jobs;
mod pages;

pub use admin::trim_dlq;

use toxi::openapi::OpenApiExt;
use toxi::Router;

pub fn register(router: &mut Router) {
    router.get("/", pages::dashboard);
    router.get("/app.js", pages::app_js);
    router.get("/app.css", pages::app_css);

    router.post("/v1/jobs", jobs::submit);
    router.post("/v1/jobs/stream", jobs::submit_stream);
    router.get("/v1/jobs/:id", jobs::job_status);
    router.get("/v1/jobs/:id/events", jobs::job_events);
    router.get("/v1/stats", admin::stats);
    router.get("/v1/dlq", admin::dlq);
    router.post("/v1/dlq/:id/retry", admin::dlq_retry);
    router.get("/v1/export", admin::export);
    router.get("/healthz", admin::healthz);

    // after the routes: the document is written from what is registered
    router
        .openapi("/openapi.json")
        .title("Hopper")
        .version("0.1.0")
        .docs_ui("/docs");
}
