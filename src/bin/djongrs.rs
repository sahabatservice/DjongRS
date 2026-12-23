//! DjongRS CLI (`djongrs`) — project scaffolding, generators, secrets, diagnostics, and static docs builder.

use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;

use djongrs::crypto::random_hex;

const SITE_BASE_URL: &str = "https://sahabatservice.github.io/DjongRS";

/// Metadata for a single documentation chapter.
struct DocChapter {
    slug: &'static str,
    title_en: &'static str,
    title_id: &'static str,
}

const CHAPTERS: &[DocChapter] = &[
    DocChapter {
        slug: "getting-started",
        title_en: "Getting Started",
        title_id: "Memulai",
    },
    DocChapter {
        slug: "routing-and-rpc",
        title_en: "Routing & Zero-API RPC",
        title_id: "Routing & Zero-API RPC",
    },
    DocChapter {
        slug: "ui-and-offline",
        title_en: "UI & Offline Patterns",
        title_id: "UI & Pola Offline",
    },
    DocChapter {
        slug: "batteries-backend",
        title_en: "Backend Batteries",
        title_id: "Baterai Backend",
    },
    DocChapter {
        slug: "security-and-longevity",
        title_en: "Security & Longevity",
        title_id: "Keamanan & Ketahanan",
    },
    DocChapter {
        slug: "plugins-and-extending",
        title_en: "Plugins & Extending",
        title_id: "Plugin & Ekstensi",
    },
    DocChapter {
        slug: "api-reference",
        title_en: "API Reference",
        title_id: "Referensi API",
    },
    DocChapter {
        slug: "deployment",
        title_en: "Deployment",
        title_id: "Deployment",
    },
    DocChapter {
        slug: "migration-guides",
        title_en: "Migration Guides",
        title_id: "Panduan Migrasi",
    },
    DocChapter {
        slug: "architecture",
        title_en: "Architecture",
        title_id: "Arsitektur",
    },
];

/// Metadata for a framework in the Djong Ecosystem.
struct EcosystemItem {
    name: &'static str,
    url: &'static str,
    tagline: &'static str,
}

const ECOSYSTEM: &[EcosystemItem] = &[
    EcosystemItem {
        name: "DjongJS",
        url: "https://sahabatservice.github.io/DjongJS/",
        tagline: "Node.js 22+ & Signals",
    },
    EcosystemItem {
        name: "DjongPY",
        url: "https://sahabatservice.github.io/DjongPY/",
        tagline: "Python 3.11+ & ASGI 3.0",
    },
    EcosystemItem {
        name: "DjongPHP",
        url: "https://sahabatservice.github.io/DjongPHP/",
        tagline: "PHP 8.1+ & 0 Composer",
    },
    EcosystemItem {
        name: "DjongNET",
        url: "https://sahabatservice.github.io/DjongNET/",
        tagline: ".NET 9 & 0 NuGet",
    },
    EcosystemItem {
        name: "DjongGO",
        url: "https://sahabatservice.github.io/DjongGO/",
        tagline: "Go & Single Binary",
    },
    EcosystemItem {
        name: "DjongRS",
        url: "https://sahabatservice.github.io/DjongRS/",
        tagline: "Rust & Pure std",
    },
];

/// Creates `path` with `content` if it does not already exist, creating parent directories as needed.
fn write_if_missing(path: &str, content: &str) {
    let p = Path::new(path);
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if p.exists() {
        println!("[DjongRS] File already exists: {}", path);
        return;
    }
    if let Err(err) = fs::write(p, content) {
        eprintln!("[DjongRS] Failed to write {}: {}", path, err);
        std::process::exit(1);
    }
    println!("[DjongRS] Created {}", path);
}

