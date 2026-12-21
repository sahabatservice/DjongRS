# Arsitektur

DjongRS mengikuti filosofi pembuatan kapal *Djong* Nusantara: sambungan kayu yang saling mengunci kuat (Rust `std`), tanpa paku besi yang mudah berkarat (0 crate eksternal), dan kompartemen modular (plugin serta baterai) yang tetap tangguh lintas dekade.

## Struktur Crate

```text
src/
  lib.rs          DjongApp, Request, Response, Router, Middleware, Plugin, RPC, MCP, server TCP
  crypto.rs       SHA-256, SHA-1, HMAC, PBKDF2, TOTP (RFC 6238), hash kata sandi, token bertanda tangan
  batteries.rs    Cache, JobQueue + DLQ, I18n, EventBus, Rbac, trait Db + DjongDb, Env, CSV/NDJSON
  security.rs     SecurityHeaders, CsrfProtection, RateLimiter, CorsConfig, penyaji file statis aman
  bin/
    djongrs.rs    CLI scaffolding, generator, pembuat secret, doctor, info, build:docs
```

## Siklus Permintaan

1. **TCP Listener**: `DjongApp::listen` mengikat port pertama yang tersedia pada rentang `port..port+100` dan mengurai permintaan HTTP/1.1 menjadi `Request`.
2. **Penjaga Ukuran Body**: Menolak body di atas `max_body_bytes` dengan `413 Payload Too Large`.
3. **Pipeline Middleware**: Middleware aktif berjalan berurutan melalui `Next::run`.
4. **Dispatch**: Memeriksa endpoint bawaan (`/__djong/health`, `/__djong/llms.txt`, `/__djong/mcp`, `/__djong/rpc/*`) sebelum mencocokkan rute segmen aktif.
5. **Header Keamanan**: Menerapkan `SecurityHeaders` saat `auto_security` aktif.

## Isolasi Plugin

Saat `app.plugin(p)` dipanggil, `DjongApp` menandai nama plugin aktif pada setiap rute, aksi, dan middleware yang didaftarkan di dalam `p.register(app)`. Hal ini memungkinkan `disable_plugin`, `enable_plugin`, dan `unplug` beserta `teardown()` berjalan bersih tanpa menyisakan handler yatim.
