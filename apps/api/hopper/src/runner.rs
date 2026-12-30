//! The worker pool. toxi-queue's own `Worker` runs `Job::perform`, which
//! cannot see the attempt count or report progress, so Hopper dispatches
//! itself and settles each job the way the crate's worker does.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;
use toxi::cache::Cache;
use toxi::client::Client;
use toxi::queue::job::{JobStatus, JobWrapper};
use toxi::queue::Job;

use crate::jobs::Task;
use crate::state::{Core, Counters};

pub struct Runner {
    core: Arc<Core>,
    client: Client,
    concurrency: usize,
    poll: Duration,
}

impl Runner {
    pub fn new(core: Arc<Core>, concurrency: usize, poll: Duration) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("http client");
        Self { core, client, concurrency, poll }
    }

    /// Runs until `stop` flips, then waits for jobs in hand to finish.
    pub async fn run(self, stop: watch::Receiver<bool>) {
        let me = Arc::new(self);
        let mut handles = Vec::new();
        for id in 0..me.concurrency {
            let me = me.clone();
            let mut stop = stop.clone();
            handles.push(tokio::spawn(async move {
                while !*stop.borrow() {
                    match me.core.queue.dequeue().await {
                        Ok(Some(job)) => me.handle(job).await,
                        Ok(None) => me.nap(&mut stop).await,
                        Err(e) => {
                            log::warn!("worker {id}: dequeue: {e}");
                            me.nap(&mut stop).await;
                        }
                    }
                }
            }));
        }
        for h in handles {
            let _ = h.await;
        }
    }

    async fn nap(&self, stop: &mut watch::Receiver<bool>) {
        tokio::select! {
            _ = tokio::time::sleep(self.poll) => {}
            _ = stop.changed() => {}
        }
    }

    pub async fn handle(&self, job: JobWrapper) {
        let core = &self.core;
        Counters::bump(&core.counters.ran);
        core.emit(&job.id, "started", format!("attempt {} of {}", job.attempts, job.max_retries));

        let task: Task = match serde_json::from_value(job.payload.clone()) {
            Ok(t) => t,
            Err(e) => {
                // will never decode, so no point retrying
                let mut dead = job.clone();
                dead.error = Some(format!("undecodable payload: {e}"));
                let _ = core.queue.move_to_dead_letter(dead).await;
                Counters::bump(&core.counters.dead);
                core.emit(&job.id, "dead", e.to_string());
                return;
            }
        };

        match self.run_task(&job, &task).await {
            Ok(()) => self.finish(job, &task).await,
            Err(e) => self.settle(job, &task, e).await,
        }
    }

    async fn finish(&self, job: JobWrapper, task: &Task) {
        let core = &self.core;
        if let Err(e) = core.queue.complete(&job.id).await {
            log::warn!("complete {}: {e}", job.id);
        }
        core.emit(&job.id, "done", task.kind_name());
        if job.cron_schedule.is_some() {
            let mut next = job;
            next.reschedule();
            if next.scheduled_at.is_some() {
                let _ = core.queue.enqueue(next).await;
            }
        }
    }

    async fn settle(&self, mut job: JobWrapper, task: &Task, error: String) {
        let core = &self.core;
        Counters::bump(&core.counters.failed);
        core.emit(&job.id, "failed", error.clone());
        job.error = Some(error.clone());
        job.last_run_at = Some(chrono::Utc::now().timestamp());

        if job.attempts < job.max_retries {
            let wait = task.backoff(job.attempts);
            job.status = JobStatus::Retrying;
            job.scheduled_at = Some(chrono::Utc::now().timestamp() + wait.as_secs() as i64);
            core.emit(&job.id, "retry", format!("in {}s", wait.as_secs()));
            if let Err(e) = core.queue.retry(job).await {
                log::warn!("retry: {e}");
            }
        } else {
            job.status = JobStatus::DeadLetter;
            let id = job.id.clone();
            if let Err(e) = core.queue.move_to_dead_letter(job).await {
                log::warn!("dead letter: {e}");
                return;
            }
            Counters::bump(&core.counters.dead);
            core.emit(&id, "dead", error);
        }
    }

    async fn run_task(&self, job: &JobWrapper, task: &Task) -> Result<(), String> {
        match task {
            Task::Grind { ms, label } => {
                let step = (*ms / 4).max(1);
                for i in 1..=4 {
                    tokio::time::sleep(Duration::from_millis(step)).await;
                    self.core.emit(&job.id, "progress", format!("{label} {}%", i * 25));
                }
                Ok(())
            }
            Task::Flaky { fail_times, token } => {
                if job.attempts <= *fail_times {
                    Err(format!("{token}: failing on purpose, attempt {}", job.attempts))
                } else {
                    Ok(())
                }
            }
            Task::Sweep => {
                let _ = self.core.cache.flush().await;
                Ok(())
            }
            Task::Deliver { url, body, timeout_ms } => {
                let res = self
                    .client
                    .post(url)
                    .header("content-type", "application/json")
                    .body(body.clone())
                    .timeout(Duration::from_millis(*timeout_ms))
                    .send()
                    .await
                    .map_err(|e| format!("transport: {e}"))?;
                if res.status().is_success() {
                    Ok(())
                } else {
                    Err(format!("peer answered {}", res.status()))
                }
            }
        }
    }
}
