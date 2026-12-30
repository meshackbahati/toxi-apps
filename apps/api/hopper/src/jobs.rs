use std::time::Duration;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use toxi::queue::job::JobWrapper;
use toxi::queue::{Job, JobResult, QueueError};

use crate::config::Limits;

/// Everything Hopper knows how to run. `kind` picks the variant.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Task {
    /// POST a body at a URL, retried on a non-2xx or a timeout.
    Deliver {
        url: String,
        body: String,
        #[serde(default = "default_timeout_ms")]
        timeout_ms: u64,
    },
    /// Takes `ms` of wall clock and reports progress four times.
    Grind { ms: u64, label: String },
    /// Fails the first `fail_times` attempts, then succeeds.
    Flaky { fail_times: u32, token: String },
    /// Housekeeping: flushes the stats cache.
    Sweep,
}

fn default_timeout_ms() -> u64 {
    5_000
}

/// The body of `POST /v1/jobs`: a task plus optional scheduling.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Submit {
    #[serde(flatten)]
    pub task: Task,
    #[serde(default)]
    pub delay_secs: Option<u64>,
    #[serde(default)]
    pub cron: Option<String>,
}

impl Task {
    pub fn kind_name(&self) -> &'static str {
        match self {
            Task::Deliver { .. } => "deliver",
            Task::Grind { .. } => "grind",
            Task::Flaky { .. } => "flaky",
            Task::Sweep => "sweep",
        }
    }
}

impl Submit {
    /// Refuse what the limits do not allow. The message goes to the caller.
    pub fn check(&self, limits: &Limits) -> Result<(), String> {
        match &self.task {
            Task::Deliver { url, timeout_ms, .. } => {
                if !limits.allow_deliver {
                    return Err("deliver jobs are off on this server".into());
                }
                if !(url.starts_with("http://") || url.starts_with("https://")) {
                    return Err("url must be http or https".into());
                }
                if *timeout_ms > 30_000 {
                    return Err("timeout_ms is capped at 30000".into());
                }
            }
            Task::Grind { ms, label } => {
                if *ms > limits.max_grind_ms {
                    return Err(format!("ms is capped at {}", limits.max_grind_ms));
                }
                if label.len() > 80 {
                    return Err("label is capped at 80 bytes".into());
                }
            }
            Task::Flaky { fail_times, token } => {
                if *fail_times > limits.max_fail_times {
                    return Err(format!("fail_times is capped at {}", limits.max_fail_times));
                }
                if token.len() > 80 {
                    return Err("token is capped at 80 bytes".into());
                }
            }
            Task::Sweep => {}
        }
        if self.cron.is_some() && !limits.allow_cron {
            return Err("cron jobs are off on this server".into());
        }
        if self.delay_secs.unwrap_or(0) > limits.max_delay_secs {
            return Err(format!("delay_secs is capped at {}", limits.max_delay_secs));
        }
        Ok(())
    }

    pub fn wrap(self) -> Result<JobWrapper, String> {
        let mut w = JobWrapper::new(&self.task).map_err(|e| e.to_string())?;
        if let Some(d) = self.delay_secs {
            w = w.with_delay(Duration::from_secs(d));
        }
        if let Some(c) = self.cron {
            w = w.with_cron(c).map_err(|e| e.to_string())?;
        }
        Ok(w)
    }
}

#[async_trait::async_trait]
impl Job for Task {
    // Never called: the runner dispatches itself, since it needs the
    // attempt count and the event bus.
    async fn perform(&self) -> JobResult {
        Err(QueueError::JobFailed("dispatched by the runner".into()))
    }

    // Total runs, not extra ones.
    fn max_retries(&self) -> u32 {
        match self {
            Task::Deliver { .. } => 4,
            Task::Flaky { .. } => 6,
            _ => 2,
        }
    }

    fn backoff(&self, attempt: u32) -> Duration {
        Duration::from_secs(2u64.pow(attempt.min(6)) / 2).max(Duration::from_secs(1))
    }

    fn priority(&self) -> i32 {
        match self {
            Task::Deliver { .. } => 10,
            Task::Sweep => -5,
            _ => 0,
        }
    }

    fn name() -> &'static str {
        "hopper.task"
    }
}