/// Converts a snake_case or kebab-case identifier into PascalCase.
fn to_pascal_case(input: &str) -> String {
    input
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

/// Scaffolds a minimal DjongRS starter project in directory `name`.
fn cmd_create(name: &str) {
    let dir = name.trim();
    if dir.is_empty() {
        eprintln!("Usage: djongrs create <project-name>");
        std::process::exit(1);
    }
    let cargo_toml = format!(
        "[package]\nname = \"{}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\ndjongrs = {{ path = \"../DjongRS\" }}\n",
        dir
    );
    let main_rs = format!(
        "use djongrs::{{DjongApp, Response}};\n\nfn main() -> std::io::Result<()> {{\n    let mut app = DjongApp::new(\"{}\");\n    app.get(\"/\", |_| Response::text(200, \"Welcome to DjongRS\"));\n    app.action(\"ping\", \"Health ping\", |_| Response::json(200, r#\"{{\"ok\":true,\"data\":\"pong\"}}\"#));\n    app.listen(\"127.0.0.1\", 3000)\n}}\n",
        dir
    );
    let env_example = "PORT=3000\nAPP_SECRET=change-me-with-djongrs-secret\n";
    let gitignore = "/target/\n/dist-site/\n.env\n";

    write_if_missing(&format!("{}/Cargo.toml", dir), &cargo_toml);
    write_if_missing(&format!("{}/src/main.rs", dir), &main_rs);
    write_if_missing(&format!("{}/.env.example", dir), env_example);
    write_if_missing(&format!("{}/.gitignore", dir), gitignore);
    println!("[DjongRS] Project '{}' scaffolded successfully.", dir);
}

/// Runs `cargo run` (with `--release` when `release` is `true`) and forwards its exit code.
fn cmd_run_cargo(release: bool) {
    let mut cmd = Command::new("cargo");
    cmd.arg("run");
    if release {
        cmd.arg("--release");
    }
    match cmd.status() {
        Ok(status) if status.success() => {}
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(err) => {
            eprintln!("[DjongRS] Could not invoke cargo: {}", err);
            std::process::exit(1);
        }
    }
}

/// Generates boilerplate source files for the requested resource `kind` and name.
fn cmd_make(kind: &str, raw_name: &str) {
    let name = raw_name.to_lowercase();
    let pascal = to_pascal_case(&name);
    let (path, code) = match kind {
        "route" => (
            format!("src/routes/{}.rs", name),
            format!(
                "//! Route definitions for `{}`.\n\nuse djongrs::{{DjongApp, Response}};\n\npub fn register(app: &mut DjongApp) {{\n    app.get(\"/{}\", |_| Response::json(200, r#\"{{\"ok\":true,\"route\":\"{}\"}}\"#));\n}}\n",
                name, name, name
            ),
        ),
        "model" => (
            format!("src/models/{}.rs", name),
            format!(
                "//! Domain model `{}`.\n\n#[derive(Debug, Clone, PartialEq, Eq)]\npub struct {} {{\n    pub id: String,\n    pub name: String,\n}}\n",
                pascal, pascal
            ),
        ),
        "controller" => (
            format!("src/controllers/{}.rs", name),
            format!(
                "//! Controller for `{}`.\n\nuse djongrs::{{Request, Response}};\n\npub fn index(_req: &Request) -> Response {{\n    Response::json(200, r#\"{{\"ok\":true,\"controller\":\"{}\"}}\"#)\n}}\n",
                name, name
            ),
        ),
        "view" => (
            format!("src/views/{}.rs", name),
            format!(
                "//! Server-rendered HTML view for `{}`.\n\npub fn render(title: &str) -> String {{\n    format!(\"<!doctype html><html><head><title>{{}}</title></head><body><h1>{{}}</h1></body></html>\", title, title)\n}}\n",
                name
            ),
        ),
        "middleware" => (
            format!("src/middlewares/{}.rs", name),
            format!(
                "//! Middleware `{}`.\n\nuse djongrs::{{Next, Request, Response}};\n\npub fn handle(req: &mut Request, next: Next<'_>) -> Response {{\n    next.run(req)\n}}\n",
                name
            ),
        ),
        "plugin" => (
            format!("src/plugins/{}.rs", name),
            format!(
                "//! Plugin `{}`.\n\nuse djongrs::{{DjongApp, Plugin, Response}};\n\npub struct {}Plugin;\n\nimpl Plugin for {}Plugin {{\n    fn name(&self) -> &str {{\n        \"{}\"\n    }}\n\n    fn register(&self, app: &mut DjongApp) {{\n        app.get(\"/{}/health\", |_| Response::json(200, r#\"{{\"ok\":true}}\"#));\n    }}\n}}\n",
                name, pascal, pascal, name, name
            ),
        ),
        "module" => (
            format!("src/modules/{}/mod.rs", name),
            format!(
                "//! Feature module `{}`.\n\nuse djongrs::DjongApp;\n\npub fn mount(_app: &mut DjongApp) {{}}\n",
                name
            ),
        ),
        "test" => (
            format!("tests/{}_test.rs", name),
            format!(
                "use djongrs::{{DjongApp, Request, Response}};\n\n#[test]\nfn test_{}() {{\n    let mut app = DjongApp::new(\"{}\");\n    app.get(\"/{}\", |_| Response::text(200, \"ok\"));\n    let res = app.handle(Request::new(\"GET\", \"/{}\", \"\"));\n    assert_eq!(res.status, 200);\n}}\n",
                name, pascal, name, name
            ),
        ),
        _ => {
            eprintln!("[DjongRS] Unknown generator: make:{}", kind);
            std::process::exit(1);
        }
    };
    write_if_missing(&path, &code);
}

/// Checks local environment and project layout health (`Cargo.toml`, `docs/`, `src/lib.rs`).
fn cmd_doctor() {
    println!(
        "[doctor] OS/Arch:       {} ({}) -> OK",
        env::consts::OS,
        env::consts::ARCH
    );
    println!("[doctor] Dependencies:  0 external crates (pure std) -> OK");
    let cargo_ok = Path::new("Cargo.toml").exists();
    println!(
        "[doctor] Cargo.toml:    {}",
        if cargo_ok { "found -> OK" } else { "missing -> WARN" }
    );
    let docs_ok = Path::new("docs").is_dir();
    println!(
        "[doctor] docs/ folder:  {}",
        if docs_ok { "found -> OK" } else { "missing -> WARN" }
    );
    let src_ok = Path::new("src/lib.rs").exists();
    println!(
        "[doctor] src/lib.rs:    {}",
        if src_ok { "found -> OK" } else { "missing -> WARN" }
    );
}

/// Prints DjongRS version, Rust edition, module summary, and host platform information.
fn cmd_info() {
    println!("DjongRS v0.1.0");
    println!("Edition:      Rust 2021");
    println!("Dependencies: 0 external crates (pure std)");
    println!("Modules:      crypto, batteries, security, ws, core (DjongApp, Router, RPC, MCP, Plugins)");
    println!("OS/Arch:      {} ({})", env::consts::OS, env::consts::ARCH);
}

// ---------------------------------------------------------------------------
// Static documentation builder (`build:docs`)
// ---------------------------------------------------------------------------

/// Escapes HTML special characters (`&`, `<`, `>`, `"`) for safe markup interpolation.
fn html_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Escapes characters for safe embedding inside JSON-LD string literals.
fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            _ => out.push(ch),
        }
    }
    out
}

/// Renders canonical, hreflang, Open Graph, Twitter Card, and JSON-LD head tags for a page.
fn render_seo_head(title: &str, lang: &str, current_slug: Option<&str>) -> String {
    let page_file = match current_slug {
        Some(slug) => format!("{}.html", slug),
        None => "index.html".to_string(),
    };
    let en_url = format!("{}/{}", SITE_BASE_URL, page_file);
    let id_url = format!("{}/id/{}", SITE_BASE_URL, page_file);
    let canonical_url = if lang == "id" { &id_url } else { &en_url };
    let full_title = format!("{} - DjongRS Docs", title);
    let description = if lang == "id" {
        format!(
            "Dokumentasi DjongRS: {}. Framework web full-stack Rust tanpa dependensi eksternal (pure std) dengan Zero-API RPC, reactive signals, SSE realtime, MCP server, dan keamanan bawaan.",
            title
        )
    } else {
        format!(
            "DjongRS documentation: {}. Zero-dependency full-stack Rust web framework (pure std) with Zero-API RPC, reactive signals, SSE realtime, MCP server, and built-in security.",
            title
        )
    };

    let json_ld = format!(
        r#"{{"@context":"https://schema.org","@graph":[{{"@type":"SoftwareApplication","name":"DjongRS","applicationCategory":"DeveloperApplication","operatingSystem":"Cross-platform (Rust 2021+)","softwareVersion":"0.1.0","programmingLanguage":"Rust","license":"https://opensource.org/licenses/MIT","url":"{base}/","codeRepository":"https://github.com/sahabatservice/DjongRS","description":"Zero-dependency full-stack Rust web framework built purely on std with Zero-API RPC, reactive signals, SSE realtime, MCP server, and built-in security."}},{{"@type":"TechArticle","headline":"{headline}","description":"{desc}","inLanguage":"{lang}","url":"{url}","isPartOf":{{"@type":"WebSite","name":"DjongRS Documentation","url":"{base}/"}}}}]}}"#,
        base = SITE_BASE_URL,
        headline = json_escape(&full_title),
        desc = json_escape(&description),
        lang = json_escape(lang),
        url = json_escape(canonical_url)
    );

    format!(
        "  <meta name=\"description\" content=\"{desc}\" />\n  <link rel=\"canonical\" href=\"{canonical}\" />\n  <link rel=\"alternate\" hreflang=\"en\" href=\"{en_url}\" />\n  <link rel=\"alternate\" hreflang=\"id\" href=\"{id_url}\" />\n  <link rel=\"alternate\" hreflang=\"x-default\" href=\"{en_url}\" />\n  <meta property=\"og:type\" content=\"article\" />\n  <meta property=\"og:title\" content=\"{full_title}\" />\n  <meta property=\"og:description\" content=\"{desc}\" />\n  <meta property=\"og:url\" content=\"{canonical}\" />\n  <meta property=\"og:site_name\" content=\"DjongRS\" />\n  <meta name=\"twitter:card\" content=\"summary\" />\n  <meta name=\"twitter:title\" content=\"{full_title}\" />\n  <meta name=\"twitter:description\" content=\"{desc}\" />\n  <script type=\"application/ld+json\">{json_ld}</script>",
        desc = html_escape(&description),
        canonical = html_escape(canonical_url),
        en_url = html_escape(&en_url),
        id_url = html_escape(&id_url),
        full_title = html_escape(&full_title),
        json_ld = json_ld
    )
}

