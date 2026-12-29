# Testing

This chapter covers unit tests, route and middleware tests, database tests and a few patterns for organising a test suite in a Toxi application.

## Overview

The `toxi-testing` crate sends requests through your router without opening a port:

- `TestRequest` builds a request
- `TestServer` (or `test_router` for a plain `Router`) runs it through your router or middleware stack
- `TestResponse` holds the status and body so you can assert on them

Everything else on this page (mocks, fixtures, property tests) is ordinary Rust testing, shown the way it fits around a Toxi app.

## Setting Up Tests

Basic test setup in your project:

```toml
# Cargo.toml
[dev-dependencies]
tokio = { version = "1", features = ["full"] }
toxi-testing = "4.0"
serde_json = "1"
serial_test = "3.0"
```

```rust
// src/lib.rs or src/main.rs
# /*
#[cfg(test)]
# */
mod tests {
    #[allow(unused_imports)]
    use toxi_testing::{test_router, TestRequest, TestResponse};

#   /*
    #[tokio::test]
#   */
    pub async fn test_basic_functionality() {
        assert_eq!(2 + 2, 4);
    }
}
# #[tokio::main] async fn main() { tests::test_basic_functionality().await; }
```

## Unit Testing

Test individual functions and components:

```rust
// Function to test
pub fn calculate_discount(price: f64, discount_percent: f64) -> f64 {
    if discount_percent <= 0.0 || discount_percent > 100.0 {
        return price;
    }

    price * (1.0 - discount_percent / 100.0)
}

pub fn is_valid_email(email: &str) -> bool {
    email.contains('@') && email.contains('.') && email.len() > 5
}

# /*
#[test]
# */
fn test_calculate_discount() {
    assert_eq!(calculate_discount(100.0, 10.0), 90.0);
    assert_eq!(calculate_discount(50.0, 20.0), 40.0);
    assert_eq!(calculate_discount(100.0, 0.0), 100.0);
    assert_eq!(calculate_discount(100.0, 100.0), 0.0);
}

# /*
#[test]
# */
fn test_calculate_discount_edge_cases() {
    assert_eq!(calculate_discount(100.0, -10.0), 100.0); // invalid discount
    assert_eq!(calculate_discount(100.0, 150.0), 100.0);
    assert_eq!(calculate_discount(0.0, 50.0), 0.0);
}

# /*
#[test]
# */
fn test_is_valid_email() {
    assert!(is_valid_email("user@example.com"));
    assert!(is_valid_email("test.user@domain.co.uk"));
    assert!(!is_valid_email("invalid-email"));
    assert!(!is_valid_email("missing@dot"));
    assert!(!is_valid_email("short@x"));
}
# fn main() {
#     test_calculate_discount();
#     test_calculate_discount_edge_cases();
#     test_is_valid_email();
# }
```

## Integration Testing

Test routes through the router. `test_router` wraps a `Router`, `call` runs one request, and `TestResponse::from_toxi_response` reads the body so you can check it:

```rust
use toxi::prelude::*;
use toxi::json_response;
use toxi_testing::{test_router, TestRequest, TestResponse};

async fn hello_handler(_req: Request) -> Result<Response> {
    Ok(json_response!({
        "message": "Hello, World!",
        "status": "success"
    }))
}

async fn user_handler(Path(user_id): Path<u32>) -> Result<Response> {
    Ok(json_response!({
        "id": user_id,
        "name": format!("User {}", user_id),
        "email": format!("user{}@example.com", user_id)
    }))
}

# /*
#[tokio::test]
# */
async fn test_hello_endpoint() {
    let mut router = Router::new();
    router.get("/hello", hello_handler);
    let mut server = test_router(router);

    let raw = server.call(TestRequest::get("/hello").build_toxi()).await.unwrap();
    let response = TestResponse::from_toxi_response(raw).await;

    response.assert_status(StatusCode::OK);

    let json: serde_json::Value = response.json().unwrap();
    assert_eq!(json["message"], "Hello, World!");
    assert_eq!(json["status"], "success");
}

# /*
#[tokio::test]
# */
async fn test_user_endpoint() {
    let mut router = Router::new();
    router.get("/users/:id", user_handler);
    let mut server = test_router(router);

    let raw = server.call(TestRequest::get("/users/123").build_toxi()).await.unwrap();
    let response = TestResponse::from_toxi_response(raw).await;

    response.assert_status(StatusCode::OK);

    let json: serde_json::Value = response.json().unwrap();
    assert_eq!(json["id"], 123);
    assert_eq!(json["name"], "User 123");
    assert_eq!(json["email"], "user123@example.com");
}

# /*
#[tokio::test]
# */
async fn test_not_found() {
    let mut router = Router::new();
    router.get("/hello", hello_handler);
    let mut server = test_router(router);

    // no route comes back as Err, not as a 404 response
    let err = server
        .call(TestRequest::get("/nonexistent").build_toxi())
        .await
        .err()
        .expect("no route for this path");

    assert_eq!(err.status_code(), StatusCode::NOT_FOUND);
}
# #[tokio::main]
# async fn main() {
#     test_hello_endpoint().await;
#     test_user_endpoint().await;
#     test_not_found().await;
# }
```

A handler that returns `Err` comes back the same way, as the `Error` it returned, so you can check `err.status_code()` or `matches!` on the variant.

## Testing with State and Dependencies

Test routes that use application state:

```rust
use toxi::prelude::*;
use toxi::json_response;
use toxi_testing::{test_router, TestRequest, TestResponse};
use std::sync::Arc;

#[derive(Clone)]
struct AppState {
    app_name: String,
    version: String,
}

async fn stateful_handler(State(state): State<Arc<AppState>>) -> Result<Response> {
    Ok(json_response!({
        "app_name": state.app_name,
        "version": state.version
    }))
}

# /*
#[tokio::test]
# */
async fn test_stateful_handler() {
    let app_state = Arc::new(AppState {
        app_name: "Test App".to_string(),
        version: "1.0.0".to_string(),
    });

    let mut router = Router::new();
    router.with_state(app_state);
    router.get("/info", stateful_handler);
    let mut server = test_router(router);

    let raw = server.call(TestRequest::get("/info").build_toxi()).await.unwrap();
    let response = TestResponse::from_toxi_response(raw).await;

    response.assert_status(StatusCode::OK);

    let json: serde_json::Value = response.json().unwrap();
    assert_eq!(json["app_name"], "Test App");
    assert_eq!(json["version"], "1.0.0");
}
# #[tokio::main] async fn main() { test_stateful_handler().await; }
```

## Testing Middleware

Router middleware is a `tower::Layer` whose service implements `Endpoint`. `Router::layer` applies it to every route registered after the call, and the test server runs it like the real server does:

```rust
use std::future::Future;
use std::pin::Pin;
use toxi::prelude::*;
use toxi::router::Endpoint;
use toxi_testing::{test_router, TestRequest, TestResponse};

struct RequireAuth<S>(S);

impl<S: Endpoint> Endpoint for RequireAuth<S> {
    fn call(&self, req: Request) -> Pin<Box<dyn Future<Output = Result<Response>> + Send>> {
        // no header: answer 401 as a response, the way toxi_auth::AuthLayer
        // does, so layers above still add their headers
        if req.headers().get("authorization").is_none() {
            let mut res = Response::text("unauthorized").with_status(StatusCode::UNAUTHORIZED);
            res.headers_mut().insert("www-authenticate", http::HeaderValue::from_static("Bearer"));
            return Box::pin(async move { Ok(res) });
        }
        self.0.call(req)
    }
}

struct RequireAuthLayer;

impl<S> tower::Layer<S> for RequireAuthLayer {
    type Service = RequireAuth<S>;
    fn layer(&self, inner: S) -> Self::Service {
        RequireAuth(inner)
    }
}

async fn protected() -> Result<Response> {
    Ok(Response::text("Protected content"))
}

fn app() -> Router {
    let mut router = Router::new().layer(RequireAuthLayer);
    router.get("/protected", protected);
    router
}

# /*
#[tokio::test]
# */
async fn test_auth_middleware_success() {
    let mut server = test_router(app());

    let request = TestRequest::get("/protected")
        .header("Authorization", "Bearer token123")
        .build_toxi();
    let response = TestResponse::from_toxi_response(server.call(request).await.unwrap()).await;

    response.assert_status(StatusCode::OK);
    assert_eq!(response.text().unwrap(), "Protected content");
}

# /*
#[tokio::test]
# */
async fn test_auth_middleware_failure() {
    let mut server = test_router(app());

    let response = server
        .call(TestRequest::get("/protected").build_toxi())
        .await
        .expect("the layer answers");
    let response = TestResponse::from_toxi_response(response).await;

    response.assert_status(StatusCode::UNAUTHORIZED);
    assert_eq!(response.headers().get("www-authenticate").unwrap(), "Bearer");
}
# #[tokio::main]
# async fn main() {
#     test_auth_middleware_success().await;
#     test_auth_middleware_failure().await;
# }
```

