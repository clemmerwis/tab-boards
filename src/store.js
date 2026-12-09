// The model, in one place.
//
//   tab    the record: address, title, thumbnail, browser. One address = one tab.
//   board  a view of the tab list: a saved search ("search") or a hand-picked set ("picked").
//          `items` is the board's own order; for a hand-picked board it is also its membership.
//
// Every window holds the same state. A change is a function applied to a copy and
// sent back with the revision it started from; if another window (or a finished
// thumbnail fetch) got there first, the function simply runs again on the newer copy.

import { shallowRef, computed } from 'vue';
import { invoke, listen, label } from './api.js';
import { prettyTitle } from './urls.js';
import { parseQuery, matchTab } from './search.js';
import { toast, confirmDialog } from './ui.js';

export const state = shallowRef({ v: 1, tabs: [], boards: [], settings: {} });
export const selection = shallowRef({ ids: [], host: null, anchor: null });
export const browsers = shallowRef([]);
let rev = 0;

export const tabsById = computed(() => new Map(state.value.tabs.map((t) => [t.id, t])));
export const browsersById = computed(() => new Map(browsers.value.map((b) => [b.id, b])));
export const selectedSet = computed(() => new Set(selection.value.ids));

/** The browser a newly pasted tab is assigned to. */
export const defaultBrowser = computed(() => {
  const chosen = state.value.settings?.defaultBrowser;
  if (chosen && browsersById.value.has(chosen)) return chosen;
  return browsers.value[0]?.id || 'chrome';
});

export function browserName(id) {
  if (!id) return 'No browser';
  return browsersById.value.get(id)?.name || id[0].toUpperCase() + id.slice(1);
}

function applyState(nextRev, next) {
  if (nextRev <= rev) return;
  rev = nextRev;
  state.value = next;
  // A tab deleted in another window drops out of the selection here too.
  const sel = selection.value;
  if (sel.ids.length) {
    const have = new Set(next.tabs.map((t) => t.id));
    if (sel.ids.some((id) => !have.has(id))) {
      selection.value = { ...sel, ids: sel.ids.filter((id) => have.has(id)) };
    }
  }
}

export async function boot() {
  await listen('state', (p) => applyState(p.rev, p.state));
  await listen('selection', (s) => {
    selection.value = s || { ids: [], host: null, anchor: null };
  });
  await listen('browsers', (list) => {
    browsers.value = list || [];
  });
  const b = await invoke('get_boot');
  browsers.value = b.browsers || [];
  if (b.selection) selection.value = b.selection;
  applyState(b.rev, b.state);
}

/** Apply `fn` to a copy of the state and save it. `fn` may run more than once; return false for "no change". */
export async function commit(fn) {
  for (let attempt = 0; attempt < 6; attempt++) {
    const base = rev;
    const draft = structuredClone(state.value);
    const result = fn(draft);
    if (result === false) return false;
    const res = await invoke('cas_state', { state: draft, rev: base });
    if (res.ok) {
      applyState(res.rev, draft);
      return result ?? true;
    }
    applyState(res.rev, res.state);
  }
  toast('That change could not be saved. Try again.', { kind: 'error' });
  return false;
}

const newId = (prefix) => prefix + Date.now().toString(36) + Math.random().toString(36).slice(2, 6);
const plural = (n, word) => `${n} ${word}${n === 1 ? '' : 's'}`;

// ---- what a board shows ------------------------------------------------------

export function boardTabs(board, st = state.value) {
  if (!board) return [];
  const byId = st === state.value ? tabsById.value : new Map(st.tabs.map((t) => [t.id, t]));
  if (board.kind === 'picked') {
    return board.items.map((id) => byId.get(id)).filter(Boolean);
  }
  const tokens = parseQuery(board.query);
  const matched = st.tabs.filter((t) => matchTab(t, tokens, browserName(t.browser)));
  const isMatch = new Set(matched.map((t) => t.id));
  const placed = new Set(board.items);
  // Tabs arranged by hand keep their spot; a new match joins at the end.
  return [
    ...board.items.filter((id) => isMatch.has(id)).map((id) => byId.get(id)),
    ...matched.filter((t) => !placed.has(t.id)),
  ];
}

function insertIds(board, ids, index) {
  const unique = [...new Set(ids)];
  const moving = new Set(unique);
  const at = index == null ? board.items.length : Math.max(0, Math.min(index, board.items.length));
  const before = board.items.slice(0, at).filter((id) => !moving.has(id)).length;
  const rest = board.items.filter((id) => !moving.has(id));
  rest.splice(before, 0, ...unique);
  board.items = rest;
}