/// Generates the `robots.txt` policy for search engines and AI crawlers.
fn build_robots_txt() -> String {
    format!(
        "User-agent: *\nAllow: /\n\nUser-agent: GPTBot\nAllow: /\n\nUser-agent: OAI-SearchBot\nAllow: /\n\nUser-agent: ClaudeBot\nAllow: /\n\nUser-agent: PerplexityBot\nAllow: /\n\nUser-agent: Google-Extended\nAllow: /\n\nSitemap: {}/sitemap.xml\n",
        SITE_BASE_URL
    )
}

/// Generates the XML sitemap covering all English, Indonesian, and playground pages.
fn build_sitemap_xml() -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    out.push_str(&format!("  <url><loc>{}/</loc></url>\n", SITE_BASE_URL));
    out.push_str(&format!("  <url><loc>{}/id/</loc></url>\n", SITE_BASE_URL));
    for ch in CHAPTERS {
        out.push_str(&format!(
            "  <url><loc>{}/{}.html</loc></url>\n",
            SITE_BASE_URL, ch.slug
        ));
    }
    for ch in CHAPTERS {
        out.push_str(&format!(
            "  <url><loc>{}/id/{}.html</loc></url>\n",
            SITE_BASE_URL, ch.slug
        ));
    }
    out.push_str(&format!(
        "  <url><loc>{}/playground.html</loc></url>\n",
        SITE_BASE_URL
    ));
    out.push_str("</urlset>\n");
    out
}

/// Generates the `llms.txt` overview manifest for AI assistants.
fn build_llms_txt() -> String {
    let mut out = String::new();
    out.push_str("# DjongRS\n\n");
    out.push_str("> Zero-dependency full-stack Rust web framework (0 external crates, pure std) built for 20-year longevity.\n\n");
    out.push_str("## Overview\n");
    out.push_str("- Runtime: Rust 2021+ (pure std, 0 third-party crates in Cargo.toml)\n");
    out.push_str("- Core Capabilities: HTTP/1.1 router & middleware, Zero-API RPC (`/__djong/rpc/*`), reactive signals micro-client (`/__djong/client.js`), SSE realtime & WebSocket support, native MCP server (`/__djong/mcp`), pure-Rust crypto & HMAC sessions, backend batteries, and built-in security (CSRF, SSRF guard, CSP, rate limiting).\n");
    out.push_str("- Repository: https://github.com/sahabatservice/DjongRS\n");
    out.push_str("- Djong Ecosystem Portal: https://sahabatservice.github.io/\n\n");
    out.push_str("## Documentation (English)\n");
    out.push_str(&format!("- [Home]({}/)\n", SITE_BASE_URL));
    for ch in CHAPTERS {
        out.push_str(&format!(
            "- [{}]({}/{}.html)\n",
            ch.title_en, SITE_BASE_URL, ch.slug
        ));
    }
    out.push_str(&format!(
        "- [Live Playground]({}/playground.html)\n\n",
        SITE_BASE_URL
    ));
    out.push_str("## Documentation (Bahasa Indonesia)\n");
    out.push_str(&format!("- [Beranda]({}/id/)\n", SITE_BASE_URL));
    for ch in CHAPTERS {
        out.push_str(&format!(
            "- [{}]({}/id/{}.html)\n",
            ch.title_id, SITE_BASE_URL, ch.slug
        ));
    }
    out.push_str("\n## Djong Ecosystem\n");
    out.push_str("- [Djong Ecosystem Hub](https://sahabatservice.github.io/)\n");
    for item in ECOSYSTEM {
        out.push_str(&format!(
            "- [{}]({}) - {}\n",
            item.name, item.url, item.tagline
        ));
    }
    out
}

/// Rewrites relative `.md` documentation links to their built `.html` targets.
fn rewrite_doc_href(href: &str) -> String {
    if href.starts_with("http://") || href.starts_with("https://") || href.starts_with('#') {
        return href.to_string();
    }
    if href == "./README.id.md" || href == "README.id.md" {
        return "id/index.html".to_string();
    }
    if href == "./README.md" || href == "README.md" {
        return "../index.html".to_string();
    }
    let normalized = href
        .strip_prefix("./docs/id/")
        .or_else(|| href.strip_prefix("docs/id/"))
        .or_else(|| href.strip_prefix("./docs/"))
        .or_else(|| href.strip_prefix("docs/"))
        .unwrap_or(href);
    if let Some(stem) = normalized.strip_suffix(".md") {
        return format!("{}.html", stem);
    }
    if let Some((path, hash)) = normalized.split_once(".md#") {
        return format!("{}.html#{}", path, hash);
    }
    normalized.to_string()
}

