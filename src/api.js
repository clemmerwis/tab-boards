// The bridge to the desktop side. Outside the app (a plain browser tab, used for
// looking at the interface on its own) the same calls go to an in-memory stand-in.

import { invoke as tauriInvoke, convertFileSrc } from '@tauri-apps/api/core';
import { listen as tauriListen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { mockInvoke, mockListen } from './mock.js';

export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

const params = new URLSearchParams(location.search);
export const view = params.get('view') || 'main';
export const boardId = params.get('id') || null;

/** This window's name: "main", "handle" or "board-<id>". */
export const label = isTauri
  ? getCurrentWindow().label
  : view === 'board'
    ? `board-${boardId}`
    : view;

export function invoke(cmd, args) {
  return isTauri ? tauriInvoke(cmd, args) : mockInvoke(cmd, args);
}

export function listen(event, cb) {
  return isTauri ? tauriListen(event, (e) => cb(e.payload)) : mockListen(event, cb);
}

/** Address of a thumbnail or icon kept in the app's data folder. */
export function fileUrl(rel) {
  if (!rel) return null;
  if (/^(https?:|data:)/.test(rel)) return rel;
  return isTauri ? convertFileSrc(rel, 'tbimg') : rel;
}

export const win = {
  /**
   * Call from a mousedown on a window's bar. The window is only picked up once the
   * mouse has really moved with the button held, and the desktop side checks the
   * button again at that instant. A plain click must never start a move: a move that
   * starts after the button is up leaves the window stuck to the cursor, swallowing
   * every click (this froze the desktop on 2026-12-08).
   * `onClick` runs if the press ends without becoming a drag.
   */
  dragOnMove(e, onClick) {
    if (e.button !== 0) return;
    const sx = e.screenX;
    const sy = e.screenY;
    let finished = false;
    const stop = () => {
      finished = true;
      window.removeEventListener('mousemove', move, true);
      window.removeEventListener('mouseup', up, true);
    };
    const move = (ev) => {
      if (finished) return;
      if (!(ev.buttons & 1)) return stop();
      if (Math.abs(ev.screenX - sx) + Math.abs(ev.screenY - sy) < 4) return;
      stop();
      if (isTauri) tauriInvoke('start_drag');
    };
    const up = () => {
      if (finished) return;
      stop();
      onClick?.();
    };
    window.addEventListener('mousemove', move, true);
    window.addEventListener('mouseup', up, true);
  },
  minimize() {
    if (isTauri) getCurrentWindow().minimize();
  },
};