// ---- selection (one set for the whole app) ------------------------------------

export function setSelection(patch) {
  const next = { ...selection.value, ...patch, host: label };
  if (!next.ids.length) next.anchor = null;
  selection.value = next;
  invoke('set_selection', { selection: next });
}

export function clearSelection() {
  if (selection.value.ids.length) setSelection({ ids: [], anchor: null });
}

// ---- tabs ---------------------------------------------------------------------

/**
 * links: [{ url, key }] from urls.js. A link already tracked is reused, never doubled.
 * With a hand-picked `boardId` the tabs are also put on that board at `index`.
 */
export async function addLinks(links, { boardId = null, index = null, browser = null, titles = {} } = {}) {
  let added = [];
  let existing = [];
  let placed = false;
  if (!links.length) return { added, existing, placed };
  await commit((s) => {
    added = [];
    existing = [];
    placed = false;
    const byKey = new Map(s.tabs.map((t) => [t.key, t]));
    const ids = [];
    for (const link of links) {
      let tab = byKey.get(link.key);
      if (tab) {
        existing.push(tab.id);
      } else {
        tab = {
          id: newId('t'),
          url: link.url,
          key: link.key,
          title: titles[link.key] || prettyTitle(link.url),
          titleAuto: true,
          browser: browser || defaultBrowser.value,
          thumb: null,
          thumbKind: null,
          icon: null,
          meta: 'pending',
          addedAt: Date.now(),
        };
        s.tabs.push(tab);
        byKey.set(link.key, tab);
        added.push(tab);
      }
      ids.push(tab.id);
    }
    const board = boardId && s.boards.find((b) => b.id === boardId);
    if (board && board.kind === 'picked') {
      insertIds(board, ids, index);
      placed = true;
    }
    if (!added.length && !placed) return false;
  });
  if (added.length) invoke('fetch_meta', { items: added.map((t) => ({ id: t.id, url: t.url })) });
  return { added, existing, placed };
}

/**
 * Rearrange the tab list by hand. The list shows the newest tab first, which is the
 * stored order backwards (a new tab is appended), so the work is done in shown order
 * and stored back reversed. `displayed` is what the list shows now, maybe narrowed by a
 * search, and `index` a position in it: the tabs go in front of the tab shown there, or
 * after the last one shown.
 */
export function placeInList(ids, index, displayed) {
  return commit((s) => {
    const moving = new Set(ids);
    const shown = [...s.tabs].reverse();
    const byId = new Map(shown.map((t) => [t.id, t]));
    const picked = [...moving].map((id) => byId.get(id)).filter(Boolean);
    if (!picked.length) return false;
    const rest = shown.filter((t) => !moving.has(t.id));
    const stay = displayed.filter((id) => !moving.has(id) && byId.has(id));
    const before = displayed.slice(index).find((id) => !moving.has(id) && byId.has(id));
    let at;
    if (before) at = rest.findIndex((t) => t.id === before);
    else if (stay.length) at = rest.findIndex((t) => t.id === stay[stay.length - 1]) + 1;
    else return false;
    rest.splice(at, 0, ...picked);
    const next = rest.reverse();
    if (next.every((t, i) => t.id === s.tabs[i].id)) return false;
    s.tabs = next;
  });
}

/** Say what an add did, in the window it happened in. */
export function reportAdd({ added, existing, placed }, ctx) {
  const a = added.length;
  const x = existing.length;
  let msg;
  if (a && !x) msg = `Added ${plural(a, 'tab')}`;
  else if (a && x) msg = `Added ${a}, ${x} already tracked`;
  else msg = x > 1 ? `Already tracking those ${x} tabs` : 'Already tracking that tab';
  if (placed && !a) msg += ' · put on this board';
  if (ctx?.kind === 'search' && a) msg += ' to the tab list';
  toast(msg);
}

