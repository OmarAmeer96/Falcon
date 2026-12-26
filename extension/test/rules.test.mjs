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
