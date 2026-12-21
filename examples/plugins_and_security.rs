//! Demonstrates DjongRS plugin lifecycle (enable/disable/unplug + teardown), middleware, and security helpers.

use std::sync::Arc;
use std::time::Duration;

use djongrs::security::{CorsConfig, CsrfProtection, RateLimiter};
use djongrs::{DjongApp, Plugin, Request, Response};

struct AuditPlugin;

impl Plugin for AuditPlugin {
    fn name(&self) -> &str {
        "audit"
    }

    fn register(&self, app: &mut DjongApp) {
        app.get("/audit/status", |_| {
            Response::json(200, r#"{"ok":true,"plugin":"audit"}"#)
        });
    }

    fn teardown(&self) {
        println!("[audit] teardown complete");
    }
}

fn main() {
    let limiter = Arc::new(RateLimiter::new(5, Duration::from_secs(60)));
    let csrf = Arc::new(CsrfProtection::new(b"demo-csrf-secret".to_vec()));
    let cors = Arc::new(CorsConfig::default());

    let mut app = DjongApp::new("DjongRS Security & Plugins");

    let limiter_mw = Arc::clone(&limiter);
    let cors_mw = Arc::clone(&cors);
    app.use_middleware(move |req, next| {
        let decision = limiter_mw.check("client-1");
        if !decision.allowed {
            return Response::json(429, r#"{"ok":false,"error":"Rate limit exceeded"}"#);
        }
        let origin = req.header("origin").map(String::from);
        let mut res = next.run(req);
        cors_mw.apply(origin.as_deref(), &mut res.headers);
        res
    });

    app.plugin(AuditPlugin);
    println!("Active plugins: {:?}", app.active_plugins());

    let r1 = app.handle(Request::new("GET", "/audit/status", ""));
    println!("Enabled -> {} {}", r1.status, r1.body);

    app.disable_plugin("audit");
    let r2 = app.handle(Request::new("GET", "/audit/status", ""));
    println!("Disabled -> {} {}", r2.status, r2.body);

    app.enable_plugin("audit");
    app.unplug("audit");

    let token = csrf.generate_token();
    println!(
        "CSRF verified on POST: {}",
        csrf.verify_request("POST", Some(&token), Some(&token))
    );
}
