//! Built-in backend batteries for DjongRS using only the Rust standard library.
//!
//! Includes:
//! - [`Cache`] with TTL expiration
//! - [`JobQueue`] with priority ordering, retries, and a dead-letter queue (DLQ)
//! - [`I18n`] translation catalog with parameter interpolation and fallback
//! - [`EventBus`] pub/sub with wildcard matching
//! - [`Rbac`] role-based access control
//! - [`Db`] pluggable storage trait and [`DjongDb`] in-memory database
//! - [`parse_env`] and [`load_env_file`] for `.env` configuration loading
//! - [`to_csv`] formula-injection-safe CSV exporter and [`to_ndjson`] NDJSON exporter
//! - [`AiClient`] zero-SDK OpenAI-compatible request builder with SSRF protection
//! - [`LiveHub`] thread-safe Server-Sent Events (SSE) publish/subscribe hub
//! - [`Telemetry`] thread-safe request/error/latency metrics with Prometheus export
//! - [`CircuitBreaker`] fault-isolation state machine (`Closed`, `Open`, `HalfOpen`)

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::security::is_safe_external_url;

// ---------------------------------------------------------------------------
// Cache with TTL
// ---------------------------------------------------------------------------

/// Internal cache entry storing a string value and optional expiration timestamp.
struct CacheEntry {
    value: String,
    expires_at: Option<Instant>,
}

/// Thread-safe in-memory key-value cache with optional per-entry TTL.
#[derive(Default)]
pub struct Cache {
    entries: Mutex<HashMap<String, CacheEntry>>,
}

impl Cache {
    /// Creates an empty cache.
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
        }
    }

    /// Inserts or updates `key` with an optional time-to-live duration.
    pub fn set(&self, key: impl Into<String>, value: impl Into<String>, ttl: Option<Duration>) {
        let expires_at = ttl.map(|d| Instant::now() + d);
        if let Ok(mut map) = self.entries.lock() {
            map.insert(
                key.into(),
                CacheEntry {
                    value: value.into(),
                    expires_at,
                },
            );
        }
    }

    /// Retrieves `key` if present and not expired. Expired entries are lazily removed.
    pub fn get(&self, key: &str) -> Option<String> {
        let mut map = self.entries.lock().ok()?;
        let now = Instant::now();
        if let Some(entry) = map.get(key) {
            if let Some(exp) = entry.expires_at {
                if now >= exp {
                    map.remove(key);
                    return None;
                }
            }
            return Some(entry.value.clone());
        }
        None
    }

    /// Removes `key` from the cache and returns `true` if it existed.
    pub fn delete(&self, key: &str) -> bool {
        self.entries
            .lock()
            .ok()
            .and_then(|mut map| map.remove(key))
            .is_some()
    }

    /// Removes all expired entries and returns the number of entries pruned.
    pub fn prune(&self) -> usize {
        let mut map = match self.entries.lock() {
            Ok(m) => m,
            Err(_) => return 0,
        };
        let now = Instant::now();
        let before = map.len();
        map.retain(|_, entry| entry.expires_at.map(|exp| now < exp).unwrap_or(true));
        before.saturating_sub(map.len())
    }

    /// Clears all entries from the cache.
    pub fn clear(&self) {
        if let Ok(mut map) = self.entries.lock() {
            map.clear();
        }
    }

    /// Returns the number of currently stored (non-pruned) entries.
    pub fn len(&self) -> usize {
        self.entries.lock().map(|m| m.len()).unwrap_or(0)
    }

    /// Returns `true` if the cache contains no entries.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

// ---------------------------------------------------------------------------
// Jobs with priority, retry, and Dead Letter Queue (DLQ)
// ---------------------------------------------------------------------------

/// A background job queued in [`JobQueue`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub id: u64,
    pub topic: String,
    pub payload: String,
    pub priority: i32,
    pub attempts: u32,
    pub max_attempts: u32,
    pub last_error: Option<String>,
}

/// In-memory job queue supporting priority ordering, automatic retries, and a dead-letter queue.
#[derive(Default)]
pub struct JobQueue {
    next_id: u64,
    pending: Vec<Job>,
    dlq: Vec<Job>,
}

impl JobQueue {
    /// Creates an empty job queue.
    pub fn new() -> Self {
        Self {
            next_id: 1,
            pending: Vec::new(),
            dlq: Vec::new(),
        }
    }

