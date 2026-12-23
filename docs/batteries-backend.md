# Backend Batteries

The `djongrs::batteries` module provides production-ready backend primitives implemented purely with the Rust standard library.

## Cache with TTL

`Cache` is a thread-safe in-memory store with optional per-entry expiration (`Duration`):

```rust
use std::time::Duration;
use djongrs::batteries::Cache;

let cache = Cache::new();
cache.set("rate:usd", "15800", Some(Duration::from_secs(300)));
let val = cache.get("rate:usd");
```

## Priority Job Queue & Dead Letter Queue

`JobQueue` executes higher-priority jobs first (FIFO on ties), retries failures up to `max_attempts`, and moves exhausted jobs into `dead_letters()`:

```rust
use djongrs::batteries::JobQueue;

let mut queue = JobQueue::new();
queue.enqueue("email", "alice@example.com", 10, 3);
let _ = queue.process_next(|job| {
    println!("Running job {} on topic {}", job.id, job.topic);
    Ok(())
});
```

## I18n, Wildcard Events, and RBAC

| Battery | Key Methods | Highlights |
| --- | --- | --- |
| `I18n` | `add_locale`, `set_default`, `t` | `{param}` interpolation with default-locale fallback |
| `EventBus` | `on`, `off`, `emit` | Supports `*`, `order.*`, and `*.created` wildcards |
| `Rbac` | `allow`, `assign_role`, `revoke_role`, `can` | Supports wildcard `*` superuser permissions |

## Pluggable `Db` Trait & `DjongDb`

Implement the `Db` trait (`insert`, `get`, `list`, `update`, `delete`) to connect PostgreSQL, SQLite, or any custom storage engine, or use the built-in thread-safe `DjongDb` in-memory store for prototyping and testing.

## Env Loader & Safe Exports

- `parse_env` and `load_env_file`: parses `.env` files with comments, `export ` prefixes, and quoted values.
- `to_csv`: RFC 4180 CSV exporter that neutralizes spreadsheet formula injection (`=`, `+`, `-`, `@`, `\t`, `\r`) by prefixing `'`.
- `to_ndjson`: compact newline-delimited JSON exporter with proper JSON string escaping.

## Advanced Batteries

### SSE Realtime (`LiveHub` + `/__djong/live`)

Thread-safe Server-Sent Events pub/sub hub (`djongrs::batteries::LiveHub`) with bounded event history, exposed via `GET /__djong/live`.

### Native RFC 6455 WebSocket (`djongrs::ws`)

Pure `std` RFC 6455 WebSocket handshake and frame codec (`compute_accept_key`, `encode_frame`, `decode_frame`) with constants `OPCODE_TEXT`, `OPCODE_BINARY`, `OPCODE_CLOSE`, `OPCODE_PING`, and `OPCODE_PONG`:

```rust
use djongrs::ws::{compute_accept_key, decode_frame, encode_frame, OPCODE_TEXT};

let accept = compute_accept_key(client_key);
let raw = encode_frame(b"hello", OPCODE_TEXT);
let frame = decode_frame(&raw);
```

### Zero-SDK AI Client (`AiClient`, `AiMessage`)

OpenAI-compatible chat request builder with built-in SSRF validation (`is_safe_external_url`) and injectable transport (`chat_with_transport`):

```rust
use djongrs::batteries::{AiClient, AiMessage};

let client = AiClient::new("https://api.openai.com/v1", api_key, "gpt-4o-mini");
let req = client.build_chat_request(&[AiMessage::user("Explain Rust ownership.")])?;
```

### Telemetry & Prometheus (`Telemetry` + `/__djong/metrics`)

Thread-safe HTTP request, error, and latency collector rendering Prometheus text exposition format at `GET /__djong/metrics`.

### Circuit Breaker (`CircuitBreaker`)

Pure `std` resilience primitive implementing the `CLOSED` / `OPEN` / `HALF_OPEN` state machine to prevent cascading failures across downstream calls.

### Visual Studio UI (`/__djong/studio`)

Built-in zero-dependency developer dashboard at `GET /__djong/studio` displaying registered routes, RPC actions, plugins, and live health telemetry.

Next: [Security & Longevity](security-and-longevity.md).
