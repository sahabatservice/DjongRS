# Panduan Migrasi

Panduan ini memetakan konsep yang akrab dari DjongJS, Axum, Actix-web, dan Express ke DjongRS.

## Dari DjongJS ke DjongRS

DjongRS menyelaraskan konvensi DjongJS agar tim dapat berbagi arsitektur lintas JavaScript dan Rust:

| Konsep | DjongJS | DjongRS |
| --- | --- | --- |
| Aplikasi | `new DjongApp({ name })` | `DjongApp::new("name")` |
| Rute | `app.get('/users/:id', fn)` | `app.get("/users/:id", \|req\| ...)` |
| Zero-API RPC | `app.action('ping', ...)` | `app.action("ping", "desc", \|req\| ...)` |
| Endpoint MCP | `POST /__djong/mcp` | `POST /__djong/mcp` |
| Siklus Plugin | `plugin` / `disablePlugin` / `unplug` | `plugin` / `disable_plugin` / `unplug` |
| Baterai | `Cache`, `Jobs`, `I18n`, `Events`, `RBAC`, `DjongDB` | `Cache`, `JobQueue`, `I18n`, `EventBus`, `Rbac`, `DjongDb` |

## Dari Axum atau Actix-web

- **Tanpa runtime async**: handler cukup berupa closure sinkron `Fn(&Request) -> Response + Send + Sync`.
- **Tanpa sihir makro**: rute, middleware, dan plugin didaftarkan dengan pemanggilan metode Rust standar.
- **Nol pohon dependensi**: cocok untuk layanan ringan yang tidak membutuhkan `tokio`, `hyper`, `tower`, atau `serde`.

Selanjutnya: [Arsitektur](architecture.md).
