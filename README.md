# Tab Boards

Visual boards of browser tabs: dark see-through windows on the desktop, each a grid of
thumbnails you can arrange, select across, and open in the browser you choose.

Windows only today. Tauri 2 (Rust) + Vue 3. Working name.

![The tab list, with the boards listed down its left side](renders/09-real-tab-list-with-boards.png)

![A hand-picked board, in its own window on the desktop](renders/11-board-hand-picked-gold.png)

The desktop app is built. A browser extension is the next pass: capture the current tab
with a hotkey, turn a browser window into a board, real page screenshots as thumbnails.
What has been checked and how, the decisions made along the way and the findings worth
keeping are in [NOTES.md](NOTES.md).

## The model

- **Tab**: the record. Address, title, thumbnail, browser. One address is one tab; a
  trailing slash and ad-tracking parameters are ignored when comparing, everything else counts.
- **Board**: a view of the tab list. Either a **search** board (a saved search; shows
  whatever matches, now and later) or a **hand-picked** board (a set you choose).
  A tab can be on any number of boards. Each board keeps its own order.
- **Browser** belongs to the tab, never to the board. Moving a tab never changes it.
- A board you make is **kept**: closing its window only puts it away, it stays in the
  Boards list (dimmed), and a click there opens it again. The tab list stays open beside
  any number of boards. Only "Copy as hand-picked" on a search board makes a
  **temporary** board, which closing discards unless it is saved first. A board's tabs
  always stay in the tab list.
- **Colour** says which kind a board is: search boards are blue, hand-picked boards are
  gold (top stripe, top bar, outline, and the icon and dot in the tab list's board list).
  A temporary board has a dashed outline. The two colours are `--search` and `--picked`
  at the top of `src\styles.css`.

Search: every word must match the address, title or browser name. `site:yelp` matches
only the site itself, `browser:chrome` only the assigned browser, `-word` leaves out.

## Controls

| | |
|---|---|
| Click a tab, anywhere but its buttons | add it to the selection, or take it out |
| Shift-click | select a range; carry on shift-clicking on another board |
| Square in a tab's top-left corner | open it in its browser (a new tab there) |
| Pencil on a tab's left edge | rename it |
| Red bin on a tab's right edge | under the pointer it opens out into its choices: **Everywhere** (delete from the tab list and every board, with an undo) and, on a hand-picked board, **Off board** (take it off this board only). "Everywhere" lands where the bin was, so a click without moving deletes everywhere |
| Click empty space (between tabs, below them) | end the selection |
| Drag a tab | rearrange, on a board or in the tab list itself; onto another hand-picked board (or its row in the tab list) to **move** it there. Dragged out of a search board or the tab list it is added instead, because those keep their tabs. The move has an undo |
| Drag a link in from a browser: a link on a page, or the icon at the left of the address bar | drop it anywhere on the tab list or a board and it is tracked; on a hand-picked board, or on that board's row in the tab list, it is also placed there. The window says "Drop to add" while the link is over it. A tab pulled off the browser's tab strip cannot be dropped: the browser offers that drag to no other program |
| Ctrl+V | add the link(s) on the clipboard |
| Ctrl+A / Enter / Esc | select all in this window / open the selection / clear |
| Three dots or right-click on a tab | open in, change browser, add to board, rename, retake thumbnail, copy link, remove from board, delete everywhere |
| Browser badge on a tab | change that tab's browser |
| Selection bar | Open (one new window per browser), Open all in, Set browser, Add to board, Remove from board, Delete |
| Edge handle, tray icon, Ctrl+Alt+B | bring every board to the front; again to tuck them away |
| Right-click the edge handle | the tab list |
| **Ctrl+Alt+Shift+B** | quit the app outright (the keyboard way out) |

Delete has an undo instead of a confirmation.

## Run it

```powershell
npm install
npm run tauri dev                 # dev build, live reload
npm run tauri build -- --no-bundle  # release exe at src-tauri\target\release\tab-boards.exe
```

Rust is needed (`rustup`), plus the Microsoft C++ build tools.
Compiles are capped at 4 cores in `src-tauri\.cargo\config.toml`.

Data lives in `%APPDATA%\com.tabboards.app\`: `state.json` (tabs and boards),
`windows.json` (where each window sits), `thumbs\`, `icons\`. `state.bak.json` is the
copy from the last start.

For testing without touching real data or opening real browser windows:

| Variable | Effect |
|---|---|
| `TABBOARDS_DATA_DIR` | use this folder instead of the real data folder |
| `TABBOARDS_DRY_RUN=1` | write what would be launched to `launch.log` instead of launching |

The interface alone, with sample data and no desktop side: `npm run dev`, then
`http://localhost:1420/` (`?view=board&id=b_money`, `?seed=empty`, `?sel=3`).

## Next

- The browser extension: hotkey capture with a real screenshot, a browser window to a
  board, replace a board from a window, thumbnails filled in when a tab is first viewed.
- Selecting by dragging a box.
- Importing an existing list of saved tabs, sync between machines.

Until the extension, a thumbnail is the page's share image if it has one, otherwise a tile
with the site icon. Logged-in pages get the icon tile.

## Layout

```
src\                 the interface (Vue)
  store.js           the model and every change to it
  search.js urls.js  matching, and when two addresses are the same tab
  api.js mock.js     the bridge to the desktop side, and its stand-in for a plain browser
  views\             tab list, board, edge handle
  components\        the grid, selection bar, menus, dialogs, toasts
src-tauri\src\       the desktop side (Rust)
  store.rs           saved state, window positions
  wins.rs            the windows; bring to front, hide
  browsers.rs        which browsers are installed; launching
  meta.rs            title, share image and icon for a pasted link
renders\             screenshots taken while building
NOTES.md             the build diary: checks, decisions, findings
```
