<script setup>
// The tab list: every tracked tab, newest first, plus the list of boards.

import { computed, onMounted, ref } from 'vue';
import { invoke, win } from '../api.js';
import {
  state,
  browsers,
  defaultBrowser,
  browserName,
  boardTabs,
  addLinks,
  reportAdd,
  createBoard,
  openBoard,
  closeBoard,
  deleteBoard,
  renameBoard,
  duplicateBoard,
  copyAsPicked,
  saveBoard,
  dropOnBoard,
  setSetting,
} from '../store.js';
import { parseQuery, matchTab } from '../search.js';
import { extractLinks } from '../urls.js';
import { toast, openMenu, rectOf, pointAt, ask } from '../ui.js';
import { useViewKeys } from '../keys.js';
import { useLinkDrop, dragKind, acceptLinks, dropLinks } from '../drops.js';
import Icon from '../components/Icon.vue';
import BrowserBadge from '../components/BrowserBadge.vue';
import TabGrid from '../components/TabGrid.vue';
import ActionBar from '../components/ActionBar.vue';

const MIME = 'application/x-tabboards';
const MIME_MOVE = 'application/x-tabboards-move';
const ctx = { kind: 'main', boardId: null };
const linkOver = useLinkDrop(() => ctx);
const q = ref('');
const linkText = ref('');
const overBoard = ref(null);

const list = computed(() => {
  const tokens = parseQuery(q.value);
  // Stored oldest first (a new tab is appended), shown newest first. Dragging rearranges it (placeInList).
  const all = [...state.value.tabs].reverse();
  return tokens.length ? all.filter((t) => matchTab(t, tokens, browserName(t.browser))) : all;
});

const counts = computed(() => new Map(state.value.boards.map((b) => [b.id, boardTabs(b).length])));

useViewKeys(
  () => list.value,
  () => ctx,
);

onMounted(() => {
  // A fetch cut short by quitting is picked up again.
  const pending = state.value.tabs.filter((t) => t.meta === 'pending').map((t) => ({ id: t.id, url: t.url }));
  if (pending.length) invoke('fetch_meta', { items: pending });
});

function dragBar(e) {
  if (e.button === 0 && !e.target.closest('button, input, .nodrag')) win.dragOnMove(e);
}

async function addLink() {
  const links = extractLinks(linkText.value);
  if (!links.length) {
    toast("That doesn't look like a link");
    return;
  }
  linkText.value = '';
  reportAdd(await addLinks(links), ctx);
}

async function saveSearch() {
  const query = q.value.trim();
  if (query) await createBoard({ name: query, kind: 'search', query });
}

async function newPicked() {
  const name = await ask({
    title: 'New hand-picked board',
    placeholder: 'Board name',
    okLabel: 'Create',
    help: 'Closing its window only puts it away. It stays in the Boards list; click it there to open it again.',
  });
  if (name === null) return;
  await createBoard({ name: name.trim() || 'New board', kind: 'picked' });
}

async function newSearch() {
  const query = await ask({
    title: 'New search board',
    placeholder: 'yelp     site:stripe     browser:chrome',
    okLabel: 'Create',
    help: 'Shows every tab that matches, now and later. Several words narrow it.',
  });
  if (query === null || !query.trim()) return;
  await createBoard({ name: query.trim(), kind: 'search', query: query.trim() });
}

async function rename(b) {
  const name = await ask({ title: 'Rename board', value: b.name, okLabel: 'Rename' });
  if (name && name.trim()) renameBoard(b.id, name.trim());
}

async function removeBoard(b) {
  const undo = await deleteBoard(b.id);
  if (undo) toast(`Deleted board "${b.name}"`, { action: 'Undo', run: undo });
}

function boardMenu(e, b, atPointer) {
  openMenu(atPointer ? pointAt(e) : rectOf(e.currentTarget, { alignRight: true }), [
    b.open
      ? { label: b.saved ? 'Close' : 'Close and discard', icon: 'x', action: () => closeBoard(b.id) }
      : { label: 'Open', icon: 'window', action: () => openBoard(b.id) },
    { label: 'Rename', icon: 'pencil', action: () => rename(b) },
    ...(b.kind === 'search' ? [{ label: 'Copy as hand-picked', icon: 'grid', action: () => copyAsPicked(b.id) }] : []),
    { label: 'Duplicate', icon: 'copy', action: () => duplicateBoard(b.id) },
    ...(b.saved ? [] : [{ label: 'Save board', icon: 'save', action: () => saveBoard(b.id) }]),
    { sep: true },
    { label: 'Delete board', icon: 'trash', danger: true, action: () => removeBoard(b) },
  ]);
}

function browserMenu(e) {
  openMenu(
    rectOf(e.currentTarget),
    browsers.value.map((b) => ({
      label: b.name,
      browser: b.id,
      checked: b.id === defaultBrowser.value,
      action: () => setSetting('defaultBrowser', b.id),
    })),
  );
}

function settingsMenu(e) {
  const current = Number(state.value.settings?.opacity) || 0.92;
  const levels = [
    ['Solid', 1],
    ['Slightly see-through', 0.92],
    ['See-through', 0.82],
    ['Very see-through', 0.7],
  ];
  openMenu(rectOf(e.currentTarget, { alignRight: true }), [
    {
      label: 'Board background',
      icon: 'sliders',
      children: levels.map(([label, v]) => ({
        label,
        checked: Math.abs(current - v) < 0.01,
        action: () => setSetting('opacity', v),
      })),
    },
    { label: 'Show boards', icon: 'window', hint: 'Ctrl+Alt+B', action: () => invoke('raise_boards') },
    { label: 'Hide boards', icon: 'minus', action: () => invoke('hide_boards') },
    { sep: true },
    { label: 'Quit Tab Boards', icon: 'power', action: () => invoke('quit_app') },
  ]);
}

