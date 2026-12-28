# Performance

Performance optimization is crucial for delivering fast, responsive Toxi applications. This chapter covers various techniques and strategies to optimize your application's performance.

## Overview

Performance optimization includes:
- Request handling optimization
- Database query optimization
- Caching strategies
- Memory management
- Concurrency and parallelism
- Network optimizations
- Profiling and monitoring

## Request Handling Optimization

Optimize how your application handles incoming requests:

```rust
use toxi::prelude::*;
use toxi::HeaderValue;

// Build the body in one pre-sized buffer
async fn optimized_handler(_req: Request) -> Result<Response> {
    let mut response_data = String::with_capacity(1024);

    response_data.push_str("{\"message\":\"Hello, World!\",\"timestamp\":\"");
    response_data.push_str(&chrono::Utc::now().to_rfc3339());
    response_data.push_str("\"}");

    // already JSON text, so send it as is
    let mut response = Response::text(response_data);
    response.headers_mut().insert("content-type", HeaderValue::from_static("application/json"));
    Ok(response)
}

// Lazy evaluation for expensive operations
async fn lazy_evaluation_handler(req: Request) -> Result<Response> {
    // only do the expensive part when asked
    let include_details = req.uri().query()
        .map(|q| q.contains("details=true"))
        .unwrap_or(false);

    let mut response = json!({
        "simple": "data"
    });

    if include_details {
        let expensive_data = expensive_computation().await;
        response["expensive_data"] = expensive_data;
    }

    Ok(Response::json(response))
}

async fn expensive_computation() -> serde_json::Value {
    // stand-in for real work
    tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
    json!({ "computed": true, "value": 42 })
}

let mut router = Router::new();
router.get("/hello", optimized_handler);
router.get("/report", lazy_evaluation_handler);

// Reject oversized bodies before any handler runs: extractors answer 413 above this
let server = Server::new(router).with_body_limit(10 * 1024 * 1024);
# let _ = server;
```

## Database Query Optimization

Optimize database interactions:

```rust
use toxi::prelude::*;
use toxi::db::PoolOptions;

// Model; put indexes on email, name and created_at in a migration
#[derive(Model, FromRow, Serialize, Deserialize)]
#[model(table = "optimized_users")]
pub struct OptimizedUser {
    pub id: i64,
    pub email: String,
    pub name: String,
    pub created_at: i64, // unix seconds
}

// Batch operations: one round trip instead of one per row
impl OptimizedUser {
    pub async fn create_batch(db: &DbPool, users: &mut [Self]) -> DbResult<()> {
        Self::insert_many(db, users).await
    }

    pub async fn find_by_ids(db: &DbPool, ids: &[i64]) -> DbResult<Vec<Self>> {
        // a single WHERE id IN (...) query
        Self::find_many(db, ids).await
    }

    pub async fn find_with_pagination(db: &DbPool, page: usize, per_page: usize) -> Result<Vec<Self>, OrmError> {
        // LIMIT / OFFSET
        Self::all_paginated(db, Pagination::from_page(page, per_page)?).await
    }

    pub async fn update_batch(db: &DbPool, users: &mut [Self]) -> DbResult<()> {
        Self::update_many(db, users).await
    }
}

// Connection pooling: DbPool is the pool, size it for your database
async fn connect(url: &str) -> DbResult<DbPool> {
    let options = PoolOptions {
        max_connections: 20,
        min_connections: 2,
        ..PoolOptions::default()
    };
    DbPool::connect_with_options(url, options).await
}
# let _ = connect;

// Values passed through query() and the model methods are bound, not
// interpolated, and sqlx keeps prepared statements per connection.
```

## Caching Strategies

Implement effective caching:

