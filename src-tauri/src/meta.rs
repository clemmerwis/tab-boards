//! What a pasted link looks like before it has ever been opened: the page title,
//! its share image (the picture shown when the link is posted somewhere), and the site icon.

use crate::store;
use regex::Regex;
use reqwest::{header, Client, Url};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::sync::Semaphore;

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Deserialize, Clone)]
pub struct MetaReq {
    pub id: String,
    pub url: String,
}

#[derive(Default)]
struct Found {
    title: Option<String>,
    thumb: Option<String>,
    icon: Option<String>,
}

#[derive(Default)]
struct Head {
    title: Option<String>,
    image: Option<Url>,
    icons: Vec<Url>,
}

static GATE: Semaphore = Semaphore::const_new(4);

fn client() -> &'static Client {
    static C: OnceLock<Client> = OnceLock::new();
    C.get_or_init(|| {
        Client::builder()
            .user_agent(UA)
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(8))
            .build()
            .unwrap_or_default()
    })
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("regex"))
}

pub async fn run(app: AppHandle, req: MetaReq) {
    let found = {
        let _permit = GATE.acquire().await;
        fetch(&req).await
    };
    apply(&app, &req.id, found);
}

async fn fetch(req: &MetaReq) -> Found {
    let mut found = Found::default();
    let Ok(page) = Url::parse(&req.url) else {
        return found;
    };
    let mut base = page.clone();
    let mut head = Head::default();
    if let Some((final_url, html)) = get_html(&page).await {
        head = parse_head(&html, &final_url);
        base = final_url;
    }
    found.title = head.title;
    if let Ok(fav) = base.join("/favicon.ico") {
        head.icons.push(fav);
    }
    let stem = format!("{}-{}", req.id, store::now_ms());
    if let Some(img) = head.image {
        found.thumb = download(&img, "thumbs", &stem, 8_000_000).await;
    }
    for candidate in head.icons.iter().take(4) {
        if let Some(rel) = download(candidate, "icons", &stem, 1_500_000).await {
            found.icon = Some(rel);
            break;
        }
    }
    found
}

fn tail_has(buf: &[u8], from: usize, needle: &[u8]) -> bool {
    let start = from.saturating_sub(needle.len());
    buf[start..].windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle))
}

/// Fetch only as much of the page as holds its <head>. An error page gives no text,
/// so its "Access denied" never becomes a tab's title.
async fn get_html(url: &Url) -> Option<(Url, String)> {
    let mut resp = client()
        .get(url.clone())
        .header(header::ACCEPT, "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8")
        .header(header::ACCEPT_LANGUAGE, "en-US,en;q=0.9")
        .send()
        .await
        .ok()?;
    let final_url = resp.url().clone();
    let ctype = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !resp.status().is_success() || (!ctype.is_empty() && !ctype.contains("html")) {
        return Some((final_url, String::new()));
    }
    let mut buf: Vec<u8> = Vec::new();
    while let Ok(Some(chunk)) = resp.chunk().await {
        let from = buf.len();
        buf.extend_from_slice(&chunk);
        if buf.len() > 1_500_000 || tail_has(&buf, from, b"</head>") {
            break;
        }
    }
    Some((final_url, String::from_utf8_lossy(&buf).into_owned()))
}

fn decode_entities(s: &str) -> String {
    static NUM: OnceLock<Regex> = OnceLock::new();
    let num = re(&NUM, r"&#([xX][0-9a-fA-F]+|[0-9]+);");
    let s = num.replace_all(s, |c: &regex::Captures| {
        let t = &c[1];
        let n = match t.strip_prefix('x').or_else(|| t.strip_prefix('X')) {
            Some(hex) => u32::from_str_radix(hex, 16).ok(),
            None => t.parse::<u32>().ok(),
        };
        n.and_then(char::from_u32).map(|ch| ch.to_string()).unwrap_or_default()
    });
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&ndash;", "\u{2013}")
        .replace("&mdash;", "\u{2014}")
        .replace("&amp;", "&")
}

fn tidy(s: &str) -> Option<String> {
    let text = decode_entities(s).split_whitespace().collect::<Vec<_>>().join(" ");
    let text: String = text.chars().take(200).collect();
    (!text.is_empty()).then_some(text)
}

