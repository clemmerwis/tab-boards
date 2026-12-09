<script setup>
// One board: a dark see-through window of thumbnails.

import { computed, onBeforeUnmount, onMounted } from 'vue';
import { boardId, label, listen, invoke, win } from '../api.js';
import {
  state,
  selection,
  browsers,
  boardTabs,
  clearSelection,
  setSelection,
  openTabs,
  closeBoard,
  deleteBoard,
  renameBoard,
  setBoardQuery,
  saveBoard,
  duplicateBoard,
  copyAsPicked,
} from '../store.js';
import { openMenu, rectOf, ask, confirmDialog } from '../ui.js';
import { useViewKeys } from '../keys.js';
import { useLinkDrop } from '../drops.js';
import Icon from '../components/Icon.vue';
import TabGrid from '../components/TabGrid.vue';
import ActionBar from '../components/ActionBar.vue';

const board = computed(() => state.value.boards.find((b) => b.id === boardId));
const tabs = computed(() => boardTabs(board.value));
const ctx = computed(() => ({ kind: board.value?.kind || 'picked', boardId }));
const linkOver = useLinkDrop(() => ctx.value);

useViewKeys(
  () => tabs.value,
  () => ctx.value,
);

function dragBar(e) {
  if (e.button === 0 && !e.target.closest('button, input')) win.dragOnMove(e);
}

function close() {
  if (selection.value.host === label) clearSelection();
  closeBoard(boardId);
}

// Alt+F4 on a board means the same as its close button.
let off = null;
onMounted(async () => {
  off = await listen('close-requested', (which) => {
    if (which === label) close();
  });
});
onBeforeUnmount(() => off?.());

const openAll = () => openTabs(tabs.value.map((t) => t.id));

async function rename() {
  const name = await ask({ title: 'Rename board', value: board.value.name, okLabel: 'Rename' });
  if (name && name.trim()) renameBoard(boardId, name.trim());
}

async function editQuery() {
  const query = await ask({
    title: 'Search for this board',
    value: board.value.query,
    placeholder: 'yelp     site:stripe     browser:chrome',
    okLabel: 'Apply',
    help: 'Every word must match. site: matches only the site, browser: only the assigned browser.',
  });
  if (query !== null) setBoardQuery(boardId, query.trim());
}

async function remove() {
  const b = board.value;
  if (b.saved) {
    const ok = await confirmDialog({
      title: `Delete board "${b.name}"?`,
      body: 'Its tabs stay in the tab list.',
      okLabel: 'Delete',
      danger: true,
    });
    if (!ok) return;
  }
  if (selection.value.host === label) clearSelection();
  deleteBoard(boardId);
}

function onDoubleClick(e) {
  if (!e.target.closest('button')) rename();
}

function boardMenu(e) {
  const b = board.value;
  const ids = tabs.value.map((t) => t.id);
  openMenu(rectOf(e.currentTarget, { alignRight: true }), [
    { label: 'Open all', icon: 'play', hint: String(ids.length), action: openAll },
    {
      label: 'Open all in',
      icon: 'globe',
      children: browsers.value.map((x) => ({
        label: x.name,
        browser: x.id,
        action: () => openTabs(ids, { browser: x.id }),
      })),
    },
    { label: 'Select all', icon: 'check', hint: 'Ctrl+A', action: () => setSelection({ ids, anchor: null }) },
    { sep: true },
    { label: 'Rename', icon: 'pencil', action: rename },
    ...(b.kind === 'search'
      ? [
          { label: 'Change search', icon: 'search', action: editQuery },
          { label: 'Copy as hand-picked', icon: 'grid', action: () => copyAsPicked(boardId) },
        ]
      : []),
    { label: 'Duplicate', icon: 'copy', action: () => duplicateBoard(boardId) },
    ...(b.saved ? [] : [{ label: 'Save board', icon: 'save', action: () => saveBoard(boardId) }]),
    { label: 'Tab list', icon: 'window', action: () => invoke('show_main') },
    { sep: true },
    { label: 'Delete board', icon: 'trash', danger: true, action: remove },
  ]);
}
</script>

<template>
  <div v-if="board" class="frame board" :class="['k-' + board.kind, { temp: !board.saved }]">
    <header class="bar" @mousedown="dragBar" @dblclick="onDoubleClick">
      <Icon class="kind" :name="board.kind === 'search' ? 'filter' : 'grid'" :size="15" />
      <span class="name" title="Double-click to rename">{{ board.name }}</span>
      <button v-if="board.kind === 'search'" class="query" title="Change search" @click="editQuery">
        <Icon name="search" :size="12" /><span>{{ board.query || 'everything' }}</span>
      </button>
      <span class="count">{{ tabs.length }}</span>
      <span class="grow" />
      <button
        v-if="!board.saved"
        class="pill"
        title="Temporary: closing this board discards it. Click to keep it."
        @click="saveBoard(boardId)"
      >
        <Icon name="save" :size="13" />Temporary · Save
      </button>
      <button class="iconbtn" title="Open all, each tab in its own browser" @click="openAll"><Icon name="play" /></button>
      <button class="iconbtn" title="Board menu" @click="boardMenu"><Icon name="dots" /></button>
      <button class="iconbtn" :title="board.saved ? 'Close (reopen from the tab list)' : 'Close and discard'" @click="close">
        <Icon name="x" />
      </button>
    </header>

    <TabGrid
      :tabs="tabs"
      :ctx="ctx"
      :empty="board.kind === 'search' ? 'No tabs match this search' : 'Nothing on this board yet'"
      :empty-hint="
        board.kind === 'search'
          ? 'Tabs that match later show up here on their own.'
          : 'Drag tabs in from the tab list or another board, or paste a link (Ctrl+V). From a browser, drag the icon at the left of its address bar.'
      "
    />
    <ActionBar :ctx="ctx" />
    <div v-if="linkOver" class="dropcue">
      <span><Icon name="link" :size="17" />{{ board.kind === 'picked' ? 'Drop to add to this board' : 'Drop to add to the tab list' }}</span>
    </div>
    <!-- A cue only. Resizing is done by Windows itself at the window's edges and corners. -->
    <div class="grip" />
  </div>
</template>