To test a stack built with `ServiceBuilder` around the router, pass the whole service to `TestServer::new` instead of `test_router`.

## Database Testing

Test database operations against a throwaway database. An in-memory SQLite database is created fresh for each pool, so every test starts empty:

```rust
use toxi::prelude::*;

#[derive(Model, FromRow, Serialize, Deserialize)]
#[model(table = "test_users")]
pub struct TestUser {
    pub id: i64,
    pub email: String,
    pub name: String,
}

async fn setup_test_db() -> DbPool {
    let db = DbPool::connect("sqlite::memory:").await.unwrap();
    db.execute(
        "CREATE TABLE test_users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            email TEXT NOT NULL UNIQUE,
            name TEXT NOT NULL
        )",
    )
    .await
    .unwrap();
    db
}

# /*
#[tokio::test]
# */
async fn test_user_crud_operations() {
    let db = setup_test_db().await;

    // create
    let mut user = TestUser {
        id: 0,
        email: "test@example.com".to_string(),
        name: "Test User".to_string(),
    };
    user.create(&db).await.unwrap();

    // read it back; create does not fill in the generated id
    let mut found = TestUser::query()
        .filter_eq("email", "test@example.com")
        .fetch_one(&db)
        .await
        .unwrap()
        .unwrap();
    assert!(found.id > 0);
    assert_eq!(found.name, "Test User");

    // update
    found.name = "Updated Name".to_string();
    found.update(&db).await.unwrap();
    let updated = TestUser::find(&db, found.id).await.unwrap().unwrap();
    assert_eq!(updated.name, "Updated Name");

    // delete
    updated.delete(&db).await.unwrap();
    assert!(TestUser::find(&db, updated.id).await.unwrap().is_none());
}

# /*
#[tokio::test]
# */
async fn test_duplicate_email_fails() {
    let db = setup_test_db().await;

    let mut user1 = TestUser {
        id: 0,
        email: "duplicate@example.com".to_string(),
        name: "User 1".to_string(),
    };
    user1.create(&db).await.unwrap();

    let mut user2 = TestUser {
        id: 0,
        email: "duplicate@example.com".to_string(), // same email
        name: "User 2".to_string(),
    };

    // fails on the unique constraint
    assert!(user2.create(&db).await.is_err());
}
# #[tokio::main]
# async fn main() {
#     test_user_crud_operations().await;
#     test_duplicate_email_fails().await;
# }
```

A `sqlite::memory:` URL gets a single connection, which is what keeps the data visible across calls. For PostgreSQL or MySQL, point the pool at a test database and clear the tables between tests.

## Mocking and Test Doubles

Put external services behind a trait, store the implementation in router state, and swap in a mock for tests:

