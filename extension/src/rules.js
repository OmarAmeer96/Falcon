// Rules for taking a download away from the browser. Plain functions, shared by the background
// script and the unit tests (node).
'use strict';

const FALCON_HOST = 'dev.falcon.host';

function hostOf(url) {
  try {
    return new URL(url).hostname.toLowerCase();
  } catch (_) {
    return '';
  }
}

function siteMatches(host, sites) {
  if (!host || !Array.isArray(sites)) return false;
  return sites.some((s) => {
    const site = String(s).toLowerCase().replace(/^\*\./, '');
    return site && (host === site || host.endsWith('.' + site));
  });
}

/** The extension of a file name or of the last part of an address ("zip", "r01"...). */
function extOf(nameOrUrl) {
  let s = String(nameOrUrl || '');
  try {
    if (/^[a-z]+:\/\//i.test(s)) s = decodeURIComponent(new URL(s).pathname);
  } catch (_) {}
  s = s.split(/[\\/]/).pop().split('?')[0].split('#')[0];
  const m = /\.([a-z0-9]{1,10})$/i.exec(s);
  return m ? m[1].toLowerCase() : '';
}

/** Types may end with * ("r0*" matches r00, r01...). */
function typeMatches(ext, types) {
  if (!ext || !Array.isArray(types)) return false;
  return types.some((t) => {
    t = String(t).toLowerCase().replace(/^\./, '');
    if (!t) return false;
    if (t.endsWith('*')) return ext.startsWith(t.slice(0, -1));
    return ext === t;
  });
}

/**
 * Decides whether Falcon takes this download.
 * d: { url, filename, mime, size, incognito }; cfg: Falcon's browser rules; opts: { altHeld }.
 */
function shouldTakeOver(d, cfg, opts) {
  opts = opts || {};
  if (!cfg || cfg.enabled === false) return { take: false, reason: 'off' };
  if (d.incognito) return { take: false, reason: 'private window' };
  if (!/^(https?|ftp):/i.test(d.url || '')) return { take: false, reason: 'not a web address' };
  if (opts.altHeld) return { take: false, reason: 'alt held' };
  const host = hostOf(d.url);
  if (siteMatches(host, cfg.skipSites)) return { take: false, reason: 'site skipped' };
  if (d.size > 0 && cfg.minSize > 0 && d.size < cfg.minSize) return { take: false, reason: 'small file' };
  if (siteMatches(host, cfg.alwaysSites)) return { take: true, reason: 'site always' };
  const ext = extOf(d.filename) || extOf(d.url);
  if (typeMatches(ext, cfg.types)) return { take: true, reason: 'type' };
  return { take: false, reason: 'type not listed' };
}

/** "hls", "dash" or "file" for a media address or content type. */
function mediaKind(url, mime) {
  const m = String(mime || '').toLowerCase();
  const e = extOf(url);
  if (e === 'm3u8' || m.includes('mpegurl')) return 'hls';
  if (e === 'mpd' || m.includes('dash+xml')) return 'dash';
  return 'file';
}

if (typeof module !== 'undefined') {
  module.exports = { FALCON_HOST, hostOf, siteMatches, extOf, typeMatches, shouldTakeOver, mediaKind };
}
