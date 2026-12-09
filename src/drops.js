// Links dragged in from another program: a link on a page, the icon at the left of a
// browser's address bar, a bookmark. A tab pulled off a browser's tab strip is not one of
// these: the browser keeps that drag to itself and no other program is offered it.

import { onBeforeUnmount, onMounted, ref } from 'vue';
import { extractLinks } from './urls.js';
import { addLinks, reportAdd } from './store.js';
import { toast } from './ui.js';

export const TABS_MIME = 'application/x-tabboards';

/** 'tabs' for our own tiles, 'links' for anything that carries an address, else null. */
export function dragKind(e) {
  const types = [...(e.dataTransfer?.types || [])];
  if (types.includes(TABS_MIME)) return 'tabs';
  if (types.includes('text/uri-list') || types.includes('text/plain')) return 'links';
  return null;
}

/** Take the drag, asking for an effect its source allows: some offer "link" and nothing else. */
export function acceptLinks(e) {
  const allowed = (e.dataTransfer.effectAllowed || '').toLowerCase();
  e.preventDefault();
  e.dataTransfer.dropEffect = allowed === 'link' || allowed === 'linkmove' ? 'link' : allowed === 'move' ? 'move' : 'copy';
}

/** Must run inside the drop event itself: the dragged data cannot be read afterwards. */
function linksFromDrop(dt) {
  const uriList = dt.getData('text/uri-list') || '';
  const plain = dt.getData('text/plain') || '';
  const html = dt.getData('text/html') || '';
  const fromList = uriList
    .split(/\r?\n/)
    .filter((line) => line && !line.startsWith('#'))
    .join('\n');
  const links = extractLinks(fromList || plain);
  const titles = {};
  if (links.length === 1 && html) {
    const text = new DOMParser().parseFromString(html, 'text/html').querySelector('a')?.textContent?.trim();
    if (text && !/^https?:\/\//i.test(text)) titles[links[0].key] = text.slice(0, 200);
  }
  return { links, titles };
}

/** Track the dropped links; on a hand-picked board also place them (index null means the end). */
export async function dropLinks(dt, ctx, index = null) {
  const { links, titles } = linksFromDrop(dt);
  if (!links.length) {
    toast("That doesn't look like a link");
    return;
  }
  const boardId = ctx.kind === 'picked' ? ctx.boardId : null;
  reportAdd(await addLinks(links, { boardId, index, titles }), ctx);
}

/**
 * Makes the whole window take a dropped link, not only the area the tabs are in, and
 * says so while the drag is over it. Returns a flag for the "Drop to add" cue.
 * These listen on the document so they run after the grid's own (which places the link
 * where it is dropped) and before the window's refusal of everything else (main.js).
 */
export function useLinkDrop(getCtx) {
  const over = ref(false);
  let timer = null;
  const clear = () => {
    clearTimeout(timer);
    over.value = false;
  };
  const onOver = (e) => {
    if (dragKind(e) !== 'links') return;
    over.value = true;
    // A drag that leaves the window, or is dropped elsewhere, just stops sending these.
    clearTimeout(timer);
    timer = setTimeout(clear, 700);
    if (!e.defaultPrevented) acceptLinks(e);
  };
  const onLeave = (e) => {
    if (!e.relatedTarget) clear();
  };
  const onDrop = (e) => {
    clear();
    if (dragKind(e) !== 'links' || e.defaultPrevented) return;
    e.preventDefault();
    dropLinks(e.dataTransfer, getCtx());
  };
  onMounted(() => {
    document.addEventListener('dragenter', onOver);
    document.addEventListener('dragover', onOver);
    document.addEventListener('dragleave', onLeave);
    document.addEventListener('drop', onDrop);
  });
  onBeforeUnmount(() => {
    clear();
    document.removeEventListener('dragenter', onOver);
    document.removeEventListener('dragover', onOver);
    document.removeEventListener('dragleave', onLeave);
    document.removeEventListener('drop', onDrop);
  });
  return over;
}
