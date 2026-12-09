# Tab Boards: working notes

The build diary: what has been checked and how, decisions made along the way, and
findings worth keeping. What the app is and how to use it: [README.md](README.md).

## State (2026-12-08)

Pass 1 (the app) is written. Pass 2 (the browser extension) is not started.

Checked on this PC by driving the real app's own windows (28 of 28 checks, `renders\05`–`09`):
adding links and not doubling them, titles and share images, both board kinds each in
its own window, range and cross-window selection, set browser, open split by browser and
"open all in", rearranging by drag, drops, save, copy as hand-picked, temporary boards
closing for good, delete and undo, boards reopening where they were left, show and hide.

Not yet tried, because each needs a real hand on the mouse or keyboard, or opens real
browser windows:

- moving a board by its top bar with the real mouse (only the "a click must not move it" half is checked)
- dragging a tab from one window to another (the drop itself is checked; the hand-off between windows is not)
- a real browser launch (checked as the exact command lines, in dry-run)
- the tray icon and the two hotkeys (they registered without error)

Sites that refuse automated requests (Yelp) give no title or picture until pass 2; a
logged-in page gives its login page's title (Stripe dashboard).

Changed 2026-12-09, on Chris's review: a drag between hand-picked boards now moves the
tab; the two kinds of board have their own colour; a click on a tab selects it, with an
open square in its top-left corner and a red bin on its right edge. Checked in the
plain-browser stand-in only (12 of 12 and 12 of 12 checks, `renders\10`–`16`); the release
exe was rebuilt but the real windows were not launched by me for these.

Also 2026-12-09, after Chris reported that dragging in from Chrome did not work: a
dropped link is now taken anywhere in the window (it used to count only on the tabs
area), sources that offer "link" and nothing else are accepted, the window shows "Drop to
add" during the drag, and anything not taken is refused so a stray link can never load in
the app's own window (`src\drops.js`, `src\main.js`). Checked by replaying a drag at the
browser-engine level in the stand-in (11 of 11). Chris then confirmed it by hand in the
real app: dragging the icon at the left of Chrome's address bar onto the window adds the
tab. What failed for him at first was dragging the tab's own favicon, which tears the tab
off into a new Chrome window and can never be dropped on another program.

Later the same day, on Chris's asks: a rename pencil on a tab's left edge, the bin opening
out into "Off board" and "Everywhere", a click on empty space ending the selection, and
rearranging the tab list by dragging. Checked in the stand-in, the rearranging with real
mouse drags there (19 of 19, `renders\19`–`23`). Not yet tried by hand in the real app.

One build that day hid every open board's row in the board column: the tile's open
button was given the class `open`, which `.brow.open` rows also carry. Class names in
`src\styles.css` are global, so a new one must be a name nothing else uses (it is
`launch` now).

Rebuilding while the app is open: Windows will not overwrite a running exe, but it can be
renamed. Rename `src-tauri\target\release\tab-boards.exe` to `tab-boards.running.exe`,
build (`npx tauri build --no-bundle`), then quit and reopen the app to get the new one.

## Decisions made while building (easy to flip)

- Dragging a tab from one hand-picked board to another **moves** it: it leaves the first
  board. Dragged out of a search board or the tab list it is added, and stays where it
  came from. Chris's call, 2026-12-09 (it first added in every case). To have a tab on two
  hand-picked boards, use "Add to board" in the tab's menu or the selection bar.
- With several tabs selected across boards, a drag moves the ones that were on the board
  the drag started from; the others are added.
- Dropping tabs on a search board does nothing but explain; use "Copy as hand-picked".
- Opening one tab (the square in its corner) opens a new tab in the browser's current
  window. Opening a selection or a whole board opens new windows. Confirmed by Chris, 2026-12-09.
- A plain click on a tab selects it; opening is the square in the top-left corner, and a
  red bin on the right edge deletes everywhere. Chris's call, 2026-12-09 (a click used to
  open, with a tick circle for selecting). The square, the bin and the three dots show
  when the pointer is on the tab.
- A pasted link takes the "New tabs" browser chosen in the tab list.
- Browser badges are each browser's own icon, read from its installed program, so the
  app ships nobody's logo.
- The tab list shows the newest tab first and can be rearranged by dragging (Chris asked
  for it 2026-12-09; it first had no hand order). A new tab always joins at the top. The
  order is the order of `tabs` in `state.json`, stored oldest first and shown backwards
  (`placeInList` in `src\store.js`). A search board with no hand order of its own lists
  its matches oldest first.

- A board you make is kept. Until 2026-12-09 every new hand-picked board started
  temporary; Chris made one, closed it and it was gone. Only "Copy as hand-picked" makes
  a temporary board now.
- "Pass 2" in these notes is the browser extension (the README's "Next"). The import
  meant there is from `chrome-tabs-manager\tabs.md`, the list his `/tabs` commands keep.

## Findings

- **A window move must never start after the mouse button is up (2026-12-08).** The
  first version started a move on mousedown in a window's top bar. The request reaches
  Windows a moment later; after a plain click the button was already up, Windows picked
  the window up anyway, it stuck to the cursor, and every further click landed on it and
  picked it up again. From the outside: the mouse moves, nothing can be clicked.
  Now a move is only requested after real mouse movement with the button held
  (`win.dragOnMove` in `src\api.js`) and the desktop side checks the button again at that
  instant (`start_drag` in `src-tauri\src\main.rs`). Do not replace either with
  `startDragging()` on mousedown or with `data-tauri-drag-region`, which works the same way.
  This is the cause the evidence points to. The old failure was not reproduced on
  purpose; what is checked is that a click and a press-move-release on the top bar, with
  no real button held, leave the window where it is with no move running, and that the
  app owns no screen area outside its visible windows.
- **Windows forces a 136px minimum width** on a window with no explicit minimum, even a
  frameless one. The edge handle sets its own minimum and maximum for that reason.
- Resizing a frameless window is done by Windows at the edges; the corner mark on a
  board is only a cue.
- Never call a window function while holding the store lock (`src-tauri\src\store.rs`):
  the main thread takes that lock inside window events.
