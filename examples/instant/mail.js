// The gold landing ring relocates after every letter.
let route = 0,
  remaining = 5,
  island = { x: 850, y: 228 };
function play(dt, i, g, speed) {
  steer(dt, i, speed, true);
  remaining -= dt;
  if (remaining <= 0 || dist(player, island) < 57) {
    if (remaining <= 0) hurt(island.x, island.y);
    else point(island.x, island.y);
    route++;
    island = { x: route % 2 ? 125 + rng() * 370 : 790 + rng() * 355, y: 166 + rng() * 378 };
    remaining = 5;
  }
  for (let j = 0; j < 4; j++) {
    const x = j === 0 ? island.x : 110 + ((j * 413 + time * 11) % 1060),
      y = j === 0 ? island.y : 103 + ((j * 173) % 480),
      r = j === 0 ? 53 : 34;
    g.glow(x, y, r * 2.25, "#ebe7f563");
    if (is3d) {
      g.cylinder(world(x), 0, depth(y), r / 50, 0.8, "#64adc1");
      g.cylinder(world(x), 0.45, depth(y), r / 49, 0.15, "#90f3bc");
    } else {
      g.circle(x, y + 9, r, "#518299");
      g.circle(x, y, r, "#86e1b6");
    }
  }
  const a = island.x,
    b = island.y;
  g.ring(a, b, 64 + 5 * Math.sin(time * 5), "#fff776", 4);
  g.ring(a, b, 79, "#ffffff97", 1.7);
  g.rect(a - 21, b - 14, 42, 28, white, 5);
  g.line(a - 20, b - 13, a, b + 1, "#3498b8", 2);
  g.line(a, b + 1, a + 20, b - 13, "#3498b8", 2);
  g.rect(a - 34, b + 87, 68, 5, "#31507e", 3);
  g.rect(a - 34, b + 87, (68 * remaining) / 5, 5, "#ffdc74", 3);
  const heading = Math.atan2(a - player.x, player.y - b);
  for (let j = 0; j < 7; j++)
    g.circle(
      player.x - Math.sin(heading) * (47 + 9 * j),
      player.y + Math.cos(heading) * (47 + 9 * j),
      6 - j * 0.65,
      "#ffffff90"
    );
  hull(g, player.x, player.y, heading, true, 84);
}
