<script setup>
// The grid of thumbnails. Used by the tab list (ctx.kind "main") and by both kinds of board.
//
//   click               add or remove the tab from the selection
//   shift-click         select a range (and carry on, on another board)
//   top-left square     open the tab in its browser
//   pencil, left edge   rename the tab
//   red bin, right edge opens out into "Off board" (hand-picked boards) and "Everywhere" (with an undo)
//   click empty space   end the selection
//   drag                also rearranges the tab list itself
//   drag                rearrange on a board; onto another hand-picked board to move it there
//                       (out of a search board or the tab list it is added: those keep their tabs)
//   drop a link         from a browser page or its address bar: track it (and place it, on a hand-picked board)

import { computed, ref } from 'vue';
import { invoke, fileUrl } from '../api.js';
import {
  state,
  selection,
  selectedSet,
  tabsById,
  browsers,
  browserName,
  setSelection,
  clearSelection,
  placeInList,
  openTabs,
  placeOnBoard,
  dropOnBoard,
  addToBoard,
  removeFromBoard,
  deleteTabs,
  setBrowser,
  renameTab,
  refreshMeta,
  createBoard,
} from '../store.js';
import { hostOf } from '../urls.js';
import { dragKind, acceptLinks, dropLinks } from '../drops.js';
import { toast, openMenu, rectOf, pointAt, ask } from '../ui.js';
import Icon from './Icon.vue';
import BrowserBadge from './BrowserBadge.vue';

const props = defineProps({
  tabs: { type: Array, required: true },
  /** { kind: 'main' | 'search' | 'picked', boardId } */
  ctx: { type: Object, required: true },
  empty: { type: String, default: '' },
  emptyHint: { type: String, default: '' },
});

const MIME = 'application/x-tabboards';
const MIME_MOVE = 'application/x-tabboards-move';
const here = computed(() => props.ctx.boardId || 'main');
const gridEl = ref(null);
const mark = ref(null); // drop indicator: { i, side }
const dropAt = ref(null);
const dragging = ref(null); // ids being dragged out of this window
const broken = ref(new Set()); // pictures that failed to load

const hasShot = (tab) => !!tab.thumb && !broken.value.has(tab.thumb);
const hasIcon = (tab) => !!tab.icon && !broken.value.has(tab.icon);
function markBroken(src) {
  broken.value = new Set(broken.value).add(src);
}

function hue(tab) {
  const host = hostOf(tab.url);
  let h = 0;
  for (let i = 0; i < host.length; i++) h = (h * 31 + host.charCodeAt(i)) % 360;
  return h;
}
const tint = (tab) => ({
  background: `linear-gradient(145deg, hsl(${hue(tab)} 34% 19%), hsl(${(hue(tab) + 34) % 360} 30% 11%))`,
});
const letter = (tab) => (hostOf(tab.url)[0] || '?').toUpperCase();

// ---- click and select ---------------------------------------------------------

function toggle(tab) {
  const ids = new Set(selection.value.ids);
  if (ids.has(tab.id)) ids.delete(tab.id);
  else ids.add(tab.id);
  setSelection({ ids: [...ids], anchor: { ctx: here.value, id: tab.id } });
}

function range(tab, i) {
  const sel = selection.value;
  const ids = new Set(sel.ids);
  const anchor = sel.anchor;
  if (anchor && anchor.ctx === here.value) {
    const a = props.tabs.findIndex((t) => t.id === anchor.id);
    if (a >= 0) {
      for (let k = Math.min(a, i); k <= Math.max(a, i); k++) ids.add(props.tabs[k].id);
      setSelection({ ids: [...ids], anchor });
      return;
    }
  }
  // First shift-click on this board: start a range here, keep what is selected elsewhere.
  ids.add(tab.id);
  setSelection({ ids: [...ids], anchor: { ctx: here.value, id: tab.id } });
}

// A click anywhere on a tile selects it. Opening has its own square in the top-left corner.
function onClick(e, tab, i) {
  if (e.shiftKey) range(tab, i);
  else toggle(tab);
}

