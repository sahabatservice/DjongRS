# Keamanan & Ketahanan

DjongRS mengaktifkan keamanan secara default dan menggunakan nol crate eksternal, menghilangkan risiko rantai pasok dari dependensi transitif.

## Header Keamanan Bawaan

Saat `app.auto_security` bernilai `true` (default), `SecurityHeaders::apply` menambahkan:

| Header | Nilai Default |
| --- | --- |
| `x-content-type-options` | `nosniff` |
| `x-frame-options` | `DENY` |
| `referrer-policy` | `strict-origin-when-cross-origin` |
| `x-xss-protection` | `0` |
| `permissions-policy` | `camera=(), microphone=(), geolocation=()` |

Handler tetap dapat menimpa header apa pun secara eksplisit karena `SecurityHeaders::apply` hanya mengisi header yang belum ada.

## Batas Ukuran Permintaan

`app.max_body_bytes` bernilai default `1_048_576` (1 MiB). Payload yang melebihi batas langsung ditolak dengan `413 Payload Too Large`.

## CSRF, Rate Limiting, dan CORS

- `CsrfProtection`: menerbitkan dan memverifikasi token HMAC-SHA256 secara stateless dengan perbandingan constant-time, otomatis meloloskan metode aman (`GET`, `HEAD`, `OPTIONS`).
- `RateLimiter`: pembatas laju fixed-window yang thread-safe dengan hasil `RateLimitResult { allowed, limit, remaining }`.
- `CorsConfig`: daftar asal eksplisit dengan dukungan kredensial dan `Vary: Origin`.

## Kriptografi Murni `std` (`djongrs::crypto`)

- `sha256`, `hmac_sha256`, `pbkdf2_hmac_sha256`
- `sha1`, `hmac_sha1` (khusus kompatibilitas TOTP RFC 6238)
- `totp_generate`, `totp_verify`, `totp_uri`
- `hash_password`, `verify_password` (PBKDF2-HMAC-SHA256 dengan salt acak)
- `sign_token`, `verify_token` (HMAC-SHA256 dengan waktu kedaluwarsa Unix)
- `constant_time_eq`, `random_bytes`, `random_hex`

Lihat `SECURITY.md` untuk cakupan audit dan prosedur pelaporan kerentanan.

## Kontrol Keamanan Enterprise

Modul `djongrs::security` menyediakan lima kontrol keamanan tingkat enterprise yang dibangun murni menggunakan Rust `std`.

### 1. Pelindung SSRF (`is_safe_external_url`)

Validasi URL eksternal sebelum melakukan permintaan HTTP keluar atau mengirim webhook:

```rust
use djongrs::security::is_safe_external_url;

assert!(is_safe_external_url("https://api.example.com/hook"));
assert!(!is_safe_external_url("http://localhost:8080/admin"));
assert!(!is_safe_external_url("http://10.0.0.5/internal"));
assert!(!is_safe_external_url("http://169.254.169.254/latest/meta-data/"));
assert!(!is_safe_external_url("http://[::1]/"));
```

Memblokir skema non-HTTP(S), `localhost`, `*.local`, loopback (`127.0.0.0/8`, `::1`), jaringan privat RFC1918, metadata cloud link-local (`169.254.169.254`), serta rentang IPv6 privat/link-local/IPv4-mapped.

### 2. CSP + Nonce Per-Permintaan & HSTS (`SecurityHeaders`, `generate_csp_nonce`)

Buat nonce CSP acak 16-byte base64url dan terapkan header `Content-Security-Policy` serta `Strict-Transport-Security` (HSTS):

```rust
use djongrs::security::{generate_csp_nonce, SecurityHeaders};

let nonce = generate_csp_nonce();
let mut policy = SecurityHeaders::default();
policy.csp = Some(format!("default-src 'self'; script-src 'self' 'nonce-{}'", nonce));
policy.hsts = true; // menambahkan Strict-Transport-Security: max-age=31536000; includeSubDomains
```

### 3. Pencabutan Token (`TokenRevocationList`) & Penguncian Brute-Force (`LoginGuard`)

Catat identifier token `jti` yang dicabut beserta TTL opsionalnya, serta kunci akun atau IP setelah percobaan login gagal berulang:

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

### 4. Redaksi Rahasia Otomatis (`redact_map`, `redact_headers`)

Samarkan nilai pada key sensitif (`password`, `secret`, `token`, `authorization`, `cookie`, `set-cookie`, `api_key`, `apikey`, `x-api-key`) menjadi `"[REDACTED]"` sebelum ditulis ke log:

```rust
use djongrs::security::{redact_headers, redact_map};

let safe_fields = redact_map(&fields);
let safe_headers = redact_headers(&req.headers);
```

### 5. Webhook HMAC-SHA256 dengan Jendela Replay (`WebhookSigner`)

Tandatangani payload webhook, verifikasi secara constant-time dengan jendela replay 300 detik, dan validasi URL tujuan terhadap SSRF:

```rust
use djongrs::security::WebhookSigner;

let signer = WebhookSigner::new(b"whsec_live_123".to_vec());
let sig = signer.sign(b"{\"event\":\"paid\"}", timestamp);
assert!(signer.verify(b"{\"event\":\"paid\"}", &sig, timestamp, 300));
assert!(signer.validate_url("https://partner.example.com/webhook"));
```

Selanjutnya: [Plugin & Ekstensi](plugins-and-extending.md).
