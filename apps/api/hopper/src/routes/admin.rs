use std::sync::atomic::Ordering;
use std::time::Duration;

use schemars::JsonSchema;
use toxi::cache::Cache;
use toxi::db::sqlx;
use toxi::prelude::*;

use crate::state::AppState;
use crate::throttle::{self, ClientIp};

#[derive(Serialize, Deserialize, Clone, JsonSchema)]
pub struct Snapshot {
    pub accepted: u64,
    pub ran: u64,
    pub failed: u64,
    pub dead: u64,
    pub queued_now: u64,
    pub running_now: u64,
    pub dlq_now: i64,
    pub cached_at: i64,
}

#[derive(Serialize, JsonSchema)]
pub struct DeadJob {
    pub id: String,
    pub attempts: u32,
    pub error: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct ExportQuery {
    #[serde(default = "default_rows")]
    pub rows: u64,
}

fn default_rows() -> u64 {
    1000
}

pub async fn snapshot(st: &AppState) -> Snapshot {
    let c = &st.core.counters;
    let q = &st.core.queue;
    let dlq: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM {}_dlq", st.table))
        .fetch_one(&st.pool)
        .await
        .unwrap_or(0);
    Snapshot {
        accepted: c.accepted.load(Ordering::Relaxed),
        ran: c.ran.load(Ordering::Relaxed),
        failed: c.failed.load(Ordering::Relaxed),
        dead: c.dead.load(Ordering::Relaxed),
        queued_now: q.count_pending().await.ok().flatten().unwrap_or(0),
        running_now: q.count_running().await.ok().flatten().unwrap_or(0),
        dlq_now: dlq,
        cached_at: chrono::Utc::now().timestamp(),
    }
}

/// Queue counters, cached for two seconds
pub async fn stats(State(st): State<AppState>) -> Result<Json<Snapshot>> {
    if let Ok(Some(hit)) = st.core.cache.get::<Snapshot>("stats").await {
        return Ok(Json(hit));
    }
    let snap = snapshot(&st).await;
    let _ = st.core.cache.set("stats", &snap, Some(Duration::from_secs(2))).await;
    Ok(Json(snap))
}

/// Jobs that ran out of attempts, newest first
pub async fn dlq(State(st): State<AppState>) -> Result<Json<Vec<DeadJob>>> {
    let jobs = st
        .core
        .queue
        .list_dead_letter()
        .await
        .map_err(|e| Error::InternalServerError(format!("dlq: {e}")))?;
    Ok(Json(
        jobs.into_iter()
            .rev()
            .take(100)
            .map(|j| DeadJob { id: j.id, attempts: j.attempts, error: j.error })
            .collect(),
    ))
}

/// Put a dead job back in the queue
pub async fn dlq_retry(
    State(st): State<AppState>,
    ip: ClientIp,
    Path(id): Path<String>,
) -> Result<Response> {
    throttle::check(&st, &ip, "submit").await?;
    st.core
        .queue
        .retry_from_dead_letter(&id)
        .await
        .map_err(|e| Error::NotFound(format!("dlq retry: {e}")))?;
    st.core.emit(&id, "queued", "back from the dead letter queue");
    Ok(Response::json(json!({ "requeued": id })))
}

/// A large NDJSON export, written as the client reads it
pub async fn export(
    State(st): State<AppState>,
    ip: ClientIp,
    Query(q): Query<ExportQuery>,
) -> Result<Response> {
    throttle::check(&st, &ip, "export").await?;
    let total = q.rows.min(st.limits.max_export_rows);
    let (tx, body) = Body::channel();
    tokio::spawn(async move {
        let pad = "x".repeat(200);
        for i in 0..total {
            // a full channel parks this task until the client reads
            if tx.send(format!("{{\"row\":{i},\"payload\":\"{pad}\"}}\n")).await.is_err() {
                return;
            }
        }
    });
    Ok(Response::stream("application/x-ndjson", body))
}

/// Liveness plus a database round trip
pub async fn healthz(State(st): State<AppState>) -> Result<Response> {
    let ok = sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&st.pool)
        .await
        .is_ok();
    if ok {
        Ok(Response::json(json!({ "ok": true, "demo": st.limits.demo })))
    } else {
        Err(Error::ServiceUnavailable("database unreachable".into()))
    }
}

/// Trim the dead letter queue. Run by the sweeper on a timer.
pub async fn trim_dlq(st: &AppState) -> u64 {
    let sql = format!(
        "DELETE FROM {}_dlq WHERE updated_at < NOW() - make_interval(secs => $1)",
        st.table
    );
    sqlx::query(&sql)
        .bind(st.limits.dlq_keep.as_secs() as f64)
        .execute(&st.pool)
        .await
        .map(|r| r.rows_affected())
        .unwrap_or(0)
}
