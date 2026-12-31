// Common input and timing for four independently art-directed games.
let touchMode = false,
  time = 0,
  score = 0,
  hp = null,
  damage = 0,
  seed = 17321,
  pulse = 0,
  combo = 0;
let player = { x: 640, y: 555, v: 0, vy: 0, face: 1 },
  parts = [],
  shots = [],
  units = [],
  wait = 0,
  next = 0;
const clamp = (v, a, b) => Math.max(a, Math.min(b, v)),
  tau = Math.PI * 2;
const rng = () => (seed = (1664525 * seed + 1013904223) >>> 0) / 4294967296;
const dist = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);
const orange = "#ff9e48",
  mint = "#5dffde",
  white = "#f8fdff",
  pink = "#ff476f";
const world = (x) => (x - 640) / 50,
  depth = (y) => (y - 360) / 50;
const paint = (color, f) =>
  color +
  Math.round(clamp(f, 0, 1) * 255)
    .toString(16)
    .padStart(2, "0");
function burst(x, y, color) {
  for (let j = 0; j < 20; j++) {
    const a = (j * tau) / 20,
      s = 75 + rng() * 157;
    parts.push({ x, y, vx: Math.cos(a) * s, vy: Math.sin(a) * s, color, t: 0.48 });
  }
}
function point(x, y) {
  score++;
  combo = 0.56;
  burst(x, y, theme === 1 || theme === 3 ? "#ffdf78" : mint);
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
  p.vy += (vy - p.vy) * Math.min(1, dt * 9);
  if (Math.abs(vx) > 0.11) p.face = Math.sign(vx);
  p.x = clamp(p.x + (vx * speed * dt) / m, 76, 1204);
  if (vertical) p.y = clamp(p.y + (vy * speed * dt) / m, 115, 609);
}
function diamond(g, x, y, r, c) {
  g.poly([x, y - r, x + r, y, x, y + r, x - r, y], c);
}
function flare(g, x, y, r, c) {
  g.glow(x, y, r * 2.8, paint(c, 0.33));
  g.poly([x, y - r, x + r * 0.24, y, x, y + r, x - r * 0.24, y], c);
  g.poly([x - r, y, x, y - r * 0.21, x + r, y, x, y + r * 0.21], c);
}
function heart(g, x, y, r, c) {
  g.circle(x - r * 0.43, y - r * 0.3, r * 0.57, c);
  g.circle(x + r * 0.43, y - r * 0.3, r * 0.57, c);
  g.poly(
    [
      x - r * 0.95,
      y - r * 0.03,
      x - r * 0.44,
      y - r * 0.5,
      x + r * 0.44,
      y - r * 0.5,
      x + r * 0.95,
      y - r * 0.03,
      x,
      y + r,
    ],
    c
  );
}
function hint(g, fg, bg) {
  if (time > 6) return;
  const opacity = clamp(6 - time, 0, 1);
  const instruction = touchMode ? touchControls : controls;
  const length = Array.from(instruction).reduce((n, c) => n + (c.charCodeAt(0) > 255 ? 1 : 0.59), 0);
  const size = Math.min(touchMode ? 22 : 17, 810 / length),
    width = Math.max(266, Math.min(900, length * size + 65));
  g.gradient(640 - width / 2, 658, width, 39, paint(bg, 0.79 * opacity), paint(bg, 0.64 * opacity), 90, 19.5);
  g.text(instruction, 640, 677, size, paint(fg, opacity), "center", 500);
}
function backdrop(g) {
  if (g.has("background")) g.sprite("background", 640, 360, 1280, 720);
  else
    g.gradient(
      0,
      0,
      1280,
      720,
      ["#24154c", "#4f97d5", "#03546b", "#0d4036"][theme],
      ["#080d2e", "#ffdaaf", "#011225", "#152429"][theme]
    );
}
function frame(dt, i, g) {
  touchMode = !!i.touch;
  const lives = g.param("lives", 5),
    target = g.param("goal", 10),
    speed = g.param("speed", 6) * 75;
  if (hp === null) hp = lives;
  time += dt;
  damage = Math.max(0, damage - dt);
  pulse += dt;
  combo = Math.max(0, combo - dt);
  backdrop(g);
  play(dt, i, g, speed);
  for (const a of parts) {
    a.x += a.vx * dt;
    a.y += a.vy * dt;
    a.t -= dt;
    const t = Math.max(0, a.t);
    g.line(a.x, a.y, a.x + a.vx * t * 0.14, a.y + a.vy * t * 0.14, paint(a.color, 3 * t), 1 + t * 5);
  }
  parts = parts.filter((a) => a.t > 0);
  if (combo > 0) {
    const k = parts.find((a) => a.t > 0.09);
    if (k) g.glow(k.x, k.y, 49, paint(k.color, combo * 0.29));
  }
  if (damage > 0.34) {
    g.gradient(0, 0, 1280, 160, paint(pink, damage * 0.48), pink + "00");
    g.gradient(0, 568, 1280, 152, pink + "00", paint(pink, damage * 0.42));
  }
  hud(g, lives, target);
  if (score >= target || hp <= 0) g.finish(score >= target, title + "   ·   " + score + " / " + target);
}
