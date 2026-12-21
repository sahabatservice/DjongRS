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

Selanjutnya: [Plugin & Ekstensi](plugins-and-extending.md).
