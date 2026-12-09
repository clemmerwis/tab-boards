// No console window in any build: it only gets in the way on the desktop.
#![windows_subsystem = "windows"]

mod browsers;
mod meta;
mod store;
mod wins;

use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Instant;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, RunEvent, WindowEvent,
};

// ---- state ---------------------------------------------------------------

#[tauri::command]
fn get_boot() -> Value {
    let c = store::lock();
    json!({ "rev": c.rev, "state": c.state, "selection": c.selection, "browsers": c.browsers })
}

/// Compare-and-swap. A window edits the state it has and sends the rev it started
/// from; if something else changed the state first it gets the newer one back and retries.
#[tauri::command]
async fn cas_state(app: AppHandle, state: Value, rev: u64) -> Value {
    let out = {
        let mut c = store::lock();
        if c.rev != rev {
            return json!({ "ok": false, "rev": c.rev, "state": c.state });
        }
        c.state = state;
        c.rev += 1;
        store::save_state(&c);
        json!({ "rev": c.rev, "state": c.state })
    };
    let _ = app.emit("state", &out);
    tauri::async_runtime::spawn(wins::reconcile(app.clone()));
    json!({ "ok": true, "rev": out["rev"] })
}

#[tauri::command]
fn set_selection(app: AppHandle, selection: Value) {
    store::lock().selection = selection.clone();
    let _ = app.emit("selection", &selection);
}

#[tauri::command]
fn set_drag(payload: Value) {
    store::lock().drag = payload;
}

#[tauri::command]
fn get_drag() -> Value {
    store::lock().drag.clone()
}

// ---- links ---------------------------------------------------------------

#[tauri::command]
async fn fetch_meta(app: AppHandle, items: Vec<meta::MetaReq>) {
    for item in items {
        tauri::async_runtime::spawn(meta::run(app.clone(), item));
    }
}

#[tauri::command]
async fn open_groups(groups: Vec<browsers::OpenGroup>, new_window: bool) -> Vec<String> {
    browsers::open_groups(groups, new_window).await
}

// ---- windows -------------------------------------------------------------

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn GetAsyncKeyState(vkey: i32) -> i16;
    fn GetSystemMetrics(index: i32) -> i32;
}

