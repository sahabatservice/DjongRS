# Baterai Backend

Modul `djongrs::batteries` menyediakan komponen backend siap pakai yang dibangun murni menggunakan Rust standard library.

## Cache dengan TTL

`Cache` adalah penyimpanan kunci-nilai di memori yang aman untuk multithread dengan dukungan kedaluwarsa (`Duration`):

```rust
use std::time::Duration;
use djongrs::batteries::Cache;

let cache = Cache::new();
cache.set("kurs:usd", "15800", Some(Duration::from_secs(300)));
let val = cache.get("kurs:usd");
```

## Antrean Pekerjaan Berprioritas & DLQ

`JobQueue` mengeksekusi pekerjaan berprioritas tertinggi lebih dahulu (FIFO jika sama), mengulang kegagalan hingga `max_attempts`, lalu memindahkan pekerjaan gagal ke `dead_letters()`:

```rust
use djongrs::batteries::JobQueue;

let mut queue = JobQueue::new();
queue.enqueue("email", "alice@example.com", 10, 3);
let _ = queue.process_next(|job| {
    println!("Memproses job {} pada topik {}", job.id, job.topic);
    Ok(())
});
```

## I18n, EventBus Wildcard, dan RBAC

| Baterai | Metode Utama | Keunggulan |
| --- | --- | --- |
| `I18n` | `add_locale`, `set_default`, `t` | Interpolasi `{param}` dengan fallback bahasa bawaan |
| `EventBus` | `on`, `off`, `emit` | Mendukung wildcard `*`, `order.*`, dan `*.created` |
| `Rbac` | `allow`, `assign_role`, `revoke_role`, `can` | Mendukung izin wildcard `*` untuk superuser |

## Trait `Db` Pluggable & `DjongDb`

Implementasikan trait `Db` (`insert`, `get`, `list`, `update`, `delete`) untuk menghubungkan PostgreSQL, SQLite, atau mesin penyimpanan lain, atau gunakan `DjongDb` di memori untuk prototipe dan pengujian.

## Pemuat Env & Ekspor Aman

- `parse_env` dan `load_env_file`: mengurai file `.env` lengkap dengan komentar, prefiks `export `, dan tanda kutip.
- `to_csv`: pengekspor CSV RFC 4180 yang menetralkan injeksi formula spreadsheet (`=`, `+`, `-`, `@`, `\t`, `\r`) dengan prefiks `'`.
- `to_ndjson`: pengekspor Newline-Delimited JSON dengan escaping string JSON yang tepat.

Selanjutnya: [Keamanan & Ketahanan](security-and-longevity.md).
