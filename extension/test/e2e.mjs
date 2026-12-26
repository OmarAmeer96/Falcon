// End-to-end test of the extension in real Chromium, with the real native host (falcon-host) and a
// stand-in for the Falcon app (falcon-cli fake-app) that logs what arrives.
//
//   node test/e2e.mjs <engine target dir>      (run under xvfb-run on Linux CI)
// Writes test-results.json and screenshots to test/out/.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const here = dirname(fileURLToPath(import.meta.url));
const bin = resolve(process.argv[2] || join(here, '../../engine/target/debug'));
const ext = resolve(here, '../build/chromium');
const out = join(here, 'out');
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
const work = join(tmpdir(), `falcon-e2e-${process.pid}`);
mkdirSync(work, { recursive: true });
const sock = join(work, 'falcon.sock');
const log = join(work, 'requests.jsonl');
writeFileSync(log, '');

const results = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
function requests() {
  return readFileSync(log, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l));
}
async function waitFor(pred, ms = 10000) {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    const hit = requests().find(pred);
    if (hit) return hit;
    await sleep(100);
  }
  return null;
}
async function check(name, fn) {
  try {
    await fn();
    results.push({ name, ok: true });
    console.log(`ok   ${name}`);
  } catch (e) {
    results.push({ name, ok: false, error: String(e && e.message) });
    console.log(`FAIL ${name}: ${e && e.message}`);
  }
}
function assert(c, msg) {
  if (!c) throw new Error(msg);
}

// 1. test server with the pages, and the stand-in app
const server = spawn(join(bin, 'falcon-testserver'), ['127.0.0.1:0', join(here, 'pages')], { stdio: ['ignore', 'pipe', 'inherit'] });
const base = await new Promise((res) => server.stdout.on('data', (d) => { const m = /listening on (http:\/\/\S+)/.exec(String(d)); if (m) res(m[1]); }));
const app = spawn(join(bin, 'falcon-cli'), ['fake-app', '--log', log], { env: { ...process.env, FALCON_IPC: sock }, stdio: 'inherit' });
await sleep(500);

// 2. register the native host where Chromium looks for it
const chromeId = readFileSync(join(here, '../CHROME_EXTENSION_ID'), 'utf8').trim();
const profile = join(work, 'profile');
const hostManifest = JSON.stringify({ name: 'dev.falcon.host', description: 'Falcon (test)', path: join(bin, 'falcon-host'), type: 'stdio', allowed_origins: [`chrome-extension://${chromeId}/`] });
for (const d of ['chromium', 'google-chrome', 'google-chrome-for-testing'].map((n) => join(homedir(), '.config', n, 'NativeMessagingHosts')).concat([join(profile, 'NativeMessagingHosts')])) {
  mkdirSync(d, { recursive: true });
  writeFileSync(join(d, 'dev.falcon.host.json'), hostManifest);
}

// 3. Chromium with the extension
process.env.FALCON_IPC = sock; // the browser passes it on to the host it starts
const ctx = await chromium.launchPersistentContext(profile, {
  headless: false,
  acceptDownloads: true,
  args: [`--disable-extensions-except=${ext}`, `--load-extension=${ext}`],
  env: { ...process.env, FALCON_IPC: sock },
});
let sw = ctx.serviceWorkers()[0] || (await ctx.waitForEvent('serviceworker', { timeout: 15000 }));

await check('extension loads with the fixed id', async () => {
  assert(sw.url().startsWith(`chrome-extension://${chromeId}/`), `worker at ${sw.url()}`);
});

await check('the host reaches Falcon (ping and rules)', async () => {
  const r = await sw.evaluate(() => chrome.runtime.sendNativeMessage('dev.falcon.host', { type: 'ping' }));
  assert(r && r.ok && r.data.running, JSON.stringify(r));
  const cfg = await sw.evaluate(() => currentConfig());
  assert(cfg && cfg.enabled && cfg.types.includes('zip'), JSON.stringify(cfg));
});

const page = await ctx.newPage();
await page.goto(`${base}/static/page.html`);

