// Intercept the incoming squadron. Holding a shield trades fire for safety.
let charge = 1,
  cooldown = 0;
function play(dt, i, g, speed) {
  steer(dt, i, speed, false);
  const p = player,
    shield = (i.down.space || i.fire) && charge > 0;
  charge = clamp(charge + dt * (shield ? -0.38 : 0.22), 0, 1);
  cooldown -= dt;
  wait -= dt;
  if (next === 0) {
    for (const x of [300, 640, 980]) units.push({ x, y: x === 640 ? 227 : 144, v: 85, phase: 0 });
    next = 1;
    wait = 1.4;
  }
  if (wait <= 0) {
    units.push({ x: 120 + rng() * 1040, y: -30, v: 78 + rng() * 40, phase: rng() * 6 });
    wait = 1.32 - Math.min(0.5, score * 0.045);
    next++;
  }
  if (!shield && cooldown <= 0) {
    for (const k of [-1, 1]) shots.push({ x: p.x + k * 21, y: p.y - 22 });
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
    g.glow(b.x, b.y, 26, mint + "80");
    g.rect(b.x - 2, b.y - 12, 4, 25, mint, 2);
  }
  shots = shots.filter((b) => b.y > 0 && !b.dead);
  units = units.filter((o) => !o.dead);
  for (const o of units) hull(g, o.x, o.y, Math.PI, false, 78);
  g.line(60, 610, 1220, 610, "#65efffaa", 2);
  for (const d of [-1, 1]) g.glow(p.x + d * 21, p.y + 36, 29, orange + "aa");
  hull(g, p.x, p.y, p.v * 0.14, true, 93);
  if (shield) {
    g.glow(p.x, p.y, 110, mint + "66");
    g.ring(p.x, p.y, 88, mint, 3);
  }
  g.rect(p.x - 40, 622, 80, 4, "#314964", 2);
  g.rect(p.x - 40, 622, charge * 80, 4, mint, 2);
}
