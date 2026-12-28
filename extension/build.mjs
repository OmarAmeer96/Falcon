// Builds the extension for Chromium browsers (Chrome, Edge, Brave) and for Firefox:
//   node extension/build.mjs  ->  extension/build/chromium, extension/build/firefox
// Also writes the native messaging host manifests the installer registers.
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const out = join(here, 'build');
rmSync(out, { recursive: true, force: true });
for (const target of ['chromium', 'firefox']) {
  const dir = join(out, target);
  mkdirSync(dir, { recursive: true });
  cpSync(join(here, 'src'), dir, { recursive: true });
  const manifest = JSON.parse(readFileSync(join(here, `manifest.${target}.json`), 'utf8'));
  if (target === 'firefox') manifest.background.scripts = ['rules.js', 'link.js', 'background.js'];
  writeFileSync(join(dir, 'manifest.json'), JSON.stringify(manifest, null, 2));
}

const chromeId = readFileSync(join(here, 'CHROME_EXTENSION_ID'), 'utf8').trim();
const firefoxId = JSON.parse(readFileSync(join(here, 'manifest.firefox.json'), 'utf8')).browser_specific_settings.gecko.id;
const hostDir = join(out, 'host');
mkdirSync(hostDir, { recursive: true });
const base = { name: 'dev.falcon.host', description: 'Falcon download manager', path: 'falcon-host.exe', type: 'stdio' };
writeFileSync(join(hostDir, 'dev.falcon.host.chromium.json'), JSON.stringify({ ...base, allowed_origins: [`chrome-extension://${chromeId}/`] }, null, 2));
writeFileSync(join(hostDir, 'dev.falcon.host.firefox.json'), JSON.stringify({ ...base, allowed_extensions: [firefoxId] }, null, 2));
console.log(`built ${out} (Chrome extension id ${chromeId})`);