```rust
use std::sync::Arc;
use toxi::prelude::*;
use toxi::json_response;
use toxi_testing::{test_router, TestRequest, TestResponse};

// Service to be mocked
#[async_trait::async_trait]
pub trait EmailService: Send + Sync {
    async fn send_email(&self, to: &str, subject: &str, body: &str) -> Result<(), String>;
}

pub struct RealEmailService;

#[async_trait::async_trait]
impl EmailService for RealEmailService {
    async fn send_email(&self, to: &str, subject: &str, body: &str) -> Result<(), String> {
        // actually send email
        println!("Sending email to: {}, subject: {}, body: {}", to, subject, body);
        Ok(())
    }
}

// Handler that uses the service
async fn contact_handler(
    State(email_service): State<Arc<dyn EmailService>>,
    Json(payload): Json<ContactRequest>,
) -> Result<Response> {
    email_service
        .send_email(&payload.email, &payload.subject, &payload.message)
        .await
        .map_err(Error::InternalServerError)?;

    Ok(json_response!({
        "status": "sent",
        "message": "Email sent successfully"
    }))
}

#[derive(serde::Deserialize)]
struct ContactRequest {
    email: String,
    subject: String,
    message: String,
}

// Mock implementation for testing
pub struct MockEmailService {
    pub sent_emails: Arc<tokio::sync::Mutex<Vec<SentEmail>>>,
}

#[derive(Clone)]
pub struct SentEmail {
    pub to: String,
    pub subject: String,
    pub body: String,
}

impl MockEmailService {
    pub fn new() -> Self {
        Self {
            sent_emails: Arc::new(tokio::sync::Mutex::new(Vec::new())),
        }
    }

    pub async fn get_sent_emails(&self) -> Vec<SentEmail> {
        self.sent_emails.lock().await.clone()
    }
}

#[async_trait::async_trait]
impl EmailService for MockEmailService {
    async fn send_email(&self, to: &str, subject: &str, body: &str) -> Result<(), String> {
        let mut emails = self.sent_emails.lock().await;
        emails.push(SentEmail {
            to: to.to_string(),
            subject: subject.to_string(),
            body: body.to_string(),
        });
        Ok(())
    }
}

# /*
#[tokio::test]
# */
async fn test_contact_handler_with_mock() {
    let mock_service = Arc::new(MockEmailService::new());

    let mut router = Router::new();
    router.with_state(mock_service.clone() as Arc<dyn EmailService>);
    router.post("/contact", contact_handler);
    let mut server = test_router(router);

    let request = TestRequest::post("/contact")
        .json(&json!({
            "email": "user@example.com",
            "subject": "Test Subject",
            "message": "Test message"
        }))
        .build_toxi();
    let response = TestResponse::from_toxi_response(server.call(request).await.unwrap()).await;

    response.assert_status(StatusCode::OK);

    let json: serde_json::Value = response.json().unwrap();
    assert_eq!(json["status"], "sent");

    // the mock saw the email
    let sent_emails = mock_service.get_sent_emails().await;
    assert_eq!(sent_emails.len(), 1);
    assert_eq!(sent_emails[0].to, "user@example.com");
    assert_eq!(sent_emails[0].subject, "Test Subject");
    assert_eq!(sent_emails[0].body, "Test message");
}
# #[tokio::main] async fn main() { test_contact_handler_with_mock().await; }
```

## Property-Based Testing

Property tests work as usual. This one uses the `proptest` crate, which is not part of Toxi:

```rust,ignore
// Needs the proptest crate.
// Function to test with property-based testing
pub fn reverse_string(s: &str) -> String {
    s.chars().rev().collect()
}

pub fn is_palindrome(s: &str) -> bool {
    let cleaned: String = s.chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| c.to_lowercase().next().unwrap())
        .collect();

    cleaned == reverse_string(&cleaned)
}

#[cfg(test)]
mod property_tests {
    use super::*;
    use proptest::prelude::*;

    // reversing twice gives the original
    proptest! {
        #[test]
        fn test_reverse_twice_is_identity(s in ".*") {
            let reversed_once = reverse_string(&s);
            let reversed_twice = reverse_string(&reversed_once);
            prop_assert_eq!(s, reversed_twice);
        }
    }

    proptest! {
        #[test]
        fn test_palindromes(s in "[a-zA-Z]{1,10}") {
            // a string followed by its reverse is a palindrome
            let reversed = reverse_string(&s);
            let palindrome = format!("{}{}", s, reversed);
            prop_assert!(is_palindrome(&palindrome));
        }
    }
}
```

