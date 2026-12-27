// A sonar pulse reveals the next wreck. Avoid the patrolling predator.
let buoy = { x: 318, y: 286 },
  timer = 6;
function play(dt, i, g, speed) {
  steer(dt, i, speed, true);
  if (i.hit.space || i.click) pulse = 0;
  if (pulse > 2.4) pulse = 0;
  timer -= dt;
  const p = player;
  const monster = { x: 640 + 485 * Math.sin(time * 0.95), y: 360 + 147 * Math.cos(time * 1.77) };
  if (dist(p, monster) < 77) hurt(p.x, p.y);
  if (dist(p, buoy) < 51 || timer <= 0) {
    if (timer <= 0) hurt(buoy.x, buoy.y);
    else point(buoy.x, buoy.y);
    buoy = { x: 130 + rng() * 1020, y: 172 + rng() * 360 };
    timer = 6;
    pulse = 0;
  }
  for (let n = 0; n < 9; n++) g.ring(640, 360, n * 85 + 6, "#25e5cc25", 1);
  g.glow(p.x, p.y, 226, "#07cfdf44");
  g.ring(p.x, p.y, 5 + pulse * 560, "#5efde587", 3);
  const bright = dist(p, buoy) < pulse * 560;
  g.glow(buoy.x, buoy.y, 77, bright ? "#ffab547b" : "#31999936");
  g.ring(buoy.x, buoy.y, 26, bright ? "#fdd171" : "#2c8c94", 3);
  g.rect(buoy.x - 19, buoy.y + 36, (38 * timer) / 6, 3, orange);
  g.glow(monster.x, monster.y, 82, "#ff23545a");
  if (is3d) {
    g.sphere(world(p.x), 0, depth(p.y), 0.61, orange);
    g.sphere(world(monster.x), 0, depth(monster.y), 0.93, "#902042");
    if (bright) g.ring3d(world(buoy.x), 0.2, depth(buoy.y), 0.39, 0.3, orange);
  } else {
    g.circle(monster.x, monster.y, 43, "#5a2641");
    g.circle(p.x, p.y, 31, orange);
  }
  g.circle(monster.x + 13, monster.y - 9, 8, pink);
  g.circle(p.x + 6, p.y - 7, 17, "#153c59");
  g.circle(p.x + 8, p.y - 10, 11, mint);
}
