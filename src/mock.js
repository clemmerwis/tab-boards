// Stand-in for the desktop side, used only when the interface is opened in a plain
// browser tab (npm run dev, then http://localhost:1420). Nothing here ships behaviour:
// it holds sample data in memory so the look can be checked without the app.
//
//   ?view=board&id=b_yelp     a board
//   ?seed=empty               start with no tabs
//   ?sel=3                    start with the first 3 tabs selected

const params = new URLSearchParams(location.search);
const listeners = new Map();

function emit(event, payload) {
  for (const cb of listeners.get(event) || []) cb(structuredClone(payload));
}

function shot(hue, dark = false) {
  const bg = dark ? `hsl(${hue} 22% 12%)` : `hsl(${hue} 35% 96%)`;
  const ink = dark ? `hsl(${hue} 25% 88%)` : `hsl(${hue} 40% 20%)`;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="640" height="400" viewBox="0 0 640 400">
<rect width="640" height="400" fill="${bg}"/><rect width="640" height="52" fill="hsl(${hue} 58% 40%)"/>
<rect x="24" y="17" width="110" height="18" rx="5" fill="#fff" opacity=".92"/>
<rect x="400" y="20" width="56" height="12" rx="4" fill="#fff" opacity=".55"/><rect x="470" y="20" width="56" height="12" rx="4" fill="#fff" opacity=".55"/>
<rect x="548" y="13" width="68" height="26" rx="13" fill="#fff" opacity=".9"/>
<rect x="40" y="104" width="290" height="30" rx="6" fill="${ink}"/><rect x="40" y="146" width="230" height="30" rx="6" fill="${ink}"/>
<rect x="40" y="200" width="260" height="11" rx="4" fill="${ink}" opacity=".4"/><rect x="40" y="220" width="210" height="11" rx="4" fill="${ink}" opacity=".4"/>
<rect x="40" y="258" width="120" height="38" rx="19" fill="hsl(${hue} 70% 48%)"/>
<rect x="380" y="92" width="220" height="210" rx="14" fill="hsl(${(hue + 40) % 360} 62% 68%)"/>
<circle cx="490" cy="180" r="46" fill="#fff" opacity=".5"/></svg>`;
  return 'data:image/svg+xml,' + encodeURIComponent(svg);
}

function seed() {
  if (params.get('seed') === 'empty') return { v: 1, tabs: [], boards: [], settings: {} };
  const rows = [
    ['https://dashboard.stripe.com/payments', 'Payments – Stripe', 'chrome', 250, false],
    ['https://www.yelp.com/biz/lemmer-web-madison', 'Lemmer Web – Madison, WI – Yelp', 'brave', 4, false],
    ['https://www.yelp.com/search?find_desc=hvac&find_loc=Madison', 'Best HVAC near Madison, WI – Yelp', 'brave', 8, false],
    ['https://github.com/tauri-apps/tauri', 'tauri-apps/tauri: Build smaller, faster, and more secure desktop apps', 'brave', 215, true],
    ['https://vuejs.org/guide/introduction.html', 'Introduction | Vue.js', 'brave', 153, false],
    ['https://docs.stripe.com/payments/checkout', 'Stripe Checkout | Stripe Documentation', 'chrome', 262, false],
    ['https://laravel.com/docs/12.x/eloquent', 'Eloquent: Getting Started – Laravel 12.x', 'brave', 2, false],
    ['https://news.ycombinator.com/', 'Hacker News', 'brave', null, false],
    ['https://www.yelp.com/biz/capital-heating-madison', 'Capital Heating – Madison, WI – Yelp', 'brave', 12, false],
    ['https://mail.google.com/mail/u/0/#inbox', 'Inbox – Gmail', 'chrome', null, false],
    ['https://www.youtube.com/watch?v=dQw4w9WgXcQ', 'A long video title that will not fit on one line of a tile – YouTube', 'brave', 0, true],
    ['https://developer.mozilla.org/en-US/docs/Web/API/HTML_Drag_and_Drop_API', 'HTML Drag and Drop API – Web APIs | MDN', 'firefox', 200, true],
  ];
  const tabs = rows.map(([url, title, browser, hue, dark], i) => ({
    id: 't_' + (i + 1),
    url,
    key: url.replace(/\/$/, ''),
    title,
    titleAuto: true,
    browser,
    thumb: hue == null ? null : shot(hue, dark),
    thumbKind: hue == null ? null : 'og',
    icon: null,
    meta: i === 7 ? 'pending' : 'done',
    addedAt: 1765000000000 - i * 60000,
  }));
  tabs.reverse(); // stored oldest first, as the app does; the tab list shows them newest first
  const boards = [
    { id: 'b_yelp', name: 'Yelp', kind: 'search', query: 'site:yelp', items: [], saved: true, open: true, createdAt: 1 },
    { id: 'b_money', name: 'Client work', kind: 'picked', query: '', items: ['t_1', 't_6', 't_4', 't_10', 't_8'], saved: true, open: true, createdAt: 2 },
    { id: 'b_temp', name: 'Yelp (picked)', kind: 'picked', query: '', items: ['t_2', 't_9'], saved: false, open: true, createdAt: 3 },
    { id: 'b_chrome', name: 'Chrome', kind: 'search', query: 'browser:chrome', items: [], saved: true, open: false, createdAt: 4 },
  ];
  return { v: 1, tabs, boards, settings: {} };
}

const core = {
  rev: 1,
  state: seed(),
  selection: { ids: [], host: null, anchor: null },
  drag: null,
  browsers: [
    { id: 'brave', name: 'Brave', kind: 'chromium', path: '', icon: null },
    { id: 'chrome', name: 'Chrome', kind: 'chromium', path: '', icon: null },
    { id: 'edge', name: 'Edge', kind: 'chromium', path: '', icon: null },
    { id: 'firefox', name: 'Firefox', kind: 'firefox', path: '', icon: null },
  ],
};

const preselect = Number(params.get('sel') || 0);
if (preselect > 0) {
  const view = params.get('view') || 'main';
  const host = view === 'board' ? `board-${params.get('id')}` : view;
  const board = core.state.boards.find((b) => b.id === params.get('id'));
  const pool = board && board.kind === 'picked' ? board.items : core.state.tabs.map((t) => t.id);
  core.selection = { ids: pool.slice(0, preselect), host, anchor: null };
}

export function mockListen(event, cb) {
  if (!listeners.has(event)) listeners.set(event, new Set());
  listeners.get(event).add(cb);
  return Promise.resolve(() => listeners.get(event).delete(cb));
}

export async function mockInvoke(cmd, args = {}) {
  switch (cmd) {
    case 'get_boot':
      return structuredClone({ rev: core.rev, state: core.state, selection: core.selection, browsers: core.browsers });
    case 'cas_state':
      if (args.rev !== core.rev) return structuredClone({ ok: false, rev: core.rev, state: core.state });
      core.state = structuredClone(args.state);
      core.rev += 1;
      emit('state', { rev: core.rev, state: core.state });
      return { ok: true, rev: core.rev };
    case 'set_selection':
      core.selection = structuredClone(args.selection);
      emit('selection', core.selection);
      return null;
    case 'set_drag':
      core.drag = args.payload;
      return null;
    case 'get_drag':
      return core.drag;
    case 'fetch_meta':
      setTimeout(() => {
        for (const item of args.items || []) {
          const t = core.state.tabs.find((x) => x.id === item.id);
          if (t) t.meta = 'failed';
        }
        core.rev += 1;
        emit('state', { rev: core.rev, state: core.state });
      }, 900);
      return null;
    case 'open_groups':
      console.log('[mock] open', JSON.stringify(args));
      return [];
    default:
      console.log('[mock]', cmd, args);
      return null;
  }
}