```rust
use toxi::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use std::time::{Duration, Instant};
# #[derive(Model, FromRow, Serialize, Deserialize)]
# #[model(table = "optimized_users")]
# pub struct OptimizedUser { pub id: i64, pub email: String, pub name: String, pub created_at: i64 }

// In-memory cache with TTL
#[derive(Clone)]
pub struct InMemoryCache {
    store: Arc<RwLock<HashMap<String, CacheEntry>>>,
    capacity: usize,
    default_ttl: Duration,
}

#[derive(Clone)]
struct CacheEntry {
    value: String,
    timestamp: Instant,
    ttl: Duration,
}

impl InMemoryCache {
    pub fn new(capacity: usize, default_ttl: Duration) -> Self {
        Self {
            store: Arc::new(RwLock::new(HashMap::new())),
            capacity,
            default_ttl,
        }
    }

    pub async fn get(&self, key: &str) -> Option<String> {
        let store = self.store.read().await;
        if let Some(entry) = store.get(key) {
            if entry.timestamp.elapsed() < entry.ttl {
                Some(entry.value.clone())
            } else {
                // Entry expired, will be cleaned up later
                None
            }
        } else {
            None
        }
    }

    pub async fn set(&self, key: String, value: String, ttl: Option<Duration>) -> Result<()> {
        let ttl = ttl.unwrap_or(self.default_ttl);

        let mut store = self.store.write().await;

        // Clean up expired entries if capacity is exceeded
        if store.len() >= self.capacity {
            store.retain(|_, entry| entry.timestamp.elapsed() < entry.ttl);
        }

        store.insert(key, CacheEntry {
            value,
            timestamp: Instant::now(),
            ttl,
        });

        Ok(())
    }

    pub async fn delete(&self, key: &str) -> Result<bool> {
        let mut store = self.store.write().await;
        Ok(store.remove(key).is_some())
    }

    pub async fn clear_expired(&self) -> Result<usize> {
        let mut store = self.store.write().await;
        let mut removed_count = 0;

        store.retain(|_, entry| {
            if entry.timestamp.elapsed() >= entry.ttl {
                removed_count += 1;
                false
            } else {
                true
            }
        });

        Ok(removed_count)
    }
}

// Redis-like cache, stubbed here; toxi::cache has a real Redis backend
pub struct RedisCache {
    client: Arc<MockRedisClient>, // In a real implementation, use actual Redis client
}

struct MockRedisClient;

impl MockRedisClient {
    pub async fn get(&self, _key: &str) -> Option<String> {
        Some("cached_value".to_string()) // Placeholder
    }

    pub async fn set(&self, _key: &str, _value: &str, _ttl: Duration) -> Result<()> {
        Ok(()) // Placeholder
    }

    pub async fn del(&self, _key: &str) -> Result<bool> {
        Ok(true) // Placeholder
    }
}

impl RedisCache {
    pub fn new() -> Self {
        Self {
            client: Arc::new(MockRedisClient),
        }
    }

    pub async fn get(&self, key: &str) -> Result<Option<String>> {
        Ok(self.client.get(key).await)
    }

    pub async fn set(&self, key: &str, value: &str, ttl: Duration) -> Result<()> {
        self.client.set(key, value, ttl).await
    }

    pub async fn delete(&self, key: &str) -> Result<bool> {
        self.client.del(key).await
    }
}

// For whole responses, use the built-in CacheLayer around the router
fn cached(router: Router) -> CacheMiddleware<Router> {
    let layer = CacheLayer::builder()
        .default_ttl(Duration::from_secs(300))
        .cache_get(true)
        .build();
    ServiceBuilder::new().layer(layer).service(router)
}

// Cache-aside pattern implementation
pub struct CachedRepository {
    cache: Arc<InMemoryCache>,
    db: DbPool,
}

impl CachedRepository {
    pub fn new(cache: Arc<InMemoryCache>, db: DbPool) -> Self {
        Self { cache, db }
    }

    pub async fn get_user(&self, id: i64) -> Result<Option<OptimizedUser>> {
        let cache_key = format!("user_{}", id);

        // try cache first
        if let Some(cached) = self.cache.get(&cache_key).await {
            return Ok(serde_json::from_str(&cached).ok());
        }

        // miss, ask the database
        let user = OptimizedUser::find(&self.db, id)
            .await
            .map_err(|e| Error::InternalServerError(e.to_string()))?;

        if let Some(ref user) = user {
            if let Ok(serialized) = serde_json::to_string(user) {
                self.cache.set(cache_key, serialized, Some(Duration::from_secs(600))).await?;
            }
        }

        Ok(user)
    }

    pub async fn invalidate_user_cache(&self, id: i64) -> Result<()> {
        let cache_key = format!("user_{}", id);
        self.cache.delete(&cache_key).await?;
        Ok(())
    }
}
# let _ = cached;
```

