use std::time::Duration;

use schemars::JsonSchema;
use tokio::sync::broadcast::error::RecvError;
use toxi::db::sqlx::{self, Row};
use toxi::prelude::*;

use crate::jobs::Submit;
use crate::state::{AppState, Counters};
use crate::throttle::{self, ClientIp};

#[derive(Serialize, JsonSchema)]
pub struct Accepted {
    pub id: String,
    pub kind: String,
}

#[derive(Serialize, JsonSchema)]
pub struct Bulk {
    pub enqueued: u64,
    pub rejected: u64,
}

#[derive(Serialize, JsonSchema)]
pub struct Status {
    pub id: String,
    pub status: String,
    pub attempts: i32,
    pub max_attempts: i32,
    pub error: Option<String>,
}

async fn room_left(st: &AppState) -> Result<()> {
    let pending = st.core.queue.count_pending().await.ok().flatten().unwrap_or(0);
    if pending >= st.limits.max_pending {
        return Err(Error::RateLimited("the queue is full, try again shortly".into()));
    }
    Ok(())
}

async fn enqueue(st: &AppState, submit: Submit) -> Result<Accepted> {
    submit.check(&st.limits).map_err(Error::Validation)?;
    let kind = submit.task.kind_name().to_string();
    let job = submit.wrap().map_err(Error::BadRequest)?;
    let id = st
        .core
        .queue
        .enqueue(job)
        .await
        .map_err(|e| Error::InternalServerError(format!("enqueue: {e}")))?;
    Counters::bump(&st.core.counters.accepted);
    st.core.emit(&id, "queued", &kind);
    Ok(Accepted { id, kind })
}

/// Enqueue a job
///
/// `kind` is one of `grind`, `flaky`, `sweep` or `deliver`. Any job takes
/// `delay_secs`, and `cron` where the server allows it.
pub async fn submit(
    State(st): State<AppState>,
    ip: ClientIp,
    Json(body): Json<Submit>,
) -> Result<Json<Accepted>> {
    throttle::check(&st, &ip, "submit").await?;
    room_left(&st).await?;
    Ok(Json(enqueue(&st, body).await?))
}

/// Enqueue many jobs from NDJSON, one per line, as the body arrives
pub async fn submit_stream(mut req: Request) -> Result<Json<Bulk>> {
    // a handler that takes the raw request takes nothing else, so pull
    // the extractors out by hand
    let State(st) = State::<AppState>::from_request(&mut req).await?;
    let ip = ClientIp::from_request(&mut req).await?;
    throttle::check(&st, &ip, "submit").await?;
    room_left(&st).await?;

    let (mut enqueued, mut rejected) = (0u64, 0u64);
    let mut pending = Vec::<u8>::new();
    let body = req.body_mut();
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|e| Error::BadRequest(format!("body: {e}")))?;
        let Some(chunk) = frame.data_ref() else { continue };
        pending.extend_from_slice(chunk);
        while let Some(nl) = pending.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = pending.drain(..=nl).collect();
            let line = line[..line.len() - 1].trim_ascii();
            if line.is_empty() {
                continue;
            }
            if enqueued + rejected >= st.limits.max_bulk_lines {
                return Err(Error::PayloadTooLarge(format!(
                    "at most {} lines per request",
                    st.limits.max_bulk_lines
                )));
            }
            let ok = match serde_json::from_slice::<Submit>(line) {
                Ok(s) => enqueue(&st, s).await.is_ok(),
                Err(_) => false,
            };
            if ok {
                enqueued += 1;
            } else {
                rejected += 1;
            }
        }
    }
    Ok(Json(Bulk { enqueued, rejected }))
}

async fn lookup(st: &AppState, id: &str) -> Result<Option<Status>> {
    let db = |e: sqlx::Error| Error::InternalServerError(format!("db: {e}"));
    let live = format!(
        "SELECT status, attempts, max_attempts FROM {} WHERE id = $1",
        st.table
    );
    if let Some(r) = sqlx::query(&live).bind(id).fetch_optional(&st.pool).await.map_err(db)? {
        return Ok(Some(Status {
            id: id.to_string(),
            status: r.get("status"),
            attempts: r.get("attempts"),
            max_attempts: r.get("max_attempts"),
            error: None,
        }));
    }
    let dead = format!("SELECT attempts, error FROM {}_dlq WHERE id = $1", st.table);
    if let Some(r) = sqlx::query(&dead).bind(id).fetch_optional(&st.pool).await.map_err(db)? {
        let attempts: i32 = r.get("attempts");
        return Ok(Some(Status {
            id: id.to_string(),
            status: "dead_letter".into(),
            attempts,
            max_attempts: attempts,
            error: r.get("error"),
        }));
    }
    // completed rows are deleted, so a finished job is only in memory
    Ok(st.core.finished(id).map(|ev| Status {
        id: id.to_string(),
        status: if ev.kind == "done" { "done".into() } else { "dead_letter".into() },
        attempts: 0,
        max_attempts: 0,
        error: None,
    }))
}

/// One job's status
pub async fn job_status(State(st): State<AppState>, Path(id): Path<String>) -> Result<Json<Status>> {
    lookup(&st, &id)
        .await?
        .map(Json)
        .ok_or_else(|| Error::NotFound(format!("no job {id}, or it finished a while ago")))
}

/// Live progress for one job, as server-sent events
///
/// The first event is the job's current status, so a listener that
/// connects late still knows where things stand.
pub async fn job_events(State(st): State<AppState>, Path(id): Path<String>) -> Result<Response> {
    let mut rx = st.core.events.subscribe();
    let now = lookup(&st, &id).await?;
    let over = matches!(now.as_ref().map(|s| s.status.as_str()), Some("done" | "dead_letter"));
    let (tx, body) = Body::channel();

    tokio::spawn(async move {
        let first = match now {
            Some(s) => format!("event: status\ndata: {}\n\n", serde_json::to_string(&s).unwrap_or_default()),
            None => "event: status\ndata: {\"status\":\"unknown\"}\n\n".to_string(),
        };
        if tx.send(first).await.is_err() || over {
            return;
        }
        loop {
            let line = match tokio::time::timeout(Duration::from_secs(15), rx.recv()).await {
                Ok(Ok(ev)) if ev.job_id == id => {
                    let last = matches!(ev.kind.as_str(), "done" | "dead");
                    let line = format!(
                        "event: {}\ndata: {}\n\n",
                        ev.kind,
                        serde_json::to_string(&ev).unwrap_or_default()
                    );
                    if last {
                        let _ = tx.send(line).await;
                        return;
                    }
                    line
                }
                Ok(Ok(_)) => continue,
                Ok(Err(RecvError::Lagged(n))) => format!(": lagged {n}\n\n"),
                Ok(Err(RecvError::Closed)) => return,
                Err(_) => ": keepalive\n\n".to_string(),
            };
            if tx.send(line).await.is_err() {
                return; // listener left
            }
        }
    });
    Ok(Response::event_stream(body))
}
