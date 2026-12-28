# API Versioning

API versioning allows you to manage changes to your API over time while maintaining backward compatibility. This chapter covers various approaches to API versioning in Toxi.

## Overview

API versioning strategies include:
- URL-based versioning (e.g., `/api/v1/users`)
- Header-based versioning (e.g., `Accept: application/vnd.api.v1+json`)
- Query parameter versioning (e.g., `?version=1`)
- Media type versioning
- Semantic versioning practices

Toxi ships `toxi::VersionedRouter` and `toxi::ApiVersion` (`V1`, `V2`, `V3`, `Custom(u8)`) for the common case: one `Router` per version, and `extract_version(req)` reads the version from the first path segment, an `Accept` header with `;version=`, or a `version` query parameter, falling back to a default. It does not dispatch on its own; you call `get_router` from your handler. `toxi::versioning::DeprecationMiddleware` adds `Deprecation`, `Sunset` and `Link` headers. The rest of this chapter builds the same ideas by hand, with its own `ApiVersion(u32)` type, so you can see each piece.

## URL-Based Versioning

The most common approach is to include the version in the URL path:

```rust,no_run
use toxi::prelude::*;
use toxi::json_response;

// V1 API routes
async fn v1_get_users(_req: Request) -> Result<Response> {
    Ok(json_response!([
        {"id": 1, "name": "John", "email": "john@example.com"}
    ]))
}

async fn v1_get_user(Path(user_id): Path<u32>) -> Result<Response> {
    Ok(json_response!({
        "id": user_id,
        "name": format!("User {}", user_id),
        "email": format!("user{}@example.com", user_id)
    }))
}

// V2 API routes - with breaking changes
async fn v2_get_users(_req: Request) -> Result<Response> {
    Ok(json_response!([
        {
            "id": 1,
            "name": "John",
            "email": "john@example.com",
            "profile": {
                "bio": "Software developer",
                "avatar_url": "https://example.com/avatar.jpg"
            }
        }
    ]))
}

async fn v2_get_user(Path(user_id): Path<u32>) -> Result<Response> {
    Ok(json_response!({
        "id": user_id,
        "name": format!("User {}", user_id),
        "email": format!("user{}@example.com", user_id),
        "profile": {
            "bio": "User bio",
            "avatar_url": format!("https://example.com/avatar/{}.jpg", user_id),
            "preferences": {
                "theme": "light",
                "notifications": true
            }
        }
    }))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = Application::new(Config::default());

    // V1 API
    app.router_mut().get("/api/v1/users", v1_get_users);
    app.router_mut().get("/api/v1/users/:id", v1_get_user);

    // V2 API
    app.router_mut().get("/api/v2/users", v2_get_users);
    app.router_mut().get("/api/v2/users/:id", v2_get_user);

    app.run().await
    // or build a Router yourself and call Server::new(router).listen("0.0.0.0:3000")
}
```

## Header-Based Versioning

Use HTTP headers to specify the API version. Middleware in Toxi is a `tower::Layer` whose service implements `Endpoint`; `Router::layer` applies it to every route registered after the call. This one stores the version in the request extensions, and an extractor reads it back:

```rust
use std::future::Future;
use std::pin::Pin;
use toxi::prelude::*;
use toxi::json_response;
use toxi::router::Endpoint;

type BoxFut = Pin<Box<dyn Future<Output = Result<Response>> + Send>>;

#[derive(Clone)]
struct ApiVersion(u32);

fn header_version(req: &Request) -> Option<u32> {
    // vendor media type first, e.g. application/vnd.myapi.v1+json
    req.headers()
        .get("accept")
        .and_then(|hv| hv.to_str().ok())
        .and_then(|accept| accept.split("vnd.myapi.v").nth(1))
        .and_then(|rest| {
            rest.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<u32>().ok()
        })
        .or_else(|| {
            // fall back to a custom header
            req.headers()
                .get("x-api-version")
                .and_then(|hv| hv.to_str().ok())
                .and_then(|version_str| version_str.parse::<u32>().ok())
        })
}

// Middleware: a tower Layer whose service is an Endpoint
struct VersionLayer;

impl<S> tower::Layer<S> for VersionLayer {
    type Service = WithVersion<S>;
    fn layer(&self, inner: S) -> Self::Service {
        WithVersion(inner)
    }
}

struct WithVersion<S>(S);

impl<S: Endpoint> Endpoint for WithVersion<S> {
    fn call(&self, mut req: Request) -> BoxFut {
        let version = header_version(&req).unwrap_or(1); // default to v1
        req.extensions_mut().insert(ApiVersion(version));
        self.0.call(req)
    }
}

// Handlers read the version back with an extractor
impl FromRequest for ApiVersion {
    async fn from_request(req: &mut Request) -> Result<Self> {
        Ok(req.extensions().get::<ApiVersion>().cloned().unwrap_or(ApiVersion(1)))
    }
}

async fn get_users_by_version(ApiVersion(version): ApiVersion) -> Result<Response> {
    match version {
        1 => v1_get_users().await,
        2 => v2_get_users().await,
        _ => Err(Error::BadRequest(format!("API version {} is not supported", version))),
    }
}

async fn v1_get_users() -> Result<Response> {
    Ok(json_response!([
        {"id": 1, "name": "John", "email": "john@example.com"}
    ]))
}

async fn v2_get_users() -> Result<Response> {
    Ok(json_response!([
        {
            "id": 1,
            "name": "John",
            "email": "john@example.com",
            "profile": {
                "bio": "Software developer",
                "avatar_url": "https://example.com/avatar.jpg"
            }
        }
    ]))
}

let mut router = Router::new().layer(VersionLayer);
router.get("/users", get_users_by_version);
```

## Query Parameter Versioning

Use query parameters to specify the API version:

```rust
use toxi::prelude::*;
use toxi::json_response;
# #[derive(Clone)]
# struct ApiVersion(u32);
# impl FromRequest for ApiVersion {
#     async fn from_request(req: &mut Request) -> Result<Self> {
#         Ok(req.extensions().get::<ApiVersion>().cloned().unwrap_or(ApiVersion(1)))
#     }
# }
# use std::future::Future;
# use std::pin::Pin;
# use toxi::router::Endpoint;
# type BoxFut = Pin<Box<dyn Future<Output = Result<Response>> + Send>>;

#[derive(Deserialize)]
struct VersionedQuery {
    version: Option<u32>,
}

async fn versioned_handler(Query(params): Query<VersionedQuery>) -> Result<Response> {
    let version = params.version.unwrap_or(1);

    match version {
        1 => v1_response(),
        2 => v2_response(),
        _ => Err(Error::BadRequest(format!("API version {} is not supported", version))),
    }
}

fn v1_response() -> Result<Response> {
    Ok(json_response!({
        "data": [
            {"id": 1, "name": "John"}
        ],
        "version": "v1"
    }))
}

fn v2_response() -> Result<Response> {
    Ok(json_response!({
        "data": [
            {
                "id": 1,
                "name": "John",
                "metadata": {
                    "created_at": "2023-01-01T00:00:00Z",
                    "updated_at": "2023-01-02T00:00:00Z"
                }
            }
        ],
        "version": "v2",
        "pagination": {
            "page": 1,
            "per_page": 10,
            "total": 100
        }
    }))
}

// Alternative: middleware that reads ?version= for every route
struct WithQueryVersion<S>(S);

impl<S: Endpoint> Endpoint for WithQueryVersion<S> {
    fn call(&self, mut req: Request) -> BoxFut {
        let version = req.uri().query()
            .and_then(|q| {
                q.split('&')
                 .find(|param| param.starts_with("version="))
                 .and_then(|param| param.split('=').nth(1)?.parse::<u32>().ok())
            })
            .unwrap_or(1);

        req.extensions_mut().insert(ApiVersion(version));
        self.0.call(req)
    }
}
# struct QueryVersionLayer;
# impl<S> tower::Layer<S> for QueryVersionLayer {
#     type Service = WithQueryVersion<S>;
#     fn layer(&self, inner: S) -> Self::Service { WithQueryVersion(inner) }
# }
# let mut router = Router::new().layer(QueryVersionLayer);
# router.get("/users", versioned_handler);
```

## Versioned Models and Serializers

Handle different versions of data models:

```rust
use toxi::prelude::*;
# #[derive(Clone)]
# struct ApiVersion(u32);
# impl FromRequest for ApiVersion {
#     async fn from_request(req: &mut Request) -> Result<Self> {
#         Ok(req.extensions().get::<ApiVersion>().cloned().unwrap_or(ApiVersion(1)))
#     }
# }

// V1 User Model
#[derive(Serialize, Deserialize)]
pub struct UserV1 {
    pub id: u32,
    pub name: String,
    pub email: String,
}

// V2 User Model - with additional fields
#[derive(Serialize, Deserialize)]
pub struct UserV2 {
    pub id: u32,
    pub name: String,
    pub email: String,
    pub profile: UserProfile,
}

#[derive(Serialize, Deserialize)]
pub struct UserProfile {
    pub bio: Option<String>,
    pub avatar_url: Option<String>,
    pub preferences: UserPreferences,
}

#[derive(Serialize, Deserialize)]
pub struct UserPreferences {
    pub theme: String,
    pub notifications: bool,
}

// Version-aware handler
async fn get_user_versioned(
    Path(user_id): Path<u32>,
    ApiVersion(version): ApiVersion,
) -> Result<Response> {
    // Fetch user from database (simplified)
    let user = fetch_user_from_db(user_id).await?;

    match version {
        1 => {
            let v1_user = UserV1 {
                id: user.id,
                name: user.name,
                email: user.email,
            };
            Ok(Response::json(v1_user))
        }
        2 => {
            let v2_user = UserV2 {
                id: user.id,
                name: user.name,
                email: user.email,
                profile: UserProfile {
                    bio: Some("Default bio".to_string()),
                    avatar_url: Some(format!("https://example.com/avatar/{}.jpg", user.id)),
                    preferences: UserPreferences {
                        theme: "light".to_string(),
                        notifications: true,
                    },
                },
            };
            Ok(Response::json(v2_user))
        }
        _ => Err(Error::BadRequest(format!("API version {} is not supported", version))),
    }
}

// Simulated database fetch
async fn fetch_user_from_db(id: u32) -> Result<UserV2> {
    Ok(UserV2 {
        id,
        name: format!("User {}", id),
        email: format!("user{}@example.com", id),
        profile: UserProfile {
            bio: Some("Sample bio".to_string()),
            avatar_url: Some(format!("https://example.com/avatar/{}.jpg", id)),
            preferences: UserPreferences {
                theme: "light".to_string(),
                notifications: true,
            },
        },
    })
}

// Convert between versions
impl UserV2 {
    pub fn to_v1(self) -> UserV1 {
        UserV1 {
            id: self.id,
            name: self.name,
            email: self.email,
        }
    }
}

impl UserV1 {
    pub fn to_v2(self) -> UserV2 {
        UserV2 {
            id: self.id,
            name: self.name,
            email: self.email,
            profile: UserProfile {
                bio: None,
                avatar_url: None,
                preferences: UserPreferences {
                    theme: "light".to_string(),
                    notifications: false,
                },
            },
        }
    }
}
```

## Version Negotiation

Implement automatic version negotiation:

