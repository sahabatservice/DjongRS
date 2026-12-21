# Security & Longevity

DjongRS ships with security enabled by default and zero third-party crate dependencies, eliminating transitive supply-chain risk.

## Hardened Default Headers

When `app.auto_security` is `true` (the default), `SecurityHeaders::apply` attaches:

| Header | Default Value |
| --- | --- |
| `x-content-type-options` | `nosniff` |
| `x-frame-options` | `DENY` |
| `referrer-policy` | `strict-origin-when-cross-origin` |
| `x-xss-protection` | `0` |
| `permissions-policy` | `camera=(), microphone=(), geolocation=()` |

Handlers can override any header explicitly; `SecurityHeaders::apply` only fills in missing headers.

## Request Size Guard

`app.max_body_bytes` defaults to `1_048_576` (1 MiB). Oversized payloads are rejected with `413 Payload Too Large` before invoking middleware or route handlers.

## CSRF, Rate Limiting, and CORS

- `CsrfProtection`: issues and verifies stateless HMAC-SHA256 tokens using constant-time comparison, automatically allowing safe methods (`GET`, `HEAD`, `OPTIONS`).
- `RateLimiter`: thread-safe fixed-window limiter returning `RateLimitResult { allowed, limit, remaining }`.
- `CorsConfig`: explicit origin allowlist with credential handling and `Vary: Origin`.

## Pure-`std` Cryptography (`djongrs::crypto`)

- `sha256`, `hmac_sha256`, `pbkdf2_hmac_sha256`
- `sha1`, `hmac_sha1` (for RFC 6238 TOTP compatibility only)
- `totp_generate`, `totp_verify`, `totp_uri`
- `hash_password`, `verify_password` (salted PBKDF2-HMAC-SHA256)
- `sign_token`, `verify_token` (HMAC-SHA256 with Unix timestamp expiration)
- `constant_time_eq` and OS-seeded `random_bytes` / `random_hex`

See `SECURITY.md` for audit scope and vulnerability disclosure guidance.

Next: [Plugins & Extending](plugins-and-extending.md).
