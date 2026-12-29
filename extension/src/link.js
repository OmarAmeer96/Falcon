// The connection to Falcon's helper program (falcon-host). Plain functions, tested with node.
'use strict';

/**
 * One helper process for all messages, however many there are: it starts with the first message and
 * ends when nothing was sent for a while. Every message gets an answer in a fixed time, and none is
 * ever sent twice.
 *
 * connect(): opens a port to the helper. opts: { timeoutMs, idleMs, max, lastError }.
 */
function makeLink(connect, opts) {
  const { timeoutMs = 20000, idleMs = 5000, max = 32, lastError = () => '' } = opts || {};
  const waiting = new Map(); // id -> { done, timer }
  let port = null;
  let idle = null;

  function finish(id, reply) {
    const w = waiting.get(id);
    if (!w) return;
    waiting.delete(id);
    clearTimeout(w.timer);
    w.done(reply);
    if (!waiting.size && port) {
      clearTimeout(idle);
      idle = setTimeout(close, idleMs);
    }
  }

  function failAll(error) {
    for (const id of [...waiting.keys()]) finish(id, { ok: false, error });
  }

  /** Ends the helper. */
  function close() {
    clearTimeout(idle);
    const p = port;
    port = null;
    if (p) p.disconnect();
  }

  function open() {
    const p = connect();
    p.onMessage.addListener((r) => {
      if (p !== port) return;
      // the helper answers in order; one from before 0.4.2 doesn't repeat the id
      const id = r && r.id !== undefined ? r.id : waiting.keys().next().value;
      finish(id, r);
    });
    p.onDisconnect.addListener(() => {
      const error = lastError(p) || "Falcon's helper stopped";
      if (p !== port) return;
      port = null;
      failAll(error);
    });
    return p;
  }

  function send(msg) {
    return new Promise((done) => {
      if (waiting.size >= max) {
        done({ ok: false, error: 'Falcon is busy' });
        return;
      }
      clearTimeout(idle);
      const id = crypto.randomUUID();
      const timer = setTimeout(() => {
        // it hangs: end it, so that it can't pass the message on later either
        finish(id, { ok: false, error: "Falcon didn't answer in time" });
        close();
        failAll("Falcon didn't answer in time");
      }, timeoutMs);
      waiting.set(id, { done, timer });
      try {
        if (!port) port = open();
        port.postMessage({ ...msg, id });
      } catch (e) {
        port = null;
        finish(id, { ok: false, error: String((e && e.message) || e) });
      }
    });
  }

  return { send, close, waiting: () => waiting.size };
}

if (typeof module !== 'undefined') module.exports = { makeLink };
