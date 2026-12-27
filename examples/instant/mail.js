// Airmail. The envelope, postmark and destination ring share one countdown.
let route = 0,
  remaining = 5,
  island = { x: 850, y: 228 },
  bearing = 0.57;
const butter = "#fff0b4",
  ink = "#2c3650",
  coral = "#ee5532";
function envelope(g, x, y, size) {
  let w = size * 0.5,
    h = w * 0.68;
  g.rect(x - w, y - h + 3, size, h * 2, "#812d28ab", 4);
  g.rect(x - w, y - h, size, h * 2, "#fffee9", 4);
  for (let s of [-1, 1])
    g.line(x - w * s + 3 * s, y - h + 2, x, y + h * 0.17, coral, Math.max(1.4, size * 0.06));
  g.circle(x, y + h * 0.17, h * 0.24, coral);
}
function play(dt, i, g, speed) {
  steer(dt, i, speed, true);
  remaining -= dt;
  if (remaining <= 0 || dist(player, island) < 57) {
    if (remaining <= 0) hurt(island.x, island.y);
    else point(island.x, island.y);
    route++;
    island = { x: route % 2 ? 125 + rng() * 370 : 790 + rng() * 355, y: 175 + rng() * 337 };
    remaining = 5;
  }
  const a = island.x,
    b = island.y,
    p = player;
  const destination = Math.atan2(a - p.x, p.y - b),
    delta = Math.atan2(Math.sin(destination - bearing), Math.cos(destination - bearing));
  bearing += delta * Math.min(1, dt * 7);
  g.gradient(0, 0, 1280, 720, "#99deff06", "#ffe4bc18");
  for (let j = 0; j < 17; j++) {
    const x = ((j * 327 + time * (12 + (j % 4) * 7)) % 1560) - 160,
      y = 111 + ((j * 217) % 565);
    g.line(x, y, x + 44 + (j % 4) * 11, y, "#fffceb7a", 1.2);
    g.line(x - 3, y + 6, x + 21, y + 6, "#fffceb57", 1.4);
  }
  // A curved, dotted route from the plane to the next post office.
  for (let j = 0; j < 22; j++) {
    const q = ((j + time * 3.2) % 22) / 22;
    const x = p.x + (a - p.x) * q,
      y = p.y + (b - p.y) * q - Math.sin(q * Math.PI) * 52;
    g.circle(x, y + 1, 3.7, "#43639351");
    g.circle(x, y, 3.2, "#fffdeb");
  }
  g.glow(a, b, 154, "#ffff94b6");
  const cam = 0.685;
  const islands = [
    [a, b, 157],
    [186, 237, 109],
    [1064, 493, 120],
    [490, 107, 79],
  ];
  if (is3d) {
    g.ortho(0, 15, 16, 0, 0, 0, 14.4);
    g.light(-0.55, 0.97, 0.6, 0.62);
  }
  for (let j = 3; j >= 0; j--) {
    const [x, q, r] = islands[j],
      y = q + 4 * Math.sin(1.31 * time + j);
    if (j && Math.hypot(x - a, y - b) < 220) continue;
    if (g.has("island")) {
      if (is3d)
        g.model(
          "island",
          world(x),
          0,
          depth(y) / cam,
          r / 50,
          -0.26 + j * 0.87 + 0.12 * Math.sin(time),
          0,
          0
        );
      else g.sprite("island", x, y, r * 1.17, r * 1.17);
    } else if (is3d)
      g.loft(
        world(x),
        0,
        depth(y) / cam,
        [
          [-1, 0.16, 0.11],
          [0.2, r / 104, r / 114],
          [0.37, r / 131, r / 134],
        ],
        "#6db54a",
        0,
        -Math.PI / 2
      );
    else g.circle(x, y, r * 0.47, "#86e1b6");
  }
  const ring = 94 + Math.sin(time * 4) * 3;
  g.ring(a, b, ring, "#fff776", 4);
  g.ring(a, b, ring + 7, "#fffef385", 1.6);
  g.arc(
    a,
    b,
    ring + 7,
    -Math.PI / 2,
    -Math.PI / 2 + (tau * remaining) / 5,
    remaining < 1.4 ? "#ed5133" : "#ffb320",
    4.6
  );
  g.glow(a, b - 93, 41, "#fcac3fff");
  envelope(g, a, b - 96, 35);
  for (let j = 0; j < 4; j++) {
    let th = j * tau * 0.25 + time * 0.53;
    flare(g, a + (ring + 9) * Math.cos(th), b + (ring + 9) * Math.sin(th), 9, "#fffada");
  }
  if (g.has("hero")) {
    if (is3d) g.model("hero", world(p.x), 2.21, (depth(p.y) + 1.612) / cam, 3.31, -bearing, 0.1, 0.38 * p.v);
    else g.sprite("hero", p.x, p.y, 191, 191, bearing);
  } else if (is3d)
    g.ellipsoid(world(p.x), 1.2, (depth(p.y) + 0.874) / cam, 0.37, 0.41, 1.05, orange, -bearing);
  else g.circle(p.x, p.y, 30, orange);
  for (const s of [-1, 1])
    for (let j = 0; j < 15; j++) {
      let r = 32 + j * 8,
        x = p.x - r * Math.sin(bearing) + s * 46 * Math.cos(bearing),
        y = p.y + r * Math.cos(bearing) + s * 46 * Math.sin(bearing);
      g.circle(x, y, (15 - j) * 0.39, paint(white, 0.43 - j * 0.026));
    }
}
function hud(g, lives, target) {
  // A perforated luggage tag and striped airmail edge instead of a dark HUD.
  g.rect(32, 32, 296, 93, "#485d8054", 18);
  g.rect(32, 27, 296, 92, "#fff7e9", 18);
  for (let j = 0; j < 21; j++) {
    let x = 47 + j * 12.6;
    g.poly([x, 29, x + 8, 29, x + 3, 35, x - 5, 35], j % 2 ? coral : "#4682c8");
  }
  g.circle(77, 75, 28, coral);
  envelope(g, 77, 75, 33);
  g.text(title, 118, 60, 20, ink, "left", 750);
  g.text(score + " / " + target, 118, 91, 27, coral, "left", 780);
  for (let j = 0; j < 7; j++) g.rect(251, 44 + 9 * j, 1.5, 4, "#ba9772b0", 1);
  g.ring(289, 75, 23, "#f4ba85", 2);
  g.arc(289, 75, 23, -Math.PI / 2, -Math.PI / 2 + (tau * remaining) / 5, coral, 3.7);
  g.text(String(Math.ceil(remaining)), 289, 75, 22, ink, "center", 750);
  for (let j = 0; j < lives; j++) {
    let x = 1231 - j * 33;
    heart(g, x, 56, 14, "#984c4966");
    heart(g, x, 53, 14, j < hp ? coral : "#b6bdc2");
    g.circle(x - 6, 47, 2.8, "#ffefdbbb");
  }
  hint(g, "#3f3c4a", "#fff7e3");
}
