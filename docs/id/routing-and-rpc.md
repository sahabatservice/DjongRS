# Routing & Zero-API RPC

DjongRS menyediakan router segmen, pipeline middleware yang dapat disusun, aksi Zero-API RPC, serta dukungan Model Context Protocol (MCP) bawaan.

## Routing Segmen

Daftarkan rute dengan `get`, `post`, `put`, `patch`, `delete`, atau `route(method, pattern, handler)`. Gunakan `:param` untuk segmen parameter dan `*` untuk wildcard akhir.

```rust
use djongrs::{DjongApp, Response};

let mut app = DjongApp::new("API");

app.get("/users/:id", |req| {
    let id = req.params.get("id").cloned().unwrap_or_default();
    Response::json(200, format!(r#"{{"id":"{}"}}"#, id))
});

app.get("/files/*", |req| {
    let file = req.params.get("*").cloned().unwrap_or_default();
    Response::text(200, file)
});
```

Parameter query otomatis diurai ke `req.query`, dan header dapat dibaca tanpa memedulikan huruf besar/kecil melalui `req.header("authorization")`.

## Pipeline Middleware

Middleware membungkus eksekusi permintaan sesuai urutan pendaftaran dan dapat memeriksa, mengubah, atau menghentikan permintaan lebih awal:

```rust
app.use_middleware(|req, next| {
    if req.header("x-api-key").is_none() {
        return Response::json(401, r#"{"ok":false,"error":"Unauthorized"}"#);
    }
    let mut res = next.run(req);
    res.headers.insert("x-powered-by".into(), "DjongRS".into());
    res
});
```

## Zero-API RPC & MCP

Mendaftarkan aksi melalui `app.action(name, description, handler)` membuatnya dapat dipanggil melalui tiga jalur:

1. HTTP RPC langsung: `POST /__djong/rpc/<nama>`
2. Penemuan Agen AI: otomatis muncul di `GET /__djong/llms.txt`
3. Model Context Protocol: `POST /__djong/mcp` mendukung JSON-RPC 2.0 `tools/list` dan `tools/call`

## Pengujian Tanpa Soket

Karena `app.handle(Request::new(...))` tidak memerlukan pembukaan soket TCP, unit test dapat menguji rute, middleware, RPC, dan MCP langsung di memori.

Selanjutnya: [UI & Pola Offline](ui-and-offline.md).
