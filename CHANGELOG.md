# Changelog

All notable changes to DjongRS are documented in this file.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and Semantic Versioning.

## [0.1.0] - 2026-12-18

### Added
- Zero-dependency Rust 2021 core (`DjongApp`) built strictly on `std` (0 external crates).
- Segment router supporting `:param` captures, `*` wildcards, and HTTP method helpers (`get`, `post`, `put`, `patch`, `delete`, `route`).
- Middleware pipeline (`use_middleware`, `Next`) with short-circuit support.
- Plugin lifecycle (`Plugin` trait, `plugin`, `disable_plugin`, `enable_plugin`, `unplug` with `teardown`).
- Zero-API RPC (`POST /__djong/rpc/<name>`), Model Context Protocol (`POST /__djong/mcp` for `tools/list` and `tools/call`), `/__djong/llms.txt`, `/__djong/health`, and auto-port HTTP/1.1 TCP server.
- `crypto` module: SHA-256, SHA-1, HMAC-SHA256, HMAC-SHA1, PBKDF2-HMAC-SHA256, RFC 6238 TOTP (`totp_generate`, `totp_verify`, `totp_uri`), constant-time equality, password hashing/verification, and HMAC-signed expiring tokens.
- `batteries` module: `Cache` with TTL, `JobQueue` with priority/retry/DLQ, `I18n`, wildcard `EventBus`, `Rbac`, pluggable `Db` trait + `DjongDb` in-memory store, `.env` loader, formula-safe CSV export, and NDJSON export.
- `security` module: `SecurityHeaders`, `CsrfProtection`, `RateLimiter`, `CorsConfig`, and path-traversal-safe static file serving.
- `djongrs` CLI binary: `create`, `dev`, `start`, `make:*` generators, `secret`, `doctor`, `info`, and `build:docs` static documentation generator.
- 10 bilingual documentation chapters (English and Bahasa Indonesia) and GitHub Pages workflow.
