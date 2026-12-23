# Getting Started with DjongRS

DjongRS is a zero-dependency, memory-safe full-stack Rust web framework built strictly on the Rust standard library (`std`). Because it uses zero external crates, it compiles offline, avoids supply-chain bloat, and stays maintainable for decades.

## Prerequisites

- Rust 1.70+ (Rust 2021 edition) with `cargo`

## Quick Start

Install the crate from [crates.io](https://crates.io/crates/djongrs) or scaffold a new project:

```bash
cargo add djongrs
# or scaffold a new app
npx create-djong rs my-app
```

Or create a new project using the built-in CLI:

```bash
cargo run --bin djongrs -- create my-app
cd my-app
cargo run
```

Or define an application directly in `src/main.rs`:

```rust
use djongrs::{DjongApp, Response};

fn main() -> std::io::Result<()> {
    let mut app = DjongApp::new("My DjongRS App");

    app.get("/", |_| Response::text(200, "Hello from DjongRS"));
    app.action("ping", "Health check ping", |_| {
        Response::json(200, r#"{"ok":true,"data":"pong"}"#)
    });

    app.listen("127.0.0.1", 3000)
}
```

## Built-In Endpoints

Every `DjongApp` exposes four operational endpoints automatically:

| Endpoint | Method | Purpose |
| --- | --- | --- |
| `/__djong/health` | `GET` | JSON health check with route, action, and plugin counts |
| `/__djong/llms.txt` | `GET` | Plain-text manifest of all active RPC actions for AI agents |
| `/__djong/rpc/<name>` | `POST` | Zero-API RPC invocation for registered actions |
| `/__djong/mcp` | `POST` | Model Context Protocol JSON-RPC 2.0 (`tools/list`, `tools/call`) |

## CLI Overview

| Command | Description |
| --- | --- |
| `djongrs create <name>` | Scaffold a new DjongRS project |
| `djongrs dev` / `start` | Run in development or release mode |
| `djongrs make:<kind> <name>` | Generate `route`, `model`, `controller`, `view`, `middleware`, `plugin`, `module`, or `test` |
| `djongrs secret` | Generate a 32-byte cryptographically random hex secret |
| `djongrs doctor` | Inspect local environment and project layout |
| `djongrs build:docs` | Compile bilingual documentation into `dist-site/` |

Next: [Routing & Zero-API RPC](routing-and-rpc.md).

---

## Installation by Operating System

### Windows (PowerShell)
```powershell
winget install Rustlang.Rustup
git clone https://github.com/sahabatservice/DjongRS.git
cd DjongRS
cargo run --bin djongrs -- doctor
cargo test
```

### macOS (Homebrew / rustup)
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
git clone https://github.com/sahabatservice/DjongRS.git
cd DjongRS
cargo run --bin djongrs -- doctor
cargo test
```

### Linux (Ubuntu / Debian)
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
git clone https://github.com/sahabatservice/DjongRS.git
cd DjongRS
cargo run --bin djongrs -- doctor
cargo test
```
