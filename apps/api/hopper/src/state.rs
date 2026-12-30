use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use schemars::JsonSchema;
use serde::Serialize;
use tokio::sync::broadcast;
use toxi::cache::MemoryCache;
use toxi::db::sqlx::PgPool;
use toxi::middleware::RateLimiter;
use toxi::queue::Queue;
use toxi::template::TemplateContext;

use crate::config::Limits;

/// One line of progress from a job, fanned out to SSE listeners.
#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct JobEvent {
    pub job_id: String,
    pub kind: String,
    pub at: i64,
    pub detail: String,
}

#[derive(Default)]
pub struct Counters {
    pub accepted: AtomicU64,
    pub ran: AtomicU64,
    pub failed: AtomicU64,
    pub dead: AtomicU64,
}

impl Counters {
    pub fn bump(c: &AtomicU64) {
        c.fetch_add(1, Ordering::Relaxed);
    }
}

/// What the runner needs. No database handle, so tests can run it over
/// the memory backend.
pub struct Core {
    pub queue: Arc<Queue>,
    pub events: broadcast::Sender<JobEvent>,
    pub counters: Counters,
    pub cache: MemoryCache,
    // last few finished jobs, so a late listener still learns the outcome
    finished: Mutex<VecDeque<JobEvent>>,
}

const KEEP_FINISHED: usize = 500;

impl Core {
    pub fn new(queue: Arc<Queue>) -> Arc<Self> {
        let (events, _) = broadcast::channel(1024);
        Arc::new(Self {
            queue,
            events,
            counters: Counters::default(),
            cache: MemoryCache::with_default_ttl(std::time::Duration::from_secs(5)),
            finished: Mutex::new(VecDeque::new()),
        })
    }

    pub fn emit(&self, job_id: &str, kind: &str, detail: impl Into<String>) {
        let ev = JobEvent {
            job_id: job_id.to_string(),
            kind: kind.to_string(),
            at: chrono::Utc::now().timestamp_millis(),
            detail: detail.into(),
        };
        if matches!(kind, "done" | "dead") {
            let mut f = self.finished.lock().unwrap();
            if f.len() >= KEEP_FINISHED {
                f.pop_front();
            }
            f.push_back(ev.clone());
        }
        // nobody listening is fine
        let _ = self.events.send(ev);
    }

    pub fn finished(&self, job_id: &str) -> Option<JobEvent> {
        let f = self.finished.lock().unwrap();
        f.iter().rev().find(|e| e.job_id == job_id).cloned()
    }
}

#[derive(Clone)]
pub struct AppState {
    pub core: Arc<Core>,
    pub pool: PgPool,
    pub table: String,
    pub limits: Arc<Limits>,
    pub limiter: Arc<RateLimiter>,
    pub templates: Arc<TemplateContext>,
}
