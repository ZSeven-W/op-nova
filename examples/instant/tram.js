// Midnight Tram. The rails and sleepers scroll under a brass-and-enamel car.
let lane = 1;
const paper = "#fff5d2",
  leaf = "#87ffad";
function play(dt, i, g, speed) {
  const p = player;
  if (i.hit.left || i.hit.a) lane = Math.max(0, lane - 1);
  if (i.hit.right || i.hit.d) lane = Math.min(2, lane + 1);
  if (i.fire || i.click) lane = clamp(Math.round((i.mx - 640) / 242) + 1, 0, 2);
  const aim = 640 + (lane - 1) * 242;
  p.v += (clamp((aim - p.x) / 80, -1, 1) - p.v) * Math.min(1, dt * 11);
  p.x += clamp(aim - p.x, -speed * dt, speed * dt);
  g.gradient(0, 0, 1280, 720, "#01122063", "#0d090a16");
  for (let n = 0; n < 3; n++) {
    const x = 398 + n * 242;
    g.rect(x - 77, 0, 154, 720, "#1d192a6f");
    for (let k = 0; k < 20; k++) {
      let y = ((k * 40 + time * 210) % 800) - 40;
      g.rect(x - 69, y, 138, 14, "#141621", 3);
      g.rect(x - 68, y, 136, 9, "#875943", 2);
      g.rect(x - 68, y, 136, 2, "#c48e66c8", 1);
    }
    for (const d of [-1, 1]) {
      let r = x + d * 48;
      g.rect(r - 6, 0, 12, 720, "#242530");
      g.rect(r - 4, 0, 8, 720, "#9d9fa4");
      g.rect(r - 3, 0, 2.3, 720, n === lane ? "#ffd584" : "#ebe1bdca");
      if (n === lane) g.rect(r - 17, 0, 34, 720, "#ffe67813");
    }
  }
  for (let n = 0; n < 32; n++) {
    const x = 33 + (n % 2) * 994 + ((n * 157) % 199) + 23 * Math.sin(n + time * 0.78),
      y = (n * 119 + time * 22) % 720;
    g.glow(x, y, 14 + 6 * Math.sin(time * 3 + n), "#b9ff5f5d");
    g.circle(x, y, 2.1, "#f4ff96");
  }
  wait -= dt;
  if (wait <= 0) {
    const safe = next === 0 ? 1 : Math.floor(rng() * 3);
    units.push({ x: 398 + safe * 242, y: next === 0 ? 180 : -40 });
    units.push({ x: 398 + ((safe + 1) % 3) * 242, y: next === 0 ? 180 : -40, bad: true });
    wait = 1.64;
    next++;
  }
  g.poly([p.x - 32, 506, p.x - 111, 267, p.x + 111, 267, p.x + 32, 506], "#ffe6861c");
  g.glow(p.x, 428, 165, "#ffe08448");
  for (const a of units)
    if (!a.bad) {
      g.glow(a.x, a.y + dt * 210, 75, "#ffb8455d");
      g.ring(a.x, a.y, 55 + 4 * Math.sin(time * 4), "#ffdd8357", 2);
    }
  if (is3d) {
    g.ortho(0, 17, 13, 0, 0, 0, 14.4);
    g.light(-0.38, 0.9, 0.4, 0.55);
  }
  for (const a of units) {
    a.y += dt * 210;
    if (a.y >= p.y - 30 && a.y < p.y + 34 && Math.abs(a.x - p.x) < 80) {
      a.dead = true;
      if (a.bad) hurt(a.x, a.y);
      else point(a.x, a.y);
    }
    if (a.y > 624 && !a.bad && !a.dead) {
      hurt(a.x, a.y);
      a.dead = true;
    }
    if (a.dead) continue;
    const role = a.bad ? "barrier" : "passenger",
      size = a.bad ? 154 : 102;
    const y = a.y + (a.bad ? 0 : Math.cos(time * 6) * 5);
    if (g.has(role)) {
      if (is3d)
        g.model(
          role,
          world(a.x),
          0,
          depth(y) / 0.795,
          size / 50,
          a.bad ? 0 : Math.sin(time * 2.3) * 0.32,
          a.bad ? -0.32 : -0.62
        );
      else g.sprite(role, a.x, y, size * 1.17, size * 1.17);
    } else if (is3d) g.ellipsoid(world(a.x), 0, depth(y) / 0.795, 0.86, 0.8, 0.7, a.bad ? pink : paper);
    else g.circle(a.x, y, 33, a.bad ? pink : paper);
    if (!a.bad) {
      flare(g, a.x + 36, y - 29, 8, "#ffe487");
      flare(g, a.x - 39, y + 24, 6, "#fff4c8");
    } else
      for (let j of [-1, 1])
        g.glow(a.x + j * 51, y - 26, 29, paint("#ff4926", 0.68 + 0.28 * Math.sin(time * 6)));
  }
  units = units.filter((a) => !a.dead && a.y < 750);
  if (g.has("hero")) {
    if (is3d) g.model("hero", world(p.x), 0, depth(p.y) / 0.795, 3.24, -0.17 * p.v, 0.17, 0.076 * p.v);
    else g.sprite("hero", p.x, p.y, 194, 194, p.v * 0.12);
  } else if (is3d) g.box(world(p.x), 0, depth(p.y) / 0.795, 1.94, 1, 2.7, "#11b48a");
  else g.rect(p.x - 48, p.y - 56, 96, 112, "#0a8866", 18);
  for (const d of [-1, 1]) g.glow(p.x + d * 36, p.y - 58, 46, "#ffd4798e");
}
function hud(g, lives, target) {
  // Forest railway ticket. A trail of clipped dots marks the active lane.
  g.rect(28, 29, 244, 111, "#172422bb", 19);
  g.rect(28, 25, 244, 110, "#fff0c8", 19);
  g.strokeRect(34, 31, 232, 98, "#c68f54", 14, 1.5);
  g.text(title, 54, 56, 22, "#304531", "left", 780);
  for (let i = 0; i < 19; i++) g.rect(48 + i * 11, 76, 6, 1.5, "#b7844e");
  for (const offset of [-1, 1]) {
    g.circle(150 + offset * 122, 77, 7, "#1e2e26");
  }
  for (const d of [-1, 1]) g.circle(64 + d * 7, 98, 5.7, "#974128");
  g.circle(64, 105, 11, "#974128");
  g.text(score + " / " + target, 90, 104, 24, "#87331f", "left", 760);
  for (let j = 0; j < 3; j++) g.circle(199 + 17 * j, 105, 5.1, lane === j ? "#cc4525" : "#c9ac72");
  for (let j = 0; j < lives; j++) {
    const x = 1236 - 34 * j;
    g.glow(x, 52, 25, "#fc9e405c");
    heart(g, x, 52, 13, j < hp ? "#ff985a" : "#4a3335");
    if (j < hp) g.circle(x - 6, 47, 2.6, "#fff3b3");
  }
  hint(g, paper, "#142c24");
}