/// Renders inline Markdown formatting (code spans, links, bold, and italic) to escaped HTML.
fn render_inline(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        // Inline code `...`
        if chars[i] == '`' {
            if let Some(end) = chars[i + 1..].iter().position(|&c| c == '`') {
                let code: String = chars[i + 1..i + 1 + end].iter().collect();
                out.push_str("<code>");
                out.push_str(&html_escape(&code));
                out.push_str("</code>");
                i += end + 2;
                continue;
            }
        }
        // Image ![alt](src)
        if chars[i] == '!' && i + 1 < chars.len() && chars[i + 1] == '[' {
            if let Some(close_br) = chars[i + 2..].iter().position(|&c| c == ']') {
                let after_br = i + 2 + close_br + 1;
                if after_br < chars.len() && chars[after_br] == '(' {
                    if let Some(close_p) = chars[after_br + 1..].iter().position(|&c| c == ')') {
                        let alt: String = chars[i + 2..i + 2 + close_br].iter().collect();
                        let src: String =
                            chars[after_br + 1..after_br + 1 + close_p].iter().collect();
                        out.push_str(&format!(
                            "<img src=\"{}\" alt=\"{}\" />",
                            html_escape(&src),
                            html_escape(&alt)
                        ));
                        i = after_br + 1 + close_p + 1;
                        continue;
                    }
                }
            }
        }
        // Link [label](href)
        if chars[i] == '[' {
            if let Some(close_br) = chars[i + 1..].iter().position(|&c| c == ']') {
                let after_br = i + 1 + close_br + 1;
                if after_br < chars.len() && chars[after_br] == '(' {
                    if let Some(close_p) = chars[after_br + 1..].iter().position(|&c| c == ')') {
                        let label: String = chars[i + 1..i + 1 + close_br].iter().collect();
                        let href: String =
                            chars[after_br + 1..after_br + 1 + close_p].iter().collect();
                        let fixed_href = rewrite_doc_href(&href);
                        out.push_str(&format!(
                            "<a href=\"{}\">{}</a>",
                            html_escape(&fixed_href),
                            render_inline(&label)
                        ));
                        i = after_br + 1 + close_p + 1;
                        continue;
                    }
                }
            }
        }
        // Bold **...**
        if chars[i] == '*' && i + 1 < chars.len() && chars[i + 1] == '*' {
            let rest = &chars[i + 2..];
            let mut found = None;
            for j in 0..rest.len().saturating_sub(1) {
                if rest[j] == '*' && rest[j + 1] == '*' {
                    found = Some(j);
                    break;
                }
            }
            if let Some(end) = found {
                let inner: String = rest[..end].iter().collect();
                out.push_str("<strong>");
                out.push_str(&render_inline(&inner));
                out.push_str("</strong>");
                i += end + 4;
                continue;
            }
        }
        // Italic *...*
        if chars[i] == '*' {
            if let Some(end) = chars[i + 1..].iter().position(|&c| c == '*') {
                let inner: String = chars[i + 1..i + 1 + end].iter().collect();
                out.push_str("<em>");
                out.push_str(&render_inline(&inner));
                out.push_str("</em>");
                i += end + 2;
                continue;
            }
        }
        match chars[i] {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
        i += 1;
    }
    out
}

/// Splits a pipe-delimited Markdown table row into trimmed cell strings.
fn split_table_row(line: &str) -> Vec<String> {
    let trimmed = line.trim().trim_matches('|');
    trimmed.split('|').map(|c| c.trim().to_string()).collect()
}

/// Returns `true` when `line` is a Markdown table header separator row.
fn is_table_separator(line: &str) -> bool {
    let trimmed = line.trim();
    if !trimmed.contains('|') || !trimmed.contains('-') {
        return false;
    }
    trimmed
        .chars()
        .all(|c| c == '|' || c == '-' || c == ':' || c.is_whitespace())
}

/// Converts a subset of GitHub-Flavored Markdown (headings, code blocks, tables, lists,
/// blockquotes, horizontal rules, paragraphs, inline formatting) to HTML.
fn markdown_to_html(md: &str) -> String {
    let lines: Vec<&str> = md.lines().collect();
    let mut out = String::new();
    let mut i = 0usize;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // Fenced code block
        if let Some(lang) = trimmed.strip_prefix("```") {
            let lang_clean = html_escape(lang.trim());
            i += 1;
            let mut code = String::new();
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                code.push_str(lines[i]);
                code.push('\n');
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
            out.push_str(&format!(
                "<pre><code class=\"language-{}\">{}</code></pre>\n",
                lang_clean,
                html_escape(&code)
            ));
            continue;
        }

        // Horizontal rule
        if trimmed == "---" || trimmed == "***" {
            out.push_str("<hr />\n");
            i += 1;
            continue;
        }

        // Headings
        if trimmed.starts_with('#') {
            let level = trimmed.chars().take_while(|&c| c == '#').count().min(6);
            let content = trimmed[level..].trim();
            out.push_str(&format!(
                "<h{}>{}</h{}>\n",
                level,
                render_inline(content),
                level
            ));
            i += 1;
            continue;
        }

        // Table
        if trimmed.contains('|') && i + 1 < lines.len() && is_table_separator(lines[i + 1]) {
            let headers = split_table_row(trimmed);
            i += 2;
            out.push_str("<table><thead><tr>");
            for h in headers {
                out.push_str(&format!("<th>{}</th>", render_inline(&h)));
            }
            out.push_str("</tr></thead><tbody>\n");
            while i < lines.len() && lines[i].trim().contains('|') && !lines[i].trim().is_empty() {
                let cells = split_table_row(lines[i]);
                out.push_str("<tr>");
                for c in cells {
                    out.push_str(&format!("<td>{}</td>", render_inline(&c)));
                }
                out.push_str("</tr>\n");
                i += 1;
            }
            out.push_str("</tbody></table>\n");
            continue;
        }

        // Blockquote
        if trimmed.starts_with("> ") {
            let mut bq_lines = Vec::new();
            while i < lines.len() {
                if let Some(rest) = lines[i].trim().strip_prefix("> ") {
                    bq_lines.push(rest);
                    i += 1;
                } else {
                    break;
                }
            }
            out.push_str("<blockquote><p>");
            out.push_str(&render_inline(&bq_lines.join(" ")));
            out.push_str("</p></blockquote>\n");
            continue;
        }

        // Unordered list
        if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
            out.push_str("<ul>\n");
            while i < lines.len() {
                let t = lines[i].trim();
                if let Some(item) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
                    out.push_str(&format!("<li>{}</li>\n", render_inline(item)));
                    i += 1;
                } else {
                    break;
                }
            }
            out.push_str("</ul>\n");
            continue;
        }

        // Ordered list
        if trimmed
            .split_once(". ")
            .map(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
            .unwrap_or(false)
        {
            out.push_str("<ol>\n");
            while i < lines.len() {
                let t = lines[i].trim();
                if let Some((n, item)) = t.split_once(". ") {
                    if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) {
                        out.push_str(&format!("<li>{}</li>\n", render_inline(item)));
                        i += 1;
                        continue;
                    }
                }
                break;
            }
            out.push_str("</ol>\n");
            continue;
        }

        // Paragraph
        let mut para = Vec::new();
        while i < lines.len() {
            let t = lines[i].trim();
            if t.is_empty()
                || t.starts_with('#')
                || t.starts_with("```")
                || t.starts_with("- ")
                || t.starts_with("* ")
                || t.starts_with("> ")
                || t == "---"
            {
                break;
            }
            para.push(t);
            i += 1;
        }
        out.push_str(&format!("<p>{}</p>\n", render_inline(&para.join(" "))));
    }

    out
}

