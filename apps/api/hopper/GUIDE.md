# hopper, Guide

A background job service. Jobs go in over HTTP, a worker pool runs them
off a PostgreSQL queue, failures retry with backoff and end up in a dead
letter queue, and progress comes back as server-sent events while the job
runs. There is a dashboard page and an OpenAPI document.

Live demo: <https://hopper.rust-toxi.dev>

Shows `toxi-queue` with the Postgres backend (`queue-postgres`),
`toxi-cache`, `toxi-template`, `toxi-openapi` (`openapi`), the HTTP client
(`client`), streamed request bodies in and streamed responses out.

## Run

Needs PostgreSQL. With Docker:

```bash
docker run -d --name hoppg -p 127.0.0.1:5432:5432 \
  -e POSTGRES_USER=hop -e POSTGRES_PASSWORD=hop -e POSTGRES_DB=hop postgres:18

cd apps/api/hopper
cargo run
```

Open <http://localhost:9860>. The queue tables are created on boot.

| Variable | Default | Meaning |
|---|---|---|
| `HOPPER_DB` | `postgres://hop:hop@127.0.0.1:5432/hop` | queue database |
| `HOPPER_TABLE` | `hopper_jobs` | queue table; the dead letter table gets `_dlq` |
| `HOPPER_HOST` | `127.0.0.1` | listen address |
| `HOPPER_PORT` | `9860` | listen port |
| `HOPPER_WORKERS` | `4` | jobs run at once |
| `HOPPER_DB_POOL` | `8` | database connections |
| `HOPPER_H2` | `0` | `1` serves HTTP/2 only |
| `HOPPER_DEMO` | `0` | `1` is the public demo profile, below |
| `HOPPER_DELIVER` | `1` (`0` in demo) | allow `deliver` jobs |

## Try it

```bash
# a job that takes 6 seconds and reports progress
curl -XPOST localhost:9860/v1/jobs -H 'content-type: application/json' \
  -d '{"kind":"grind","ms":6000,"label":"monthly report"}'

# fails twice, then succeeds
curl -XPOST localhost:9860/v1/jobs -H 'content-type: application/json' \
  -d '{"kind":"flaky","fail_times":2,"token":"demo"}'

# an outbound POST, retried on a non-2xx or a timeout
curl -XPOST localhost:9860/v1/jobs -H 'content-type: application/json' \
  -d '{"kind":"deliver","url":"http://127.0.0.1:9999/hook","body":"{}"}'

# every five minutes (six fields, seconds first)
curl -XPOST localhost:9860/v1/jobs -H 'content-type: application/json' \
  -d '{"kind":"sweep","cron":"0 */5 * * * *"}'
```

Watch one run. The first event is the job's current status, then the
events arrive as it goes, and the stream ends when the job does:

```bash
ID=$(curl -s -XPOST localhost:9860/v1/jobs -H 'content-type: application/json' \
  -d '{"kind":"grind","ms":8000,"label":"slow"}' | sed 's/.*"id":"\([^"]*\)".*/\1/')
curl -N localhost:9860/v1/jobs/$ID/events
```

Many at once, as NDJSON. Each line is enqueued as it arrives:

```bash
for i in $(seq 100); do echo '{"kind":"grind","ms":10,"label":"bulk"}'; done \
  | curl -XPOST localhost:9860/v1/jobs/stream --data-binary @-
```

The rest:

```bash
curl localhost:9860/v1/jobs/$ID          # status and attempts
curl localhost:9860/v1/stats             # counters, cached for 2 s
curl localhost:9860/v1/dlq               # jobs that gave up, and why
curl -XPOST localhost:9860/v1/dlq/$ID/retry
curl 'localhost:9860/v1/export?rows=100000'
curl localhost:9860/healthz
```

API docs are at `/docs`, the document at `/openapi.json`.

## Test

```bash
cargo test
```

The queue and runner tests use the memory backend. The HTTP tests need
Postgres and run when `HOPPER_TEST_DB` is set:

```bash
HOPPER_TEST_DB=postgres://hop:hop@127.0.0.1:5432/hop cargo test
```

## How it fits together

- `toxi-queue` stores and hands out jobs. Its own `Worker` calls
  `Job::perform`, which cannot see the attempt count or report progress,
  so `src/runner.rs` runs its own pool and settles each job the same way:
  complete, retry with backoff, or dead letter.
- A worker killed mid-job leaves its row running. A sweeper calls
  `Queue::reclaim` every minute to put such jobs back, and trims old dead
  letters.
- `/v1/export` and the event stream use `Body::channel`, so a client that
  stops reading stops the producer instead of filling memory.

## The demo profile

`HOPPER_DEMO=1` turns off `deliver` and `cron`, caps job length, delays,
bulk size, export size and the queue length, limits writes per client to
30 a minute, and keeps dead letters for a day.

## Structure

```
src/main.rs           wiring: pool, queue, runner, sweeper, server
src/config.rs         settings and limits from the environment
src/jobs.rs           the Task enum and its limits
src/runner.rs         the worker pool
src/state.rs          shared state and the event bus
src/throttle.rs       per-client rate limits
src/routes/           jobs, stats and dead letters, the dashboard
templates/, public/   the dashboard page
```

## Docker

```bash
docker build -t hopper apps/api/hopper
docker run -p 9860:9860 -e HOPPER_DB=postgres://... hopper
```
