//! Which browsers are installed, and opening links in a chosen one.

use crate::store;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

#[derive(Serialize, Clone, Debug)]
pub struct Browser {
    pub id: String,
    pub name: String,
    pub path: String,
    pub kind: String,
    /// Path inside the data folder of the browser's own icon, once extracted.
    pub icon: Option<String>,
}

#[derive(Deserialize)]
pub struct OpenGroup {
    pub browser: String,
    pub urls: Vec<String>,
}

pub fn detect() -> Vec<Browser> {
    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
    let pf86 = std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let roots = [pf, pf86, local];
    let known = [
        ("brave", "Brave", "chromium", r"BraveSoftware\Brave-Browser\Application\brave.exe"),
        ("chrome", "Chrome", "chromium", r"Google\Chrome\Application\chrome.exe"),
        ("edge", "Edge", "chromium", r"Microsoft\Edge\Application\msedge.exe"),
        ("firefox", "Firefox", "firefox", r"Mozilla Firefox\firefox.exe"),
        ("vivaldi", "Vivaldi", "chromium", r"Vivaldi\Application\vivaldi.exe"),
    ];
    let mut out = Vec::new();
    for (id, name, kind, rel) in known {
        let found = roots
            .iter()
            .filter(|r| !r.is_empty())
            .map(|r| Path::new(r).join(rel))
            .find(|p| p.is_file());
        if let Some(path) = found {
            let icon_rel = format!("browser-icons/{id}.png");
            let icon = store::data_dir().join(&icon_rel).is_file().then_some(icon_rel);
            out.push(Browser {
                id: id.into(),
                name: name.into(),
                path: path.to_string_lossy().into_owned(),
                kind: kind.into(),
                icon,
            });
        }
    }
    out
}

/// Pull each browser's own icon out of its exe once, so the badges show the real thing
/// and the app ships nobody's logo. Runs in the background; windows are told when done.
pub fn spawn_icon_extract(app: AppHandle) {
    std::thread::spawn(move || {
        let list = store::lock().browsers.clone();
        let mut changed = false;
        for b in list.iter().filter(|b| b.icon.is_none()) {
            let rel = format!("browser-icons/{}.png", b.id);
            let out = store::data_dir().join(&rel);
            let script = format!(
                "Add-Type -AssemblyName System.Drawing; \
                 $i=[System.Drawing.Icon]::ExtractAssociatedIcon('{}'); \
                 $i.ToBitmap().Save('{}',[System.Drawing.Imaging.ImageFormat]::Png)",
                b.path.replace('\'', "''"),
                out.to_string_lossy().replace('\'', "''")
            );
            let mut cmd = Command::new("powershell.exe");
            cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0800_0000); // no console window
            }
            let _ = cmd.status();
            if out.is_file() {
                let mut c = store::lock();
                if let Some(entry) = c.browsers.iter_mut().find(|x| x.id == b.id) {
                    entry.icon = Some(rel);
                    changed = true;
                }
            }
        }
        if changed {
            let list = store::lock().browsers.clone();
            let _ = app.emit("browsers", &list);
        }
    });
}

pub async fn open_groups(groups: Vec<OpenGroup>, new_window: bool) -> Vec<String> {
    let list = store::lock().browsers.clone();
    let mut errors = Vec::new();
    for g in groups {
        // Only web addresses reach a command line, so nothing here can be read as a switch.
        let urls: Vec<String> = g
            .urls
            .into_iter()
            .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
            .collect();
        if urls.is_empty() {
            continue;
        }
        let Some(b) = list.iter().find(|b| b.id == g.browser) else {
            errors.push(format!("\"{}\" isn't installed on this PC", g.browser));
            continue;
        };
        if let Err(e) = launch(b, &urls, new_window).await {
            errors.push(format!("{}: {e}", b.name));
        }
    }
    errors
}

async fn launch(b: &Browser, urls: &[String], new_window: bool) -> Result<(), String> {
    let mut batches: Vec<Vec<String>> = Vec::new();
    if b.kind == "firefox" {
        // Firefox takes one address per new window; the rest follow as tabs in it.
        if new_window {
            batches.push(vec!["-new-window".into(), urls[0].clone()]);
            batches.extend(chunks(&urls[1..]));
        } else {
            batches.extend(chunks(urls));
        }
    } else {
        for (i, chunk) in chunks(urls).into_iter().enumerate() {
            let mut args = Vec::new();
            if new_window && i == 0 {
                args.push("--new-window".to_string());
            }
            args.extend(chunk);
            batches.push(args);
        }
    }
    let n = batches.len();
    for (i, args) in batches.into_iter().enumerate() {
        spawn_browser(&b.path, &args)?;
        if i + 1 < n {
            tokio::time::sleep(Duration::from_millis(900)).await;
        }
    }
    Ok(())
}

/// Windows caps a command line near 32k characters; split long sets of addresses.
fn chunks(urls: &[String]) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    let mut len = 0usize;
    for u in urls {
        if !cur.is_empty() && len + u.len() + 3 > 24_000 {
            out.push(std::mem::take(&mut cur));
            len = 0;
        }
        len += u.len() + 3;
        cur.push(u.clone());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn spawn_browser(path: &str, args: &[String]) -> Result<(), String> {
    // TABBOARDS_DRY_RUN=1 records what would be launched instead of launching it.
    if std::env::var("TABBOARDS_DRY_RUN").map(|v| !v.is_empty()).unwrap_or(false) {
        use std::io::Write;
        let line = format!("{path} {}\n", args.join(" "));
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(store::data_dir().join("launch.log"));
        return match file {
            Ok(mut f) => f.write_all(line.as_bytes()).map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        };
    }
    Command::new(path)
        .args(args)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
