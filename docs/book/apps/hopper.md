# Hopper: background jobs

Hopper takes jobs over HTTP and runs them off a PostgreSQL queue. Failed
jobs retry with backoff and land in a dead letter queue when they run out
of attempts. While a job runs, its progress streams to the browser as
server-sent events.

- Live demo: <https://hopper.rust-toxi.dev>
- Code: [apps/api/hopper](https://github.com/meshackbahati/toxi-apps/tree/main/apps/api/hopper)

## What it shows

- `toxi-queue` on the Postgres backend (feature `queue-postgres`): enqueue,
  delays, cron, retry with backoff, the dead letter queue, and
  `Queue::reclaim` for jobs a crashed worker left running.
- A worker pool of its own that reports progress, next to the
  `JobRegistry` worker the crate ships.
- `Response::event_stream` and `Body::channel` for live progress and a
  large export that only goes as fast as the client reads.
- A request body read line by line as it arrives (NDJSON bulk submit).
- An OpenAPI document and docs page written from the routes (feature
  `openapi`).
- `toxi-cache`, `toxi-template`, the HTTP client (feature `client`), and
  per-client rate limits from `toxi-middleware`.

## Run it locally

```bash
docker run -d --name hoppg -p 127.0.0.1:5432:5432 \
  -e POSTGRES_USER=hop -e POSTGRES_PASSWORD=hop -e POSTGRES_DB=hop postgres:18
cd apps/api/hopper
cargo run
```

Open <http://localhost:9860>, queue a grind job and watch the bar fill.
Then queue a flaky job that fails six times and watch it retry and end up
in the dead letter queue. From a shell:

```bash
curl -XPOST localhost:9860/v1/jobs -H 'content-type: application/json' \
  -d '{"kind":"grind","ms":6000,"label":"report"}'
curl -N localhost:9860/v1/jobs/<id>/events
```

The app's [GUIDE.md](https://github.com/meshackbahati/toxi-apps/blob/main/apps/api/hopper/GUIDE.md)
lists every endpoint and setting.
