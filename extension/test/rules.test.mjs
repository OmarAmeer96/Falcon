// node --test extension/test
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import test from 'node:test';

const require = createRequire(import.meta.url);
const r = require('../src/rules.js');

const cfg = { enabled: true, types: ['zip', 'mp4', 'r0*', 'exe'], minSize: 100 * 1024, skipSites: ['intranet.local'], alwaysSites: ['files.example.com'], videoButton: true };

test('takes listed file types', () => {
  assert.equal(r.shouldTakeOver({ url: 'https://a.test/x/archive.zip?sig=1', size: 5e6 }, cfg).take, true);
  assert.equal(r.shouldTakeOver({ url: 'https://a.test/dl?id=4', filename: 'Film.MP4', size: 5e6 }, cfg).take, true);
  assert.equal(r.shouldTakeOver({ url: 'https://a.test/part.r01' }, cfg).take, true);
  assert.equal(r.shouldTakeOver({ url: 'https://a.test/page.html', size: 5e6 }, cfg).take, false);
});

test('leaves small files, private windows, skipped sites, Alt+click and blob: to the browser', () => {
  assert.equal(r.shouldTakeOver({ url: 'https://a.test/tiny.zip', size: 2000 }, cfg).reason, 'small file');
  assert.equal(r.shouldTakeOver({ url: 'https://a.test/x.zip', incognito: true }, cfg).take, false);
  assert.equal(r.shouldTakeOver({ url: 'https://dl.intranet.local/x.zip' }, cfg).reason, 'site skipped');
  assert.equal(r.shouldTakeOver({ url: 'https://a.test/x.zip' }, cfg, { altHeld: true }).take, false);
  assert.equal(r.shouldTakeOver({ url: 'blob:https://a.test/123' }, cfg).take, false);
  assert.equal(r.shouldTakeOver({ url: 'https://a.test/x.zip' }, { ...cfg, enabled: false }).take, false);
  assert.equal(r.shouldTakeOver({ url: 'https://a.test/x.zip' }, null).take, false);
});

test('always-sites take any type; size unknown is not "small"', () => {
  assert.equal(r.shouldTakeOver({ url: 'https://cdn.files.example.com/report.docx' }, cfg).take, true);
  assert.equal(r.shouldTakeOver({ url: 'https://a.test/big.zip', size: null }, cfg).take, true);
});

test('media kinds', () => {
  assert.equal(r.mediaKind('https://v.test/master.m3u8?t=1', ''), 'hls');
  assert.equal(r.mediaKind('https://v.test/play', 'application/vnd.apple.mpegurl'), 'hls');
  assert.equal(r.mediaKind('https://v.test/manifest.mpd', ''), 'dash');
  assert.equal(r.mediaKind('https://v.test/clip.mp4', 'video/mp4'), 'file');
  assert.equal(r.extOf('https://a.test/f%C3%BCr%20dich.ZIP'), 'zip');
});

test('downloads from the browser history are not fresh', () => {
  const now = Date.parse('2026-12-26T12:00:00Z');
  const start = now - 5000; // extension started 5 s ago (the browser just started)
  assert.equal(r.isFreshDownload({ startTime: '2026-12-20T09:00:00Z' }, now, start), false);
  assert.equal(r.isFreshDownload({ startTime: '2026-12-26T11:59:58Z' }, now, start), true);
  assert.equal(r.isFreshDownload({ startTime: '2026-12-26T11:58:00Z' }, now, start), false);
  assert.equal(r.isFreshDownload({}, now, start), false);
});

test('flood gate: duplicates within 10 s are one download, at most 20 per 10 s', () => {
  const allow = r.makeGate(20, 10000);
  const t = 1000000;
  const answers = Array.from({ length: 30 }, (_, i) => allow(`https://a.test/f${i}.zip`, t + i));
  assert.equal(answers.filter((a) => a === 'ok').length, 20);
  assert.equal(answers.filter((a) => a === 'too many at once').length, 10);
  assert.equal(allow('https://a.test/f0.zip', t + 100), 'duplicate');
  assert.equal(allow('https://a.test/f0.zip', t + 20000), 'ok');
});

test('flood gate: a page that starts the same download again within a minute keeps it in the browser', () => {
  const allow = r.makeGate(20, 10000, 60000);
  assert.equal(allow('https://a.test/same.iso', 0), 'ok');
  assert.equal(allow('https://a.test/same.iso', 30000), 'duplicate');
  assert.equal(allow('https://a.test/same.iso', 61000), 'ok');
});