/** Delete from the tab list and every board, with an undo. */
export async function deleteTabs(ids) {
  const kill = new Set(ids);
  let undo;
  const ok = await commit((s) => {
    undo = { tabs: [], places: [] };
    s.tabs.forEach((t, i) => {
      if (kill.has(t.id)) undo.tabs.push({ i, t });
    });
    if (!undo.tabs.length) return false;
    s.tabs = s.tabs.filter((t) => !kill.has(t.id));
    for (const b of s.boards) {
      b.items.forEach((id, i) => {
        if (kill.has(id)) undo.places.push({ board: b.id, id, i });
      });
      b.items = b.items.filter((id) => !kill.has(id));
    }
  });
  if (!ok) return;
  if (selection.value.ids.some((id) => kill.has(id))) {
    setSelection({ ids: selection.value.ids.filter((id) => !kill.has(id)) });
  }
  toast(`Deleted ${plural(undo.tabs.length, 'tab')} everywhere`, {
    action: 'Undo',
    run: () =>
      commit((s) => {
        const have = new Set(s.tabs.map((t) => t.id));
        for (const { i, t } of undo.tabs) {
          if (!have.has(t.id)) s.tabs.splice(Math.min(i, s.tabs.length), 0, t);
        }
        for (const p of undo.places) {
          const b = s.boards.find((x) => x.id === p.board);
          if (b && !b.items.includes(p.id)) b.items.splice(Math.min(p.i, b.items.length), 0, p.id);
        }
      }),
  });
}

export function setBrowser(ids, browserId) {
  const want = new Set(ids);
  return commit((s) => {
    let changed = false;
    for (const t of s.tabs) {
      if (want.has(t.id) && t.browser !== browserId) {
        t.browser = browserId;
        changed = true;
      }
    }
    return changed ? undefined : false;
  });
}

export function renameTab(id, title) {
  return commit((s) => {
    const t = s.tabs.find((x) => x.id === id);
    if (!t) return false;
    t.title = title;
    t.titleAuto = false;
  });
}

/** Fetch the title, share image and icon again. */
export async function refreshMeta(ids) {
  const want = new Set(ids);
  const items = [];
  await commit((s) => {
    items.length = 0;
    for (const t of s.tabs) {
      if (want.has(t.id)) {
        t.meta = 'pending';
        items.push({ id: t.id, url: t.url });
      }
    }
    return items.length ? undefined : false;
  });
  if (items.length) invoke('fetch_meta', { items });
}

/**
 * Open tabs. Each goes to its own browser unless `browser` overrides that;
 * with `newWindow` every browser involved gets one new window.
 */
export async function openTabs(ids, { browser = null, newWindow = true } = {}) {
  const tabs = ids.map((id) => tabsById.value.get(id)).filter(Boolean);
  if (!tabs.length) return;
  if (tabs.length > 30) {
    const ok = await confirmDialog({
      title: `Open ${tabs.length} tabs?`,
      body: 'That is a lot to start at once.',
      okLabel: 'Open them',
    });
    if (!ok) return;
  }
  const groups = new Map();
  for (const t of tabs) {
    const b = browser || t.browser || defaultBrowser.value;
    if (!groups.has(b)) groups.set(b, []);
    groups.get(b).push(t.url);
  }
  const errors = await invoke('open_groups', {
    groups: [...groups].map(([b, urls]) => ({ browser: b, urls })),
    newWindow,
  });
  for (const e of errors || []) toast(e, { kind: 'error' });
}

// ---- boards -------------------------------------------------------------------

/**
 * A board you make is kept: closing its window only puts it away, and it stays in the
 * Boards list. Pass saved: false for a temporary one, which closing discards (only
 * "Copy as hand-picked" does).
 */
export async function createBoard({ name, kind, query = '', items = [], saved = true }) {
  const id = newId('b');
  await commit((s) => {
    if (s.boards.some((b) => b.id === id)) return;
    s.boards.push({
      id,
      name,
      kind,
      query,
      items: [...items],
      saved: kind === 'search' || saved,
      open: true,
      createdAt: Date.now(),
    });
  });
  return id;
}

function patchBoard(id, fn) {
  return commit((s) => {
    const b = s.boards.find((x) => x.id === id);
    if (!b) return false;
    return fn(b, s);
  });
}

export const renameBoard = (id, name) => patchBoard(id, (b) => void (b.name = name));
export const setBoardQuery = (id, query) => patchBoard(id, (b) => void (b.query = query));
export const saveBoard = (id) => patchBoard(id, (b) => void (b.saved = true));

export function openBoard(id) {
  const b = state.value.boards.find((x) => x.id === id);
  if (!b) return;
  if (b.open) return invoke('focus_board', { id });
  return patchBoard(id, (x) => void (x.open = true));
}

