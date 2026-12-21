**Languages:** **English** | [Bahasa Indonesia](./README.id.md)

![DjongRS Logo](./assets/djongrs-logo.svg)

# DjongRS (v0.1.0)

**Zero-Dependency, Memory-Safe Full-Stack Rust Framework**

`DjongRS` brings the Nusantara *Djong* philosophy to Rust: **0 external crates** (pure `std`), segment routing (`:id`, `*`), composable middleware, modular plugins (`plugin`, `disable_plugin`, `enable_plugin`, `unplug` with `teardown`), Zero-API RPC (`/__djong/rpc/*`), Model Context Protocol (`/__djong/mcp`), `/__djong/llms.txt`, `/__djong/health`, built-in backend batteries, security primitives, pure-`std` cryptography, and an auto-port HTTP/1.1 TCP server.

## Quick Commands

```bash
cargo test --verbose
cargo run --example hello_rpc
cargo run --bin djongrs -- build:docs
```

## Documentation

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

## License

MIT
