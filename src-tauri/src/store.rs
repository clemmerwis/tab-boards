//! The one shared store: the app state (owned by the interface, kept here as JSON),
//! window geometry, and the bits of session state every window needs to agree on.
//!
//! Rule for this file's lock: never call a window API while holding it. The main
//! thread takes this lock inside window events, so a worker that holds it while
//! waiting on the main thread would deadlock.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Geom {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

pub struct Core {
    /// Bumped on every accepted change; the interface sends the rev it edited from.
    pub rev: u64,
    pub state: Value,
    pub selection: Value,
    pub drag: Value,
    pub geom: HashMap<String, Geom>,
    pub geom_dirty: bool,
    pub focused_board: Option<String>,
    pub last_blur: Option<Instant>,
    pub hidden: bool,
    pub browsers: Vec<crate::browsers::Browser>,
}

static CORE: OnceLock<Mutex<Core>> = OnceLock::new();
static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn data_dir() -> &'static Path {
    DATA_DIR.get().map(|p| p.as_path()).expect("data dir not set")
}

pub fn lock() -> MutexGuard<'static, Core> {
    CORE.get()
        .expect("store not initialised")
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn empty_state() -> Value {
    json!({ "v": 1, "tabs": [], "boards": [], "settings": {} })
}

fn normalize(v: &mut Value) {
    if !v["tabs"].is_array() {
        v["tabs"] = json!([]);
    }
    if !v["boards"].is_array() {
        v["boards"] = json!([]);
    }
    if !v["settings"].is_object() {
        v["settings"] = json!({});
    }
    // A temporary board does not outlive the session it was made in.
    if let Some(boards) = v["boards"].as_array_mut() {
        boards.retain(|b| b["saved"].as_bool().unwrap_or(true));
    }
}

fn load_state(dir: &Path) -> Value {
    let path = dir.join("state.json");
    let Ok(text) = fs::read_to_string(&path) else {
        return empty_state();
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(mut v) if v.is_object() => {
            let _ = fs::copy(&path, dir.join("state.bak.json"));
            normalize(&mut v);
            v
        }
        _ => {
            // Never throw a tab collection away: park the unreadable file and start clean.
            let _ = fs::rename(&path, dir.join(format!("state.corrupt-{}.json", now_ms())));
            empty_state()
        }
    }
}

/// Thumbnails and icons whose tab is gone (a delete that was never undone).
fn cleanup_files(dir: &Path, state: &Value) {
    let mut keep: HashSet<String> = HashSet::new();
    if let Some(tabs) = state["tabs"].as_array() {
        for t in tabs {
            for key in ["thumb", "icon"] {
                if let Some(s) = t[key].as_str() {
                    keep.insert(s.replace('\\', "/"));
                }
            }
        }
    }
    for sub in ["thumbs", "icons"] {
        let Ok(entries) = fs::read_dir(dir.join(sub)) else { continue };
        for entry in entries.flatten() {
            let rel = format!("{sub}/{}", entry.file_name().to_string_lossy());
            if !keep.contains(&rel) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

pub fn init(dir: PathBuf) {
    for sub in ["", "thumbs", "icons", "browser-icons"] {
        let _ = fs::create_dir_all(dir.join(sub));
    }
    let state = load_state(&dir);
    cleanup_files(&dir, &state);
    let geom: HashMap<String, Geom> = fs::read_to_string(dir.join("windows.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let _ = DATA_DIR.set(dir);
    let _ = CORE.set(Mutex::new(Core {
        rev: 1,
        state,
        selection: json!({ "ids": [], "host": null, "anchor": null }),
        drag: Value::Null,
        geom,
        geom_dirty: false,
        focused_board: None,
        last_blur: None,
        hidden: false,
        browsers: Vec::new(),
    }));
}

/// Write-then-rename so a crash mid-write cannot leave half a file.
pub fn save_state(c: &Core) {
    let dir = data_dir();
    let tmp = dir.join("state.json.tmp");
    match serde_json::to_vec(&c.state) {
        Ok(bytes) => {
            if fs::write(&tmp, bytes).is_ok() {
                let _ = fs::rename(&tmp, dir.join("state.json"));
            }
        }
        Err(e) => eprintln!("save_state: {e}"),
    }
}

pub fn save_geom(force: bool) {
    let snapshot = {
        let mut c = lock();
        if !c.geom_dirty && !force {
            return;
        }
        c.geom_dirty = false;
        c.geom.clone()
    };
    if let Ok(bytes) = serde_json::to_vec_pretty(&snapshot) {
        let _ = fs::write(data_dir().join("windows.json"), bytes);
    }
}

pub fn spawn_geom_saver() {
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_millis(1200));
        save_geom(false);
    });
}

pub fn open_board_ids() -> Vec<String> {
    let c = lock();
    c.state["boards"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|b| b["open"].as_bool().unwrap_or(false))
                .filter_map(|b| b["id"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

pub fn all_board_ids() -> HashSet<String> {
    let c = lock();
    c.state["boards"]
        .as_array()
        .map(|a| a.iter().filter_map(|b| b["id"].as_str().map(String::from)).collect())
        .unwrap_or_default()
}

pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn mime_for(path: &str) -> &'static str {
    let p = path.to_ascii_lowercase();
    let ext = p.rsplit('.').next().unwrap_or("");
    match ext {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "bmp" => "image/bmp",
        _ => "application/octet-stream",
    }
}
