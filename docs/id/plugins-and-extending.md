# Plugin & Ekstensi

DjongRS menyediakan siklus hidup plugin tingkat pertama yang melacak setiap rute, aksi RPC, dan middleware yang didaftarkan oleh suatu plugin.

## Mengimplementasikan Trait `Plugin`

```rust
use djongrs::{DjongApp, Plugin, Response};

struct MetricsPlugin;

impl Plugin for MetricsPlugin {
    fn name(&self) -> &str {
        "metrics"
    }

    fn register(&self, app: &mut DjongApp) {
        app.get("/metrics", |_| Response::text(200, "up 1\n"));
        app.action("metrics.ping", "Cek plugin metrik", |_| {
            Response::json(200, r#"{"ok":true}"#)
        });
    }

    fn teardown(&self) {
        println!("MetricsPlugin dibersihkan");
    }
}
```

## Kontrol Siklus Hidup Runtime

| Metode | Perilaku |
| --- | --- |
| `app.plugin(p)` | Mendaftarkan plugin dan menandai semua rute, aksi, serta middleware miliknya |
| `app.disable_plugin("metrics")` | Menonaktifkan sementara rute, aksi RPC, tool MCP, dan middleware plugin |
| `app.enable_plugin("metrics")` | Mengaktifkan kembali plugin yang dinonaktifkan tanpa mendaftar ulang |
| `app.unplug("metrics")` | Memanggil `teardown()` dan menghapus permanen plugin beserta semua registrasinya |
| `app.active_plugins()` | Mengembalikan daftar nama plugin yang sedang aktif |

Buat kerangka plugin baru dengan perintah:

```bash
cargo run --bin djongrs -- make:plugin billing
```

Selanjutnya: [Referensi API](api-reference.md).
