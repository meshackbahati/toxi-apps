# Authentication

Authentication in Toxi provides multiple methods to verify user identity. This chapter covers various authentication mechanisms including JWT, sessions, API keys, and OAuth2.

## Overview

Toxi provides authentication support including:
- JSON Web Tokens (JWT)
- Session-based authentication
- API key authentication
- OAuth2 integration
- Role-based access control (RBAC)
- Password hashing and verification
- Two-factor authentication (TOTP)

All of it lives in `toxi::auth`, behind the `auth` feature (on by default).
Roles, permissions, API keys and the token stores also need `database` (on by
default); OAuth2 is `auth-oauth2` and the Redis session store is `auth-redis`.
These are parts rather than a finished login system: you write the handlers
and call them.

## JWT Authentication

JSON Web Tokens provide stateless authentication. `Claims` carries the user
id in `sub`, the timestamps, and optional roles and permissions; a
`JwtManager` signs and verifies them with HS256:

```rust,no_run
use std::sync::Arc;
use toxi::prelude::*;
use toxi::auth::{verify_password_or_dummy, Claims, JwtManager};

#[derive(Deserialize)]
struct LoginRequest {
    username: String,
    password: String,
}

fn generate_jwt(jwt: &JwtManager, user_id: &str, role: &str) -> Result<String> {
    // valid for 24 hours
    let claims = Claims::new(user_id.to_string(), 24 * 3600)
        .with_roles(vec![role.to_string()]);
    jwt.generate_token(&claims)
        .map_err(|e| Error::InternalServerError(e.to_string()))
}

fn verify_jwt(jwt: &JwtManager, token: &str) -> Result<Claims> {
    jwt.verify(token)
        .map_err(|_| Error::Unauthorized("Invalid or expired token".to_string()))
}

// Login endpoint
async fn login(
    State(jwt): State<Arc<JwtManager>>,
    Json(credentials): Json<LoginRequest>,
) -> Result<Response> {
    if verify_credentials(&credentials.username, &credentials.password).await? {
        let token = generate_jwt(&jwt, &credentials.username, "user")?;

        Ok(toxi::json_response!({
            "token": token,
            "expires_in": 86400 // 24 hours in seconds
        }))
    } else {
        Err(Error::Unauthorized("Invalid credentials".to_string()))
    }
}

async fn verify_credentials(username: &str, password: &str) -> Result<bool> {
    // look the stored Argon2 hash up in your users table
    let stored: Option<String> = find_password_hash(username).await;
    // the dummy keeps an unknown user as slow as a wrong password
    verify_password_or_dummy(password, stored.as_deref())
        .map_err(|e| Error::InternalServerError(e.to_string()))
}
# async fn find_password_hash(_username: &str) -> Option<String> { None }
# fn main() {
#     let _ = verify_jwt;
#     let secret = std::env::var("JWT_SECRET").unwrap_or_default();
#     let mut router = Router::new();
#     router.with_state(Arc::new(JwtManager::new(secret)));
#     router.post("/login", login);
# }
```

Build one `JwtManager` at start-up from a secret in the environment and
share it in an `Arc`. Verification requires a valid signature and an `exp`
in the future (60 seconds of leeway); there is no issuer or audience check.
Tokens cannot be revoked before they expire, so keep lifetimes short or use
sessions.

## JWT Middleware

`AuthLayer` protects every route of a service: it reads
`Authorization: Bearer <token>`, answers 401 when it is missing or invalid,
and otherwise inserts the `Claims` (and an `i64` when `sub` is numeric) into
the request extensions:

```rust,no_run
use toxi::prelude::*;
use toxi::auth::middleware::AuthLayer;
use toxi::auth::Claims;

// Protected route using the authenticated user
async fn protected_route(req: Request) -> Result<Response> {
    let claims = req
        .extensions()
        .get::<Claims>()
        .ok_or_else(|| Error::Unauthorized("not signed in".to_string()))?;

    Ok(toxi::json_response!({
        "message": "Access granted",
        "user_id": claims.sub,
        "roles": claims.roles
    }))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    router.get("/me", protected_route);

    let secret = std::env::var("JWT_SECRET").expect("JWT_SECRET");
    let service = ServiceBuilder::new()
        .layer(AuthLayer::new(secret))
        .service(router);

    Server::new(service).listen("127.0.0.1:3000").await
}
```

