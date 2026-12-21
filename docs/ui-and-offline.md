# UI & Offline Patterns

DjongRS embraces server-rendered HTML, progressive enhancement, and safe static asset delivery without requiring a JavaScript bundler.

## Server-Rendered Views

Use `Response::html(200, ...)` together with generated view modules (`djongrs make:view home`) to return fast, accessible HTML documents directly from Rust:

```rust
use djongrs::{DjongApp, Response};

let mut app = DjongApp::new("SSR App");
app.get("/", |_| {
    Response::html(
        200,
        "<!doctype html><html><body><h1>DjongRS</h1><p>Zero dependencies.</p></body></html>",
    )
});
```

## Safe Static Asset Serving

Use `djongrs::security::serve_static_file` to serve CSS, SVG, JavaScript, and Web App Manifest files safely from a public directory while blocking directory traversal (`..`, `%2e%2e`, backslashes, null bytes, and escaping symlinks):

```rust
use std::path::Path;
use djongrs::security::serve_static_file;

if let Some((content_type, bytes)) = serve_static_file(Path::new("public"), "/app.css") {
    println!("Served {} ({} bytes)", content_type, bytes.len());
}
```

## Offline-First Documentation & Assets

The `djongrs build:docs` command compiles all bilingual Markdown documentation into a self-contained static site (`dist-site/`) with inline CSS and local SVG assets—zero external CDNs, zero Google Fonts requests, and instant offline viewing.

Next: [Backend Batteries](batteries-backend.md).
