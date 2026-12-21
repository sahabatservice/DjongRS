//! Enterprise security example for DjongRS using only the Rust standard library.
//!
//! Demonstrates:
//! - `SecurityHeaders` with CSP nonce generation and HSTS
//! - `is_safe_external_url` SSRF protection
//! - `TokenRevocationList` (`jti` revocation and expiration pruning)
//! - `LoginGuard` brute-force login lockout
//! - `redact_headers` for safe structured logging

use std::sync::Arc;
use std::time::Duration;

use djongrs::security::{
    generate_csp_nonce, is_safe_external_url, redact_headers, LoginGuard, SecurityHeaders,
    TokenRevocationList,
};
use djongrs::{DjongApp, Request, Response};

fn main() {
    let mut app = DjongApp::new("DjongRS Enterprise Security");

    // Configure hardened OWASP headers with a cryptographic CSP nonce and HSTS.
    let csp_nonce = generate_csp_nonce();
    app.security_headers = SecurityHeaders {
        csp: Some(format!(
            "default-src 'self'; script-src 'self' 'nonce-{}'",
            csp_nonce
        )),
        hsts: true,
        ..SecurityHeaders::default()
    };

    let revocations = Arc::new(TokenRevocationList::new());
    let login_guard = Arc::new(LoginGuard::new(3, Duration::from_secs(300)));

    // Home route returning HTML with the configured CSP nonce.
    let page_nonce = csp_nonce.clone();
    app.get("/", move |_req| {
        let html = format!(
            r#"<!doctype html><html><body><script nonce="{}">console.log("ok");</script></body></html>"#,
            page_nonce
        );
        Response::html(200, html)
    });

    // Brute-force protected login route using LoginGuard.
    let guard_for_login = Arc::clone(&login_guard);
    app.post("/auth/login", move |req| {
        let user = req.header("x-login-user").unwrap_or("unknown");
        if guard_for_login.is_locked_out(user) {
            return Response::json(
                429,
                r#"{"ok":false,"error":"Account temporarily locked"}"#,
            );
        }

        if req.body.trim() != "S3cur3!Pass" {
            let locked = guard_for_login.record_failure(user);
            let status = if locked { 429 } else { 401 };
            return Response::json(
                status,
                format!(r#"{{"ok":false,"locked":{}}}"#, locked),
            );
        }

        guard_for_login.reset(user);
        Response::json(200, r#"{"ok":true,"jti":"jti-session-001"}"#)
    });

    // Protected route checking TokenRevocationList via x-token-jti.
    let rev_for_protected = Arc::clone(&revocations);
    app.get("/api/protected", move |req| {
        let jti = req.header("x-token-jti").unwrap_or("");
        if jti.is_empty() || rev_for_protected.is_revoked(jti) {
            return Response::json(
                401,
                r#"{"ok":false,"error":"Token missing or revoked"}"#,
            );
        }
        Response::json(200, format!(r#"{{"ok":true,"jti":"{}"}}"#, jti))
    });

    // Endpoint to revoke a token identifier (jti).
    let rev_for_logout = Arc::clone(&revocations);
    app.post("/auth/revoke", move |req| {
        let jti = req.header("x-token-jti").unwrap_or("");
        rev_for_logout.revoke(jti, Some(Duration::from_secs(3600)));
        Response::json(200, format!(r#"{{"ok":true,"revoked":"{}"}}"#, jti))
    });

    // SSRF guard route validating external URLs before outbound requests.
    app.get("/api/fetch-check", |req| {
        let target = req.query.get("url").map(String::as_str).unwrap_or("");
        let safe = is_safe_external_url(target);
        let status = if safe { 200 } else { 403 };
        Response::json(status, format!(r#"{{"ok":{},"safe":{}}}"#, safe, safe))
    });

    // 1. Verify SecurityHeaders (CSP nonce + HSTS).
    let home_res = app.handle(Request::new("GET", "/", ""));
    assert_eq!(home_res.status, 200);
    println!(
        "[SecurityHeaders] CSP={} | HSTS={}",
        home_res
            .headers
            .get("content-security-policy")
            .map(String::as_str)
            .unwrap_or(""),
        home_res
            .headers
            .get("strict-transport-security")
            .map(String::as_str)
            .unwrap_or("")
    );

    // 2. Verify SSRF protection with is_safe_external_url.
    let public_res = app.handle(Request::new(
        "GET",
        "/api/fetch-check?url=https://api.example.com/v1/status",
        "",
    ));
    let metadata_res = app.handle(Request::new(
        "GET",
        "/api/fetch-check?url=http://169.254.169.254/latest/meta-data/",
        "",
    ));
    assert_eq!(public_res.status, 200);
    assert_eq!(metadata_res.status, 403);
    println!(
        "[SSRF] public={} | metadata={}",
        public_res.status, metadata_res.status
    );

    // 3. Verify LoginGuard brute-force lockout after 3 failed attempts.
    for attempt in 1..=3 {
        let res = app.handle(
            Request::new("POST", "/auth/login", "wrong-pass")
                .with_header("x-login-user", "alice@example.com"),
        );
        println!("[LoginGuard] failed attempt {} -> {} {}", attempt, res.status, res.body);
    }
    assert!(login_guard.is_locked_out("alice@example.com"));
    login_guard.reset("alice@example.com");
    let ok_login = app.handle(
        Request::new("POST", "/auth/login", "S3cur3!Pass")
            .with_header("x-login-user", "alice@example.com"),
    );
    assert_eq!(ok_login.status, 200);
    println!("[LoginGuard] after reset -> {} {}", ok_login.status, ok_login.body);

    // 4. Verify TokenRevocationList (jti revocation).
    let before_revoke = app.handle(
        Request::new("GET", "/api/protected", "")
            .with_header("x-token-jti", "jti-session-001"),
    );
    assert_eq!(before_revoke.status, 200);
    let _ = app.handle(
        Request::new("POST", "/auth/revoke", "")
            .with_header("x-token-jti", "jti-session-001"),
    );
    let after_revoke = app.handle(
        Request::new("GET", "/api/protected", "")
            .with_header("x-token-jti", "jti-session-001"),
    );
    assert_eq!(after_revoke.status, 401);
    revocations.prune_expired();
    println!(
        "[TokenRevocation] before={} | after={}",
        before_revoke.status, after_revoke.status
    );

    // 5. Verify redact_headers masks credentials while preserving safe metadata.
    let audit_req = Request::new("GET", "/api/protected", "")
        .with_header("authorization", "Bearer secret-jwt-token")
        .with_header("x-api-key", "sk-live-12345")
        .with_header("cookie", "session=supersecret")
        .with_header("x-request-id", "req-98765");
    let safe_headers = redact_headers(&audit_req.headers);
    assert_eq!(
        safe_headers.get("authorization").map(String::as_str),
        Some("[REDACTED]")
    );
    assert_eq!(
        safe_headers.get("x-api-key").map(String::as_str),
        Some("[REDACTED]")
    );
    assert_eq!(
        safe_headers.get("x-request-id").map(String::as_str),
        Some("req-98765")
    );
    println!("[RedactHeaders] {:?}", safe_headers);
}
