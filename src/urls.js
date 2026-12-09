// Addresses: cleaning them up and deciding when two of them are the same tab.

const TRACKING =
  /^(utm_[a-z0-9_]+|fbclid|gclid|gbraid|wbraid|dclid|msclkid|yclid|igshid|mc_cid|mc_eid|_hsenc|_hsmi|vero_id|oly_anon_id|oly_enc_id|s_cid)$/i;

/**
 * Returns { url, key } or null if the text is not a web address.
 * `key` is what the tab list compares: a trailing slash and ad-tracking
 * parameters are ignored, everything else counts (it often decides the page).
 */
export function normalizeUrl(raw) {
  let s = String(raw || '').trim();
  if (!s) return null;
  if (!/^[a-z][a-z0-9+.-]*:\/\//i.test(s)) {
    if (!/^(localhost|[\w-]+(\.[\w-]+)+)(:\d+)?([/?#]\S*)?$/i.test(s)) return null;
    s = (/^localhost/i.test(s) ? 'http://' : 'https://') + s;
  }
  let u;
  try {
    u = new URL(s);
  } catch {
    return null;
  }
  if (u.protocol !== 'http:' && u.protocol !== 'https:') return null;
  for (const k of [...u.searchParams.keys()]) {
    if (TRACKING.test(k)) u.searchParams.delete(k);
  }
  const path = u.pathname.replace(/\/+$/, '');
  return { url: u.href, key: `${u.protocol}//${u.host}${path}${u.search}${u.hash}` };
}

/** Every link in a block of pasted or dropped text, without repeats. */
export function extractLinks(text) {
  const parts = String(text || '').split(/\s+/).filter(Boolean);
  const out = [];
  const seen = new Set();
  for (const part of parts) {
    const cleaned = part.replace(/^[<("'[]+|[>)"'\],.;]+$/g, '');
    // A bare "example.com" only counts when it is the whole paste, never inside prose.
    if (!/^https?:\/\//i.test(cleaned) && parts.length !== 1) continue;
    const n = normalizeUrl(cleaned);
    if (n && !seen.has(n.key)) {
      seen.add(n.key);
      out.push(n);
    }
  }
  return out;
}

export function hostOf(url) {
  try {
    return new URL(url).hostname.replace(/^www\./, '');
  } catch {
    return '';
  }
}

/** What a tab is called until its real title arrives. */
export function prettyTitle(url) {
  try {
    const u = new URL(url);
    const path = decodeURIComponent(u.pathname).replace(/\/+$/, '');
    return u.hostname.replace(/^www\./, '') + (path && path !== '/' ? path : '');
  } catch {
    return url;
  }
}
