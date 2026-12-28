# Authentication and Authorization

Toxi provides authentication and authorization building blocks to secure your web applications.

## Overview

The authentication module includes:

- JWT token authentication
- Session management
- OAuth2 integration
- API key authentication
- Role-based access control (RBAC)
- Password hashing and verification
- Email verification
- Password reset
- Two-factor authentication (2FA)

These are parts, not a finished login system: there are no built-in routes,
user table or login page. You write the handlers and call these from them.

## Installation

`auth` is in the default feature set, together with `database`, which the
role, permission, API key and token-store parts need:

```toml
[dependencies]
toxi = "4"
```

OAuth2 and the Redis session store are opt in:

```toml
[dependencies]
toxi = { version = "4", features = ["auth-oauth2", "auth-redis"] }
```

With `default-features = false, features = ["auth"]` you get JWT, sessions,
password hashing and the TOTP maths, and no database crate is compiled.

## JWT Authentication

JSON Web Tokens (JWT) provide stateless authentication for your applications.

### Setting up JWT Manager

```rust
use toxi::auth::JwtManager;

// read the secret from the environment, never a literal in real code
let secret = std::env::var("JWT_SECRET").unwrap_or_else(|_| "dev-only".to_string());
let jwt_manager = JwtManager::new(secret);
```

Build one `JwtManager` at start-up and share it (it is not `Clone`, so wrap
it in an `Arc`). It derives its keys once.

### Creating Tokens

```rust
use toxi::auth::{Claims, JwtManager};

fn main() -> Result<(), toxi::auth::AuthError> {
    let jwt_manager = JwtManager::new("secret-key".to_string());

    // user id, lifetime in seconds
    let claims = Claims::new("user-id".to_string(), 3600);

    let token = jwt_manager.generate_token(&claims)?;
    println!("Generated token: {}", token);
    Ok(())
}
```

`create_token(user_id, secret, expiry_secs)` does the same in one call, but
builds a new manager each time. Fine for tests and scripts.

### Verifying Tokens

```rust
use toxi::auth::JwtManager;

let jwt_manager = JwtManager::new("secret-key".to_string());
let token = "your.jwt.token.here";

match jwt_manager.verify(token) {
    Ok(claims) => {
        println!("Valid token for user: {}", claims.sub);
    }
    Err(e) => {
        println!("Invalid token: {}", e);
    }
}
```

Verification checks the HS256 signature and requires `exp` to be in the
future (60 seconds of leeway). There is no issuer or audience check. Nothing
keeps a list of issued tokens, so a token is good until it expires: keep
lifetimes short, and use sessions when a login must be revocable.

### JWT Claims

The `Claims` struct:

| Field | Type | Meaning |
|---|---|---|
| `sub` | `String` | Subject, normally the user id |
| `exp` | `usize` | Expiry, Unix seconds |
| `iat` | `usize` | Issued at, Unix seconds |
| `nbf` | `usize` | Not before, Unix seconds |
| `roles` | `Option<Vec<String>>` | Left out of the token when `None` |
| `permissions` | `Option<Vec<String>>` | Left out when `None` |

```rust
use toxi::auth::Claims;

// sets iat and nbf to now, exp to now + 3600
let claims = Claims::new("user-id".to_string(), 3600)
    .with_roles(vec!["admin".to_string()])
    .with_permissions(vec!["posts.write".to_string()]);

assert!(claims.has_role("admin"));
assert!(!claims.has_permission("posts.delete"));
```

### JWT in Request Handlers

```rust
use std::sync::Arc;
use toxi::prelude::*;
use toxi::auth::JwtManager;

async fn protected_handler(mut req: Request) -> Result<Response> {
    let State(jwt_manager): State<Arc<JwtManager>> = State::from_request(&mut req).await?;

    // Authorization: Bearer <token>
    let token = req
        .headers()
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .ok_or_else(|| Error::Unauthorized("Missing or malformed authorization header".to_string()))?;

    match jwt_manager.verify(token) {
        Ok(claims) => Ok(toxi::json_response!({
            "message": "Access granted",
            "user_id": claims.sub
        })),
        Err(_) => Err(Error::Unauthorized("Invalid token".to_string())),
    }
}

let mut router = Router::new();
router.with_state(Arc::new(JwtManager::new("secret-key".to_string())));
router.get("/protected", protected_handler);
```

