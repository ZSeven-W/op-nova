// Each starter has its own authored rules. Nothing here is used as a fallback
// for a custom game request. Coordinates are in the 1280 x 720 play area.
let time = 0,
  score = 0,
  hp = null,
  damage = 0,
  seed = 17321,
  pulse = 0;
let player = { x: 640, y: 555, v: 0 },
  parts = [],
  shots = [],
  units = [],
  wait = 0,
  next = 0;
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
const rng = () => (seed = (1664525 * seed + 1013904223) >>> 0) / 4294967296;
const dist = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);
const orange = "#ff995c",
  mint = "#55ffe2",
  white = "#f7fcff",
  pink = "#ff597a";
const world = (x) => (x - 640) / 50,
  depth = (y) => (y - 360) / 50;
function burst(x, y, color) {
  for (let j = 0; j < 16; j++) {
    let a = (j * Math.PI) / 8,
      s = 60 + rng() * 140;
    parts.push({ x, y, vx: Math.cos(a) * s, vy: Math.sin(a) * s, color, t: 0.44 });
  }
}
function point(x, y) {
  score++;
  burst(x, y, mint);
}
function hurt(x, y) {
  if (damage > 0) return;
  hp--;
  damage = 0.68;
  burst(x, y, pink);
}
function steer(dt, i, speed, vertical) {
  const k = i.down,
    p = player;
  let vx = (k.d || k.right ? 1 : 0) - (k.a || k.left ? 1 : 0),
    vy = (k.s || k.down ? 1 : 0) - (k.w || k.up ? 1 : 0);
  if (i.fire) {
    vx = clamp((i.mx - p.x) / 30, -1, 1);
    vy = clamp((i.my - p.y) / 30, -1, 1);
  }
  const m = Math.max(1, Math.hypot(vx, vertical ? vy : 0));
  p.v += (vx - p.v) * Math.min(1, dt * 12);
  p.x = clamp(p.x + (vx * speed * dt) / m, 66, 1214);
  if (vertical) p.y = clamp(p.y + (vy * speed * dt) / m, 130, 625);
}
function hull(g, x, y, angle, friend, size) {
  const col = friend ? mint : pink;
  g.glow(x, y, size, col + "38");
  if (is3d) {
    const X = world(x),
      Z = depth(y),
      s = size / 50,
      c = Math.cos(angle),
      b = Math.sin(angle);
    const block = (dx, dz, w, h, d, t, yaw = 0) =>
      g.box(
        X + s * (dx * c - dz * b),
        h * s * 0.5,
        Z + s * (dx * b + dz * c),
        w * s,
        h * s,
        d * s,
        t,
        -angle + yaw,
        0,
        0
      );
    block(0, 0, 0.19, 0.24, 0.89, white);
    block(0, -0.12, 0.14, 0.34, 0.31, friend ? "#32c4ee" : "#9d1c61");
    for (const sign of [-1, 1]) {
      block(sign * 0.21, 0.055, 0.13, 0.148, 0.65, friend ? orange : pink, sign * 0.64);
      block(sign * 0.31, 0.18, 0.09, 0.19, 0.45, "#465579");
      block(sign * 0.31, 0.4, 0.08, 0.11, 0.14, col);
    }
  } else if (g.has(friend ? "hero" : "enemy")) {
    g.sprite(friend ? "hero" : "enemy", x, y, size, size, friend ? angle : angle + Math.PI / 2);
  } else {
    const pts = [0, -0.54, 0.42, 0.41, 0, 0.22, -0.42, 0.41],
      xy = [];
    for (let j = 0; j < pts.length; j += 2)
      xy.push(
        x + size * (Math.cos(angle) * pts[j] - Math.sin(angle) * pts[j + 1]),
        y + size * (Math.sin(angle) * pts[j] + Math.cos(angle) * pts[j + 1])
      );
    g.poly(xy, friend ? white : pink);
    g.circle(x, y, size * 0.09, col);
  }
}
function backdrop(g) {
  g.gradient(
    0,
    0,
    1280,
    720,
    ["#110e3d", "#4f97d5", "#032239", "#142c41"][theme],
    ["#41236c", "#ffdaaf", "#011225", "#181526"][theme],
    90
  );
  if (g.has("background")) g.sprite("background", 640, 360, 1280, 720);
  g.rect(0, 0, 1280, 720, theme === 1 ? "#0d234322" : "#050d2a57");
  for (let n = 0; n < 76; n++) {
    let x = (89 * n + 17 * n * n) % 1280,
      y = (137 * n + time * (11 + (n % 5) * 17)) % 720;
    if (theme === 2) y = 720 - y;
    g.circle(x, y, 1 + (n % 3) * 0.57, n % 4 === 0 ? mint + "b0" : "#ffffff80");
  }
  if (is3d) {
    g.ortho(0, 16, 0, 0, 0, 0, 14.4);
    g.light(-0.4, 0.8, 0.5, 0.6);
  }
}
function frame(dt, i, g) {
  const lives = g.param("lives", 5),
    target = g.param("goal", 10),
    speed = g.param("speed", 6) * 75;
  if (hp === null) hp = lives;
  time += dt;
  damage = Math.max(0, damage - dt);
  pulse += dt;
  backdrop(g);
  play(dt, i, g, speed);
  for (const a of parts) {
    a.x += a.vx * dt;
    a.y += a.vy * dt;
    a.t -= dt;
    g.line(a.x, a.y, a.x + a.vx * a.t * 0.12, a.y + a.vy * a.t * 0.12, a.color, 1 + a.t * 5);
  }
  parts = parts.filter((a) => a.t > 0);
  if (damage > 0.38) g.strokeRect(3, 3, 1274, 714, pink, 16, 8);
  g.panel(36, 27, 340, 65, mint, 16);
  g.circle(64, 60, 6, mint);
  g.text(title, 84, 60, 23, white);
  g.panel(904, 27, 340, 65, mint, 16);
  g.text(score + " / " + target, 930, 60, 23, white);
  for (let n = 0; n < lives; n++)
    g.rect(1052 + (n * 172) / lives, 52, 172 / lives - 4, 15, n < hp ? mint : "#35405a", 5);
  g.panel(212, 646, 856, 51, mint, 14);
  g.text(controls, 640, 671, Math.min(19, 1280 / controls.length), "#e8efff", "center");
  if (score >= target || hp <= 0) g.finish(score >= target, title + "   ·   " + score + " / " + target);
}
