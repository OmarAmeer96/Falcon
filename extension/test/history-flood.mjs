// What happens to downloads in the browser's history when the browser starts again?
// Real Chromium, real native host, and a stand-in for Falcon that counts what arrives.
//
//   node test/history-flood.mjs <engine target dir> <extension folder> <label> [rows]
// Prints one line: HISTORY {json}. Runs only on CI (it can start very many helper processes).
import { execSync, spawn } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

if (process.env.GITHUB_ACTIONS !== 'true') {
  console.error('This floods the computer, so it only runs on GitHub Actions.');
  process.exit(2);
}
const here = dirname(fileURLToPath(import.meta.url));
const bin = resolve(process.argv[2]);
const ext = resolve(process.argv[3]);
const label = process.argv[4];
const rows = Number(process.argv[5] || 1000);
const work = join(tmpdir(), `falcon-history-${process.pid}`);
const profile = join(work, 'profile');
mkdirSync(join(profile, 'Default'), { recursive: true });
const sock = join(work, 'falcon.sock');
const log = join(work, 'requests.jsonl');
writeFileSync(log, '');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const requests = () => readFileSync(log, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l));

const server = spawn(join(bin, 'falcon-testserver'), ['127.0.0.1:0', join(here, 'pages')], { stdio: ['ignore', 'pipe', 'inherit'] });
const base = await new Promise((res) => server.stdout.on('data', (d) => { const m = /listening on (http:\/\/\S+)/.exec(String(d)); if (m) res(m[1]); }));

// 1. a browser without the extension downloads one file, so that its history has a real row
const open = (extra) => chromium.launchPersistentContext(profile, { headless: false, acceptDownloads: true, env: { ...process.env, FALCON_IPC: sock }, ...extra });
let ctx = await open({});
const page = await ctx.newPage();
await page.goto(`${base}/static/page.html`);
const dl = page.waitForEvent('download');
await page.click('#zip');
await (await dl).path();
await sleep(1000);
await ctx.close();

// 2. the same row many times over: a long download history
const db = new DatabaseSync(join(profile, 'Default', 'History'));
const cols = db.prepare('PRAGMA table_info(downloads)').all().map((c) => c.name);
const { id: first } = db.prepare('SELECT id FROM downloads ORDER BY id LIMIT 1').get();
const chain = db.prepare('PRAGMA table_info(downloads_url_chains)').all().map((c) => c.name);
// copied inside SQLite: its 64-bit times and empty blobs don't survive a trip through JavaScript
const insert = db.prepare(`INSERT INTO downloads (${cols.join(',')}) SELECT ${cols.map((c) => (c === 'id' || c === 'guid' ? '?' : c)).join(',')} FROM downloads WHERE id = ?`);
const link = db.prepare(`INSERT INTO downloads_url_chains (${chain.join(',')}) VALUES (${chain.map(() => '?').join(',')})`);
db.exec('BEGIN');
for (let i = 1; i <= rows; i++) {
  const id = first + i;
  insert.run(...cols.filter((c) => c === 'id' || c === 'guid').map((c) => (c === 'id' ? id : crypto.randomUUID().toUpperCase())), first);
  link.run(...chain.map((c) => (c === 'id' ? id : c === 'chain_index' ? 0 : `${base}/file/old${i}.zip?size=1000&name=old${i}.zip`)));
}
db.exec('COMMIT');
db.close();

// 3. the browser starts again, now with the extension and Falcon running
const manifest = JSON.stringify({ name: 'dev.falcon.host', description: 'Falcon (test)', path: join(bin, 'falcon-host'), type: 'stdio', allowed_origins: [`chrome-extension://${readFileSync(join(here, '../CHROME_EXTENSION_ID'), 'utf8').trim()}/`] });
for (const d of ['chromium', 'google-chrome', 'google-chrome-for-testing'].map((n) => join(homedir(), '.config', n, 'NativeMessagingHosts')).concat([join(profile, 'NativeMessagingHosts')])) {
  mkdirSync(d, { recursive: true });
  writeFileSync(join(d, 'dev.falcon.host.json'), manifest);
}
const app = spawn(join(bin, 'falcon-cli'), ['fake-app', '--log', log], { env: { ...process.env, FALCON_IPC: sock }, stdio: 'inherit' });
await sleep(500);
ctx = await open({ args: [`--disable-extensions-except=${ext}`, `--load-extension=${ext}`] });
const sw = ctx.serviceWorkers()[0] || (await ctx.waitForEvent('serviceworker', { timeout: 20000 }).catch(() => null));
let mostHosts = 0;
const end = Date.now() + 30000;
// the browser loads its history when it is first needed
if (sw) await sw.evaluate(() => { globalThis.created = 0; chrome.downloads.onCreated.addListener(() => globalThis.created++); return chrome.downloads.search({ limit: 1 }); }).catch(() => {});
while (Date.now() < end) {
  const n = Number(execSync('pgrep -c -x falcon-host || true').toString().trim() || 0);
  mostHosts = Math.max(mostHosts, n);
  await sleep(100);
}
const sent = requests().filter((r) => r.type === 'download');
const old = sent.filter((r) => /old\d+\.zip/.test(String(r.item.url))).length;
const inHistory = sw ? await sw.evaluate(() => chrome.downloads.search({ limit: 0 }).then((l) => l.length)).catch((e) => String(e)) : null;
const seen = sw ? await sw.evaluate(() => ({ created: globalThis.created, notes: (globalThis.falconDebug || []).slice(0, 4) })).catch((e) => String(e)) : null;
// does the extension work at all here? A new download must arrive.
const p2 = await ctx.newPage();
await p2.goto(`${base}/static/page.html`);
await p2.evaluate(() => Object.assign(document.body.appendChild(document.createElement('a')), { href: '/file/fresh.zip?size=900000&rate=150000&name=fresh.zip', download: 'fresh.zip' }).click());
await sleep(8000);
const fresh = requests().filter((r) => r.type === 'download').length - sent.length;
console.log(`HISTORY ${JSON.stringify({ label, rows, in_history: inHistory, old_downloads_sent_to_falcon: old, all_sent: sent.length, most_host_processes: mostHosts, seen_by_extension: seen, a_new_download_arrives: fresh, notes_after: sw ? await sw.evaluate(() => (globalThis.falconDebug || []).slice(-4)).catch((e) => String(e)) : null })}`);
await Promise.race([ctx.close(), sleep(20000)]).catch(() => {});
server.kill();
app.kill();
process.exit(0);
