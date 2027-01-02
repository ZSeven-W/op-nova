// Web & WeChat multiplayer client mirroring Rust src/multiplayer.rs (g.net).
// Uses native WebSocket / wx.connectSocket when connected to a LAN host,
// and cleanly degrades when offline or in headless VM.
function novaNet(host) {
  let sock = null, connected = false, id = null, peers = [], state = null;
  const inbox = [];

  function close() {
    if (sock) { try { sock.close(); } catch {} sock = null; }
    connected = false; id = null; peers = [];
  }

  function handleMsg(raw) {
    try {
      const ev = JSON.parse(typeof raw === "string" ? raw : String(raw));
      if (ev.type === "welcome") { id = ev.id; peers = ev.peers || []; connected = true; return; }
      if (ev.type === "state") state = ev.data;
      if (ev.type === "join" && ev.from && !peers.includes(ev.from)) peers.push(ev.from);
      if (ev.type === "leave") peers = peers.filter((p) => p !== ev.from);
      if (inbox.length >= 128) inbox.shift();
      inbox.push(ev);
    } catch {}
  }

  return function dispatch(op, a = {}) {
    if (op === "connect") {
      close();
      const url = String(a.url || "");
      if (!url) return { ok: false, error: "missing url" };
      const full = a.id ? url + (url.includes("?") ? "&id=" : "?id=") + encodeURIComponent(a.id) : url;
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
        return { ok: true, id, isHost: false, peers };
      } catch (e) {
        return { ok: false, error: String(e && e.message || e) };
      }
    }
    if (op === "host") return { ok: false, error: "Browser/MiniGame peers connect to a desktop LAN host" };
    if (op === "status") return { connected, id, isHost: false, peers: peers.slice() };
    if (op === "broadcast" && sock) {
      try { const msg = JSON.stringify({ type: "broadcast", data: a.data ?? null }); sock.send ? sock.send(host ? { data: msg } : msg) : null; return true; } catch { return false; }
    }
    if (op === "send" && sock) {
      try { const msg = JSON.stringify({ type: "send", to: a.to || "", data: a.data ?? null }); sock.send ? sock.send(host ? { data: msg } : msg) : null; return true; } catch { return false; }
    }
    if (op === "poll") { const out = inbox.slice(); inbox.length = 0; return out; }
    if (op === "state") return state;
    if (op === "close") { close(); return true; }
    return null;
  };
}