    /// Enqueues a job. Higher `priority` values are processed first; ties preserve FIFO order.
    pub fn enqueue(
        &mut self,
        topic: impl Into<String>,
        payload: impl Into<String>,
        priority: i32,
        max_attempts: u32,
    ) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.pending.push(Job {
            id,
            topic: topic.into(),
            payload: payload.into(),
            priority,
            attempts: 0,
            max_attempts: max_attempts.max(1),
            last_error: None,
        });
        id
    }

    /// Processes the highest-priority pending job using `worker`.
    ///
    /// On failure, the job is re-queued until `attempts >= max_attempts`, after which
    /// it is moved into the dead-letter queue. Returns `None` if no jobs are pending.
    pub fn process_next<F>(&mut self, mut worker: F) -> Option<Result<u64, (u64, String)>>
    where
        F: FnMut(&Job) -> Result<(), String>,
    {
        if self.pending.is_empty() {
            return None;
        }
        // Pick the job with the highest priority, breaking ties by lowest id (FIFO).
        let mut best_idx = 0usize;
        for i in 1..self.pending.len() {
            let a = &self.pending[i];
            let b = &self.pending[best_idx];
            if a.priority > b.priority || (a.priority == b.priority && a.id < b.id) {
                best_idx = i;
            }
        }
        let mut job = self.pending.remove(best_idx);
        job.attempts += 1;
        match worker(&job) {
            Ok(()) => Some(Ok(job.id)),
            Err(err) => {
                let id = job.id;
                job.last_error = Some(err.clone());
                if job.attempts >= job.max_attempts {
                    self.dlq.push(job);
                } else {
                    self.pending.push(job);
                }
                Some(Err((id, err)))
            }
        }
    }

    /// Returns the number of pending jobs.
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    /// Returns a slice of jobs that exhausted their retry budget.
    pub fn dead_letters(&self) -> &[Job] {
        &self.dlq
    }
}

// ---------------------------------------------------------------------------
// I18n
// ---------------------------------------------------------------------------

/// Lightweight internationalization catalog with locale fallback and `{param}` interpolation.
#[derive(Debug, Clone)]
pub struct I18n {
    default_locale: String,
    catalogs: HashMap<String, HashMap<String, String>>,
}

impl Default for I18n {
    /// Returns an [`I18n`] catalog with `"en"` as the default fallback locale.
    fn default() -> Self {
        Self::new("en")
    }
}

impl I18n {
    /// Creates an [`I18n`] instance with the given default fallback locale.
    pub fn new(default_locale: impl Into<String>) -> Self {
        Self {
            default_locale: default_locale.into(),
            catalogs: HashMap::new(),
        }
    }

    /// Changes the default fallback locale.
    pub fn set_default(&mut self, locale: impl Into<String>) {
        self.default_locale = locale.into();
    }

    /// Registers or merges key-value translations for `locale`.
    pub fn add_locale<I, K, V>(&mut self, locale: impl Into<String>, entries: I)
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        let map = self.catalogs.entry(locale.into()).or_default();
        for (k, v) in entries {
            map.insert(k.into(), v.into());
        }
    }

    /// Translates `key` for `locale`, falling back to `default_locale` and then `key` itself.
    /// Replaces `{name}` placeholders using `params`.
    pub fn t(&self, locale: &str, key: &str, params: &[(&str, &str)]) -> String {
        let template = self
            .catalogs
            .get(locale)
            .and_then(|m| m.get(key))
            .or_else(|| self.catalogs.get(&self.default_locale).and_then(|m| m.get(key)))
            .map(String::as_str)
            .unwrap_or(key);
        let mut rendered = template.to_string();
        for (k, v) in params {
            let placeholder = format!("{{{}}}", k);
            rendered = rendered.replace(&placeholder, v);
        }
        rendered
    }
}

// ---------------------------------------------------------------------------
// Events with wildcard matching
// ---------------------------------------------------------------------------

/// Listener callback type invoked by [`EventBus`].
pub type EventListener = Arc<dyn Fn(&str, &str) + Send + Sync>;

/// Internal event subscription storing its unique identifier, pattern, and callback.
struct Subscription {
    id: u64,
    pattern: String,
    listener: EventListener,
}

/// Publish/subscribe event bus supporting `*` and dot-segment wildcards (e.g. `order.*`, `*.created`).
#[derive(Default)]
pub struct EventBus {
    next_id: u64,
    subs: Vec<Subscription>,
}

impl EventBus {
    /// Creates an empty event bus.
    pub fn new() -> Self {
        Self {
            next_id: 1,
            subs: Vec::new(),
        }
    }

    /// Subscribes `listener` to events matching `pattern` and returns a subscription ID.
    pub fn on<F>(&mut self, pattern: impl Into<String>, listener: F) -> u64
    where
        F: Fn(&str, &str) + Send + Sync + 'static,
    {
        let id = self.next_id;
        self.next_id += 1;
        self.subs.push(Subscription {
            id,
            pattern: pattern.into(),
            listener: Arc::new(listener),
        });
        id
    }

    /// Removes a subscription by ID. Returns `true` if a listener was removed.
    pub fn off(&mut self, id: u64) -> bool {
        let before = self.subs.len();
        self.subs.retain(|s| s.id != id);
        self.subs.len() < before
    }

    /// Emits `event` with `payload` to all matching listeners and returns how many were invoked.
    pub fn emit(&self, event: &str, payload: &str) -> usize {
        let mut count = 0;
        for sub in &self.subs {
            if event_matches(&sub.pattern, event) {
                (sub.listener)(event, payload);
                count += 1;
            }
        }
        count
    }
}