## Memory Management

Optimize memory usage:

```rust
use toxi::prelude::*;
use std::sync::{Arc, Mutex};

// Efficient data structures
pub struct EfficientDataStructures;

impl EfficientDataStructures {
    // Pre-allocate, and share instead of cloning
    pub fn efficient_string_handling() -> Result<()> {
        let mut buffer = String::with_capacity(1024);

        buffer.push_str("Hello");
        buffer.push(' ');
        buffer.push_str("World");

        // clones of an Arc are cheap
        let _shared_string = Arc::new(buffer);

        Ok(())
    }

    // Use Cow (Clone on Write) for flexible string handling
    pub fn cow_example(input: &str) -> std::borrow::Cow<'_, str> {
        if input.contains("transform") {
            std::borrow::Cow::Owned(input.replace("transform", "optimized"))
        } else {
            std::borrow::Cow::Borrowed(input)
        }
    }

    // Map repeated strings to small ids
    pub fn interned_strings_example() -> Result<()> {
        use std::collections::HashMap;

        let mut string_interner = HashMap::new();
        string_interner.insert("status_active", 1);
        string_interner.insert("status_inactive", 2);

        Ok(())
    }
}

// Pool for objects that are costly to build
pub struct ObjectPool<T> {
    objects: Arc<Mutex<Vec<T>>>,
    factory: Box<dyn Fn() -> T + Send + Sync>,
}

impl<T: Send + 'static> ObjectPool<T> {
    pub fn new(factory: Box<dyn Fn() -> T + Send + Sync>, initial_size: usize) -> Self {
        let mut objects = Vec::with_capacity(initial_size);
        for _ in 0..initial_size {
            objects.push(factory());
        }

        Self {
            objects: Arc::new(Mutex::new(objects)),
            factory,
        }
    }

    pub fn get(&self) -> PooledObject<T> {
        // a std Mutex: held only for a push or pop, never across an await
        let obj = self.objects.lock().unwrap().pop().unwrap_or_else(|| (self.factory)());
        PooledObject {
            obj: Some(obj),
            pool: self.objects.clone(),
        }
    }
}

pub struct PooledObject<T> {
    obj: Option<T>,
    pool: Arc<Mutex<Vec<T>>>,
}

impl<T> std::ops::Deref for PooledObject<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        self.obj.as_ref().unwrap()
    }
}

impl<T> std::ops::DerefMut for PooledObject<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.obj.as_mut().unwrap()
    }
}

impl<T> Drop for PooledObject<T> {
    fn drop(&mut self) {
        if let Some(obj) = self.obj.take() {
            // back to the pool
            self.pool.lock().unwrap().push(obj);
        }
    }
}

// Memory-efficient JSON handling
pub struct EfficientJsonHandler;

impl EfficientJsonHandler {
    pub async fn handle_large_json(RawBody(body_bytes): RawBody<bytes::Bytes>) -> Result<Response> {
        // RawBody<Bytes> hands over the body without copying, within the server's body limit
        let parsed: serde_json::Value = serde_json::from_slice(&body_bytes)
            .map_err(|e| Error::BadRequest(e.to_string()))?;

        // keep only the fields you need
        let result = Self::process_needed_fields(&parsed);

        Ok(Response::json(result))
    }

    pub fn process_needed_fields(value: &serde_json::Value) -> serde_json::Value {
        match value {
            serde_json::Value::Object(map) => {
                let mut result = serde_json::Map::new();

                if let Some(id) = map.get("id") {
                    result.insert("id".to_string(), id.clone());
                }

                if let Some(name) = map.get("name") {
                    result.insert("name".to_string(), name.clone());
                }

                serde_json::Value::Object(result)
            }
            _ => value.clone(),
        }
    }
}

let pool = ObjectPool::new(Box::new(|| Vec::<u8>::with_capacity(4096)), 2);
{
    let mut buf = pool.get();
    buf.extend_from_slice(b"hello");
}
assert_eq!(pool.objects.lock().unwrap().len(), 2);
assert_eq!(EfficientDataStructures::cow_example("transform me"), "optimized me");
```

