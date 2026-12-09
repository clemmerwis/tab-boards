//! Window management: the tab list, the edge handle, and one frameless
//! see-through window per open board.

use crate::store::{self, Geom};
use std::time::Duration;
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

const BOARD: &str = "board-";

/// True when the saved spot is still on a connected screen (a monitor may be gone).
fn on_screen(win: &WebviewWindow, g: &Geom) -> bool {
    let Ok(monitors) = win.available_monitors() else {
        return true;
    };
    if monitors.is_empty() {
        return true;
    }
    let (px, py) = (g.x + 40, g.y + 16);
    monitors.iter().any(|m| {
        let p = m.position();
        let s = m.size();
        px >= p.x && px < p.x + s.width as i32 && py >= p.y && py < p.y + s.height as i32
    })
}

/// Put a window back where it was left. Returns false when there is nothing usable saved.
fn place(win: &WebviewWindow, label: &str, with_size: bool) -> bool {
    let saved = { store::lock().geom.get(label).copied() };
    let Some(g) = saved else {
        return false;
    };
    if !on_screen(win, &g) {
        return false;
    }
    if with_size && g.w >= 160 && g.h >= 120 {
        let _ = win.set_size(PhysicalSize::new(g.w, g.h));
    }
    let _ = win.set_position(PhysicalPosition::new(g.x, g.y));
    true
}

pub fn create_main(app: &AppHandle) -> tauri::Result<()> {
    let win = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Tab Boards")
        .inner_size(1080.0, 680.0)
        .min_inner_size(700.0, 420.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .visible(false)
        .disable_drag_drop_handler()
        .build()?;
    if !place(&win, "main", true) {
        let _ = win.center();
    }
    win.show()?;
    Ok(())
}

pub fn create_handle(app: &AppHandle) -> tauri::Result<()> {
    let win = WebviewWindowBuilder::new(app, "handle", WebviewUrl::App("index.html?view=handle".into()))
        .title("Tab Boards handle")
        .inner_size(30.0, 78.0)
        // Without an explicit minimum Windows forces a 136px-wide window, most of it
        // an invisible strip that would sit over whatever is at the screen edge.
        .min_inner_size(30.0, 78.0)
        .max_inner_size(30.0, 78.0)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false)
        .visible(false)
        .disable_drag_drop_handler()
        .build()?;
    // Windows creates the window at its own 136px minimum before the limits above
    // are known to it; size it again now that they are.
    let _ = win.set_size(tauri::LogicalSize::new(30.0, 78.0));
    if !place(&win, "handle", false) {
        // Default: right edge of the main screen, halfway down.
        if let Ok(Some(m)) = win.primary_monitor() {
            let (mp, ms) = (m.position(), m.size());
            let size = win.outer_size().unwrap_or(PhysicalSize::new(30, 78));
            let x = mp.x + ms.width as i32 - size.width as i32;
            let y = mp.y + (ms.height as i32 - size.height as i32) / 2;
            let _ = win.set_position(PhysicalPosition::new(x, y));
        }
    }
    win.show()?;
    Ok(())
}

pub fn create_board(app: &AppHandle, id: &str) -> tauri::Result<()> {
    let label = format!("{BOARD}{id}");
    if app.get_webview_window(&label).is_some() {
        return Ok(());
    }
    let n = (app.webview_windows().keys().filter(|l| l.starts_with(BOARD)).count() % 8) as f64;
    let url = WebviewUrl::App(format!("index.html?view=board&id={id}").into());
    let win = WebviewWindowBuilder::new(app, &label, url)
        .title("Board")
        .inner_size(720.0, 470.0)
        .min_inner_size(340.0, 240.0)
        .position(150.0 + 38.0 * n, 110.0 + 38.0 * n)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .skip_taskbar(true)
        .visible(false)
        .disable_drag_drop_handler()
        .build()?;
    place(&win, &label, true);
    win.show()?;
    Ok(())
}

fn boards(app: &AppHandle) -> Vec<WebviewWindow> {
    app.webview_windows()
        .into_iter()
        .filter(|(label, _)| label.starts_with(BOARD))
        .map(|(_, w)| w)
        .collect()
}

/// Make the board windows match the boards the state says are open.
pub async fn reconcile(app: AppHandle) {
    static GATE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _gate = GATE.lock().await;

    let want = store::open_board_ids();
    let have: Vec<String> = app
        .webview_windows()
        .keys()
        .filter(|l| l.starts_with(BOARD))
        .cloned()
        .collect();

    for label in &have {
        let id = &label[BOARD.len()..];
        if !want.iter().any(|w| w == id) {
            if let Some(w) = app.get_webview_window(label) {
                let _ = w.destroy();
            }
        }
    }

    let mut created = false;
    for id in &want {
        if !have.iter().any(|l| &l[BOARD.len()..] == id.as_str()) {
            match create_board(&app, id) {
                Ok(()) => created = true,
                Err(e) => eprintln!("create board {id}: {e}"),
            }
        }
    }

    // Forget where deleted boards used to sit; a closed saved board keeps its spot.
    let existing = store::all_board_ids();
    let was_hidden = {
        let mut c = store::lock();
        let before = c.geom.len();
        c.geom
            .retain(|label, _| !label.starts_with(BOARD) || existing.contains(&label[BOARD.len()..]));
        if c.geom.len() != before {
            c.geom_dirty = true;
        }
        created && std::mem::replace(&mut c.hidden, false)
    };
    // Opening a board while the rest are tucked away brings them all back.
    if was_hidden {
        for w in boards(&app) {
            let _ = w.show();
        }
    }
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        if w.is_minimized().unwrap_or(false) {
            let _ = w.unminimize();
        }
        let _ = w.set_focus();
    }
}

pub fn focus_board(app: &AppHandle, id: &str) {
    if let Some(w) = app.get_webview_window(&format!("{BOARD}{id}")) {
        let _ = w.show();
        if w.is_minimized().unwrap_or(false) {
            let _ = w.unminimize();
        }
        let _ = w.set_focus();
    }
}

/// Lift every board above whatever is in front.
pub fn raise_boards(app: &AppHandle) {
    let wins = boards(app);
    if wins.is_empty() {
        show_main(app);
        return;
    }
    for w in &wins {
        let _ = w.show();
        if w.is_minimized().unwrap_or(false) {
            let _ = w.unminimize();
        }
        // Topmost on, then off: the window ends up above every ordinary window
        // without staying pinned there.
        let _ = w.set_always_on_top(true);
        let _ = w.set_always_on_top(false);
    }
    if let Some(w) = wins.last() {
        let _ = w.set_focus();
    }
    store::lock().hidden = false;
}

pub fn hide_boards(app: &AppHandle) {
    for w in boards(app) {
        let _ = w.hide();
    }
    let mut c = store::lock();
    c.hidden = true;
    c.focused_board = None;
}

/// One control for both directions. If you were just in a board, they tuck away;
/// otherwise (covered by other windows, or hidden) they come forward.
pub fn toggle_boards(app: &AppHandle) {
    let (hidden, active) = {
        let c = store::lock();
        let recent = c
            .last_blur
            .map(|t| t.elapsed() < Duration::from_millis(600))
            .unwrap_or(false);
        (c.hidden, c.focused_board.is_some() || recent)
    };
    if hidden || !active {
        raise_boards(app);
    } else {
        hide_boards(app);
    }
}
