# Routing & Zero-API RPC

DjongRS provides a zero-allocation segment router, composable middleware pipeline, Zero-API RPC actions, and native Model Context Protocol (MCP) exposure.

## Segment Routing

Register routes with `get`, `post`, `put`, `patch`, `delete`, or `route(method, pattern, handler)`. Use `:param` for named path segments and `*` for trailing wildcards.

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

Query string parameters are parsed automatically into `req.query`, and headers are accessible case-insensitively via `req.header("authorization")`.

## Middleware Pipeline

Middlewares wrap request execution in registration order and can inspect, mutate, or short-circuit requests:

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

Registering an action via `app.action(name, description, handler)` makes it callable in three ways:

1. Direct HTTP RPC: `POST /__djong/rpc/<name>`
2. AI Agent Discovery: listed automatically in `GET /__djong/llms.txt`
3. Model Context Protocol: `POST /__djong/mcp` supporting JSON-RPC 2.0 `tools/list` and `tools/call`

```json
{"jsonrpc":"2.0","id":1,"method":"tools/list"}
```

```json
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"ping","arguments":{}}}
```

## Transport-Agnostic Testing

Because `app.handle(Request::new(...))` does not require opening a TCP socket, unit tests can exercise routes, middlewares, RPC, and MCP directly in memory.

Next: [UI & Offline Patterns](ui-and-offline.md).
