# Background Jobs

`toxi-queue` lets a request hand slow work (sending mail, resizing an image,
building a report) to a worker that runs it later. A job is a serializable
Rust type that knows how to run. A `Queue` stores it, and a `Worker` takes it
out and runs it. Failed jobs are retried with backoff and moved to a dead
letter queue when they run out of attempts.

## Enabling it

Through the facade:

```toml
[dependencies]
toxi = { version = "4", features = ["queue"] }
tokio = { version = "1", features = ["full"] }
async-trait = "0.1"
serde = { version = "1", features = ["derive"] }
```

`features = ["full"]` includes `queue` as well. Everything lives under
`toxi::queue` (or depend on `toxi-queue` directly and use `toxi_queue`).
`toxi::prelude::*` brings in `Queue`, `Job` and `PostgresBackend`. The crate
has no feature flags of its own: the memory, PostgreSQL and Redis backends
are always built.

You need `serde` and `async-trait` in your own `Cargo.toml` to define jobs.

## A whole program

```rust
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use toxi::queue::{job::JobWrapper, Job, JobResult, Queue, Worker};

#[derive(Serialize, Deserialize)]
struct SendEmail {
    to: String,
}

#[async_trait::async_trait]
impl Job for SendEmail {
    async fn perform(&self) -> JobResult {
        println!("sending to {}", self.to);
        Ok(())
    }

    // a fixed name keeps queued jobs valid if the type moves
    fn name() -> &'static str {
        "send_email"
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let queue = Arc::new(Queue::memory());

    let job = SendEmail { to: "user@example.com".into() };
    queue.enqueue(JobWrapper::new(&job)?).await?;

    let handle = Worker::new(queue.clone())
        .register::<SendEmail>()
        .poll_interval(Duration::from_millis(20))
        .spawn();

    tokio::time::sleep(Duration::from_millis(200)).await;
    handle.shutdown().await;

    assert_eq!(queue.get_stats().await.total_processed, 1);
    Ok(())
}
```

The pieces:

| Type | What it is |
|---|---|
| `Job` | The trait your type implements. `perform` is the work. |
| `job::JobWrapper` | A queued job: its name, JSON payload, attempts and schedule. |
| `Queue` | Enqueue, dequeue and inspect jobs. Wraps a backend. |
| `Worker` | Runs jobs from a queue, using a `JobRegistry` of job types. |
| `WorkerHandle` | Returned by `Worker::spawn`; use it to stop the worker. |
| `Failure` | What happened to a job reported as failed. |

## Defining a job

Only `perform` is required. The rest have defaults.

```rust
use serde::{Deserialize, Serialize};
use std::time::Duration;
use toxi::queue::{Job, JobResult, QueueError};

#[derive(Serialize, Deserialize)]
struct Resize {
    upload_id: u64,
    width: u32,
}

#[async_trait::async_trait]
impl Job for Resize {
    async fn perform(&self) -> JobResult {
        if self.width == 0 {
            return Err(QueueError::JobFailed("width of zero".into()));
        }
        Ok(())
    }

    fn max_retries(&self) -> u32 {
        5
    }

    fn backoff(&self, attempt: u32) -> Duration {
        Duration::from_secs(30 * 2u64.pow(attempt.min(10)))
    }

    fn priority(&self) -> i32 {
        5
    }

    fn name() -> &'static str {
        "resize"
    }
}
```

| Method | Default | Meaning |
|---|---|---|
| `perform(&self)` | required | The work. `Err` fails the job |
| `max_retries(&self)` | `3` | Total runs allowed |
| `backoff(&self, attempt)` | `60 * 2^attempt` seconds | Wait before the next run |
| `priority(&self)` | `0` | Higher runs first; negative is allowed |
| `name()` | the Rust type path | The name the job is stored and dispatched under |

A few things the table does not say:

- `max_retries` counts all runs, not extra ones. `3` means three runs, `1`
  means no retry, `0` retires the job on its first failure.
- `backoff` gets the number of the run that just failed, so the first call
  is `backoff(1)`. It is applied in whole seconds, so anything under a
  second is no wait at all.
- `name` is an associated function with no `&self`: a worker has to map a
  stored name back to a type before it has an instance. Pin it to a fixed
  string. The default is the type path, so moving the type strands every
  job already queued under the old name.
- `max_retries` and `priority` are read once, by `JobWrapper::new`, and
  stored on the wrapper. Changing them later does not reach jobs already
  queued. `backoff` is read each time the job fails.
- The error from `perform` is saved on the job (`job.error`) and shows up
  in the dead letter queue, so make it say something. A panic in `perform`
  counts as a failure and does not stop the worker.