/** Closing puts a saved board away; a temporary one is gone. Its tabs stay in the tab list. */
export function closeBoard(id) {
  return commit((s) => {
    const b = s.boards.find((x) => x.id === id);
    if (!b) return false;
    if (b.saved) b.open = false;
    else s.boards = s.boards.filter((x) => x.id !== id);
  });
}

/** Returns a function that puts the board back, or null if there was nothing to delete. */
export async function deleteBoard(id) {
  let removed = null;
  let at = 0;
  const ok = await commit((s) => {
    at = s.boards.findIndex((x) => x.id === id);
    if (at < 0) return false;
    removed = s.boards[at];
    s.boards.splice(at, 1);
  });
  if (!ok) return null;
  return () =>
    commit((s) => {
      if (s.boards.some((x) => x.id === removed.id)) return false;
      s.boards.splice(Math.min(at, s.boards.length), 0, { ...removed, open: false });
    });
}

export function duplicateBoard(id) {
  const b = state.value.boards.find((x) => x.id === id);
  if (!b) return null;
  return createBoard({ name: `${b.name} copy`, kind: b.kind, query: b.query, items: b.items });
}

/** Freeze what a search board shows right now into a new hand-picked board. The search board stays. */
export function copyAsPicked(id) {
  const b = state.value.boards.find((x) => x.id === id);
  if (!b) return null;
  // The one temporary kind: a working copy to trim and open, kept only if he saves it.
  return createBoard({ name: `${b.name} (picked)`, kind: 'picked', items: boardTabs(b).map((t) => t.id), saved: false });
}

/**
 * Put tabs at a position on a board. `displayed` is the order the board shows now,
 * so `index` means what the user saw. On a search board this only rearranges.
 */
export function placeOnBoard(boardId, ids, index, displayed = null) {
  return patchBoard(boardId, (b) => {
    if (b.kind === 'search') {
      if (displayed) b.items = [...displayed];
      const shown = new Set(b.items);
      insertIds(b, ids.filter((id) => shown.has(id)), index);
    } else {
      insertIds(b, ids, index);
    }
  });
}

export function addToBoard(boardId, ids) {
  return placeOnBoard(boardId, ids, null);
}

/**
 * Drop tabs onto a hand-picked board at `index` (null means the end).
 * Dragged out of another hand-picked board they move: they leave that board.
 * Dragged out of a search board or the tab list they are added, because those
 * go on showing every tab that matches.
 * Resolves to { moved, fromName, undo }, or null when nothing was done.
 */
export async function dropOnBoard(boardId, ids, index, fromId = null) {
  let added = [];
  let places = [];
  let fromName = '';
  let leftId = null;
  const ok = await commit((s) => {
    const to = s.boards.find((x) => x.id === boardId);
    if (!to || to.kind !== 'picked') return false;
    const from = fromId && fromId !== boardId ? s.boards.find((x) => x.id === fromId) : null;
    const leaving = from && from.kind === 'picked' ? from : null;
    const had = new Set(to.items);
    added = [...new Set(ids)].filter((id) => !had.has(id));
    insertIds(to, ids, index);
    places = [];
    fromName = '';
    leftId = null;
    if (leaving) {
      const gone = new Set(ids);
      leaving.items.forEach((id, i) => {
        if (gone.has(id)) places.push({ id, i });
      });
      if (places.length) {
        leaving.items = leaving.items.filter((id) => !gone.has(id));
        fromName = leaving.name;
        leftId = leaving.id;
      }
    }
  });
  if (!ok) return null;
  const undo = () =>
    commit((s) => {
      const to = s.boards.find((x) => x.id === boardId);
      const from = leftId && s.boards.find((x) => x.id === leftId);
      const drop = new Set(added);
      if (to) to.items = to.items.filter((id) => !drop.has(id));
      if (from) {
        for (const p of places) {
          if (!from.items.includes(p.id)) from.items.splice(Math.min(p.i, from.items.length), 0, p.id);
        }
      }
    });
  return { moved: places.length, fromName, undo };
}

export function removeFromBoard(boardId, ids) {
  const gone = new Set(ids);
  return patchBoard(boardId, (b) => {
    if (b.kind !== 'picked') return false;
    const next = b.items.filter((id) => !gone.has(id));
    if (next.length === b.items.length) return false;
    b.items = next;
  });
}

export function setSetting(key, value) {
  return commit((s) => {
    s.settings = { ...(s.settings || {}), [key]: value };
  });
}
