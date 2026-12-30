use std::sync::Arc;
use std::time::Duration;

use toxi::prelude::*;
use toxi::queue::job::JobWrapper;
use toxi_testing::{test_router, TestRequest, TestResponse};

use crate::config::Limits;
use crate::jobs::{Submit, Task};
use crate::runner::Runner;
use crate::state::{AppState, Core};

fn demo_limits() -> Limits {
    Limits::new(true)
}

fn parse(body: &str) -> Submit {
    serde_json::from_str(body).unwrap()
}

#[test]
fn demo_limits_refuse_what_a_public_box_should_not_run() {
    let l = demo_limits();
    assert!(parse(r#"{"kind":"grind","ms":1000,"label":"ok"}"#).check(&l).is_ok());
    assert!(parse(r#"{"kind":"grind","ms":999999,"label":"long"}"#).check(&l).is_err());
    assert!(parse(r#"{"kind":"deliver","url":"http://10.0.0.1/","body":"{}"}"#).check(&l).is_err());
    assert!(parse(r#"{"kind":"sweep","cron":"0 * * * * *"}"#).check(&l).is_err());
    assert!(parse(r#"{"kind":"sweep","delay_secs":3600}"#).check(&l).is_err());
    assert!(parse(r#"{"kind":"flaky","fail_times":50,"token":"t"}"#).check(&l).is_err());
}

#[test]
fn an_unknown_kind_does_not_parse() {
    assert!(serde_json::from_str::<Submit>(r#"{"kind":"rm -rf"}"#).is_err());
}

async fn next(core: &Core) -> JobWrapper {
    for _ in 0..50 {
        if let Some(j) = core.queue.dequeue().await.unwrap() {
            return j;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("nothing came off the queue");
}

#[tokio::test]
async fn a_grind_job_reports_progress_then_finishes() {
    let core = Core::new(Arc::new(Queue::memory()));
    let mut rx = core.events.subscribe();
    let runner = Runner::new(core.clone(), 1, Duration::from_millis(10));
    let job = parse(r#"{"kind":"grind","ms":40,"label":"r"}"#).wrap().unwrap();
    let id = core.queue.enqueue(job).await.unwrap();

    runner.handle(next(&core).await).await;

    let mut kinds = Vec::new();
    while let Ok(ev) = rx.try_recv() {
        assert_eq!(ev.job_id, id);
        kinds.push(ev.kind);
    }
    assert_eq!(kinds, ["started", "progress", "progress", "progress", "progress", "done"]);
    assert_eq!(core.finished(&id).unwrap().kind, "done");
}

#[tokio::test]
async fn a_flaky_job_retries_then_succeeds() {
    let core = Core::new(Arc::new(Queue::memory()));
    let runner = Runner::new(core.clone(), 1, Duration::from_millis(10));
    let job = parse(r#"{"kind":"flaky","fail_times":1,"token":"t"}"#).wrap().unwrap();
    let id = core.queue.enqueue(job).await.unwrap();

    runner.handle(next(&core).await).await;
    assert!(core.finished(&id).is_none());
    // the retry is scheduled a second out
    runner.handle(next(&core).await).await;
    assert_eq!(core.finished(&id).unwrap().kind, "done");
}

#[tokio::test]
async fn an_undecodable_payload_goes_straight_to_the_dead_letter_queue() {
    let core = Core::new(Arc::new(Queue::memory()));
    let runner = Runner::new(core.clone(), 1, Duration::from_millis(10));
    let mut job = JobWrapper::new(&Task::Sweep).unwrap();
    job.payload = json!({ "kind": "gone" });
    core.queue.enqueue(job).await.unwrap();

    runner.handle(next(&core).await).await;
    assert_eq!(core.queue.list_dead_letter().await.unwrap().len(), 1);
}

// The rest needs Postgres. CI runs one; locally, point HOPPER_TEST_DB at yours.
async fn pg_state() -> Option<AppState> {
    let url = std::env::var("HOPPER_TEST_DB").ok()?;
    let pool = toxi::db::sqlx::postgres::PgPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .expect("HOPPER_TEST_DB is set but unreachable");
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let table = format!("hopper_test_{}_{n}", std::process::id());
    let backend = toxi::queue::PostgresBackend::new(pool.clone(), &table).await.unwrap();
    let templates = Arc::new(toxi::template::TemplateContext::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/templates"
    )));
    Some(AppState {
        core: Core::new(Arc::new(Queue::new(Arc::new(backend)))),
        pool,
        table,
        limits: Arc::new(demo_limits()),
        limiter: crate::limiter(1000),
        templates,
    })
}

async fn call(st: &AppState, req: TestRequest) -> Result<TestResponse> {
    let mut server = test_router(crate::build_router(st.clone()));
    Ok(TestResponse::from_toxi_response(server.call(req.build_toxi()).await?).await)
}

#[tokio::test]
async fn over_http_a_job_is_queued_run_and_watched() {
    let Some(st) = pg_state().await else {
        eprintln!("HOPPER_TEST_DB not set, skipping");
        return;
    };
    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
    let workers = tokio::spawn(Runner::new(st.core.clone(), 2, Duration::from_millis(20)).run(stop_rx));

    let res = call(&st, TestRequest::post("/v1/jobs").json(&json!({"kind":"grind","ms":400,"label":"t"})))
        .await
        .unwrap();
    res.assert_success();
    let id = res.json::<serde_json::Value>().unwrap()["id"].as_str().unwrap().to_string();

    // the stream ends on its own once the job is done
    let events = call(&st, TestRequest::get(format!("/v1/jobs/{id}/events"))).await.unwrap();
    assert_eq!(events.header("content-type"), Some("text/event-stream"));
    let text = events.text().unwrap();
    assert!(text.contains("event: status"), "{text}");
    assert!(text.contains("event: done"), "{text}");

    let status = call(&st, TestRequest::get(format!("/v1/jobs/{id}"))).await.unwrap();
    assert_eq!(status.json::<serde_json::Value>().unwrap()["status"], "done");

    let bad = call(&st, TestRequest::post("/v1/jobs").json(&json!({"kind":"grind","ms":99999999,"label":"t"}))).await;
    assert!(bad.is_err());

    for path in ["/", "/v1/stats", "/v1/dlq", "/healthz", "/openapi.json", "/v1/export?rows=5"] {
        call(&st, TestRequest::get(path)).await.unwrap().assert_success();
    }

    let _ = stop_tx.send(true);
    let _ = workers.await;
    for t in [st.table.clone(), format!("{}_dlq", st.table)] {
        let _ = toxi::db::sqlx::query(&format!("DROP TABLE IF EXISTS {t}")).execute(&st.pool).await;
    }
}

#[tokio::test]
async fn bulk_submit_stops_at_the_line_cap() {
    let Some(st) = pg_state().await else {
        eprintln!("HOPPER_TEST_DB not set, skipping");
        return;
    };
    let line = r#"{"kind":"grind","ms":1,"label":"b"}"#;
    let ok = call(&st, TestRequest::post("/v1/jobs/stream").body(format!("{line}\n{line}\nnot json\n")))
        .await
        .unwrap();
    assert_eq!(ok.json::<serde_json::Value>().unwrap(), json!({"enqueued": 2, "rejected": 1}));

    let many = format!("{line}\n").repeat(st.limits.max_bulk_lines as usize + 1);
    assert!(call(&st, TestRequest::post("/v1/jobs/stream").body(many)).await.is_err());

    for t in [st.table.clone(), format!("{}_dlq", st.table)] {
        let _ = toxi::db::sqlx::query(&format!("DROP TABLE IF EXISTS {t}")).execute(&st.pool).await;
    }
}
