# Production Deployment Guide

This guide covers best practices for deploying Toxi applications to production environments.

## Configuration Management

For production environments, use environment variables for configuration:

```rust
use toxi::config::Config;

// toxi.toml from the current directory, then .env, then exported variables (highest wins).
// Config::load_from("config/production.toml") reads a file you name instead.
let config = Config::load().unwrap_or_default();

if config.is_production() {
    // an unset TOXI_ENV means production
}
```

`DATABASE_URL`, `PORT`, `JWT_SECRET`, `REDIS_URL` and the other standard variables override the matching `toxi.toml` values, so production settings can come entirely from the environment. Set `TOXI_SKIP_DOTENV=1` to ignore any `.env` file.

Recommended production settings:
- Set `RUST_LOG=info` for appropriate logging levels
- Use connection pooling for databases
- Configure timeouts appropriately
- Enable compression for responses

## Performance Optimization

### Database Optimization
- Use connection pooling with appropriate sizes (typically 10-20 connections per CPU core)
- Implement query optimization and indexing strategies
- Use read replicas for read-heavy operations
- Enable prepared statements where possible

### Caching Strategies
- Implement multi-layer caching (in-memory, Redis, CDN)
- Cache expensive operations and API responses
- Use cache invalidation strategies
- Implement cache warming for critical data

### Request Processing
- Use async processing for heavy computations
- Implement request batching where appropriate
- Optimize serialization/deserialization
- Use streaming for large data transfers

## Security Best Practices

### Input Validation
- Validate all inputs on both client and server sides
- Use schema validation for API requests
- Sanitize all user inputs
- Implement rate limiting per IP/user

### Authentication & Authorization
- Use JWT tokens with appropriate expiration times
- Implement refresh token rotation
- Enforce strong password policies
- Enable two-factor authentication

### Infrastructure Security
- Use HTTPS with HSTS headers
- Implement proper CORS policies
- Use Content Security Policy (CSP) headers
- Regular security audits and penetration testing

## Monitoring and Observability

### Logging
```rust
use toxi::{Request, Response, Result, Router};
use toxi::middleware::{LoggerLayer, RequestIdLayer, ServiceBuilder};

async fn hello(_req: Request) -> Result<Response> {
    Ok(Response::text("hi"))
}

let mut router = Router::new();
router.get("/", hello);

// One line per request through the `log` crate, with the request id as rid=...
let service = ServiceBuilder::new()
    .layer(RequestIdLayer::new()) // keeps or creates x-request-id
    .layer(LoggerLayer)
    .service(router);
```

`LoggerLayer` logs at `info` through the `log` crate, so install a logger (for example `env_logger`) to see it. For JSON logs, write a small layer of your own.

### Metrics
- Monitor request rates, error rates, and latencies
- Track database connection pool metrics
- Monitor memory and CPU usage
- Implement custom business metrics

### Health Checks
Implement health check endpoints for:
- Application liveness
- Database connectivity
- External service dependencies
- Disk space and memory usage

## Deployment Strategies

### Containerization
Example Dockerfile for production:

```dockerfile
FROM rust:1.92-bookworm AS builder

WORKDIR /app
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/target/release/my-app /usr/local/bin/my-app

EXPOSE 3000
CMD ["my-app"]
```

### Environment-Specific Configurations
- Development: `TOXI_ENV=development` (set by `toxi dev`) for debug error detail, debug logging, hot reload
- Staging: Mirror production environment
- Production: the default when `TOXI_ENV` is unset; error responses hide internal detail

## Scaling Strategies

### Horizontal Scaling
- Use load balancers to distribute traffic
- Implement sticky sessions if needed
- Use shared caching (Redis) and databases
- Ensure stateless application design

### Vertical Scaling
- Optimize database queries and indexing
- Implement efficient algorithms and data structures
- Use appropriate hardware resources
- Monitor and optimize memory usage

## Backup and Recovery

### Database Backups
- Regular automated backups
- Point-in-time recovery capability
- Offsite backup storage
- Regular backup restoration testing

### Application Recovery
- Automated deployment pipelines
- Blue-green deployment strategies
- Rollback procedures
- Incident response plans

## Troubleshooting

### Common Issues
- Database connection timeouts
- Memory leaks
- Slow query performance
- High CPU usage

### Debugging Production Issues
- Use structured logging for easier analysis
- Implement distributed tracing
- Monitor application metrics
- Use APM tools for performance analysis

## Checklist for Production Deployment

- [ ] SSL/TLS certificates configured
- [ ] Environment-specific configuration loaded
- [ ] Database connection pooling configured
- [ ] Logging level set appropriately
- [ ] Health check endpoints available
- [ ] Monitoring and alerting configured
- [ ] Backup procedures tested
- [ ] Security headers implemented
- [ ] Rate limiting configured
- [ ] CORS policies reviewed
- [ ] Performance testing completed
- [ ] Load testing performed
- [ ] Rollback procedures documented
- [ ] Incident response plan ready