//! Showcase of DjongRS std-only backend batteries and cryptography helpers.

use std::time::Duration;

use djongrs::batteries::{
    parse_env, to_csv, to_ndjson, Cache, Db, DjongDb, EventBus, I18n, JobQueue, Rbac, Record,
};
use djongrs::crypto::{
    base32_encode, hash_password, sign_token, totp_generate, verify_password, verify_token,
};

fn main() {
    // 1. Cache with TTL
    let cache = Cache::new();
    cache.set("session:1", "alice", Some(Duration::from_secs(60)));
    println!("Cache hit: {:?}", cache.get("session:1"));

    // 2. Priority JobQueue with retries and DLQ
    let mut jobs = JobQueue::new();
    jobs.enqueue("email", "welcome@example.com", 5, 2);
    jobs.enqueue("alert", "urgent@example.com", 10, 1);
    let _ = jobs.process_next(|job| {
        println!("Processed priority {} job: {}", job.priority, job.topic);
        Ok(())
    });

    // 3. I18n with fallback
    let mut i18n = I18n::new("en");
    i18n.add_locale("en", [("greet", "Hello, {name}!")]);
    i18n.add_locale("id", [("greet", "Halo, {name}!")]);
    println!("I18n (id): {}", i18n.t("id", "greet", &[("name", "DjongRS")]));

    // 4. Wildcard EventBus
    let mut bus = EventBus::new();
    bus.on("order.*", |evt, payload| {
        println!("Event {} -> {}", evt, payload);
    });
    bus.emit("order.paid", r#"{"id":99}"#);

    // 5. RBAC
    let mut rbac = Rbac::new();
    rbac.allow("admin", "*");
    rbac.assign_role("alice", "admin");
    println!("RBAC alice can deploy: {}", rbac.can("alice", "deploy"));

    // 6. DjongDb + Formula-safe CSV & NDJSON export
    let db = DjongDb::new();
    let mut rec = Record::new();
    rec.insert("name".into(), "=CMD()".into());
    rec.insert("city".into(), "Surabaya".into());
    db.insert("users", "u1", rec).unwrap();
    let rows = db.list("users").unwrap();
    println!("CSV:\n{}", to_csv(&["id", "name", "city"], &rows));
    println!("NDJSON:\n{}", to_ndjson(&rows));

    // 7. Env parser
    let env_map = parse_env("PORT=3000\nAPP_ENV=\"production\"\n");
    println!("Parsed env PORT={:?}", env_map.get("PORT"));

    // 8. Crypto: password hash, signed token, TOTP
    let hash = hash_password("s3cr3t!", 100);
    println!("Password verified: {}", verify_password("s3cr3t!", &hash));

    let token = sign_token("uid=42", b"signing-key", 300);
    println!("Token verified: {:?}", verify_token(&token, b"signing-key"));

    let totp_secret = base32_encode(b"12345678901234567890");
    println!("TOTP code at t=59: {:?}", totp_generate(&totp_secret, 59, 30, 6));
}
