# UI & Pola Offline

DjongRS mengutamakan HTML yang dirender di server, progressive enhancement, dan penyajian aset statis yang aman tanpa memerlukan bundler JavaScript.

## Tampilan Server-Rendered

Gunakan `Response::html(200, ...)` bersama modul view hasil generator (`djongrs make:view home`) untuk mengembalikan dokumen HTML yang cepat langsung dari Rust:

```rust
use djongrs::{DjongApp, Response};

let mut app = DjongApp::new("Aplikasi SSR");
app.get("/", |_| {
    Response::html(
        200,
        "<!doctype html><html><body><h1>DjongRS</h1><p>Tanpa dependensi eksternal.</p></body></html>",
    )
});
```

## Penyajian Aset Statis yang Aman

Gunakan `djongrs::security::serve_static_file` untuk menyajikan CSS, SVG, JavaScript, dan file statis dari direktori publik sambil memblokir path traversal (`..`, `%2e%2e`, backslash, null byte, dan symlink keluar direktori):

```rust
use std::path::Path;
use djongrs::security::serve_static_file;

if let Some((content_type, bytes)) = serve_static_file(Path::new("public"), "/app.css") {
    println!("Disajikan {} ({} byte)", content_type, bytes.len());
}
```

## Dokumentasi & Aset Offline-First

Perintah `djongrs build:docs` mengompilasi seluruh dokumentasi Markdown dwibahasa menjadi situs statis mandiri (`dist-site/`) dengan CSS tertanam dan aset SVG lokal tanpa CDN eksternal.

Selanjutnya: [Baterai Backend](batteries-backend.md).