The struct's fields are the payload, stored as JSON. Keep it small: ids,
not whole records.

## Enqueueing

`JobWrapper::new(&job)` serializes the job and reads its name, retry budget
and priority. `Queue::enqueue` stores it and returns its id.

```rust
# use serde::{Deserialize, Serialize};
# use toxi::queue::{Job, JobResult};
# #[derive(Serialize, Deserialize)] struct SendEmail { to: String }
# #[async_trait::async_trait] impl Job for SendEmail {
#     async fn perform(&self) -> JobResult { Ok(()) }
#     fn name() -> &'static str { "send_email" }
# }
use toxi::queue::{job::JobWrapper, Queue};

# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> {
let queue = Queue::memory();

let wrapper = JobWrapper::new(&SendEmail { to: "ada@example.com".into() })?;
assert_eq!(wrapper.name, "send_email");
assert_eq!(wrapper.attempts, 0);

let id: String = queue.enqueue(wrapper).await?;
println!("queued {id}");
# Ok(())
# }
```

### Priority

Higher priority runs first; equal priorities run in the order they were
enqueued. All backends honour it.

```rust
use serde::{Deserialize, Serialize};
use toxi::queue::{job::JobWrapper, Job, JobResult, Queue};

#[derive(Serialize, Deserialize)]
struct Ping {
    tag: String,
    prio: i32,
}

#[async_trait::async_trait]
impl Job for Ping {
    async fn perform(&self) -> JobResult { Ok(()) }
    fn priority(&self) -> i32 { self.prio }
    fn name() -> &'static str { "ping" }
}

# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> {
let queue = Queue::memory();
for (tag, prio) in [("routine", 0), ("urgent", 10), ("soon", 5)] {
    queue.enqueue(JobWrapper::new(&Ping { tag: tag.into(), prio })?).await?;
}

let mut order = Vec::new();
while let Some(job) = queue.dequeue().await? {
    order.push(serde_json::from_value::<Ping>(job.payload)?.tag);
}
assert_eq!(order, ["urgent", "soon", "routine"]);
# Ok(())
# }
```

### Delayed jobs

`with_delay` holds a job back until the delay has passed, whatever its
priority. Delays are in whole seconds.

```rust
# use serde::{Deserialize, Serialize};
# use toxi::queue::{Job, JobResult};
# #[derive(Serialize, Deserialize)] struct ChargeCard { order_id: i64 }
# #[async_trait::async_trait] impl Job for ChargeCard {
#     async fn perform(&self) -> JobResult { Ok(()) }
#     fn name() -> &'static str { "charge_card" }
# }
use std::time::Duration;
use toxi::queue::{job::JobWrapper, Queue};

# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> {
let queue = Queue::memory();
let later = JobWrapper::new(&ChargeCard { order_id: 42 })?
    .with_delay(Duration::from_secs(300));
queue.enqueue(later).await?;

assert!(queue.dequeue().await?.is_none(), "not for five minutes");
# Ok(())
# }
```

### Recurring jobs

`with_cron` schedules the first run from a cron expression and returns a
`Result`. Each time a worker completes the job, the next run is queued.

```rust
# use serde::{Deserialize, Serialize};
# use toxi::queue::{Job, JobResult};
# #[derive(Serialize, Deserialize)] struct DailyReport;
# #[async_trait::async_trait] impl Job for DailyReport {
#     async fn perform(&self) -> JobResult { Ok(()) }
#     fn name() -> &'static str { "daily_report" }
# }
use toxi::queue::{job::JobWrapper, Queue, QueueError};

# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> {
let queue = Queue::memory();

// second minute hour day-of-month month day-of-week: 09:00 daily
let daily = JobWrapper::new(&DailyReport)?.with_cron("0 0 9 * * *".to_string())?;
assert!(daily.scheduled_at.is_some());
queue.enqueue(daily).await?;

// crontab's five fields are not enough
let bad = JobWrapper::new(&DailyReport)?.with_cron("0 9 * * *".to_string());
assert!(matches!(bad, Err(QueueError::InvalidCron(_, _))));
# Ok(())
# }
```

The expression has six fields, starting with seconds, plus an optional
year. Times are UTC.

| Expression | When |
|---|---|
| `0 0 9 * * *` | Every day at 09:00 |
| `0 */15 * * * *` | Every fifteen minutes |
| `0 0 * * * *` | Hourly, on the hour |
| `0 0 12 1 * *` | The first of the month at noon |

The next run is queued only when `perform` succeeds. A failed run is
retried as usual; if it ends in the dead letter queue, the series stops. An
expression with no future occurrence runs once.