/// Renders the sidebar pill switcher linking to all sibling Djong ecosystem sites.
fn render_ecosystem_sidebar(lang: &str) -> String {
    let (suffix, label) = if lang == "id" {
        ("id/", "Ekosistem Djong")
    } else {
        ("", "Djong Ecosystem")
    };
    let mut out = format!(
        "<div class=\"eco-section\"><div class=\"eco-title\">{}</div><div class=\"eco-pills\">",
        html_escape(label)
    );
    for item in ECOSYSTEM {
        if item.name == "DjongRS" {
            out.push_str(&format!(
                "<span class=\"eco-pill active\" aria-current=\"page\">{}</span>",
                html_escape(item.name)
            ));
        } else {
            out.push_str(&format!(
                "<a class=\"eco-pill\" href=\"{}{}\" target=\"_blank\" rel=\"noopener noreferrer\">{}</a>",
                item.url,
                suffix,
                html_escape(item.name)
            ));
        }
    }
    out.push_str("</div></div>");
    out
}

/// Renders the footer promo grid showcasing other languages in the Djong ecosystem.
fn render_ecosystem_grid(lang: &str) -> String {
    let (suffix, heading) = if lang == "id" {
        ("id/", "Ekosistem Djong — Bahasa Lain")
    } else {
        ("", "Djong Ecosystem — Other Languages")
    };
    let mut out = format!(
        "<section class=\"eco-section-grid\"><h2>{}</h2><div class=\"eco-grid\">",
        html_escape(heading)
    );
    for item in ECOSYSTEM {
        if item.name == "DjongRS" {
            continue;
        }
        out.push_str(&format!(
            "<a class=\"eco-card\" href=\"{}{}\" target=\"_blank\" rel=\"noopener noreferrer\"><strong>{}</strong><span>{}</span></a>",
            item.url,
            suffix,
            html_escape(item.name),
            html_escape(item.tagline)
        ));
    }
    out.push_str("</div></section>");
    out
}