/// Matches an event name against a wildcard pattern (`*`, `prefix.*`, `*.suffix`, or exact).
pub fn event_matches(pattern: &str, event: &str) -> bool {
    if pattern == "*" || pattern == event {
        return true;
    }
    let pat_parts: Vec<&str> = pattern.split('.').collect();
    let evt_parts: Vec<&str> = event.split('.').collect();
    if pat_parts.len() != evt_parts.len() {
        // Support trailing wildcard matching one or more segments: e.g. "app.*" matches "app.a.b"
        if let Some(prefix) = pattern.strip_suffix(".*") {
            return event == prefix || event.starts_with(&format!("{}.", prefix));
        }
        return false;
    }
    pat_parts
        .iter()
        .zip(evt_parts.iter())
        .all(|(p, e)| *p == "*" || p == e)
}

// ---------------------------------------------------------------------------
// RBAC
// ---------------------------------------------------------------------------

/// Role-Based Access Control (RBAC) policy engine supporting wildcard `*` permissions.
#[derive(Debug, Default, Clone)]
pub struct Rbac {
    role_perms: HashMap<String, HashSet<String>>,
    user_roles: HashMap<String, HashSet<String>>,
}

impl Rbac {
    /// Creates an empty RBAC registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Grants `permission` (or `"*"` for all permissions) to `role`.
    pub fn allow(&mut self, role: impl Into<String>, permission: impl Into<String>) {
        self.role_perms
            .entry(role.into())
            .or_default()
            .insert(permission.into());
    }

    /// Assigns `role` to `user`.
    pub fn assign_role(&mut self, user: impl Into<String>, role: impl Into<String>) {
        self.user_roles
            .entry(user.into())
            .or_default()
            .insert(role.into());
    }

    /// Revokes `role` from `user`.
    pub fn revoke_role(&mut self, user: &str, role: &str) {
        if let Some(roles) = self.user_roles.get_mut(user) {
            roles.remove(role);
        }
    }

    /// Returns `true` if any of `user`'s roles grants `permission` or `"*"`.
    pub fn can(&self, user: &str, permission: &str) -> bool {
        let roles = match self.user_roles.get(user) {
            Some(r) => r,
            None => return false,
        };
        for role in roles {
            if let Some(perms) = self.role_perms.get(role) {
                if perms.contains("*") || perms.contains(permission) {
                    return true;
                }
            }
        }
        false
    }
}

// ---------------------------------------------------------------------------
// Pluggable Db trait + DjongDb in-memory store
// ---------------------------------------------------------------------------

/// A flat key-value record stored in a collection.
pub type Record = BTreeMap<String, String>;

/// Pluggable storage backend trait for DjongRS applications.
pub trait Db: Send + Sync {
    /// Inserts or replaces a record with `id` in `collection`.
    fn insert(&self, collection: &str, id: &str, record: Record) -> Result<(), String>;
    /// Retrieves a record by `id` from `collection`.
    fn get(&self, collection: &str, id: &str) -> Result<Option<Record>, String>;
    /// Lists all records in `collection`.
    fn list(&self, collection: &str) -> Result<Vec<Record>, String>;
    /// Updates fields of an existing record in `collection`. Returns `true` if found.
    fn update(&self, collection: &str, id: &str, patch: Record) -> Result<bool, String>;
    /// Deletes a record by `id` from `collection`. Returns `true` if it existed.
    fn delete(&self, collection: &str, id: &str) -> Result<bool, String>;
}

/// Thread-safe, zero-dependency in-memory implementation of [`Db`].
#[derive(Default)]
pub struct DjongDb {
    collections: Mutex<HashMap<String, BTreeMap<String, Record>>>,
}

impl DjongDb {
    /// Creates an empty in-memory [`DjongDb`] store.
    pub fn new() -> Self {
        Self::default()
    }
}

impl Db for DjongDb {
    /// Inserts or replaces a record under `collection` and `id`, ensuring the `"id"` field is populated.
    fn insert(&self, collection: &str, id: &str, mut record: Record) -> Result<(), String> {
        let mut store = self.collections.lock().map_err(|e| e.to_string())?;
        record.entry("id".to_string()).or_insert_with(|| id.to_string());
        store
            .entry(collection.to_string())
            .or_default()
            .insert(id.to_string(), record);
        Ok(())
    }

    /// Retrieves a cloned record by `collection` and `id`, or `None` if absent.
    fn get(&self, collection: &str, id: &str) -> Result<Option<Record>, String> {
        let store = self.collections.lock().map_err(|e| e.to_string())?;
        Ok(store.get(collection).and_then(|c| c.get(id)).cloned())
    }

    /// Returns all records stored in `collection`.
    fn list(&self, collection: &str) -> Result<Vec<Record>, String> {
        let store = self.collections.lock().map_err(|e| e.to_string())?;
        Ok(store
            .get(collection)
            .map(|c| c.values().cloned().collect())
            .unwrap_or_default())
    }

    /// Merges `patch` fields into an existing record, returning `true` if the record existed.
    fn update(&self, collection: &str, id: &str, patch: Record) -> Result<bool, String> {
        let mut store = self.collections.lock().map_err(|e| e.to_string())?;
        let col = match store.get_mut(collection) {
            Some(c) => c,
            None => return Ok(false),
        };
        let existing = match col.get_mut(id) {
            Some(r) => r,
            None => return Ok(false),
        };
        for (k, v) in patch {
            existing.insert(k, v);
        }
        Ok(true)
    }

