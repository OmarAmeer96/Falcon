// Falcon's browser extension: hands downloads, links and videos to the Falcon app through its
// native messaging host. Nothing leaves the computer: the host talks only to Falcon.
'use strict';

if (typeof shouldTakeOver === 'undefined' && typeof importScripts === 'function') {
  importScripts('rules.js', 'link.js'); // Chrome service worker; Firefox loads them from the manifest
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

const link = makeLink(() => api.runtime.connectNative(FALCON_HOST), {
  lastError: (port) => {
    const e = port.error || api.runtime.lastError;
    return e ? String(e.message || e) : '';
  },
});
const native = (msg) => link.send(msg);

// ------------------------------------------------------------------ what outlives the worker

// The browser stops this script when it has nothing to do and starts it again later. What it has to
// remember until the browser closes is kept in the browser's memory (never on the disk).
const seen = new Set(); // downloads already looked at (each is decided once)
const found = new Map(); // tabId -> [{ url, kind, mime, size, at }]: videos found on pages
let altUntil = 0; // an Alt+click on a link lets the browser keep that download
let workerStart = Date.now(); // when the extension first started since the browser did
// at most 20 every 10 seconds, and the same address only once a minute (a page that starts its
// download again after Falcon took it gets to keep it in the browser): more stay in the browser
let gate = makeGate(20, 10000, 60000);

const ready = (async () => {
  try {
    const { state } = await api.storage.session.get('state');
    if (!state) return;
    for (const id of state.seen) seen.add(id);
    for (const [tab, list] of state.found) if (!found.has(tab)) found.set(tab, list);
    altUntil = Math.max(altUntil, state.altUntil);
    workerStart = Math.min(workerStart, state.workerStart);
    gate = makeGate(20, 10000, 60000, state.gate);
  } catch (e) {
    note('no saved state', String(e));
  }
})();

let saving = null;
function save() {
  saving ??= setTimeout(async () => {
    saving = null;
    await ready;
    const state = { seen: [...seen], found: [...found], altUntil, workerStart, gate: gate.state() };
    await api.storage.session.set({ state }).catch((e) => note('state not saved', String(e)));
  }, 100);
}

/** True the first time a download comes by. */
function firstTime(id) {
  if (seen.has(id)) return false;
  seen.add(id);
  if (seen.size > 500) seen.delete(seen.values().next().value);
  save();
  return true;
}

// ------------------------------------------------------------------ Falcon's rules

let config = null;
let configAt = 0;
let asking = null; // many downloads at once ask together

/** Falcon's rules: fresh while Falcon runs, otherwise the last ones it gave. */
async function currentConfig() {
  if (config && Date.now() - configAt < 30000) return config;
  asking ??= askConfig().finally(() => (asking = null));
  return asking;
}

/** The rules known now, at once; new ones are asked for meanwhile. For what a page waits to show. */
async function knownConfig() {
  const fresh = currentConfig();
  config ??= (await api.storage.local.get('config')).config || null;
  return config ?? fresh;
}

async function askConfig() {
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

// Guards against floods. When the browser starts it can report every download in its history as
// "created"; those must never go to Falcon.

/** A download the user just started (not one from the browser's history or from before a restart). */
const isFresh = (item) => isFreshDownload(item, Date.now(), workerStart);
const allowSend = (url) => {
  const r = gate(url, Date.now());
  save();
  return r;
};
globalThis.falconGuards = { isFresh, allowSend };

async function takeOver(item) {
  await ready;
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
  const allowed = allowSend(url);
  if (allowed !== 'ok') {
    note('held back', item.id, allowed);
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
    // (Falcon never deletes files from the browser's downloads). The entry only goes from the
    // browser's list when the download is saved in Falcon's: while Falcon still asks the user, it
    // stays, so that it can be started again there.
    const [cur] = await api.downloads.search({ id: item.id });
    if (cur && cur.state === 'in_progress') {
      await api.downloads.cancel(item.id).catch(() => {});
      if (r.data && r.data.stored) await api.downloads.erase({ id: item.id });
    }
  } catch (e) {
    note('not stopped in the browser', item.id, String(e));
  }
  return true;
}

if (api.downloads.onDeterminingFilename) {
  // Chrome and Edge: the file name and type are known here, before anything is saved.
  api.downloads.onDeterminingFilename.addListener((item, suggest) => {
    note('determining', item.id, item.url);
    ready
      .then(() => firstTime(item.id) && takeOver(item))
      .then(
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
      await ready;
      if (!firstTime(item.id)) return;
      const [cur] = await api.downloads.search({ id: item.id });
      if (!cur || cur.state !== 'in_progress' || !isFresh(cur)) return; // history, finished or broken: not ours
      const paused = await api.downloads.pause(item.id).then(() => true, () => false);
      const taken = await takeOver(cur).catch(() => false);
      if (!taken && paused) await api.downloads.resume(item.id).catch(() => {});
    }, 250);
  });
} else {
  // Firefox
  api.downloads.onCreated.addListener(async (item) => {
    await ready;
    if (firstTime(item.id)) await takeOver(item);
  });
}

// ------------------------------------------------------------------ videos found on pages

function addFound(tabId, entry) {
  if (tabId < 0 || entry.url.length > 8192) return;
  const list = found.get(tabId) || [];
  if (list.some((x) => x.url === entry.url)) return;
  list.push(entry);
  if (list.length > 30) list.shift();
  found.set(tabId, list);
  save();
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
    save();
    api.action.setBadgeText({ tabId, text: '' }).catch(() => {});
  }
});
api.tabs.onRemoved.addListener((tabId) => {
  if (found.delete(tabId)) save();
});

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
  // each link gets the cookies its own address would get; links in the same folder share them
  const cookieCache = new Map();
  const items = [];
  let room = 12e6; // Falcon takes 16 MB in one message
  for (const l of links) {
    const folder = folderOf(l.url);
    if (folder && !cookieCache.has(folder) && cookieCache.size < 300) cookieCache.set(folder, await cookieHeader(folder, tab.incognito));
    l.cookies = cookieCache.get(folder) || undefined;
    l.referrer = tab.url;
    l.user_agent = ua;
    room -= 2 * JSON.stringify(l).length;
    if (room < 0) break;
    items.push(l);
  }
  return native({ type: 'links', page: tab.url, items });
}