fn attrs_of(raw: &str) -> HashMap<String, String> {
    static ATTR: OnceLock<Regex> = OnceLock::new();
    let attr = re(&ATTR, r#"(?is)([a-z][a-z0-9:_-]*)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))"#);
    let mut out = HashMap::new();
    for c in attr.captures_iter(raw) {
        let value = c.get(2).or_else(|| c.get(3)).or_else(|| c.get(4)).map(|m| m.as_str()).unwrap_or("");
        out.entry(c[1].to_ascii_lowercase())
            .or_insert_with(|| decode_entities(value).trim().to_string());
    }
    out
}

fn parse_head(html: &str, base: &Url) -> Head {
    static TAG: OnceLock<Regex> = OnceLock::new();
    static TITLE: OnceLock<Regex> = OnceLock::new();
    let tag = re(&TAG, r"(?is)<(meta|link)\b([^>]*)>");
    let title_re = re(&TITLE, r"(?is)<title[^>]*>(.*?)</title>");

    let mut og_title: Option<String> = None;
    let mut og_image: Option<String> = None;
    let mut tw_image: Option<String> = None;
    let mut icons: Vec<(u32, String)> = Vec::new();

    for cap in tag.captures_iter(html) {
        let attrs = attrs_of(&cap[2]);
        if cap[1].eq_ignore_ascii_case("meta") {
            let key = attrs
                .get("property")
                .or_else(|| attrs.get("name"))
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            let Some(content) = attrs.get("content").filter(|c| !c.is_empty()) else {
                continue;
            };
            match key.as_str() {
                "og:title" if og_title.is_none() => og_title = Some(content.clone()),
                "og:image" | "og:image:url" | "og:image:secure_url" if og_image.is_none() => {
                    og_image = Some(content.clone())
                }
                "twitter:image" | "twitter:image:src" if tw_image.is_none() => {
                    tw_image = Some(content.clone())
                }
                _ => {}
            }
        } else {
            let rel = attrs.get("rel").map(|s| s.to_ascii_lowercase()).unwrap_or_default();
            let Some(href) = attrs.get("href").filter(|h| !h.is_empty()) else {
                continue;
            };
            let touch = rel.split_whitespace().any(|r| r.starts_with("apple-touch-icon"));
            let plain = rel.split_whitespace().any(|r| r == "icon");
            if !touch && !plain {
                continue;
            }
            // Bigger is better: the icon is shown large on a tile that has no picture.
            let declared = attrs
                .get("sizes")
                .and_then(|s| s.split(['x', 'X']).next().and_then(|n| n.trim().parse::<u32>().ok()));
            let score = declared.unwrap_or(if touch { 180 } else { 32 });
            icons.push((score.min(512), href.clone()));
        }
    }
    icons.sort_by(|a, b| b.0.cmp(&a.0));

    let title = title_re
        .captures(html)
        .and_then(|c| tidy(&c[1]))
        .or_else(|| og_title.as_deref().and_then(tidy));
    Head {
        title,
        image: og_image.or(tw_image).and_then(|s| base.join(&s).ok()),
        icons: icons.into_iter().filter_map(|(_, href)| base.join(&href).ok()).collect(),
    }
}

fn ext_for(ctype: &str, path: &str) -> Option<&'static str> {
    let c = ctype.split(';').next().unwrap_or("").trim();
    match c {
        "image/jpeg" | "image/jpg" => Some("jpg"),
        "image/png" => Some("png"),
        "image/webp" => Some("webp"),
        "image/gif" => Some("gif"),
        "image/avif" => Some("avif"),
        "image/svg+xml" => Some("svg"),
        "image/bmp" => Some("bmp"),
        "image/x-icon" | "image/vnd.microsoft.icon" | "image/ico" => Some("ico"),
        _ => {
            // Some servers label images loosely; a page of text is never an image.
            if c.starts_with("text/") || c.contains("html") || c.contains("json") {
                return None;
            }
            let p = path.to_ascii_lowercase();
            [("jpg", ".jpg"), ("jpg", ".jpeg"), ("png", ".png"), ("webp", ".webp"), ("gif", ".gif"), ("avif", ".avif"), ("svg", ".svg"), ("ico", ".ico")]
                .into_iter()
                .find(|(_, suffix)| p.ends_with(suffix))
                .map(|(ext, _)| ext)
        }
    }
}

async fn download(url: &Url, sub: &str, stem: &str, max: usize) -> Option<String> {
    if url.scheme() != "http" && url.scheme() != "https" {
        return None;
    }
    let mut resp = client()
        .get(url.clone())
        .header(header::ACCEPT, "image/avif,image/webp,image/png,image/svg+xml,image/*;q=0.8,*/*;q=0.5")
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let ctype = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let ext = ext_for(&ctype, url.path())?;
    let mut buf: Vec<u8> = Vec::new();
    while let Ok(Some(chunk)) = resp.chunk().await {
        buf.extend_from_slice(&chunk);
        if buf.len() > max {
            return None;
        }
    }
    if buf.len() < 16 {
        return None;
    }
    let rel = format!("{sub}/{stem}.{ext}");
    std::fs::write(store::data_dir().join(&rel), &buf).ok()?;
    Some(rel)
}

/// Fold what was found into the tab, if the tab still exists.
fn apply(app: &AppHandle, id: &str, f: Found) {
    let mut stale: Vec<String> = Vec::new();
    let out = {
        let mut c = store::lock();
        let idx = c.state["tabs"]
            .as_array()
            .and_then(|a| a.iter().position(|t| t["id"].as_str() == Some(id)));
        match idx {
            None => {
                stale.extend(f.thumb.clone());
                stale.extend(f.icon.clone());
                None
            }
            Some(idx) => {
                let got_any = f.title.is_some() || f.thumb.is_some() || f.icon.is_some();
                {
                    let tab = &mut c.state["tabs"][idx];
                    if let Some(t) = &f.title {
                        // A name the user typed is never overwritten.
                        if tab["titleAuto"].as_bool().unwrap_or(true) {
                            tab["title"] = json!(t);
                        }
                    }
                    if let Some(th) = &f.thumb {
                        // A real screenshot beats a share image; keep it.
                        if tab["thumbKind"].as_str() == Some("shot") {
                            stale.push(th.clone());
                        } else {
                            if let Some(old) = tab["thumb"].as_str() {
                                stale.push(old.to_string());
                            }
                            tab["thumb"] = json!(th);
                            tab["thumbKind"] = json!("og");
                        }
                    }
                    if let Some(ic) = &f.icon {
                        if let Some(old) = tab["icon"].as_str() {
                            stale.push(old.to_string());
                        }
                        tab["icon"] = json!(ic);
                    }
                    tab["meta"] = json!(if got_any { "done" } else { "failed" });
                }
                c.rev += 1;
                store::save_state(&c);
                Some(json!({ "rev": c.rev, "state": c.state }))
            }
        }
    };
    for rel in stale {
        let _ = std::fs::remove_file(store::data_dir().join(rel));
    }
    if let Some(out) = out {
        let _ = app.emit("state", &out);
    }
}
