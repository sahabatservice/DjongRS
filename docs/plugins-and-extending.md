# Plugins & Extending

DjongRS features a first-class plugin lifecycle that tracks every route, RPC action, and middleware registered by a plugin.

## Implementing the `Plugin` Trait

```rust
use djongrs::{DjongApp, Plugin, Response};

struct MetricsPlugin;

impl Plugin for MetricsPlugin {
    fn name(&self) -> &str {
        "metrics"
    }

    fn register(&self, app: &mut DjongApp) {
        app.get("/metrics", |_| Response::text(200, "up 1\n"));
        app.action("metrics.ping", "Check metrics plugin", |_| {
            Response::json(200, r#"{"ok":true}"#)
        });
    }

    fn teardown(&self) {
        println!("MetricsPlugin cleaned up");
    }
}
```

## Runtime Lifecycle Controls

| Method | Behavior |
| --- | --- |
| `app.plugin(p)` | Registers the plugin and tags all routes, actions, and middlewares it installs |
| `app.disable_plugin("metrics")` | Temporarily hides the plugin's routes, RPC actions, MCP tools, and middlewares |
| `app.enable_plugin("metrics")` | Re-enables a previously disabled plugin without re-registering |
| `app.unplug("metrics")` | Calls `teardown()` and permanently removes the plugin and all its registrations |
| `app.active_plugins()` | Returns a sorted list of currently enabled plugin names |

Generate a new plugin scaffold anytime with:

```bash
cargo run --bin djongrs -- make:plugin billing
```

Next: [API Reference](api-reference.md).