    /// Deletes the record identified by `collection` and `id`, returning `true` if removed.
    fn delete(&self, collection: &str, id: &str) -> Result<bool, String> {
        let mut store = self.collections.lock().map_err(|e| e.to_string())?;
        Ok(store
            .get_mut(collection)
            .and_then(|c| c.remove(id))
            .is_some())
    }
}

// ---------------------------------------------------------------------------
// Env loader
// ---------------------------------------------------------------------------

/// Parses `.env`-formatted text into key-value pairs.
///
/// Ignores blank lines, `#` comments, optional `export ` prefixes, and strips matching quotes.
pub fn parse_env(content: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let stripped = line.strip_prefix("export ").unwrap_or(line).trim();
        if let Some((k, v)) = stripped.split_once('=') {
            let key = k.trim();
            if key.is_empty() {
                continue;
            }
            let mut val = v.trim().to_string();
            if (val.starts_with('"') && val.ends_with('"') && val.len() >= 2)
                || (val.starts_with('\'') && val.ends_with('\'') && val.len() >= 2)
            {
                val = val[1..val.len() - 1].to_string();
            }
            out.insert(key.to_string(), val);
        }
    }
    out
}

/// Loads a `.env` file from disk into a `HashMap`. Returns an empty map if the file cannot be read.
pub fn load_env_file(path: impl AsRef<Path>) -> HashMap<String, String> {
    match fs::read_to_string(path) {
        Ok(text) => parse_env(&text),
        Err(_) => HashMap::new(),
    }
}

/// Looks up `key` in `env_map`, falling back to process environment variables, then `default`.
pub fn env_get_or(env_map: &HashMap<String, String>, key: &str, default: &str) -> String {
    if let Some(v) = env_map.get(key) {
        return v.clone();
    }
    if let Ok(v) = std::env::var(key) {
        return v;
    }
    default.to_string()
}

// ---------------------------------------------------------------------------
// Formula-safe CSV and NDJSON export
// ---------------------------------------------------------------------------

/// Escapes a single CSV cell per RFC 4180 and neutralizes spreadsheet formula injection
/// (`=`, `+`, `-`, `@`, `\t`, `\r`) by prefixing a single quote `'`.
pub fn escape_csv_cell(raw: &str) -> String {
    let neutralized = if raw.starts_with('=')
        || raw.starts_with('+')
        || raw.starts_with('-')
        || raw.starts_with('@')
        || raw.starts_with('\t')
        || raw.starts_with('\r')
    {
        format!("'{}", raw)
    } else {
        raw.to_string()
    };
    if neutralized.contains(',')
        || neutralized.contains('"')
        || neutralized.contains('\n')
        || neutralized.contains('\r')
    {
        format!("\"{}\"", neutralized.replace('"', "\"\""))
    } else {
        neutralized
    }
}

/// Exports `rows` with the specified `columns` into formula-safe RFC 4180 CSV.
pub fn to_csv(columns: &[&str], rows: &[Record]) -> String {
    let mut out = String::new();
    let header: Vec<String> = columns.iter().map(|c| escape_csv_cell(c)).collect();
    out.push_str(&header.join(","));
    out.push('\n');
    for row in rows {
        let cells: Vec<String> = columns
            .iter()
            .map(|col| {
                let val = row.get(*col).map(String::as_str).unwrap_or("");
                escape_csv_cell(val)
            })
            .collect();
        out.push_str(&cells.join(","));
        out.push('\n');
    }
    out
}

/// Escapes a string for safe embedding inside a JSON double-quoted literal.
pub fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Exports `rows` as Newline-Delimited JSON (NDJSON), one compact JSON object per line.
pub fn to_ndjson(rows: &[Record]) -> String {
    let mut out = String::new();
    for row in rows {
        out.push('{');
        for (idx, (k, v)) in row.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push('"');
            out.push_str(&json_escape(k));
            out.push_str("\":\"");
            out.push_str(&json_escape(v));
            out.push('"');
        }
        out.push_str("}\n");
    }
    out
}

// ---------------------------------------------------------------------------
// AI Client (Zero-SDK OpenAI-compatible request builder)
// ---------------------------------------------------------------------------

/// A single chat message sent to an OpenAI-compatible chat completions endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiMessage {
    pub role: String,
    pub content: String,
}

impl AiMessage {
    /// Creates a new [`AiMessage`] with the given `role` and `content`.
    pub fn new(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
        }
    }

    /// Creates a `"system"` role message.
    pub fn system(content: impl Into<String>) -> Self {
        Self::new("system", content)
    }

    /// Creates a `"user"` role message.
    pub fn user(content: impl Into<String>) -> Self {
        Self::new("user", content)
    }

    /// Creates an `"assistant"` role message.
    pub fn assistant(content: impl Into<String>) -> Self {
        Self::new("assistant", content)
    }
}

/// Prepared HTTP request produced by [`AiClient::build_chat_request`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiRequest {
    pub url: String,
    pub method: String,
    pub headers: BTreeMap<String, String>,
    pub body: String,
}

/// Zero-SDK OpenAI-compatible AI client with built-in SSRF protection and injectable transport.
#[derive(Debug, Clone)]
pub struct AiClient {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub allow_private_urls: bool,
}

