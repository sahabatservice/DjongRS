# Migration Guides

This guide maps familiar concepts from DjongJS, Axum, Actix-web, and Express to DjongRS.

## From DjongJS to DjongRS

DjongRS mirrors DjongJS conventions closely so teams can share architecture across JavaScript and Rust:

| Concept | DjongJS | DjongRS |
| --- | --- | --- |
| Application | `new DjongApp({ name })` | `DjongApp::new("name")` |
| Route | `app.get('/users/:id', fn)` | `app.get("/users/:id", \|req\| ...)` |
| Zero-API RPC | `app.action('ping', ...)` | `app.action("ping", "desc", \|req\| ...)` |
| MCP Endpoint | `POST /__djong/mcp` | `POST /__djong/mcp` |
| Plugin Lifecycle | `plugin` / `disablePlugin` / `unplug` | `plugin` / `disable_plugin` / `unplug` |
| Batteries | `Cache`, `Jobs`, `I18n`, `Events`, `RBAC`, `DjongDB` | `Cache`, `JobQueue`, `I18n`, `EventBus`, `Rbac`, `DjongDb` |

## From Axum or Actix-web

- **No async runtime required**: handlers are plain synchronous `Fn(&Request) -> Response + Send + Sync` closures.
- **No macro magic**: routes, middlewares, and plugins are registered with standard Rust method calls.
- **Zero dependency tree**: remove `tokio`, `hyper`, `tower`, and `serde` when your service fits a synchronous, low-footprint HTTP/1.1 + RPC model.

Next: [Architecture](architecture.md).
