// The three small pieces every window shares: toasts, pop-up menus and dialogs.

import { ref, shallowRef } from 'vue';

// ---- toasts ----------------------------------------------------------------

export const toasts = ref([]);
let toastId = 0;

/** opts: { action: 'Undo', run: fn, kind: 'error', ms } */
export function toast(text, opts = {}) {
  const id = ++toastId;
  toasts.value = [...toasts.value.slice(-2), { id, text, action: opts.action, run: opts.run, kind: opts.kind || 'info' }];
  setTimeout(() => dismissToast(id), opts.ms || (opts.action ? 9000 : 3600));
  return id;
}

export function dismissToast(id) {
  toasts.value = toasts.value.filter((t) => t.id !== id);
}

// ---- menus -----------------------------------------------------------------

export const menu = shallowRef(null);

/**
 * at: { left, right, top, bottom, alignRight?, up? } in window coordinates.
 * items: { label, icon?, browser?, hint?, checked?, danger?, disabled?, action?, children? } or { sep: true }.
 * An item with children drills in instead of flying out, so a small board never clips it.
 */
export function openMenu(at, items) {
  menu.value = { at, items };
}

export function closeMenu() {
  menu.value = null;
}

export function rectOf(el, opts = {}) {
  const r = el.getBoundingClientRect();
  return { left: r.left, right: r.right, top: r.top, bottom: r.bottom, ...opts };
}

export function pointAt(e) {
  return { left: e.clientX, right: e.clientX, top: e.clientY, bottom: e.clientY };
}

// ---- dialogs ---------------------------------------------------------------

export const dialog = shallowRef(null);

/** Ask for a line of text. Resolves to the text, or null if cancelled. */
export function ask(opts) {
  return new Promise((resolve) => {
    dialog.value = { ...opts, input: true, resolve };
  });
}

/** Ask yes or no. Resolves to true or false. */
export function confirmDialog(opts) {
  return new Promise((resolve) => {
    dialog.value = { ...opts, input: false, resolve };
  });
}