```rust
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use toxi::prelude::*;
use toxi::json_response;
use toxi::router::Endpoint;
# #[derive(Clone)]
# struct ApiVersion(u32);
# type BoxFut = Pin<Box<dyn Future<Output = Result<Response>> + Send>>;

#[derive(Clone)]
struct ApiVersionManager {
    supported_versions: std::collections::HashSet<u32>,
    default_version: u32,
}

impl ApiVersionManager {
    fn new() -> Self {
        let mut supported = std::collections::HashSet::new();
        supported.insert(1);
        supported.insert(2);
        supported.insert(3);
        
        Self {
            supported_versions: supported,
            default_version: 1,
        }
    }

    fn negotiate_version(&self, req: &Request) -> u32 {
        // Try header version first
        if let Some(version) = self.extract_header_version(req) {
            if self.supported_versions.contains(&version) {
                return version;
            }
        }
        
        // Try query parameter
        if let Some(version) = self.extract_query_version(req) {
            if self.supported_versions.contains(&version) {
                return version;
            }
        }
        
        // Fall back to default
        self.default_version
    }

    fn extract_header_version(&self, req: &Request) -> Option<u32> {
        req.headers()
            .get("accept")
            .and_then(|hv| hv.to_str().ok())
            .and_then(|accept| accept.split("vnd.myapi.v").nth(1))
            .and_then(|rest| {
                rest.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<u32>().ok()
            })
            .or_else(|| {
                req.headers()
                    .get("x-api-version")
                    .and_then(|hv| hv.to_str().ok())
                    .and_then(|version_str| version_str.parse::<u32>().ok())
            })
    }

    fn extract_query_version(&self, req: &Request) -> Option<u32> {
        req.uri().query()
            .and_then(|q| {
                q.split('&')
                 .find(|param| param.starts_with("version="))
                 .and_then(|param| param.split('=').nth(1)?.parse::<u32>().ok())
            })
    }
}

// Version negotiation middleware; the layer carries the manager
struct NegotiateVersion<S> {
    inner: S,
    manager: Arc<ApiVersionManager>,
}

impl<S: Endpoint> Endpoint for NegotiateVersion<S> {
    fn call(&self, mut req: Request) -> BoxFut {
        let negotiated_version = self.manager.negotiate_version(&req);
        req.extensions_mut().insert(ApiVersion(negotiated_version));

        let response = self.inner.call(req);
        Box::pin(async move {
            // tell the client which version it got
            let mut response = response.await?;
            response.headers_mut().insert(
                "X-API-Version",
                negotiated_version.to_string().parse().unwrap(),
            );
            Ok(response)
        })
    }
}

struct NegotiateVersionLayer(Arc<ApiVersionManager>);

impl<S> tower::Layer<S> for NegotiateVersionLayer {
    type Service = NegotiateVersion<S>;
    fn layer(&self, inner: S) -> Self::Service {
        NegotiateVersion { inner, manager: self.0.clone() }
    }
}

// Get version info endpoint
async fn api_version_info(State(version_manager): State<Arc<ApiVersionManager>>) -> Result<Response> {
    Ok(json_response!({
        "current_version": version_manager.default_version,
        "supported_versions": version_manager.supported_versions.iter().collect::<Vec<_>>(),
        "latest_stable": 2,
        "deprecation_warning": null
    }))
}

let manager = Arc::new(ApiVersionManager::new());
let mut router = Router::new().layer(NegotiateVersionLayer(manager.clone()));
router.with_state(manager);
router.get("/api/version", api_version_info);
```

## Deprecation and Sunset Policies

Manage deprecated versions. This layer reads the `ApiVersion` set by an earlier one, so add it after `VersionLayer`:

```rust
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use toxi::prelude::*;
use toxi::json_response;
use toxi::router::Endpoint;
# #[derive(Clone)]
# struct ApiVersion(u32);
# type BoxFut = Pin<Box<dyn Future<Output = Result<Response>> + Send>>;

#[derive(Clone)]
struct VersionDeprecationPolicy {
    deprecated_versions: std::collections::HashMap<u32, DeprecationInfo>,
}

#[derive(Clone)]
struct DeprecationInfo {
    deprecation_date: chrono::DateTime<chrono::Utc>,
    sunset_date: chrono::DateTime<chrono::Utc>,
    migration_guide_url: String,
    alternative_endpoints: Vec<String>,
}

impl VersionDeprecationPolicy {
    fn new() -> Self {
        let mut deprecated = std::collections::HashMap::new();
        
        // Example: deprecate v1 on 2024-01-01, sunset on 2024-07-01
        deprecated.insert(1, DeprecationInfo {
            deprecation_date: chrono::DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z").unwrap().into(),
            sunset_date: chrono::DateTime::parse_from_rfc3339("2024-07-01T00:00:00Z").unwrap().into(),
            migration_guide_url: "https://docs.example.com/v1-to-v2-migration".to_string(),
            alternative_endpoints: vec!["/api/v2/users".to_string()],
        });
        
        Self {
            deprecated_versions: deprecated,
        }
    }

    fn check_deprecation(&self, version: u32) -> Option<&DeprecationInfo> {
        self.deprecated_versions.get(&version)
    }

    fn is_sunset(&self, version: u32) -> bool {
        if let Some(info) = self.check_deprecation(version) {
            chrono::Utc::now() > info.sunset_date
        } else {
            false
        }
    }
}

// Deprecation middleware; runs after the one that sets ApiVersion
struct Deprecation<S> {
    inner: S,
    policy: Arc<VersionDeprecationPolicy>,
}

impl<S: Endpoint> Endpoint for Deprecation<S> {
    fn call(&self, req: Request) -> BoxFut {
        let Some(ApiVersion(version)) = req.extensions().get::<ApiVersion>().cloned() else {
            return self.inner.call(req);
        };

        if self.policy.is_sunset(version) {
            return Box::pin(async {
                Ok(json_response!({
                    "error": "This API version has been sunset. Please upgrade to a newer version."
                })
                .with_status(StatusCode::GONE))
            });
        }

        let Some(info) = self.policy.check_deprecation(version).cloned() else {
            return self.inner.call(req);
        };

        let response = self.inner.call(req);
        Box::pin(async move {
            let mut response = response.await?;
            let headers = response.headers_mut();

            // deprecation headers
            headers.insert("X-API-Deprecated", "true".parse().unwrap());
            headers.insert("X-API-Deprecation-Date", info.deprecation_date.to_rfc3339().parse().unwrap());
            headers.insert("X-API-Sunset-Date", info.sunset_date.to_rfc3339().parse().unwrap());
            headers.insert("X-API-Migration-Guide", info.migration_guide_url.parse().unwrap());

            Ok(response)
        })
    }
}

struct DeprecationLayer(Arc<VersionDeprecationPolicy>);

impl<S> tower::Layer<S> for DeprecationLayer {
    type Service = Deprecation<S>;
    fn layer(&self, inner: S) -> Self::Service {
        Deprecation { inner, policy: self.0.clone() }
    }
}
```

