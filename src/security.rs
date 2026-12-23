//! Built-in security primitives for DjongRS using only the Rust standard library.
//!
//! Includes:
//! - [`SecurityHeaders`] and [`generate_csp_nonce`] for hardened HTTP response headers (CSP, Nonce, HSTS)
//! - [`CsrfProtection`] for stateless HMAC-signed and double-submit CSRF verification
//! - [`RateLimiter`] for fixed-window per-key rate limiting
//! - [`CorsConfig`] for explicit Cross-Origin Resource Sharing policies
//! - [`is_safe_external_url`] for SSRF protection
//! - [`TokenRevocationList`] and [`LoginGuard`] for token revocation (`jti`) and brute-force lockout
//! - [`redact_map`] and [`redact_headers`] for sensitive secret redaction
//! - [`WebhookSigner`] for HMAC-SHA256 webhook signing, verification, and SSRF validation
//! - [`resolve_safe_static_path`] and [`serve_static_file`] for path-traversal-safe static serving

use std::collections::HashMap;
use std::fs;
use std::net::IpAddr;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::crypto::{
    base64url_encode, constant_time_eq, hex_encode, hmac_sha256, random_bytes, random_hex, unix_now,
};

// ---------------------------------------------------------------------------
// Security Headers
// ---------------------------------------------------------------------------

/// Generates a cryptographically random 16-byte base64url CSP nonce.
pub fn generate_csp_nonce() -> String {
    base64url_encode(&random_bytes(16))
}

/// Configurable HTTP security headers applied to responses.
#[derive(Debug, Clone)]
pub struct SecurityHeaders {
    pub content_type_options: String,
    pub frame_options: String,
    pub referrer_policy: String,
    pub xss_protection: String,
    pub permissions_policy: String,
    pub content_security_policy: Option<String>,
    pub csp: Option<String>,
    pub hsts: bool,
}

impl Default for SecurityHeaders {
    /// Returns hardened default HTTP security headers.
    fn default() -> Self {
        Self {
            content_type_options: "nosniff".to_string(),
            frame_options: "DENY".to_string(),
            referrer_policy: "strict-origin-when-cross-origin".to_string(),
            xss_protection: "0".to_string(),
            permissions_policy: "camera=(), microphone=(), geolocation=()".to_string(),
            content_security_policy: None,
            csp: None,
            hsts: false,
        }
    }
}

impl SecurityHeaders {
    /// Generates a cryptographically random 16-byte base64url CSP nonce.
    pub fn generate_csp_nonce() -> String {
        generate_csp_nonce()
    }

    /// Applies missing security headers without overwriting headers explicitly set by a handler.
    pub fn apply(&self, headers: &mut HashMap<String, String>) {
        headers
            .entry("x-content-type-options".into())
            .or_insert_with(|| self.content_type_options.clone());
        headers
            .entry("x-frame-options".into())
            .or_insert_with(|| self.frame_options.clone());
        headers
            .entry("referrer-policy".into())
            .or_insert_with(|| self.referrer_policy.clone());
        headers
            .entry("x-xss-protection".into())
            .or_insert_with(|| self.xss_protection.clone());
        headers
            .entry("permissions-policy".into())
            .or_insert_with(|| self.permissions_policy.clone());
        if let Some(csp) = self.csp.as_ref().or(self.content_security_policy.as_ref()) {
            headers
                .entry("content-security-policy".into())
                .or_insert_with(|| csp.clone());
        }
        if self.hsts {
            headers
                .entry("strict-transport-security".into())
                .or_insert_with(|| "max-age=31536000; includeSubDomains".to_string());
        }
    }
}

// ---------------------------------------------------------------------------
// CSRF Protection
// ---------------------------------------------------------------------------

/// Stateless HMAC-SHA256 CSRF token issuer and verifier.
#[derive(Debug, Clone)]
pub struct CsrfProtection {
    secret: Vec<u8>,
}

impl CsrfProtection {
    /// Creates a new CSRF protector keyed with `secret`.
    pub fn new(secret: impl Into<Vec<u8>>) -> Self {
        Self {
            secret: secret.into(),
        }
    }

    /// Generates a signed CSRF token (`<nonce_hex>.<hmac_hex>`).
    pub fn generate_token(&self) -> String {
        let nonce = random_hex(16);
        let mac = hex_encode(&hmac_sha256(&self.secret, nonce.as_bytes()));
        format!("{}.{}", nonce, mac)
    }

