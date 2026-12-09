<script setup>
// One bar for whatever is selected, across every board. It shows in the window
// where the selection was last touched.

import { computed } from 'vue';
import { label } from '../api.js';
import {
  state,
  selection,
  tabsById,
  browsers,
  browserName,
  clearSelection,
  openTabs,
  setBrowser,
  addToBoard,
  removeFromBoard,
  deleteTabs,
  createBoard,
} from '../store.js';
import { openMenu, rectOf, toast } from '../ui.js';
import Icon from './Icon.vue';
import BrowserBadge from './BrowserBadge.vue';

const props = defineProps({ ctx: { type: Object, required: true } });

const ids = computed(() => selection.value.ids);
const show = computed(() => ids.value.length > 0 && selection.value.host === label);

/** How the selection splits across browsers: [[browserId, count], ...] */
const mix = computed(() => {
  const m = new Map();
  for (const id of ids.value) {
    const b = tabsById.value.get(id)?.browser;
    if (b) m.set(b, (m.get(b) || 0) + 1);
  }
  return [...m];
});

const openTitle = computed(() =>
  mix.value.length > 1
    ? `Opens ${mix.value.length} new windows: ` + mix.value.map(([b, n]) => `${n} in ${browserName(b)}`).join(', ')
    : 'Opens one new window',
);

const up = (e) => rectOf(e.currentTarget, { up: true });

function openIn(e) {
  openMenu(
    up(e),
    browsers.value.map((b) => ({
      label: b.name,
      browser: b.id,
      action: () => openTabs(ids.value, { browser: b.id }),
    })),
  );
}

function setIn(e) {
  openMenu(
    up(e),
    browsers.value.map((b) => ({
      label: b.name,
      browser: b.id,
      action: async () => {
        const n = ids.value.length;
        await setBrowser(ids.value, b.id);
        toast(`${n} tab${n === 1 ? '' : 's'} set to ${b.name}`);
      },
    })),
  );
}

function addTo(e) {
  const chosen = [...ids.value];
  const picked = state.value.boards.filter((b) => b.kind === 'picked' && b.id !== props.ctx.boardId);
  openMenu(up(e), [
    ...picked.map((b) => ({
      label: b.name,
      icon: 'grid',
      hint: b.saved ? '' : 'temporary',
      action: async () => {
        await addToBoard(b.id, chosen);
        toast(`Added to ${b.name}`);
      },
    })),
    ...(picked.length ? [{ sep: true }] : []),
    { label: 'New board', icon: 'plus', action: () => createBoard({ name: 'New board', kind: 'picked', items: chosen }) },
  ]);
}

function remove() {
  removeFromBoard(props.ctx.boardId, ids.value);
}
</script>

<template>
  <Transition name="abar">
    <div v-if="show" class="abar">
      <div class="abar-n">
        <b>{{ ids.length }}</b> selected
        <span v-for="[b, n] in mix" :key="b" class="mix" :title="browserName(b)">
          <BrowserBadge :id="b" :size="14" />{{ n }}
        </span>
      </div>
      <button class="btn primary" :title="openTitle" @click="openTabs(ids)"><Icon name="play" :size="13" />Open</button>
      <button class="btn" title="Open every selected tab in one browser" @click="openIn">
        Open all in<Icon name="chevD" :size="12" />
      </button>
      <button class="btn" title="Change which browser these tabs belong to" @click="setIn">
        Set browser<Icon name="chevD" :size="12" />
      </button>
      <button class="btn" @click="addTo">Add to board<Icon name="chevD" :size="12" /></button>
      <button v-if="ctx.kind === 'picked'" class="btn" title="Takes them off this board only" @click="remove">
        Remove from board
      </button>
      <button class="btn danger" title="Delete everywhere" @click="deleteTabs(ids)"><Icon name="trash" :size="14" /></button>
      <button class="iconbtn" title="Clear selection (Esc)" @click="clearSelection"><Icon name="x" :size="14" /></button>
    </div>
  </Transition>
</template>
