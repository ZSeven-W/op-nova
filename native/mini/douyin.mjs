import { feed } from "./scenes/feed.js";
import play from "./core.js";
import runtime from "./runtime.js";

const notify = dy.deferFeedReady();
const canvas = document.getElementById("play");
let ready = false,
  first = true,
  area = null,
  scene = "",
  visible = false,
  handler = null;
const input = {},
  events = {};
function viewport() {
  const w = window.innerWidth,
    h = window.innerHeight,
    outer = scene !== "detail";
  const inset = outer ? 0.2 : 0.12;
  const rect = area && area.safeArea;
  let left = rect ? rect.left : w * inset,
    top = rect ? rect.top : h * 0.15;
  let right = rect ? rect.right : w * (1 - inset),
    bottom = rect ? rect.bottom : h * (outer ? 0.75 : 0.9);
  for (const avoid of (area && area.avoidAreas) || []) {
    if (avoid.bottom <= top || avoid.top >= bottom || avoid.left >= right || avoid.right <= left) continue;
    if (avoid.left > w * 0.6) right = Math.min(right, avoid.left);
    else if (avoid.right < w * 0.4) left = Math.max(left, avoid.right);
    else if (avoid.top > h * 0.5) bottom = Math.min(bottom, avoid.top);
    else if (avoid.bottom < h * 0.5) top = Math.max(top, avoid.bottom);
  }
  return {
    windowWidth: w,
    windowHeight: h,
    pixelRatio: window.devicePixelRatio,
    safeArea: { left, top, width: Math.max(1, right - left), height: Math.max(1, bottom - top) },
  };
}
const host = {
  createCanvas() {
    if (first) {
      first = false;
      return canvas;
    }
    return document.createElement("canvas");
  },
  createImage() {
    return new Image();
  },
  getWindowInfo: viewport,
  onTouchStart(fn) {
    input.down = (p) => fn({ changedTouches: [p] });
  },
  onTouchMove(fn) {
    input.move = (p) => fn({ changedTouches: [p] });
  },
  onTouchEnd(fn) {
    input.up = (p) => fn({ changedTouches: [p] });
  },
  onTouchCancel(fn) {
    input.cancel = (p) => fn({ changedTouches: [p] });
  },
  onShow(fn) {
    events.show = fn;
  },
  onHide(fn) {
    events.hide = fn;
  },
  onWindowResize(fn) {
    events.resize = fn;
  },
  showModal(err) {
    console.error(err.content);
  },
  painted() {
    if (!ready && visible && handler) {
      ready = true;
      notify();
    }
  },
};
play(host, runtime);
for (const kind of ["down", "move", "up", "cancel"]) {
  canvas.addEventListener("pointer" + kind, (e) => {
    if (visible && handler)
      handler(kind, { identifier: e.pointerId, clientX: e.clientX, clientY: e.clientY });
  });
}
dy.watchSafeArea((next) => {
  area = next;
  events.resize();
});
dy.onLifecycleChange((state) => {
  scene = state.scene || "feed";
  visible = state.visible;
  handler = null;
  events.hide();
  if (!visible) return;
  if (scene === "feed") {
    handler = feed(input);
    events.show();
    return;
  }
  import("./scenes/detail.js")
    .then((m) => {
      if (visible && scene === "detail") {
        handler = m.detail(input);
        events.show();
      }
    })
    .catch(console.error);
});