## Content Negotiation

Handle different content types based on version:

```rust
use std::future::Future;
use std::pin::Pin;
use toxi::prelude::*;
use toxi::json_response;
use toxi::router::Endpoint;
# #[derive(Clone)]
# struct ApiVersion(u32);
# type BoxFut = Pin<Box<dyn Future<Output = Result<Response>> + Send>>;

// Content negotiation middleware
struct ContentNegotiation<S>(S);

impl<S: Endpoint> Endpoint for ContentNegotiation<S> {
    fn call(&self, req: Request) -> BoxFut {
        // pick the response format from the Accept header
        let accept_header = req.headers()
            .get("accept")
            .and_then(|hv| hv.to_str().ok())
            .unwrap_or("*/*")
            .to_string();

        let response = self.0.call(req);
        Box::pin(async move {
            let mut response = response.await?;
            let content_type = if accept_header.contains("text/html") {
                "text/html"
            } else {
                "application/json"
            };
            response.headers_mut().insert("Content-Type", content_type.parse().unwrap());
            Ok(response)
        })
    }
}

// Version-specific content types
async fn versioned_content_handler(req: Request) -> Result<Response> {
    let accept_header = req.headers()
        .get("accept")
        .and_then(|hv| hv.to_str().ok())
        .unwrap_or("*/*");

    if let Some(ApiVersion(version)) = req.extensions().get::<ApiVersion>() {
        match (version, accept_header) {
            (1, accept) if accept.contains("application/vnd.myapi.v1+json") => {
                // V1 JSON response
                Ok(json_response!({
                    "users": [
                        {"id": 1, "name": "John"}
                    ]
                }))
            }
            (2, accept) if accept.contains("application/vnd.myapi.v2+json") => {
                // V2 JSON response with more fields
                Ok(json_response!({
                    "data": {
                        "users": [
                            {
                                "id": 1,
                                "name": "John",
                                "meta": {
                                    "total": 1
                                }
                            }
                        ]
                    },
                    "links": {
                        "self": "/api/v2/users",
                        "next": "/api/v2/users?page=2"
                    }
                }))
            }
            _ => {
                // Fallback response
                Ok(json_response!({
                    "error": "Unsupported version or content type"
                }))
            }
        }
    } else {
        // Default response
        Ok(json_response!({
            "users": [
                {"id": 1, "name": "John"}
            ]
        }))
    }
}
```

## Version-Specific Middleware

Apply different middleware based on API version:

```rust
use toxi::prelude::*;
use toxi::json_response;
# #[derive(Clone)]
# struct ApiVersion(u32);

// Version-specific rate limiting
async fn v1_rate_limit_middleware<F, Fut>(req: Request, next: Next<F>) -> Result<Response>
where
    F: FnOnce(Request) -> Fut,
    Fut: std::future::Future<Output = Result<Response>>,
{
    // V1 has stricter limits
    let max_requests = 100; // per hour for v1
    check_rate_limit(&req, max_requests, "v1")?;
    next.run(req).await
}

async fn v2_rate_limit_middleware<F, Fut>(req: Request, next: Next<F>) -> Result<Response>
where
    F: FnOnce(Request) -> Fut,
    Fut: std::future::Future<Output = Result<Response>>,
{
    // V2 has higher limits
    let max_requests = 1000; // per hour for v2
    check_rate_limit(&req, max_requests, "v2")?;
    next.run(req).await
}

fn check_rate_limit(_req: &Request, _limit: usize, _version: &str) -> Result<()> {
    // Implementation would check rate limits
    Ok(())
}

// Version-aware router
async fn versioned_router(req: Request) -> Result<Response> {
    if let Some(ApiVersion(version)) = req.extensions().get::<ApiVersion>().cloned() {
        match version {
            1 => {
                // Apply v1-specific middleware and handlers
                v1_rate_limit_middleware(req, Next::new(|_req| async {
                    // V1 handler
                    Ok(json_response!({"version": "v1"}))
                })).await
            }
            2 => {
                // Apply v2-specific middleware and handlers
                v2_rate_limit_middleware(req, Next::new(|_req| async {
                    // V2 handler
                    Ok(json_response!({"version": "v2"}))
                })).await
            }
            _ => Err(Error::BadRequest(format!("API version {} is not supported", version))),
        }
    } else {
        // Default to v1
        v1_rate_limit_middleware(req, Next::new(|_req| async {
            Ok(json_response!({"version": "v1", "default": true}))
        })).await
    }
}

// A small Next type for chaining these by hand
struct Next<F> {
    handler: F,
}

impl<F> Next<F> {
    fn new(handler: F) -> Self {
        Self { handler }
    }

    async fn run<Fut>(self, req: Request) -> Result<Response>
    where
        F: FnOnce(Request) -> Fut,
        Fut: std::future::Future<Output = Result<Response>>,
    {
        (self.handler)(req).await
    }
}
```

## Testing Versioned APIs

Write tests for versioned APIs:

```rust
use toxi::prelude::*;
use toxi_testing::{test_router, TestRequest, TestResponse};
# #[derive(Clone)]
# struct ApiVersion(u32);
# impl FromRequest for ApiVersion {
#     async fn from_request(req: &mut Request) -> Result<Self> {
#         Ok(req.extensions().get::<ApiVersion>().cloned().unwrap_or(ApiVersion(1)))
#     }
# }
# use std::future::Future;
# use std::pin::Pin;
# use std::sync::Arc;
# use toxi::json_response;
# use toxi::router::Endpoint;
# type BoxFut = Pin<Box<dyn Future<Output = Result<Response>> + Send>>;
# fn header_version(req: &Request) -> Option<u32> {
#     req.headers().get("accept").and_then(|hv| hv.to_str().ok())
#         .and_then(|a| a.split("vnd.myapi.v").nth(1))
#         .and_then(|r| r.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok())
#         .or_else(|| req.headers().get("x-api-version").and_then(|hv| hv.to_str().ok()).and_then(|v| v.parse().ok()))
# }
# struct VersionLayer;
# impl<S> tower::Layer<S> for VersionLayer {
#     type Service = WithVersion<S>;
#     fn layer(&self, inner: S) -> Self::Service { WithVersion(inner) }
# }
# struct WithVersion<S>(S);
# impl<S: Endpoint> Endpoint for WithVersion<S> {
#     fn call(&self, mut req: Request) -> BoxFut {
#         let v = header_version(&req).unwrap_or(1);
#         req.extensions_mut().insert(ApiVersion(v));
#         self.0.call(req)
#     }
# }
# async fn v1_get_users() -> Result<Response> {
#     Ok(json_response!([{"id": 1, "name": "John", "email": "john@example.com"}]))
# }
# async fn v2_get_users() -> Result<Response> {
#     Ok(json_response!([{"id": 1, "name": "John", "email": "john@example.com", "profile": {"bio": "dev"}}]))
# }
# async fn get_users_by_version(ApiVersion(v): ApiVersion) -> Result<Response> {
#     match v { 2 => v2_get_users().await, _ => v1_get_users().await }
# }
# #[derive(Clone)]
# struct DeprecationInfo {
#     deprecation_date: chrono::DateTime<chrono::Utc>,
#     sunset_date: chrono::DateTime<chrono::Utc>,
#     migration_guide_url: String,
# }
# struct VersionDeprecationPolicy { deprecated_versions: std::collections::HashMap<u32, DeprecationInfo> }
# impl VersionDeprecationPolicy {
#     fn check_deprecation(&self, v: u32) -> Option<&DeprecationInfo> { self.deprecated_versions.get(&v) }
#     fn is_sunset(&self, v: u32) -> bool { self.check_deprecation(v).map_or(false, |i| chrono::Utc::now() > i.sunset_date) }
# }
# struct Deprecation<S> { inner: S, policy: Arc<VersionDeprecationPolicy> }
# impl<S: Endpoint> Endpoint for Deprecation<S> {
#     fn call(&self, req: Request) -> BoxFut {
#         let Some(ApiVersion(v)) = req.extensions().get::<ApiVersion>().cloned() else { return self.inner.call(req) };
#         if self.policy.is_sunset(v) {
#             return Box::pin(async { Ok(Response::text("gone").with_status(StatusCode::GONE)) });
#         }
#         let Some(info) = self.policy.check_deprecation(v).cloned() else { return self.inner.call(req) };
#         let fut = self.inner.call(req);
#         Box::pin(async move {
#             let mut r = fut.await?;
#             r.headers_mut().insert("X-API-Deprecated", "true".parse().unwrap());
#             r.headers_mut().insert("X-API-Sunset-Date", info.sunset_date.to_rfc3339().parse().unwrap());
#             let _ = info.migration_guide_url;
#             Ok(r)
#         })
#     }
# }
# struct DeprecationLayer(Arc<VersionDeprecationPolicy>);
# impl<S> tower::Layer<S> for DeprecationLayer {
#     type Service = Deprecation<S>;
#     fn layer(&self, inner: S) -> Self::Service { Deprecation { inner, policy: self.0.clone() } }
# }

# /*
#[tokio::test]
# */
async fn test_v1_api() {
    let mut router = Router::new();
    router.get("/api/v1/users", v1_get_users);
    let mut server = test_router(router);

    let request = TestRequest::get("/api/v1/users")
        .header("Accept", "application/json")
        .build_toxi();
    let response = TestResponse::from_toxi_response(server.call(request).await.unwrap()).await;

    response.assert_status(StatusCode::OK);

    let json: serde_json::Value = response.json().unwrap();
    assert!(json.as_array().unwrap().first().unwrap()["email"].is_string());
}

# /*
#[tokio::test]
# */
async fn test_v2_api() {
    let mut router = Router::new();
    router.get("/api/v2/users", v2_get_users);
    let mut server = test_router(router);

    let request = TestRequest::get("/api/v2/users")
        .header("Accept", "application/json")
        .build_toxi();
    let response = TestResponse::from_toxi_response(server.call(request).await.unwrap()).await;

    response.assert_status(StatusCode::OK);

    let json: serde_json::Value = response.json().unwrap();
    assert!(json.as_array().unwrap().first().unwrap()["profile"].is_object());
}

# /*
#[tokio::test]
# */
async fn test_header_versioning() {
    let mut router = Router::new().layer(VersionLayer);
    router.get("/users", get_users_by_version);
    let mut server = test_router(router);

    let request = TestRequest::get("/users")
        .header("Accept", "application/vnd.myapi.v2+json")
        .build_toxi();
    let response = TestResponse::from_toxi_response(server.call(request).await.unwrap()).await;

    response.assert_status(StatusCode::OK);

    let json: serde_json::Value = response.json().unwrap();
    assert!(json.as_array().unwrap().first().unwrap()["profile"].is_object());
}

# /*
#[tokio::test]
# */
async fn test_deprecated_version() {
    // v1 is deprecated, sunset still ahead
    let now = chrono::Utc::now();
    let mut deprecated_versions = std::collections::HashMap::new();
    deprecated_versions.insert(1, DeprecationInfo {
        deprecation_date: now - chrono::Duration::days(30),
        sunset_date: now + chrono::Duration::days(90),
        migration_guide_url: "https://docs.example.com/v1-to-v2-migration".to_string(),
    });
    let policy = Arc::new(VersionDeprecationPolicy { deprecated_versions });

    // VersionLayer is added first, so it runs first
    let mut router = Router::new().layer(VersionLayer).layer(DeprecationLayer(policy));
    router.get("/users", v1_get_users);
    let mut server = test_router(router);

    let request = TestRequest::get("/users").header("X-API-Version", "1").build_toxi();
    let raw = server.call(request).await.unwrap();

    // TestResponse keeps only status and body, so read headers first
    assert!(raw.headers().get("X-API-Deprecated").is_some());

    let response = TestResponse::from_toxi_response(raw).await;
    response.assert_status(StatusCode::OK);
}
# #[tokio::main]
# async fn main() {
#     test_v1_api().await;
#     test_v2_api().await;
#     test_header_versioning().await;
#     test_deprecated_version().await;
# }
```