## Running jobs

A `Worker` takes jobs off a queue and runs them. Register every job type
it should run:

```rust
# use serde::{Deserialize, Serialize};
# use toxi::queue::{Job, JobResult};
# #[derive(Serialize, Deserialize)] struct SendEmail { to: String }
# #[async_trait::async_trait] impl Job for SendEmail {
#     async fn perform(&self) -> JobResult { Ok(()) }
#     fn name() -> &'static str { "send_email" }
# }
use std::sync::Arc;
use std::time::Duration;
use toxi::queue::{Queue, Worker};

# #[tokio::main]
# async fn main() {
let queue = Arc::new(Queue::memory());

let handle = Worker::new(queue.clone())
    .register::<SendEmail>()
    .worker_count(8)
    .poll_interval(Duration::from_millis(50))
    .spawn();

// on shutdown, let running jobs finish
handle.shutdown().await;
# }
```

| Method | Default | Meaning |
|---|---|---|
| `register::<J>()` | | Add a job type |
| `registry(r)` | | Use a `JobRegistry` built elsewhere |
| `worker_count(n)` | 4 | Jobs run at once |
| `poll_interval(d)` | 1 s | Wait after finding the queue empty |
| `reclaim_after(d)` | 15 min | Requeue jobs left running that long |
| `no_reclaim()` | | Turn reclaiming off |
| `spawn()` | | Run in the background, return a `WorkerHandle` |
| `start().await` | | Run until the process ends |

`WorkerHandle::shutdown` lets running jobs finish, then returns.
`WorkerHandle::stop` asks the worker to stop without waiting. Dropping the
handle does not stop the worker.

For each job the worker decodes the payload, calls `perform`, then
completes the job, schedules a retry using the job's `backoff`, or moves it
to the dead letter queue once `max_retries` runs are used up. It also
queues the next run of cron jobs.

A job whose name no registered type answers to fails with
`no job type is registered under "..."`, so it is never silently dropped,
but it does burn its attempts and land in the dead letter queue. Every
process that runs a worker needs every job type registered.

### Sharing a registry

Build a `JobRegistry` once and hand it to several workers:

```rust
# use serde::{Deserialize, Serialize};
# use toxi::queue::{Job, JobResult};
# #[derive(Serialize, Deserialize)] struct SendEmail;
# #[async_trait::async_trait] impl Job for SendEmail {
#     async fn perform(&self) -> JobResult { Ok(()) }
#     fn name() -> &'static str { "send_email" }
# }
# #[derive(Serialize, Deserialize)] struct Resize;
# #[async_trait::async_trait] impl Job for Resize {
#     async fn perform(&self) -> JobResult { Ok(()) }
#     fn name() -> &'static str { "resize" }
# }
use std::sync::Arc;
use toxi::queue::{JobRegistry, Queue, Worker};

let shared = JobRegistry::new().with::<SendEmail>().with::<Resize>();
assert!(shared.knows("send_email"));
assert!(!shared.knows("charge_card"));

let queue = Arc::new(Queue::memory());
let worker = Worker::new(queue).registry(shared);
# let _ = worker;
```

### Jobs from crashed workers

A job is in flight from the moment it is handed out until it completes or
fails. If the worker process dies first, the job stays in flight. A
`Worker` periodically puts back jobs held longer than its reclaim window
(fifteen minutes unless you change it):

```rust
# use std::sync::Arc;
# use std::time::Duration;
# use toxi::queue::{Queue, Worker};
let queue = Arc::new(Queue::memory());
let worker = Worker::new(queue).reclaim_after(Duration::from_secs(60 * 60));
assert_eq!(worker.reclaim_window(), Some(Duration::from_secs(3600)));
```

Set the window longer than your slowest job: a job still running past it
is handed to a second worker. A reclaimed job keeps its attempt count, so
one that keeps crashing its worker still ends up in the dead letter queue.

If you reclaim somewhere else, turn it off with `no_reclaim()` and call
`Queue::reclaim` yourself:

```rust
# use std::time::Duration;
# use toxi::queue::Queue;
# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> {
let queue = Queue::memory();
let moved = queue.reclaim(Duration::from_secs(5 * 60)).await?;
println!("{moved} job(s) put back");
# Ok(())
# }
```

## Working the queue by hand

You do not have to use a `Worker`. `dequeue` hands out the next ready job,
and you report the outcome with `complete` or `fail`. `fail` tells you
where the job went as a `Failure`:

```rust
use serde::{Deserialize, Serialize};
use toxi::queue::{job::JobWrapper, Failure, Job, JobResult, Queue};

#[derive(Serialize, Deserialize)]
struct Ping;

#[async_trait::async_trait]
impl Job for Ping {
    async fn perform(&self) -> JobResult { Ok(()) }
    fn max_retries(&self) -> u32 { 0 }
    fn name() -> &'static str { "ping" }
}

# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> {
let queue = Queue::memory();
queue.enqueue(JobWrapper::new(&Ping)?).await?;
let job = queue.dequeue().await?.expect("a job is waiting");

match queue.fail(&job.id, "upstream timed out".into()).await? {
    Failure::Requeued => println!("another attempt is waiting"),
    Failure::DeadLettered => println!("out of attempts"),
    Failure::Unknown => println!("nothing was in flight under that id"),
}

// max_retries is 0, so the first failure retires it
assert_eq!(queue.get_stats().await.dead_letter_count, 1);
# Ok(())
# }
```

`Failure::Unknown` means no job with that id was in flight: it was already
completed, already dead lettered, or never existed.

## Dead letter queue

A job that fails its last attempt moves to the dead letter queue with its
error. Look at it and requeue jobs once the cause is fixed:

```rust
use serde::{Deserialize, Serialize};
use toxi::queue::{job::JobWrapper, Job, JobResult, Queue};

#[derive(Serialize, Deserialize)]
struct Flaky;

#[async_trait::async_trait]
impl Job for Flaky {
    async fn perform(&self) -> JobResult { Ok(()) }
    fn max_retries(&self) -> u32 { 1 }
    fn name() -> &'static str { "flaky" }
}

# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> {
let queue = Queue::memory();
queue.enqueue(JobWrapper::new(&Flaky)?).await?;
let job = queue.dequeue().await?.unwrap();
queue.fail(&job.id, "disk on fire".into()).await?;

for dead in queue.list_dead_letter().await? {
    println!("{} ({}) failed {} times: {:?}", dead.id, dead.name, dead.attempts, dead.error);
    // back on the queue, attempts reset
    queue.retry_from_dead_letter(&dead.id).await?;
}

assert!(queue.list_dead_letter().await?.is_empty());
assert!(queue.dequeue().await?.is_some());
# Ok(())
# }
```

`Queue::clear` empties the queue but leaves the dead letter queue alone.

## Backends

| Backend | Survives a restart | Shared between processes | Needs |
|---|---|---|---|
| `MemoryBackend` | No | No | nothing |
| `PostgresBackend` | Yes | Yes | a `sqlx::PgPool` or a URL |
| `RedisBackend` | Yes | Yes | a Redis URL and a key |

All three behave the same: priority order, first in first out within a
priority, delayed jobs, attempt counting, dead lettering, and no job handed
to two workers at once.

```rust,no_run
use std::sync::Arc;
use toxi::db::sqlx::PgPool;
use toxi::queue::{MemoryBackend, PostgresBackend, Queue, RedisBackend};

async fn build_queues(pool: PgPool) -> Result<(), Box<dyn std::error::Error>> {
    // in memory, short way and long way
    let dev = Queue::memory();
    let same = Queue::new(Arc::new(MemoryBackend::new()));

    // Postgres: a pool and a table name. Creates its tables if missing.
    let pg = Queue::new(Arc::new(PostgresBackend::new(pool, "jobs").await?));

    // or let it open a small pool of its own
    let pg2 = PostgresBackend::connect("postgres://localhost/app", "jobs").await?;

    // Redis: a URL and a key
    let redis = Queue::new(Arc::new(
        RedisBackend::new("redis://127.0.0.1/", "jobs")?.failure_log_len(500),
    ));

    # let _ = (dev, same, pg, pg2, redis);
    Ok(())
}
```

- **Memory**: jobs live in this process. Each `MemoryBackend` is its own
  queue; share one by cloning the `Arc<Queue>`. The worker has to run in
  the same process as the code that enqueues.
- **Postgres**: `new` creates the `jobs` and `jobs_dlq` tables and an index
  if they are missing, and is safe to call on every start from many
  instances at once. The table name goes into the SQL as written, so use a
  fixed name from your code, never user input. Each worker task uses one
  connection per poll.
- **Redis**: every key is derived from the key you pass (`jobs`,
  `jobs_scheduled`, `jobs_dlq`, ...). A list of failed attempts that were
  retried keeps the newest 1000 entries; `failure_log_len` changes that,
  `0` keeps none. The backend holds one connection and reconnects if Redis
  drops it; the first call after a drop may fail. Queues written by
  toxi-queue 3.x use a different key layout, so drain them before
  upgrading.

