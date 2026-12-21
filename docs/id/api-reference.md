# Referensi API

## Inti (`djongrs`)

| Simbol | Kegunaan |
| --- | --- |
| `DjongApp::new(name)` | Membuat aplikasi dengan `auto_security = true` dan `max_body_bytes = 1_048_576` |
| `route`, `get`, `post`, `put`, `patch`, `delete` | Mendaftarkan rute segmen (`:param`, `*`) |
| `action(name, desc, handler)` | Mendaftarkan aksi Zero-API RPC + MCP + `llms.txt` |
| `use_middleware(fn)` | Menambahkan middleware ke pipeline permintaan |
| `plugin`, `disable_plugin`, `enable_plugin`, `unplug`, `active_plugins` | Mengelola plugin modular dan teardown |
| `handle(req) -> Response` | Dispatcher permintaan independen dari transport |
| `listen(host, port)` | Menjalankan server TCP HTTP/1.1 dengan auto-port fallback (`port..port+100`) |
| `Request`, `Response`, `Next`, `Plugin` | Tipe inti HTTP dan siklus hidup |

## Kriptografi (`djongrs::crypto`)

| Fungsi | Kegunaan |
| --- | --- |
| `sha256`, `sha1` | Digest kriptografis (`sha1` khusus TOTP RFC 6238) |
| `hmac_sha256`, `hmac_sha1` | Kode autentikasi pesan berkunci RFC 2104 |
| `pbkdf2_hmac_sha256` | Derivasi kunci RFC 8018 |
| `totp_generate`, `totp_verify`, `totp_uri` | Pembuatan, verifikasi, dan URI provisioning TOTP RFC 6238 |
| `hash_password`, `verify_password` | Hashing kata sandi PBKDF2-HMAC-SHA256 dengan salt |
| `sign_token`, `verify_token`, `sign_token_at`, `verify_token_at` | Token bertanda tangan HMAC-SHA256 dengan kedaluwarsa |
| `constant_time_eq`, `random_bytes`, `random_hex`, `unix_now` | Perbandingan constant-time, entropi, dan waktu Unix |
| `hex_encode`, `hex_decode`, `base64url_encode`, `base64url_decode`, `base32_encode`, `base32_decode` | Codec biner-ke-teks |

## Baterai (`djongrs::batteries`)

- `Cache`: `new`, `set`, `get`, `delete`, `prune`, `clear`, `len`, `is_empty`
- `JobQueue`: `new`, `enqueue`, `process_next`, `pending_count`, `dead_letters`
- `I18n`: `new`, `set_default`, `add_locale`, `t`
- `EventBus`: `new`, `on`, `off`, `emit`
- `Rbac`: `new`, `allow`, `assign_role`, `revoke_role`, `can`
- Trait `Db` & `DjongDb`: `insert`, `get`, `list`, `update`, `delete`
- `parse_env`, `load_env_file`, `env_get_or`
- `escape_csv_cell`, `to_csv`, `json_escape`, `to_ndjson`

## Keamanan (`djongrs::security`)

- `SecurityHeaders::apply`
- `CsrfProtection`: `new`, `generate_token`, `verify_token`, `verify_request`
- `RateLimiter`: `new`, `check` -> `RateLimitResult`
- `CorsConfig`: `apply`
- `resolve_safe_static_path`, `mime_type_for_path`, `serve_static_file`

Selanjutnya: [Deployment](deployment.md).
