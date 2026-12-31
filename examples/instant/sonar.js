// Deep Echoes. The submarine and the two fish species occupy distinct depths.
let buoy = { x: 318, y: 286 },
  timer = 6,
  heading = -1,
  threat = { x: 980, y: 355 },
  ping = 0;
function swimmer(g, role, x, y, z, size, face, tilt, phase) {
  const heading = (face < 0 ? Math.PI : 0) - face * (0.19 + 0.13 * Math.sin(phase * 0.43));
  if (g.has(role)) {
    if (is3d)
      g.swim(role, world(x), -depth(y), z, size / 50, heading, 0.08 * Math.sin(phase * 0.59), tilt, phase);
    else g.sprite(role, x, y, size * 1.17, size * 1.17, -tilt * face, face < 0);
  } else if (is3d) {
    const s = size / 100;
    g.loft(
      world(x),
      -depth(y),
      z,
      [
        [-0.93 * s, 0.04 * s, 0.13 * s],
        [-0.37 * s, 0.16 * s, 0.31 * s],
        [0.26 * s, 0.22 * s, 0.4 * s],
        [0.78 * s, 0.127 * s, 0.177 * s],
        [0.88 * s, 0.035 * s, 0.065 * s],
      ],
      role === "enemy" ? orange : mint,
      (face * Math.PI) / 2
    );
  } else {
    g.poly(
      [
        x - size * 0.28 * face,
        y,
        x - size * 0.47 * face,
        y - size * 0.14,
        x - size * 0.47 * face,
        y + size * 0.14,
      ],
      orange
    );
    g.circle(x, y, size * 0.22, role === "enemy" ? orange : mint);
  }
}
function play(dt, i, g, speed) {
  const p = player;
  steer(dt, i, speed, true);
  if (Math.abs(p.v) > 0.08) heading = Math.sign(p.v);
  if (i.hit.space || i.click || pulse > 2.4) {
    pulse = 0;
    ping = 0.44;
  }
  timer -= dt;
  ping = Math.max(0, ping - dt);
  const t = time * 0.77 + 0.5,
    mt = time * 1.37 + 0.35;
  threat = { x: 640 + 482 * Math.cos(t), y: 342 + 133 * Math.sin(mt) };
  const monster = threat,
    sign = Math.sin(t) > 0 ? -1 : 1;
  if (Math.hypot((p.x - monster.x) / 134, (p.y - monster.y) / 69) < 1) hurt(p.x, p.y);
  if (dist(p, buoy) < 51 || timer <= 0) {
    if (timer <= 0) hurt(buoy.x, buoy.y);
    else point(buoy.x, buoy.y);
    buoy = { x: 148 + rng() * 968, y: 165 + rng() * 354 };
    timer = 6;
    pulse = 0;
  }
  g.gradient(0, 0, 1280, 720, "#02182f22", "#020d207d");
  // Fine marine snow and gently rising air pockets.
  for (let n = 0; n < 80; n++) {
    const x = ((37 + 173 * n) % 1280) + 9 * Math.sin(n + time),
      y = 720 - ((89 * n + (12 + (n % 5) * 9) * time) % 724);
    if (n % 7 === 0) g.ring(x, y, 3 + (n % 5), "#abfff33a", 1.3);
    else g.circle(x, y, 1 + (n % 4) * 0.53, "#a1fdf07a");
  }
  const radius = 12 + pulse * 490;
  g.glow(p.x, p.y, 242, "#42effd48");
  for (let n = 0; n < 2; n++)
    if (radius > n * 43) {
      g.ring(p.x, p.y, radius - n * 43, paint(mint, (0.48 * (1 - pulse / 2.4)) / (n + 1)), n ? 1.1 : 2.2);
    }
  const side = p.x + heading * 51;
  g.poly([side, p.y + 21, side + heading * 245, p.y - 61, side + heading * 245, p.y + 114], "#b2fff113");
  g.glow(side + heading * 62, p.y + 20, 90, "#aeffff35");
  for (let n = 0; n < 9; n++) {
    const t = (time * 1.8 + n * 0.093) % 1,
      a = p.x - heading * (60 + t * 72),
      bb = p.y - t * 72 + 6 * Math.cos(12 * t + n);
    g.ring(a, bb, (1 - t) * 4 + 1.35, paint("#aff8ff", 0.7 * (1 - t)), 1.4);
  }
  const lit = dist(p, buoy) < radius || ping > 0;
  const x = buoy.x,
    y = buoy.y + 4 * Math.sin(time * 2);
  g.glow(x, y, 77, lit ? "#ffdb7898" : "#ffbb485a");
  g.ring(x, y, 49, "#ffc56551", 2.1);
  g.arc(x, y, 49, -Math.PI / 2, -Math.PI / 2 + (tau * timer) / 6, "#ffda6f", 3);
  g.poly([x - 9, y - 72, x + 9, y - 72, x, y - 62], "#ffdb6e");
  g.glow(monster.x, monster.y, 138, "#ff4b4454");
  if (is3d) {
    g.ortho(0, 0, 22, 0, 0, 0, 14.4);
    g.light(-0.52, 0.95, 0.53, 0.57);
  }
  for (let f = 0; f < 7; f++) {
    const a = ((time * 44 + f * 67 + 88) % 1650) - 152;
    const b = 150 + (f % 3) * 25 + 42 * Math.sin(time * 0.8 + f * 0.72);
    swimmer(
      g,
      "shoal",
      a,
      b,
      -3.7 - f * 0.16,
      39 + (f % 4) * 10,
      1,
      0.17 * Math.cos(f * 0.72 + time * 0.8),
      time * 7.36 + f * 0.8
    );
  }
  swimmer(g, "enemy", monster.x, monster.y, 0, 234, sign, -0.31 * Math.cos(mt), time * 5.25);
  if (g.has("rescue")) {
    if (is3d) g.model("rescue", world(x), -depth(y), 2.6, 1.31, 0.28 * Math.sin(time), 0.12, -0.05);
    else g.sprite("rescue", x, y, 78, 78);
  } else g.circle(x, y, 15, "#ffdc55");
  flare(g, x, y - 35, 5 + 2 * Math.sin(time * 5), "#ffefbe");
  const py = p.y + 3 * Math.sin(time * 2.4);
  if (g.has("hero")) {
    if (is3d)
      g.model(
        "hero",
        world(p.x),
        -depth(py),
        4.7,
        2.77,
        heading < 0 ? Math.PI + 0.22 : -0.22,
        0.09,
        -p.vy * 0.19
      );
    else g.sprite("hero", p.x, py, 164, 164, p.vy * 0.16 * heading, heading < 0);
  } else if (is3d) g.ellipsoid(world(p.x), -depth(py), 4.7, 1.17, 0.58, 0.68, "#ffa734");
  else g.circle(p.x, p.y, 29, orange);
  g.glow(side + heading * 5, py + 21, 16, "#fffa9ca2");
}
function hud(g, lives, target) {
  g.gradient(0, 0, 1280, 145, "#001129ab", "#00112900");
  const ink = "#90ffe0";
  // Rescue signal and a time-varying hydrophone waveform.
  for (let j = 0; j < 9; j++) {
    let h = 4 + Math.abs(Math.cos(j * 0.62 - time * 1.7)) * 24 * (1 - Math.abs(4 - j) * 0.16);
    g.rect(36 + j * 5.4, 48 - h / 2, 3.5, h, ink, 1.7);
  }
  g.text(title, 99, 48, 26, white, "left", 740);
  g.text(score + " / " + target, 36, 93, 30, combo > 0 ? "#ffda6f" : white, "left", 770);
  const dialX = 1180,
    dialY = 99;
  g.circle(dialX, dialY, 72, "#001e32be");
  g.ring(dialX, dialY, 71, "#66ffde88", 1.4);
  for (let r of [21, 42, 61]) g.ring(dialX, dialY, r, "#53ead83e", 1);
  for (let j = 0; j < 32; j++) {
    const a = (j * tau) / 32,
      r = j % 4 ? 66 : 61;
    g.line(
      dialX + r * Math.cos(a),
      dialY + r * Math.sin(a),
      dialX + 69 * Math.cos(a),
      dialY + 69 * Math.sin(a),
      j % 4 ? "#53ead84b" : mint,
      1.7
    );
  }
  for (let j = 0; j < 13; j++) {
    const a = time * 2.1 - j * 0.052;
    g.line(
      dialX,
      dialY,
      dialX + 61 * Math.cos(a),
      dialY + 61 * Math.sin(a),
      paint(ink, j === 0 ? 0.91 : 0.24 * (1 - j / 13)),
      j === 0 ? 1.7 : 3
    );
  }
  for (const [a, c, r] of [
    [player, mint, 4],
    [buoy, "#ffd44c", 5],
    [threat, "#ff5259", 5],
  ]) {
    const x = dialX + (a.x - 640) * 0.084,
      y = dialY + (a.y - 360) * 0.096;
    g.glow(x, y, 13, c + "b5");
    g.circle(x, y, r, c);
  }
  for (let k = 0; k < lives; k++) {
    const x = (touchMode ? 194 : 45) + k * 26, y = touchMode ? 78 : 637;
    g.strokeRect(x - 8, y, 17, 31, k < hp ? ink : "#547388", 7, 1.8);
    g.rect(x - 5, y + 4, 11, 23, k < hp ? ink : "#0d3446", 5);
    g.rect(x - 3, y - 4, 6, 4, ink, 1.5);
  }
  hint(g, "#defefa", "#04283b");
}
