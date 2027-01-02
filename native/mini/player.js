// One loop for offline H5 and the WeChat Game host. No eval, network or DOM
// shim. Keep input in the same logical coordinate system as the native engine.
const W = data.portrait ? 720 : 1280,
  H = data.portrait ? 1280 : 720;
const makeCanvas = () => (host ? host.createCanvas() : document.createElement("canvas"));
const canvas = host ? makeCanvas() : document.getElementById("play");
const ctx = canvas.getContext("2d");
const images = [],
  textures = [],
  input = {
    mx: W / 2, my: H / 2, dx: 0, dy: 0, fire: false, click: false, down: {}, hit: {},
    pose: { yaw: 0, pitch: 0, roll: 0, available: false },
  };
const decode = (s) =>
  host && host.base64ToArrayBuffer
    ? host.base64ToArrayBuffer(s)
    : Uint8Array.from(atob(s), (c) => c.charCodeAt(0)).buffer;
const audio = typeof novaAudio === "function" ? novaAudio(host, data, decode) : null;
const savePrefix = "nova_save:" + String(data.title || "game").slice(0, 32) + ":";
const saveFallback = new Map();
function saveReadRaw(k) {
  try {
    if (host && host.getStorageSync) return host.getStorageSync(k) || null;
    if (typeof localStorage !== "undefined") return localStorage.getItem(k);
  } catch {}
  return saveFallback.get(k) || null;
}
function saveWriteRaw(k, v) {
  try {
    if (host && host.setStorageSync) { host.setStorageSync(k, v); return; }
    if (typeof localStorage !== "undefined") { localStorage.setItem(k, v); return; }
  } catch {}
  saveFallback.set(k, v);
}
function saveDelRaw(k) {
  try {
    if (host && host.removeStorageSync) { host.removeStorageSync(k); return; }
    if (typeof localStorage !== "undefined") { localStorage.removeItem(k); return; }
  } catch {}
  saveFallback.delete(k);
}
const saveIndexKey = savePrefix + "__keys__";
function saveKeysList() {
  try {
    const raw = saveReadRaw(saveIndexKey);
    const list = raw ? JSON.parse(raw) : [];
    return Array.isArray(list) ? list : [];
  } catch { return []; }
}
const save = {
  set(slot, value, version = 1) {
    const raw = JSON.stringify({ version, updated_at: Math.floor(Date.now() / 1000), data: value });
    if (raw.length > 262144) return false;
    const keys = saveKeysList();
    if (!keys.includes(slot)) {
      if (keys.length >= 16) return false;
      keys.push(slot);
      keys.sort();
      saveWriteRaw(saveIndexKey, JSON.stringify(keys));
    }
    saveWriteRaw(savePrefix + slot, raw);
    return true;
  },
  get(slot, fallback = null) {
    const raw = saveReadRaw(savePrefix + slot);
    if (!raw) return fallback;
    try { return JSON.parse(raw).data; } catch { return fallback; }
  },
  meta(slot) {
    const raw = saveReadRaw(savePrefix + slot);
    if (!raw) return null;
    try {
      const o = JSON.parse(raw);
      return { version: o.version || 1, updatedAt: o.updated_at || 0, bytes: raw.length };
    } catch { return null; }
  },
  del(slot) {
    const keys = saveKeysList().filter((k) => k !== slot);
    saveWriteRaw(saveIndexKey, JSON.stringify(keys));
    saveDelRaw(savePrefix + slot);
    return true;
  },
  keys: saveKeysList,
  clear() {
    for (const k of saveKeysList()) saveDelRaw(savePrefix + k);
    saveDelRaw(saveIndexKey);
  },
};
const phys2d = typeof novaPhysics2d === "function" ? novaPhysics2d() : null;
const phys3d = typeof novaPhysics3d === "function" ? novaPhysics3d() : null;
const nav = typeof novaNav === "function" ? novaNav() : null;
const shaders = typeof novaShaders === "function" ? novaShaders(makeCanvas) : null;
const net = typeof novaNet === "function" ? novaNet(host) : null;
const padButtonMap = ["a","b","x","y","lb","rb","lt_btn","rt_btn","back","start","l3","r3","up","down","left","right"];
const prevPadBtns = [{}, {}, {}, {}];
let profOverlayWeb = false;
const profHistWeb = [];
function pollWebGamepads() {
  if (host || typeof navigator === "undefined" || !navigator.getGamepads) return [];
  const gps = navigator.getGamepads() || [];
  const out = [];
  for (let i = 0; i < Math.min(4, gps.length); i++) {
    const gp = gps[i];
    if (!gp || !gp.connected) continue;
    const dz = (v) => (Math.abs(v) <= 0.16 ? 0 : Math.sign(v) * Math.min(1, (Math.abs(v) - 0.16) / 0.84));
    const down = {}, hit = {}, prev = prevPadBtns[i];
    for (let b = 0; b < Math.min(gp.buttons.length, padButtonMap.length); b++) {
      const name = padButtonMap[b];
      if (name === "lt_btn" || name === "rt_btn") continue;
      const on = !!(gp.buttons[b] && (gp.buttons[b].pressed || gp.buttons[b].value > 0.5));
      if (on) { down[name] = true; if (!prev[name]) hit[name] = true; }
      prev[name] = on;
    }
    const lt = gp.buttons[6] ? Number(gp.buttons[6].value || 0) : 0;
    const rt = gp.buttons[7] ? Number(gp.buttons[7].value || 0) : 0;
    out.push({
      id: gp.id || "Gamepad " + (i + 1),
      connected: true,
      axes: [dz(gp.axes[0] || 0), dz(gp.axes[1] || 0), dz(gp.axes[2] || 0), dz(gp.axes[3] || 0), lt, rt],
      down, hit,
    });
  }
  return out;
}
function rumbleWebPad(idx, low, high, durMs) {
  try {
    if (host || typeof navigator === "undefined" || !navigator.getGamepads) return false;
    const gp = (navigator.getGamepads() || [])[idx | 0];
    if (gp && gp.vibrationActuator && gp.vibrationActuator.playEffect) {
      gp.vibrationActuator.playEffect("dual-rumble", {
        duration: Math.max(10, Math.min(5000, durMs | 0)),
        weakMagnitude: Math.max(0, Math.min(1, Number(high) || 0)),
        strongMagnitude: Math.max(0, Math.min(1, Number(low) || 0)),
      });
      return true;
    }
  } catch {}
  return false;
}
const profWeb = {
  stats(scopes, overlay) {
    profOverlayWeb = !!overlay;
    const s = profHistWeb.slice().sort((a, b) => a - b);
    const avg = s.length ? s.reduce((a, b) => a + b, 0) / s.length : 16.67;
    const p95 = s.length ? s[Math.min(s.length - 1, Math.floor(s.length * 0.95))] : 16.67;
    const tail = s.length ? s[s.length - 1] : 16.67;
    return { fps: 1000 / Math.max(0.1, avg), ms: avg, p95, low1: 1000 / Math.max(0.1, tail), drawCalls: 0, scriptMs: 0, overlay: profOverlayWeb, scopes: scopes || {} };
  },
};
let webxrSupported = false, webxrSession = null, webxrIpd = 0.064, webxrActive = false;
const webxrPose = { active: false, mode: "off", head: { x: 0, y: 1.65, z: 0, yaw: 0, pitch: 0, roll: 0 }, hands: [] };
if (!host && typeof navigator !== "undefined" && navigator.xr && navigator.xr.isSessionSupported) {
  navigator.xr.isSessionSupported("immersive-vr").then((ok) => { webxrSupported = !!ok; }).catch(() => {});
}
function xrWeb(op, a = {}) {
  if (op === "info") return { openxrAvailable: false, webxrAvailable: webxrSupported, runtime: webxrSupported ? "WebXR" : "stereo-fallback", active: webxrActive, mode: !webxrActive ? "off" : webxrSession ? "webxr" : "stereo", ipd: webxrIpd };
  if (op === "enter") {
    webxrIpd = Math.max(0.01, Math.min(0.3, Number(a.ipd) || 0.064));
    webxrActive = true;
    webxrPose.active = true;
    webxrPose.mode = webxrSupported ? "webxr" : "stereo";
    if (!host && webxrSupported && !webxrSession && typeof navigator !== "undefined" && navigator.xr && navigator.xr.requestSession) {
      navigator.xr.requestSession("immersive-vr", { optionalFeatures: ["local-floor"] }).then((s) => {
        webxrSession = s;
        s.addEventListener("end", () => { webxrSession = null; webxrActive = false; webxrPose.active = false; webxrPose.mode = "off"; });
      }).catch(() => {});
    }
    return xrWeb("info");
  }
  if (op === "exit") {
    webxrActive = false; webxrPose.active = false; webxrPose.mode = "off";
    if (webxrSession) { try { webxrSession.end(); } catch {} webxrSession = null; }
    return xrWeb("info");
  }
  if (op === "pose") {
    if (input.pose && input.pose.available) {
      webxrPose.head.yaw = input.pose.yaw; webxrPose.head.pitch = input.pose.pitch; webxrPose.head.roll = input.pose.roll;
    }
    return webxrPose;
  }
  return null;
}
// Lightweight Web/WeChat mirror of LevelStore (loaded from data.level).
const webLevel = (() => {
  let doc = data.level ? JSON.parse(JSON.stringify(data.level)) : { version: 1, grid_snap: 0, entities: [] };
  if (!Array.isArray(doc.entities)) doc.entities = [];
  const undo = [], redo = [];
  let editMode = false, selected = null, nid = doc.entities.length + 1;
  const snap = (v) => (doc.grid_snap > 1e-4 ? Math.round(v / doc.grid_snap) * doc.grid_snap : v);
  const pushUndo = () => { if (undo.length >= 64) undo.shift(); undo.push(JSON.parse(JSON.stringify(doc))); redo.length = 0; };
  return function dispatch(op, a = {}) {
    if (op === "entities" || op === "list" || op === "getAll") return doc.entities.map((e) => ({ ...e }));
    if (op === "doc") return { version: doc.version || 1, gridSnap: doc.grid_snap || 0, editMode, selected, undoDepth: undo.length, redoDepth: redo.length, entities: doc.entities.map((e) => ({ ...e })) };
    if (op === "get") return doc.entities.find((e) => e.id === a.id) || null;
    if (op === "add") {
      pushUndo();
      const id = a.id && !doc.entities.some((e) => e.id === a.id) ? String(a.id) : "ent_" + nid++;
      const e = { id, name: String(a.name || id), kind: String(a.kind || "box").toLowerCase(), x: snap(+a.x || 0), y: snap(+a.y || 0), z: snap(+a.z || 0), rx: +a.rx || 0, ry: +a.ry || 0, rz: +a.rz || 0, sx: Math.max(0.05, +(a.sx ?? a.w ?? 1)), sy: Math.max(0.05, +(a.sy ?? a.h ?? 1)), sz: Math.max(0.05, +(a.sz ?? a.d ?? 1)), color: String(a.color || "#7cc4ff"), role: String(a.role || ""), tag: String(a.tag || "") };
      doc.entities.push(e); selected = id; return { ...e };
    }
    if (op === "set" || op === "update" || op === "move") {
      const e = doc.entities.find((x) => x.id === a.id); if (!e) return null;
      pushUndo();
      if (a.x != null) e.x = snap(+a.x); if (a.y != null) e.y = snap(+a.y); if (a.z != null) e.z = snap(+a.z);
      if (a.dx != null) e.x = snap(e.x + +a.dx); if (a.dy != null) e.y = snap(e.y + +a.dy); if (a.dz != null) e.z = snap(e.z + +a.dz);
      if (a.color != null) e.color = String(a.color);
      return { ...e };
    }
    if (op === "duplicate") {
      const o = doc.entities.find((x) => x.id === a.id); if (!o) return null;
      return dispatch("add", { ...o, id: null, x: o.x + (+a.dx || 24), y: o.y + (+a.dy || 0), z: o.z + (+a.dz || 0) });
    }
    if (op === "remove" || op === "delete") {
      const idx = doc.entities.findIndex((x) => x.id === a.id); if (idx < 0) return false;
      pushUndo(); doc.entities.splice(idx, 1); if (selected === a.id) selected = null; return true;
    }
    if (op === "undo") { if (!undo.length) return false; redo.push(JSON.parse(JSON.stringify(doc))); doc = undo.pop(); return true; }
    if (op === "redo") { if (!redo.length) return false; undo.push(JSON.parse(JSON.stringify(doc))); doc = redo.pop(); return true; }
    if (op === "snap") { if (a.grid != null) doc.grid_snap = Math.max(0, Math.min(256, +a.grid || 0)); return doc.grid_snap; }
    if (op === "select") { selected = a.id || null; return selected; }
    if (op === "editMode") { editMode = a.enabled == null ? !editMode : !!a.enabled; return editMode; }
    if (op === "pick2d") {
      const mx = +a.x || 0, my = +a.y || 0;
      for (let i = doc.entities.length - 1; i >= 0; i--) {
        const e = doc.entities[i];
        const hit = e.kind === "circle" ? Math.hypot(mx - e.x, my - e.y) <= Math.max(12, e.sx) : (mx >= e.x && mx <= e.x + e.sx && my >= e.y && my <= e.y + e.sy);
        if (hit) return e.id;
      }
      return null;
    }
    return null;
  };
})();
const webHost = { audio, save, phys2d, phys3d, nav, shaders, net, rumble: rumbleWebPad, prof: profWeb, xr: xrWeb, level: webLevel };
let surface,
  world,
  portraitRenderer,
  portraitCanvas,
  step,
  end,
  last,
  hidden = false,
  scale,
  left,
  top,
  touch;