impl AiClient {
    /// Creates a new [`AiClient`] targeting `base_url` with `api_key` and `model`.
    ///
    /// By default, `allow_private_urls` is `false` and private/loopback URLs are blocked.
    pub fn new(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
    ) -> Self {
        Self {
            base_url: base_url.into(),
            api_key: api_key.into(),
            model: model.into(),
            allow_private_urls: false,
        }
    }

    /// Configures whether private/loopback endpoints (such as local Ollama) are permitted.
    pub fn with_allow_private_urls(mut self, allow: bool) -> Self {
        self.allow_private_urls = allow;
        self
    }

    /// Builds an OpenAI-compatible `POST /chat/completions` [`AiRequest`].
    ///
    /// Enforces [`crate::security::is_safe_external_url`] unless `self.allow_private_urls` is `true`.
    pub fn build_chat_request(&self, messages: &[AiMessage]) -> Result<AiRequest, String> {
        let trimmed = self.base_url.trim().trim_end_matches('/');
        let url = format!("{}/chat/completions", trimmed);
        if !self.allow_private_urls && !is_safe_external_url(&url) {
            return Err(format!("Blocked unsafe AI endpoint URL: {}", url));
        }

        let mut headers = BTreeMap::new();
        headers.insert("content-type".to_string(), "application/json".to_string());
        if !self.api_key.is_empty() {
            headers.insert(
                "authorization".to_string(),
                format!("Bearer {}", self.api_key),
            );
        }

        let mut msg_json = Vec::with_capacity(messages.len());
        for m in messages {
            msg_json.push(format!(
                r#"{{"role":"{}","content":"{}"}}"#,
                json_escape(&m.role),
                json_escape(&m.content)
            ));
        }
        let body = format!(
            r#"{{"model":"{}","messages":[{}]}}"#,
            json_escape(&self.model),
            msg_json.join(",")
        );

        Ok(AiRequest {
            url,
            method: "POST".to_string(),
            headers,
            body,
        })
    }

    /// Builds the chat request and executes it through an injectable `transport` closure.
    pub fn chat_with_transport<F>(
        &self,
        messages: &[AiMessage],
        transport: F,
    ) -> Result<String, String>
    where
        F: FnOnce(&AiRequest) -> Result<String, String>,
    {
        let req = self.build_chat_request(messages)?;
        transport(&req)
    }
}

// ---------------------------------------------------------------------------
// SSE Realtime Hub (LiveHub)
// ---------------------------------------------------------------------------

/// A single event broadcast through [`LiveHub`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveEvent {
    pub id: u64,
    pub event: String,
    pub data: String,
}

/// Thread-safe Server-Sent Events (SSE) publish/subscribe hub.
pub struct LiveHub {
    next_sub_id: AtomicU64,
    next_event_id: AtomicU64,
    subscribers: Mutex<HashMap<u64, Sender<LiveEvent>>>,
    history: Mutex<Vec<LiveEvent>>,
    max_history: usize,
}

impl Default for LiveHub {
    /// Returns a default [`LiveHub`] instance.
    fn default() -> Self {
        Self::new()
    }
}

impl LiveHub {
    /// Creates an empty [`LiveHub`] retaining up to 100 recent events.
    pub fn new() -> Self {
        Self {
            next_sub_id: AtomicU64::new(1),
            next_event_id: AtomicU64::new(1),
            subscribers: Mutex::new(HashMap::new()),
            history: Mutex::new(Vec::new()),
            max_history: 100,
        }
    }

    /// Registers a new subscriber and returns `(subscriber_id, receiver)`.
    pub fn subscribe(&self) -> (u64, Receiver<LiveEvent>) {
        let id = self.next_sub_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        if let Ok(mut subs) = self.subscribers.lock() {
            subs.insert(id, tx);
        }
        (id, rx)
    }

    /// Removes a subscriber by ID. Returns `true` if the subscriber existed.
    pub fn unsubscribe(&self, subscriber_id: u64) -> bool {
        self.subscribers
            .lock()
            .ok()
            .and_then(|mut subs| subs.remove(&subscriber_id))
            .is_some()
    }

    /// Publishes an event to all active subscribers and returns the number of deliveries.
    ///
    /// Disconnected subscribers are pruned automatically.
    pub fn publish(&self, event: impl Into<String>, data: impl Into<String>) -> usize {
        let evt = LiveEvent {
            id: self.next_event_id.fetch_add(1, Ordering::Relaxed),
            event: event.into(),
            data: data.into(),
        };

        if let Ok(mut hist) = self.history.lock() {
            hist.push(evt.clone());
            if hist.len() > self.max_history {
                let overflow = hist.len() - self.max_history;
                hist.drain(0..overflow);
            }
        }

        let mut delivered = 0usize;
        if let Ok(mut subs) = self.subscribers.lock() {
            subs.retain(|_, tx| {
                if tx.send(evt.clone()).is_ok() {
                    delivered += 1;
                    true
                } else {
                    false
                }
            });
        }
        delivered
    }

    /// Returns a snapshot of recently published events.
    pub fn recent_events(&self) -> Vec<LiveEvent> {
        self.history
            .lock()
            .map(|h| h.clone())
            .unwrap_or_default()
    }

