// Optional keyboard bridge for a portable script. Touch coordinates are in
// CSS points inside the safe viewport, independent of the game's resolution.
function novaTouch(ctx, key, coarse) {
  const directions = ["left", "right", "up", "down"], wasd = ["a", "d", "w", "s"];
  const known = new Set(), held = new Set(), owners = new Map();
  const buttonKey = (k) => typeof k === "string" && /^(space|shift|[a-z0-9])$/.test(k);
  let config, enabled, usesPointer, dirty, movement = [], buttons = [], frame;
  let menu, stick, pads, activeStick, knobX, knobY;
  function press(k, value, cancelled = false) {
    if (!k || held.has(k) === value) return;
    if (value) held.add(k);
    else held.delete(k);
    key(k, value, cancelled);
  }
  function release() {
    for (const k of held) press(k, false, true);
    owners.clear();
    activeStick = null;
    knobX = knobY = 0;
  }
  function reset(mapping) {
    release();
    config = mapping;
    known.clear();
    usesPointer = false;
    dirty = true;
    movement = [];
    buttons = [];
    layout();
  }
  function bind(x, y, w, h, density, margin, side) {
    release();
    frame = { x, y, w, h, density, margin, side };
    layout();
  }
  function layout() {
    menu = stick = null;
    pads = [];
    if (!frame || !coarse || config === false || !(movement.length || buttons.length)) return;
    const { x, y, w, h, margin } = frame;
    const scale = Math.min(1.18, w / 345, h / 294);
    const r = 48 * scale, edge = 19 * scale;
    // Keep controls in the spare space if game and phone orientations differ.
    const bottom = y + h - Math.max(r + edge, Math.min(margin / 2, r * 2.3));
    const fullBleed = margin < 48 && frame.side < 52;
    menu = { x: x + w - 29, y: y + (fullBleed ? h * 0.36 : 26) };
    if (!(enabled == null ? (!usesPointer || margin > r * 2.7) : enabled)) return;
    if (movement.length) stick = { x: x + r + edge, y: bottom, r };
    const positions = [[0, 0], [-61, -17], [-12, -62], [-73, -79]];
    pads = buttons.map((k, i) => ({
      x: x + w - (48 - positions[i][0]) * scale,
      y: bottom + (18 + positions[i][1]) * scale,
      r: (i ? 24 : 28) * scale, k,
    }));
  }
  function update() {
    if (!dirty || owners.size) return;
    dirty = false;
    if (config && typeof config === "object") {
      movement = config.stick === "arrows" ? directions : config.stick === "wasd" ? wasd : [];
      buttons = Array.isArray(config.buttons) ? config.buttons.filter(buttonKey) : [];
    } else {
      const axes = (list) => (known.has(list[0]) && known.has(list[1])) ||
                             (known.has(list[2]) && known.has(list[3]));
      movement = directions.some((k) => known.has(k)) ? directions : axes(wasd) ? wasd : [];
      buttons = [...known].filter((k) => buttonKey(k) && !(movement.length && wasd.includes(k)));
      // Prefer the primary action without duplicating a direction alias.
      buttons.sort((a, b) => Number(b === "space") - Number(a === "space"));
    }
    buttons = [...new Set(buttons)].filter((k) => !movement.includes(k)).slice(0, 4);
    layout();
  }
  // Observe the actual reads, including aliases and computed keys. No source
  // scanning, eval, extra simulation step or fake key presses.
  const keys = {
    get(obj, k) {
      if (!known.has(k) && (buttonKey(k) || directions.includes(k))) {
        known.add(k);
        dirty = true;
      }
      return obj[k];
    },
  };
  const pointer = {
    get(obj, k) {
      if (!usesPointer && (k === "click" || k === "fire" || k === "mx" || k === "my")) {
        usesPointer = true;
        dirty = true;
      }
      return obj[k];
    },
  };
  function observe(input) {
    input.down = new Proxy(input.down, keys);
    input.hit = new Proxy(input.hit, keys);
    return new Proxy(input, pointer);
  }
  function moveStick(x, y, cancelled = false) {
    const dx = x - stick.x, dy = y - stick.y, len = Math.hypot(dx, dy);
    const f = Math.min(1, (stick.r * 0.61) / Math.max(len, 1));
    knobX = dx * f;
    knobY = dy * f;
    const threshold = Math.max(0.16 * stick.r, 0.38 * len);
    [-dx, dx, -dy, dy].forEach((v, i) => press(movement[i], v > threshold, cancelled));
  }
  function handle(id, x, y, phase) {
    if (!coarse) { coarse = true; dirty = true; }
    if (!menu) return false;
    const within = (b, r) => Math.hypot(x - b.x, y - b.y) <= r;
    if (phase === "down") {
      if (within(menu, 22)) {
        release();
        enabled = !(stick || pads.length);
        layout();
        return true;
      }
      if (stick && within(stick, stick.r + 9)) {
        if (activeStick !== null) return true;
        activeStick = id;
        owners.set(id, stick);
      } else {
        const b = pads.find((p) => within(p, p.r + 4));
        if (!b) return false;
        if ([...owners.values()].includes(b)) return true;
        owners.set(id, b);
      }
    }
    const control = owners.get(id);
    if (!control) return false;
    const up = phase === "up" || phase === "cancel";
    if (control === stick) {
      if (up) {
        activeStick = null;
        moveStick(stick.x, stick.y, phase === "cancel");
      } else moveStick(x, y);
    } else press(control.k, !up && within(control, control.r * 1.6), phase === "cancel");
    if (up) owners.delete(id);
    return true;
  }
  function disc(x, y, r, fill, edge, width = 1) {
    ctx.beginPath();
    ctx.arc(x, y, r, 0, Math.PI * 2);
    ctx.fillStyle = fill;
    ctx.fill();
    if (edge) {
      ctx.lineWidth = width;
      ctx.strokeStyle = edge;
      ctx.stroke();
    }
  }
  function trace(points, color, width) {
    ctx.beginPath();
    for (let j = 0; j < points.length; j += 2) {
      if (j === 0) ctx.moveTo(points[j], points[j + 1]);
      else ctx.lineTo(points[j], points[j + 1]);
    }
    ctx.lineWidth = width;
    ctx.strokeStyle = color;
    ctx.stroke();
  }
  function draw() {
    update();
    if (!menu) return;
    const d = frame.density, ink = "#eefff9", mint = "#83f1cf";
    ctx.save();
    ctx.setTransform(d, 0, 0, d, 0, 0);
    ctx.lineCap = ctx.lineJoin = "round";
    if (stick) {
      const { x, y, r } = stick;
      const live = activeStick !== null;
      disc(x, y, r, "#10162777", live ? "#90ffe2dd" : "#e5eeff66", 1.4);
      disc(x, y, r * 0.64, "#0c14294d", "#ffffff22");
      ctx.save();
      ctx.translate(x, y);
      for (let i = 0; i < 4; i++) {
        trace([ -5, 0.76 * r, 0, 0.84 * r, 5, 0.76 * r ], "#effcffb0", 1.7);
        ctx.rotate(Math.PI / 2);
      }
      ctx.restore();
      disc(x + knobX, y + knobY, r * 0.4, live ? "#78edcadb" : "#ecf4ff80", live ? ink : "#ffffffad");
    }
    for (const { x, y, r, k } of pads) {
      const on = held.has(k);
      disc(x, y, r, on ? mint : "#14192bd4", on ? ink : "#acffe4cc", 1.6);
      disc(x, y, r - 4, "#83f1cf15", "#84ffd929");
      const name = config && config.labels && config.labels[k];
      const label = typeof name === "string" && name.trim() ? Array.from(name.trim()).slice(0, 12).join("") : k.toUpperCase();
      const font = label.length === 1 ? 0.72 : label.length <= 3 ? 0.5 : 0.39;
      ctx.font = "700 " + Math.max(10, Math.round(r * font)) + "px sans-serif";
      ctx.fillStyle = on ? "#0a2930" : ink;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(label, x, y + 0.5, r * 1.68);
    }
    const x = menu.x, y = menu.y;
    disc(x, y, 18, "#090d20bc", "#d0e1ff4c");
    ctx.translate(x, y);
    const color = stick || pads.length ? mint : ink;
    trace([-10, 5, -8, -4, -6, -6, 6, -6, 8, -4, 10, 5, 9, 7, 7, 7, 4, 4, -4, 4, -7, 7, -9, 7, -10, 5], color, 1.45);
    trace([-7, -1, -3, -1], color, 1.5);
    trace([-5, -3, -5, 1], color, 1.5);
    disc(3, 0, 1.1, color);
    disc(6, -2, 1.1, color);
    ctx.restore();
  }
  return {
    reset, bind, release, handle, draw,
    get touch() { return coarse; },
    get observe() {
      return coarse && config == null && typeof Proxy === "function" ? observe : undefined;
    },
  };
}