// A click on empty space (between tiles, below them, on an empty board) ends the selection.
function onBackground(e) {
  if (e.target === gridEl.value || e.target.closest('.empty')) clearSelection();
}

// ---- menus ----------------------------------------------------------------------

async function rename(tab) {
  const name = await ask({ title: 'Rename tab', value: tab.title, okLabel: 'Rename' });
  if (name && name.trim()) renameTab(tab.id, name.trim());
}

async function copyLink(tab) {
  try {
    await navigator.clipboard.writeText(tab.url);
    toast('Link copied');
  } catch {
    toast('Could not copy the link', { kind: 'error' });
  }
}

async function addTo(board, ids) {
  await addToBoard(board.id, ids);
  toast(`Added to ${board.name}`);
}

function boardChoices(ids) {
  const picked = state.value.boards.filter((b) => b.kind === 'picked' && b.id !== props.ctx.boardId);
  return [
    ...picked.map((b) => ({ label: b.name, icon: 'grid', hint: b.saved ? '' : 'temporary', action: () => addTo(b, ids) })),
    ...(picked.length ? [{ sep: true }] : []),
    { label: 'New board', icon: 'plus', action: () => createBoard({ name: 'New board', kind: 'picked', items: ids }) },
  ];
}

function tileMenu(e, tab, atPointer) {
  const items = [
    { label: 'Open', icon: 'play', hint: browserName(tab.browser), action: () => openTabs([tab.id], { newWindow: false }) },
    {
      label: 'Open in',
      icon: 'globe',
      children: browsers.value.map((b) => ({
        label: b.name,
        browser: b.id,
        action: () => openTabs([tab.id], { browser: b.id, newWindow: false }),
      })),
    },
    { sep: true },
    {
      label: 'Change browser',
      icon: 'swap',
      children: browsers.value.map((b) => ({
        label: b.name,
        browser: b.id,
        checked: b.id === tab.browser,
        action: () => setBrowser([tab.id], b.id),
      })),
    },
    { label: 'Add to board', icon: 'grid', children: () => boardChoices([tab.id]) },
    { label: 'Rename', icon: 'pencil', action: () => rename(tab) },
    { label: 'Retake thumbnail', icon: 'refresh', action: () => refreshMeta([tab.id]) },
    { label: 'Copy link', icon: 'copy', action: () => copyLink(tab) },
    { sep: true },
  ];
  if (props.ctx.kind === 'picked') {
    items.push({
      label: 'Remove from this board',
      icon: 'minus',
      action: () => removeFromBoard(props.ctx.boardId, [tab.id]),
    });
  }
  items.push({ label: 'Delete everywhere', icon: 'trash', danger: true, action: () => deleteTabs([tab.id]) });
  openMenu(atPointer ? pointAt(e) : rectOf(e.currentTarget, { alignRight: true }), items);
}

function browserMenu(e, tab) {
  openMenu(
    rectOf(e.currentTarget),
    browsers.value.map((b) => ({
      label: b.name,
      browser: b.id,
      checked: b.id === tab.browser,
      action: () => setBrowser([tab.id], b.id),
    })),
  );
}

// ---- drag and drop ----------------------------------------------------------------

function onDragStart(e, tab) {
  const sel = selection.value.ids;
  let ids = [tab.id];
  if (sel.length > 1 && selectedSet.value.has(tab.id)) {
    // Dragging one of several selected tabs carries them all, this board's order first.
    const shown = props.tabs.filter((t) => selectedSet.value.has(t.id)).map((t) => t.id);
    const shownSet = new Set(shown);
    ids = [...shown, ...sel.filter((id) => !shownSet.has(id))];
  }
  const payload = { ids, from: here.value };
  const urls = ids.map((id) => tabsById.value.get(id)?.url).filter(Boolean);
  e.dataTransfer.setData(MIME, JSON.stringify(payload));
  // Only the kinds of data can be read while a drag is over a window, so this one says "these will move".
  if (props.ctx.kind === 'picked') e.dataTransfer.setData(MIME_MOVE, '1');
  e.dataTransfer.setData('text/uri-list', urls.join('\r\n'));
  e.dataTransfer.setData('text/plain', urls.join('\n'));
  e.dataTransfer.effectAllowed = 'copyMove';
  invoke('set_drag', { payload });
  dragging.value = new Set(ids);
}

