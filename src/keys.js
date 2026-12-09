// Keyboard and paste behaviour shared by the tab list and every board.
//
//   Ctrl+V   add the link(s) on the clipboard (onto the board, if it is hand-picked)
//   Ctrl+A   select every tab in this window
//   Enter    open the selection
//   Esc      close a menu, else clear the selection

import { onMounted, onBeforeUnmount } from 'vue';
import { label } from './api.js';
import { selection, setSelection, clearSelection, openTabs, addLinks, reportAdd } from './store.js';
import { extractLinks } from './urls.js';
import { menu, closeMenu, dialog, toast } from './ui.js';

const inField = (e) => /^(INPUT|TEXTAREA)$/.test(e.target?.tagName || '');

export function useViewKeys(getTabs, getCtx) {
  function onKey(e) {
    if (e.key === 'Escape') {
      if (menu.value) closeMenu();
      else if (!dialog.value && !inField(e)) clearSelection();
      return;
    }
    if (inField(e) || dialog.value || menu.value) return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') {
      e.preventDefault();
      setSelection({ ids: getTabs().map((t) => t.id), anchor: null });
    } else if (e.key === 'Enter' && selection.value.ids.length && selection.value.host === label) {
      openTabs(selection.value.ids);
    }
  }

  async function onPaste(e) {
    if (inField(e) || dialog.value) return;
    const text = e.clipboardData?.getData('text') || '';
    const links = extractLinks(text);
    if (!links.length) {
      if (text.trim()) toast("That doesn't look like a link");
      return;
    }
    e.preventDefault();
    const ctx = getCtx();
    reportAdd(await addLinks(links, { boardId: ctx.kind === 'picked' ? ctx.boardId : null }), ctx);
  }

  onMounted(() => {
    window.addEventListener('keydown', onKey);
    window.addEventListener('paste', onPaste);
  });
  onBeforeUnmount(() => {
    window.removeEventListener('keydown', onKey);
    window.removeEventListener('paste', onPaste);
  });
}
