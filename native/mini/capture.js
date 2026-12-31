// Opt-in capture for temporary phone sessions only. Read just the logical
// game canvas. No camera, audio, screenshare, keyboard or background buffer.
function captureTools(sheet, trigger, showFeedback, labels) {
  const source = document.getElementById("play");
  const bar = document.createElement("div");
  bar.className = "media-options";
  bar.innerHTML = '<button type="button" id="add-frame"></button><button type="button" id="record"></button>';
  const tools = document.createElement("section");
  tools.className = "clip";
  tools.innerHTML = '<button type="button" id="frame-preview"><img draggable="false" alt=""><i hidden></i></button>' +
    '<div class="transport"><button type="button" id="preview-toggle"></button>' +
    '<input type="range" min="0" value="0" step="1"><time></time></div>' +
    '<div class="pin-bar"><small></small><button type="button" id="clear-media"></button></div>' +
    '<small class="privacy"></small>';
  const side = sheet.querySelector(".form");
  side.insertBefore(bar, side.querySelector(".foot"));
  sheet.prepend(tools);
  const take = bar.querySelector("#add-frame");
  const record = bar.querySelector("#record");
  const slide = tools.querySelector("input");
  const toggle = tools.querySelector("#preview-toggle");
  const shot = tools.querySelector("#frame-preview");
  const img = shot.querySelector("img");
  const pin = shot.querySelector("i");
  const hint = tools.querySelector(".pin-bar small");
  const remove = tools.querySelector("#clear-media");
  take.textContent = labels.still;
  record.textContent = labels.capture;
  remove.textContent = labels.remove;
  tools.querySelector(".privacy").textContent = labels.consent;
  slide.setAttribute("aria-label", labels.replay);
  shot.setAttribute("aria-label", labels.mark);
  shot.classList.toggle("portrait", labels.portrait);
  const width = labels.portrait ? 270 : 480, height = labels.portrait ? 480 : 270;
  let recording = false, started = null, next = 0, latest = 0, ended = false;
  let frames = [], mark = null, index = 0, timer = null, buffer = null;
  const points = new Map();
  const message = sheet.querySelector("output");
  function contact(e) {
    if (!recording) return;
    if (e.type === "pointerup" || e.type === "pointercancel") points.delete(e.pointerId);
    else if (e.buttons || e.type === "pointerdown") points.set(e.pointerId, [e.clientX, e.clientY]);
  }
  for (const name of ["pointerdown", "pointermove", "pointerup", "pointercancel"]) {
    source.addEventListener(name, contact);
  }
  function capture(time, still = false) {
    const W = still ? width * 2 : width, H = still ? height * 2 : height;
    if (!buffer || buffer.width !== W) {
      buffer = document.createElement("canvas");
      buffer.width = W;
      buffer.height = H;
    }
    const ctx = buffer.getContext("2d");
    const z = Math.min(source.width / W, source.height / H);
    if (!ctx || !(z > 0)) throw new Error();
    const left = (source.width - W * z) / 2, top = (source.height - H * z) / 2;
    ctx.drawImage(source, left, top, W * z, H * z, 0, 0, W, H);
    const box = source.getBoundingClientRect();
    for (const [sx, sy] of points.values()) {
      const x = ((sx - box.x) * source.width / box.width - left) / z;
      const y = ((sy - box.y) * source.height / box.height - top) / z;
      ctx.beginPath();
      ctx.arc(x, y, 10, 0, Math.PI * 2);
      ctx.fillStyle = "#66edc555";
      ctx.fill();
      ctx.strokeStyle = "#ecfff9";
      ctx.lineWidth = 1.75;
      ctx.stroke();
    }
    for (const quality of (still ? [0.9, 0.73, 0.49] : [0.8, 0.52, 0.31])) {
      const data = buffer.toDataURL("image/jpeg", quality);
      if (data.startsWith("data:image/jpeg;base64,") && data.length < (still ? 214000 : 59500)) {
        frames.push([time, data.slice(data.indexOf(",") + 1)]);
        return;
      }
    }
    throw new Error();
  }
  function stopPreview() {
    clearTimeout(timer);
    timer = null;
    toggle.textContent = labels.replay;
  }
  function select(i) {
    if (!frames[i]) return;
    index = i;
    slide.value = i;
    img.src = "data:image/jpeg;base64," + frames[i][1];
    tools.querySelector("time").textContent = (frames[i][0] / 1000).toFixed(2) + " s";
    pin.hidden = !mark || mark.frame !== i;
    if (!pin.hidden) {
      pin.style.left = mark.x / 10 + "%";
      pin.style.top = mark.y / 10 + "%";
    }
    hint.textContent = !mark ? labels.mark : labels.position + (frames.length > 1
      ? " · " + (frames[mark.frame][0] / 1000).toFixed(2) + " s"
      : " · " + Math.round(mark.x / 10) + "% × " + Math.round(mark.y / 10) + "%");
  }
  function preview() {
    if (timer != null) { stopPreview(); return; }
    if (index + 1 === frames.length) select(0);
    toggle.textContent = labels.pause;
    function advance() {
      if (index + 1 === frames.length) { stopPreview(); return; }
      timer = setTimeout(() => { select(index + 1); advance(); }, frames[index + 1][0] - frames[index][0]);
    }
    advance();
  }
  toggle.onclick = preview;
  slide.oninput = () => { stopPreview(); select(Number(slide.value)); };
  shot.onclick = (e) => {
    if (!frames.length || remove.disabled) return;
    stopPreview();
    const rect = img.getBoundingClientRect();
    const pos = (value) => Math.max(0, Math.min(1000, Math.round(value * 1000)));
    const x = pos((e.clientX - rect.x) / rect.width), y = pos((e.clientY - rect.y) / rect.height);
    mark = mark && mark.frame === index && Math.hypot(x - mark.x, y - mark.y) < 55
      ? null : { frame: index, x, y };
    select(index);
  };
  function display() {
    stopPreview();
    sheet.classList.toggle("has-clip", frames.length > 0);
    tools.querySelector(".transport").hidden = frames.length < 2;
    slide.max = String(Math.max(0, frames.length - 1));
    if (frames.length) select(frames.length - 1);
    else img.removeAttribute("src");
    record.disabled = ended;
  }
  function indicator() {
    trigger.classList.toggle("recording", recording);
    trigger.setAttribute("aria-label", recording ? labels.stop : labels.feedback);
    trigger.title = recording ? labels.stop : labels.feedback;
    trigger.dataset.seconds = "6";
  }
  function reset() {
    recording = false;
    started = null;
    buffer = null;
    points.clear();
    frames = [];
    mark = null;
    indicator();
    display();
  }
  function fail() {
    reset();
    if (!sheet.open) showFeedback();
    message.textContent = labels.recordError;
  }
  take.onclick = () => {
    try { capture(0, true); buffer = null; display(); } catch { fail(); }
  };
  remove.onclick = () => { reset(); message.textContent = ""; };
  record.onclick = () => {
    if (ended) return;
    reset();
    next = latest = 0;
    recording = true;
    indicator();
    sheet.close();
  };
  function finish() {
    // A manual stop between sample times still needs the frame the player saw.
    if (frames.length < 50 && (!frames.length || frames[frames.length - 1][0] < latest)) {
      try { capture(latest); } catch { fail(); return; }
    }
    recording = false;
    points.clear();
    buffer = null;
    indicator();
    showFeedback();
    display();
  }
  function painted(now, complete) {
    ended = complete;
    record.disabled = ended;
    if (!recording) return;
    try {
      if (started == null) started = now;
      const ms = Math.min(6000, Math.max(0, Math.round(now - started)));
      latest = ms;
      if (ms >= next || ended || ms === 6000) {
        if (!frames.length || frames[frames.length - 1][0] < ms) capture(ms);
        next = (Math.floor(ms / 125) + 1) * 125;
        trigger.dataset.seconds = String(Math.ceil((6000 - ms) / 1000));
      }
      if (ended || ms === 6000 || frames.length >= 50) finish();
    } catch { fail(); }
  }
  for (const name of ["blur", "pagehide"]) window.addEventListener(name, () => {
    stopPreview();
    if (recording) reset();
  });
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) { stopPreview(); if (recording) reset(); }
  });
  display();
  return {
    painted,
    reset,
    click() { if (recording) finish(); else showFeedback(); },
    close() { if (!recording) reset(); },
    lock(busy) {
      take.disabled = busy;
      record.disabled = busy || ended;
      remove.disabled = busy;
      if (busy) stopPreview();
    },
    payload(text) { return frames.length ? JSON.stringify({ text, frames, mark }) : null; },
  };
}
