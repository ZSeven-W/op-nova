// Web & WeChat multiplayer client mirroring Rust src/multiplayer.rs (g.net).
// Supports LAN WebSocket, public relay room codes (`?room=CODE`), RTT/jitter
// ping/pong telemetry, and graceful offline/headless fallback.
function novaNet(host) {
  let sock = null, connected = false, id = null, room = "main", peers = [], state = null;
  let rttMs = 0, jitterMs = 0, txCount = 0, rxCount = 0;
  const inbox = [];

  function close() {
    if (sock) { try { sock.close(); } catch {} sock = null; }
    connected = false; id = null; peers = [];
  }

  function handleMsg(raw) {
    try {
      const ev = JSON.parse(typeof raw === "string" ? raw : String(raw));
      rxCount++;
      if (ev.type === "welcome") { id = ev.id; room = ev.room || room; peers = ev.peers || []; connected = true; return; }
      if (ev.type === "pong" && typeof ev.ts === "number") {
        const sample = Math.max(0, Date.now() - ev.ts);
        jitterMs = jitterMs * 0.75 + Math.abs(sample - rttMs) * 0.25;
        rttMs = rttMs === 0 ? sample : rttMs * 0.7 + sample * 0.3;
        return;
      }
      if (ev.type === "state") state = ev.data;
      if (ev.type === "join" && ev.from && !peers.includes(ev.from)) peers.push(ev.from);
      if (ev.type === "leave") peers = peers.filter((p) => p !== ev.from);
      if (inbox.length >= 128) inbox.shift();
      inbox.push(ev);
    } catch {}
  }

  function sendRaw(obj) {
    if (!sock) return false;
    try {
      const msg = JSON.stringify(obj);
      if (sock.send) sock.send(host ? { data: msg } : msg);
      txCount++;
      return true;
    } catch { return false; }
  }

  return function dispatch(op, a = {}) {
    if (op === "connect") {
      close();
      const url = String(a.url || "");
      if (!url) return { ok: false, error: "missing url" };
      const qp = [];
      if (a.id) qp.push("id=" + encodeURIComponent(a.id));
      if (a.room) { room = String(a.room); qp.push("room=" + encodeURIComponent(room)); }
      const full = qp.length ? url + (url.includes("?") ? "&" : "?") + qp.join("&") : url;
      try {
        if (host && host.connectSocket) {
          sock = host.connectSocket({ url: full });
          if (sock.onMessage) sock.onMessage((r) => handleMsg(r.data));
          if (sock.onClose) sock.onClose(() => { connected = false; });
        } else if (typeof WebSocket === "function") {
          sock = new WebSocket(full);
          sock.onmessage = (e) => handleMsg(e.data);
          sock.onclose = () => { connected = false; };
        } else {
          return { ok: false, error: "no WebSocket" };
        }
        return { ok: true, id, room, isHost: false, peers };
      } catch (e) {
        return { ok: false, error: String(e && e.message || e) };
      }
    }
    if (op === "host") return { ok: false, error: "Browser/MiniGame peers connect to a desktop LAN or relay host" };
    if (op === "ping") return sendRaw({ type: "ping", ts: Date.now() });
    if (op === "status") return { connected, id, room, isHost: false, peers: peers.slice(), rttMs, jitterMs, txCount, rxCount };
    if (op === "broadcast") return sendRaw({ type: "broadcast", data: a.data ?? null });
    if (op === "send") return sendRaw({ type: "send", to: a.to || "", data: a.data ?? null });
    if (op === "poll") { const out = inbox.slice(); inbox.length = 0; return out; }
    if (op === "state") return state;
    if (op === "close") { close(); return true; }
    return null;
  };
}
