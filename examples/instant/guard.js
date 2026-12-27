// Orbital Guard. Cyan pulse fire and orange drive trails separate the two axes.
let charge = 1,
  cooldown = 0;
const plasma = "#22f8ff",
  crimson = "#ff305c";
const tangent = 0.857;
function starfield(g) {
  g.gradient(0, 0, 1280, 720, "#0a102741", "#18133e42");
  g.glow(650, 602, 525, "#0f67bb42");
  // Rotating orbital boundary at the foot of the playfield.
  for (let k = 0; k < 3; k++) {
    const r = 2440 + k * 8;
    g.arc(640, 3063, r, -1.855, -1.287, k === 0 ? "#7ae8fc9e" : "#195eae5c", k ? 4 : 1.8);
  }
  for (let n = 0; n < 90; n++) {
    const x = (89 * n + 17 * n * n) % 1280,
      y = (137 * n + time * (22 + (n % 5) * 30)) % 720;
    g.line(x, y, x, y + 3.4 * (n % 4), "#8dbdf958", 1.45);
    if (n % 17 === 0) flare(g, x, y, 3 + 1.4 * Math.sin(n + time), "#ccfcff");
  }
}
function engine(g, x, y, dir, f) {
  const c = f ? "#26edff" : "#ff226f";
  const len = (f ? 59 : 41) * (1 + 0.17 * Math.sin(time * 41 + x));
  g.glow(x, y, 49, paint(c, 0.74));
  g.poly([x - 6, y, x + 6, y, x, y + dir * len], paint(c, 0.75));
  g.poly([x - 3.4, y, x + 3.4, y, x, y + dir * len * 0.7], white);
}
function craft(g, x, y, angle, f, size, bank) {
  const role = f ? "hero" : "enemy",
    color = f ? plasma : crimson;
  g.glow(x, y, f ? 112 : 78, paint(color, 0.31));
  if (g.has(role)) {
    if (is3d) g.model(role, world(x), 0, depth(y) / tangent, size / 50, -angle, 0, bank);
    else g.sprite(role, x, y, size * 1.16, size * 1.16, angle);
  } else if (is3d) {
    g.loft(
      world(x),
      0,
      depth(y) / tangent,
      [
        [-1.5, 0.04, 0.025],
        [-0.29, 0.24, 0.16],
        [0.45, 0.94, 0.25],
        [1, 0.27, 0.12],
      ],
      f ? white : crimson,
      -angle,
      0,
      bank
    );
    g.ellipsoid(world(x), 0.2, depth(y) / tangent, 0.14, 0.12, 0.33, color, -angle);
  } else g.poly([x, y - 30, x + 34, y + 23, x, y + 11, x - 34, y + 23], color);
  for (const sign of [-1, 1]) {
    let ox = sign * (f ? 0.156 : 0.194) * size,
      oy = (f ? 0.371 : 0.298) * size;
    engine(
      g,
      x + ox * Math.cos(angle) - oy * Math.sin(angle),
      y + ox * Math.sin(angle) + oy * Math.cos(angle),
      f ? 1 : -1,
      f
    );
  }
}
function play(dt, i, g, speed) {
  starfield(g);
  player.y = 514;
  steer(dt, i, speed, false);
  const p = player,
    shield = (i.down.space || i.fire) && charge > 0;
  charge = clamp(charge + dt * (shield ? -0.38 : 0.22), 0, 1);
  cooldown -= dt;
  wait -= dt;
  if (next === 0) {
    for (const x of [309, 640, 975]) units.push({ x, y: x === 640 ? 219 : 135, v: 85, phase: 0 });
    next = 1;
    wait = 1.4;
  }
  if (wait <= 0) {
    units.push({ x: 325 + rng() * 640, y: -30, v: 78 + rng() * 40, phase: rng() * 6 });
    wait = 1.32 - Math.min(0.5, score * 0.045);
    next++;
  }
  if (!shield && cooldown <= 0) {
    for (const k of [-1, 1]) shots.push({ x: p.x + k * 22, y: p.y - 39 });
    cooldown = 0.155;
  }
  for (const o of units) {
    o.prevX = o.x;
    o.prevY = o.y;
    o.y += dt * o.v;
    o.x += Math.sin(time * 2 + o.phase) * dt * 38;
    if (o.y >= 600) {
      o.dead = true;
      hurt(o.x, 600);
      continue;
    }
    if (shield && dist(o, p) < 119) {
      o.dead = true;
      point(o.x, o.y);
      continue;
    }
    if (dist(o, p) < 57) {
      o.dead = true;
      hurt(o.x, o.y);
    }
  }
  for (const b of shots) {
    const dy = -dt * 770;
    for (const o of units)
      if (
        !o.dead &&
        g.sweepCircle(b.x, b.y, o.prevX - o.x, dy + o.prevY - o.y, 4, o.prevX, o.prevY, 31) !== null
      ) {
        o.dead = b.dead = true;
        point(o.x, o.y);
        break;
      }
    b.y += dy;
    g.glow(b.x, b.y, 33, "#08ebffb0");
    g.rect(b.x - 3, b.y - 13, 6, 31, "#54fbff", 3);
    g.rect(b.x - 1.4, b.y - 12, 2.8, 24, white, 1.4);
  }
  shots = shots.filter((b) => b.y > 0 && !b.dead);
  units = units.filter((o) => !o.dead);
  if (is3d) {
    g.ortho(0, 18, 10.8, 0, 0, 0, 14.4);
    g.light(-0.39, 0.91, -0.4, 0.46);
  }
  for (const o of units) {
    const sway = Math.sin(time * 2 + o.phase);
    craft(g, o.x, o.y, Math.PI - sway * 0.098, false, 130, sway * 0.26);
  }
  craft(g, p.x, p.y, p.v * 0.155, true, 164, -p.v * 0.46 + Math.sin(time * 3) * 0.033);
  const a = -Math.PI * 0.83;
  g.arc(p.x, p.y, 99, a, a + 2.07, "#29588577", 2);
  if (charge > 0) g.arc(p.x, p.y, 99, a, a + charge * 2.07, plasma, 3);
  if (shield) {
    g.glow(p.x, p.y, 120, "#2ffcf657");
    g.ring(p.x, p.y, 105, "#3efcfb55", 3);
    for (let j = 0; j < 6; j++) {
      let r = time * 1.42 + (j * tau) / 6;
      g.arc(p.x, p.y, 105, r, r + 0.79, "#9cffff", 3);
    }
  }
}
function hud(g, lives, target) {
  g.gradient(0, 0, 1280, 148, "#01071cb5", "#03092300");
  // Split delta insignia. The hull gauge is made of individual armor plates.
  g.poly([32, 39, 66, 29, 48, 56], plasma);
  g.poly([53, 59, 72, 29, 68, 69], "#a5faff");
  g.text(title, 89, 47, 25, white, "left", 760);
  for (let j = 0; j < lives; j++) {
    const w = Math.min(38, 212 / lives),
      x = 87 + j * w;
    g.poly([x + 4, 70, x + w, 70, x + w - 4, 77, x, 77], j < hp ? plasma : "#2f495d");
  }
  const tint = combo > 0 ? mint : white;
  g.text(score + " / " + target, 1178, 49, 32, tint, "right", 770);
  g.ring(1216, 50, 16, "#dbeaffaf", 1.8);
  g.arc(1216, 50, 23, -Math.PI / 2, -Math.PI / 2 + (tau * score) / target, plasma, 3);
  for (let j = 0; j < 4; j++) {
    const a = (j * Math.PI) / 2;
    g.line(
      1216 + 11 * Math.cos(a),
      50 + 11 * Math.sin(a),
      1216 + 21 * Math.cos(a),
      50 + 21 * Math.sin(a),
      plasma,
      2.8
    );
  }
  diamond(g, 1216, 50, 5, crimson);
  hint(g, "#ddf4ff", "#040d25");
}
