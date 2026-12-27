// Switch tracks at a junction. Pick up animals and avoid red barriers.
let lane = 1;
function play(dt, i, g, speed) {
  const p = player;
  if (i.hit.left || i.hit.a) lane = Math.max(0, lane - 1);
  if (i.hit.right || i.hit.d) lane = Math.min(2, lane + 1);
  if (i.fire || i.click) lane = clamp(Math.round((i.mx - 640) / 242) + 1, 0, 2);
  const aim = 640 + (lane - 1) * 242;
  p.x += clamp(aim - p.x, -speed * dt, speed * dt);
  for (let n = 0; n < 3; n++) {
    const x = 398 + n * 242;
    for (let k = 0; k < 23; k++) g.rect(x - 67, ((k * 34 + time * 210) % 752) - 32, 134, 9, "#6e507178", 3);
    for (const d of [-1, 1]) g.rect(x + d * 48, 0, 5, 720, n === lane ? mint : "#6171ad", 2);
  }
  wait -= dt;
  if (wait <= 0) {
    const safe = next === 0 ? 1 : Math.floor(rng() * 3);
    units.push({ x: 398 + safe * 242, y: next === 0 ? 180 : -40 });
    units.push({ x: 398 + ((safe + 1) % 3) * 242, y: next === 0 ? 180 : -40, bad: true });
    wait = 1.64;
    next++;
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
    g.glow(a.x, a.y, 75, a.bad ? "#ff365133" : "#ffb8455d");
    if (a.bad) {
      g.rect(a.x - 56, a.y - 13, 112, 26, pink, 4);
      for (let i = -2; i <= 2; i++)
        g.line(a.x + i * 20 - 6, a.y + 12, a.x + i * 20 + 6, a.y - 12, "#441c30", 7);
    } else {
      for (let d of [-1, 1]) g.circle(a.x + 21 * d, a.y - 19, 13, orange);
      g.circle(a.x, a.y, 30, "#ffe0a9");
      for (let d of [-1, 1]) g.circle(a.x + d * 12, a.y - 3, 4, "#1b2837");
      g.circle(a.x, a.y + 7, 4, "#624442");
    }
  }
  units = units.filter((a) => !a.dead && a.y < 750);
  if (is3d) g.box(world(p.x), 0.45, depth(p.y), 2.1, 1, 2.5, "#21b49b");
  else g.rect(p.x - 51, p.y - 62, 102, 124, "#32cea9", 16);
  g.rect(p.x - 39, p.y - 45, 78, 39, "#193055", 9);
  for (let d of [-1, 1]) {
    g.glow(p.x + d * 32, p.y - 62, 37, "#ffcf7580");
    g.circle(p.x + d * 32, p.y - 51, 6, white);
  }
}