/// Is the main mouse button physically held right now?
fn primary_button_down() -> bool {
    #[cfg(windows)]
    unsafe {
        const VK_LBUTTON: i32 = 0x01;
        const VK_RBUTTON: i32 = 0x02;
        const SM_SWAPBUTTON: i32 = 23;
        let vk = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
        (GetAsyncKeyState(vk) as u16 & 0x8000) != 0
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// Pick the calling window up for a move, but only while the button is really held.
/// Starting a move after the button is up leaves the window stuck to the cursor and
/// every click lands on it; that is the 2026-12-08 desktop freeze. The interface
/// asks for a move only after real mouse movement, and this is the second lock.
#[tauri::command]
fn start_drag(window: tauri::WebviewWindow) {
    if primary_button_down() {
        let _ = window.start_dragging();
    }
}

#[tauri::command]
fn focus_board(app: AppHandle, id: String) {
    wins::focus_board(&app, &id);
}

#[tauri::command]
fn toggle_boards(app: AppHandle) {
    wins::toggle_boards(&app);
}

#[tauri::command]
fn raise_boards(app: AppHandle) {
    wins::raise_boards(&app);
}

#[tauri::command]
fn hide_boards(app: AppHandle) {
    wins::hide_boards(&app);
}

#[tauri::command]
fn show_main(app: AppHandle) {
    wins::show_main(&app);
}

#[tauri::command]
fn hide_main(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    store::save_geom(true);
    app.exit(0);
}

// ---- tray and hotkey -----------------------------------------------------

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show boards", true, None::<&str>)?;
    let hide = MenuItem::with_id(app, "hide", "Hide boards", true, None::<&str>)?;
    let list = MenuItem::with_id(app, "list", "Tab list", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Tab Boards", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &hide, &list, &sep, &quit])?;

    let mut tray = TrayIconBuilder::with_id("tray")
        .tooltip("Tab Boards")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => wins::raise_boards(app),
            "hide" => wins::hide_boards(app),
            "list" => wins::show_main(app),
            "quit" => {
                store::save_geom(true);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                wins::toggle_boards(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// Ctrl+Alt+B from anywhere shows or hides the boards.
/// Ctrl+Alt+Shift+B quits the app outright: a keyboard way out if a window ever misbehaves.
/// Another program may own a combination; that is not fatal.
fn register_hotkey(app: &AppHandle) {
    use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
    let toggle = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyB);
    let quit = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT), Code::KeyB);
    let quit_id = quit.id();
    let plugin = tauri_plugin_global_shortcut::Builder::new()
        .with_handler(move |app, shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            if shortcut.id() == quit_id {
                store::save_geom(true);
                app.exit(0);
            } else {
                wins::toggle_boards(app);
            }
        })
        .build();
    if let Err(e) = app.plugin(plugin) {
        eprintln!("hotkey plugin: {e}");
        return;
    }
    for (combo, name) in [(toggle, "Ctrl+Alt+B"), (quit, "Ctrl+Alt+Shift+B")] {
        if let Err(e) = app.global_shortcut().register(combo) {
            eprintln!("hotkey {name} not registered: {e}");
        }
    }
}

fn tracked(label: &str) -> bool {
    label == "main" || label == "handle" || label.starts_with("board-")
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            wins::show_main(app);
        }))
        // Thumbnails and icons live in the data folder and are served to the windows from there.
        .register_uri_scheme_protocol("tbimg", |_ctx, request| {
            let decoded = store::percent_decode(request.uri().path());
            let rel = decoded.trim_start_matches('/');
            let resp = tauri::http::Response::builder().header("Access-Control-Allow-Origin", "*");
            if rel.contains("..") || rel.contains(':') || rel.starts_with('\\') {
                return resp.status(403).body(Vec::new()).unwrap();
            }
            match std::fs::read(store::data_dir().join(rel)) {
                Ok(bytes) => resp
                    .header("Content-Type", store::mime_for(rel))
                    .header("Cache-Control", "max-age=31536000, immutable")
                    .body(bytes)
                    .unwrap(),
                Err(_) => resp.status(404).body(Vec::new()).unwrap(),
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_boot,
            cas_state,
            set_selection,
            set_drag,
            get_drag,
            fetch_meta,
            open_groups,
            start_drag,
            focus_board,
            toggle_boards,
            raise_boards,
            hide_boards,
            show_main,
            hide_main,
            quit_app
        ])
        .setup(|app| {
            // TABBOARDS_DATA_DIR points the app at a throwaway folder for testing.
            let dir = match std::env::var("TABBOARDS_DATA_DIR") {
                Ok(s) if !s.trim().is_empty() => PathBuf::from(s),
                _ => app.path().app_data_dir()?,
            };
            store::init(dir);
            let found = browsers::detect();
            store::lock().browsers = found;

            let handle = app.handle().clone();
            wins::create_main(&handle)?;
            wins::create_handle(&handle)?;
            for id in store::open_board_ids() {
                if let Err(e) = wins::create_board(&handle, &id) {
                    eprintln!("create board {id}: {e}");
                }
            }
            build_tray(&handle)?;
            register_hotkey(&handle);
            store::spawn_geom_saver();
            browsers::spawn_icon_extract(handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            let label = window.label().to_string();
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    // Nothing closes by accident: the tab list tucks away, a board asks its
                    // own window what closing means (temporary boards vanish, saved ones park).
                    api.prevent_close();
                    if label == "main" {
                        let _ = window.hide();
                    } else if label.starts_with("board-") {
                        let _ = window.app_handle().emit("close-requested", &label);
                    }
                }
                WindowEvent::Moved(pos) if tracked(&label) => {
                    // A minimised window reports a far-off position; ignore it.
                    if pos.x > -30000 && pos.y > -30000 {
                        let size = window.inner_size().ok();
                        let mut c = store::lock();
                        let g = c.geom.entry(label).or_insert(store::Geom {
                            x: pos.x,
                            y: pos.y,
                            w: size.map(|s| s.width).unwrap_or(0),
                            h: size.map(|s| s.height).unwrap_or(0),
                        });
                        g.x = pos.x;
                        g.y = pos.y;
                        c.geom_dirty = true;
                    }
                }
                WindowEvent::Resized(size) if tracked(&label) => {
                    if size.width > 0 && size.height > 0 && !window.is_minimized().unwrap_or(false) {
                        let pos = window.outer_position().ok();
                        let mut c = store::lock();
                        let g = c.geom.entry(label).or_insert(store::Geom {
                            x: pos.map(|p| p.x).unwrap_or(0),
                            y: pos.map(|p| p.y).unwrap_or(0),
                            w: size.width,
                            h: size.height,
                        });
                        g.w = size.width;
                        g.h = size.height;
                        c.geom_dirty = true;
                    }
                }
                WindowEvent::Focused(focused) if label.starts_with("board-") => {
                    let mut c = store::lock();
                    if *focused {
                        c.focused_board = Some(label);
                    } else {
                        if c.focused_board.as_deref() == Some(label.as_str()) {
                            c.focused_board = None;
                        }
                        c.last_blur = Some(Instant::now());
                    }
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building Tab Boards")
        .run(|_app, event| match event {
            // The app lives in the tray; it only exits when asked to.
            RunEvent::ExitRequested { api, code, .. } => {
                if code.is_none() {
                    api.prevent_exit();
                }
            }
            RunEvent::Exit => store::save_geom(true),
            _ => {}
        });
}