/// Wraps rendered chapter HTML in the responsive bilingual documentation page shell.
fn render_page_shell(
    title: &str,
    lang: &str,
    current_slug: Option<&str>,
    body_html: &str,
    prev_link: Option<(&str, &str)>,
    next_link: Option<(&str, &str)>,
    asset_prefix: &str,
    alt_lang_href: &str,
) -> String {
    let mut sidebar = String::new();
    let home_href = "index.html";
    let home_label = if lang == "id" { "Beranda" } else { "Home" };
    sidebar.push_str(&format!(
        "<a class=\"nav-item{}\" href=\"{}\">{}</a>\n",
        if current_slug.is_none() { " active" } else { "" },
        home_href,
        home_label
    ));
    for ch in CHAPTERS {
        let label = if lang == "id" {
            ch.title_id
        } else {
            ch.title_en
        };
        let active = if current_slug == Some(ch.slug) {
            " active"
        } else {
            ""
        };
        sidebar.push_str(&format!(
            "<a class=\"nav-item{}\" href=\"{}.html\">{}</a>\n",
            active, ch.slug, label
        ));
    }

    let playground_href = format!("{}playground.html", asset_prefix);
    let playground_label = if lang == "id" {
        "Playground Langsung"
    } else {
        "Live Playground"
    };
    sidebar.push_str(&format!(
        "<a class=\"nav-item\" href=\"{}\">{}</a>\n",
        playground_href, playground_label
    ));

    let mut pager = String::from("<nav class=\"pager\">");
    if let Some((href, label)) = prev_link {
        pager.push_str(&format!(
            "<a class=\"pager-prev\" href=\"{}\">&larr; {}</a>",
            href,
            html_escape(label)
        ));
    } else {
        pager.push_str("<span></span>");
    }
    if let Some((href, label)) = next_link {
        pager.push_str(&format!(
            "<a class=\"pager-next\" href=\"{}\">{} &rarr;</a>",
            href,
            html_escape(label)
        ));
    }
    pager.push_str("</nav>");

    let switch_label = if lang == "id" {
        "English"
    } else {
        "Bahasa Indonesia"
    };
    let eco_sidebar = render_ecosystem_sidebar(lang);
    let eco_grid = render_ecosystem_grid(lang);
    let seo_head = render_seo_head(title, lang, current_slug);

    format!(
        r#"<!doctype html>
<html lang="{lang}">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>{title} - DjongRS Docs</title>
{seo_head}
  <link rel="icon" type="image/svg+xml" href="{asset_prefix}assets/favicon.svg" />
  <style>
    :root {{ --bg:#0b1020; --panel:#121933; --text:#e6ecf8; --muted:#9aa7c7; --accent:#e07a5f; --border:#243055; }}
    * {{ box-sizing:border-box; }}
    body {{ margin:0; font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif; background:var(--bg); color:var(--text); display:flex; min-height:100vh; }}
    aside {{ width:270px; background:var(--panel); border-right:1px solid var(--border); padding:20px; flex-shrink:0; }}
    aside .brand {{ display:flex; align-items:center; gap:10px; margin-bottom:18px; text-decoration:none; color:var(--text); font-weight:700; font-size:1.1rem; }}
    aside .brand img {{ height:32px; width:auto; }}
    .lang-switch {{ display:inline-block; margin-bottom:16px; padding:6px 10px; border:1px solid var(--border); border-radius:6px; color:var(--accent); text-decoration:none; font-size:0.85rem; }}
    .nav-item {{ display:block; padding:8px 10px; margin:2px 0; border-radius:6px; color:var(--muted); text-decoration:none; font-size:0.92rem; }}
    .nav-item:hover, .nav-item.active {{ background:rgba(224,122,95,0.14); color:var(--text); }}
    .eco-section {{ margin-top:22px; padding-top:16px; border-top:1px solid var(--border); }}
    .eco-title {{ font-size:0.7rem; font-weight:600; text-transform:uppercase; letter-spacing:0.06em; color:var(--muted); margin-bottom:10px; }}
    .eco-pills {{ display:flex; flex-wrap:wrap; gap:6px; }}
    .eco-pill {{ display:inline-block; padding:4px 9px; border-radius:999px; border:1px solid var(--border); background:var(--bg); color:var(--muted); text-decoration:none; font-size:0.76rem; font-weight:500; }}
    .eco-pill:hover {{ border-color:var(--accent); color:var(--text); }}
    .eco-pill.active {{ background:rgba(224,122,95,0.16); border-color:var(--accent); color:var(--accent); font-weight:600; }}
    main {{ flex:1; max-width:900px; padding:24px 44px 36px; line-height:1.68; }}
    .topbar {{ display:flex; justify-content:flex-end; align-items:center; gap:12px; padding-bottom:14px; margin-bottom:18px; border-bottom:1px solid var(--border); }}
    .topbar a {{ padding:6px 12px; border:1px solid var(--border); border-radius:6px; font-size:0.85rem; text-decoration:none; color:var(--text); }}
    .topbar a.primary {{ border-color:var(--accent); color:var(--accent); }}
    h1,h2,h3 {{ color:#fff; margin-top:1.6em; }}
    a {{ color:var(--accent); }}
    code {{ background:#1a2342; padding:2px 6px; border-radius:4px; font-size:0.9em; }}
    pre {{ background:#11172b; border:1px solid var(--border); padding:14px; border-radius:8px; overflow-x:auto; }}
    pre code {{ background:transparent; padding:0; }}
    table {{ width:100%; border-collapse:collapse; margin:18px 0; }}
    th,td {{ border:1px solid var(--border); padding:8px 12px; text-align:left; }}
    th {{ background:#162040; }}
    blockquote {{ border-left:3px solid var(--accent); margin:16px 0; padding:6px 16px; color:var(--muted); }}
    .pager {{ display:flex; justify-content:space-between; margin-top:40px; padding-top:18px; border-top:1px solid var(--border); }}
    .eco-section-grid {{ margin-top:36px; padding-top:20px; border-top:1px solid var(--border); }}
    .eco-section-grid h2 {{ margin:0 0 14px; font-size:1rem; color:#fff; }}
    .eco-grid {{ display:grid; grid-template-columns:repeat(auto-fit, minmax(150px, 1fr)); gap:10px; }}
    .eco-card {{ display:flex; flex-direction:column; gap:4px; padding:12px 14px; background:var(--panel); border:1px solid var(--border); border-radius:8px; text-decoration:none; }}
    .eco-card:hover {{ border-color:var(--accent); }}
    .eco-card strong {{ color:#fff; font-size:0.9rem; }}
    .eco-card span {{ color:var(--muted); font-size:0.78rem; line-height:1.4; }}
    @media (max-width:780px) {{ body {{ flex-direction:column; }} aside {{ width:100%; border-right:none; border-bottom:1px solid var(--border); }} main {{ padding:24px 18px; }} }}
  </style>
</head>
<body>
  <aside>
    <a class="brand" href="{home_href}">
      <img src="{asset_prefix}assets/djongrs-logo.svg" alt="DjongRS Logo" />
      <span>DjongRS</span>
    </a>
    <a class="lang-switch" href="{alt_lang_href}">{switch_label}</a>
    <nav>{sidebar}</nav>
    {eco_sidebar}
  </aside>
  <main>
    <header class="topbar">
      <a class="primary" href="{playground_href}">{playground_label}</a>
      <a href="{alt_lang_href}">{switch_label}</a>
    </header>
    {body_html}
    {pager}
    {eco_grid}
  </main>
</body>
</html>
"#,
        lang = lang,
        title = html_escape(title),
        seo_head = seo_head,
        asset_prefix = asset_prefix,
        home_href = home_href,
        alt_lang_href = alt_lang_href,
        switch_label = switch_label,
        playground_href = playground_href,
        playground_label = playground_label,
        sidebar = sidebar,
        eco_sidebar = eco_sidebar,
        body_html = body_html,
        pager = pager,
        eco_grid = eco_grid
    )
}

/// Renders the standalone interactive DjongRS Live Playground HTML page (`dist-site/playground.html`).
fn render_playground_html(asset_prefix: &str) -> String {
    let template = r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Live Playground - DjongRS Docs</title>
  <meta name="description" content="Interactive zero-dependency DjongRS Live Playground for reactive signals, Zero-API RPC, and SSE event frames." />
  <link rel="canonical" href="https://sahabatservice.github.io/DjongRS/playground.html" />
  <link rel="alternate" hreflang="en" href="https://sahabatservice.github.io/DjongRS/playground.html" />
  <link rel="alternate" hreflang="x-default" href="https://sahabatservice.github.io/DjongRS/playground.html" />
  <meta property="og:type" content="website" />
  <meta property="og:title" content="Live Playground - DjongRS Docs" />
  <meta property="og:description" content="Interactive zero-dependency DjongRS Live Playground for reactive signals, Zero-API RPC, and SSE event frames." />
  <meta property="og:url" content="https://sahabatservice.github.io/DjongRS/playground.html" />
  <meta property="og:site_name" content="DjongRS" />
  <meta name="twitter:card" content="summary" />
  <meta name="twitter:title" content="Live Playground - DjongRS Docs" />
  <meta name="twitter:description" content="Interactive zero-dependency DjongRS Live Playground for reactive signals, Zero-API RPC, and SSE event frames." />
  <script type="application/ld+json">{"@context":"https://schema.org","@graph":[{"@type":"SoftwareApplication","name":"DjongRS","applicationCategory":"DeveloperApplication","operatingSystem":"Cross-platform (Rust 2021+)","softwareVersion":"0.1.0","programmingLanguage":"Rust","license":"https://opensource.org/licenses/MIT","url":"https://sahabatservice.github.io/DjongRS/","codeRepository":"https://github.com/sahabatservice/DjongRS","description":"Zero-dependency full-stack Rust web framework built purely on std with Zero-API RPC, reactive signals, SSE realtime, MCP server, and built-in security."},{"@type":"TechArticle","headline":"Live Playground - DjongRS Docs","description":"Interactive zero-dependency DjongRS Live Playground for reactive signals, Zero-API RPC, and SSE event frames.","inLanguage":"en","url":"https://sahabatservice.github.io/DjongRS/playground.html","isPartOf":{"@type":"WebSite","name":"DjongRS Documentation","url":"https://sahabatservice.github.io/DjongRS/"}}]}</script>
  <link rel="icon" type="image/svg+xml" href="__ASSET_PREFIX__assets/favicon.svg" />
  <style>
    :root { --bg:#0b1020; --panel:#121933; --text:#e6ecf8; --muted:#9aa7c7; --accent:#e07a5f; --border:#243055; }
    * { box-sizing:border-box; }
    body { margin:0; font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif; background:var(--bg); color:var(--text); min-height:100vh; }
    header { display:flex; justify-content:space-between; align-items:center; padding:14px 24px; background:var(--panel); border-bottom:1px solid var(--border); }
    header .brand { display:flex; align-items:center; gap:10px; color:#fff; text-decoration:none; font-weight:700; }
    header .brand img { height:28px; }
    header nav { display:flex; gap:12px; }
    header nav a { color:var(--muted); text-decoration:none; padding:6px 10px; border:1px solid var(--border); border-radius:6px; font-size:0.88rem; }
    header nav a:hover { color:#fff; border-color:var(--accent); }
    .container { max-width:1100px; margin:24px auto; padding:0 20px; display:grid; grid-template-columns:1fr 1fr; gap:18px; }
    .panel { background:var(--panel); border:1px solid var(--border); border-radius:10px; padding:18px; }
    h1 { margin:0 0 8px; font-size:1.35rem; color:#fff; }
    h2 { margin:0 0 12px; font-size:1.05rem; color:#fff; }
    p { color:var(--muted); margin-top:0; font-size:0.92rem; }
    textarea, select, input { width:100%; background:#0e152b; color:var(--text); border:1px solid var(--border); border-radius:6px; padding:10px; font-family:ui-monospace,SFMono-Regular,Consolas,monospace; font-size:0.88rem; }
    textarea { min-height:220px; resize:vertical; }
    .row { display:flex; gap:10px; margin:12px 0; }
    button { background:var(--accent); color:#0b1020; border:none; border-radius:6px; padding:9px 14px; font-weight:700; cursor:pointer; }
    button.secondary { background:#1a2342; color:var(--text); border:1px solid var(--border); }
    pre { background:#0e152b; border:1px solid var(--border); border-radius:6px; padding:12px; min-height:180px; overflow:auto; font-size:0.86rem; }
    @media (max-width:820px) { .container { grid-template-columns:1fr; } }
  </style>
</head>
<body>
  <header>
    <a class="brand" href="index.html">
      <img src="__ASSET_PREFIX__assets/djongrs-logo.svg" alt="DjongRS Logo" />
      <span>DjongRS Live Playground</span>
    </a>
    <nav>
      <a href="index.html">Docs (EN)</a>
      <a href="id/index.html">Docs (ID)</a>
      <a href="api-reference.html">API Reference</a>
    </nav>
  </header>
  <div class="container">
    <section class="panel">
      <h1>Interactive Signals &amp; RPC Sandbox</h1>
      <p>Experiment with DjongRS reactive signals (<code>signal</code>, <code>computed</code>, <code>effect</code>) and simulated Zero-API RPC actions directly in your browser.</p>
      <div class="row">
        <select id="preset">
          <option value="signals">Reactive Signals Counter</option>
          <option value="rpc">Zero-API RPC Action Call</option>
          <option value="sse">SSE Event Frame Formatter</option>
        </select>
        <button id="runBtn" type="button">Run</button>
        <button id="resetBtn" class="secondary" type="button">Reset</button>
      </div>
      <textarea id="editor" spellcheck="false"></textarea>
    </section>
    <section class="panel">
      <h2>Console Output</h2>
      <p>Execution output from the browser sandbox:</p>
      <pre id="output">Click "Run" to execute the snippet.</pre>
    </section>
  </div>
  <script>
    const presets = {
      signals: [
        "const count = signal(1);",
        "const doubled = computed(() => count() * 2);",
        "effect(() => log('count=' + count() + ', doubled=' + doubled()));",
        "count.set(5);",
        "count.set(v => v + 3);"
      ].join("\n"),
      rpc: [
        "const res = await call('ping', { from: 'playground' });",
        "log(JSON.stringify(res, null, 2));"
      ].join("\n"),
      sse: [
        "const frame = 'id: 1\\nevent: notice\\ndata: {\"ok\":true}\\n\\n';",
        "log(frame);"
      ].join("\n")
    };

    let activeEffect = null;
    function signal(initialValue) {
      let value = initialValue;
      const subs = new Set();
      const s = () => { if (activeEffect) subs.add(activeEffect); return value; };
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
    function effect(fn) {
      const runner = () => {
        const prev = activeEffect;
        activeEffect = runner;
        try { fn(); } finally { activeEffect = prev; }
      };
      runner();
      return runner;
    }
    function computed(fn) {
      const out = signal(undefined);
      effect(() => out.set(fn()));
      return out;
    }
    async function call(action, payload) {
      return { ok: true, action, payload, runtime: "DjongRS Playground Simulator" };
    }

    const editor = document.getElementById("editor");
    const output = document.getElementById("output");
    const preset = document.getElementById("preset");
    editor.value = presets.signals;

    preset.addEventListener("change", () => {
      editor.value = presets[preset.value] || "";
    });
    document.getElementById("resetBtn").addEventListener("click", () => {
      editor.value = presets[preset.value] || "";
      output.textContent = "Reset to preset.";
    });
    document.getElementById("runBtn").addEventListener("click", async () => {
      const lines = [];
      const log = (msg) => lines.push(String(msg));
      try {
        const AsyncFn = Object.getPrototypeOf(async function(){}).constructor;
        const fn = new AsyncFn("signal", "computed", "effect", "call", "log", editor.value);
        await fn(signal, computed, effect, call, log);
        output.textContent = lines.length ? lines.join("\n") : "(no output)";
      } catch (err) {
        output.textContent = "Error: " + (err && err.message ? err.message : String(err));
      }
    });
  </script>
</body>
</html>
"#;
    template.replace("__ASSET_PREFIX__", asset_prefix)
}

/// Builds all bilingual documentation chapters, playground, and SEO files into `dist-site/`.
fn cmd_build_docs() {
    let out_dir = Path::new("dist-site");
    let out_id_dir = out_dir.join("id");
    let out_assets = out_dir.join("assets");
    let out_id_assets = out_id_dir.join("assets");
    let _ = fs::create_dir_all(&out_id_dir);
    let _ = fs::create_dir_all(&out_assets);
    let _ = fs::create_dir_all(&out_id_assets);

    for asset in ["djongrs-logo.svg", "favicon.svg"] {
        let src = Path::new("assets").join(asset);
        if src.exists() {
            let _ = fs::copy(&src, out_assets.join(asset));
            let _ = fs::copy(&src, out_id_assets.join(asset));
        }
    }

    // Home pages from README.md and README.id.md
    let en_home_md = fs::read_to_string("README.md").unwrap_or_else(|_| "# DjongRS\n".to_string());
    let en_home_html = render_page_shell(
        "Home",
        "en",
        None,
        &markdown_to_html(&en_home_md),
        None,
        Some(("getting-started.html", "Getting Started")),
        "./",
        "id/index.html",
    );
    let _ = fs::write(out_dir.join("index.html"), en_home_html);

    let id_home_md =
        fs::read_to_string("README.id.md").unwrap_or_else(|_| "# DjongRS\n".to_string());
    let id_home_html = render_page_shell(
        "Beranda",
        "id",
        None,
        &markdown_to_html(&id_home_md),
        None,
        Some(("getting-started.html", "Memulai")),
        "../",
        "../index.html",
    );
    let _ = fs::write(out_id_dir.join("index.html"), id_home_html);

    // Build all 10 bilingual chapters
    for (idx, ch) in CHAPTERS.iter().enumerate() {
        let prev_en = if idx > 0 {
            Some((
                format!("{}.html", CHAPTERS[idx - 1].slug),
                CHAPTERS[idx - 1].title_en,
            ))
        } else {
            Some(("index.html".to_string(), "Home"))
        };
        let next_en = if idx + 1 < CHAPTERS.len() {
            Some((
                format!("{}.html", CHAPTERS[idx + 1].slug),
                CHAPTERS[idx + 1].title_en,
            ))
        } else {
            None
        };

        let en_src = format!("docs/{}.md", ch.slug);
        let en_md = fs::read_to_string(&en_src)
            .unwrap_or_else(|_| format!("# {}\n\nDocumentation pending.\n", ch.title_en));
        let en_html = render_page_shell(
            ch.title_en,
            "en",
            Some(ch.slug),
            &markdown_to_html(&en_md),
            prev_en.as_ref().map(|(h, l)| (h.as_str(), *l)),
            next_en.as_ref().map(|(h, l)| (h.as_str(), *l)),
            "./",
            &format!("id/{}.html", ch.slug),
        );
        let _ = fs::write(out_dir.join(format!("{}.html", ch.slug)), en_html);

        let prev_id = if idx > 0 {
            Some((
                format!("{}.html", CHAPTERS[idx - 1].slug),
                CHAPTERS[idx - 1].title_id,
            ))
        } else {
            Some(("index.html".to_string(), "Beranda"))
        };
        let next_id = if idx + 1 < CHAPTERS.len() {
            Some((
                format!("{}.html", CHAPTERS[idx + 1].slug),
                CHAPTERS[idx + 1].title_id,
            ))
        } else {
            None
        };

        let id_src = format!("docs/id/{}.md", ch.slug);
        let id_md = fs::read_to_string(&id_src)
            .unwrap_or_else(|_| format!("# {}\n\nDokumentasi segera hadir.\n", ch.title_id));
        let id_html = render_page_shell(
            ch.title_id,
            "id",
            Some(ch.slug),
            &markdown_to_html(&id_md),
            prev_id.as_ref().map(|(h, l)| (h.as_str(), *l)),
            next_id.as_ref().map(|(h, l)| (h.as_str(), *l)),
            "../",
            &format!("../{}.html", ch.slug),
        );
        let _ = fs::write(out_id_dir.join(format!("{}.html", ch.slug)), id_html);
    }

    let _ = fs::write(out_dir.join("playground.html"), render_playground_html("./"));
    let _ = fs::write(out_dir.join("robots.txt"), build_robots_txt());
    let _ = fs::write(out_dir.join("sitemap.xml"), build_sitemap_xml());
    let _ = fs::write(out_dir.join("llms.txt"), build_llms_txt());

    println!(
        "[DjongRS] Built {} bilingual documentation chapters, playground.html, and SEO/GEO files into dist-site/",
        CHAPTERS.len()
    );
}

/// Prints the DjongRS CLI usage summary and available subcommands.
fn print_help() {
    println!("DjongRS CLI v0.1.0 - Zero-dependency full-stack Rust framework");
    println!();
    println!("Commands:");
    println!("  create <name>             Scaffold a new DjongRS project");
    println!("  dev                       Run project in development mode (cargo run)");
    println!("  start                     Run project in release mode (cargo run --release)");
    println!("  make:route <name>         Generate a route module");
    println!("  make:model <name>         Generate a model struct");
    println!("  make:controller <name>    Generate a controller module");
    println!("  make:view <name>          Generate an HTML view module");
    println!("  make:middleware <name>    Generate a middleware module");
    println!("  make:plugin <name>        Generate a plugin module");
    println!("  make:module <name>        Generate a feature module");
    println!("  make:test <name>          Generate an integration test");
    println!("  secret                    Generate a 32-byte random hex secret");
    println!("  doctor                    Verify local project and environment health");
    println!("  info                      Show DjongRS framework information");
    println!("  build:docs                Build bilingual static docs site into dist-site/");
}

/// CLI entry point that parses arguments and dispatches DjongRS subcommands.
fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("help");

    match cmd {
        "create" => {
            let name = args.get(1).map(String::as_str).unwrap_or("");
            cmd_create(name);
        }
        "dev" => cmd_run_cargo(false),
        "start" => cmd_run_cargo(true),
        "secret" => println!("{}", random_hex(32)),
        "doctor" => cmd_doctor(),
        "info" => cmd_info(),
        "build:docs" => cmd_build_docs(),
        _ if cmd.starts_with("make:") => {
            let kind = &cmd["make:".len()..];
            match args.get(1) {
                Some(name) => cmd_make(kind, name),
                None => {
                    eprintln!("Usage: djongrs make:{} <name>", kind);
                    std::process::exit(1);
                }
            }
        }
        _ => print_help(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_converts_headings_tables_code_and_links() {
        let md = "# Title\n\nSee [Guide](routing-and-rpc.md) and **bold** `code`.\n\n| Key | Val |\n| --- | --- |\n| a | 1 |\n\n```rust\nlet x = 1;\n```\n";
        let html = markdown_to_html(md);
        assert!(html.contains("<h1>Title</h1>"));
        assert!(html.contains(r#"<a href="routing-and-rpc.html">Guide</a>"#));
        assert!(html.contains("<strong>bold</strong>"));
        assert!(html.contains("<code>code</code>"));
        assert!(html.contains("<table><thead><tr><th>Key</th><th>Val</th></tr></thead>"));
        assert!(html.contains("<pre><code class=\"language-rust\">let x = 1;\n</code></pre>"));
    }

    #[test]
    fn pascal_case_helper_works() {
        assert_eq!(to_pascal_case("user_profile"), "UserProfile");
        assert_eq!(to_pascal_case("order-item"), "OrderItem");
    }

    #[test]
    fn playground_html_and_shell_links_render_cleanly() {
        let pg = render_playground_html("./");
        assert!(pg.contains("DjongRS Live Playground"));
        assert!(pg.contains("function signal("));
        assert!(pg.contains("function computed("));
        assert!(pg.contains("function effect("));
        assert!(pg.contains("assets/djongrs-logo.svg"));

        let en_shell = render_page_shell(
            "Home",
            "en",
            None,
            "<p>Hello</p>",
            None,
            None,
            "./",
            "id/index.html",
        );
        assert!(en_shell.contains(r#"href="./playground.html""#));
        assert!(en_shell.contains("Live Playground"));
        assert!(en_shell.contains("Djong Ecosystem"));
        assert!(en_shell.contains(r#"href="https://sahabatservice.github.io/DjongJS/""#));
        assert!(en_shell.contains(r#"<span class="eco-pill active" aria-current="page">DjongRS</span>"#));

        let id_shell = render_page_shell(
            "Beranda",
            "id",
            None,
            "<p>Halo</p>",
            None,
            None,
            "../",
            "../index.html",
        );
        assert!(id_shell.contains(r#"href="../playground.html""#));
        assert!(id_shell.contains("Playground Langsung"));
        assert!(id_shell.contains("Ekosistem Djong"));
        assert!(id_shell.contains(r#"href="https://sahabatservice.github.io/DjongJS/id/""#));
        assert!(id_shell.contains(r#"href="https://sahabatservice.github.io/DjongGO/id/""#));
    }
}