Every request through that service needs a token. A missing or invalid one
gets a `401` response with `WWW-Authenticate: Bearer`; a CORS preflight
(`OPTIONS` with `Origin` and `Access-Control-Request-Method`) passes through
without one. To guard only some paths, put the public routes in a second
router, or check the token in the handler as in the next sections.

## Session Authentication

Session-based authentication stores user state on the server and gives the
browser a random id in a cookie. `SessionLayer` loads the session named by
the `toxi_session` cookie on each request and puts an `Arc<Session>` in the
request extensions; your login and logout handlers create and delete them:

```rust,no_run
use std::sync::Arc;
use toxi::prelude::*;
use toxi::auth::{InMemorySessionStore, Session, SessionLayer, SessionManager, SessionStore};

#[derive(Deserialize)]
struct LoginRequest {
    username: String,
    password: String,
}
# async fn verify_credentials(_u: &str, _p: &str) -> bool { false }

fn internal(e: impl std::fmt::Display) -> Error {
    Error::InternalServerError(e.to_string())
}

// Login handler for session-based auth
async fn session_login(
    State(sessions): State<Arc<SessionManager>>,
    Json(credentials): Json<LoginRequest>,
) -> Result<Response> {
    if !verify_credentials(&credentials.username, &credentials.password).await {
        return Err(Error::Unauthorized("Invalid credentials".to_string()));
    }

    // a fresh session (and id) at every login
    let mut session = Session::new(credentials.username, 24 * 3600);
    session.set_data("role".to_string(), json!("user"));
    let session_id = sessions.create(session).await.map_err(internal)?;

    let mut response = toxi::json_response!({ "message": "Login successful" });
    let cookie = format!(
        "toxi_session={session_id}; HttpOnly; Secure; SameSite=Lax; Max-Age={}; Path=/",
        24 * 3600
    );
    response.headers_mut().insert("set-cookie", cookie.parse().map_err(internal)?);
    Ok(response)
}

async fn whoami(req: Request) -> Result<Response> {
    let session = req
        .extensions()
        .get::<Arc<Session>>()
        .ok_or_else(|| Error::Unauthorized("No session found".to_string()))?;
    Ok(Response::text(session.user_id.clone()))
}

#[tokio::main]
async fn main() -> Result<()> {
    // one store, shared by the layer and the handlers
    let store: Arc<dyn SessionStore> = Arc::new(InMemorySessionStore::new());

    let mut router = Router::new();
    router.with_state(Arc::new(SessionManager::new(store.clone())));
    router.post("/login", session_login);
    router.get("/me", whoami);

    let service = ServiceBuilder::new()
        .layer(SessionLayer::with_defaults(store))
        .service(router);

    Server::new(service).listen("127.0.0.1:3000").await
}
```

`SessionLayer::with_defaults` sets a secure, HttpOnly cookie with a one hour
`Max-Age`. Stores key sessions by the SHA-256 of the id, and an expired
session is refused on read. For several processes use `RedisSessionStore`
(`auth-redis`).

## API Key Authentication

API key authentication for service-to-service communication. Keys live in an
`api_keys` table and only their SHA-256 is stored; the plaintext is returned
once, when the key is created:

```rust,no_run
use std::sync::Arc;
use toxi::prelude::*;
use toxi::auth::{ApiKey, ApiKeyMiddleware};

async fn issue_key(db: &DbPool, user_id: i64) -> DbResult<String> {
    // name, optional expires_at (Unix seconds)
    let (_record, key) = ApiKey::create_for_user(db, user_id, "billing-service", None).await?;
    Ok(key) // show it once, it cannot be read back
}

// Protected endpoint for API key users
async fn api_protected_route(mut req: Request) -> Result<Response> {
    let State(db): State<Arc<dyn Database>> = State::from_request(&mut req).await?;

    // `Authorization: Bearer <key>` or `X-API-Key: <key>`
    let user_id = ApiKeyMiddleware::new(db).authenticate(&mut req).await?;

    Ok(toxi::json_response!({
        "message": "API access granted",
        "user_id": user_id
    }))
}
# fn main() {
#     let _ = issue_key;
#     let mut router = Router::new();
#     router.get("/api/data", api_protected_route);
# }
```

