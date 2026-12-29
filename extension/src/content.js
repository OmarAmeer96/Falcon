// Runs in web pages: notes Alt+clicks on links (the browser keeps those downloads) and shows a
// "Download with Falcon" button over videos. Only real user actions count (isTrusted).
'use strict';
(() => {
  const api = globalThis.browser ?? globalThis.chrome;
  if (window.__falconLoaded) return;
  window.__falconLoaded = true;

  // a message can fail while the extension's worker restarts: treat that as no answer
  const send = async (msg) => {
    try {
      return await api.runtime.sendMessage(msg);
    } catch (_) {
      return null;
    }
  };

  document.addEventListener(
    'mousedown',
    (e) => {
      if (e.isTrusted && e.altKey && e.target instanceof Element && e.target.closest('a[href]')) send({ cmd: 'alt' });
    },
    true,
  );

  // ------------------------------------------------------------ video button
  let enabled = null;
  let host = null;
  let btn = null;
  let current = null;
  let hideTimer = null;

  function makeButton() {
    host = document.createElement('div');
    host.style.cssText = 'position:fixed;z-index:2147483647;top:0;left:0;display:none;';
    const root = host.attachShadow({ mode: 'closed' });
    const style = document.createElement('style');
    style.textContent = `
      button{all:initial;font:600 12px/1 system-ui,'Segoe UI',sans-serif;color:#fff;background:#2F6BFF;
        border-radius:8px;padding:8px 11px;cursor:pointer;display:flex;align-items:center;gap:6px;
        box-shadow:0 4px 14px rgba(0,0,0,.35)}
      button:hover{background:#2458d6}
      svg{width:14px;height:14px}
      .msg{all:initial;font:12px system-ui,'Segoe UI',sans-serif;color:#fff;background:rgba(20,22,28,.92);
        border-radius:6px;padding:6px 9px;margin-top:6px;display:none;max-width:240px}`;
    btn = document.createElement('button');
    btn.innerHTML =
      '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11"/><path d="m7 10 5 5 5-5"/><path d="M5 20h14"/></svg>';
    btn.append(document.createTextNode('Download with Falcon'));
    const msg = document.createElement('div');
    msg.className = 'msg';
    btn.addEventListener('click', async (e) => {
      if (!e.isTrusted || !current) return;
      e.preventDefault();
      e.stopPropagation();
      const r = await send({ cmd: 'video', src: current.currentSrc || current.src || '' });
      msg.textContent = r && r.ok ? 'Sent to Falcon' : (r && r.error) || "Falcon isn't reachable";
      msg.style.display = 'block';
      setTimeout(() => (msg.style.display = 'none'), 2500);
    });
    host.addEventListener('mouseenter', () => clearTimeout(hideTimer));
    host.addEventListener('mouseleave', scheduleHide);
    root.append(style, btn, msg);
    document.documentElement.appendChild(host);
  }

  function scheduleHide() {
    clearTimeout(hideTimer);
    hideTimer = setTimeout(() => {
      if (host) host.style.display = 'none';
      current = null;
    }, 1500);
  }

  function place(video) {
    const r = video.getBoundingClientRect();
    if (r.width < 200 || r.height < 120) return;
    if (!host) makeButton();
    current = video;
    clearTimeout(hideTimer);
    host.style.display = 'block';
    const w = btn.offsetWidth || 170;
    host.style.left = Math.max(4, Math.min(window.innerWidth - w - 8, r.right - w - 10)) + 'px';
    host.style.top = Math.max(4, r.top + 10) + 'px';
  }

  document.addEventListener(
    'mouseover',
    async (e) => {
      if (!e.isTrusted || enabled === false) return;
      const t = e.target;
      const video = t instanceof HTMLVideoElement ? t : t instanceof Element ? t.closest('video') : null;
      if (!video) {
        // the pointer may be over a player's overlay: look under it
        const under = document.elementsFromPoint(e.clientX, e.clientY).find((el) => el instanceof HTMLVideoElement);
        if (!under) return;
        return hover(under);
      }
      hover(video);
    },
    true,
  );

  async function hover(video) {
    if (enabled === null) {
      const s = await send({ cmd: 'state' });
      enabled = !s || s.videoButton !== false;
    }
    if (!enabled) return;
    place(video);
    video.addEventListener('mouseleave', scheduleHide, { once: true });
  }
})();