Small collections that usually fit on the stack can use the `smallvec` crate:

```rust,ignore
// Needs the smallvec crate.
use smallvec::SmallVec;

// inline for up to 4 items, moves to the heap on the 5th
let mut small_vec: SmallVec<[u32; 4]> = SmallVec::new();
small_vec.push(1);
small_vec.push(2);
small_vec.push(3);
small_vec.push(4);
```

## Concurrency and Parallelism

Optimize concurrent operations:

```rust
use toxi::prelude::*;
use tokio::task;
use std::sync::Arc;

// Parallel request processing
pub struct ParallelProcessor;

impl ParallelProcessor {
    pub async fn process_requests_in_parallel(requests: Vec<Request>) -> Result<Vec<Response>> {
        let mut handles = Vec::new();

        for request in requests {
            let handle = task::spawn(async move {
                // Process each request in parallel
                process_single_request(request).await
            });

            handles.push(handle);
        }

        let mut responses = Vec::with_capacity(handles.len());

        for handle in handles {
            match handle.await {
                Ok(response_result) => {
                    if let Ok(response) = response_result {
                        responses.push(response);
                    }
                }
                Err(e) => {
                    // Handle task panic
                    eprintln!("Task failed: {}", e);
                }
            }
        }

        Ok(responses)
    }

    pub async fn process_data_streams(data_chunks: Vec<Vec<u8>>) -> Result<Vec<Vec<u8>>> {
        // Process data chunks in parallel
        let handles: Vec<_> = data_chunks
            .into_iter()
            .map(|chunk| {
                task::spawn(async move {
                    process_chunk(chunk).await
                })
            })
            .collect();

        let mut results = Vec::new();

        for handle in handles {
            if let Ok(processed_chunk) = handle.await {
                if let Ok(chunk) = processed_chunk {
                    results.push(chunk);
                }
            }
        }

        Ok(results)
    }
}

async fn process_single_request(_req: Request) -> Result<Response> {
    // Simulate request processing
    Ok(Response::ok())
}

async fn process_chunk(chunk: Vec<u8>) -> Result<Vec<u8>> {
    // Simulate chunk processing
    Ok(chunk)
}

// Semaphore for controlling concurrent operations
use tokio::sync::Semaphore;

pub struct RateLimitedProcessor {
    semaphore: Arc<Semaphore>,
}

impl RateLimitedProcessor {
    pub fn new(concurrent_limit: usize) -> Self {
        Self {
            semaphore: Arc::new(Semaphore::new(concurrent_limit)),
        }
    }

    pub async fn process_with_limit<F, R>(&self, operation: F) -> Result<R>
    where
        F: std::future::Future<Output = Result<R>>,
    {
        let _permit = self.semaphore.acquire().await
            .map_err(|_| Error::InternalServerError("Semaphore error".to_string()))?;

        operation.await
    }

    pub async fn process_batch_with_limit<T, F, R, P>(
        &self,
        items: Vec<T>,
        processor: P,
    ) -> Result<Vec<R>>
    where
        T: Send + 'static,
        R: Send + 'static,
        F: std::future::Future<Output = Result<R>> + Send + 'static,
        P: Fn(T) -> F + Clone + Send + 'static,
    {
        let mut handles = Vec::new();

        for item in items {
            let semaphore = self.semaphore.clone();
            let processor = processor.clone();
            let future = async move {
                let _permit = semaphore.acquire().await
                    .map_err(|_| Error::InternalServerError("Semaphore error".to_string()))?;

                processor(item).await
            };

            handles.push(task::spawn(future));
        }

        let mut results = Vec::new();

        for handle in handles {
            match handle.await {
                Ok(result) => {
                    if let Ok(val) = result {
                        results.push(val);
                    }
                }
                Err(e) => {
                    eprintln!("Task failed: {}", e);
                }
            }
        }

        Ok(results)
    }
}

// Async/await best practices
pub struct AsyncBestPractices;

impl AsyncBestPractices {
    // Use join! for independent operations
    pub async fn parallel_independent_operations() -> Result<()> {
        use tokio::join;

        let user_future = fetch_user_data();
        let product_future = fetch_product_data();
        let order_future = fetch_order_data();

        let (user_result, product_result, order_result) = join!(user_future, product_future, order_future);

        // Process results
        let _user = user_result?;
        let _product = product_result?;
        let _order = order_result?;

        Ok(())
    }

    // Use select! for racing operations
    pub async fn racing_operations() -> Result<String> {
        use tokio::select;

        select! {
            result = fetch_from_primary_db() => {
                Ok(result?)
            }
            result = fetch_from_backup_db() => {
                eprintln!("Primary DB failed, using backup");
                Ok(result?)
            }
            _ = tokio::time::sleep(tokio::time::Duration::from_secs(5)) => {
                Err(Error::ServiceUnavailable("timed out".to_string()))
            }
        }
    }

    // Use spawn_blocking for CPU-intensive work
    pub async fn cpu_intensive_work() -> Result<()> {
        let result = task::spawn_blocking(|| {
            // CPU-intensive work that shouldn't block the async runtime
            perform_cpu_intensive_calculation()
        }).await
        .map_err(|e| Error::InternalServerError(e.to_string()))?;

        // Process result
        let _processed = result;

        Ok(())
    }
}

fn perform_cpu_intensive_calculation() -> String {
    // Simulate CPU-intensive work
    (0..1000).fold(0, |acc, x| acc + x * x).to_string()
}

async fn fetch_user_data() -> Result<String> { Ok("user_data".to_string()) }
async fn fetch_product_data() -> Result<String> { Ok("product_data".to_string()) }
async fn fetch_order_data() -> Result<String> { Ok("order_data".to_string()) }
async fn fetch_from_primary_db() -> Result<String> { Ok("primary_data".to_string()) }
async fn fetch_from_backup_db() -> Result<String> { Ok("backup_data".to_string()) }
```