    /// Verifies a signed CSRF token using constant-time comparison.
    pub fn verify_token(&self, token: &str) -> bool {
        let (nonce, provided_mac) = match token.split_once('.') {
            Some(parts) => parts,
            None => return false,
        };
        if nonce.is_empty() || provided_mac.is_empty() {
            return false;
        }
        let expected_mac = hex_encode(&hmac_sha256(&self.secret, nonce.as_bytes()));
        constant_time_eq(provided_mac.as_bytes(), expected_mac.as_bytes())
    }

    /// Checks a request method and optional `x-csrf-token` header.
    ///
    /// Safe HTTP methods (`GET`, `HEAD`, `OPTIONS`) pass automatically. State-changing methods
    /// require a valid signed token, and if `cookie_token` is supplied it must also match.
    pub fn verify_request(
        &self,
        method: &str,
        header_token: Option<&str>,
        cookie_token: Option<&str>,
    ) -> bool {
        let upper = method.to_uppercase();
        if upper == "GET" || upper == "HEAD" || upper == "OPTIONS" {
            return true;
        }
        let header = match header_token {
            Some(t) => t,
            None => return false,
        };
        if !self.verify_token(header) {
            return false;
        }
        if let Some(cookie) = cookie_token {
            if !constant_time_eq(header.as_bytes(), cookie.as_bytes()) {
                return false;
            }
        }
        true
    }
}

// ---------------------------------------------------------------------------
// Rate Limiter
// ---------------------------------------------------------------------------

/// Decision returned by [`RateLimiter::check`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimitResult {
    pub allowed: bool,
    pub limit: u64,
    pub remaining: u64,
}

/// Thread-safe fixed-window rate limiter keyed by client identifier (e.g. IP or API key).
pub struct RateLimiter {
    max_requests: u64,
    window: Duration,
    buckets: Mutex<HashMap<String, (u64, Instant)>>,
}

impl RateLimiter {
    /// Creates a rate limiter allowing at most `max_requests` per `window`.
    pub fn new(max_requests: u64, window: Duration) -> Self {
        Self {
            max_requests: max_requests.max(1),
            window,
            buckets: Mutex::new(HashMap::new()),
        }
    }

    /// Records a request for `key` and returns whether it is allowed.
    pub fn check(&self, key: &str) -> RateLimitResult {
        let now = Instant::now();
        let mut map = match self.buckets.lock() {
            Ok(m) => m,
            Err(_) => {
                return RateLimitResult {
                    allowed: false,
                    limit: self.max_requests,
                    remaining: 0,
                }
            }
        };
        let entry = map.entry(key.to_string()).or_insert((0, now));
        if now.duration_since(entry.1) >= self.window {
            *entry = (0, now);
        }
        if entry.0 < self.max_requests {
            entry.0 += 1;
            RateLimitResult {
                allowed: true,
                limit: self.max_requests,
                remaining: self.max_requests.saturating_sub(entry.0),
            }
        } else {
            RateLimitResult {
                allowed: false,
                limit: self.max_requests,
                remaining: 0,
            }
        }
    }
}

// ---------------------------------------------------------------------------
// CORS
// ---------------------------------------------------------------------------

/// Cross-Origin Resource Sharing (CORS) policy configuration.
#[derive(Debug, Clone)]
pub struct CorsConfig {
    pub allowed_origins: Vec<String>,
    pub allowed_methods: String,
    pub allowed_headers: String,
    pub allow_credentials: bool,
}

impl Default for CorsConfig {
    /// Returns a permissive default CORS policy allowing all origins without credentials.
    fn default() -> Self {
        Self {
            allowed_origins: vec!["*".to_string()],
            allowed_methods: "GET, POST, PUT, PATCH, DELETE, OPTIONS".to_string(),
            allowed_headers: "Content-Type, Authorization, X-CSRF-Token".to_string(),
            allow_credentials: false,
        }
    }
}

