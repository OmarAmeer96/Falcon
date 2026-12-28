// The background script with a stand-in for the browser: what goes to Falcon, and what happens to
// the browser's own copy.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';

const src = join(dirname(fileURLToPath(import.meta.url)), '../src');
const { makeLink } = createRequire(import.meta.url)('../src/link.js');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const event = () => {
  const fns = [];
  return { addListener: (f) => fns.push(f), emit: (...a) => fns.map((f) => f(...a)) };
};
const rules = { enabled: true, types: ['zip'], minSize: 0, skipSites: [], alwaysSites: [], videoButton: true };

/** A browser. `answer(msg)` is Falcon; `session` is what the browser remembers between worker starts. */
function browser({ answer, config = () => ({ ok: true, data: rules }), session = {}, chrome = true } = {}) {
  const b = { sent: [], ports: 0, open: 0, items: new Map(), log: [], session, badge: [] };
  const reply = answer || (() => ({ ok: true, data: { accepted: true, stored: false } }));
  const store = (o) => ({ get: async (k) => structuredClone(k in o ? { [k]: o[k] } : {}), set: async (v) => void Object.assign(o, structuredClone(v)) });
  const act = (name, f) => async (x) => { b.log.push(`${name} ${typeof x === 'object' ? x.id : x}`); if (f) f(x); };
  const downloads = {
    onCreated: event(),
    search: async ({ id }) => (b.items.has(id) ? [{ ...b.items.get(id) }] : []),
    cancel: act('cancel', (id) => (b.items.get(id).state = 'interrupted')),
    erase: act('erase'),
    pause: act('pause'),
    resume: act('resume'),
  };
  if (chrome) downloads.onDeterminingFilename = event();
  const api = {
    runtime: {
      id: 'falcon', lastError: null, getURL: (p) => `chrome-extension://falcon/${p}`,
      onInstalled: event(), onStartup: event(), onMessage: event(),
      connectNative: () => {
        b.ports++;
        b.open++;
        const port = { onMessage: event(), onDisconnect: event(), disconnect: () => b.open-- };
        port.postMessage = (m) => {
          b.sent.push(m);
          const r = m.type === 'get_config' ? config() : reply(m);
          if (r) setTimeout(() => port.onMessage.emit({ ...r, id: m.id }), 1);
        };
        return port;
      },
    },
    storage: { local: store({}), session: store(session) },
    cookies: { getAll: async ({ url }) => [{ name: 'c', value: new URL(url).pathname }] },
    downloads,
    action: { setBadgeText: async (x) => void b.badge.push(x.text), setBadgeBackgroundColor: async () => {}, setTitle: async () => {} },
    webRequest: { onHeadersReceived: event() },
    tabs: { onUpdated: event(), onRemoved: event(), get: async (id) => ({ id, url: 'https://a.test/' }) },
    contextMenus: { removeAll: () => {}, create: () => {}, onClicked: event() },
    scripting: { executeScript: async () => [{ result: b.links }] },
  };
  b.api = api;
  const ctx = vm.createContext({ chrome: api, console, setTimeout, clearTimeout, URL, crypto, navigator: { userAgent: 'test' }, structuredClone });
  for (const f of ['rules.js', 'link.js', 'background.js']) vm.runInContext(readFileSync(join(src, f), 'utf8'), ctx);
  b.run = (code) => vm.runInContext(code, ctx);
  /** The browser starts a download; resolves to whether the browser goes on with it. */
  b.download = (id, url, more = {}) => {
    const item = { id, url, finalUrl: url, state: 'in_progress', startTime: new Date().toISOString(), totalBytes: 5e6, filename: '', ...more };
    b.items.set(id, item);
    return new Promise((res) => {
      setTimeout(() => res(false), 150);
      downloads.onDeterminingFilename.emit(item, () => res(true));
    });
  };
  b.downloads = () => b.sent.filter((m) => m.type === 'download');
  return b;
}

test('while Falcon still asks the user, the browser keeps its entry; when the download is saved, it goes', async () => {
  let stored = false;
  const b = browser({ answer: () => ({ ok: true, data: { accepted: true, stored } }) });
  assert.equal(await b.download(1, 'https://a.test/a.zip'), false);
  assert.deepEqual(b.log, ['cancel 1']);
  stored = true;
  await b.download(2, 'https://a.test/b.zip');
  assert.deepEqual(b.log, ['cancel 1', 'cancel 2', 'erase 2']);
});

test('when Falcon refuses, the browser goes on', async () => {
  const b = browser({ answer: () => ({ ok: false, error: 'full' }) });
  assert.equal(await b.download(1, 'https://a.test/a.zip'), true);
  assert.deepEqual(b.log, []);
});

