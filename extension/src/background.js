// Falcon's browser extension: hands downloads, links and videos to the Falcon app through its
// native messaging host. Nothing leaves the computer: the host talks only to Falcon.
'use strict';

if (typeof shouldTakeOver === 'undefined' && typeof importScripts === 'function') {
  importScripts('rules.js'); // Chrome service worker; Firefox loads rules.js from the manifest
}

const api = globalThis.browser ?? globalThis.chrome;

// a short record of recent decisions (read by the tests; never sent anywhere)
const falconDebug = [];
function note(...a) {
  falconDebug.push(a.map((x) => (typeof x === 'string' ? x : JSON.stringify(x))).join(' '));
  if (falconDebug.length > 50) falconDebug.shift();
}
globalThis.falconDebug = falconDebug;

// ------------------------------------------------------------------ talking to Falcon

async function native(msg) {
  try {
    return await api.runtime.sendNativeMessage(FALCON_HOST, msg);
  } catch (e) {
    return { ok: false, error: String((e && e.message) || e) };
  }
}

let config = null;
let configAt = 0;

/** Falcon's rules: fresh while Falcon runs, otherwise the last ones it gave. */
async function currentConfig() {
  if (config && Date.now() - configAt < 30000) return config;
  const r = await native({ type: 'get_config' });
  if (r && r.ok && r.data && typeof r.data === 'object' && 'enabled' in r.data) {
    config = r.data;
    configAt = Date.now();
    api.storage.local.set({ config });
    return config;
  }
  const saved = await api.storage.local.get('config');
  config = saved.config || null;
  configAt = Date.now();
  return config;
}

async function cookieHeader(url, incognito) {
  if (incognito) return null;
  try {
    const list = await api.cookies.getAll({ url });
    return list.length ? list.map((c) => `${c.name}=${c.value}`).join('; ') : null;
  } catch (_) {
    return null;
  }
}

function baseName(p) {
  return String(p || '').split(/[\\/]/).pop() || null;
}

// ------------------------------------------------------------------ download takeover

let altUntil = 0; // an Alt+click on a link lets the browser keep that download

// Guards against floods. When the browser starts it reports every download in its history as
// "created"; those must never go to Falcon (that sent thousands of old downloads at once).
const workerStart = Date.now();
const FRESH_MS = 60000; // only downloads that started in the last minute...
const recentUrls = new Map(); // url -> when it was last sent (the same address twice in 10 s is one download)
const sentTimes = []; // when downloads were sent, for the rate limit
const RATE_WINDOW_MS = 10000;
const RATE_MAX = 20; // ...and at most 20 every 10 seconds; more stay in the browser

/** A download the user just started (not one from the browser's history or from before a restart). */
function isFresh(item) {
  const started = Date.parse(item.startTime || '');
  if (!Number.isFinite(started)) return false;
  const now = Date.now();
  return now - started < FRESH_MS && started > workerStart - FRESH_MS;
}

/** True when another download may go to Falcon now; records it. */
function allowSend(url) {
  const now = Date.now();
  for (const [u, t] of recentUrls) if (now - t > RATE_WINDOW_MS) recentUrls.delete(u);
  while (sentTimes.length && now - sentTimes[0] > RATE_WINDOW_MS) sentTimes.shift();
  if (recentUrls.has(url)) return 'duplicate';
  if (sentTimes.length >= RATE_MAX) return 'too many at once';
  recentUrls.set(url, now);
  sentTimes.push(now);
  return 'ok';
}
globalThis.falconGuards = { isFresh, allowSend };

async function takeOver(item) {
  if (item.byExtensionId && item.byExtensionId === api.runtime.id) return false;
  if (!isFresh(item)) {
    note('skip old', item.id, item.url, item.startTime);
    return false;
  }
  if (item.state && item.state !== 'in_progress') {
    // already finished, cancelled or broken in the browser: leave it there (never delete a file)
    note('skip state', item.id, item.state);
    return false;
  }
  const url = item.finalUrl || item.url;
  const cfg = await currentConfig();
  const size = item.totalBytes > 0 ? item.totalBytes : item.fileSize > 0 ? item.fileSize : null;
  const d = { url, filename: baseName(item.filename), mime: item.mime, size, incognito: item.incognito };
  const decision = shouldTakeOver(d, cfg, { altHeld: Date.now() < altUntil });
  note('decide', item.id, d.url, d.filename, decision.reason, !!cfg);
  if (!decision.take) return false;
  const gate = allowSend(url);
  if (gate !== 'ok') {
    note('held back', item.id, gate);
    return false;
  }
  const cookies = await cookieHeader(url, item.incognito);
  const r = await native({
    type: 'download',
    item: {
      url: item.url,
      final_url: item.finalUrl && item.finalUrl !== item.url ? item.finalUrl : undefined,
      filename: d.filename || undefined,
      referrer: item.referrer || undefined,
      cookies: cookies || undefined,
      user_agent: navigator.userAgent,
      mime: item.mime || undefined,
      size: size || undefined,
    },
  });
  note('sent', item.id, r);
  if (!r || !r.ok) return false; // Falcon not there: the browser keeps the download
  try {
    // Falcon has it: stop the browser's copy. A file the browser already finished stays where it is
    // (Falcon never deletes files from the browser's downloads).
    const [cur] = await api.downloads.search({ id: item.id });
    if (cur && cur.state === 'in_progress') {
      await api.downloads.cancel(item.id).catch(() => {});
      await api.downloads.erase({ id: item.id });
    }
  } catch (_) {}
  return true;
}