## Test Fixtures and Factories

Create reusable test data. The `Model` derive emits a `columns` module next to each struct, so give each model its own module:

```rust
use toxi::prelude::*;

pub mod users {
    use toxi::prelude::*;

    #[derive(Model, FromRow, Serialize, Deserialize, Clone)]
    #[model(table = "test_users")]
    pub struct TestUser {
        pub id: i64,
        pub email: String,
        pub name: String,
    }
}

pub mod posts {
    use toxi::prelude::*;

    #[derive(Model, FromRow, Serialize, Deserialize, Clone)]
    #[model(table = "test_posts")]
    pub struct TestPost {
        pub id: i64,
        pub title: String,
        pub content: String,
        pub user_id: i64,
    }
}

pub mod comments {
    use toxi::prelude::*;

    #[derive(Model, FromRow, Serialize, Deserialize, Clone)]
    #[model(table = "test_comments")]
    pub struct TestComment {
        pub id: i64,
        pub content: String,
        pub post_id: i64,
        pub user_id: i64,
    }
}

use users::TestUser;
use posts::TestPost;
use comments::TestComment;

// Test factory for creating test data
pub struct TestFactory;

impl TestFactory {
    pub fn create_user(email: &str, name: &str) -> TestUser {
        TestUser {
            id: 0,
            email: email.to_string(),
            name: name.to_string(),
        }
    }

    pub fn create_post(title: &str, content: &str, user_id: i64) -> TestPost {
        TestPost {
            id: 0,
            title: title.to_string(),
            content: content.to_string(),
            user_id,
        }
    }

    pub fn create_comment(content: &str, post_id: i64, user_id: i64) -> TestComment {
        TestComment {
            id: 0,
            content: content.to_string(),
            post_id,
            user_id,
        }
    }
}

async fn setup_test_db() -> DbPool {
    let db = DbPool::connect("sqlite::memory:").await.unwrap();
    for ddl in [
        "CREATE TABLE test_users (id INTEGER PRIMARY KEY AUTOINCREMENT, email TEXT NOT NULL, name TEXT NOT NULL)",
        "CREATE TABLE test_posts (id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, content TEXT NOT NULL, user_id INTEGER NOT NULL)",
        "CREATE TABLE test_comments (id INTEGER PRIMARY KEY AUTOINCREMENT, content TEXT NOT NULL, post_id INTEGER NOT NULL, user_id INTEGER NOT NULL)",
    ] {
        db.execute(ddl).await.unwrap();
    }
    db
}

# /*
#[tokio::test]
# */
async fn test_blog_post_with_comments() {
    let db = setup_test_db().await;

    // create test data with the factory
    let mut user = TestFactory::create_user("author@example.com", "Author Name");
    user.create(&db).await.unwrap();
    let user = TestUser::query()
        .filter_eq("email", "author@example.com")
        .fetch_one(&db).await.unwrap().unwrap();

    let mut post = TestFactory::create_post("Test Post", "Post content", user.id);
    post.create(&db).await.unwrap();
    let post = TestPost::query()
        .filter_eq("user_id", user.id)
        .fetch_one(&db).await.unwrap().unwrap();

    let mut comment = TestFactory::create_comment("Great post!", post.id, user.id);
    comment.create(&db).await.unwrap();
    let comment = TestComment::query()
        .filter_eq("post_id", post.id)
        .fetch_one(&db).await.unwrap().unwrap();

    // check the relationships
    assert_eq!(comment.post_id, post.id);
    assert_eq!(comment.user_id, user.id);

    // clean up
    comment.delete(&db).await.unwrap();
    post.delete(&db).await.unwrap();
    user.delete(&db).await.unwrap();
}
# #[tokio::main] async fn main() { test_blog_post_with_comments().await; }
```