impl CorsConfig {
    /// Applies CORS headers to `headers` when `request_origin` is permitted by this policy.
    pub fn apply(&self, request_origin: Option<&str>, headers: &mut HashMap<String, String>) {
        let clean_origin = request_origin.filter(|o| !o.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0));
        let allow_all = self.allowed_origins.iter().any(|o| o == "*");
        let matched = match clean_origin {
            Some(_) if allow_all && !self.allow_credentials => Some("*".to_string()),
            Some(origin) if allow_all || self.allowed_origins.iter().any(|o| o == origin) => {
                Some(origin.to_string())
            }
            None if allow_all => Some("*".to_string()),
            _ => None,
        };
        if let Some(origin_header) = matched {
            headers.insert("access-control-allow-origin".into(), origin_header);
            headers.insert(
                "access-control-allow-methods".into(),
                self.allowed_methods.clone(),
            );
            headers.insert(
                "access-control-allow-headers".into(),
                self.allowed_headers.clone(),
            );
            if self.allow_credentials {
                headers.insert("access-control-allow-credentials".into(), "true".into());
                headers.insert("vary".into(), "Origin".into());
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Path-traversal-safe static file helper
// ---------------------------------------------------------------------------

/// Safely resolves `req_path` under `root`, blocking directory traversal (`..`, null bytes,
/// backslashes, percent-encoded dot segments, and symlinks escaping `root`).
pub fn resolve_safe_static_path(root: &Path, req_path: &str) -> Option<PathBuf> {
    if req_path.contains('\0') || req_path.contains('\\') {
        return None;
    }
    let lower = req_path.to_ascii_lowercase();
    if lower.contains("%2e") || lower.contains("%2f") || lower.contains("%5c") || lower.contains("%00") {
        return None;
    }
    let clean = req_path.split('?').next().unwrap_or("").trim_start_matches('/');
    let rel = Path::new(clean);
    let mut normalized = PathBuf::new();
    for comp in rel.components() {
        match comp {
            Component::Normal(part) => normalized.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    let canon_root = fs::canonicalize(root).ok()?;
    let candidate = canon_root.join(&normalized);
    let canon_target = fs::canonicalize(&candidate).ok()?;
    if !canon_target.starts_with(&canon_root) || !canon_target.is_file() {
        return None;
    }
    Some(canon_target)
}

/// Returns a MIME type string inferred from the file extension of `path`.
pub fn mime_type_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html") | Some("htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") | Some("mjs") => "application/javascript; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("txt") => "text/plain; charset=utf-8",
        Some("wasm") => "application/wasm",
        _ => "application/octet-stream",
    }
}

/// Reads a static file safely under `root` and returns `(content_type, bytes)`.
pub fn serve_static_file(root: &Path, req_path: &str) -> Option<(String, Vec<u8>)> {
    let target = resolve_safe_static_path(root, req_path)?;
    let bytes = fs::read(&target).ok()?;
    Some((mime_type_for_path(&target).to_string(), bytes))
}

// ---------------------------------------------------------------------------
// SSRF Guard
// ---------------------------------------------------------------------------

/// Validates that `raw_url` uses `http://` or `https://` and does not target `localhost`,
/// `.local` domains, loopback, private, link-local (`169.254.0.0/16`, `fe80::/10`),
/// unspecified, multicast, unique-local IPv6 (`fc00::/7`), or IPv4-mapped IPv6 addresses.
pub fn is_safe_external_url(raw_url: &str) -> bool {
    let trimmed = raw_url.trim();
    let lower_prefix = trimmed.to_ascii_lowercase();
    let rest = if lower_prefix.starts_with("http://") {
        &trimmed[7..]
    } else if lower_prefix.starts_with("https://") {
        &trimmed[8..]
    } else {
        return false;
    };

    let authority_end = rest
        .find(|c| c == '/' || c == '?' || c == '#')
        .unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() {
        return false;
    }

    // Strip optional userinfo (`user:pass@host`).
    let host_port = authority.rsplit('@').next().unwrap_or("");
    if host_port.is_empty() {
        return false;
    }

    let is_bracketed = host_port.starts_with('[');
    let raw_host = if let Some(after_open) = host_port.strip_prefix('[') {
        let close = match after_open.find(']') {
            Some(idx) => idx,
            None => return false,
        };
        let trailing = &after_open[close + 1..];
        if !trailing.is_empty() && !trailing.starts_with(':') {
            return false;
        }
        &after_open[..close]
    } else {
        match host_port.split_once(':') {
            Some((h, _)) => h,
            None => host_port,
        }
    };

    let host = raw_host.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || host.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }

    if host == "localhost"
        || host == "local"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
    {
        return false;
    }

    let ip_candidate = match host.split_once('%') {
        Some((addr_part, _)) => addr_part,
        None => host.as_str(),
    };
    if is_bracketed && ip_candidate.parse::<IpAddr>().is_err() {
        return false;
    }

    if let Ok(ip) = ip_candidate.parse::<IpAddr>() {
        match ip {
            IpAddr::V4(v4) => {
                let octets = v4.octets();
                let is_cgnat = octets[0] == 100 && (octets[1] & 0xc0) == 64;
                if v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    || v4.is_unspecified()
                    || v4.is_multicast()
                    || v4.is_broadcast()
                    || octets[0] == 0
                    || octets[0] >= 240
                    || is_cgnat
                {
                    return false;
                }
            }
            IpAddr::V6(v6) => {
                let segs = v6.segments();
                let is_unique_local = (segs[0] & 0xfe00) == 0xfc00;
                let is_link_local = (segs[0] & 0xffc0) == 0xfe80;
                let is_ipv4_mapped_or_compat = segs[0] == 0
                    && segs[1] == 0
                    && segs[2] == 0
                    && segs[3] == 0
                    && segs[4] == 0
                    && (segs[5] == 0xffff || segs[5] == 0);
                if v6.is_loopback()
                    || v6.is_unspecified()
                    || v6.is_multicast()
                    || is_unique_local
                    || is_link_local
                    || is_ipv4_mapped_or_compat
                {
                    return false;
                }
            }
        }
    }

    true
}

// ---------------------------------------------------------------------------
// Token Revocation (jti) & Brute-Force Login Guard
// ---------------------------------------------------------------------------

/// Thread-safe in-memory revocation list for token identifiers (`jti`).
pub struct TokenRevocationList {
    revoked: Mutex<HashMap<String, Option<Instant>>>,
}

impl Default for TokenRevocationList {
    /// Returns an empty [`TokenRevocationList`].
    fn default() -> Self {
        Self::new()
    }
}

impl TokenRevocationList {
    /// Creates an empty [`TokenRevocationList`].
    pub fn new() -> Self {
        Self {
            revoked: Mutex::new(HashMap::new()),
        }
    }

    /// Revokes `jti` permanently (when `ttl` is `None`) or for `ttl` duration.
    pub fn revoke(&self, jti: &str, ttl: Option<Duration>) {
        if jti.is_empty() {
            return;
        }
        let expiry = ttl.map(|d| Instant::now() + d);
        if let Ok(mut map) = self.revoked.lock() {
            map.insert(jti.to_string(), expiry);
        }
    }

    /// Returns `true` if `jti` is currently revoked.
    pub fn is_revoked(&self, jti: &str) -> bool {
        if jti.is_empty() {
            return false;
        }
        let map = match self.revoked.lock() {
            Ok(m) => m,
            Err(_) => return true,
        };
        match map.get(jti) {
            None => false,
            Some(None) => true,
            Some(Some(deadline)) => Instant::now() < *deadline,
        }
    }

    /// Removes expired revocation entries from memory.
    pub fn prune_expired(&self) {
        if let Ok(mut map) = self.revoked.lock() {
            let now = Instant::now();
            map.retain(|_, exp| exp.map_or(true, |deadline| now < deadline));
        }
    }
}

/// Thread-safe brute-force login lockout guard tracking failed attempts per key.
pub struct LoginGuard {
    max_attempts: u32,
    lockout_duration: Duration,
    attempts: Mutex<HashMap<String, (u32, Option<Instant>)>>,
}

impl LoginGuard {
    /// Creates a new [`LoginGuard`] locking out keys after `max_attempts` failures
    /// for `lockout_duration`.
    pub fn new(max_attempts: u32, lockout_duration: Duration) -> Self {
        Self {
            max_attempts: max_attempts.max(1),
            lockout_duration,
            attempts: Mutex::new(HashMap::new()),
        }
    }

    /// Records a failed login attempt for `key` and returns `true` if `key` is now locked out.
    pub fn record_failure(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut map = match self.attempts.lock() {
            Ok(m) => m,
            Err(_) => return true,
        };
        let entry = map.entry(key.to_string()).or_insert((0, None));
        if let Some(until) = entry.1 {
            if now < until {
                return true;
            }
            entry.0 = 0;
            entry.1 = None;
        }
        entry.0 = entry.0.saturating_add(1);
        if entry.0 >= self.max_attempts {
            entry.1 = Some(now + self.lockout_duration);
            return true;
        }
        false
    }

    /// Returns `true` if `key` is currently within its lockout window.
    pub fn is_locked_out(&self, key: &str) -> bool {
        let map = match self.attempts.lock() {
            Ok(m) => m,
            Err(_) => return true,
        };
        match map.get(key) {
            Some((_, Some(until))) => Instant::now() < *until,
            _ => false,
        }
    }

    /// Clears recorded failures and any active lockout for `key`.
    pub fn reset(&self, key: &str) {
        if let Ok(mut map) = self.attempts.lock() {
            map.remove(key);
        }
    }
}

// ---------------------------------------------------------------------------
// Secret Redaction
// ---------------------------------------------------------------------------

/// Returns `true` when `key` matches or contains a sensitive secret/credential field name.
fn is_sensitive_key(key: &str) -> bool {
    let lower = key.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "password"
            | "secret"
            | "token"
            | "authorization"
            | "cookie"
            | "set-cookie"
            | "api_key"
            | "apikey"
            | "x-api-key"
    ) || lower.contains("password")
        || lower.contains("secret")
        || lower.contains("token")
        || lower.contains("api_key")
        || lower.contains("apikey")
        || lower.contains("x-api-key")
}

/// Returns a copy of `data` with values for sensitive keys masked as `"[REDACTED]"`.
pub fn redact_map(data: &HashMap<String, String>) -> HashMap<String, String> {
    let mut out = HashMap::with_capacity(data.len());
    for (k, v) in data {
        if is_sensitive_key(k) {
            out.insert(k.clone(), "[REDACTED]".to_string());
        } else {
            out.insert(k.clone(), v.clone());
        }
    }
    out
}

/// Returns a copy of HTTP `headers` with sensitive header values masked as `"[REDACTED]"`.
pub fn redact_headers(headers: &HashMap<String, String>) -> HashMap<String, String> {
    redact_map(headers)
}

// ---------------------------------------------------------------------------
// Webhooks HMAC-SHA256
// ---------------------------------------------------------------------------

/// HMAC-SHA256 webhook payload signer, verifier, and SSRF URL validator.
#[derive(Debug, Clone)]
pub struct WebhookSigner {
    secret: Vec<u8>,
}

impl WebhookSigner {
    /// Creates a new [`WebhookSigner`] keyed with `secret`.
    pub fn new(secret: impl Into<Vec<u8>>) -> Self {
        Self {
            secret: secret.into(),
        }
    }

