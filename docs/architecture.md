# Architecture

DjongRS follows the Nusantara *Djong* shipbuilding philosophy: strong interlocking timber (Rust `std`), zero fragile iron nails (0 external crates), and modular compartments (plugins and batteries) that remain seaworthy over decades.

## Crate Layout

```text
src/
  lib.rs          DjongApp, Request, Response, Router, Middleware, Plugin, RPC, MCP, TCP server
  crypto.rs       SHA-256, SHA-1, HMAC, PBKDF2, TOTP (RFC 6238), password hashing, signed tokens
  batteries.rs    Cache, JobQueue + DLQ, I18n, EventBus, Rbac, Db trait + DjongDb, Env, CSV/NDJSON
  security.rs     SecurityHeaders, CsrfProtection, RateLimiter, CorsConfig, safe static files
  bin/
    djongrs.rs    CLI scaffolding, generators, secret generator, doctor, info, build:docs
```

## Request Lifecycle

1. **TCP Listener**: `DjongApp::listen` binds the first available port in `port..port+100` and parses incoming HTTP/1.1 requests into `Request`.
2. **Body Limit Guard**: Rejects bodies exceeding `max_body_bytes` with `413 Payload Too Large`.
3. **Middleware Pipeline**: Active middlewares execute in registration order via `Next::run`.
4. **Dispatch**: Checks built-in endpoints (`/__djong/health`, `/__djong/llms.txt`, `/__djong/mcp`, `/__djong/rpc/*`) before matching active segment routes.
5. **Security Headers**: Applies `SecurityHeaders` when `auto_security` is enabled.

## Plugin Isolation

During `app.plugin(p)`, `DjongApp` records the active plugin name on every route, action, and middleware registered inside `p.register(app)`. This enables instant `disable_plugin`, `enable_plugin`, and clean `unplug` with `teardown()` without leaking dangling handlers.