await check('a zip download goes to Falcon with the cookie and referrer, and the browser drops it', async () => {
  await page.click('#zip');
  const r = await waitFor((x) => x.type === 'download' && String(x.item.url).includes('archive.zip'));
  if (!r) {
    const dbg = await sw.evaluate(() => globalThis.falconDebug);
    const dls = await sw.evaluate(() => chrome.downloads.search({}));
    console.log('extension notes:', JSON.stringify(dbg, null, 1));
    console.log('downloads:', JSON.stringify(dls.map((d) => ({ url: d.url, state: d.state, filename: d.filename, error: d.error })), null, 1));
  }
  assert(r, 'no download request reached Falcon');
  assert(String(r.item.cookies).includes('sid=abc123'), `cookies: ${r.item.cookies}`);
  assert(String(r.item.referrer).includes('/static/page.html'), `referrer: ${r.item.referrer}`);
  assert(!r.item.filename || r.item.filename === 'archive.zip' || /^[0-9a-f-]{36}$/.test(r.item.filename), `filename: ${r.item.filename}`);
  assert(String(r.item.user_agent).length > 10, 'user agent missing');
  await sleep(500);
  const left = await sw.evaluate(() => chrome.downloads.search({ urlRegex: 'archive\\.zip' }));
  assert(left.every((d) => d.state !== 'complete'), `browser kept it: ${JSON.stringify(left.map((d) => d.state))}`);
});

await check('a type that is not listed (pdf) stays in the browser', async () => {
  const dl = page.waitForEvent('download', { timeout: 8000 }).catch(() => null);
  await page.click('#pdf');
  await dl;
  await sleep(1500);
  assert(!requests().some((x) => x.type === 'download' && String(x.item.url).includes('manual.pdf')), 'pdf was taken over');
});

await check('Alt+click keeps the download in the browser', async () => {
  const dl = page.waitForEvent('download', { timeout: 8000 }).catch(() => null);
  await page.click('#alt', { modifiers: ['Alt'] });
  await dl;
  await sleep(1500);
  assert(!requests().some((x) => x.type === 'download' && String(x.item.url).includes('keep-in-browser')), 'alt+click was taken over');
});

await check('"Download all links" sends the page links with the referrer', async () => {
  await sw.evaluate(async () => {
    const [t] = await chrome.tabs.query({ url: '*://*/static/page.html' });
    return downloadAllLinks(t, false);
  });
  const r = await waitFor((x) => x.type === 'links');
  assert(r, 'no links request');
  assert(r.items.length >= 4, `${r.items.length} links`);
  assert(r.items.every((i) => String(i.referrer).includes('page.html')), 'referrer missing');
});
await page.screenshot({ path: join(out, 'e2e-page.png') });

await check('the video button sends the page HLS stream', async () => {
  const v = await ctx.newPage();
  await v.goto(`${base}/static/video.html`);
  await sleep(1500); // the page fetches its playlist
  const box = await v.locator('#v').boundingBox();
  let r = null;
  // hover the video until the button shows, then click the button where it is (up to 3 tries)
  for (let i = 0; i < 3 && !r; i++) {
    await v.mouse.move(box.x + box.width / 2 + i, box.y + box.height / 2);
    await v.waitForFunction(
      () => [...document.documentElement.children].some((e) => e.style && e.style.zIndex === '2147483647' && e.style.display === 'block'),
      null,
      { timeout: 4000 },
    ).catch(() => {});
    if (i === 0) await v.screenshot({ path: join(out, 'e2e-video-button.png') });
    const at = await v.evaluate(() => {
      const h = [...document.documentElement.children].find((e) => e.style && e.style.zIndex === '2147483647' && e.style.display === 'block');
      if (!h) return null;
      const b = h.getBoundingClientRect();
      return { x: b.left + b.width / 2, y: b.top + b.height / 2 };
    });
    if (!at) continue;
    await v.mouse.move(at.x, at.y);
    await v.mouse.click(at.x, at.y);
    r = await waitFor((x) => x.type === 'media', 4000);
  }
  assert(r, 'no media request');
  assert(r.items[0].kind === 'hls' && String(r.items[0].url).includes('master.m3u8'), JSON.stringify(r.items[0]));
  assert(String(r.page).includes('video.html'), `page ${r.page}`);
});

await check('the popup shows the connection', async () => {
  const p = await ctx.newPage();
  await p.goto(`chrome-extension://${chromeId}/popup.html`);
  await p.waitForFunction(() => document.getElementById('status').textContent !== 'Checking…', null, { timeout: 8000 });
  const t = await p.textContent('#status');
  await p.setViewportSize({ width: 360, height: 300 });
  await p.screenshot({ path: join(out, 'e2e-popup.png') });
  assert(t === 'Connected', `status ${t}`);
});

await ctx.close();
server.kill();
app.kill();
writeFileSync(join(out, 'test-results.json'), JSON.stringify({ passed: results.filter((r) => r.ok).length, failed: results.filter((r) => !r.ok).length, results, requests: requests().length }, null, 2));
const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
