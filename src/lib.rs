//! DjongRS — Zero-dependency, memory-safe full-stack Rust web framework using pure `std`.
//!
//! # Modules
//! - [`crypto`] — SHA-256, SHA-1, HMAC, PBKDF2, TOTP (RFC 6238), password hashing, signed tokens
//! - [`batteries`] — Cache with TTL, JobQueue with DLQ, I18n, EventBus, RBAC, DjongDb, Env, CSV/NDJSON, AI, SSE, Telemetry, CircuitBreaker
//! - [`security`] — Security headers, CSRF protection, rate limiter, CORS, SSRF guard, webhooks, safe static file serving
//! - [`ws`] — Native RFC 6455 WebSocket handshake and frame codec

pub mod batteries;
pub mod crypto;
pub mod security;
pub mod ws;

use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::batteries::{json_escape, LiveHub, Telemetry};
use crate::security::{CorsConfig, RateLimiter, SecurityHeaders};

/// Incoming HTTP request parsed from raw bytes or constructed directly in unit tests.
#[derive(Debug, Clone)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: HashMap<String, String>,
    pub headers: HashMap<String, String>,
    pub params: HashMap<String, String>,
    pub body: String,
}

impl Request {
    /// Creates a new [`Request`] with parsed query parameters.
    pub fn new(method: &str, raw_path: &str, body: &str) -> Self {
        let (path, qs) = match raw_path.split_once('?') {
            Some((p, q)) => (p.to_string(), q),
            None => (raw_path.to_string(), ""),
        };
        let mut query = HashMap::new();
        for pair in qs.split('&').filter(|s| !s.is_empty()) {
            if let Some((k, v)) = pair.split_once('=') {
                query.insert(k.to_string(), v.to_string());
            }
        }
        Self {
            method: method.to_uppercase(),
            path,
            query,
            headers: HashMap::new(),
            params: HashMap::new(),
            body: body.to_string(),
        }
    }

    /// Builder helper to attach a lowercase header name and value.
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers
            .insert(name.into().to_ascii_lowercase(), value.into());
        self
    }

    /// Case-insensitive header lookup.
    pub fn header(&self, name: &str) -> Option<&str> {
        let lower = name.to_ascii_lowercase();
        self.headers.get(&lower).map(String::as_str)
    }
}

/// Outgoing HTTP response.
#[derive(Debug, Clone)]
pub struct Response {
    pub status: u16,
    pub headers: HashMap<String, String>,
    pub body: String,
}

impl Response {
    /// Creates a JSON response (`application/json; charset=utf-8`).
    pub fn json(status: u16, json_body: impl Into<String>) -> Self {
        let mut headers = HashMap::new();
        headers.insert(
            "content-type".into(),
            "application/json; charset=utf-8".into(),
        );
        Self {
            status,
            headers,
            body: json_body.into(),
        }
    }

    /// Creates a plain-text response (`text/plain; charset=utf-8`).
    pub fn text(status: u16, body: impl Into<String>) -> Self {
        let mut headers = HashMap::new();
        headers.insert("content-type".into(), "text/plain; charset=utf-8".into());
        Self {
            status,
            headers,
            body: body.into(),
        }
    }

    /// Creates an HTML response (`text/html; charset=utf-8`).
    pub fn html(status: u16, body: impl Into<String>) -> Self {
        let mut headers = HashMap::new();
        headers.insert("content-type".into(), "text/html; charset=utf-8".into());
        Self {
            status,
            headers,
            body: body.into(),
        }
    }

    /// Builder helper to set a response header (lowercased key), ignoring names or values containing CR, LF, or NUL bytes.
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        let k = name.into();
        let v = value.into();
        if !k.is_empty() && !has_crlf_or_null(&k) && !has_crlf_or_null(&v) {
            self.headers.insert(k.to_ascii_lowercase(), v);
        }
        self
    }
}

/// Route or RPC action handler function.
pub type Handler = Arc<dyn Fn(&Request) -> Response + Send + Sync>;

/// Middleware function receiving a mutable request and the next step in the pipeline.
pub type Middleware = Arc<dyn Fn(&mut Request, Next<'_>) -> Response + Send + Sync>;

/// Continuation handle passed into middleware functions.
pub struct Next<'a> {
    middlewares: &'a [Middleware],
    endpoint: &'a dyn Fn(&mut Request) -> Response,
}

impl<'a> Next<'a> {
    /// Invokes the next middleware in the pipeline, or the matched endpoint if none remain.
    pub fn run(self, req: &mut Request) -> Response {
        if let Some((first, rest)) = self.middlewares.split_first() {
            let next = Next {
                middlewares: rest,
                endpoint: self.endpoint,
            };
            first(req, next)
        } else {
            (self.endpoint)(req)
        }
    }
}

/// Lifecycle contract for modular DjongRS plugins.
pub trait Plugin: Send + Sync {
    /// Unique identifier for this plugin.
    fn name(&self) -> &str;

    /// Registers routes, RPC actions, or middlewares onto `app`.
    fn register(&self, app: &mut DjongApp);

    /// Optional cleanup hook invoked when the plugin is removed via [`DjongApp::unplug`].
    fn teardown(&self) {}
}

/// Registered HTTP route entry with parsed path segments and owning plugin metadata.
struct Route {
    method: String,
    segments: Vec<String>,
    handler: Handler,
    plugin: Option<String>,
}

/// Registered Zero-API RPC action entry with description, handler, and owning plugin.
struct ActionEntry {
    description: String,
    handler: Handler,
    plugin: Option<String>,
}

/// Registered middleware function and its optional owning plugin name.
struct MiddlewareEntry {
    func: Middleware,
    plugin: Option<String>,
}