## Migration Strategies

Plan for API migrations:

```rust
use std::sync::Arc;
use toxi::prelude::*;
use toxi::json_response;
# #[derive(Clone)]
# struct ApiVersion(u32);
# impl FromRequest for ApiVersion {
#     async fn from_request(req: &mut Request) -> Result<Self> {
#         Ok(req.extensions().get::<ApiVersion>().cloned().unwrap_or(ApiVersion(1)))
#     }
# }
# fn v1_response() -> Result<Response> {
#     Ok(json_response!({"data": [{"id": 1, "name": "John"}], "version": "v1"}))
# }

// Migration guide endpoint
async fn migration_guide(_req: Request) -> Result<Response> {
    Ok(json_response!({
        "v1_to_v2": {
            "breaking_changes": [
                "User objects now include profile information",
                "Response format changed to include metadata",
                "New pagination structure"
            ],
            "migration_steps": [
                "Update client libraries",
                "Modify data processing logic",
                "Update error handling",
                "Test with v2 endpoints"
            ],
            "timeline": {
                "deprecation_date": "2024-01-01",
                "sunset_date": "2024-07-01",
                "recommended_action": "Migrate to v2 before deprecation date"
            }
        }
    }))
}

// Feature flags for gradual rollout
#[derive(Clone)]
struct FeatureFlags {
    enabled_features: std::collections::HashSet<String>,
}

impl FeatureFlags {
    fn new() -> Self {
        let mut features = std::collections::HashSet::new();
        features.insert("new_user_format".to_string());
        features.insert("enhanced_pagination".to_string());
        
        Self {
            enabled_features: features,
        }
    }

    fn is_enabled(&self, feature: &str) -> bool {
        self.enabled_features.contains(feature)
    }
}

// Version with feature flags
async fn feature_flagged_handler(
    ApiVersion(version): ApiVersion,
    State(flags): State<Arc<FeatureFlags>>,
) -> Result<Response> {
    match version {
        2 => {
            let mut response_data = json!({
                "users": [
                    {
                        "id": 1,
                        "name": "John"
                    }
                ]
            });
            
            // Conditionally add features based on flags
            if flags.is_enabled("enhanced_pagination") {
                response_data["pagination"] = json!({
                    "page": 1,
                    "per_page": 10,
                    "total": 100,
                    "pages": 10
                });
            }
            
            if flags.is_enabled("new_user_format") {
                if let Some(users) = response_data["users"].as_array_mut() {
                    for user in users {
                        user["profile"] = json!({
                            "bio": "Software developer",
                            "avatar_url": "https://example.com/avatar.jpg"
                        });
                    }
                }
            }
            
            Ok(Response::json(response_data))
        }
        _ => v1_response(), // v1 behaviour for everything else
    }
}
```

## Summary

API versioning in Toxi supports multiple strategies:

- **URL-based**: `/api/v1/resource` (most common)
- **Header-based**: `Accept: application/vnd.api.v1+json`
- **Query parameter**: `?version=1`
- **Media type versioning**: Custom content types

Best practices include:
- Clear deprecation policies with advance notice
- Automated version negotiation
- Proper error handling for unsupported versions
- Comprehensive testing across versions
- Gradual migration strategies
- Feature flags for controlled rollouts

Choose the versioning strategy that best fits your API consumers' needs and your team's capabilities.