    /// Computes a lower-case hex HMAC-SHA256 signature over `"<timestamp>.<payload>"`.
    pub fn sign(&self, payload: &[u8], timestamp: u64) -> String {
        let mut msg = format!("{}.", timestamp).into_bytes();
        msg.extend_from_slice(payload);
        hex_encode(&hmac_sha256(&self.secret, &msg))
    }

    /// Verifies a webhook signature in constant time and checks the replay window against
    /// the current Unix clock (when `max_age_secs > 0`).
    pub fn verify(
        &self,
        payload: &[u8],
        signature: &str,
        timestamp: u64,
        max_age_secs: u64,
    ) -> bool {
        self.verify_at(payload, signature, timestamp, unix_now(), max_age_secs)
    }

    /// Verifies a webhook signature at an explicit Unix timestamp `now_secs`.
    pub fn verify_at(
        &self,
        payload: &[u8],
        signature: &str,
        timestamp: u64,
        now_secs: u64,
        max_age_secs: u64,
    ) -> bool {
        if max_age_secs > 0 {
            let diff = if now_secs >= timestamp {
                now_secs - timestamp
            } else {
                timestamp - now_secs
            };
            if diff > max_age_secs {
                return false;
            }
        }
        let provided = signature.trim().strip_prefix("sha256=").unwrap_or(signature.trim());
        if provided.is_empty() {
            return false;
        }
        let expected = self.sign(payload, timestamp);
        constant_time_eq(expected.as_bytes(), provided.as_bytes())
    }