    /// Formats an event as a standards-compliant Server-Sent Events (SSE) frame.
    pub fn format_sse(event: &str, data: &str, id: Option<u64>) -> String {
        let mut out = String::new();
        if let Some(eid) = id {
            out.push_str(&format!("id: {}\n", eid));
        }
        if !event.is_empty() {
            out.push_str(&format!("event: {}\n", event));
        }
        if data.is_empty() {
            out.push_str("data: \n");
        } else {
            for line in data.lines() {
                out.push_str(&format!("data: {}\n", line));
            }
        }
        out.push('\n');
        out
    }
}

// ---------------------------------------------------------------------------
// Telemetry & Prometheus Exporter
// ---------------------------------------------------------------------------

/// Thread-safe application telemetry counters with Prometheus exposition rendering.
#[derive(Default)]
pub struct Telemetry {
    requests: AtomicU64,
    errors: AtomicU64,
    duration_ms_sum: AtomicU64,
}

impl Telemetry {
    /// Creates a new [`Telemetry`] collector with zeroed counters.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a completed request with its latency in milliseconds and error flag.
    pub fn record_request(&self, duration_ms: u64, is_error: bool) {
        self.requests.fetch_add(1, Ordering::Relaxed);
        self.duration_ms_sum.fetch_add(duration_ms, Ordering::Relaxed);
        if is_error {
            self.errors.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Returns the total number of recorded requests.
    pub fn requests(&self) -> u64 {
        self.requests.load(Ordering::Relaxed)
    }

    /// Returns the total number of recorded error responses.
    pub fn errors(&self) -> u64 {
        self.errors.load(Ordering::Relaxed)
    }

    /// Returns the cumulative request duration in milliseconds.
    pub fn duration_ms_sum(&self) -> u64 {
        self.duration_ms_sum.load(Ordering::Relaxed)
    }

    /// Renders all telemetry counters in Prometheus text exposition format.
    pub fn render_prometheus(&self) -> String {
        let reqs = self.requests();
        let errs = self.errors();
        let dur = self.duration_ms_sum();
        format!(
            "# HELP djongrs_http_requests_total Total number of HTTP requests handled.\n\
             # TYPE djongrs_http_requests_total counter\n\
             djongrs_http_requests_total {}\n\
             # HELP djongrs_http_errors_total Total number of HTTP error responses.\n\
             # TYPE djongrs_http_errors_total counter\n\
             djongrs_http_errors_total {}\n\
             # HELP djongrs_http_request_duration_ms_sum Cumulative HTTP request duration in milliseconds.\n\
             # TYPE djongrs_http_request_duration_ms_sum counter\n\
             djongrs_http_request_duration_ms_sum {}\n",
            reqs, errs, dur
        )
    }
}

// ---------------------------------------------------------------------------
// Circuit Breaker
// ---------------------------------------------------------------------------

/// Operating state of a [`CircuitBreaker`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitState {
    Closed,
    Open,
    HalfOpen,
}

/// Mutable state guarded by the [`CircuitBreaker`] mutex.
struct CircuitInner {
    state: CircuitState,
    failures: u32,
    opened_at: Option<Instant>,
}

/// Thread-safe circuit breaker for isolating failing upstream calls.
pub struct CircuitBreaker {
    failure_threshold: u32,
    reset_timeout: Duration,
    inner: Mutex<CircuitInner>,
}

impl CircuitBreaker {
    /// Creates a new [`CircuitBreaker`] that opens after `failure_threshold` consecutive
    /// failures and transitions to [`CircuitState::HalfOpen`] after `reset_timeout`.
    pub fn new(failure_threshold: u32, reset_timeout: Duration) -> Self {
        Self {
            failure_threshold: failure_threshold.max(1),
            reset_timeout,
            inner: Mutex::new(CircuitInner {
                state: CircuitState::Closed,
                failures: 0,
                opened_at: None,
            }),
        }
    }

    /// Returns the current [`CircuitState`], accounting for elapsed `reset_timeout`.
    pub fn state(&self) -> CircuitState {
        let guard = match self.inner.lock() {
            Ok(g) => g,
            Err(_) => return CircuitState::Open,
        };
        if guard.state == CircuitState::Open {
            if let Some(opened_at) = guard.opened_at {
                if opened_at.elapsed() >= self.reset_timeout {
                    return CircuitState::HalfOpen;
                }
            }
        }
        guard.state
    }

    /// Resets the circuit breaker back to [`CircuitState::Closed`].
    pub fn reset(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.state = CircuitState::Closed;
            guard.failures = 0;
            guard.opened_at = None;
        }
    }

    /// Executes `f` if the circuit is closed or half-open.
    ///
    /// Rejects immediately with an error when the circuit is open and the reset timeout has not
    /// elapsed. On success, closes the circuit and clears failure counts. On failure, increments
    /// the failure count and opens the circuit once `failure_threshold` is reached.
    pub fn execute<T, E, F>(&self, f: F) -> Result<T, String>
    where
        E: fmt::Display,
        F: FnOnce() -> Result<T, E>,
    {
        {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| "Circuit breaker lock poisoned".to_string())?;
            if guard.state == CircuitState::Open {
                let elapsed = guard
                    .opened_at
                    .map(|t| t.elapsed() >= self.reset_timeout)
                    .unwrap_or(true);
                if elapsed {
                    guard.state = CircuitState::HalfOpen;
                } else {
                    return Err("Circuit breaker is open".to_string());
                }
            }
        }