// Dropping tabs on a hand-picked board's row puts them on that board.
function rowOver(e, b) {
  const kind = dragKind(e);
  if (b.kind !== 'picked' || !kind) return;
  if (kind === 'links') {
    acceptLinks(e);
  } else {
    e.preventDefault();
    e.dataTransfer.dropEffect = [...e.dataTransfer.types].includes(MIME_MOVE) ? 'move' : 'copy';
  }
  overBoard.value = b.id;
}

async function rowDrop(e, b) {
  overBoard.value = null;
  const kind = dragKind(e);
  if (b.kind !== 'picked' || !kind) return;
  e.preventDefault();
  // A link from another program, dropped on a board's row: track it and put it on that board.
  if (kind === 'links') return dropLinks(e.dataTransfer, { kind: 'picked', boardId: b.id });
  let payload = null;
  try {
    payload = JSON.parse(e.dataTransfer.getData(MIME));
  } catch {
    payload = null;
  }
  if (!payload?.ids?.length) payload = await invoke('get_drag');
  if (!payload?.ids?.length) return;
  if (payload.from === b.id) return;
  // Out of another hand-picked board the tabs move; out of a search board or the tab list they are added.
  const res = await dropOnBoard(b.id, payload.ids, null, payload.from);
  if (!res) return;
  toast(res.moved ? `Moved to ${b.name} from ${res.fromName}` : `Added to ${b.name}`, { action: 'Undo', run: res.undo });
}
</script>

<template>
  <div class="frame main">
    <header class="bar" @mousedown="dragBar">
      <div class="brand"><Icon name="grid" :size="16" />Tab Boards</div>
      <label class="field-wrap search">
        <Icon name="search" :size="14" />
        <input v-model="q" placeholder="Search tabs   (yelp, site:stripe, browser:chrome)" spellcheck="false" />
        <button v-if="q.trim()" class="mini" title="Keep this search as a board" @click.prevent="saveSearch">Save as board</button>
      </label>
      <label class="field-wrap add">
        <Icon name="link" :size="14" />
        <input v-model="linkText" placeholder="Paste a link, press Enter" spellcheck="false" @keydown.enter="addLink" />
      </label>
      <button class="chip" title="The browser a pasted link is assigned to" @click="browserMenu">
        New tabs<BrowserBadge :id="defaultBrowser" :size="15" />{{ browserName(defaultBrowser) }}<Icon name="chevD" :size="12" />
      </button>
      <span class="grow" />
      <button class="iconbtn" title="Settings" @click="settingsMenu"><Icon name="sliders" /></button>
      <button class="iconbtn" title="Minimize" @click="win.minimize()"><Icon name="minus" /></button>
      <button
        class="iconbtn"
        title="Close the tab list. Boards stay; reopen it from the edge handle (right-click) or the tray."
        @click="invoke('hide_main')"
      >
        <Icon name="x" />
      </button>
    </header>

    <div class="split">
      <aside class="side">
        <div class="side-h">Boards</div>
        <div class="side-new">
          <button class="btn k-picked" title="A set you choose by hand" @click="newPicked"><Icon name="plus" :size="13" />Hand-picked</button>
          <button class="btn k-search" title="A saved search" @click="newSearch"><Icon name="plus" :size="13" />Search</button>
        </div>
        <div class="blist">
          <div
            v-for="b in state.boards"
            :key="b.id"
            class="brow"
            :class="['k-' + b.kind, { open: b.open, over: overBoard === b.id }]"
            :title="b.kind === 'search' ? 'Search: ' + (b.query || 'everything') : 'Hand-picked board'"
            @click="openBoard(b.id)"
            @contextmenu.prevent="boardMenu($event, b, true)"
            @dragover="rowOver($event, b)"
            @dragleave="overBoard = null"
            @drop="rowDrop($event, b)"
          >
            <Icon class="kind" :name="b.kind === 'search' ? 'filter' : 'grid'" :size="14" />
            <span class="bname">{{ b.name }}</span>
            <span v-if="!b.saved" class="btag">temp</span>
            <span class="bcount">{{ counts.get(b.id) }}</span>
            <span class="bdot" :class="{ on: b.open }" :title="b.open ? 'Open' : 'Closed'" />
            <button class="iconbtn" title="Board menu" @click.stop="boardMenu($event, b, false)"><Icon name="dots" :size="14" /></button>
          </div>
          <div v-if="!state.boards.length" class="side-empty">
            No boards yet. Make one above, or search and choose "Save as board".
          </div>
        </div>
        <div class="side-foot">Ctrl+Alt+B or the edge handle brings every board to the front.</div>
      </aside>

      <section class="content">
        <div class="content-h">
          <template v-if="q.trim()">{{ list.length }} of {{ state.tabs.length }} tabs match</template>
          <template v-else>All tabs · {{ state.tabs.length }}</template>
        </div>
        <TabGrid
          :tabs="list"
          :ctx="ctx"
          :empty="q.trim() ? 'No tabs match that search' : 'No tabs yet'"
          :empty-hint="
            q.trim()
              ? ''
              : 'Paste a link (Ctrl+V), or drag in the icon at the left of the address bar in your browser. Dragging the tab itself does not work: browsers keep that to themselves.'
          "
        />
        <ActionBar :ctx="ctx" />
      </section>
    </div>
    <div v-if="linkOver" class="dropcue"><span><Icon name="link" :size="17" />Drop to add</span></div>
  </div>
</template>