function onDragEnd() {
  dragging.value = null;
  mark.value = null;
  dropAt.value = null;
}

/** Where a drop at this pointer would land, and where to draw the marker. */
function locate(e) {
  const tiles = gridEl.value.querySelectorAll('.tile');
  let lastInRow = -1;
  const after = (i) => ({ index: i + 1, mark: { i, side: 'after' } });
  for (let i = 0; i < tiles.length; i++) {
    const r = tiles[i].getBoundingClientRect();
    if (e.clientY < r.top - 6) {
      return lastInRow >= 0 ? after(lastInRow) : { index: i, mark: { i, side: 'before' } };
    }
    if (e.clientY <= r.bottom + 6) {
      if (e.clientX < r.left + r.width / 2) return { index: i, mark: { i, side: 'before' } };
      lastInRow = i;
    }
  }
  if (lastInRow >= 0) return after(lastInRow);
  return tiles.length ? after(tiles.length - 1) : { index: 0, mark: null };
}

function onDragOver(e) {
  const kind = dragKind(e);
  if (!kind) return;
  // In the tab list a tab can only be rearranged: one dragged over from a board is already in the list.
  if (kind === 'tabs' && props.ctx.kind === 'main' && !dragging.value) return;
  if (kind === 'links') {
    acceptLinks(e);
  } else {
    e.preventDefault();
    const moves = dragging.value || [...e.dataTransfer.types].includes(MIME_MOVE);
    e.dataTransfer.dropEffect = moves ? 'move' : 'copy';
  }
  if (kind === 'links' && props.ctx.kind === 'main') {
    // A new link always joins the tab list at the top, wherever it is dropped.
    dropAt.value = -1;
    mark.value = null;
    return;
  }
  const spot = locate(e);
  dropAt.value = spot.index;
  mark.value = spot.mark;
}

function onDragLeave(e) {
  if (!gridEl.value.contains(e.relatedTarget)) {
    mark.value = null;
    dropAt.value = null;
  }
}

async function onDrop(e) {
  const kind = dragKind(e);
  if (!kind) return;
  e.preventDefault();
  const index = dropAt.value != null && dropAt.value >= 0 ? dropAt.value : props.tabs.length;
  mark.value = null;
  dropAt.value = null;
  const displayed = props.tabs.map((t) => t.id);
  const dt = e.dataTransfer;

  if (kind === 'tabs') {
    let payload = null;
    try {
      payload = JSON.parse(dt.getData(MIME));
    } catch {
      payload = null;
    }
    if (!payload?.ids?.length) payload = await invoke('get_drag');
    if (!payload?.ids?.length) return;
    if (props.ctx.kind === 'main') {
      if (payload.from === 'main') await placeInList(payload.ids, index, displayed);
    } else if (payload.from === here.value) {
      await placeOnBoard(props.ctx.boardId, payload.ids, index, displayed);
    } else if (props.ctx.kind === 'search') {
      toast('This board shows whatever matches its search. Use "Copy as hand-picked" to add tabs by hand.');
    } else {
      // Out of another hand-picked board the tabs move; out of a search board or the tab list they are added.
      const res = await dropOnBoard(props.ctx.boardId, payload.ids, index, payload.from);
      if (!res) return;
      const what = payload.ids.length === 1 ? 'that tab' : payload.ids.length + ' tabs';
      toast(res.moved ? `Moved ${what} here from ${res.fromName}` : `Put ${what} on this board`, {
        action: 'Undo',
        run: res.undo,
      });
    }
    return;
  }

  // A link dragged in from a browser page or its address bar, placed where it was dropped.
  await dropLinks(dt, props.ctx, index);
}
</script>