## Network Optimizations

Optimize network performance:

```rust
use std::hash::{DefaultHasher, Hash, Hasher};
use toxi::prelude::*;
use toxi::middleware::CompressLayer;
use toxi_template::static_handler;
# async fn index() -> Result<Response> { Ok(Response::text("ok")) }

// Response streaming for large data: chunks go out as they are produced
async fn stream_large_data(_req: Request) -> Result<Response> {
    use futures::stream;

    let chunks = vec![
        Ok::<_, std::convert::Infallible>(bytes::Bytes::from("Line 1\n")),
        Ok(bytes::Bytes::from("Line 2\n")),
        Ok(bytes::Bytes::from("Line 3\n")),
    ];

    Ok(Response::stream("text/plain", Body::from_stream(stream::iter(chunks))))
}

// A body built incrementally; the server sends it chunked, you set no header
async fn chunked_response(_req: Request) -> Result<Response> {
    let (tx, body) = Body::channel();
    tokio::spawn(async move {
        for part in ["Chunked ", "response ", "content"] {
            if tx.send(part).await.is_err() {
                return; // client went away
            }
        }
    });
    Ok(Response::stream("text/plain", body))
}

// CDN-friendly headers
async fn cdn_optimized_response(_req: Request) -> Result<Response> {
    let html = "<h1>Hello World</h1>";
    let mut response = Response::html(html);

    response.headers_mut().insert(
        "Cache-Control",
        "public, max-age=3600".parse().unwrap() // an hour
    );

    response.headers_mut().insert(
        "Vary",
        "Accept-Encoding".parse().unwrap() // matters once compression is on
    );

    // ETag for revalidation; any stable hash of the body works
    let mut hasher = DefaultHasher::new();
    html.hash(&mut hasher);
    response.headers_mut().insert(
        "ETag",
        format!("\"{:x}\"", hasher.finish()).parse().unwrap()
    );

    Ok(response)
}

let mut router = Router::new();
router.get("/", index);
router.get("/stream", stream_large_data);
router.get("/chunked", chunked_response);
router.get("/cdn", cdn_optimized_response);
// Static files: content types, ETag, Last-Modified, 304s, ranges, and a memory cache for small files
router.get("/static/*path", static_handler("public"));

// gzip/deflate for text responses, and HTTP/2 alongside HTTP/1.1
let service = ServiceBuilder::new().layer(CompressLayer::new()).service(router);
let server = Server::new(service).with_http_version(HttpVersion::Auto);
# let _ = server;
```