## Test Configuration

Configure test-specific settings. A feature lets other crates in the workspace reuse your test helpers:

```toml
# Cargo.toml
[features]
test_utils = []
```

```rust
// Test utilities module
# /*
#[cfg(any(test, feature = "test_utils"))]
# */
pub mod test_utils {
    use std::path::PathBuf;
    use std::sync::Arc;
    use tokio::sync::Mutex;
    use toxi::prelude::*;
    use toxi_testing::{test_router, TestServer};

    #[derive(Clone)]
    pub struct TestContext {
        pub db_url: String,
        pub temp_dir: PathBuf,
        pub cleanup_hooks: Arc<Mutex<Vec<Box<dyn FnMut() + Send>>>>,
    }

    impl TestContext {
        pub async fn new() -> Self {
            let temp_dir = std::env::temp_dir().join(format!("toxi-test-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&temp_dir).expect("Failed to create temp dir");
            Self {
                db_url: format!("sqlite://{}/test.db", temp_dir.display()),
                temp_dir,
                cleanup_hooks: Arc::new(Mutex::new(Vec::new())),
            }
        }

        pub async fn add_cleanup_hook<F>(&self, hook: F)
        where
            F: FnMut() + Send + 'static,
        {
            let mut hooks = self.cleanup_hooks.lock().await;
            hooks.push(Box::new(hook));
        }

        pub async fn run_cleanup(&self) {
            let mut hooks = self.cleanup_hooks.lock().await;
            for hook in hooks.iter_mut() {
                hook();
            }
            let _ = std::fs::remove_dir_all(&self.temp_dir);
        }
    }

    // Test server wrapper with context
    pub struct TestServerWithContext {
        pub server: TestServer<Router>,
        pub context: TestContext,
    }

    impl TestServerWithContext {
        pub async fn new<F>(setup_fn: F) -> Self
        where
            F: FnOnce(&mut Router, TestContext),
        {
            let context = TestContext::new().await;
            let mut router = Router::new();
            setup_fn(&mut router, context.clone());

            Self { server: test_router(router), context }
        }
    }
}

# /*
#[cfg(test)]
# */
mod configured_tests {
    use super::test_utils::*;
    use toxi::prelude::*;
    use toxi_testing::{TestRequest, TestResponse};

    async fn test_handler() -> Result<Response> {
        Ok(Response::text("Test response"))
    }

#   /*
    #[tokio::test]
#   */
    pub async fn test_with_context() {
        let mut test_server = TestServerWithContext::new(|router, _ctx| {
            router.get("/test", test_handler);
        })
        .await;

        let raw = test_server.server.call(TestRequest::get("/test").build_toxi()).await.unwrap();
        let response = TestResponse::from_toxi_response(raw).await;
        response.assert_status(StatusCode::OK);
        assert_eq!(response.text().unwrap(), "Test response");

        test_server.context.run_cleanup().await;
    }
}
# #[tokio::main] async fn main() { configured_tests::test_with_context().await; }
```

## Parallel Test Execution

`cargo test` runs tests in parallel. Tests that touch a shared resource, such as a fixed database file or an environment variable, can be forced to run one at a time with the `serial_test` crate:

```rust,ignore
// Needs the serial_test crate.
use serial_test::serial;

#[tokio::test]
#[serial]
async fn test_shared_resource() {
    // touches global state, so it runs alone
    println!("Running serial test");
    tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
}

#[tokio::test]
async fn test_independent_functionality() {
    // fine to run in parallel
    assert_eq!(2 + 2, 4);
}
```

The other way is to give every test its own resources:

```rust
// Test isolation utilities
pub mod test_isolation {
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

    pub fn get_unique_test_id() -> String {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        format!("test_{}", id)
    }

    pub fn get_unique_table_name() -> String {
        format!("test_table_{}", get_unique_test_id())
    }

    pub fn get_unique_db_name() -> String {
        format!("test_db_{}.db", get_unique_test_id())
    }
}

use test_isolation::*;

# /*
#[tokio::test]
# */
async fn test_with_unique_resources() {
    let unique_id = get_unique_test_id();
    let table_name = get_unique_table_name();

    println!("Using unique resources: {} - {}", unique_id, table_name);

    assert!(table_name.starts_with("test_table_test_"));
}
# #[tokio::main] async fn main() { test_with_unique_resources().await; }
```

## Test Coverage

Measure coverage with [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov):

```bash
cargo install cargo-llvm-cov
cargo llvm-cov --html
```

Branchy business logic is where coverage pays off. Test each path, including the errors:

```rust
// Complex function to test thoroughly
pub fn process_order(
    amount: f64,
    tax_rate: f64,
    discount_percent: f64,
    shipping_cost: f64,
    is_international: bool
) -> Result<OrderSummary, String> {
    if amount <= 0.0 {
        return Err("Amount must be positive".to_string());
    }

    if tax_rate < 0.0 || tax_rate > 1.0 {
        return Err("Tax rate must be between 0 and 1".to_string());
    }

    if discount_percent < 0.0 || discount_percent > 100.0 {
        return Err("Discount percent must be between 0 and 100".to_string());
    }

    let discount_amount = amount * (discount_percent / 100.0);
    let subtotal = amount - discount_amount;
    let tax_amount = subtotal * tax_rate;
    let total = subtotal + tax_amount + shipping_cost;

    let international_fee = if is_international { total * 0.05 } else { 0.0 };
    let final_total = total + international_fee;

    Ok(OrderSummary {
        subtotal,
        tax_amount,
        shipping_cost,
        discount_amount,
        international_fee,
        total: final_total,
    })
}

#[derive(Debug, PartialEq)]
pub struct OrderSummary {
    pub subtotal: f64,
    pub tax_amount: f64,
    pub shipping_cost: f64,
    pub discount_amount: f64,
    pub international_fee: f64,
    pub total: f64,
}

# /*
#[test]
# */
fn test_process_order_normal_case() {
    let result = process_order(100.0, 0.1, 10.0, 5.0, false).unwrap();

    assert_eq!(result.subtotal, 90.0); // 100 - 10% discount
    assert_eq!(result.tax_amount, 9.0); // 90 * 10% tax
    assert_eq!(result.shipping_cost, 5.0);
    assert_eq!(result.discount_amount, 10.0);
    assert_eq!(result.international_fee, 0.0);
    assert_eq!(result.total, 104.0); // 90 + 9 + 5 + 0
}

# /*
#[test]
# */
fn test_process_order_international() {
    let result = process_order(100.0, 0.1, 0.0, 5.0, true).unwrap();

    assert_eq!(result.subtotal, 100.0);
    assert_eq!(result.tax_amount, 10.0);
    assert_eq!(result.international_fee, 5.75); // (100 + 10 + 5) * 5%
    assert_eq!(result.total, 120.75);
}

# /*
#[test]
# */
fn test_process_order_zero_values() {
    let result = process_order(100.0, 0.0, 0.0, 0.0, false).unwrap();

    assert_eq!(result.subtotal, 100.0);
    assert_eq!(result.tax_amount, 0.0);
    assert_eq!(result.total, 100.0);
}

# /*
#[test]
# */
fn test_process_order_edge_cases() {
    // very small values
    let result = process_order(0.01, 0.01, 0.01, 0.01, false).unwrap();
    assert!(result.total > 0.0);

    // maximum values within bounds
    let result = process_order(1000000.0, 0.99, 99.99, 1000.0, true).unwrap();
    assert!(result.total > 0.0);
}

# /*
#[test]
# */
fn test_process_order_errors() {
    // negative amount
    assert!(process_order(-1.0, 0.1, 10.0, 5.0, false).is_err());

    // invalid tax rate
    assert!(process_order(100.0, -0.1, 10.0, 5.0, false).is_err());
    assert!(process_order(100.0, 1.5, 10.0, 5.0, false).is_err());

    // invalid discount percent
    assert!(process_order(100.0, 0.1, -1.0, 5.0, false).is_err());
    assert!(process_order(100.0, 0.1, 101.0, 5.0, false).is_err());
}
# fn main() {
#     test_process_order_normal_case();
#     test_process_order_international();
#     test_process_order_zero_values();
#     test_process_order_edge_cases();
#     test_process_order_errors();
# }
```