A key in an `api_key` query parameter is refused unless you build the
middleware with `.allow_query_param()`: URLs end up in access logs, proxies
and `Referer` headers. `authenticate` also puts the owner's id on the request
as an `i64`, so the role checks below work for API key callers too.

## Password Hashing

`hash_password` uses Argon2id with a fresh random salt and returns a PHC
string (`$argon2id$...`) that holds the parameters, salt and hash in one
column:

```rust,no_run
use toxi::prelude::*;
use toxi::auth::hash_password;

// Example usage in user registration
#[derive(Deserialize)]
struct RegisterRequest {
    username: String,
    email: String,
    password: String,
}

async fn register_user(Json(registration): Json<RegisterRequest>) -> Result<Response> {
    // Argon2 is slow on purpose, so keep it off the async workers
    let password = registration.password;
    let password_hash = tokio::task::spawn_blocking(move || hash_password(&password))
        .await
        .map_err(|e| Error::InternalServerError(e.to_string()))?
        .map_err(|e| Error::InternalServerError(e.to_string()))?;

    save_user_to_db(registration.username, registration.email, password_hash).await?;

    Ok(toxi::json_response!({
        "message": "User registered successfully"
    }))
}

async fn save_user_to_db(_username: String, _email: String, _password_hash: String) -> Result<()> {
    // INSERT INTO users ...
    Ok(())
}
# fn main() { let mut r = Router::new(); r.post("/register", register_user); }
```

Check a login with `verify_password(password, &stored_hash)`, which answers
`Ok(false)` for a wrong password, or with `verify_password_or_dummy` when the
account may not exist, as in the JWT example above.

## OAuth2 Integration

OAuth2 support for third-party authentication, behind `auth-oauth2`.
`ProviderConfig` knows the Google, GitHub and Microsoft endpoints; the state
and PKCE verifier go in the user's session between the redirect and the
callback:

```rust,no_run
use std::sync::Arc;
use toxi::prelude::*;
use toxi::auth::oauth2::{generate_pkce, OAuth2Client, ProviderConfig};
use toxi::auth::{Session, SessionManager};

#[derive(Deserialize)]
struct OAuthCallback {
    code: String,
    state: String,
}

fn internal(e: impl std::fmt::Display) -> Error {
    Error::InternalServerError(e.to_string())
}

fn google_client() -> OAuth2Client {
    OAuth2Client::new(ProviderConfig::google().to_config(
        std::env::var("GOOGLE_CLIENT_ID").unwrap_or_default(),
        std::env::var("GOOGLE_CLIENT_SECRET").unwrap_or_default(),
        "http://localhost:3000/auth/google/callback".to_string(),
    ))
}

// OAuth2 redirect for Google
async fn google_oauth_redirect(State(sessions): State<Arc<SessionManager>>) -> Result<Response> {
    let state = uuid::Uuid::new_v4().to_string();
    let (verifier, challenge) = generate_pkce();

    // a pre-login session that only remembers the state and verifier
    let mut pending = Session::new(String::new(), 600);
    pending.set_data("oauth_state".to_string(), json!(state));
    pending.set_data("pkce_verifier".to_string(), json!(verifier));
    let pending_id = sessions.create(pending).await.map_err(internal)?;

    let auth_url = google_client()
        .authorization_url(&state, Some(&challenge))
        .map_err(internal)?;

    let mut res = Response::text("")
        .with_status(StatusCode::FOUND);
    res.headers_mut().insert("location", auth_url.parse().map_err(internal)?);
    res.headers_mut().insert(
        "set-cookie",
        format!("oauth_pending={pending_id}; HttpOnly; Secure; SameSite=Lax; Path=/auth")
            .parse()
            .map_err(internal)?,
    );
    Ok(res)
}

// OAuth2 callback handler
async fn google_oauth_callback(
    cookies: Cookies,
    State(sessions): State<Arc<SessionManager>>,
    Query(params): Query<OAuthCallback>,
) -> Result<Response> {
    let pending_id = cookies
        .get("oauth_pending")
        .ok_or_else(|| Error::BadRequest("no pending login".to_string()))?;
    let pending = sessions
        .get(pending_id)
        .await
        .map_err(internal)?
        .ok_or_else(|| Error::BadRequest("login expired".to_string()))?;
    sessions.delete(pending_id).await.map_err(internal)?;

    let expected = pending.get_data("oauth_state").and_then(|v| v.as_str()).unwrap_or_default();
    let verifier = pending.get_data("pkce_verifier").and_then(|v| v.as_str());

    let client = google_client();
    // refuses a state that does not match, which stops a forged callback
    let tokens = client
        .exchange_code_with_state(&params.code, &params.state, expected, verifier)
        .await
        .map_err(|_| Error::Unauthorized("OAuth2 exchange failed".to_string()))?;

    let user_info = client.get_userinfo(&tokens.access_token).await.map_err(internal)?;
    let google_id = user_info["sub"].as_str().unwrap_or_default().to_string();

    // the real session for the signed-in user
    let session_id = sessions
        .create(Session::new(google_id, 24 * 3600))
        .await
        .map_err(internal)?;

    let mut res = toxi::json_response!({
        "message": "Authentication successful",
        "user": user_info
    });
    res.headers_mut().insert(
        "set-cookie",
        format!("toxi_session={session_id}; HttpOnly; Secure; SameSite=Lax; Path=/")
            .parse()
            .map_err(internal)?,
    );
    Ok(res)
}
# fn main() {
#     let mut r = Router::new();
#     r.get("/auth/google", google_oauth_redirect);
#     r.get("/auth/google/callback", google_oauth_callback);
# }
```