## Profiling and Monitoring

Monitor and profile your application:

```rust
use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, Instant};
use toxi::prelude::*;
use toxi::router::Endpoint;

type BoxFut = Pin<Box<dyn Future<Output = Result<Response>> + Send>>;

// Timing middleware: one line per request with its duration
struct Timing<S>(S);

impl<S: Endpoint> Endpoint for Timing<S> {
    fn call(&self, req: Request) -> BoxFut {
        let start_time = Instant::now();
        let method = req.method().clone();
        let path = req.uri().path().to_string();

        let next = self.0.call(req);
        Box::pin(async move {
            let response = next.await;
            let status = match &response {
                Ok(r) => r.status().as_u16(),
                Err(e) => e.status_code().as_u16(),
            };
            log_request_timing(&method, &path, start_time.elapsed(), status);
            response
        })
    }
}

fn log_request_timing(method: &http::Method, path: &str, elapsed: Duration, status_code: u16) {
    println!("{} {} - {}ms - Status: {}", method, path, elapsed.as_millis(), status_code);
    // or send it to your metrics system
}

// Tag every response with ids you can find in the logs
struct RequestIds<S>(S);

impl<S: Endpoint> Endpoint for RequestIds<S> {
    fn call(&self, req: Request) -> BoxFut {
        let trace_id = uuid::Uuid::new_v4().to_string();
        let span_id = uuid::Uuid::new_v4().to_string();

        let next = self.0.call(req);
        Box::pin(async move {
            let mut response = next.await?;
            response.headers_mut().insert("X-Trace-ID", trace_id.parse().unwrap());
            response.headers_mut().insert("X-Span-ID", span_id.parse().unwrap());
            Ok(response)
        })
    }
}
# struct TimingLayer;
# impl<S> tower::Layer<S> for TimingLayer { type Service = Timing<S>; fn layer(&self, s: S) -> Timing<S> { Timing(s) } }
# struct RequestIdsLayer;
# impl<S> tower::Layer<S> for RequestIdsLayer { type Service = RequestIds<S>; fn layer(&self, s: S) -> RequestIds<S> { RequestIds(s) } }
# let _router = Router::new().layer(TimingLayer).layer(RequestIdsLayer);

// Slow query detection
pub struct QueryProfiler {
    slow_query_threshold: Duration,
}

impl QueryProfiler {
    pub fn new(slow_query_threshold_ms: u64) -> Self {
        Self {
            slow_query_threshold: Duration::from_millis(slow_query_threshold_ms),
        }
    }

    pub async fn execute_with_profiling<F, R>(&self, query_name: &str, operation: F) -> Result<R>
    where
        F: std::future::Future<Output = Result<R>>,
    {
        let start = Instant::now();
        let result = operation.await;
        let elapsed = start.elapsed();

        if elapsed > self.slow_query_threshold {
            eprintln!("SLOW QUERY WARNING - {}: {}ms", query_name, elapsed.as_millis());
        }

        result
    }
}

// Timing a piece of code by hand
pub struct Benchmarker;

impl Benchmarker {
    pub async fn benchmark<F, R>(name: &str, iterations: usize, operation: F) -> BenchmarkResult
    where
        F: Fn() -> R + Copy,
    {
        let start = Instant::now();

        for _ in 0..iterations {
            let _result = std::hint::black_box(operation());
        }

        let elapsed = start.elapsed();
        let avg_time = elapsed / iterations as u32;

        println!(
            "{}: {} iterations in {:?} (avg: {:?} per iteration)",
            name, iterations, elapsed, avg_time
        );

        BenchmarkResult {
            name: name.to_string(),
            iterations,
            total_time: elapsed,
            avg_time,
        }
    }
}

pub struct BenchmarkResult {
    pub name: String,
    pub iterations: usize,
    pub total_time: Duration,
    pub avg_time: Duration,
}

// Example usage
async fn run_benchmarks() -> Result<()> {
    Benchmarker::benchmark("string_concatenation", 10000, || {
        let mut s = String::new();
        s.push_str("hello");
        s.push(' ');
        s.push_str("world");
        s
    }).await;

    Benchmarker::benchmark("vector_creation", 10000, || {
        let mut v = Vec::with_capacity(10);
        for i in 0..10 {
            v.push(i);
        }
        v
    }).await;

    Ok(())
}
# let _ = run_benchmarks;
```

