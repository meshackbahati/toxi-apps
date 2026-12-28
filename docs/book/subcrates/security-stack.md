# Security and Identity Crates

## `toxi-auth`

Main modules/exports:

- password hashing (Argon2id): `PasswordHasher`, `hash_password`, `verify_password`, `verify_password_or_dummy`
- JWT: `JwtManager`, `create_token`, `verify_token`, `Claims`
- middleware: `AuthMiddleware` and its `AuthLayer` (`toxi_auth::middleware`)
- RBAC: `Role`, `Permission`
- sessions: `Session`, `SessionStore`, `InMemorySessionStore`, `RedisSessionStore`, `SessionManager`
- session middleware: `SessionMiddleware`, `SessionLayer`
- OAuth helpers: `OAuth2Client`, `OAuth2Config`, `ProviderConfig`, `OAuth2Provider`
- authorization guards/services: `RequireRole`, `RequirePermission` (`require()` refuses, `check()` returns `Granted`), `AuthorizationService`
- API keys: `ApiKey`, `ApiKeyMiddleware` (stored as SHA-256; query string only with `allow_query_param()`)
- security flows: email verification, password reset (tokens stored hashed), TOTP two-factor with `TotpGuard` and `TotpCipher` (secret stored encrypted)

Error model:

- `AuthError`

Features: `database` (RBAC, API keys, token stores), `redis` (Redis session store) and `oauth2`, all on by default in the crate. Through `toxi`, `auth` brings the crate without them; `database`, `auth-redis` and `auth-oauth2` add them.

## `toxi-security`

Main APIs:

- symmetric crypto: `encrypt`, `decrypt`, `AesKey`
- hashing/HMAC: `sha256`, `sha512`, `hmac_sha256`, `verify_hmac_sha256`
- secure randomness: `random_bytes`, `random_hex`, `secure_token`, `random_alphanumeric`, `random_range`, `try_random_range`
- sanitization: `sanitize_html`, `escape_html`, `strip_tags`

Use for cryptographic primitives and input sanitization utilities.
