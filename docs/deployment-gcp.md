# Deploying Toxi on GCP

## Cloud Run (Serverless Containers)

1. Build and push the container:
```bash
gcloud builds submit --tag gcr.io/<project>/toxi-app
```
2. Deploy with minimal config:
```bash
gcloud run deploy toxi-app \
  --image gcr.io/<project>/toxi-app \
  --platform managed \
  --region us-central1 \
  --allow-unauthenticated \
  --set-env-vars "TOXI_ENV=production,RUST_LOG=info" \
  --concurrency 80 \
  --memory 512Mi \
  --cpu 1
```
Cloud Run injects `PORT` automatically. `Config::load()` (and `Application::run`, which uses it) picks up `$PORT`; also set `SERVER_HOST=0.0.0.0` or `host = "0.0.0.0"` in `toxi.toml`, since the default host is `127.0.0.1`.

## GKE (Kubernetes)

Deployment manifest:
```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: toxi-app
spec:
  replicas: 3
  selector:
    matchLabels:
      app: toxi-app
  template:
    metadata:
      labels:
        app: toxi-app
    spec:
      containers:
      - name: toxi-app
        image: gcr.io/<project>/toxi-app
        ports:
        - containerPort: 3000
        env:
        - name: TOXI_ENV
          value: "production"
        - name: RUST_LOG
          value: "info"
        - name: DATABASE_URL
          valueFrom:
            secretKeyRef:
              name: db-secret
              key: url
        livenessProbe:
          httpGet:
            path: /health
            port: 3000
        resources:
          requests:
            cpu: 250m
            memory: 256Mi
          limits:
            cpu: 1
            memory: 512Mi
---
apiVersion: v1
kind: Service
metadata:
  name: toxi-app
spec:
  type: ClusterIP
  ports:
  - port: 80
    targetPort: 3000
  selector:
    app: toxi-app
```

## Compute Engine VM

`startup-script.sh`:
```bash
#!/bin/bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source $HOME/.cargo/env
useradd --system --no-create-home toxi
git clone https://github.com/org/toxi-app.git /opt/toxi-app
cd /opt/toxi-app
cargo build --release
cat > /etc/systemd/system/toxi-app.service << 'EOF'
[Unit]
Description=Toxi App
After=network.target

[Service]
User=toxi
WorkingDirectory=/opt/toxi-app
ExecStart=/opt/toxi-app/target/release/toxi-app
Environment=TOXI_ENV=production
Environment=RUST_LOG=info
Environment=PORT=80
Environment=SERVER_HOST=0.0.0.0
# lets the unprivileged user bind port 80
AmbientCapabilities=CAP_NET_BIND_SERVICE
Restart=always

[Install]
WantedBy=multi-user.target
EOF
systemctl enable toxi-app
systemctl start toxi-app
```

## Cloud SQL Setup

```bash
gcloud sql instances create toxi-db \
  --database-version POSTGRES_15 \
  --tier db-custom-2-7680 \
  --region us-central1

gcloud sql databases create toxi --instance toxi-db
gcloud sql users create toxi_admin --instance toxi-db --password <secret>
```

Use the Cloud SQL Auth Proxy for local connections or the Unix socket for GKE/Cloud Run:

```bash
gcloud run deploy toxi-app --add-cloudsql-instances <project>:us-central1:toxi-db
```

Set `DATABASE_URL=postgres://toxi_admin:<secret>@localhost/toxi?host=/cloudsql/<project>:us-central1:toxi-db`.

## Cloud Load Balancing with WebSocket

Use an external HTTPS load balancer with a NEG or instance group backend. WebSocket connections pass through without extra configuration. Create a backend service:

```bash
gcloud compute backend-services create toxi-backend \
  --protocol HTTP \
  --port-name http \
  --enable-cdn \
  --timeout 3600
```

The `--timeout` is also the longest a WebSocket connection can stay open through the load balancer.

## Secret Manager

```bash
gcloud secrets create DATABASE_URL --data-file=<(echo -n "postgres://...")
```

Mount secrets in Cloud Run:
```bash
--set-secrets "DATABASE_URL=DATABASE_URL:latest"
```

In GKE, use the Secret Manager CSI driver:
```yaml
volumes:
- name: secrets
  csi:
    driver: secrets-store.csi.k8s.io
    readOnly: true
    volumeAttributes:
      secretProviderClass: toxi-secrets
```

## Cloud Logging Integration

Set `RUST_LOG=info` and write structured JSON logs. Cloud Run and GKE capture `stdout`/`stderr` automatically. For Compute Engine, install the Ops Agent:

```bash
gcloud compute instances add-metadata <instance> \
  --metadata google-logging-enabled=true
```

Use the Toxi logging layer for structured output:
```rust
use toxi::{Request, Response, Result, Router};
use toxi::middleware::{LoggerLayer, RequestIdLayer, ServiceBuilder};

async fn hello(_req: Request) -> Result<Response> {
    Ok(Response::text("hi"))
}

let mut router = Router::new();
router.get("/", hello);

// one log line per request, tagged rid=<x-request-id>
let app = ServiceBuilder::new()
    .layer(RequestIdLayer::new())
    .layer(LoggerLayer)
    .service(router);
```

`LoggerLayer` writes through the `log` crate; the output format is up to the logger you install, so choose one that writes JSON for Cloud Logging to parse.

## `toxi.toml`: Production Example

```toml
[server]
host = "0.0.0.0"
port = "${PORT:-3000}"
workers = 4 # WEB_CONCURRENCY overrides this

[database]
url = "$DATABASE_URL"
pool_size = 10
```

Logging is configured by the logger you install, and WebSocket limits in code with `on_upgrade_socket_with`.