Process and system memory can be read with the `sysinfo` crate and exposed on an endpoint:

```rust,ignore
// Needs the sysinfo crate.
use toxi::prelude::*;

// Memory usage monitoring
use sysinfo::System;

pub struct MemoryMonitor;

impl MemoryMonitor {
    pub fn get_memory_usage() -> MemoryUsage {
        let mut system = System::new_all();
        system.refresh_all();

        MemoryUsage {
            total_memory: system.total_memory(),
            used_memory: system.used_memory(),
            free_memory: system.free_memory(),
        }
    }

    pub fn get_process_memory_usage() -> ProcessMemoryUsage {
        let mut system = System::new_all();
        system.refresh_all();

        if let Some(process) = system.process(sysinfo::get_current_pid().expect("Failed to get PID")) {
            ProcessMemoryUsage {
                memory: process.memory(),
                virtual_memory: process.virtual_memory(),
            }
        } else {
            ProcessMemoryUsage {
                memory: 0,
                virtual_memory: 0,
            }
        }
    }
}

pub struct MemoryUsage {
    pub total_memory: u64,
    pub used_memory: u64,
    pub free_memory: u64,
}

pub struct ProcessMemoryUsage {
    pub memory: u64,
    pub virtual_memory: u64,
}

// Performance metrics endpoint
async fn memory_metrics_endpoint(_req: Request) -> Result<Response> {
    let memory_usage = MemoryMonitor::get_memory_usage();
    let process_memory = MemoryMonitor::get_process_memory_usage();

    let metrics = json!({
        "memory": {
            "total": memory_usage.total_memory,
            "used": memory_usage.used_memory,
            "free": memory_usage.free_memory,
            "process_used": process_memory.memory,
            "process_virtual": process_memory.virtual_memory
        },
        "timestamp": chrono::Utc::now().to_rfc3339()
    });

    Ok(Response::json(metrics))
}
```

## Summary

Performance optimization in Toxi applications involves:

- **Request Handling**: Efficient request processing and middleware
- **Database Optimization**: Query optimization, connection pooling, batching
- **Caching**: In-memory and distributed caching strategies
- **Memory Management**: Efficient data structures and allocation
- **Concurrency**: Proper use of async/await and parallel processing
- **Network Optimization**: HTTP/2, compression, and streaming
- **Profiling**: Monitoring and measuring performance metrics

Following these optimization techniques will help you build fast, efficient Toxi applications that can handle high loads while maintaining responsiveness.