test('a flood uses one helper, and the guards go on after the worker restarts', async () => {
  const session = {};
  const one = browser({ session });
  await Promise.all(Array.from({ length: 300 }, (_, i) => one.download(i, `https://a.test/${i}.zip`)));
  assert.equal(one.downloads().length, 20);
  assert.equal(one.ports, 1);
  await sleep(150);
  const two = browser({ session }); // the browser stopped the worker and starts it again
  await Promise.all([two.download(5, 'https://a.test/5.zip'), two.download(301, 'https://a.test/301.zip')]);
  assert.equal(two.downloads().length, 0, 'still inside the same 10 seconds');
});

test('an old download from the history is left alone', async () => {
  const b = browser();
  assert.equal(await b.download(1, 'https://a.test/a.zip', { startTime: '2020-01-01T00:00:00Z' }), true);
  assert.equal(b.sent.length, 0);
});

test('links get the cookies of their own address only', async () => {
  const b = browser();
  b.links = [{ url: 'https://a.test/x/1.zip' }, { url: 'https://a.test/x/2.zip' }, { url: 'http://a.test/y/3.zip' }, { url: 'https://b.test/4.zip' }];
  await b.run("downloadAllLinks({ id: 1, url: 'https://a.test/' }, false)");
  assert.deepEqual(Array.from(b.sent.at(-1).items, (i) => i.cookies), ['c=/x/', 'c=/x/', 'c=/y/', 'c=/']);
});

test('a page cannot use what only the popup may ask, and a failed menu command shows', async () => {
  const b = browser({ answer: () => ({ ok: false, error: 'no' }) });
  const ask = (msg, sender) => new Promise((res) => b.api.runtime.onMessage.emit(msg, sender, res));
  const page = { id: 'falcon', url: 'https://evil.test/', tab: { id: 3, url: 'https://evil.test/' } };
  assert.equal((await ask({ cmd: 'popup-links', tabId: 1 }, page)).ok, false);
  assert.equal(b.sent.length, 0);
  assert.equal((await ask({ cmd: 'popup-state', tabId: 1 }, { id: 'falcon', url: 'chrome-extension://falcon/popup.html' })).running, false);
  b.api.contextMenus.onClicked.emit({ menuItemId: 'falcon-link', linkUrl: 'https://a.test/x' }, { id: 1 });
  await sleep(30);
  assert.deepEqual(b.badge, ['!']);
});

// ---- the connection itself

function helper(onPost) {
  const h = { ports: 0, closed: 0, last: null };
  h.connect = () => {
    h.ports++;
    const p = { onMessage: event(), onDisconnect: event(), disconnect: () => h.closed++ };
    p.postMessage = (m) => onPost(m, p);
    h.last = p;
    return p;
  };
  return h;
}

test('the video button does not wait for a Falcon that hangs', async () => {
  const b = browser({ config: () => null });
  await b.api.storage.local.set({ config: { ...rules, videoButton: false } });
  const state = () => new Promise((done) => {
    setTimeout(() => done('no answer'), 200);
    b.api.runtime.onMessage.emit({ cmd: 'state' }, { id: 'falcon', tab: { id: 1 }, url: 'https://a.test/' }, done);
  });
  assert.equal((await state()).videoButton, false); // the last known setting
  assert.equal(b.sent.filter((m) => m.type === 'get_config').length, 1, 'asked for a new one meanwhile');
});

test('a helper that hangs is ended, and the message is never sent again', async () => {
  let posts = 0;
  const h = helper(() => posts++);
  const l = makeLink(h.connect, { timeoutMs: 40 });
  const [a, b] = await Promise.all([l.send({ n: 1 }), l.send({ n: 2 })]);
  assert.deepEqual([a.ok, b.ok, posts, h.ports, h.closed, l.waiting()], [false, false, 2, 1, 1, 0]);
});

test('a helper that stops fails what waits; the next message starts a new one; an idle one ends', async () => {
  let die = true;
  const h = helper((m, p) => setTimeout(() => (die ? p.onDisconnect.emit() : p.onMessage.emit({ ok: true })), 1));
  const l = makeLink(h.connect, { idleMs: 30, lastError: () => 'gone' });
  assert.deepEqual(await l.send({}), { ok: false, error: 'gone' });
  die = false;
  assert.equal((await l.send({})).ok, true);
  assert.deepEqual([h.ports, h.closed], [2, 0]);
  await sleep(80);
  assert.equal(h.closed, 1);
});

test('no more than a few messages wait at once', async () => {
  const h = helper(() => {});
  const l = makeLink(h.connect, { max: 3, timeoutMs: 40 });
  const all = Array.from({ length: 50 }, () => l.send({}));
  assert.equal(l.waiting(), 3);
  assert.equal((await Promise.all(all)).filter((r) => r.error === 'Falcon is busy').length, 47);
});