/// Stored plugin instance together with its current enabled/disabled toggle state.
struct PluginRecord {
    instance: Box<dyn Plugin>,
    enabled: bool,
}

/// Built-in default security headers plugin (`djong:security`).
struct DefaultSecurityPlugin {
    headers: SecurityHeaders,
}

impl Plugin for DefaultSecurityPlugin {
    /// Returns the built-in plugin name `"djong:security"`.
    fn name(&self) -> &str {
        "djong:security"
    }

    /// Registers a middleware that applies default security headers to every response.
    fn register(&self, app: &mut DjongApp) {
        let policy = self.headers.clone();
        app.use_middleware(move |req, next| {
            let mut res = next.run(req);
            policy.apply(&mut res.headers);
            res
        });
    }
}

/// Built-in default CORS plugin (`djong:cors`).
struct DefaultCorsPlugin {
    config: CorsConfig,
}

impl Plugin for DefaultCorsPlugin {
    /// Returns the built-in plugin name `"djong:cors"`.
    fn name(&self) -> &str {
        "djong:cors"
    }

    /// Registers a middleware that handles CORS preflight requests and response headers.
    fn register(&self, app: &mut DjongApp) {
        let cors = self.config.clone();
        app.use_middleware(move |req, next| {
            let origin = req.header("origin").map(str::to_string);
            if req.method == "OPTIONS" {
                let mut res = Response::text(204, "");
                cors.apply(origin.as_deref(), &mut res.headers);
                return res;
            }
            let mut res = next.run(req);
            cors.apply(origin.as_deref(), &mut res.headers);
            res
        });
    }
}

/// Built-in default rate-limiting plugin (`djong:rate-limit`).
struct DefaultRateLimitPlugin {
    max_requests: u64,
    window: Duration,
}

impl Plugin for DefaultRateLimitPlugin {
    /// Returns the built-in plugin name `"djong:rate-limit"`.
    fn name(&self) -> &str {
        "djong:rate-limit"
    }