        match f() {
            Ok(val) => {
                if let Ok(mut guard) = self.inner.lock() {
                    guard.state = CircuitState::Closed;
                    guard.failures = 0;
                    guard.opened_at = None;
                }
                Ok(val)
            }
            Err(err) => {
                if let Ok(mut guard) = self.inner.lock() {
                    guard.failures = guard.failures.saturating_add(1);
                    if guard.state == CircuitState::HalfOpen
                        || guard.failures >= self.failure_threshold
                    {
                        guard.state = CircuitState::Open;
                        guard.opened_at = Some(Instant::now());
                    }
                }
                Err(err.to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn cache_set_get_delete_and_ttl() {
        let cache = Cache::new();
        cache.set("k1", "v1", None);
        assert_eq!(cache.get("k1").as_deref(), Some("v1"));
        assert!(cache.delete("k1"));
        assert!(cache.get("k1").is_none());

        cache.set("ephemeral", "soon", Some(Duration::from_nanos(1)));
        std::thread::sleep(Duration::from_millis(2));
        assert!(cache.get("ephemeral").is_none());
    }

    #[test]
    fn job_queue_priority_retry_and_dlq() {
        let mut q = JobQueue::new();
        let low = q.enqueue("email", "low", 1, 2);
        let high = q.enqueue("email", "high", 10, 2);
        assert_eq!(q.pending_count(), 2);

        // High priority runs first and succeeds.
        let r1 = q.process_next(|job| {
            assert_eq!(job.id, high);
            Ok(())
        });
        assert_eq!(r1, Some(Ok(high)));

        // Low priority fails twice and lands in DLQ.
        let r2 = q.process_next(|job| {
            assert_eq!(job.id, low);
            Err("smtp timeout".into())
        });
        assert!(r2.unwrap().is_err());
        assert_eq!(q.pending_count(), 1);
        assert_eq!(q.dead_letters().len(), 0);

        let r3 = q.process_next(|_| Err("smtp timeout 2".into()));
        assert!(r3.unwrap().is_err());
        assert_eq!(q.pending_count(), 0);
        assert_eq!(q.dead_letters().len(), 1);
        assert_eq!(q.dead_letters()[0].id, low);
    }

    #[test]
    fn i18n_interpolation_and_fallback() {
        let mut i18n = I18n::new("en");
        i18n.add_locale("en", [("welcome", "Hello, {name}!"), ("bye", "Goodbye")]);
        i18n.add_locale("id", [("welcome", "Halo, {name}!")]);

        assert_eq!(i18n.t("id", "welcome", &[("name", "Nusantara")]), "Halo, Nusantara!");
        assert_eq!(i18n.t("id", "bye", &[]), "Goodbye");
        assert_eq!(i18n.t("fr", "missing.key", &[]), "missing.key");
    }

    #[test]
    fn event_bus_wildcards_and_unsubscribe() {
        let mut bus = EventBus::new();
        let hits = Arc::new(AtomicUsize::new(0));
        let h1 = Arc::clone(&hits);
        let sub_id = bus.on("order.*", move |_, _| {
            h1.fetch_add(1, Ordering::SeqCst);
        });
        let h2 = Arc::clone(&hits);
        bus.on("*", move |_, _| {
            h2.fetch_add(1, Ordering::SeqCst);
        });

        assert_eq!(bus.emit("order.created", "{}"), 2);
        assert_eq!(hits.load(Ordering::SeqCst), 2);
        assert!(bus.off(sub_id));
        assert_eq!(bus.emit("order.paid", "{}"), 1);
    }

    #[test]
    fn rbac_permissions_and_wildcards() {
        let mut rbac = Rbac::new();
        rbac.allow("admin", "*");
        rbac.allow("editor", "posts:write");
        rbac.assign_role("alice", "admin");
        rbac.assign_role("bob", "editor");

        assert!(rbac.can("alice", "billing:delete"));
        assert!(rbac.can("bob", "posts:write"));
        assert!(!rbac.can("bob", "billing:delete"));
        rbac.revoke_role("bob", "editor");
        assert!(!rbac.can("bob", "posts:write"));
    }

    #[test]
    fn djong_db_crud_and_exports() {
        let db = DjongDb::new();
        let mut r = Record::new();
        r.insert("name".into(), "=HYPERLINK(\"http://evil\")".into());
        r.insert("city".into(), "Jakarta, ID".into());
        db.insert("users", "1", r).unwrap();

        let fetched = db.get("users", "1").unwrap().unwrap();
        assert_eq!(fetched.get("id").map(String::as_str), Some("1"));

        let mut patch = Record::new();
        patch.insert("role".into(), "admin".into());
        assert!(db.update("users", "1", patch).unwrap());

        let rows = db.list("users").unwrap();
        assert_eq!(rows.len(), 1);

        let csv = to_csv(&["id", "name", "city"], &rows);
        assert!(csv.contains("'=HYPERLINK("));
        assert!(csv.contains("\"Jakarta, ID\""));

        let ndjson = to_ndjson(&rows);
        assert!(ndjson.contains(r#""id":"1""#));
        assert!(ndjson.ends_with('\n'));

        assert!(db.delete("users", "1").unwrap());
        assert!(db.get("users", "1").unwrap().is_none());
    }

    #[test]
    fn env_parser_handles_comments_export_and_quotes() {
        let parsed = parse_env(
            "# comment\nPORT=3000\nexport APP_NAME=\"DjongRS App\"\nEMPTY=\nSINGLE='abc'\n",
        );
        assert_eq!(env_get_or(&parsed, "PORT", "8080"), "3000");
        assert_eq!(env_get_or(&parsed, "APP_NAME", ""), "DjongRS App");
        assert_eq!(env_get_or(&parsed, "SINGLE", ""), "abc");
        assert_eq!(env_get_or(&parsed, "MISSING_KEY_XYZ", "fallback"), "fallback");
    }

    #[test]
    fn ai_client_enforces_ssrf_and_supports_injectable_transport() {
        let msgs = vec![
            AiMessage::system("You are helpful."),
            AiMessage::user("Hello \"DjongRS\""),
        ];

        // Private/loopback URL must be blocked by default.
        let blocked_client = AiClient::new("http://127.0.0.1:11434/v1", "sk-local", "llama3");
        assert!(blocked_client.build_chat_request(&msgs).is_err());

        // Opt-in allow_private_urls permits local endpoints.
        let local_client = blocked_client.with_allow_private_urls(true);
        let local_req = local_client.build_chat_request(&msgs).unwrap();
        assert_eq!(local_req.url, "http://127.0.0.1:11434/v1/chat/completions");

        // Public HTTPS endpoint passes SSRF check and works with injectable transport.
        let public_client = AiClient::new("https://api.openai.com/v1/", "sk-test-123", "gpt-4o-mini");
        let reply = public_client
            .chat_with_transport(&msgs, |req| {
                assert_eq!(req.method, "POST");
                assert_eq!(req.url, "https://api.openai.com/v1/chat/completions");
                assert_eq!(
                    req.headers.get("authorization").map(String::as_str),
                    Some("Bearer sk-test-123")
                );
                assert!(req.body.contains(r#""model":"gpt-4o-mini""#));
                assert!(req.body.contains(r#"Hello \"DjongRS\""#));
                Ok(r#"{"choices":[{"message":{"content":"Hi!"}}]}"#.to_string())
            })
            .unwrap();
        assert!(reply.contains("Hi!"));
    }

    #[test]
    fn live_hub_subscribe_publish_and_format_sse() {
        let hub = LiveHub::new();
        let (sub_id, rx) = hub.subscribe();
        assert_eq!(hub.publish("chat", r#"{"msg":"hello"}"#), 1);

        let evt = rx.try_recv().unwrap();
        assert_eq!(evt.event, "chat");
        assert_eq!(evt.data, r#"{"msg":"hello"}"#);
        assert_eq!(hub.recent_events().len(), 1);

        let sse = LiveHub::format_sse("notice", "line1\nline2", Some(7));
        assert_eq!(sse, "id: 7\nevent: notice\ndata: line1\ndata: line2\n\n");

        assert!(hub.unsubscribe(sub_id));
        assert_eq!(hub.publish("chat", "after"), 0);
    }

    #[test]
    fn telemetry_tracks_counters_and_renders_prometheus() {
        let tel = Telemetry::new();
        tel.record_request(12, false);
        tel.record_request(38, true);

        assert_eq!(tel.requests(), 2);
        assert_eq!(tel.errors(), 1);
        assert_eq!(tel.duration_ms_sum(), 50);

        let prom = tel.render_prometheus();
        assert!(prom.contains("djongrs_http_requests_total 2"));
        assert!(prom.contains("djongrs_http_errors_total 1"));
        assert!(prom.contains("djongrs_http_request_duration_ms_sum 50"));
    }

    #[test]
    fn circuit_breaker_transitions_closed_open_half_open_and_recovers() {
        let cb = CircuitBreaker::new(2, Duration::from_millis(15));
        assert_eq!(cb.state(), CircuitState::Closed);

        let ok: Result<i32, String> = cb.execute(|| Ok::<i32, &str>(42));
        assert_eq!(ok.unwrap(), 42);

        // Two consecutive failures trip the circuit to Open.
        assert!(cb.execute(|| Err::<i32, &str>("err1")).is_err());
        assert_eq!(cb.state(), CircuitState::Closed);
        assert!(cb.execute(|| Err::<i32, &str>("err2")).is_err());
        assert_eq!(cb.state(), CircuitState::Open);

        // Calls while Open are rejected immediately without executing closure.
        let rejected = cb.execute(|| Ok::<i32, &str>(99));
        assert!(rejected.is_err());
        assert!(rejected.unwrap_err().contains("open"));

        // After reset_timeout, circuit becomes HalfOpen and recovers on success.
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(cb.state(), CircuitState::HalfOpen);
        let recovered = cb.execute(|| Ok::<i32, &str>(100));
        assert_eq!(recovered.unwrap(), 100);
        assert_eq!(cb.state(), CircuitState::Closed);
    }
}
