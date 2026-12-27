"use strict";
const toggle = document.getElementById("toggle");
const resume = document.getElementById("resume");
const fullscreen = document.getElementById("fullscreen");
let pause;
function setPause(on) {
  if (!pause) return;
  release();
  pause(on);
  document.body.classList.toggle("paused", on);
  toggle.textContent = on ? "继续" : "暂停";
  toggle.setAttribute("aria-pressed", String(on));
  if (!on) toggle.blur();
}
window.NovaPlatform = {
  bind(listener) {
    pause = listener;
  },
  painted() {},
};
toggle.onclick = () => setPause(!document.body.classList.contains("paused"));
resume.onclick = () => setPause(false);
document.getElementById("restart").onclick = () => location.reload();
if (!document.fullscreenEnabled) fullscreen.hidden = true;
else
  fullscreen.onclick = async () => {
    try {
      await document.documentElement.requestFullscreen();
      await screen.orientation?.lock?.("landscape");
    } catch {
      // Fullscreen and rotating the device are optional.
    }
  };
window.addEventListener("keydown", (event) => {
  if (event.repeat || event.altKey || event.ctrlKey || event.metaKey) return;
  if (event.key.toLowerCase() === "p") toggle.click();
});

// Forward the two independent touch controls to the same input used by the desktop game.
const stick = document.getElementById("stick");
const knob = document.getElementById("knob");
const pressed = new Set();
let active = null;
function key(name, on) {
  if (on === pressed.has(name)) return;
  if (on) pressed.add(name);
  else pressed.delete(name);
  window.dispatchEvent(new KeyboardEvent(on ? "keydown" : "keyup", { key: name }));
}
function move(e) {
  if (e.pointerId !== active) return;
  const r = stick.getBoundingClientRect(),
    dx = (e.clientX - r.left) / r.width - 0.5,
    dy = (e.clientY - r.top) / r.height - 0.5;
  const len = Math.hypot(dx, dy),
    m = (r.width * 0.29) / Math.max(0.29, len);
  knob.style.transform = "translate(" + dx * m + "px," + dy * m + "px)";
  const threshold = Math.max(0.065, len * 0.38);
  key("ArrowLeft", dx < -threshold);
  key("ArrowRight", dx > threshold);
  key("ArrowUp", dy < -threshold);
  key("ArrowDown", dy > threshold);
}
function release() {
  active = null;
  knob.style.transform = "";
  for (const k of [...pressed]) key(k, false);
}
stick.onpointerdown = (e) => {
  if (active !== null) return;
  active = e.pointerId;
  stick.setPointerCapture(active);
  move(e);
};
stick.onpointermove = move;
stick.onlostpointercapture =
  stick.onpointerup =
  stick.onpointercancel =
    (e) => {
      if (active === e.pointerId) release();
    };
document.getElementById("dash").onclick = (e) => {
  key(" ", true);
  key(" ", false);
  e.currentTarget.blur();
};
for (const event of ["blur", "resize", "pagehide"]) window.addEventListener(event, release);
document.addEventListener("visibilitychange", release);