## Role-Based Access Control (RBAC)

Roles and permissions are rows in your database: `roles`, `permissions`
(each with a `name`, `resource` and `action`), `role_permissions` and
`user_roles`. You create these tables in a migration. `AuthorizationService`
manages them, and `RequireRole` / `RequirePermission` guard a handler:

```rust,no_run
use std::sync::Arc;
use toxi::prelude::*;
use toxi::auth::{AuthorizationService, RequirePermission, RequireRole};

async fn setup(db: Arc<dyn Database>) -> DbResult<()> {
    let auth = AuthorizationService::new(db);
    auth.assign_role(42, 1).await?; // user 42 gets role id 1

    let can_delete = auth.user_can(42, "users.delete").await?;
    let roles: Vec<Role> = auth.user_roles(42).await?;
    println!("{can_delete} {}", roles.len());
    Ok(())
}

// Example route with RBAC protection
async fn admin_only_route(mut req: Request) -> Result<Response> {
    let State(db): State<Arc<dyn Database>> = State::from_request(&mut req).await?;

    // 401 without a user id on the request, 403 without the role
    RequireRole::new("admin", db.clone()).require(&req).await?;
    RequirePermission::new("users.delete", db).require(&req).await?;

    let user_id = req.extensions().get::<i64>().copied();
    Ok(toxi::json_response!({
        "message": "Admin access granted",
        "user_id": user_id
    }))
}
# fn main() { let _ = setup; let mut r = Router::new(); r.delete("/users/:id", admin_only_route); }
```

The guards read the user id as an `i64` from the request extensions, where
`AuthLayer` (numeric `sub`), `SessionLayer` and `ApiKeyMiddleware` put it, so
they need numeric user ids. Always call `require`. `check` returns a
`Granted` value instead of refusing, so a bare `check(&req).await?` lets
everyone through; use it only when you branch on the answer.

## Two-Factor Authentication (2FA)

TOTP codes, the six digit kind from an authenticator app, are in
`toxi::auth::security::two_factor`. The secret is stored in
`users.two_factor_secret`, sealed with a `TotpCipher` (AES-256-GCM under a
key your application holds), because unlike a password it has to be read
back to check a code:

```rust,no_run
use std::sync::Arc;
use toxi::prelude::*;
use toxi::auth::security::two_factor::{self, CodeCheck, TotpGuard};
use toxi::auth::TotpCipher;

#[derive(Clone)]
struct AppState {
    db: DbPool,
    cipher: Arc<TotpCipher>,
    totp: Arc<TotpGuard>,
}

fn internal(e: impl std::fmt::Display) -> Error {
    Error::InternalServerError(e.to_string())
}

// Generate 2FA setup
async fn generate_2fa_setup(user_id: i64, email: &str) -> Result<Response> {
    let secret = two_factor::generate_secret();
    // render this as a QR code for the authenticator app
    let otpauth_url = two_factor::generate_provisioning_uri(&secret, email, "Toxi App")
        .map_err(internal)?;

    // keep `secret` (in the session, say) until the user proves they scanned it
    Ok(toxi::json_response!({
        "user_id": user_id,
        "secret": secret,
        "otpauth_url": otpauth_url
    }))
}

// Verify 2FA token, then turn 2FA on
async fn confirm_2fa(state: &AppState, user_id: i64, secret: &str, code: &str) -> Result<()> {
    if !matches!(state.totp.check(user_id, secret, code), CodeCheck::Accepted) {
        return Err(Error::BadRequest("Invalid 2FA token".to_string()));
    }
    two_factor::enable(&state.db, user_id, secret, &state.cipher)
        .await
        .map_err(internal)
}

// At login, after the password
async fn second_factor(state: &AppState, user_id: i64, code: &str) -> Result<()> {
    let Some(secret) = two_factor::get_secret(&state.db, user_id, &state.cipher)
        .await
        .map_err(internal)?
    else {
        return Ok(()); // 2FA not enabled
    };

    match state.totp.check(user_id, &secret, code) {
        CodeCheck::Accepted => Ok(()),
        CodeCheck::RateLimited => Err(Error::RateLimited("too many attempts".to_string())),
        CodeCheck::Replayed | CodeCheck::Rejected => {
            Err(Error::Unauthorized("2FA verification required".to_string()))
        }
    }
}

fn build_state(db: DbPool) -> Result<AppState> {
    // 64 hex characters, kept outside the database
    let key = std::env::var("TOTP_KEY").map_err(internal)?;
    Ok(AppState {
        db,
        cipher: Arc::new(TotpCipher::from_hex(&key).map_err(internal)?),
        totp: Arc::new(TotpGuard::new()),
    })
}
# fn main() { let _ = (generate_2fa_setup, confirm_2fa, second_factor, build_state); }
```

`TotpGuard::new()` allows five attempts per user per minute and refuses a
code from a time step that was already used, so a code cannot be replayed.
Its state is per process. `two_factor::verify_code` is the bare check with
neither protection; do not use it for logins. Codes are SHA-1, six digits,
30 second steps, one step of clock skew either way.

## Security Best Practices

### 1. Secure Token Storage

Tokens you mail out (email verification, password reset) should be long,
random and stored hashed. `toxi::auth::security::email_verification` and
`password_reset` do both: `create_token` returns the only plaintext copy and
the database keeps its SHA-256.

```rust
use toxi::auth::security::email_verification;

let token = email_verification::generate_token();
assert_eq!(token.len(), 64); // 32 random bytes, hex
```

### 2. Rate Limiting for Auth Attempts

```rust,no_run
use toxi::prelude::*;
use toxi::middleware::{RateLimitConfig, RateLimiter};

async fn guard_login(limiter: &RateLimiter, client_ip: &str) -> Result<()> {
    // sliding window, keyed by client and endpoint
    if !limiter.check(client_ip, "/login").await {
        return Err(Error::RateLimited("too many login attempts".to_string()));
    }
    Ok(())
}

let limiter = RateLimiter::new(RateLimitConfig {
    requests_per_minute: 5,
    requests_per_hour: Some(30),
});
# let _ = (guard_login, limiter);
```

### 3. Session Regeneration

```rust,no_run
use toxi::auth::{AuthError, Session, SessionManager};

// new id after login, so a planted id is worthless (session fixation)
async fn regenerate_session(
    sessions: &SessionManager,
    old_session_id: &str,
    user_id: String,
) -> Result<String, AuthError> {
    sessions.delete(old_session_id).await?;
    sessions.create(Session::new(user_id, 3600)).await
}
```

## Summary

Authentication in Toxi provides multiple secure methods:

- **JWT**: Stateless authentication with tokens
- **Sessions**: Server-side state management
- **API Keys**: Service-to-service authentication
- **Password Hashing**: Argon2id credential storage
- **OAuth2**: Third-party authentication integration
- **RBAC**: Role-based access control
- **2FA**: Two-factor authentication support

Key security practices include:
- Using strong password hashing
- Implementing rate limiting
- Securing token storage and transmission
- Validating all inputs
- Following authentication best practices
