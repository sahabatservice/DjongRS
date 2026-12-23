# Baterai Backend

Modul `djongrs::batteries` menyediakan komponen backend siap pakai yang dibangun murni menggunakan Rust standard library.

## Cache dengan TTL

`Cache` adalah penyimpanan kunci-nilai di memori yang aman untuk multithread dengan dukungan kedaluwarsa (`Duration`):

```rust
use std::time::Duration;
use djongrs::batteries::Cache;

let cache = Cache::new();
cache.set("kurs:usd", "15800", Some(Duration::from_secs(300)));
let val = cache.get("kurs:usd");
```

## Antrean Pekerjaan Berprioritas & DLQ

`JobQueue` mengeksekusi pekerjaan berprioritas tertinggi lebih dahulu (FIFO jika sama), mengulang kegagalan hingga `max_attempts`, lalu memindahkan pekerjaan gagal ke `dead_letters()`:

```rust
use djongrs::batteries::JobQueue;

let mut queue = JobQueue::new();
queue.enqueue("email", "alice@example.com", 10, 3);
let _ = queue.process_next(|job| {
    println!("Memproses job {} pada topik {}", job.id, job.topic);
    Ok(())
});
```

## I18n, EventBus Wildcard, dan RBAC

| Baterai | Metode Utama | Keunggulan |
| --- | --- | --- |
| `I18n` | `add_locale`, `set_default`, `t` | Interpolasi `{param}` dengan fallback bahasa bawaan |
| `EventBus` | `on`, `off`, `emit` | Mendukung wildcard `*`, `order.*`, dan `*.created` |
| `Rbac` | `allow`, `assign_role`, `revoke_role`, `can` | Mendukung izin wildcard `*` untuk superuser |

## Trait `Db` Pluggable & `DjongDb`

Implementasikan trait `Db` (`insert`, `get`, `list`, `update`, `delete`) untuk menghubungkan PostgreSQL, SQLite, atau mesin penyimpanan lain, atau gunakan `DjongDb` di memori untuk prototipe dan pengujian.

## Pemuat Env & Ekspor Aman

- `parse_env` dan `load_env_file`: mengurai file `.env` lengkap dengan komentar, prefiks `export `, dan tanda kutip.
- `to_csv`: pengekspor CSV RFC 4180 yang menetralkan injeksi formula spreadsheet (`=`, `+`, `-`, `@`, `\t`, `\r`) dengan prefiks `'`.
- `to_ndjson`: pengekspor Newline-Delimited JSON dengan escaping string JSON yang tepat.

## Baterai Lanjutan

### SSE Realtime (`LiveHub` + `/__djong/live`)

Hub pub/sub Server-Sent Events yang thread-safe (`djongrs::batteries::LiveHub`) dengan riwayat event terbatas, disajikan melalui `GET /__djong/live`.

### WebSocket Native RFC 6455 (`djongrs::ws`)

Handshake dan codec frame WebSocket RFC 6455 murni `std` (`compute_accept_key`, `encode_frame`, `decode_frame`) dengan konstanta `OPCODE_TEXT`, `OPCODE_BINARY`, `OPCODE_CLOSE`, `OPCODE_PING`, dan `OPCODE_PONG`:

```rust
use djongrs::ws::{compute_accept_key, decode_frame, encode_frame, OPCODE_TEXT};

let accept = compute_accept_key(client_key);
let raw = encode_frame(b"hello", OPCODE_TEXT);
let frame = decode_frame(&raw);
```

### Klien AI Zero-SDK (`AiClient`, `AiMessage`)

Pembuat permintaan chat OpenAI-compatible dengan validasi SSRF bawaan (`is_safe_external_url`) dan transport yang dapat diinjeksi (`chat_with_transport`):

```rust
use djongrs::batteries::{AiClient, AiMessage};

let client = AiClient::new("https://api.openai.com/v1", api_key, "gpt-4o-mini");
let req = client.build_chat_request(&[AiMessage::user("Jelaskan ownership di Rust.")])?;
```

### Telemetri & Prometheus (`Telemetry` + `/__djong/metrics`)

Pengumpul metrik permintaan HTTP, error, dan latensi yang thread-safe dengan keluaran format teks Prometheus pada `GET /__djong/metrics`.

### Circuit Breaker (`CircuitBreaker`)

Primitif ketahanan murni `std` dengan state machine `CLOSED` / `OPEN` / `HALF_OPEN` untuk mencegah kegagalan berantai pada panggilan layanan hilir.

### Visual Studio UI (`/__djong/studio`)

Dashboard pengembang bawaan tanpa dependensi di `GET /__djong/studio` yang menampilkan route terdaftar, RPC actions, plugin, dan telemetri kesehatan runtime.

Selanjutnya: [Keamanan & Ketahanan](security-and-longevity.md).