## Test Reporting

`cargo test` prints its own summary. If you drive checks from your own harness, for example smoke tests against a deployed instance, a small aggregator is enough:

```rust
// Test result aggregator
#[derive(Default)]
pub struct TestResults {
    pub passed: usize,
    pub failed: usize,
    pub ignored: usize,
    pub measured: usize,
}

impl TestResults {
    pub fn add_result(&mut self, result: TestResult) {
        match result.status {
            TestStatus::Passed => self.passed += 1,
            TestStatus::Failed => self.failed += 1,
            TestStatus::Ignored => self.ignored += 1,
            TestStatus::Measured => self.measured += 1,
        }
    }

    pub fn total(&self) -> usize {
        self.passed + self.failed + self.ignored + self.measured
    }

    pub fn success_rate(&self) -> f64 {
        if self.total() == 0 {
            0.0
        } else {
            (self.passed as f64 / self.total() as f64) * 100.0
        }
    }

    pub fn print_summary(&self) {
        println!("Test Results Summary:");
        println!("  Total: {}", self.total());
        println!("  Passed: {} ({:.1}%)", self.passed, self.success_rate());
        println!("  Failed: {}", self.failed);
        println!("  Ignored: {}", self.ignored);
        println!("  Measured: {}", self.measured);
    }
}

pub struct TestResult {
    pub name: String,
    pub status: TestStatus,
    pub duration: std::time::Duration,
    pub error: Option<String>,
}

pub enum TestStatus {
    Passed,
    Failed,
    Ignored,
    Measured,
}

// Example of integrating with a test runner
pub struct TestRunner {
    pub results: TestResults,
}

impl TestRunner {
    pub fn new() -> Self {
        Self {
            results: TestResults::default(),
        }
    }

    pub async fn run_test<F>(&mut self, name: &str, test_fn: F)
    where
        F: std::future::Future<Output = Result<(), String>>
    {
        let start = std::time::Instant::now();

        match test_fn.await {
            Ok(()) => {
                let result = TestResult {
                    name: name.to_string(),
                    status: TestStatus::Passed,
                    duration: start.elapsed(),
                    error: None,
                };
                self.results.add_result(result);
            }
            Err(error) => {
                let result = TestResult {
                    name: name.to_string(),
                    status: TestStatus::Failed,
                    duration: start.elapsed(),
                    error: Some(error),
                };
                self.results.add_result(result);
            }
        }
    }
}

# /*
#[tokio::test]
# */
async fn test_runner_functionality() {
    let mut runner = TestRunner::new();

    runner.run_test("passing_test", async { Ok(()) }).await;

    runner.run_test("failing_test", async {
        Err("Test failed intentionally".to_string())
    }).await;

    runner.run_test("another_passing_test", async { Ok(()) }).await;

    assert_eq!(runner.results.passed, 2);
    assert_eq!(runner.results.failed, 1);
    assert_eq!(runner.results.total(), 3);

    let success_rate = runner.results.success_rate();
    assert!((success_rate - 66.666).abs() < 0.01);
}
# #[tokio::main] async fn main() { test_runner_functionality().await; }
```

## Summary

- **Unit tests**: plain `#[test]` functions
- **Route and middleware tests**: `toxi-testing`'s `TestRequest`, `test_router` / `TestServer` and `TestResponse`, no port needed
- **Database tests**: an in-memory SQLite pool per test, or a dedicated test database
- **Mocks**: a trait in router state, swapped for a test implementation
- **Property tests, fixtures, isolation, coverage and reporting**: standard Rust tooling around the above