    /// Validates that a webhook destination URL passes the SSRF guard.
    pub fn validate_url(&self, raw_url: &str) -> bool {
        is_safe_external_url(raw_url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn security_headers_apply_without_overwriting() {
        let mut headers = HashMap::new();
        headers.insert("x-frame-options".into(), "SAMEORIGIN".into());
        let mut policy = SecurityHeaders::default();
        policy.content_security_policy = Some("default-src 'self'".into());
        policy.apply(&mut headers);

        assert_eq!(headers.get("x-frame-options").map(String::as_str), Some("SAMEORIGIN"));
        assert_eq!(headers.get("x-content-type-options").map(String::as_str), Some("nosniff"));
        assert_eq!(
            headers.get("content-security-policy").map(String::as_str),
            Some("default-src 'self'")
        );
    }

    #[test]
    fn csrf_generation_and_verification() {
        let csrf = CsrfProtection::new(b"csrf-secret-key".to_vec());
        let token = csrf.generate_token();
        assert!(csrf.verify_token(&token));
        assert!(csrf.verify_request("GET", None, None));
        assert!(csrf.verify_request("POST", Some(&token), Some(&token)));
        assert!(!csrf.verify_request("POST", None, None));
        assert!(!csrf.verify_request("POST", Some(&token), Some("different")));
        assert!(!csrf.verify_request("POST", Some("forged.token"), None));
    }

    #[test]
    fn rate_limiter_enforces_limit() {
        let limiter = RateLimiter::new(2, Duration::from_secs(60));
        let r1 = limiter.check("127.0.0.1");
        let r2 = limiter.check("127.0.0.1");
        let r3 = limiter.check("127.0.0.1");
        assert!(r1.allowed && r1.remaining == 1);
        assert!(r2.allowed && r2.remaining == 0);
        assert!(!r3.allowed && r3.remaining == 0);
    }

    #[test]
    fn cors_policy_matches_origins() {
        let cors = CorsConfig {
            allowed_origins: vec!["https://app.example.com".into()],
            allow_credentials: true,
            ..CorsConfig::default()
        };
        let mut ok_headers = HashMap::new();
        cors.apply(Some("https://app.example.com"), &mut ok_headers);
        assert_eq!(
            ok_headers.get("access-control-allow-origin").map(String::as_str),
            Some("https://app.example.com")
        );
        assert_eq!(
            ok_headers.get("access-control-allow-credentials").map(String::as_str),
            Some("true")
        );

        let mut blocked_headers = HashMap::new();
        cors.apply(Some("https://evil.example.com"), &mut blocked_headers);
        assert!(!blocked_headers.contains_key("access-control-allow-origin"));
    }

    #[test]
    fn static_path_blocks_traversal_and_serves_valid_file() {
        let dir = std::env::temp_dir().join(format!("djongrs_sec_{}", random_hex(6)));
        fs::create_dir_all(&dir).unwrap();
        let file_path = dir.join("hello.txt");
        fs::write(&file_path, b"hello static").unwrap();

        assert!(resolve_safe_static_path(&dir, "../Cargo.toml").is_none());
        assert!(resolve_safe_static_path(&dir, "%2e%2e/Cargo.toml").is_none());
        assert!(resolve_safe_static_path(&dir, "sub\\..\\hello.txt").is_none());
        assert!(resolve_safe_static_path(&dir, "hello.txt\0.png").is_none());

        let served = serve_static_file(&dir, "/hello.txt").unwrap();
        assert_eq!(served.0, "text/plain; charset=utf-8");
        assert_eq!(served.1, b"hello static");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ssrf_guard_blocks_internal_and_allows_public_urls() {
        assert!(is_safe_external_url("https://api.example.com/webhooks"));
        assert!(is_safe_external_url("http://93.184.216.34/hook"));

        let blocked = [
            "ftp://example.com/file",
            "file:///etc/passwd",
            "http://localhost/admin",
            "http://db.local/query",
            "http://127.0.0.1:8080/",
            "http://10.0.0.1/",
            "http://172.16.0.1/",
            "http://192.168.1.1/",
            "http://169.254.169.254/latest/meta-data/",
            "http://0.0.0.0/",
            "http://[::1]/",
            "http://[fc00::1]/",
            "http://[fe80::1]/",
            "http://[::ffff:127.0.0.1]/",
        ];
        for url in &blocked {
            assert!(!is_safe_external_url(url), "expected SSRF guard to block {}", url);
        }
    }

    #[test]
    fn csp_nonce_and_hsts_headers() {
        let n1 = generate_csp_nonce();
        let n2 = SecurityHeaders::generate_csp_nonce();
        assert!(!n1.is_empty());
        assert_ne!(n1, n2);

        let mut policy = SecurityHeaders::default();
        policy.csp = Some(format!("default-src 'self'; script-src 'nonce-{}'", n1));
        policy.hsts = true;

        let mut headers = HashMap::new();
        policy.apply(&mut headers);
        assert_eq!(
            headers.get("content-security-policy").map(String::as_str),
            policy.csp.as_deref()
        );
        assert_eq!(
            headers.get("strict-transport-security").map(String::as_str),
            Some("max-age=31536000; includeSubDomains")
        );
    }

    #[test]
    fn token_revocation_and_login_guard() {
        let rev = TokenRevocationList::new();
        assert!(!rev.is_revoked("jti-1"));
        rev.revoke("jti-1", None);
        assert!(rev.is_revoked("jti-1"));
        rev.revoke("jti-2", Some(Duration::from_secs(60)));
        assert!(rev.is_revoked("jti-2"));

        let guard = LoginGuard::new(3, Duration::from_secs(60));
        assert!(!guard.is_locked_out("alice@example.com"));
        assert!(!guard.record_failure("alice@example.com"));
        assert!(!guard.record_failure("alice@example.com"));
        assert!(guard.record_failure("alice@example.com"));
        assert!(guard.is_locked_out("alice@example.com"));
        guard.reset("alice@example.com");
        assert!(!guard.is_locked_out("alice@example.com"));
    }

    #[test]
    fn secret_redaction_masks_sensitive_keys() {
        let mut map = HashMap::new();
        map.insert("username".into(), "alice".into());
        map.insert("password".into(), "hunter2".into());
        map.insert("Authorization".into(), "Bearer secret-tok".into());
        map.insert("Cookie".into(), "sid=123".into());
        map.insert("Set-Cookie".into(), "sid=456".into());
        map.insert("X-API-Key".into(), "key-999".into());
        map.insert("api_key".into(), "k-1".into());
        map.insert("apikey".into(), "k-2".into());
        map.insert("client_secret".into(), "s-1".into());
        map.insert("access_token".into(), "t-1".into());

        let redacted = redact_headers(&map);
        assert_eq!(redacted.get("username").map(String::as_str), Some("alice"));
        for k in [
            "password",
            "Authorization",
            "Cookie",
            "Set-Cookie",
            "X-API-Key",
            "api_key",
            "apikey",
            "client_secret",
            "access_token",
        ] {
            assert_eq!(
                redacted.get(k).map(String::as_str),
                Some("[REDACTED]"),
                "expected key {} to be redacted",
                k
            );
        }
    }

    #[test]
    fn webhook_signer_signs_verifies_and_validates_url() {
        let signer = WebhookSigner::new(b"whsec_rust_test".to_vec());
        let payload = br#"{"event":"order.created"}"#;
        let ts = 1_700_000_000u64;
        let sig = signer.sign(payload, ts);

        assert!(signer.verify_at(payload, &sig, ts, ts + 10, 300));
        assert!(signer.verify_at(payload, &format!("sha256={}", sig), ts, ts + 10, 300));
        assert!(!signer.verify_at(br#"{"event":"tampered"}"#, &sig, ts, ts + 10, 300));
        assert!(!signer.verify_at(payload, &sig, ts, ts + 600, 300));

        assert!(signer.validate_url("https://hooks.example.com/receive"));
        assert!(!signer.validate_url("http://169.254.169.254/latest/meta-data/"));
    }

    #[test]
    fn ssrf_zone_id_and_cors_crlf_hardening() {
        assert!(!is_safe_external_url("http://[fe80::1%25eth0]/"));
        assert!(!is_safe_external_url("http://[::1%lo]/"));
        assert!(!is_safe_external_url("http://240.0.0.1/"));
        assert!(!is_safe_external_url("http://[not-an-ip]/"));

        let cors = CorsConfig {
            allowed_origins: vec!["*".into()],
            allow_credentials: true,
            ..CorsConfig::default()
        };
        let mut headers = HashMap::new();
        cors.apply(Some("https://evil.com\r\nSet-Cookie: a=b"), &mut headers);
        assert_eq!(
            headers.get("access-control-allow-origin").map(String::as_str),
            Some("*")
        );
    }
}