To store jobs somewhere else, implement the `QueueBackend` trait; the
crate's `docs/writing-a-backend.md` walks through it.

## From an HTTP handler

Keep the queue in router state, enqueue in the handler and answer right
away. A worker in the same process does the work:

```rust,no_run
use std::sync::Arc;
use std::time::Duration;
use toxi::prelude::*;
use toxi::queue::{job::JobWrapper, JobResult, Worker};

#[derive(Serialize, Deserialize)]
struct ProcessImage {
    image_url: String,
}

#[async_trait::async_trait]
impl Job for ProcessImage {
    async fn perform(&self) -> JobResult {
        println!("processing {}", self.image_url);
        Ok(())
    }
    fn name() -> &'static str {
        "process_image"
    }
}

#[derive(Clone)]
struct AppState {
    queue: Arc<Queue>,
}

#[derive(Deserialize)]
struct Upload {
    image_url: String,
}

async fn upload(State(state): State<AppState>, Json(body): Json<Upload>) -> AnyResult<Response> {
    let job = JobWrapper::new(&ProcessImage { image_url: body.image_url })?;
    let id = state.queue.enqueue(job).await?;
    Ok(Response::json_val(json!({ "status": "queued", "job": id })))
}

async fn stats(State(state): State<AppState>) -> AnyResult<Response> {
    Ok(Response::json(state.queue.get_stats().await))
}

async fn dead_letters(State(state): State<AppState>) -> AnyResult<Response> {
    Ok(Response::json(state.queue.list_dead_letter().await?))
}

#[tokio::main]
async fn main() -> Result<()> {
    let queue = Arc::new(Queue::memory());

    let _worker = Worker::new(queue.clone())
        .register::<ProcessImage>()
        .poll_interval(Duration::from_secs(1))
        .spawn();

    let mut router = Router::new();
    router.post("/upload", upload);
    router.get("/jobs/stats", stats);
    router.get("/jobs/dead", dead_letters);
    router.with_state(AppState { queue });

    Server::new(router).listen("127.0.0.1:3000").await
}
```

`AnyResult<Response>` lets `?` take a `QueueError` directly and answers
500 on error.

## Statistics

`Queue::get_stats` returns a `QueueStats`:

| Field | What it counts |
|---|---|
| `total_enqueued` | jobs enqueued |
| `total_processed` | jobs completed |
| `total_failed` | failures reported with `fail` |
| `total_retried` | jobs sent back with `retry` |
| `total_reclaimed` | jobs put back by `reclaim` |
| `pending_count` | jobs waiting to run |
| `running_count` | jobs handed out and not yet finished |
| `dead_letter_count` | jobs in the dead letter queue |

The first five only go up. `clear` resets everything except
`dead_letter_count`.

These numbers count what this `Queue` value did in this process. They are
not read from the backend: with several processes each sees only its own
share, and a new `Queue` starts at zero. For whole-queue numbers use
`count_pending()` and `count_running()`, which ask the backend (`None` when
a backend does not offer the count):

```rust
# use toxi::queue::Queue;
# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> {
let queue = Queue::memory();
let backlog = queue.count_pending().await?;
let busy = queue.count_running().await?;
println!("waiting: {backlog:?}, running: {busy:?}");
# Ok(())
# }
```

A `running_count` that keeps rising, with `total_reclaimed` rising too,
usually means workers are dying mid-job.

## Configuration and the CLI

`toxi.toml` has a `[queue]` section, read into `config.queue`:

| Key | Default |
|---|---|
| `driver` | empty (`"memory"`, `"redis"` or `"postgres"`) |
| `redis_url` | empty |
| `workers` | number of CPUs |

The queue crate does not read it: your `main` uses these values to pick a
backend and a worker count. The CLI reads it to find the shared queue:

```bash
toxi generate job SendWelcomeEmail
toxi queue list    # pending, running and dead letter counts
toxi queue dlq     # dead lettered jobs with their errors
toxi queue clear
```

These open the queue named `jobs` in Redis (`[queue] redis_url`) or
Postgres (`[database] url`). With `driver = "memory"` there is no shared
queue to open, and they say so. Run your own worker, with your job types
registered, to process jobs.

## Gotchas

- Register every job type on every worker, or its jobs fail as
  unregistered and end up dead lettered.
- Pin `name()` on any job that can sit in a Postgres or Redis queue across
  a refactor.
- `max_retries` is total runs. `1` means no retry.
- Delays, backoff and schedules are whole seconds; cron is UTC and has six
  fields.
- Keep `reclaim_after` longer than your slowest job.
- `get_stats` is per process. Use `count_pending` for backlog alerts.
