//! Minimal DjongRS example demonstrating segment routing, Zero-API RPC, MCP, health, and llms.txt.

use djongrs::{DjongApp, Request, Response};

fn main() {
    let mut app = DjongApp::new("DjongRS Hello RPC");

    app.get("/users/:id", |req| {
        let id = req.params.get("id").cloned().unwrap_or_default();
        Response::json(200, format!(r#"{{"ok":true,"user_id":"{}"}}"#, id))
    });

    app.get("/assets/*", |req| {
        let path = req.params.get("*").cloned().unwrap_or_default();
        Response::text(200, format!("Requested asset: {}", path))
    });

    app.action("math.ping", "Returns a simple pong payload", |_req| {
        Response::json(200, r#"{"ok":true,"data":"pong"}"#)
    });

    let route_res = app.handle(Request::new("GET", "/users/42", ""));
    println!("Route GET /users/42 -> {} {}", route_res.status, route_res.body);

    let rpc_res = app.handle(Request::new("POST", "/__djong/rpc/math.ping", "{}"));
    println!("RPC POST /__djong/rpc/math.ping -> {} {}", rpc_res.status, rpc_res.body);

    let mcp_res = app.handle(Request::new(
        "POST",
        "/__djong/mcp",
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
    ));
    println!("MCP tools/list -> {} {}", mcp_res.status, mcp_res.body);

    let llms_res = app.handle(Request::new("GET", "/__djong/llms.txt", ""));
    println!("llms.txt ->\n{}", llms_res.body);
}