A handler that takes the raw `Request` cannot also take extractors, so it
calls `State::from_request` itself to reach what `router.with_state` stored.
`toxi::auth::middleware::AuthLayer` does the same check as a tower layer for
a whole service and inserts the `Claims` into the request extensions.

## Session Management

Toxi provides session management for stateful authentication.

### Session Stores

```rust
use std::sync::Arc;
use toxi::auth::{InMemorySessionStore, SessionManager, SessionStore};

// In-memory store (for development, or a single process)
let store: Arc<dyn SessionStore> = Arc::new(InMemorySessionStore::new());
let session_manager = SessionManager::new(store);

// Redis store, needs the `auth-redis` feature:
// let store: Arc<dyn SessionStore> =
//     Arc::new(toxi::auth::RedisSessionStore::new("redis://127.0.0.1/", "myapp:session")?);
```

Stores key sessions by the SHA-256 of the session id, so a dump of the store
yields nothing replayable. An expired session is refused on read.

### Working with Sessions

```rust
use std::sync::Arc;
use toxi::prelude::*;
use toxi::auth::{Session, SessionManager};

fn internal(e: impl std::fmt::Display) -> Error {
    Error::InternalServerError(e.to_string())
}

async fn login_handler(State(sessions): State<Arc<SessionManager>>) -> Result<Response> {
    // after the password checked out
    let mut session = Session::new("12345".to_string(), 3600);
    session.set_data("username".to_string(), json!("john_doe"));

    let session_id = sessions.create(session).await.map_err(internal)?;

    let mut response = toxi::json_response!({ "message": "Login successful" });

    // the id goes in a cookie, nowhere else
    let cookie = format!(
        "session_id={session_id}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=3600"
    );
    response
        .headers_mut()
        .insert("set-cookie", cookie.parse().map_err(internal)?);

    Ok(response)
}

async fn profile_handler(
    cookies: Cookies,
    State(sessions): State<Arc<SessionManager>>,
) -> Result<Response> {
    if let Some(session_id) = cookies.get("session_id") {
        if let Some(session) = sessions.get(session_id).await.map_err(internal)? {
            return Ok(toxi::json_response!({
                "user_id": session.user_id,
                "username": session.get_data("username")
            }));
        }
    }

    Err(Error::Unauthorized("not authenticated".to_string()))
}

let mut router = Router::new();
router.with_state(Arc::new(SessionManager::new_memory()));
router.post("/login", login_handler);
router.get("/profile", profile_handler);
```

Create a new session at login rather than reusing an id from before the user
signed in. `toxi::auth::SessionLayer` can load the session from a
`toxi_session` cookie for every request and put an `Arc<Session>` in the
request extensions.

## Password Hashing

Argon2id with a fresh random salt per password:

```rust
use toxi::auth::{hash_password, verify_password};

fn main() -> Result<(), toxi::auth::AuthError> {
    let password = "user-password";
    let hashed = hash_password(password)?; // a PHC string, "$argon2id$..."

    if verify_password(password, &hashed)? {
        println!("Password is correct");
    } else {
        println!("Password is incorrect");
    }
    Ok(())
}
```

`verify_password` answers `Ok(false)` for a wrong password; an `Err` means the
stored string is not a valid hash. When no account matches the submitted
email, call `verify_password_or_dummy(password, None)` so the unknown-user
path costs the same time as a real check. Both functions are slow on purpose;
under load run them in `tokio::task::spawn_blocking`.

## API Key Authentication

API keys provide an alternative authentication method for machine-to-machine
communication. They live in an `api_keys` table (needs the `database` feature)
and only the SHA-256 of a key is stored:

```rust,no_run
use std::sync::Arc;
use toxi::auth::{ApiKey, ApiKeyMiddleware};
use toxi::prelude::*;

async fn issue(db: &DbPool, user_id: i64) -> DbResult<String> {
    // the plaintext key exists only here, show it to the user once
    let (_record, key) = ApiKey::create_for_user(db, user_id, "ci-deploy", None).await?;
    Ok(key)
}

async fn authenticate(db: Arc<dyn Database>, req: &mut Request) -> Result<i64> {
    // looks at `Authorization: Bearer <key>`, then `X-API-Key`
    ApiKeyMiddleware::new(db).authenticate(req).await
}
```

