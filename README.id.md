**Bahasa:** [English](./README.md) | **Bahasa Indonesia**

<div align="center">

<img src="./assets/djongrs-logo.svg" alt="Logo DjongRS" width="280" />

# DjongRS

**Framework Full-Stack Rust Tanpa Dependensi Eksternal & Aman Memori**

[![crates.io](https://img.shields.io/crates/v/djongrs?style=flat-square&color=DEA584)](https://crates.io/crates/djongrs)
[![CI](https://img.shields.io/github/actions/workflow/status/sahabatservice/DjongRS/ci.yml?branch=main&label=CI)](https://github.com/sahabatservice/DjongRS/actions/workflows/ci.yml)
[![Docs Pages](https://img.shields.io/github/actions/workflow/status/sahabatservice/DjongRS/pages.yml?branch=main&label=Docs%20Pages)](https://github.com/sahabatservice/DjongRS/actions/workflows/pages.yml)
[![Dependencies](https://img.shields.io/badge/Dependencies-0-16a34a)](./Cargo.toml)
[![License](https://img.shields.io/badge/License-MIT-2563eb)](./LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.70%2B%20(2021)-b7410e)](https://www.rust-lang.org/)

[crates.io](https://crates.io/crates/djongrs) · [Dokumentasi](https://sahabatservice.github.io/DjongRS/id/) · [Playground](https://sahabatservice.github.io/DjongLang/playground.html) · [Contoh](./examples/) · [Portal Ekosistem Djong](https://sahabatservice.github.io/)

</div>

---

## Ringkasan & Filosofi

`DjongRS` adalah framework web full-stack aman memori untuk Rust yang dibangun sepenuhnya di atas pustaka standar Rust (`std`) dengan **0 crate eksternal**.

Mengikuti filosofi kapal *Djong* Nusantara yang mengutamakan ketahanan mandiri tanpa paku besi, `DjongRS` dapat dikompilasi secara offline tanpa graf dependensi crate, menghilangkan paparan supply-chain pihak ketiga, serta menyediakan kriptografi murni `std`, Zero-API RPC, dukungan MCP, dan server TCP HTTP/1.1 dalam satu basis kode yang mudah diaudit.

---

## Mulai Cepat

Pasang `djongrs` dari [crates.io](https://crates.io/crates/djongrs) atau buat proyek baru dengan scaffolding:

```bash
cargo add djongrs
# atau buat proyek baru
npx create-djong rs my-app
```

Definisikan file minimal `src/main.rs` dengan router segmen, Zero-API RPC, serta endpoint MCP dan kesehatan otomatis:

```rust
use djongrs::{DjongApp, Response};

fn main() -> std::io::Result<()> {
    let mut app = DjongApp::new("Aplikasi DjongRS");

    app.get("/users/:id", |req| {
        let id = req.params.get("id").cloned().unwrap_or_default();
        Response::json(200, format!(r#"{{"ok":true,"user_id":"{}"}}"#, id))
    });

    app.action("math.ping", "Mengembalikan payload pong sederhana", |_req| {
        Response::json(200, r#"{"ok":true,"data":"pong"}"#)
    });

    app.listen("127.0.0.1", 3000)
}
```

Jalankan pengujian, contoh RPC, atau buat proyek baru dengan CLI bawaan:

```bash
cargo test --verbose
cargo run --example hello_rpc
cargo run --bin djongrs -- create my-app
```

---

## Kemampuan Bawaan

| Kategori | Kemampuan |
| --- | --- |
| **Inti & Routing** | Router segmen (`:id`, `*`), pipeline middleware komposabel, server TCP HTTP/1.1 dengan auto-port fallback, pengujian in-memory via `app.handle(Request)` |
| **Zero-API RPC & AI** | RPC bawaan (`/__djong/rpc/<action>`), Model Context Protocol JSON-RPC 2.0 (`/__djong/mcp`), `/__djong/llms.txt`, `/__djong/health` |
| **Keamanan Enterprise (5 Kontrol)** | 1. Proteksi URL SSRF (`is_safe_external_url`) memblokir localhost, IP privat, loopback, dan rentang reserved<br>2. Pencabutan token (`TokenRevocationList` via `jti`) dan lockout brute-force (`LoginGuard`)<br>3. Redaksi rahasia (`redact_map`, `redact_headers`) untuk log dan header HTTP<br>4. Generasi CSP nonce (`generate_csp_nonce`) dan header HSTS (`SecurityHeaders`)<br>5. Webhook bertanda tangan HMAC-SHA256 dengan verifikasi replay dan validasi SSRF (`WebhookSigner`) |
| **Kriptografi & Guard Murni `std`** | `sha256`, `hmac_sha256`, `pbkdf2_hmac_sha256`, TOTP RFC 6238 (`totp_generate`, `totp_verify`, `totp_uri`), `sign_token`/`verify_token`, `constant_time_eq`, `CsrfProtection`, `RateLimiter`, `CorsConfig`, `resolve_safe_static_path` |
| **Plugin & Baterai Backend** | Plugin modular (`plugin`, `disable_plugin`, `enable_plugin`, `unplug` dengan `teardown`), guard ukuran body `max_body_bytes`, baterai backend bawaan, serta generator CLI (`make:route`, `make:model`, `make:plugin`, `build:docs`) |
| **Benchmark (`ubuntu-latest`)** | **2.228.849 req/s** throughput dispatch in-process (murni Rust `std`, 0 crate eksternal) |

---

## Instalasi (Windows / macOS / Linux)

**crates.io (Direkomendasikan):**

```bash
cargo add djongrs
npx create-djong rs my-app
```

**Windows (PowerShell):**

```powershell
winget install Rustlang.Rustup
git clone https://github.com/sahabatservice/DjongRS.git
cd DjongRS
cargo run --bin djongrs -- doctor
cargo test
```

**macOS (rustup):**

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
git clone https://github.com/sahabatservice/DjongRS.git
cd DjongRS
cargo run --bin djongrs -- doctor
cargo test
```

**Linux (Ubuntu / Debian):**

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
git clone https://github.com/sahabatservice/DjongRS.git
cd DjongRS
cargo run --bin djongrs -- doctor
cargo test
```

---

## Dokumentasi & Contoh

- **Dokumentasi Online:** [sahabatservice.github.io/DjongRS/id](https://sahabatservice.github.io/DjongRS/id/)
- **Contoh Siap Jalan (`examples/`):**
  - [Hello RPC & MCP](./examples/hello_rpc.rs)
- **Bab Referensi (`docs/id/`):**
  1. [Memulai](./docs/id/getting-started.md)
  2. [Routing & Zero-API RPC](./docs/id/routing-and-rpc.md)
  3. [UI & Pola Offline](./docs/id/ui-and-offline.md)
  4. [Baterai Backend](./docs/id/batteries-backend.md)
  5. [Keamanan & Ketahanan](./docs/id/security-and-longevity.md)
  6. [Plugin & Ekstensi](./docs/id/plugins-and-extending.md)
  7. [Referensi API](./docs/id/api-reference.md)
  8. [Deployment](./docs/id/deployment.md)
  9. [Panduan Migrasi](./docs/id/migration-guides.md)
  10. [Arsitektur](./docs/id/architecture.md)

---

## Ekosistem Djong

Jelajahi seluruh ekosistem multi-bahasa tanpa dependensi eksternal di **[Portal Ekosistem Djong](https://sahabatservice.github.io/)**:

| Proyek | Runtime | Ringkasan | Tautan |
| --- | --- | --- | --- |
| **DjongJS** | Node.js 22+ | Framework reaktif full-stack (Signals, Zero-API RPC, SQLite, MCP) | [Repo](https://github.com/sahabatservice/DjongJS) · [Docs](https://sahabatservice.github.io/DjongJS/id/) |
| **DjongPY** | Python 3.11+ | Framework full-stack dengan ASGI 3.0, SQLite, Auth, dan MCP | [Repo](https://github.com/sahabatservice/DjongPY) · [Docs](https://sahabatservice.github.io/DjongPY/id/) |
| **DjongPHP** | PHP 8.1+ | Framework tanpa Composer dengan autoloader PSR-4, SQLite, dan MCP | [Repo](https://github.com/sahabatservice/DjongPHP) · [Docs](https://sahabatservice.github.io/DjongPHP/id/) |
| **DjongNET** | .NET 9 | Framework C# tanpa NuGet di atas .NET BCL (239.673 req/s) | [Repo](https://github.com/sahabatservice/DjongNET) · [Docs](https://sahabatservice.github.io/DjongNET/id/) |
| **DjongGO** | Go 1.22+ | Framework single-binary `http.Handler` di atas stdlib Go (288.983 req/s) | [Repo](https://github.com/sahabatservice/DjongGO) · [Docs](https://sahabatservice.github.io/DjongGO/id/) |
| **DjongRS** | Rust 1.70+ | Framework Rust aman memori murni `std` tanpa crate (2.228.849 req/s) | [Repo](https://github.com/sahabatservice/DjongRS) · [Docs](https://sahabatservice.github.io/DjongRS/id/) |
| **DjongLang** | Python 3.11+ | Bahasa `.djong` immutable-by-default dengan transpiler JS/Python/C11 | [Repo](https://github.com/sahabatservice/DjongLang) · [Docs](https://sahabatservice.github.io/DjongLang/id/) |

---

## Lisensi

[MIT](./LICENSE)
