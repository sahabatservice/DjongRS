# Memulai dengan DjongRS

DjongRS adalah framework web full-stack Rust tanpa dependensi eksternal (0 crate eksternal) yang dibangun murni di atas Rust standard library (`std`). Karena tidak memiliki dependensi pihak ketiga, DjongRS dapat dikompilasi secara offline, bebas dari risiko rantai pasok, dan dirancang tahan lama.

## Prasyarat

- Rust 1.70+ (edisi Rust 2021) beserta `cargo`

## Mulai Cepat

Pasang crate dari [crates.io](https://crates.io/crates/djongrs) atau buat proyek baru dengan scaffolding:

```bash
cargo add djongrs
# atau buat proyek baru
npx create-djong rs my-app
```

Atau buat proyek baru menggunakan CLI bawaan:

```bash
cargo run --bin djongrs -- create my-app
cd my-app
cargo run
```

Atau definisikan aplikasi langsung di `src/main.rs`:

```rust
use djongrs::{DjongApp, Response};

fn main() -> std::io::Result<()> {
    let mut app = DjongApp::new("Aplikasi DjongRS");

    app.get("/", |_| Response::text(200, "Halo dari DjongRS"));
    app.action("ping", "Pengecekan kesehatan", |_| {
        Response::json(200, r#"{"ok":true,"data":"pong"}"#)
    });

    app.listen("127.0.0.1", 3000)
}
```

## Endpoint Bawaan

Setiap `DjongApp` secara otomatis menyediakan empat endpoint operasional:

| Endpoint | Metode | Kegunaan |
| --- | --- | --- |
| `/__djong/health` | `GET` | Pemeriksaan kesehatan JSON berisi jumlah rute, aksi, dan plugin |
| `/__djong/llms.txt` | `GET` | Manifes teks polos berisi semua aksi RPC aktif untuk agen AI |
| `/__djong/rpc/<nama>` | `POST` | Pemanggilan Zero-API RPC untuk aksi terdaftar |
| `/__djong/mcp` | `POST` | Model Context Protocol JSON-RPC 2.0 (`tools/list`, `tools/call`) |

## Ringkasan CLI

| Perintah | Deskripsi |
| --- | --- |
| `djongrs create <nama>` | Membuat kerangka proyek DjongRS baru |
| `djongrs dev` / `start` | Menjalankan proyek dalam mode pengembangan atau rilis |
| `djongrs make:<jenis> <nama>` | Membuat `route`, `model`, `controller`, `view`, `middleware`, `plugin`, `module`, atau `test` |
| `djongrs secret` | Menghasilkan kunci rahasia heksadesimal acak 32 byte |
| `djongrs doctor` | Memeriksa kesehatan lingkungan dan struktur proyek |
| `djongrs build:docs` | Membangun situs dokumentasi dwibahasa ke `dist-site/` |

Selanjutnya: [Routing & Zero-API RPC](routing-and-rpc.md).

---

## Instalasi Berdasarkan Sistem Operasi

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