/** A menu has no place for a message: the button shows a mark, with the reason when pointed at. */
function tell(tab, r) {
  if (!tab || (r && r.ok)) return;
  const why = (r && r.error) || "Falcon isn't reachable";
  api.action.setBadgeText({ tabId: tab.id, text: '!' }).catch(() => {});
  api.action.setTitle({ tabId: tab.id, title: `Falcon: ${why}` }).catch(() => {});
  setTimeout(() => {
    const n = (found.get(tab.id) || []).length;
    api.action.setBadgeText({ tabId: tab.id, text: n ? String(n) : '' }).catch(() => {});
    api.action.setTitle({ tabId: tab.id, title: 'Falcon' }).catch(() => {});
  }, 8000);
}

async function menuClick(info, tab) {
  if (info.menuItemId === 'falcon-link' && info.linkUrl) {
    const cookies = await cookieHeader(info.linkUrl, tab && tab.incognito);
    return native({
      type: 'download',
      item: { url: info.linkUrl, referrer: info.pageUrl || undefined, cookies: cookies || undefined, user_agent: navigator.userAgent, title: info.linkText || undefined },
    });
  }
  if (info.menuItemId === 'falcon-all' && tab) return downloadAllLinks(tab, !!info.selectionText);
  if (info.menuItemId === 'falcon-media' && tab) return sendVideo(info.srcUrl, tab);
  return { ok: true };
}

api.contextMenus.onClicked.addListener(async (info, tab) => {
  await ready;
  tell(tab, await menuClick(info, tab).catch((e) => ({ ok: false, error: String(e) })));
});

/** A video with an address of its own, or the stream found on its page. */
function sendVideo(src, tab) {
  if (/^https?:/i.test(src || '')) return sendMedia({ url: src, kind: mediaKind(src, '') }, tab);
  const best = bestFound(tab.id);
  return best ? sendMedia(best, tab) : { ok: false, error: 'No video found yet. Start playing it, then try again.' };
}

// ------------------------------------------------------------------ messages from the page button and the popup

api.runtime.onMessage.addListener((msg, sender, reply) => {
  if (sender.id !== api.runtime.id || !msg || typeof msg !== 'object') return false;
  (async () => {
    await ready;
    const tab = sender.tab;
    // pages can't send these; only the popup shows another tab's videos
    if (tab && String(msg.cmd).startsWith('popup-') && !String(sender.url).startsWith(api.runtime.getURL(''))) return { ok: false };
    switch (msg.cmd) {
      case 'alt':
        altUntil = Date.now() + 4000;
        save();
        return { ok: true };
      case 'state': {
        const cfg = await knownConfig();
        return { videoButton: !cfg || cfg.videoButton !== false, found: tab ? (found.get(tab.id) || []).length : 0 };
      }
      case 'video': {
        if (!tab) return { ok: false };
        return sendVideo(typeof msg.src === 'string' ? msg.src : '', tab);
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