const seen = new Set(); // downloads already looked at (each is decided once)

if (api.downloads.onDeterminingFilename) {
  // Chrome and Edge: the file name and type are known here, before anything is saved.
  api.downloads.onDeterminingFilename.addListener((item, suggest) => {
    note('determining', item.id, item.url);
    if (seen.has(item.id)) {
      suggest();
      return;
    }
    seen.add(item.id);
    takeOver(item).then(
      (taken) => {
        if (!taken) suggest();
      },
      () => suggest(),
    );
    return true;
  });
  // When something else names the file (another extension, or an automation tool), Chrome skips
  // the step above: decide here instead, a moment after the download appears.
  api.downloads.onCreated.addListener((item) => {
    note('created', item.id, item.url, item.state);
    // Some downloads skip the file-naming step (a saved "always ask" choice, other extensions,
    // automation). Decide those here: hold the browser's copy while Falcon is asked.
    setTimeout(async () => {
      if (seen.has(item.id)) return;
      seen.add(item.id);
      const [cur] = await api.downloads.search({ id: item.id });
      if (!cur || cur.state !== 'in_progress' || !isFresh(cur)) return; // history, finished or broken: not ours
      const wasRunning = cur.state === 'in_progress';
      if (wasRunning) await api.downloads.pause(item.id).catch(() => {});
      const taken = await takeOver(cur);
      if (!taken && wasRunning) await api.downloads.resume(item.id).catch(() => {});
    }, 250);
  });
} else {
  // Firefox
  api.downloads.onCreated.addListener((item) => {
    if (seen.has(item.id)) return;
    seen.add(item.id);
    takeOver(item);
  });
}

// ------------------------------------------------------------------ videos found on pages

const found = new Map(); // tabId -> [{ url, kind, mime, size, at }]

function addFound(tabId, entry) {
  if (tabId < 0) return;
  const list = found.get(tabId) || [];
  if (list.some((x) => x.url === entry.url)) return;
  list.push(entry);
  if (list.length > 30) list.shift();
  found.set(tabId, list);
  api.action.setBadgeText({ tabId, text: String(list.length) }).catch(() => {});
  api.action.setBadgeBackgroundColor({ tabId, color: '#2F6BFF' }).catch(() => {});
}

function header(headers, name) {
  const h = (headers || []).find((x) => x.name.toLowerCase() === name);
  return h ? h.value : '';
}

api.webRequest.onHeadersReceived.addListener(
  (det) => {
    if (det.statusCode < 200 || det.statusCode >= 300 || det.tabId < 0) return;
    const mime = header(det.responseHeaders, 'content-type').toLowerCase();
    const kind = mediaKind(det.url, mime);
    if (kind === 'hls' || kind === 'dash') {
      addFound(det.tabId, { url: det.url, kind, mime, at: Date.now() });
    } else if (det.type === 'media' && /^(video|audio)\//.test(mime)) {
      // a plain video file played by the page (not pieces of a stream)
      const len = parseInt(header(det.responseHeaders, 'content-length') || '0', 10);
      const range = header(det.responseHeaders, 'content-range');
      const total = range ? parseInt(range.split('/').pop(), 10) : len;
      if (!total || total > 512 * 1024) addFound(det.tabId, { url: det.url, kind: 'file', mime, size: total || null, at: Date.now() });
    }
  },
  { urls: ['<all_urls>'], types: ['xmlhttprequest', 'media', 'other'] },
  ['responseHeaders'],
);

api.tabs.onUpdated.addListener((tabId, change) => {
  if (change.status === 'loading' && change.url) {
    found.delete(tabId);
    api.action.setBadgeText({ tabId, text: '' }).catch(() => {});
  }
});
api.tabs.onRemoved.addListener((tabId) => found.delete(tabId));

/** The stream to offer for a tab: the first playlist seen (usually the master playlist). */
function bestFound(tabId) {
  const list = found.get(tabId) || [];
  return list.find((x) => x.kind === 'hls' || x.kind === 'dash') || list[list.length - 1] || null;
}

async function sendMedia(entry, tab) {
  const cookies = await cookieHeader(entry.url, tab && tab.incognito);
  return native({
    type: 'media',
    page: tab && tab.url,
    items: [
      {
        url: entry.url,
        kind: entry.kind,
        referrer: (tab && tab.url) || undefined,
        cookies: cookies || undefined,
        user_agent: navigator.userAgent,
        title: (tab && tab.title) || undefined,
        mime: entry.mime || undefined,
        size: entry.size || undefined,
      },
    ],
  });
}

