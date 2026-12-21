//! Realtime SSE, HMAC-SHA256 webhooks, AI client, circuit breaker, telemetry,
//! WebSocket handshake, and Studio example for DjongRS using only pure `std`.
//!
//! Demonstrates:
//! - `DjongApp::use_defaults`
//! - `LiveHub` SSE (`/__djong/live`)
//! - `WebhookSigner` HMAC-SHA256 signing, verification, and SSRF URL checks
//! - `AiClient` zero-SDK OpenAI-compatible request builder + injectable transport
//! - `CircuitBreaker` state machine (`Closed` -> `Open` -> `HalfOpen` -> `Closed`)
//! - `Telemetry` Prometheus metrics (`/__djong/metrics`)
//! - `ws::compute_accept_key` RFC 6455 handshake + frame codec
//! - Built-in Studio UI (`/__djong/studio`)

use std::sync::Arc;
use std::time::Duration;

use djongrs::batteries::{AiClient, AiMessage, CircuitBreaker, CircuitState, LiveHub};
use djongrs::crypto::unix_now;
use djongrs::security::WebhookSigner;
use djongrs::ws;
use djongrs::{DjongApp, Request, Response};

fn main() {
    let mut app = DjongApp::new("DjongRS Realtime Webhooks & AI");
    app.use_defaults();

    let signer = Arc::new(WebhookSigner::new(b"whsec_djongrs_demo_secret".to_vec()));
    let live_hub = Arc::clone(&app.live_hub);

    // Inbound webhook route verifying HMAC-SHA256 signature and broadcasting to LiveHub.
    let signer_for_route = Arc::clone(&signer);
    let hub_for_route = Arc::clone(&live_hub);
    app.post("/webhooks/receive", move |req| {
        let sig = req.header("x-webhook-signature").unwrap_or("");
        let ts: u64 = req
            .header("x-webhook-timestamp")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        if !signer_for_route.verify(req.body.as_bytes(), sig, ts, 300) {
            return Response::json(401, r#"{"ok":false,"error":"Invalid webhook signature"}"#);
        }
        let delivered = hub_for_route.publish("webhook.verified", &req.body);
        Response::json(
            200,
            format!(r#"{{"ok":true,"verified":true,"delivered":{}}}"#, delivered),
        )
    });

    // 1. LiveHub SSE subscription and broadcast.
    let (sub_id, rx) = app.live_hub.subscribe();
    let webhook_payload = r#"{"event":"order.paid","order_id":"ord-101"}"#;
    let now_ts = unix_now();
    let signature = format!("sha256={}", signer.sign(webhook_payload.as_bytes(), now_ts));

    // Verify outbound webhook SSRF guard.
    assert!(signer.validate_url("https://hooks.example.com/events"));
    assert!(!signer.validate_url("http://127.0.0.1:9000/internal"));

    let webhook_res = app.handle(
        Request::new("POST", "/webhooks/receive", webhook_payload)
            .with_header("x-webhook-timestamp", now_ts.to_string())
            .with_header("x-webhook-signature", signature),
    );
    assert_eq!(webhook_res.status, 200);
    println!("[Webhooks] POST /webhooks/receive -> {} {}", webhook_res.status, webhook_res.body);

    let live_evt = rx.try_recv().expect("expected broadcast event on LiveHub");
    let sse_frame = LiveHub::format_sse(&live_evt.event, &live_evt.data, Some(live_evt.id));
    println!("[LiveHub] Subscriber received SSE frame:\n{}", sse_frame.trim_end());
    assert!(app.live_hub.unsubscribe(sub_id));

    let live_res = app.handle(Request::new("GET", "/__djong/live", ""));
    assert_eq!(live_res.status, 200);
    println!(
        "[LiveHub] GET /__djong/live -> {} ({})",
        live_res.status,
        live_res
            .headers
            .get("content-type")
            .map(String::as_str)
            .unwrap_or("")
    );

    // 2. AiClient (SSRF guard + injectable transport) wrapped in CircuitBreaker.
    let messages = vec![
        AiMessage::system("You are a concise Rust backend assistant."),
        AiMessage::user("Summarize DjongRS in one line."),
    ];

    // Private loopback AI endpoints are blocked unless explicitly opted in.
    let local_ai = AiClient::new("http://127.0.0.1:11434/v1", "sk-local", "llama3");
    assert!(local_ai.build_chat_request(&messages).is_err());
    let local_ai_allowed = local_ai.with_allow_private_urls(true);
    assert!(local_ai_allowed.build_chat_request(&messages).is_ok());

    let ai = AiClient::new("https://api.openai.com/v1", "sk-demo-key", "gpt-4o-mini");
    let breaker = CircuitBreaker::new(2, Duration::from_millis(20));

    // Trigger 2 upstream failures to trip the circuit breaker to Open.
    let _ = breaker.execute(|| Err::<String, &str>("upstream timeout 1"));
    let _ = breaker.execute(|| Err::<String, &str>("upstream timeout 2"));
    assert_eq!(breaker.state(), CircuitState::Open);

    // Calls while Open are rejected immediately.
    let fast_fail = breaker.execute(|| Ok::<String, &str>("skipped".to_string()));
    assert!(fast_fail.is_err());
    println!("[CircuitBreaker] Open state rejected call: {:?}", fast_fail);

    // Wait for reset timeout -> HalfOpen -> recover with AiClient call -> Closed.
    std::thread::sleep(Duration::from_millis(25));
    assert_eq!(breaker.state(), CircuitState::HalfOpen);

    let ai_reply = breaker
        .execute(|| {
            ai.chat_with_transport(&messages, |req| {
                assert_eq!(req.method, "POST");
                assert_eq!(req.url, "https://api.openai.com/v1/chat/completions");
                Ok(r#"{"choices":[{"message":{"content":"Zero-dependency full-stack Rust."}}]}"#
                    .to_string())
            })
        })
        .expect("circuit breaker should recover on successful AI call");
    assert_eq!(breaker.state(), CircuitState::Closed);
    println!("[AiClient + CircuitBreaker] Recovered ({:?}): {}", breaker.state(), ai_reply);

    // 3. Native RFC 6455 WebSocket handshake and frame round-trip.
    let accept_key = ws::compute_accept_key("dGhlIHNhbXBsZSBub25jZQ==");
    assert_eq!(accept_key, "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    let encoded = ws::encode_frame(b"ping from DjongRS", ws::OPCODE_TEXT);
    let (opcode, decoded) = ws::decode_frame(&encoded).expect("valid WebSocket frame");
    assert_eq!(opcode, ws::OPCODE_TEXT);
    println!(
        "[WebSocket] Sec-WebSocket-Accept={} | Frame={}",
        accept_key,
        String::from_utf8_lossy(&decoded)
    );

    // 4. Built-in Studio UI (/__djong/studio) and Prometheus Telemetry (/__djong/metrics).
    let studio_res = app.handle(Request::new("GET", "/__djong/studio", ""));
    assert_eq!(studio_res.status, 200);
    assert!(studio_res.body.contains("DjongRS Realtime Webhooks &amp; AI"));
    println!(
        "[Studio] GET /__djong/studio -> {} ({} bytes)",
        studio_res.status,
        studio_res.body.len()
    );

    let metrics_res = app.handle(Request::new("GET", "/__djong/metrics", ""));
    assert_eq!(metrics_res.status, 200);
    println!(
        "[Telemetry] GET /__djong/metrics (requests={}):\n{}",
        app.telemetry.requests(),
        metrics_res.body.trim_end()
    );
}
