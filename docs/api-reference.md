# API Reference

## Core (`djongrs`)

| Symbol | Purpose |
| --- | --- |
| `DjongApp::new(name)` | Creates an application with `auto_security = true` and `max_body_bytes = 1_048_576` |
| `route`, `get`, `post`, `put`, `patch`, `delete` | Registers segment routes (`:param`, `*`) |
| `action(name, desc, handler)` | Registers a Zero-API RPC + MCP + `llms.txt` action |
| `use_middleware(fn)` | Appends middleware to the request pipeline |
| `plugin`, `disable_plugin`, `enable_plugin`, `unplug`, `active_plugins` | Manages modular plugins and teardown |
| `handle(req) -> Response` | Transport-agnostic request dispatcher |
| `listen(host, port)` | Starts HTTP/1.1 TCP server with auto-port fallback (`port..port+100`) |
| `Request`, `Response`, `Next`, `Plugin` | Core HTTP and lifecycle types |

## Cryptography (`djongrs::crypto`)

| Function | Purpose |
| --- | --- |
| `sha256`, `sha1` | Cryptographic digests (`sha1` for TOTP RFC 6238 only) |
| `hmac_sha256`, `hmac_sha1` | RFC 2104 keyed message authentication codes |
| `pbkdf2_hmac_sha256` | RFC 8018 key derivation |
| `totp_generate`, `totp_verify`, `totp_uri` | RFC 6238 TOTP generation, verification, and provisioning URI |
| `hash_password`, `verify_password` | Salted PBKDF2-HMAC-SHA256 password hashing |
| `sign_token`, `verify_token`, `sign_token_at`, `verify_token_at` | Expiring HMAC-SHA256 signed tokens |
| `constant_time_eq`, `random_bytes`, `random_hex`, `unix_now` | Constant-time equality, entropy, and Unix clock |
| `hex_encode`, `hex_decode`, `base64url_encode`, `base64url_decode`, `base32_encode`, `base32_decode` | Binary-to-text codecs |

## Batteries (`djongrs::batteries`)

- `Cache`: `new`, `set`, `get`, `delete`, `prune`, `clear`, `len`, `is_empty`
- `JobQueue`: `new`, `enqueue`, `process_next`, `pending_count`, `dead_letters`
- `I18n`: `new`, `set_default`, `add_locale`, `t`
- `EventBus`: `new`, `on`, `off`, `emit`
- `Rbac`: `new`, `allow`, `assign_role`, `revoke_role`, `can`
- `Db` trait & `DjongDb`: `insert`, `get`, `list`, `update`, `delete`
- `parse_env`, `load_env_file`, `env_get_or`
- `escape_csv_cell`, `to_csv`, `json_escape`, `to_ndjson`

## Security (`djongrs::security`)

- `SecurityHeaders::apply`
- `CsrfProtection`: `new`, `generate_token`, `verify_token`, `verify_request`
- `RateLimiter`: `new`, `check` -> `RateLimitResult`
- `CorsConfig`: `apply`
- `resolve_safe_static_path`, `mime_type_for_path`, `serve_static_file`

Next: [Deployment](deployment.md).
