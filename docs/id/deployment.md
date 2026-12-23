# Deployment

DjongRS dikompilasi menjadi satu biner native mandiri tanpa dependensi crate eksternal.

## Build Produksi

```bash
cargo build --release
```

Biner hasil build berada di `target/release/<nama-aplikasi>` dan tidak memerlukan runtime interpreter atau direktori `node_modules`.

## Reverse Proxy & TLS

Terminasikan HTTPS di depan DjongRS menggunakan Caddy atau Nginx lalu teruskan ke `127.0.0.1:3000`:

```caddyfile
example.com {
    reverse_proxy 127.0.0.1:3000
}
```

## Health Check

Arahkan orkestrator kontainer atau load balancer ke `GET /__djong/health`. Endpoint ini mengembalikan HTTP `200` dengan telemetri JSON:

```json
{"ok":true,"name":"Aplikasi Saya","routes":4,"actions":2,"plugins":1}
```

## Containerfile Minimal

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

## Deployment Dokumentasi

GitHub Actions secara otomatis membangun dan memublikasikan `dist-site/` ke GitHub Pages melalui `.github/workflows/pages.yml` dengan perintah `cargo run --bin djongrs -- build:docs`.

## Production Docker & Compose

Repositori ini menyertakan `Dockerfile` multi-stage dan `docker-compose.yml` zero-dependency:

- **Build multi-stage zero-dependency**: Mengompilasi biner release teroptimasi pada `rust:1-alpine` (nol crate eksternal) dan menyalinnya ke image runtime minimal `alpine:3.21`.
- **Eksekusi non-root**: Membuat dan menjalankan proses sebagai pengguna sistem `djong` tanpa hak root (`USER djong`).
- **Konfigurasi produksi**: Menetapkan `DJONG_ENV=production` dan `PORT=8080`.
- **Healthcheck bawaan**: Memeriksa `http://127.0.0.1:8080/__djong/health` setiap 30 detik.

Jalankan stack kontainer dengan Docker Compose:

```bash
docker compose up --build -d
```

Periksa status kontainer dan log:

```bash
docker compose ps
docker compose logs -f
```

Selanjutnya: [Panduan Migrasi](migration-guides.md).