// ------------------------------------------------------------------ right-click menu

function menus() {
  api.contextMenus.removeAll(() => {
    api.contextMenus.create({ id: 'falcon-link', title: 'Download with Falcon', contexts: ['link'] });
    api.contextMenus.create({ id: 'falcon-all', title: 'Download all links with Falcon', contexts: ['page', 'selection'] });
    api.contextMenus.create({ id: 'falcon-media', title: 'Download video with Falcon', contexts: ['video', 'audio'] });
  });
}
api.runtime.onInstalled.addListener(menus);
if (api.runtime.onStartup) api.runtime.onStartup.addListener(menus);

/** Runs in the page: the links on it (or in the selection). */
function collectLinks(onlySelection) {
  const out = [];
  const seen = new Set();
  let anchors = Array.from(document.querySelectorAll('a[href]'));
  const sel = window.getSelection();
  if (onlySelection && sel && !sel.isCollapsed) anchors = anchors.filter((a) => sel.containsNode(a, true));
  for (const a of anchors) {
    const href = a.href;
    if (!/^(https?|ftp):/i.test(href) || seen.has(href)) continue;
    seen.add(href);
    out.push({ url: href, title: (a.textContent || '').trim().slice(0, 200) });
    if (out.length >= 5000) break;
  }
  return out;
}

async function downloadAllLinks(tab, onlySelection) {
  let links = [];
  try {
    const res = await api.scripting.executeScript({ target: { tabId: tab.id, allFrames: false }, func: collectLinks, args: [!!onlySelection] });
    links = (res && res[0] && res[0].result) || [];
  } catch (_) {
    return { ok: false, error: "This page can't be read" };
  }
  if (!links.length) return { ok: false, error: 'No links on this page' };
  const ua = navigator.userAgent;
  const cookieCache = new Map();
  for (const l of links) {
    const host = hostOf(l.url);
    if (!cookieCache.has(host) && cookieCache.size < 30) cookieCache.set(host, await cookieHeader(l.url, tab.incognito));
    l.cookies = cookieCache.get(host) || undefined;
    l.referrer = tab.url;
    l.user_agent = ua;
  }
  return native({ type: 'links', page: tab.url, items: links });
}

api.contextMenus.onClicked.addListener(async (info, tab) => {
  if (info.menuItemId === 'falcon-link' && info.linkUrl) {
    const cookies = await cookieHeader(info.linkUrl, tab && tab.incognito);
    await native({
      type: 'download',
      item: { url: info.linkUrl, referrer: info.pageUrl || undefined, cookies: cookies || undefined, user_agent: navigator.userAgent, title: info.linkText || undefined },
    });
  } else if (info.menuItemId === 'falcon-all' && tab) {
    await downloadAllLinks(tab, !!info.selectionText);
  } else if (info.menuItemId === 'falcon-media' && tab) {
    const src = info.srcUrl || '';
    if (/^(https?):/i.test(src)) await sendMedia({ url: src, kind: mediaKind(src, '') }, tab);
    else {
      const best = bestFound(tab.id);
      if (best) await sendMedia(best, tab);
    }
  }
});

// ------------------------------------------------------------------ messages from the page button and the popup

api.runtime.onMessage.addListener((msg, sender, reply) => {
  if (sender.id !== api.runtime.id || !msg || typeof msg !== 'object') return false;
  (async () => {
    const tab = sender.tab;
    switch (msg.cmd) {
      case 'alt':
        altUntil = Date.now() + 4000;
        return { ok: true };
      case 'state': {
        const cfg = await currentConfig();
        return { videoButton: !cfg || cfg.videoButton !== false, found: tab ? (found.get(tab.id) || []).length : 0 };
      }
      case 'video': {
        if (!tab) return { ok: false };
        const src = typeof msg.src === 'string' ? msg.src : '';
        if (/^https?:/i.test(src)) return sendMedia({ url: src, kind: mediaKind(src, '') }, tab);
        const best = bestFound(tab.id);
        return best ? sendMedia(best, tab) : { ok: false, error: 'No video found yet. Start playing it, then try again.' };
      }
      // popup (no sender.tab): it passes the tab it shows
      case 'popup-state': {
        const ping = await native({ type: 'ping' });
        const running = !!(ping && ping.ok && ping.data && ping.data.running);
        return { running, installed: !!(ping && ping.ok), found: found.get(msg.tabId) || [] };
      }
      case 'popup-media': {
        const t = await api.tabs.get(msg.tabId);
        const entry = (found.get(msg.tabId) || [])[msg.index];
        return entry ? sendMedia(entry, t) : { ok: false };
      }
      case 'popup-links': {
        const t = await api.tabs.get(msg.tabId);
        return downloadAllLinks(t, false);
      }
      default:
        return { ok: false };
    }
  })().then(reply, (e) => reply({ ok: false, error: String(e) }));
  return true;
});
