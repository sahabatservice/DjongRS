**Languages:** **English** | [Bahasa Indonesia](./README.id.md)

<div align="center">

<img src="./assets/djongrs-logo.svg" alt="DjongRS Logo" width="280" />

# DjongRS

**Zero-Dependency, Memory-Safe Full-Stack Rust Framework**

[![crates.io](https://img.shields.io/crates/v/djongrs?style=flat-square&color=DEA584)](https://crates.io/crates/djongrs)
[![CI](https://img.shields.io/github/actions/workflow/status/sahabatservice/DjongRS/ci.yml?branch=main&label=CI)](https://github.com/sahabatservice/DjongRS/actions/workflows/ci.yml)
[![Docs Pages](https://img.shields.io/github/actions/workflow/status/sahabatservice/DjongRS/pages.yml?branch=main&label=Docs%20Pages)](https://github.com/sahabatservice/DjongRS/actions/workflows/pages.yml)
[![Dependencies](https://img.shields.io/badge/Dependencies-0-16a34a)](./Cargo.toml)
[![License](https://img.shields.io/badge/License-MIT-2563eb)](./LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.70%2B%20(2021)-b7410e)](https://www.rust-lang.org/)

[crates.io](https://crates.io/crates/djongrs) · [Docs](https://sahabatservice.github.io/DjongRS/) · [Playground](https://sahabatservice.github.io/DjongLang/playground.html) · [Examples](./examples/) · [Djong Ecosystem Portal](https://sahabatservice.github.io/)

</div>

---

## Overview & Philosophy

`DjongRS` is a memory-safe full-stack web framework for Rust built strictly on the Rust standard library (`std`) with **0 external crates**.

Guided by the Nusantara *Djong* ship-building philosophy of self-contained durability without iron fasteners, `DjongRS` compiles offline without a crate dependency graph, eliminates third-party supply-chain exposure, and provides pure-`std` cryptography, Zero-API RPC, MCP support, and an HTTP/1.1 TCP server in a single auditable codebase.

---

## Quick Start

Install `djongrs` from [crates.io](https://crates.io/crates/djongrs) or scaffold a new project:

```bash
cargo add djongrs
# or scaffold a new app
npx create-djong rs my-app
```

Define a minimal `src/main.rs` with segment routing, Zero-API RPC, and automatic MCP/health endpoints:

```rust
use djongrs::{DjongApp, Response};

fn main() -> std::io::Result<()> {
    let mut app = DjongApp::new("My DjongRS App");

    app.get("/users/:id", |req| {
        let id = req.params.get("id").cloned().unwrap_or_default();
        Response::json(200, format!(r#"{{"ok":true,"user_id":"{}"}}"#, id))
    });

    app.action("math.ping", "Returns a simple pong payload", |_req| {
        Response::json(200, r#"{"ok":true,"data":"pong"}"#)
    });

    app.listen("127.0.0.1", 3000)
}
```

Run tests, execute the RPC example, or scaffold a project with the built-in CLI:

```bash
cargo test --verbose
cargo run --example hello_rpc
cargo run --bin djongrs -- create my-app
```

---

## Built-in Capabilities

| Category | Capabilities |
| --- | --- |
| **Core & Routing** | Segment router (`:id`, `*`), composable middleware pipeline, auto-port HTTP/1.1 TCP server, in-memory `app.handle(Request)` testing |
| **Zero-API RPC & AI** | Built-in RPC (`/__djong/rpc/<action>`), Model Context Protocol JSON-RPC 2.0 (`/__djong/mcp`), `/__djong/llms.txt`, `/__djong/health` |
| **Enterprise Security (5 Controls)** | 1. SSRF URL guard (`is_safe_external_url`) blocking localhost, private, loopback, and reserved IP ranges<br>2. Token revocation (`TokenRevocationList` via `jti`) and brute-force lockout (`LoginGuard`)<br>3. Secret redaction (`redact_map`, `redact_headers`) for logs and HTTP headers<br>4. CSP nonce generation (`generate_csp_nonce`) and HSTS headers (`SecurityHeaders`)<br>5. Signed HMAC-SHA256 webhooks with replay verification and SSRF validation (`WebhookSigner`) |
| **Pure-`std` Cryptography & Guards** | `sha256`, `hmac_sha256`, `pbkdf2_hmac_sha256`, RFC 6238 TOTP (`totp_generate`, `totp_verify`, `totp_uri`), `sign_token`/`verify_token`, `constant_time_eq`, `CsrfProtection`, `RateLimiter`, `CorsConfig`, `resolve_safe_static_path` |
| **Plugins & Backend Batteries** | Modular plugins (`plugin`, `disable_plugin`, `enable_plugin`, `unplug` with `teardown`), `max_body_bytes` request guard, built-in backend batteries and CLI code generators (`make:route`, `make:model`, `make:plugin`, `build:docs`) |
| **Benchmark (`ubuntu-latest`)** | **2,228,849 req/s** in-process dispatch throughput (pure Rust `std`, 0 external crates) |

---

## Installation (Windows / macOS / Linux)

**crates.io (Recommended):**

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

## Documentation & Examples

- **Hosted Documentation:** [sahabatservice.github.io/DjongRS](https://sahabatservice.github.io/DjongRS/)
- **Runnable Examples (`examples/`):**
  - [Hello RPC & MCP](./examples/hello_rpc.rs)
- **Reference Chapters (`docs/`):**
  1. [Getting Started](./docs/getting-started.md)
  2. [Routing & Zero-API RPC](./docs/routing-and-rpc.md)
  3. [UI & Offline Patterns](./docs/ui-and-offline.md)
  4. [Backend Batteries](./docs/batteries-backend.md)
  5. [Security & Longevity](./docs/security-and-longevity.md)
  6. [Plugins & Extending](./docs/plugins-and-extending.md)
  7. [API Reference](./docs/api-reference.md)
  8. [Deployment](./docs/deployment.md)
  9. [Migration Guides](./docs/migration-guides.md)
  10. [Architecture](./docs/architecture.md)

---

## Djong Ecosystem

Explore the full zero-dependency multi-language ecosystem at the **[Djong Ecosystem Portal](https://sahabatservice.github.io/)**:

| Project | Runtime | Summary | Links |
| --- | --- | --- | --- |
| **DjongJS** | Node.js 22+ | Full-stack reactive framework (Signals, Zero-API RPC, SQLite, MCP) | [Repo](https://github.com/sahabatservice/DjongJS) · [Docs](https://sahabatservice.github.io/DjongJS/) |
| **DjongPY** | Python 3.11+ | Full-stack framework with ASGI 3.0, SQLite, Auth, and MCP | [Repo](https://github.com/sahabatservice/DjongPY) · [Docs](https://sahabatservice.github.io/DjongPY/) |
| **DjongPHP** | PHP 8.1+ | Zero-Composer framework with PSR-4 autoloader, SQLite, and MCP | [Repo](https://github.com/sahabatservice/DjongPHP) · [Docs](https://sahabatservice.github.io/DjongPHP/) |
| **DjongNET** | .NET 9 | Zero-NuGet C# framework on .NET BCL (239,673 req/s) | [Repo](https://github.com/sahabatservice/DjongNET) · [Docs](https://sahabatservice.github.io/DjongNET/) |
| **DjongGO** | Go 1.22+ | Single-binary `http.Handler` framework on Go stdlib (288,983 req/s) | [Repo](https://github.com/sahabatservice/DjongGO) · [Docs](https://sahabatservice.github.io/DjongGO/) |
| **DjongRS** | Rust 1.70+ | Pure-`std` memory-safe framework with zero crates (2,228,849 req/s) | [Repo](https://github.com/sahabatservice/DjongRS) · [Docs](https://sahabatservice.github.io/DjongRS/) |
| **DjongLang** | Python 3.11+ | Immutable-by-default `.djong` language with JS/Python/C11 transpiler | [Repo](https://github.com/sahabatservice/DjongLang) · [Docs](https://sahabatservice.github.io/DjongLang/) |

---

## License

[MIT](./LICENSE)
