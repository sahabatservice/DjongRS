# Deployment

DjongRS compiles to a single, self-contained native binary with zero external crate dependencies.

## Building for Production

```bash
cargo build --release
```

The resulting binary lives at `target/release/<your-app>` and requires no runtime interpreter or `node_modules` directory.

## Reverse Proxy & TLS

Terminate HTTPS in front of DjongRS using Caddy or Nginx and proxy to `127.0.0.1:3000`:

```caddyfile
example.com {
    reverse_proxy 127.0.0.1:3000
}
```

## Health Checks

Point your container orchestrator or load balancer at `GET /__djong/health`. It returns HTTP `200` with JSON telemetry:

```json
{"ok":true,"name":"My App","routes":4,"actions":2,"plugins":1}
```

## Minimal Containerfile

```dockerfile
FROM rust:1.83-slim AS builder
WORKDIR /app
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim
WORKDIR /app
COPY --from=builder /app/target/release/my-app /usr/local/bin/my-app
EXPOSE 3000
CMD ["my-app"]
```

## Documentation Deployment

GitHub Actions automatically builds and publishes `dist-site/` to GitHub Pages via `.github/workflows/pages.yml` using `cargo run --bin djongrs -- build:docs`.

Next: [Migration Guides](migration-guides.md).