    /// Registers a per-client fixed-window rate-limiting middleware on `app`.
    fn register(&self, app: &mut DjongApp) {
        let limiter = Arc::new(RateLimiter::new(self.max_requests, self.window));
        app.use_middleware(move |req, next| {
            let key = req
                .header("x-forwarded-for")
                .or_else(|| req.header("x-real-ip"))
                .unwrap_or("default")
                .to_string();
            let decision = limiter.check(&key);
            if !decision.allowed {
                return Response::json(429, r#"{"ok":false,"error":"Too many requests"}"#)
                    .with_header("x-ratelimit-limit", decision.limit.to_string())
                    .with_header("x-ratelimit-remaining", "0");
            }
            let mut res = next.run(req);
            res.headers
                .insert("x-ratelimit-limit".into(), decision.limit.to_string());
            res.headers.insert(
                "x-ratelimit-remaining".into(),
                decision.remaining.to_string(),
            );
            res
        });
    }
}

/// Zero-dependency DjongRS application container.
pub struct DjongApp {
    pub name: String,
    pub max_body_bytes: usize,
    pub auto_security: bool,
    pub security_headers: SecurityHeaders,
    pub live_hub: Arc<LiveHub>,
    pub telemetry: Arc<Telemetry>,
    routes: Vec<Route>,
    actions: BTreeMap<String, ActionEntry>,
    middlewares: Vec<MiddlewareEntry>,
    plugins: BTreeMap<String, PluginRecord>,
    registering_plugin: Option<String>,
}

impl DjongApp {
    /// Creates a new DjongRS application with hardened defaults.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            max_body_bytes: 1_048_576,
            auto_security: true,
            security_headers: SecurityHeaders::default(),
            live_hub: Arc::new(LiveHub::new()),
            telemetry: Arc::new(Telemetry::new()),
            routes: Vec::new(),
            actions: BTreeMap::new(),
            middlewares: Vec::new(),
            plugins: BTreeMap::new(),
            registering_plugin: None,
        }
    }

    /// Installs the default toggleable DjongRS plugin suite:
    /// `djong:security`, `djong:cors`, and `djong:rate-limit`.
    pub fn use_defaults(&mut self) -> &mut Self {
        let sec_headers = self.security_headers.clone();
        self.plugin(DefaultSecurityPlugin {
            headers: sec_headers,
        });
        self.plugin(DefaultCorsPlugin {
            config: CorsConfig::default(),
        });
        self.plugin(DefaultRateLimitPlugin {
            max_requests: 100,
            window: Duration::from_secs(60),
        });
        self
    }

    /// Registers a middleware function in the request pipeline.
    pub fn use_middleware<F>(&mut self, mw: F) -> &mut Self
    where
        F: Fn(&mut Request, Next<'_>) -> Response + Send + Sync + 'static,
    {
        self.middlewares.push(MiddlewareEntry {
            func: Arc::new(mw),
            plugin: self.registering_plugin.clone(),
        });
        self
    }

    /// Installs a [`Plugin`] and tracks every route, action, and middleware it registers.
    pub fn plugin<P: Plugin + 'static>(&mut self, plugin: P) -> &mut Self {
        let name = plugin.name().to_string();
        if self.plugins.contains_key(&name) {
            self.unplug(&name);
        }
        self.registering_plugin = Some(name.clone());
        plugin.register(self);
        self.registering_plugin = None;
        self.plugins.insert(
            name,
            PluginRecord {
                instance: Box::new(plugin),
                enabled: true,
            },
        );
        self
    }

    /// Temporarily disables a registered plugin's routes, actions, and middlewares without tearing it down.
    pub fn disable_plugin(&mut self, name: &str) -> bool {
        if let Some(rec) = self.plugins.get_mut(name) {
            rec.enabled = false;
            true
        } else {
            false
        }
    }

    /// Re-enables a previously disabled plugin.
    pub fn enable_plugin(&mut self, name: &str) -> bool {
        if let Some(rec) = self.plugins.get_mut(name) {
            rec.enabled = true;
            true
        } else {
            false
        }
    }

    /// Permanently removes a plugin, invoking its [`Plugin::teardown`] hook and stripping its
    /// routes, actions, and middlewares.
    pub fn unplug(&mut self, name: &str) -> bool {
        let rec = match self.plugins.remove(name) {
            Some(r) => r,
            None => return false,
        };
        rec.instance.teardown();
        self.routes.retain(|r| r.plugin.as_deref() != Some(name));
        self.middlewares
            .retain(|m| m.plugin.as_deref() != Some(name));
        self.actions.retain(|_, a| a.plugin.as_deref() != Some(name));
        true
    }

    /// Lists names of all currently enabled plugins.
    pub fn active_plugins(&self) -> Vec<&str> {
        self.plugins
            .iter()
            .filter(|(_, rec)| rec.enabled)
            .map(|(name, _)| name.as_str())
            .collect()
    }

    /// Registers a route for an arbitrary HTTP method (or `"ALL"`).
    /// Supports `:param` segments and trailing `*` wildcards.
    pub fn route<F>(&mut self, method: &str, pattern: &str, handler: F) -> &mut Self
    where
        F: Fn(&Request) -> Response + Send + Sync + 'static,
    {
        let clean = pattern.trim_matches('/');
        let segments = if clean.is_empty() {
            Vec::new()
        } else {
            clean.split('/').map(String::from).collect()
        };
        self.routes.push(Route {
            method: method.to_uppercase(),
            segments,
            handler: Arc::new(handler),
            plugin: self.registering_plugin.clone(),
        });
        self
    }

    /// Registers a `GET` route.
    pub fn get<F>(&mut self, pattern: &str, handler: F) -> &mut Self
    where
        F: Fn(&Request) -> Response + Send + Sync + 'static,
    {
        self.route("GET", pattern, handler)
    }

    /// Registers a `POST` route.
    pub fn post<F>(&mut self, pattern: &str, handler: F) -> &mut Self
    where
        F: Fn(&Request) -> Response + Send + Sync + 'static,
    {
        self.route("POST", pattern, handler)
    }

    /// Registers a `PUT` route.
    pub fn put<F>(&mut self, pattern: &str, handler: F) -> &mut Self
    where
        F: Fn(&Request) -> Response + Send + Sync + 'static,
    {
        self.route("PUT", pattern, handler)
    }

    /// Registers a `PATCH` route.
    pub fn patch<F>(&mut self, pattern: &str, handler: F) -> &mut Self
    where
        F: Fn(&Request) -> Response + Send + Sync + 'static,
    {
        self.route("PATCH", pattern, handler)
    }

    /// Registers a `DELETE` route.
    pub fn delete<F>(&mut self, pattern: &str, handler: F) -> &mut Self
    where
        F: Fn(&Request) -> Response + Send + Sync + 'static,
    {
        self.route("DELETE", pattern, handler)
    }

    /// Registers a Zero-API RPC action exposed at `POST /__djong/rpc/<name>` and via `/__djong/mcp`.
    pub fn action<F>(&mut self, name: &str, description: &str, handler: F) -> &mut Self
    where
        F: Fn(&Request) -> Response + Send + Sync + 'static,
    {
        self.actions.insert(
            name.to_string(),
            ActionEntry {
                description: description.to_string(),
                handler: Arc::new(handler),
                plugin: self.registering_plugin.clone(),
            },
        );
        self
    }

    /// Returns `true` when an entry has no owning plugin or its owning plugin is currently enabled.
    fn is_owner_active(&self, plugin: Option<&str>) -> bool {
        match plugin {
            None => true,
            Some(name) => self.plugins.get(name).map(|p| p.enabled).unwrap_or(false),
        }
    }

    /// Transport-agnostic request dispatcher usable by both the TCP server and unit tests.
    pub fn handle(&self, mut req: Request) -> Response {
        let start = Instant::now();
        if req.body.len() > self.max_body_bytes {
            let mut res = Response::json(413, r#"{"ok":false,"error":"Payload too large"}"#);
            if self.auto_security {
                self.security_headers.apply(&mut res.headers);
            }
            self.telemetry
                .record_request(start.elapsed().as_millis() as u64, res.status >= 500);
            return res;
        }

        let active_mw: Vec<Middleware> = self
            .middlewares
            .iter()
            .filter(|m| self.is_owner_active(m.plugin.as_deref()))
            .map(|m| Arc::clone(&m.func))
            .collect();

        let endpoint = |r: &mut Request| self.dispatch(r);
        let next = Next {
            middlewares: &active_mw,
            endpoint: &endpoint,
        };
        let mut res = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            next.run(&mut req)
        })) {
            Ok(r) => r,
            Err(_) => Response::json(500, r#"{"ok":false,"error":"Internal server error"}"#),
        };

        if self.auto_security {
            self.security_headers.apply(&mut res.headers);
        }
        self.telemetry
            .record_request(start.elapsed().as_millis() as u64, res.status >= 500);
        res
    }

    /// Routes a request to built-in `/__djong/*` endpoints, RPC actions, or user-defined routes.
    fn dispatch(&self, req: &mut Request) -> Response {
        if req.method == "GET" && req.path == "/__djong/health" {
            let active_routes = self
                .routes
                .iter()
                .filter(|r| self.is_owner_active(r.plugin.as_deref()))
                .count();
            let active_actions = self
                .actions
                .values()
                .filter(|a| self.is_owner_active(a.plugin.as_deref()))
                .count();
            return Response::json(
                200,
                format!(
                    r#"{{"ok":true,"name":"{}","routes":{},"actions":{},"plugins":{}}}"#,
                    json_escape(&self.name),
                    active_routes,
                    active_actions,
                    self.active_plugins().len()
                ),
            );
        }

        if req.method == "GET" && req.path == "/__djong/client.js" {
            let mut res = Response::text(200, DJONG_CLIENT_JS);
            res.headers.insert(
                "content-type".into(),
                "application/javascript; charset=utf-8".into(),
            );
            return res;
        }

        if req.method == "GET" && req.path == "/__djong/live" {
            let mut stream = LiveHub::format_sse("connected", r#"{"ok":true}"#, None);
            for evt in self.live_hub.recent_events() {
                stream.push_str(&LiveHub::format_sse(&evt.event, &evt.data, Some(evt.id)));
            }
            let mut res = Response::text(200, stream);
            res.headers
                .insert("content-type".into(), "text/event-stream; charset=utf-8".into());
            res.headers
                .insert("cache-control".into(), "no-cache".into());
            res.headers
                .insert("connection".into(), "keep-alive".into());
            return res;
        }

        if req.method == "GET" && req.path == "/__djong/metrics" {
            let mut res = Response::text(200, self.telemetry.render_prometheus());
            res.headers.insert(
                "content-type".into(),
                "text/plain; version=0.0.4; charset=utf-8".into(),
            );
            return res;
        }

        if req.method == "GET" && req.path == "/__djong/studio" {
            if std::env::var("DJONG_ENV").ok().as_deref() == Some("production") {
                return Response::json(404, r#"{"ok":false,"error":"Not found"}"#);
            }
            return Response::html(200, self.render_studio_html());
        }

        if req.method == "GET" && req.path == "/__djong/llms.txt" {
            let mut out = format!("# {}\n\n## RPC Actions\n", self.name);
            for (k, entry) in &self.actions {
                if self.is_owner_active(entry.plugin.as_deref()) {
                    out.push_str(&format!("- `{}`: {}\n", k, entry.description));
                }
            }
            return Response::text(200, out);
        }

        if req.method == "POST" && req.path == "/__djong/mcp" {
            return self.handle_mcp(req);
        }

        if req.method == "POST" && req.path.starts_with("/__djong/rpc/") {
            let name = &req.path["/__djong/rpc/".len()..];
            return match self.actions.get(name) {
                Some(entry) if self.is_owner_active(entry.plugin.as_deref()) => (entry.handler)(req),
                _ => Response::json(
                    404,
                    format!(
                        r#"{{"ok":false,"error":"Unknown action: {}"}}"#,
                        json_escape(name)
                    ),
                ),
            };
        }

        self.match_route(req)
            .unwrap_or_else(|| Response::json(404, r#"{"ok":false,"error":"Not found"}"#))
    }

    /// Handles JSON-RPC 2.0 MCP `tools/list` and `tools/call` requests at `/__djong/mcp`.
    fn handle_mcp(&self, req: &Request) -> Response {
        let id = extract_json_id(&req.body).unwrap_or_else(|| "null".to_string());
        let method = match extract_json_string(&req.body, "method") {
            Some(m) => m,
            None => {
                return Response::json(
                    400,
                    format!(
                        r#"{{"jsonrpc":"2.0","id":{},"error":{{"code":-32600,"message":"Invalid Request"}}}}"#,
                        id
                    ),
                );
            }
        };

        if method == "tools/list" {
            let mut tools = Vec::new();
            for (name, entry) in &self.actions {
                if self.is_owner_active(entry.plugin.as_deref()) {
                    tools.push(format!(
                        r#"{{"name":"{}","description":"{}","inputSchema":{{"type":"object"}}}}"#,
                        json_escape(name),
                        json_escape(&entry.description)
                    ));
                }
            }
            return Response::json(
                200,
                format!(
                    r#"{{"jsonrpc":"2.0","id":{},"result":{{"tools":[{}]}}}}"#,
                    id,
                    tools.join(",")
                ),
            );
        }

        if method == "tools/call" {
            let params_slice = match req.body.find("\"params\"") {
                Some(idx) => &req.body[idx..],
                None => &req.body,
            };
            let tool_name = match extract_json_string(params_slice, "name") {
                Some(n) => n,
                None => {
                    return Response::json(
                        400,
                        format!(
                            r#"{{"jsonrpc":"2.0","id":{},"error":{{"code":-32602,"message":"Missing tool name"}}}}"#,
                            id
                        ),
                    );
                }
            };
            let entry = match self.actions.get(&tool_name) {
                Some(e) if self.is_owner_active(e.plugin.as_deref()) => e,
                _ => {
                    return Response::json(
                        404,
                        format!(
                            r#"{{"jsonrpc":"2.0","id":{},"error":{{"code":-32602,"message":"Unknown tool: {}"}}}}"#,
                            id,
                            json_escape(&tool_name)
                        ),
                    );
                }
            };
            let mut rpc_req = Request::new("POST", &format!("/__djong/rpc/{}", tool_name), &req.body);
            rpc_req.headers = req.headers.clone();
            let resp = (entry.handler)(&rpc_req);
            return Response::json(
                200,
                format!(
                    r#"{{"jsonrpc":"2.0","id":{},"result":{{"content":[{{"type":"text","text":"{}"}}]}}}}"#,
                    id,
                    json_escape(&resp.body)
                ),
            );
        }

        Response::json(
            404,
            format!(
                r#"{{"jsonrpc":"2.0","id":{},"error":{{"code":-32601,"message":"Method not found: {}"}}}}"#,
                id,
                json_escape(&method)
            ),
        )
    }

    /// Matches `req` against active registered routes, populating path parameters on a hit.
    fn match_route(&self, req: &mut Request) -> Option<Response> {
        let clean = req.path.trim_matches('/');
        let parts: Vec<&str> = if clean.is_empty() {
            Vec::new()
        } else {
            clean.split('/').collect()
        };

        for route in &self.routes {
            if !self.is_owner_active(route.plugin.as_deref()) {
                continue;
            }
            if route.method != req.method && route.method != "ALL" {
                continue;
            }
            let mut params = HashMap::new();
            let mut ok = true;
            let mut wildcard = false;
            for (i, seg) in route.segments.iter().enumerate() {
                if seg == "*" {
                    params.insert("*".into(), parts[i..].join("/"));
                    wildcard = true;
                    break;
                }
                if i >= parts.len() {
                    ok = false;
                    break;
                }
                if let Some(key) = seg.strip_prefix(':') {
                    params.insert(key.into(), parts[i].into());
                } else if seg != parts[i] {
                    ok = false;
                    break;
                }
            }
            if wildcard || (ok && parts.len() == route.segments.len()) {
                req.params = params;
                return Some((route.handler)(req));
            }
        }
        None
    }

    /// Renders the built-in DjongRS Studio inspection HTML page.
    fn render_studio_html(&self) -> String {
        let mut route_rows = String::new();
        let mut active_routes = 0usize;
        for route in &self.routes {
            if !self.is_owner_active(route.plugin.as_deref()) {
                continue;
            }
            active_routes += 1;
            let pattern = if route.segments.is_empty() {
                "/".to_string()
            } else {
                format!("/{}", route.segments.join("/"))
            };
            route_rows.push_str(&format!(
                "<tr><td><code>{}</code></td><td><code>{}</code></td><td>{}</td></tr>\n",
                escape_html(&route.method),
                escape_html(&pattern),
                escape_html(route.plugin.as_deref().unwrap_or("core"))
            ));
        }
        if route_rows.is_empty() {
            route_rows.push_str("<tr><td colspan=\"3\">No routes registered.</td></tr>\n");
        }

        let mut action_rows = String::new();
        let mut active_actions = 0usize;
        for (name, entry) in &self.actions {
            if !self.is_owner_active(entry.plugin.as_deref()) {
                continue;
            }
            active_actions += 1;
            action_rows.push_str(&format!(
                "<tr><td><code>{}</code></td><td>{}</td><td><code>POST /__djong/rpc/{}</code></td></tr>\n",
                escape_html(name),
                escape_html(&entry.description),
                escape_html(name)
            ));
        }
        if action_rows.is_empty() {
            action_rows.push_str("<tr><td colspan=\"3\">No RPC actions registered.</td></tr>\n");
        }

        let mut plugin_rows = String::new();
        for (name, rec) in &self.plugins {
            let status = if rec.enabled { "enabled" } else { "disabled" };
            plugin_rows.push_str(&format!(
                "<tr><td><code>{}</code></td><td>{}</td></tr>\n",
                escape_html(name),
                status
            ));
        }
        if plugin_rows.is_empty() {
            plugin_rows.push_str("<tr><td colspan=\"2\">No plugins installed.</td></tr>\n");
        }

        format!(
            r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>{name} - DjongRS Studio</title>
  <style>
    :root {{ --bg:#0b1020; --panel:#121933; --text:#e6ecf8; --muted:#9aa7c7; --accent:#e07a5f; --border:#243055; }}
    * {{ box-sizing:border-box; }}
    body {{ margin:0; font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif; background:var(--bg); color:var(--text); padding:28px; }}
    .wrap {{ max-width:980px; margin:0 auto; }}
    h1 {{ margin:0 0 8px; color:#fff; }}
    .sub {{ color:var(--muted); margin-bottom:24px; }}
    .cards {{ display:grid; grid-template-columns:repeat(auto-fit,minmax(160px,1fr)); gap:12px; margin-bottom:24px; }}
    .card {{ background:var(--panel); border:1px solid var(--border); border-radius:8px; padding:14px; }}
    .card .label {{ font-size:0.8rem; color:var(--muted); text-transform:uppercase; }}
    .card .val {{ font-size:1.5rem; font-weight:700; color:var(--accent); margin-top:4px; }}
    section {{ background:var(--panel); border:1px solid var(--border); border-radius:8px; padding:18px; margin-bottom:18px; }}
    h2 {{ margin:0 0 12px; font-size:1.1rem; color:#fff; }}
    table {{ width:100%; border-collapse:collapse; }}
    th,td {{ border-bottom:1px solid var(--border); padding:8px 10px; text-align:left; font-size:0.92rem; }}
    th {{ color:var(--muted); font-weight:600; }}
    code {{ background:#1a2342; padding:2px 6px; border-radius:4px; font-size:0.88em; }}
  </style>
</head>
<body>
  <div class="wrap">
    <h1>{name} - DjongRS Studio</h1>
    <p class="sub">Development inspector for routes, Zero-API RPC actions, plugins, and runtime health.</p>
    <div class="cards">
      <div class="card"><div class="label">Health</div><div class="val">OK</div></div>
      <div class="card"><div class="label">Routes</div><div class="val">{active_routes}</div></div>
      <div class="card"><div class="label">RPC Actions</div><div class="val">{active_actions}</div></div>
      <div class="card"><div class="label">Active Plugins</div><div class="val">{active_plugins}</div></div>
      <div class="card"><div class="label">Requests</div><div class="val">{requests}</div></div>
      <div class="card"><div class="label">Errors</div><div class="val">{errors}</div></div>
    </div>
    <section>
      <h2>Routes</h2>
      <table><thead><tr><th>Method</th><th>Pattern</th><th>Owner</th></tr></thead><tbody>{route_rows}</tbody></table>
    </section>
    <section>
      <h2>RPC Actions</h2>
      <table><thead><tr><th>Action</th><th>Description</th><th>Endpoint</th></tr></thead><tbody>{action_rows}</tbody></table>
    </section>
    <section>
      <h2>Plugins</h2>
      <table><thead><tr><th>Plugin</th><th>Status</th></tr></thead><tbody>{plugin_rows}</tbody></table>
    </section>
  </div>
</body>
</html>
"#,
            name = escape_html(&self.name),
            active_routes = active_routes,
            active_actions = active_actions,
            active_plugins = self.active_plugins().len(),
            requests = self.telemetry.requests(),
            errors = self.telemetry.errors(),
            route_rows = route_rows,
            action_rows = action_rows,
            plugin_rows = plugin_rows
        )
    }

    /// Starts a minimal zero-dependency HTTP/1.1 TCP server with auto-port fallback.
    pub fn listen(&self, host: &str, port: u16) -> std::io::Result<()> {
        let mut bound = None;
        let mut chosen = port;
        for p in port..port.saturating_add(100) {
            if let Ok(listener) = TcpListener::bind((host, p)) {
                bound = Some(listener);
                chosen = p;
                break;
            }
        }
        let listener = bound.ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::AddrInUse, "No free port available")
        })?;
        println!(
            "[DjongRS] {} listening on http://{}:{}",
            self.name, host, chosen
        );

        for stream in listener.incoming().flatten() {
            let mut s = stream;
            let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
            let _ = s.set_write_timeout(Some(Duration::from_secs(10)));
            let mut buf = [0u8; 16_384];
            if let Ok(n) = s.read(&mut buf) {
                if n == 0 {
                    continue;
                }
                let raw = String::from_utf8_lossy(&buf[..n]);
                let (head_part, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
                let mut lines = head_part.lines();
                let first_line = lines.next().unwrap_or("GET / HTTP/1.1");
                let mut parts = first_line.split_whitespace();
                let method = parts.next().unwrap_or("GET");
                let path = parts.next().unwrap_or("/");
                let mut req = Request::new(method, path, body);
                for line in lines {
                    if let Some((k, v)) = line.split_once(':') {
                        req.headers
                            .insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
                    }
                }
                let declared_len = req
                    .header("content-length")
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(0);
                let resp = if declared_len > self.max_body_bytes {
                    let mut r = Response::json(413, r#"{"ok":false,"error":"Payload too large"}"#);
                    if self.auto_security {
                        self.security_headers.apply(&mut r.headers);
                    }
                    r
                } else {
                    self.handle(req)
                };
                let mut head = format!(
                    "HTTP/1.1 {} {}\r\nContent-Length: {}\r\nConnection: close\r\n",
                    resp.status,
                    status_reason(resp.status),
                    resp.body.len()
                );
                for (k, v) in &resp.headers {
                    if has_crlf_or_null(k) || has_crlf_or_null(v) {
                        continue;
                    }
                    head.push_str(&format!("{}: {}\r\n", k, v));
                }
                head.push_str("\r\n");
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(resp.body.as_bytes());
            }
        }
        Ok(())
    }
}

/// Zero-dependency reactive signals and Zero-API RPC micro-client served at `/__djong/client.js`.
const DJONG_CLIENT_JS: &str = r#"// DjongRS Reactive Signals & Zero-API RPC Micro-Client
let _activeEffect = null;

export function signal(initialValue) {
  let value = initialValue;
  const subs = new Set();
  const s = () => {
    if (_activeEffect) subs.add(_activeEffect);
    return value;
  };
  s.get = s;
  s.set = (next) => {
    const resolved = typeof next === "function" ? next(value) : next;
    if (!Object.is(value, resolved)) {
      value = resolved;
      for (const fn of Array.from(subs)) fn();
    }
    return value;
  };
  return s;
}

export function effect(fn) {
  const runner = () => {
    const prev = _activeEffect;
    _activeEffect = runner;
    try {
      fn();
    } finally {
      _activeEffect = prev;
    }
  };
  runner();
  return runner;
}

export function computed(fn) {
  const out = signal(undefined);
  effect(() => out.set(fn()));
  return out;
}

export async function call(action, payload = {}) {
  const res = await fetch(`/__djong/rpc/${encodeURIComponent(action)}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
  const text = await res.text();
  try {
    return JSON.parse(text);
  } catch {
    return text;
  }
}

if (typeof window !== "undefined") {
  window.Djong = { signal, computed, effect, call };
}
"#;

/// Returns `true` when `s` contains CR, LF, or NUL bytes (HTTP header injection guard).
fn has_crlf_or_null(s: &str) -> bool {
    s.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0)
}

/// Escapes HTML special characters to prevent XSS in server-rendered views.
fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Maps an HTTP status code to its standard HTTP/1.1 reason phrase.
fn status_reason(code: u16) -> &'static str {
    match code {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        _ => "OK",
    }
}

/// Minimal zero-dependency extractor for a string field `"key": "value"` in a JSON object.
fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let mut search_from = 0usize;
    while let Some(pos) = json[search_from..].find(&needle) {
        let after_key = &json[search_from + pos + needle.len()..];
        let trimmed = after_key.trim_start();
        if let Some(after_colon) = trimmed.strip_prefix(':') {
            let val_part = after_colon.trim_start();
            if let Some(rest) = val_part.strip_prefix('"') {
                let mut out = String::new();
                let mut escaped = false;
                for ch in rest.chars() {
                    if escaped {
                        match ch {
                            'n' => out.push('\n'),
                            'r' => out.push('\r'),
                            't' => out.push('\t'),
                            '"' => out.push('"'),
                            '\\' => out.push('\\'),
                            other => out.push(other),
                        }
                        escaped = false;
                    } else if ch == '\\' {
                        escaped = true;
                    } else if ch == '"' {
                        return Some(out);
                    } else {
                        out.push(ch);
                    }
                }
            }
        }
        search_from += pos + needle.len();
    }
    None
}

/// Minimal zero-dependency extractor for a JSON-RPC `"id"` literal (string, integer, or null).
fn extract_json_id(json: &str) -> Option<String> {
    let needle = "\"id\"";
    let pos = json.find(needle)?;
    let after_key = json[pos + needle.len()..].trim_start();
    let after_colon = after_key.strip_prefix(':')?.trim_start();
    if let Some(rest) = after_colon.strip_prefix('"') {
        let end = rest.find('"')?;
        return Some(format!("\"{}\"", json_escape(&rest[..end])));
    }
    let end = after_colon
        .find(|c: char| c == ',' || c == '}' || c.is_whitespace())
        .unwrap_or(after_colon.len());
    let lit = &after_colon[..end];
    if lit == "null" || lit.parse::<i64>().is_ok() {
        Some(lit.to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct DemoPlugin {
        torn_down: Arc<AtomicBool>,
    }

    impl Plugin for DemoPlugin {
        fn name(&self) -> &str {
            "demo"
        }

        fn register(&self, app: &mut DjongApp) {
            app.get("/plugin/ping", |_| Response::text(200, "plugin-pong"));
            app.action("demo.hello", "Demo plugin action", |_| {
                Response::json(200, r#"{"ok":true,"from":"demo"}"#)
            });
        }

        fn teardown(&self) {
            self.torn_down.store(true, Ordering::SeqCst);
        }
    }

    #[test]
    fn routing_rpc_mcp_health_llms_and_security() {
        let mut app = DjongApp::new("DjongRS Test");
        app.get("/users/:id", |req| {
            let id = req.params.get("id").cloned().unwrap_or_default();
            Response::json(200, format!(r#"{{"id":"{}"}}"#, id))
        });
        app.get("/files/*", |req| {
            let rest = req.params.get("*").cloned().unwrap_or_default();
            Response::text(200, rest)
        });
        app.action("ping", "Health ping action", |_req| {
            Response::json(200, r#"{"ok":true,"data":"pong"}"#)
        });

        let r1 = app.handle(Request::new("GET", "/users/42?role=admin", ""));
        assert_eq!(r1.status, 200);
        assert_eq!(r1.body, r#"{"id":"42"}"#);
        assert_eq!(
            r1.headers.get("x-content-type-options").map(String::as_str),
            Some("nosniff")
        );

        let rw = app.handle(Request::new("GET", "/files/a/b/c.txt", ""));
        assert_eq!(rw.status, 200);
        assert_eq!(rw.body, "a/b/c.txt");

        let r2 = app.handle(Request::new("POST", "/__djong/rpc/ping", "{}"));
        assert_eq!(r2.status, 200);
        assert!(r2.body.contains("pong"));

        let r3 = app.handle(Request::new("GET", "/__djong/llms.txt", ""));
        assert!(r3.body.contains("ping"));

        let r4 = app.handle(Request::new("GET", "/__djong/health", ""));
        assert_eq!(r4.status, 200);
        assert!(r4.body.contains(r#""ok":true"#));

        let mcp_list = app.handle(Request::new(
            "POST",
            "/__djong/mcp",
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
        ));
        assert_eq!(mcp_list.status, 200);
        assert!(mcp_list.body.contains(r#""name":"ping""#));

        let mcp_call = app.handle(Request::new(
            "POST",
            "/__djong/mcp",
            r#"{"jsonrpc":"2.0","id":"c1","method":"tools/call","params":{"name":"ping","arguments":{}}}"#,
        ));
        assert_eq!(mcp_call.status, 200);
        assert!(mcp_call.body.contains("pong"));
        assert!(mcp_call.body.contains(r#""id":"c1""#));
    }

    #[test]
    fn middleware_pipeline_and_short_circuit() {
        let mut app = DjongApp::new("Middleware Test");
        app.use_middleware(|req, next| {
            if req.header("x-block") == Some("1") {
                return Response::text(403, "blocked");
            }
            let mut res = next.run(req);
            res.headers.insert("x-trace".into(), "ok".into());
            res
        });
        app.get("/hello", |_| Response::text(200, "world"));

        let ok = app.handle(Request::new("GET", "/hello", ""));
        assert_eq!(ok.status, 200);
        assert_eq!(ok.headers.get("x-trace").map(String::as_str), Some("ok"));

        let blocked = app.handle(Request::new("GET", "/hello", "").with_header("X-Block", "1"));
        assert_eq!(blocked.status, 403);
        assert_eq!(blocked.body, "blocked");
    }

    #[test]
    fn plugin_lifecycle_disable_enable_and_unplug() {
        let torn_down = Arc::new(AtomicBool::new(false));
        let mut app = DjongApp::new("Plugin Test");
        app.plugin(DemoPlugin {
            torn_down: Arc::clone(&torn_down),
        });

        assert_eq!(app.active_plugins(), vec!["demo"]);
        assert_eq!(app.handle(Request::new("GET", "/plugin/ping", "")).status, 200);
        assert_eq!(
            app.handle(Request::new("POST", "/__djong/rpc/demo.hello", "{}")).status,
            200
        );

        assert!(app.disable_plugin("demo"));
        assert!(app.active_plugins().is_empty());
        assert_eq!(app.handle(Request::new("GET", "/plugin/ping", "")).status, 404);
        assert_eq!(
            app.handle(Request::new("POST", "/__djong/rpc/demo.hello", "{}")).status,
            404
        );

        assert!(app.enable_plugin("demo"));
        assert_eq!(app.handle(Request::new("GET", "/plugin/ping", "")).status, 200);

        assert!(app.unplug("demo"));
        assert!(torn_down.load(Ordering::SeqCst));
        assert_eq!(app.handle(Request::new("GET", "/plugin/ping", "")).status, 404);
    }

    #[test]
    fn use_defaults_installs_toggleable_plugins() {
        let mut app = DjongApp::new("Defaults Test");
        app.auto_security = false;
        app.use_defaults();
        app.get("/ok", |_| Response::text(200, "ok"));

        let active = app.active_plugins();
        assert!(active.contains(&"djong:security"));
        assert!(active.contains(&"djong:cors"));
        assert!(active.contains(&"djong:rate-limit"));

        let res = app.handle(
            Request::new("GET", "/ok", "").with_header("Origin", "https://example.com"),
        );
        assert_eq!(res.status, 200);
        assert_eq!(
            res.headers.get("x-content-type-options").map(String::as_str),
            Some("nosniff")
        );
        assert_eq!(
            res.headers
                .get("access-control-allow-origin")
                .map(String::as_str),
            Some("*")
        );
        assert!(res.headers.contains_key("x-ratelimit-remaining"));

        let preflight = app.handle(
            Request::new("OPTIONS", "/ok", "").with_header("Origin", "https://example.com"),
        );
        assert_eq!(preflight.status, 204);
        assert!(preflight.headers.contains_key("access-control-allow-origin"));

        assert!(app.disable_plugin("djong:cors"));
        let res_no_cors = app.handle(
            Request::new("GET", "/ok", "").with_header("Origin", "https://example.com"),
        );
        assert!(!res_no_cors.headers.contains_key("access-control-allow-origin"));
    }

    #[test]
    fn client_js_live_sse_and_metrics_endpoints() {
        let mut app = DjongApp::new("Runtime Test");
        app.get("/boom", |_| Response::text(500, "internal error"));

        let js = app.handle(Request::new("GET", "/__djong/client.js", ""));
        assert_eq!(js.status, 200);
        assert_eq!(
            js.headers.get("content-type").map(String::as_str),
            Some("application/javascript; charset=utf-8")
        );
        assert!(js.body.contains("export function signal"));
        assert!(js.body.contains("export function computed"));
        assert!(js.body.contains("export function effect"));
        assert!(js.body.contains("export async function call"));

        app.live_hub.publish("ping", r#"{"seq":1}"#);
        let live = app.handle(Request::new("GET", "/__djong/live", ""));
        assert_eq!(live.status, 200);
        assert_eq!(
            live.headers.get("content-type").map(String::as_str),
            Some("text/event-stream; charset=utf-8")
        );
        assert!(live.body.contains("event: connected"));
        assert!(live.body.contains("event: ping"));
        assert!(live.body.contains(r#"data: {"seq":1}"#));

        let err = app.handle(Request::new("GET", "/boom", ""));
        assert_eq!(err.status, 500);

        let metrics = app.handle(Request::new("GET", "/__djong/metrics", ""));
        assert_eq!(metrics.status, 200);
        assert!(metrics.body.contains("djongrs_http_requests_total"));
        assert!(metrics.body.contains("djongrs_http_errors_total 1"));
    }

    #[test]
    fn studio_ui_dev_and_production_gate() {
        std::env::remove_var("DJONG_ENV");
        let mut app = DjongApp::new("Studio App");
        app.use_defaults();
        app.get("/items/:id", |_| Response::text(200, "item"));
        app.action("items.list", "List all items", |_| {
            Response::json(200, "[]")
        });

        let dev_res = app.handle(Request::new("GET", "/__djong/studio", ""));
        assert_eq!(dev_res.status, 200);
        assert!(dev_res
            .headers
            .get("content-type")
            .map(|v| v.contains("text/html"))
            .unwrap_or(false));
        assert!(dev_res.body.contains("Studio App - DjongRS Studio"));
        assert!(dev_res.body.contains("/items/:id"));
        assert!(dev_res.body.contains("items.list"));
        assert!(dev_res.body.contains("djong:security"));

        std::env::set_var("DJONG_ENV", "production");
        let prod_res = app.handle(Request::new("GET", "/__djong/studio", ""));
        std::env::remove_var("DJONG_ENV");
        assert_eq!(prod_res.status, 404);
    }

    #[test]
    fn security_hardening_crlf_panic_and_mcp_id() {
        let res = Response::text(200, "ok")
            .with_header("X-Safe", "good")
            .with_header("X-Evil", "bad\r\nSet-Cookie: hacked=1");
        assert_eq!(res.headers.get("x-safe").map(String::as_str), Some("good"));
        assert!(!res.headers.contains_key("x-evil"));

        let mut app = DjongApp::new("Panic Test");
        app.get("/panic", |_| panic!("secret /etc/db.key crash"));
        let crash = app.handle(Request::new("GET", "/panic", ""));
        assert_eq!(crash.status, 500);
        assert!(!crash.body.contains("/etc/db.key"));
        assert!(crash.body.contains("Internal server error"));

        assert_eq!(extract_json_id(r#"{"id": 42}"#).as_deref(), Some("42"));
        assert_eq!(extract_json_id(r#"{"id": "req-1"}"#).as_deref(), Some("\"req-1\""));
        assert!(extract_json_id(r#"{"id": 1,"injected":true}"#).is_some());
        assert_eq!(extract_json_id(r#"{"id": bad_literal}"#), None);
    }
}