const physical = new Set(), virtual = new Set();
const overlay = !host && window.NovaPlatform && window.NovaPlatform.controls;
const padContext = overlay ? overlay.getContext("2d") : null;
const pad = typeof novaTouch === "function"
  ? novaTouch(padContext || ctx, (k, on, cancel) => key(k, on, virtual, cancel),
      !!host || !!(window.matchMedia && window.matchMedia("(pointer: coarse)").matches))
  : null;
function resize() {
  const m = host ? (host.getWindowInfo ? host.getWindowInfo() : host.getSystemInfoSync()) : null;
  const w = host ? m.windowWidth : canvas.clientWidth,
    h = host ? m.windowHeight : canvas.clientHeight;
  const d = Math.min(2, (host ? m.pixelRatio : window.devicePixelRatio) || 1, 2048 / Math.max(w, h, 1));
  if (canvas.width !== Math.round(w * d)) canvas.width = Math.round(w * d);
  if (canvas.height !== Math.round(h * d)) canvas.height = Math.round(h * d);
  if (overlay) {
    overlay.width = canvas.width;
    overlay.height = canvas.height;
  }
  const safe = m && m.safeArea;
  const x = safe ? safe.left : 0,
    y = safe ? safe.top : 0;
  const width = safe ? Math.min(w - x, safe.width) : w,
    height = safe ? Math.min(h - y, safe.height) : h;
  scale = Math.min(width / W, height / H) || 1;
  left = x + (width - W * scale) / 2;
  top = y + (height - H * scale) / 2;
  ctx.setTransform(d * scale, 0, 0, d * scale, left * d, top * d);
  if (pad) pad.bind(x, y, width, height, d, (height - H * scale) / 2, (width - W * scale) / 2);
  if (surface) {
    const sw = Math.max(1, Math.round(W * d * scale)),
      sh = Math.max(1, Math.round(H * d * scale));
    if (surface.width !== sw) surface.width = sw;
    if (surface.height !== sh) surface.height = sh;
  }
}
function key(k, pressed, source = physical, cancelled = false) {
  if (pressed) source.add(k);
  else source.delete(k);
  if (physical.has(k) || virtual.has(k)) {
    if (!input.down[k]) input.hit[k] = true;
    input.down[k] = true;
  } else {
    delete input.down[k];
    if (cancelled) delete input.hit[k];
  }
}
function clear() {
  if (pad) pad.release();
  physical.clear();
  virtual.clear();
  input.down = {};
  input.hit = {};
  input.fire = input.click = false;
  input.dx = input.dy = 0;
  touch = null;
  last = null;
}
function start() {
  clear();
  if (audio) audio.stopAll();
  if (phys2d) phys2d("clear", {});
  if (phys3d) phys3d("clear", {});
  if (nav) nav("clear", {});
  end = null;
  step = create(webHost) || level(data, runtime, W, H);
  if (pad) pad.reset(step.touch);
}
function pointer(p, press, release) {
  if (press && audio) audio.unlock();
  const rect = host ? { left: 0, top: 0 } : canvas.getBoundingClientRect();
  const x = ((p.clientX == null ? p.x : p.clientX) - rect.left - left) / scale;
  const y = ((p.clientY == null ? p.y : p.clientY) - rect.top - top) / scale;
  if (press && end) {
    start();
    return;
  }
  if (!press) {
    input.dx += x - input.mx;
    input.dy += y - input.my;
  }
  input.mx = x;
  input.my = y;
  if (press) {
    input.click = true;
    input.fire = true;
  }
  if (release) input.fire = false;
}
let resizePending = false;
function background(value) {
  hidden = value;
  if (audio) audio.setPaused(hidden);
  clear();
  if (!hidden && resizePending) {
    resizePending = false;
    resize();
  }
}
function finger(id, p, phase) {
  if (hidden || !step) return;
  const rect = host ? { left: 0, top: 0 } : canvas.getBoundingClientRect();
  const x = (p.clientX == null ? p.x : p.clientX) - rect.left;
  const y = (p.clientY == null ? p.y : p.clientY) - rect.top;
  if (!end && pad && pad.handle(id, x, y, phase)) return;
  if (phase === "down" && touch == null) {
    touch = id;
    pointer(p, true, false);
  } else if (id === touch) {
    if (phase === "cancel") input.fire = input.click = false;
    else pointer(p, false, phase === "up");
    if (phase === "up" || phase === "cancel") touch = null;
  }
}
function resized() {
  clear();
  if (hidden) resizePending = true;
  else resize();
}
if (host) {
  const touches = (phase) => (e) => {
    if (!e || !e.changedTouches) { clear(); return; }
    for (const p of e.changedTouches) finger(p.identifier == null ? 0 : p.identifier, p, phase);
  };
  host.onTouchStart(touches("down"));
  host.onTouchMove(touches("move"));
  host.onTouchEnd(touches("up"));
  if (host.onTouchCancel) host.onTouchCancel(touches("cancel"));
  host.onHide(() => background(true));
  host.onShow(() => {
    background(false);
    resize();
  });
  if (host.onWindowResize) host.onWindowResize(resized);
} else {
  document.title = data.title;
  window.addEventListener("resize", resized);
  let platformPaused = false;
  const updateVisibility = () => background(platformPaused || document.hidden);
  document.addEventListener("visibilitychange", updateVisibility);
  if (window.NovaPlatform) window.NovaPlatform.bind((value) => {
    platformPaused = value;
    updateVisibility();
  });
  updateVisibility();
  window.addEventListener("blur", clear);
  if (typeof DeviceOrientationEvent !== "undefined" && window.addEventListener) {
    window.addEventListener("deviceorientation", (e) => {
      if (e.alpha == null && e.beta == null && e.gamma == null) return;
      input.pose.yaw = ((e.alpha || 0) * Math.PI) / 180;
      input.pose.pitch = ((e.beta || 0) * Math.PI) / 180;
      input.pose.roll = ((e.gamma || 0) * Math.PI) / 180;
      input.pose.available = true;
    });
  }
  for (const type of ["keydown", "keyup"])
    window.addEventListener(type, (e) => {
      if (type === "keydown" && audio) audio.unlock();
      if (hidden || e.altKey || e.metaKey || e.ctrlKey) return;
      const k = e.key === " " ? "space" : e.key.toLowerCase().replace(/^arrow/, "");
      if (type === "keydown" && k === "f3") { profOverlayWeb = !profOverlayWeb; e.preventDefault(); return; }
      if (type === "keydown" && k === "f2") { webLevel("editMode", {}); e.preventDefault(); return; }
      if (end && type === "keydown" && (k === "enter" || k === "r")) start();
      else key(k, type === "keydown");
      if (["space", "right", "left", "up", "down", "tab"].includes(k)) e.preventDefault();
    });
  canvas.onpointerdown = (e) => {
    if (hidden) return;
    if (canvas.setPointerCapture) canvas.setPointerCapture(e.pointerId);
    if (e.pointerType === "touch") finger(e.pointerId, e, "down");
    else if (e.isPrimary) pointer(e, true, false);
  };
  canvas.onpointermove = (e) => {
    if (hidden) return;
    if (e.pointerType === "touch") finger(e.pointerId, e, "move");
    else if (e.isPrimary) pointer(e, false, false);
  };
  canvas.onpointerup = (e) => {
    if (e.pointerType === "touch") finger(e.pointerId, e, "up");
    else if (e.isPrimary) pointer(e, false, true);
  };
  canvas.onpointercancel = canvas.onlostpointercapture = (e) => {
    if (e.pointerType === "touch") finger(e.pointerId, e, "cancel");
    else input.fire = false;
  };
}
function roundPath(x, y, w, h, r) {
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.arcTo(x + w, y, x + w, y + h, r);
  ctx.arcTo(x + w, y + h, x, y + h, r);
  ctx.arcTo(x, y + h, x, y, r);
  ctx.arcTo(x, y, x + w, y, r);
  ctx.closePath();
}
function rect(x, y, w, h, fill, r = 0) {
  if (!(w > 0 && h > 0)) return;
  ctx.fillStyle = fill;
  r = Math.min(r, w / 2, h / 2);
  if (r <= 0) {
    ctx.fillRect(x, y, w, h);
    return;
  }
  roundPath(x, y, w, h, r);
  ctx.fill();
}
function strokeRect(x, y, w, h, color, r = 0, width = 2) {
  if (!(w > 0 && h > 0)) return;
  ctx.strokeStyle = color;
  ctx.lineWidth = Math.max(0.3, Math.min(128, width));
  r = Math.min(r || 0, w / 2, h / 2);
  if (r <= 0) {
    ctx.strokeRect(x, y, w, h);
    return;
  }
  roundPath(x, y, w, h, r);
  ctx.stroke();
}
function text(value, x, y, size, color, align, weight = 600) {
  ctx.font = Math.round(Math.max(200, Math.min(900, weight)) / 100) * 100 + " " + size + "px sans-serif";
  ctx.fillStyle = color;
  ctx.textAlign = align;
  ctx.textBaseline = "middle";
  ctx.fillText(value, x, y);
}
function sprite(id, x, y, w, h, angle, mirror = false) {
  if (!data.files[id] || !(w > 0 && h > 0)) return;
  let image = images[id];
  if (!image && data.files[id].mesh) {
    if (!portraitRenderer) {
      portraitCanvas = makeCanvas();
      portraitCanvas.width = portraitCanvas.height = 512;
      portraitRenderer = runtime.renderer(portraitCanvas, data, decode);
    }
    portraitRenderer.draw(id, angle + 0.49);
    image = portraitCanvas;
    angle = 0;
  }
  if (!image) return;
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(angle || 0);
  if (mirror) ctx.scale(-1, 1);
  ctx.drawImage(image, -w / 2, -h / 2, w, h);
  ctx.restore();
}
function paint(commands, dt) {
  rect(0, 0, W, H, "#0d1020");
  let drawn = false;
  for (const c of commands) {
    const [kind, x, y, w, h, color, r] = c;
    switch (kind) {
      case "rect":
        rect(x, y, w, h, color, r);
        break;
      case "strokeRect":
        strokeRect(x, y, w, h, color, r, c[7]);
        break;
      case "gradient": {
        const a = (c[7] * Math.PI) / 180,
          dx = Math.cos(a),
          dy = Math.sin(a),
          d = (Math.abs(dx * w) + Math.abs(dy * h)) / 2;
        const g = ctx.createLinearGradient(
          x + w / 2 - dx * d,
          y + h / 2 - dy * d,
          x + w / 2 + dx * d,
          y + h / 2 + dy * d
        );
        g.addColorStop(0, color);
        g.addColorStop(1, r);
        rect(x, y, w, h, g, c[8]);
        break;
      }
      case "glow": {
        if (w <= 0) break;
        const g = ctx.createRadialGradient(x, y, 0, x, y, w);
        g.addColorStop(0, h);
        g.addColorStop(1, "rgba(0,0,0,0)");
        rect(x - w, y - w, w * 2, w * 2, g);
        break;
      }
      case "arc":
        ctx.beginPath();
        ctx.arc(x, y, Math.max(0, w), h, h + Math.min(2 * Math.PI, Math.max(0, color - h)));
        ctx.strokeStyle = r;
        ctx.lineWidth = c[7];
        ctx.stroke();
        break;
      case "circle":
      case "ring":
        ctx.beginPath();
        ctx.arc(x, y, Math.max(w, 0), 0, Math.PI * 2);
        if (kind === "ring") {
          ctx.lineWidth = color;
          ctx.strokeStyle = h;
          ctx.stroke();
        } else {
          ctx.fillStyle = h;
          ctx.fill();
        }
        break;
      case "line":
        ctx.beginPath();
        ctx.moveTo(x, y);
        ctx.lineTo(w, h);
        ctx.strokeStyle = color;
        ctx.lineWidth = r;
        ctx.stroke();
        break;
      case "poly":
        ctx.beginPath();
        for (let i = 0; i + 1 < x.length; i += 2) ctx.lineTo(x[i], x[i + 1]);
        ctx.closePath();
        ctx.fillStyle = y;
        ctx.fill();
        break;
      case "sprite":
        sprite(data.roles[x], y, w, h, color, r, c[7]);
        break;
      case "image":
        sprite(x, y, w, h, color, r);
        break;
      case "shader":
        if (shaders) shaders.draw(ctx, x, y, w, h, color, r || {});
        break;
      case "postfx": {
        const opts = y && typeof y === "object" ? y : {};
        if (x === "vignette") {
          const s = Math.max(0, Math.min(1, Number(opts.strength ?? 0.45)));
          const g = ctx.createRadialGradient(W / 2, H / 2, Math.min(W, H) * 0.25, W / 2, H / 2, Math.hypot(W, H) * 0.55);
          g.addColorStop(0, "rgba(0,0,0,0)");
          g.addColorStop(1, "rgba(0,0,0," + s + ")");
          rect(0, 0, W, H, g);
        } else if (x === "bloom") {
          const s = Math.max(0, Math.min(0.8, Number(opts.intensity ?? 0.25)));
          const g = ctx.createRadialGradient(W / 2, H / 2, 0, W / 2, H / 2, Math.max(W, H) * 0.6);
          g.addColorStop(0, "rgba(255,240,210," + (s * 0.45) + ")");
          g.addColorStop(1, "rgba(255,240,210,0)");
          rect(0, 0, W, H, g);
        } else if (x === "crt") {
          const s = Math.max(0, Math.min(0.8, Number(opts.strength ?? 0.22)));
          const stepY = Math.max(3, Number(opts.scanlines ?? 4));
          ctx.fillStyle = "rgba(0,0,0," + s + ")";
          for (let sy = 0; sy < H; sy += stepY) ctx.fillRect(0, sy, W, 1);
        } else if (x === "chromatic") {
          const s = Math.max(0, Math.min(0.6, Number(opts.strength ?? 0.18)));
          const strip = Math.max(2, Math.min(24, Number(opts.offset ?? 6)));
          rect(0, 0, strip, H, "rgba(255,30,80," + s + ")");
          rect(W - strip, 0, strip, H, "rgba(30,220,255," + s + ")");
        } else if (x === "grade") {
          rect(0, 0, W, H, opts.tint || "rgba(255,220,180,0.12)");
        } else if (x === "shockwave") {
          const cx = Number(opts.x ?? W / 2), cy = Number(opts.y ?? H / 2), rad = Number(opts.radius ?? 120);
          if (rad > 0) {
            ctx.beginPath();
            ctx.arc(cx, cy, rad, 0, Math.PI * 2);
            ctx.strokeStyle = opts.color || "rgba(160,235,255,0.65)";
            ctx.lineWidth = Math.max(1, Number(opts.width ?? 12));
            ctx.stroke();
          }
        } else if (x === "blur" || x === "backdropBlur" || x === "glass") {
          const bx = opts.w != null ? Number(opts.x || 0) : 0;
          const by = opts.h != null ? Number(opts.y || 0) : 0;
          const bw = opts.w != null ? Number(opts.w) : W;
          const bh = opts.h != null ? Number(opts.h) : H;
          const rad = Math.max(0, Number(opts.radius ?? (x === "glass" ? 14 : 0)));
          if (bw > 0 && bh > 0) {
            rect(bx, by, bw, bh, opts.tint || (x === "glass" ? "rgba(210,232,255,0.16)" : "rgba(14,18,28,0.22)"), rad);
            if (x === "glass") strokeRect(bx, by, bw, bh, "rgba(255,255,255,0.28)", rad, 1.5);
          }
        }
        break;
      }
      case "camera":
        if (drawn) break;
        if (!world) {
          surface = makeCanvas();
          resize();
          world = scene3D(surface, decode, textures);
        }
        world(commands, c, dt);
        ctx.drawImage(surface, 0, 0, W, H);
        drawn = true;
        break;
    }
  }
  for (const c of commands) if (c[0] === "text") text(...c.slice(1));
}
function fail(err) {
  if (!host) {
    const msg = document.getElementById("status");
    msg.hidden = false;
    msg.textContent = "游戏加载失败 · " + err.message;
  } else {
    host.showModal({ title: "游戏加载失败", content: String(err.message), showCancel: false });
  }
}
function tick(now) {
  try {
    if (!hidden && !end) {
      const dt = last == null ? 1 / 60 : Math.min(0.05, Math.max(0.001, (now - last) / 1000));
      last = now;
      if (pad) input.touch = pad.touch;
      input.pads = pollWebGamepads();
      if (profHistWeb.length >= 120) profHistWeb.shift();
      profHistWeb.push(dt * 1000);
      const [commands, result] = JSON.parse(step(dt, JSON.stringify(input), pad && pad.observe));
      if (padContext) padContext.clearRect(0, 0, overlay.width, overlay.height);
      if (pad && !padContext && ctx.clearRect && (left > 0 || top > 0)) {
        // Remove controls previously drawn in the unused letterbox.
        ctx.clearRect(-left / scale, -top / scale, W + 2 * left / scale, H + 2 * top / scale);
      }
      paint(commands, dt);
      if (profOverlayWeb) {
        const st = profWeb.stats({}, true);
        rect(12, 12, 248, 56, "rgba(8,12,22,0.84)", 8);
        text(`FPS ${Math.round(st.fps)} · ${st.ms.toFixed(1)}ms · P95 ${st.p95.toFixed(1)}ms`, 22, 30, 13, "#8ff5d4", "left", 650);
        text(`1%L ${Math.round(st.low1)} · Draws ${commands.length}`, 22, 50, 12, "#d5e2ff", "left", 500);
      }
      if (pad && !result) pad.draw();
      if (host && host.painted) host.painted();
      end = result;
      input.hit = {};
      input.dx = input.dy = 0;
      input.click = false;
      if (end) {
        rect(0, 0, W, H, "rgba(4,7,16,.72)");
        text(end[0] ? "目标达成" : "挑战结束", W / 2, H / 2 - 74, 46, "#f7f9ff", "center");
        const msg = String(end[1]);
        text(msg, W / 2, H / 2, Math.min(26, (W - 60) / Math.max(1, msg.length)), "#e4e6f1", "center");
        text("点击再玩一局", W / 2, H / 2 + 87, 27, "#75f0ca", "center");
      }
      if (!host && window.NovaPlatform) window.NovaPlatform.painted(now, !!end);
    }
    requestAnimationFrame(tick);
  } catch (e) {
    fail(e);
  }
}
resize();
Promise.all([
  ...data.files.map(
    (file, i) =>
      file.url &&
      new Promise((ok, bad) => {
        const im = host ? host.createImage() : new Image();
        images[i] = im;
        im.onload = () => ok();
        im.onerror = () => bad(Error("无法读取 " + file.url));
        im.src = file.url;
      })
  ),
  ...(Array.isArray(data.textures) ? data.textures : []).map(
    (url, i) =>
      url &&
      new Promise((ok, bad) => {
        const im = host ? host.createImage() : new Image();
        textures[i] = im;
        im.onload = () => ok();
        im.onerror = () => bad(Error("无法读取 " + url));
        im.src = url;
      })
  ),
])
  .then(() => {
    if (!host) document.getElementById("status").hidden = true;
    start();
    requestAnimationFrame(tick);
  })
  .catch(fail);
