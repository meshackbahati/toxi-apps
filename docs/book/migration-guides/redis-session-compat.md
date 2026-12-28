# Redis Session Compatibility (Node -> Toxi)

This guide keeps users logged in during migration.

## Compatibility goals

- Preserve cookie name and signing behavior.
- Preserve Redis key namespace and TTL policy.
- Preserve session invalidation semantics.

## What toxi-auth's sessions do

`toxi_auth::SessionLayer` with a `RedisSessionStore` uses a fixed cookie named `toxi_session` (unsigned, `SameSite=Lax`, `Secure` and `HttpOnly` as you configure), and stores each session as its own JSON `Session` record under `<prefix>:<sha256 of the id>`. `RedisSessionStore::with_legacy_lookup` also reads `<prefix>:<id>`, which covers Toxi's own older keys. None of that matches a Node session store's cookie name, signature or record format, so the built-in layer will not read existing Node sessions as they are.

To keep users logged in, read the existing cookie and Redis record yourself during the transition: implement `toxi_auth::SessionStore` over the Node format, or write a small middleware that resolves the legacy cookie to a user.

## Migration approach

1. Run Toxi and Node against the same Redis session store.
2. Validate that your Toxi reader resolves existing session records.
3. Keep session payload backward-compatible through transition.

## Checklist

- Same cookie attributes (`Secure`, `HttpOnly`, `SameSite`, `Path`, `Domain`)
- Same rotation/renewal logic
- Same logout and forced-revoke behavior

## Rollout

- Start with read-only session validation endpoints.
- Enable write/update only after parity checks pass.
- Keep dual read tolerance for one release cycle.
