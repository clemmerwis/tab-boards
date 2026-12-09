// A board's filter is a saved search. Every word must match.
//
//   yelp            "yelp" anywhere in the address, title or browser name
//   site:yelp       only the site itself (an article that mentions Yelp does not count)
//   browser:chrome  tabs assigned to Chrome
//   -word           leave out whatever matches

import { hostOf } from './urls.js';

export function parseQuery(q) {
  return String(q || '')
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
    .map((raw) => {
      let tok = raw;
      let neg = false;
      if (tok.length > 1 && tok.startsWith('-')) {
        neg = true;
        tok = tok.slice(1);
      }
      const m = /^(site|browser):(.+)$/.exec(tok);
      return m ? { type: m[1], v: m[2], neg } : { type: 'text', v: tok, neg };
    });
}

export function matchTab(tab, tokens, browserName = '') {
  if (!tokens.length) return true;
  const bname = String(browserName).toLowerCase();
  const bid = String(tab.browser || '').toLowerCase();
  let host = null;
  let hay = null;
  for (const t of tokens) {
    let hit;
    if (t.type === 'site') {
      host ??= hostOf(tab.url).toLowerCase();
      hit = host.includes(t.v);
    } else if (t.type === 'browser') {
      hit = bid.includes(t.v) || bname.includes(t.v);
    } else {
      hay ??= `${tab.title || ''} ${tab.url || ''} ${bname} ${bid}`.toLowerCase();
      hit = hay.includes(t.v);
    }
    if (hit === t.neg) return false;
  }
  return true;
}
