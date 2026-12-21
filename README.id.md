**Bahasa:** [English](./README.md) | **Bahasa Indonesia**

![Logo DjongRS](./assets/djongrs-logo.svg)

# DjongRS (v0.1.0)

**Framework Full-Stack Rust Tanpa Dependensi Eksternal & Aman Memori**

`DjongRS` membawa filosofi kapal *Djong* Nusantara ke Rust: **0 crate eksternal** (murni `std`), router segmen (`:id`, `*`), pipeline middleware, plugin modular (`plugin`, `disable_plugin`, `enable_plugin`, `unplug` dengan `teardown`), Zero-API RPC (`/__djong/rpc/*`), Model Context Protocol (`/__djong/mcp`), `/__djong/llms.txt`, `/__djong/health`, baterai backend bawaan, primitif keamanan, kriptografi murni `std`, dan server TCP HTTP/1.1 dengan auto-port fallback.

## Perintah Cepat

```bash
cargo test --verbose
cargo run --example hello_rpc
cargo run --bin djongrs -- build:docs
```

## Dokumentasi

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

## Lisensi

MIT