The fourth argument of `create_for_user` is an optional `expires_at` in Unix
seconds. `authenticate` returns the owner's user id and also inserts it into
the request extensions as an `i64`. A key in the `api_key` query parameter is
refused unless you opt in with `ApiKeyMiddleware::new(db).allow_query_param()`,
because URLs end up in logs and `Referer` headers. `ApiKey::revoke(db, key_id,
user_id)` deletes a key.

## Role-Based Access Control (RBAC)

Roles and permissions are rows in the database (`roles`, `permissions`,
`role_permissions` and `user_roles` tables, which you create in a migration).
`Role` and `Permission` are the row types, and `AuthorizationService` assigns
and checks them:

```rust,no_run
use std::sync::Arc;
use toxi::auth::AuthorizationService;
use toxi::prelude::*;

async fn rbac(pool: DbPool) -> DbResult<()> {
    let db: Arc<dyn Database> = Arc::new(pool);
    let auth = AuthorizationService::new(db);

    // user 42 gets role 1 (say, "admin")
    auth.assign_role(42, 1).await?;

    if auth.user_can(42, "posts.delete").await? {
        println!("user 42 may delete posts");
    }
    let roles: Vec<Role> = auth.user_roles(42).await?;
    println!("{} roles", roles.len());
    Ok(())
}
```

### Authorization Checks

`RequireRole` and `RequirePermission` read the user id (an `i64`) that
`AuthLayer`, `SessionLayer` or `ApiKeyMiddleware` put on the request, and look
the user up in the database. Call `require`, which refuses the request with
an error:

```rust,no_run
use std::sync::Arc;
use toxi::prelude::*;
use toxi::auth::RequireRole;

async fn admin_handler(mut req: Request) -> Result<Response> {
    let State(db): State<Arc<dyn Database>> = State::from_request(&mut req).await?;

    // 401 with no user, 403 without the role
    RequireRole::new("admin", db).require(&req).await?;

    Ok(toxi::json_response!({
        "message": "Admin access granted"
    }))
}

fn routes(db: Arc<dyn Database>) -> Router {
    let mut router = Router::new();
    router.with_state(db);
    router.get("/admin", admin_handler);
    router
}
```

`check` is there too, but it returns a `Granted` value rather than refusing
the request, so `check(&req).await?` on its own lets everyone through. Use
`require` unless you branch on the answer.

## OAuth2 Integration

Behind the `auth-oauth2` feature. Toxi provides an OAuth2 client for
third-party sign-in:

```rust,no_run
use toxi::auth::oauth2::{generate_pkce, OAuth2Client, ProviderConfig};

async fn demo() -> Result<(), toxi::auth::AuthError> {
    // Google, with its endpoints and default scopes
    let config = ProviderConfig::google().to_config(
        "your-client-id".to_string(),
        "your-client-secret".to_string(),
        "http://localhost:3000/auth/callback".to_string(),
    );
    let oauth_client = OAuth2Client::new(config);

    // start: keep `state` and `verifier` in the user's session
    let (verifier, challenge) = generate_pkce();
    let auth_url = oauth_client.authorization_url("random-state", Some(&challenge))?;
    println!("send the user to {auth_url}");

    // callback: `code` and `state` come from the query string
    let token = oauth_client
        .exchange_code_with_state("code", "state-from-query", "random-state", Some(&verifier))
        .await?;
    let user_info = oauth_client.get_userinfo(&token.access_token).await?;
    println!("{user_info}");
    Ok(())
}
```

`exchange_code_with_state` refuses a callback whose `state` does not match
the one you stored, which stops a forged callback. `ProviderConfig::github()`
and `microsoft()` exist too; for any other provider fill in an `OAuth2Config`
by hand.

## Complete Authentication Example

Here's a complete example showing user registration, login, and protected routes:

```rust,no_run
use toxi::prelude::*;
use toxi::auth::{hash_password, verify_password_or_dummy, Claims, JwtManager};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

struct AppState {
    jwt_manager: JwtManager,
    // In a real app, you'd use a proper database
    users: Mutex<HashMap<String, User>>,
}

#[derive(Clone)]
struct User {
    id: String,
    email: String,
    password_hash: String,
}

#[derive(Deserialize)]
struct Credentials {
    email: String,
    password: String,
}

fn internal(e: impl std::fmt::Display) -> Error {
    Error::InternalServerError(e.to_string())
}

async fn register_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<Credentials>,
) -> Result<Response> {
    if state.users.lock().unwrap().values().any(|u| u.email == payload.email) {
        return Err(Error::BadRequest("User already exists".to_string()));
    }

    // argon2 is slow on purpose, keep it off the runtime threads
    let password = payload.password;
    let password_hash = tokio::task::spawn_blocking(move || hash_password(&password))
        .await
        .map_err(internal)?
        .map_err(internal)?;

    let user = User {
        id: uuid::Uuid::new_v4().to_string(),
        email: payload.email,
        password_hash,
    };
    state.users.lock().unwrap().insert(user.id.clone(), user.clone());

    Ok(toxi::json_response!({
        "message": "User registered successfully",
        "user_id": user.id
    }))
}

async fn login_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<Credentials>,
) -> Result<Response> {
    let user = state
        .users
        .lock()
        .unwrap()
        .values()
        .find(|u| u.email == payload.email)
        .cloned();

    // same cost whether or not the email exists
    let ok = verify_password_or_dummy(
        &payload.password,
        user.as_ref().map(|u| u.password_hash.as_str()),
    )
    .map_err(internal)?;

    match user {
        Some(user) if ok => {
            let claims = Claims::new(user.id.clone(), 7 * 24 * 3600);
            let token = state.jwt_manager.generate_token(&claims).map_err(internal)?;
            Ok(toxi::json_response!({
                "message": "Login successful",
                "token": token,
                "user_id": user.id
            }))
        }
        _ => Err(Error::Unauthorized("Invalid email or password".to_string())),
    }
}

// raw Request here, so the state comes out by hand
async fn protected_handler(mut req: Request) -> Result<Response> {
    let State(state): State<Arc<AppState>> = State::from_request(&mut req).await?;

    let token = req
        .headers()
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .ok_or_else(|| Error::Unauthorized("Missing or invalid authorization header".to_string()))?;

    match state.jwt_manager.verify(token) {
        Ok(claims) => Ok(toxi::json_response!({
            "message": "Access to protected resource granted",
            "user_id": claims.sub
        })),
        Err(_) => Err(Error::Unauthorized("Invalid token".to_string())),
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let secret = std::env::var("JWT_SECRET")
        .map_err(|_| Error::InternalServerError("JWT_SECRET is not set".to_string()))?;

    let app_state = Arc::new(AppState {
        jwt_manager: JwtManager::new(secret),
        users: Mutex::new(HashMap::new()),
    });

    let mut router = Router::new();
    router.with_state(app_state);
    router.post("/register", register_handler);
    router.post("/login", login_handler);
    router.get("/protected", protected_handler);

    Server::new(router).listen("127.0.0.1:3000").await
}
```

## Security Best Practices

1. **Use strong secrets** for JWT signing, read from the environment
2. **Implement proper rate limiting** on login and 2FA routes to prevent brute-force attacks
3. **Use HTTPS in production** to encrypt all authentication data
4. **Hash passwords** with Argon2 (`hash_password` does this)
5. **Validate and sanitize** all user inputs
6. **Implement proper session timeout** and cleanup mechanisms
7. **Use secure cookie settings** (HttpOnly, Secure, SameSite)
8. **Regularly rotate** secrets and API keys
9. **Log authentication attempts** for security monitoring
10. **Implement multi-factor authentication** for sensitive operations: `toxi::auth::security::two_factor` has TOTP, and its `TotpGuard` throttles attempts and refuses a code that was already used in its time step. `two_factor::enable` and `get_secret` store the secret sealed with a `TotpCipher`, so keep that key outside the database