<template>
  <div
    ref="gridEl"
    class="grid"
    :class="{ 'drop-here': dropAt !== null }"
    @click="onBackground"
    @dragover="onDragOver"
    @dragleave="onDragLeave"
    @drop="onDrop"
  >
    <div
      v-for="(tab, i) in tabs"
      :key="tab.id"
      class="tile"
      :class="{
        selected: selectedSet.has(tab.id),
        dragging: dragging && dragging.has(tab.id),
        'drop-before': mark && mark.i === i && mark.side === 'before',
        'drop-after': mark && mark.i === i && mark.side === 'after',
      }"
      draggable="true"
      :title="tab.title + '\n' + tab.url"
      @click="onClick($event, tab, i)"
      @contextmenu.prevent="tileMenu($event, tab, true)"
      @dragstart="onDragStart($event, tab)"
      @dragend="onDragEnd"
    >
      <div class="tile-body">
        <div class="thumb" :style="hasShot(tab) ? null : tint(tab)">
          <img
            v-if="hasShot(tab)"
            class="shot"
            :class="{ og: tab.thumbKind !== 'shot' }"
            :src="fileUrl(tab.thumb)"
            draggable="false"
            loading="lazy"
            @error="markBroken(tab.thumb)"
          />
          <div v-else class="noshot">
            <img
              v-if="hasIcon(tab)"
              class="bigicon"
              :src="fileUrl(tab.icon)"
              draggable="false"
              @error="markBroken(tab.icon)"
            />
            <span v-else class="letter">{{ letter(tab) }}</span>
            <span class="host">{{ hostOf(tab.url) }}</span>
          </div>
          <span v-if="tab.meta === 'pending'" class="spin" title="Fetching title and picture" />
          <button
            class="launch"
            :title="'Open in ' + browserName(tab.browser)"
            @click.stop="openTabs([tab.id], { newWindow: false })"
          >
            <Icon name="open" :size="18" />
          </button>
          <button class="retitle" title="Rename" @click.stop="rename(tab)">
            <Icon name="pencil" :size="14" />
          </button>
          <button class="more" title="More" @click.stop="tileMenu($event, tab, false)">
            <Icon name="dots" :size="15" />
          </button>
          <!-- The bin opens out under the pointer into its choices; "Everywhere" lands where the bin was. -->
          <div class="bin" @click.stop>
            <button
              v-if="ctx.kind === 'picked'"
              class="bin-opt bin-here"
              title="Take it off this board. It stays in the tab list."
              @click.stop="removeFromBoard(ctx.boardId, [tab.id])"
            >
              Off board
            </button>
            <button class="bin-opt bin-all" title="Delete it everywhere (there is an undo)" @click.stop="deleteTabs([tab.id])">
              Everywhere
            </button>
            <!-- a button too: a click that lands before the bin has finished opening must still delete -->
            <button class="bin-ico" title="Delete it everywhere (there is an undo)" @click.stop="deleteTabs([tab.id])">
              <Icon name="trash" :size="15" />
            </button>
          </div>
          <button
            class="bbadge"
            :title="'Opens in ' + browserName(tab.browser) + ' (click to change)'"
            @click.stop="browserMenu($event, tab)"
          >
            <BrowserBadge :id="tab.browser" :size="16" />
          </button>
        </div>
        <div class="cap">
          <img v-if="hasIcon(tab)" class="fav" :src="fileUrl(tab.icon)" draggable="false" @error="markBroken(tab.icon)" />
          <span class="t">{{ tab.title }}</span>
        </div>
      </div>
    </div>

    <div v-if="!tabs.length" class="empty">
      <div class="empty-t">{{ empty }}</div>
      <div v-if="emptyHint" class="empty-h">{{ emptyHint }}</div>
    </div>
  </div>
</template>
