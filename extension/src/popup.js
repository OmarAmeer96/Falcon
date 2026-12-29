'use strict';
const api = globalThis.browser ?? globalThis.chrome;

/** The file name in an address, for reading. */
function nameOf(url) {
  const last = new URL(url).pathname.split('/').pop() || url;
  try {
    return decodeURIComponent(last);
  } catch (_) {
    return last; // a % that isn't a code
  }
}

(async () => {
  const [tab] = await api.tabs.query({ active: true, currentWindow: true });
  const status = document.getElementById('status');
  const list = document.getElementById('media');
  const st = await api.runtime.sendMessage({ cmd: 'popup-state', tabId: tab.id });
  if (st && st.running) {
    status.textContent = 'Connected';
    status.className = 'ok';
  } else if (st && st.installed) {
    status.textContent = 'Starts when needed';
    status.className = 'ok';
  } else {
    status.textContent = 'Falcon not found';
    status.className = 'bad';
  }
  const found = (st && st.found) || [];
  if (found.length) {
    list.textContent = '';
    found.forEach((f, i) => {
      const li = document.createElement('li');
      const k = document.createElement('span');
      k.className = 'k';
      k.textContent = f.kind === 'file' ? 'FILE' : f.kind.toUpperCase();
      const u = document.createElement('span');
      u.className = 'u';
      u.title = f.url;
      u.textContent = nameOf(f.url);
      const b = document.createElement('button');
      b.textContent = 'Download';
      b.addEventListener('click', async () => {
        const r = await api.runtime.sendMessage({ cmd: 'popup-media', tabId: tab.id, index: i });
        b.textContent = r && r.ok ? 'Sent' : 'Failed';
      });
      li.append(k, u, b);
      list.append(li);
    });
  }
  document.getElementById('links').addEventListener('click', async (e) => {
    const r = await api.runtime.sendMessage({ cmd: 'popup-links', tabId: tab.id });
    e.target.textContent = r && r.ok ? 'Sent to Falcon' : (r && r.error) || 'Failed';
  });
})();
