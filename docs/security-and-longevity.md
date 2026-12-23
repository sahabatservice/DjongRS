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

## Enterprise Security Controls

The `djongrs::security` module provides five enterprise security controls implemented with pure Rust `std`.

### 1. SSRF Guard (`is_safe_external_url`)

Validate external URLs before issuing outbound HTTP requests or webhooks:

```rust
use djongrs::security::is_safe_external_url;

assert!(is_safe_external_url("https://api.example.com/hook"));
assert!(!is_safe_external_url("http://localhost:8080/admin"));
assert!(!is_safe_external_url("http://10.0.0.5/internal"));
assert!(!is_safe_external_url("http://169.254.169.254/latest/meta-data/"));
assert!(!is_safe_external_url("http://[::1]/"));
```

Blocks non-HTTP(S) schemes, `localhost`, `*.local`, loopback (`127.0.0.0/8`, `::1`), RFC1918 private networks, link-local cloud metadata (`169.254.169.254`), and private/link-local/IPv4-mapped IPv6 ranges.

### 2. CSP + Per-Request Nonce & HSTS (`SecurityHeaders`, `generate_csp_nonce`)

Generate cryptographically random 16-byte base64url CSP nonces and attach `Content-Security-Policy` and `Strict-Transport-Security` (HSTS) headers:

```rust
use djongrs::security::{generate_csp_nonce, SecurityHeaders};

let nonce = generate_csp_nonce();
let mut policy = SecurityHeaders::default();
policy.csp = Some(format!("default-src 'self'; script-src 'self' 'nonce-{}'", nonce));
policy.hsts = true; // adds Strict-Transport-Security: max-age=31536000; includeSubDomains
```

### 3. Token Revocation (`TokenRevocationList`) & Brute-Force Lockout (`LoginGuard`)

Track revoked `jti` token identifiers with optional TTLs and lock out repeated failed logins per account or IP:

```rust
use std::time::Duration;
use djongrs::security::{LoginGuard, TokenRevocationList};

let revocations = TokenRevocationList::new();
revocations.revoke("jti_123", Some(Duration::from_secs(3600)));
assert!(revocations.is_revoked("jti_123"));
revocations.prune_expired();

let guard = LoginGuard::new(5, Duration::from_secs(900));
let locked = guard.record_failure("alice@example.com");
assert_eq!(guard.is_locked_out("alice@example.com"), locked);
guard.reset("alice@example.com");
```

### 4. Automatic Secret Redaction (`redact_map`, `redact_headers`)

Mask sensitive keys (`password`, `secret`, `token`, `authorization`, `cookie`, `set-cookie`, `api_key`, `apikey`, `x-api-key`) with `"[REDACTED]"` before logging:

```rust
use djongrs::security::{redact_headers, redact_map};

let safe_fields = redact_map(&fields);
let safe_headers = redact_headers(&req.headers);
```

### 5. Webhooks HMAC-SHA256 with Replay Window (`WebhookSigner`)

Sign webhook payloads, verify in constant time with a 300-second replay window, and validate target URLs against SSRF:

```rust
use djongrs::security::WebhookSigner;

let signer = WebhookSigner::new(b"whsec_live_123".to_vec());
let sig = signer.sign(b"{\"event\":\"paid\"}", timestamp);
assert!(signer.verify(b"{\"event\":\"paid\"}", &sig, timestamp, 300));
assert!(signer.validate_url("https://partner.example.com/webhook"));
```

Next: [Plugins & Extending](plugins-and-extending.md).
