// Compact deterministic 2D & 3D physics runtime for Web & WeChat Mini Games,
// API-identical to native Rust src/physics2d.rs and src/physics3d.rs. Zero eval/wasm.
function novaPhysics2d() {
  let gx = 0, gy = 980, iterations = 6, substeps = 3, nextId = 1;
  const bodies = [], idx = new Map(), joints = new Map();
  let contacts = [];
  const rot = (a, x, y) => { const s = Math.sin(a), c = Math.cos(a); return [c * x - s * y, s * x + c * y]; };
  const rad = (b) => b.shape === "circle" ? b.r : b.shape === "capsule" ? b.r + b.hh : Math.hypot(b.hw, b.hh);
  const minExt = (b) => b.shape === "circle" || b.shape === "capsule" ? b.r : Math.min(b.hw, b.hh);

  function collide(a, b) {
    if (a.shape === "circle" && b.shape === "circle") {
      const dx = b.x - a.x, dy = b.y - a.y, sum = a.r + b.r, dsq = dx * dx + dy * dy;
      if (dsq >= sum * sum) return null;
      const d = Math.sqrt(dsq) || 1e-6;
      return [dx / d, dy / d, sum - d];
    }
    if (a.shape === "circle" && b.shape === "box") {
      const [lx, ly] = rot(-b.angle, a.x - b.x, a.y - b.y);
      const cx = Math.max(-b.hw, Math.min(b.hw, lx)), cy = Math.max(-b.hh, Math.min(b.hh, ly));
      const dx = lx - cx, dy = ly - cy, dsq = dx * dx + dy * dy;
      if (dsq > a.r * a.r) return null;
      if (dsq > 1e-8) {
        const d = Math.sqrt(dsq), [nx, ny] = rot(b.angle, -dx / d, -dy / d);
        return [nx, ny, a.r - d];
      }
      const px = b.hw - Math.abs(lx), py = b.hh - Math.abs(ly);
      const [nx, ny] = px < py ? rot(b.angle, lx >= 0 ? -1 : 1, 0) : rot(b.angle, 0, ly >= 0 ? -1 : 1);
      return [nx, ny, (px < py ? px : py) + a.r];
    }
    if (a.shape === "box" && b.shape === "circle") {
      const h = collide(b, a);
      return h ? [-h[0], -h[1], h[2]] : null;
    }
    const ahw = a.shape === "box" ? a.hw : a.r, ahh = a.shape === "box" ? a.hh : (a.r + (a.hh || 0));
    const bhw = b.shape === "box" ? b.hw : b.r, bhh = b.shape === "box" ? b.hh : (b.r + (b.hh || 0));
    const dx = b.x - a.x, dy = b.y - a.y, ox = ahw + bhw - Math.abs(dx), oy = ahh + bhh - Math.abs(dy);
    if (ox <= 0 || oy <= 0) return null;
    return ox < oy ? [dx >= 0 ? 1 : -1, 0, ox] : [0, dy >= 0 ? 1 : -1, oy];
  }

  function rayBody(ox, oy, dx, dy, maxT, b) {
    if (b.shape === "circle" || b.shape === "capsule") {
      const r = b.shape === "capsule" ? b.r + b.hh * 0.5 : b.r;
      const fx = ox - b.x, fy = oy - b.y, c = fx * fx + fy * fy - r * r;
      if (c <= 0) return [0, 0, -1];
      const bd = fx * dx + fy * dy;
      if (bd >= 0) return null;
      const disc = bd * bd - c;
      if (disc < 0) return null;
      const t = -bd - Math.sqrt(disc);
      if (t >= 0 && t <= maxT) {
        const hx = ox + dx * t - b.x, hy = oy + dy * t - b.y, l = Math.hypot(hx, hy) || 1;
        return [t, hx / l, hy / l];
      }
      return null;
    }
    const [lox, loy] = rot(-b.angle, ox - b.x, oy - b.y), [ldx, ldy] = rot(-b.angle, dx, dy);
    let tmin = 0, tmax = maxT, hnx = 0, hny = 0;
    for (const [o, d, h, ax] of [[lox, ldx, b.hw, 0], [loy, ldy, b.hh, 1]]) {
      if (Math.abs(d) < 1e-8) { if (o < -h || o > h) return null; }
      else {
        let t1 = (-h - o) / d, t2 = (h - o) / d, s = -1;
        if (t1 > t2) { [t1, t2] = [t2, t1]; s = 1; }
        if (t1 > tmin) { tmin = t1; hnx = ax === 0 ? s : 0; hny = ax === 1 ? s : 0; }
        tmax = Math.min(tmax, t2);
        if (tmin > tmax) return null;
      }
    }
    const [nx, ny] = rot(b.angle, hnx, hny);
    return [tmin, nx, ny];
  }

  const pub = (b) => ({ id: b.id, kind: b.kind, x: b.x, y: b.y, angle: b.angle, vx: b.vx, vy: b.vy, omega: b.omega, sensor: b.sensor, layer: b.layer, mask: b.mask, tag: b.tag });

  function step(dt) {
    dt = Math.max(1e-4, Math.min(0.05, dt || 1 / 60));
    const h = dt / substeps;
    contacts = [];
    for (let s = 0; s < substeps; s++) {
      for (const b of bodies) {
        if (b.kind === "dynamic") {
          b.vx += (gx + b.fx * b.invMass) * h;
          b.vy += (gy + b.fy * b.invMass) * h;
          const ld = Math.max(0, 1 - b.damping * h);
          b.vx *= ld; b.vy *= ld;
        }
        b.fx = b.fy = 0;
        if (b.kind !== "static") {
          if (b.kind === "dynamic" && b.ccd && !b.sensor) {
            const dist = Math.hypot(b.vx * h, b.vy * h), me = minExt(b);
            if (dist > me * 0.5) {
              const ux = (b.vx * h) / dist, uy = (b.vy * h) / dist;
              let best = null;
              for (const o of bodies) {
                if (o === b || o.sensor || !(b.layer & o.mask) || !(o.layer & b.mask)) continue;
                const hit = rayBody(b.x, b.y, ux, uy, dist + me, o);
                if (hit && (!best || hit[0] < best[0])) best = [...hit, o];
              }
              if (best) {
                const adv = Math.max(0, best[0] - me * 0.5);
                b.x += ux * adv; b.y += uy * adv;
                const vn = b.vx * best[1] + b.vy * best[2];
                if (vn < 0) { const e = Math.max(b.restitution, best[3].restitution); b.vx -= (1 + e) * vn * best[1]; b.vy -= (1 + e) * vn * best[2]; }
                contacts.push({ a: b.id, b: best[3].id, nx: -best[1], ny: -best[2], depth: 0.01, sensor: false });
                continue;
              }
            }
          }
          b.x += b.vx * h; b.y += b.vy * h; b.angle += b.omega * h;
        }
      }
      const active = [];
      for (let i = 0; i < bodies.length; i++) {
        const a = bodies[i], ra = rad(a);
        for (let j = i + 1; j < bodies.length; j++) {
          const b = bodies[j];
          if (a.invMass === 0 && b.invMass === 0) continue;
          if (!(a.layer & b.mask) || !(b.layer & a.mask)) continue;
          const rb = rad(b);
          if (Math.abs(a.x - b.x) > ra + rb || Math.abs(a.y - b.y) > ra + rb) continue;
          const hit = collide(a, b);
          if (!hit) continue;
          const sensor = a.sensor || b.sensor;
          contacts.push({ a: a.id, b: b.id, nx: hit[0], ny: hit[1], depth: hit[2], sensor });
          if (!sensor) active.push([a, b, hit[0], hit[1], hit[2]]);
        }
      }
      for (let it = 0; it < iterations; it++) {
        for (const [a, b, nx, ny, depth] of active) {
          const invSum = a.invMass + b.invMass;
          if (invSum <= 1e-8) continue;
          const rvx = b.vx - a.vx, rvy = b.vy - a.vy, vn = rvx * nx + rvy * ny;
          const e = vn < -40 ? Math.max(a.restitution, b.restitution) : 0;
          const jn = Math.max(0, (-(1 + e) * vn + 0.2 * Math.max(0, depth - 0.05) / h) / invSum);
          a.vx -= nx * jn * a.invMass; a.vy -= ny * jn * a.invMass;
          b.vx += nx * jn * b.invMass; b.vy += ny * jn * b.invMass;
          const tx = -ny, ty = nx, vt = (b.vx - a.vx) * tx + (b.vy - a.vy) * ty;
          const mu = Math.sqrt(a.friction * b.friction);
          const jt = Math.max(-jn * mu, Math.min(jn * mu, -vt / invSum));
          a.vx -= tx * jt * a.invMass; a.vy -= ty * jt * a.invMass;
          b.vx += tx * jt * b.invMass; b.vy += ty * jt * b.invMass;
        }
        for (const jnt of joints.values()) {
          const a = bodies[idx.get(jnt.a)], b = bodies[idx.get(jnt.b)];
          if (!a || !b) continue;
          const invSum = a.invMass + b.invMass;
          if (invSum <= 1e-8) continue;
          const dx = b.x - a.x, dy = b.y - a.y, d = Math.hypot(dx, dy) || 1e-6;
          const nx = dx / d, ny = dy / d, err = d - jnt.length;
          const rv = (b.vx - a.vx) * nx + (b.vy - a.vy) * ny;
          const imp = -(rv * (1 - jnt.damping) + jnt.stiffness * err / h) / invSum;
          a.vx -= nx * imp * a.invMass; a.vy -= ny * imp * a.invMass;
          b.vx += nx * imp * b.invMass; b.vy += ny * imp * b.invMass;
        }
      }
      for (const [a, b, nx, ny, depth] of active) {
        const invSum = a.invMass + b.invMass;
        if (invSum <= 1e-8) continue;
        const c = Math.max(0, depth - 0.02) * 0.6 / invSum;
        a.x -= nx * c * a.invMass; a.y -= ny * c * a.invMass;
        b.x += nx * c * b.invMass; b.y += ny * c * b.invMass;
      }
    }
  }

  return function dispatch(op, a = {}) {
    if (op === "world" || op === "reset") {
      gx = Number(a.gx) || 0; gy = a.gy == null ? 980 : Number(a.gy);
      iterations = Math.max(1, Math.min(24, Number(a.iterations) || 6));
      substeps = Math.max(1, Math.min(12, Number(a.substeps) || 3));
      bodies.length = 0; idx.clear(); joints.clear(); contacts = [];
      return true;
    }
    if (op === "body") {
      const id = a.id ? String(a.id) : "b" + nextId++;
      const kind = String(a.kind || "dynamic").toLowerCase();
      const shape = String(a.shape || "box").toLowerCase();
      const r = Math.max(0.5, Number(a.r ?? a.radius ?? 16));
      const trimesh = shape === "trimesh" && Array.isArray(a.verts)
        ? buildTrimesh(a.verts, Array.isArray(a.indices) ? a.indices : a.verts.map((_, i) => i))
        : null;
      const b = {
        id, kind, shape, r, trimesh,
        hw: Math.max(0.5, Number(a.w ?? a.width ?? 32) * 0.5),
        hh: shape === "capsule" ? Math.max(0.5, Number(a.h ?? 48) * 0.5 - r) : Math.max(0.5, Number(a.h ?? a.height ?? 32) * 0.5),
        x: Number(a.x) || 0, y: Number(a.y) || 0, angle: Number(a.angle) || 0,
        vx: Number(a.vx) || 0, vy: Number(a.vy) || 0, omega: Number(a.omega) || 0, fx: 0, fy: 0,
        invMass: kind === "dynamic" ? 1 / Math.max(0.001, Number(a.mass) || 1) : 0,
        restitution: Number(a.restitution ?? 0.1), friction: Number(a.friction ?? 0.45),
        damping: Number(a.damping ?? 0.01), ccd: !!a.ccd, sensor: !!a.sensor,
        layer: a.layer == null ? 1 : a.layer >>> 0, mask: a.mask == null ? 0xffffffff : a.mask >>> 0,
        tag: String(a.tag || ""),
      };
      if (idx.has(id)) bodies[idx.get(id)] = b;
      else { idx.set(id, bodies.length); bodies.push(b); }
      return id;
    }
    if (op === "remove") {
      const i = idx.get(String(a.id || ""));
      if (i == null) return false;
      idx.delete(String(a.id));
      const last = bodies.pop();
      if (i < bodies.length) { bodies[i] = last; idx.set(last.id, i); }
      return true;
    }
    if (op === "joint") {
      const id = a.id ? String(a.id) : "j" + nextId++;
      joints.set(id, { a: String(a.a || ""), b: String(a.b || ""), length: Math.max(0.1, Number(a.length) || 64), stiffness: Number(a.stiffness ?? 0.85), damping: Number(a.damping ?? 0.1) });
      return id;
    }
    if (op === "step") { step(Number(a.dt) || 1 / 60); return true; }
    if (op === "get") { const i = idx.get(String(a.id || "")); return i == null ? null : pub(bodies[i]); }
    if (op === "list") return bodies.map(pub);
    if (op === "setPos") { const b = bodies[idx.get(String(a.id || ""))]; if (!b) return false; if (a.x != null) b.x = +a.x; if (a.y != null) b.y = +a.y; if (a.angle != null) b.angle = +a.angle; return true; }
    if (op === "setVel") { const b = bodies[idx.get(String(a.id || ""))]; if (!b) return false; if (a.vx != null) b.vx = +a.vx; if (a.vy != null) b.vy = +a.vy; return true; }
    if (op === "applyImpulse") { const b = bodies[idx.get(String(a.id || ""))]; if (!b) return false; b.vx += (+a.ix || 0) * b.invMass; b.vy += (+a.iy || 0) * b.invMass; return true; }
    if (op === "applyForce") { const b = bodies[idx.get(String(a.id || ""))]; if (!b) return false; b.fx += +a.fx || 0; b.fy += +a.fy || 0; return true; }
    if (op === "raycast") {
      const ox = +a.x || 0, oy = +a.y || 0, dx = +a.dx || 0, dy = +a.dy || 0, l = Math.hypot(dx, dy);
      if (l < 1e-6) return null;
      const ux = dx / l, uy = dy / l, maxD = Number(a.maxDist ?? 1000), mask = a.mask == null ? 0xffffffff : a.mask >>> 0;
      let best = null;
      for (const b of bodies) {
        if (!(b.layer & mask)) continue;
        const h = rayBody(ox, oy, ux, uy, maxD, b);
        if (h && (!best || h[0] < best[0])) best = [...h, b];
      }
      return best ? { id: best[3].id, tag: best[3].tag, t: best[0], x: ox + ux * best[0], y: oy + uy * best[0], nx: best[1], ny: best[2] } : null;
    }
    if (op === "overlapCircle") {
      const probe = { shape: "circle", x: +a.x || 0, y: +a.y || 0, r: Math.max(0.1, +a.r || 16), angle: 0 };
      const mask = a.mask == null ? 0xffffffff : a.mask >>> 0;
      return bodies.filter((b) => (b.layer & mask) && collide(probe, b)).map((b) => b.id);
    }
    if (op === "moveAndSlide") {
      const b = bodies[idx.get(String(a.id || ""))];
      if (!b) return null;
      const dt = Math.max(1e-4, Math.min(0.05, +a.dt || 1 / 60));
      b.vx = +a.vx || 0; b.vy = +a.vy || 0;
      b.x += b.vx * dt; b.y += b.vy * dt;
      let onFloor = false, onWall = false;
      const hits = [];
      for (let p = 0; p < 3; p++) {
        for (const o of bodies) {
          if (o === b || o.sensor || !(b.layer & o.mask) || !(o.layer & b.mask)) continue;
          const h = collide(b, o);
          if (!h) continue;
          b.x -= h[0] * h[2]; b.y -= h[1] * h[2];
          const vn = b.vx * h[0] + b.vy * h[1];
          if (vn > 0) { b.vx -= vn * h[0]; b.vy -= vn * h[1]; }
          if (h[1] > 0.55) onFloor = true; else if (Math.abs(h[0]) > 0.55) onWall = true;
          hits.push(o.id);
        }
      }
      return { x: b.x, y: b.y, vx: b.vx, vy: b.vy, onFloor, onWall, hits };
    }
    if (op === "contacts") return a.id ? contacts.filter((c) => c.a === a.id || c.b === a.id) : contacts.slice();
    if (op === "clear") { bodies.length = 0; idx.clear(); joints.clear(); contacts = []; return true; }
    return null;
  };
}

function novaPhysics3d() {
  let g = [0, -18, 0], iterations = 5, substeps = 2, nextId = 1;
  const bodies = [], idx = new Map();
  let contacts = [];
  const halfH = (b) => b.shape === "sphere" ? b.r : b.shape === "capsule" ? b.r + b.hh : b.hy;

  function closestPtTri(px, py, pz, a, b, c) {
    const abx = b[0] - a[0], aby = b[1] - a[1], abz = b[2] - a[2];
    const acx = c[0] - a[0], acy = c[1] - a[1], acz = c[2] - a[2];
    const apx = px - a[0], apy = py - a[1], apz = pz - a[2];
    const d1 = abx * apx + aby * apy + abz * apz, d2 = acx * apx + acy * apy + acz * apz;
    if (d1 <= 0 && d2 <= 0) return a;
    const bpx = px - b[0], bpy = py - b[1], bpz = pz - b[2];
    const d3 = abx * bpx + aby * bpy + abz * bpz, d4 = acx * bpx + acy * bpy + acz * bpz;
    if (d3 >= 0 && d4 <= d3) return b;
    const vc = d1 * d4 - d3 * d2;
    if (vc <= 0 && d1 >= 0 && d3 <= 0) { const v = d1 / (d1 - d3); return [a[0] + abx * v, a[1] + aby * v, a[2] + abz * v]; }
    const cpx = px - c[0], cpy = py - c[1], cpz = pz - c[2];
    const d5 = abx * cpx + aby * cpy + abz * cpz, d6 = acx * cpx + acy * cpy + acz * cpz;
    if (d6 >= 0 && d5 <= d6) return c;
    const vb = d5 * d2 - d1 * d6;
    if (vb <= 0 && d2 >= 0 && d6 <= 0) { const w = d2 / (d2 - d6); return [a[0] + acx * w, a[1] + acy * w, a[2] + acz * w]; }
    const va = d3 * d6 - d5 * d4;
    if (va <= 0 && (d4 - d3) >= 0 && (d5 - d6) >= 0) { const w = (d4 - d3) / ((d4 - d3) + (d5 - d6)); return [b[0] + (c[0] - b[0]) * w, b[1] + (c[1] - b[1]) * w, b[2] + (c[2] - b[2]) * w]; }
    const denom = 1 / (va + vb + vc), v = vb * denom, w = vc * denom;
    return [a[0] + abx * v + acx * w, a[1] + aby * v + acy * w, a[2] + abz * v + acz * w];
  }

  function buildTrimesh(verts, indices) {
    const tris = [];
    const n = Math.min(Math.floor(indices.length / 3), 16384);
    let minX = 1e9, minY = 1e9, minZ = 1e9, maxX = -1e9, maxY = -1e9, maxZ = -1e9;
    for (let i = 0; i < n; i++) {
      const a = verts[indices[i * 3]], b = verts[indices[i * 3 + 1]], c = verts[indices[i * 3 + 2]];
      if (!a || !b || !c) continue;
      const e1x = b[0] - a[0], e1y = b[1] - a[1], e1z = b[2] - a[2];
      const e2x = c[0] - a[0], e2y = c[1] - a[1], e2z = c[2] - a[2];
      const nx = e1y * e2z - e1z * e2y, ny = e1z * e2x - e1x * e2z, nz = e1x * e2y - e1y * e2x;
      const nl = Math.hypot(nx, ny, nz);
      if (nl < 1e-5) continue;
      const tminX = Math.min(a[0], b[0], c[0]), tminY = Math.min(a[1], b[1], c[1]), tminZ = Math.min(a[2], b[2], c[2]);
      const tmaxX = Math.max(a[0], b[0], c[0]), tmaxY = Math.max(a[1], b[1], c[1]), tmaxZ = Math.max(a[2], b[2], c[2]);
      minX = Math.min(minX, tminX); minY = Math.min(minY, tminY); minZ = Math.min(minZ, tminZ);
      maxX = Math.max(maxX, tmaxX); maxY = Math.max(maxY, tmaxY); maxZ = Math.max(maxZ, tmaxZ);
      tris.push({ a, b, c, n: [nx / nl, ny / nl, nz / nl], min: [tminX, tminY, tminZ], max: [tmaxX, tmaxY, tmaxZ] });
    }
    return { tris, min: [minX, minY, minZ], max: [maxX, maxY, maxZ] };
  }

  function collideSphereTrimesh(cx, cy, cz, r, tm, bx, by, bz) {
    const lx = cx - bx, ly = cy - by, lz = cz - bz;
    if (lx + r < tm.min[0] || lx - r > tm.max[0] || ly + r < tm.min[1] || ly - r > tm.max[1] || lz + r < tm.min[2] || lz - r > tm.max[2]) return null;
    let best = null;
    const r2 = r * r;
    for (const t of tm.tris) {
      if (lx + r < t.min[0] || lx - r > t.max[0] || ly + r < t.min[1] || ly - r > t.max[1] || lz + r < t.min[2] || lz - r > t.max[2]) continue;
      const cp = closestPtTri(lx, ly, lz, t.a, t.b, t.c);
      const dx = lx - cp[0], dy = ly - cp[1], dz = lz - cp[2], dsq = dx * dx + dy * dy + dz * dz;
      if (dsq >= r2) continue;
      const d = Math.sqrt(dsq), depth = r - d;
      if (!best || depth > best[3]) {
        best = d > 1e-6 ? [-dx / d, -dy / d, -dz / d, depth] : [-t.n[0], -t.n[1], -t.n[2], depth];
      }
    }
    return best;
  }

  function collide3(a, b) {
    if (a.shape === "trimesh" || b.shape === "trimesh") {
      if (a.shape === "trimesh" && b.shape === "trimesh") return null;
      if (a.shape === "trimesh") { const h = collide3(b, a); return h ? [-h[0], -h[1], -h[2], h[3]] : null; }
      if (!b.trimesh) return null;
      if (a.shape === "capsule") {
        let best = null;
        for (const s of [-1, -0.5, 0, 0.5, 1]) {
          const h = collideSphereTrimesh(a.x, a.y + s * a.hh, a.z, a.r, b.trimesh, b.x, b.y, b.z);
          if (h && (!best || h[3] > best[3])) best = h;
        }
        return best;
      }
      const rad = a.shape === "sphere" ? a.r : Math.min(a.hx, a.hy, a.hz);
      return collideSphereTrimesh(a.x, a.y, a.z, rad, b.trimesh, b.x, b.y, b.z);
    }
    if (a.shape === "plane" || b.shape === "plane") {
      if (a.shape === "plane" && b.shape === "plane") return null;
      if (a.shape === "plane") { const h = collide3(b, a); return h ? [-h[0], -h[1], -h[2], h[3]] : null; }
      const ext = halfH(a);
      const dist = a.x * b.nx + a.y * b.ny + a.z * b.nz - b.d;
      if (dist >= ext) return null;
      return [-b.nx, -b.ny, -b.nz, ext - dist];
    }
    if (a.shape === "sphere" && b.shape === "sphere") {
      const dx = b.x - a.x, dy = b.y - a.y, dz = b.z - a.z, sum = a.r + b.r, lsq = dx * dx + dy * dy + dz * dz;
      if (lsq >= sum * sum) return null;
      const l = Math.sqrt(lsq) || 1e-6;
      return [dx / l, dy / l, dz / l, sum - l];
    }
    const ax = a.shape === "box" ? a.hx : a.r, ay = halfH(a), az = a.shape === "box" ? a.hz : a.r;
    const bx = b.shape === "box" ? b.hx : b.r, by = halfH(b), bz = b.shape === "box" ? b.hz : b.r;
    const dx = b.x - a.x, dy = b.y - a.y, dz = b.z - a.z;
    const ox = ax + bx - Math.abs(dx), oy = ay + by - Math.abs(dy), oz = az + bz - Math.abs(dz);
    if (ox <= 0 || oy <= 0 || oz <= 0) return null;
    if (ox <= oy && ox <= oz) return [dx >= 0 ? 1 : -1, 0, 0, ox];
    if (oy <= oz) return [0, dy >= 0 ? 1 : -1, 0, oy];
    return [0, 0, dz >= 0 ? 1 : -1, oz];
  }

  function resolveChar(b, x, y, z) {
    const p = { ...b, x, y, z }, hits = [];
    for (let it = 0; it < 4; it++) {
      let moved = false;
      for (const o of bodies) {
        if (o === b || o.sensor || !(b.layer & o.mask) || !(o.layer & b.mask)) continue;
        const h = collide3(p, o);
        if (!h) continue;
        p.x -= h[0] * h[3]; p.y -= h[1] * h[3]; p.z -= h[2] * h[3];
        hits.push([o.id, -h[0], -h[1], -h[2]]);
        moved = true;
      }
      if (!moved) break;
    }
    return [p.x, p.y, p.z, hits];
  }

  const pub = (b) => ({ id: b.id, kind: b.kind, x: b.x, y: b.y, z: b.z, vx: b.vx, vy: b.vy, vz: b.vz, ax: b.ax || 0, ay: b.ay || 0, az: b.az || 0, yaw: b.yaw || 0, pitch: b.pitch || 0, roll: b.roll || 0, sleeping: !!b.sleeping, onFloor: b.onFloor, floorNormal: b.floorNormal, sensor: b.sensor, layer: b.layer, mask: b.mask, tag: b.tag });

  return function dispatch(op, a = {}) {
    if (op === "world" || op === "reset") {
      g = [Number(a.gx) || 0, a.gy == null ? -18 : Number(a.gy), Number(a.gz) || 0];
      bodies.length = 0; idx.clear(); contacts = [];
      return true;
    }
    if (op === "body") {
      const id = a.id ? String(a.id) : "b3_" + nextId++;
      const kind = String(a.kind || "dynamic").toLowerCase();
      const shape = String(a.shape || "box").toLowerCase();
      const r = Math.max(0.05, Number(a.r ?? a.radius ?? 0.5));
      const trimesh = shape === "trimesh" && Array.isArray(a.verts)
        ? buildTrimesh(a.verts, Array.isArray(a.indices) ? a.indices : a.verts.map((_, i) => i))
        : null;
      const b = {
        id, kind, shape, r, trimesh,
        hx: Math.max(0.05, Number(a.w ?? 1) * 0.5),
        hy: Math.max(0.05, Number(a.h ?? 1) * 0.5),
        hz: Math.max(0.05, Number(a.d ?? 1) * 0.5),
        hh: Math.max(0.05, Number(a.h ?? 1.8) * 0.5 - r),
        nx: Number(a.nx) || 0, ny: a.ny == null ? 1 : Number(a.ny), nz: Number(a.nz) || 0,
        d: Number(a.d ?? a.y ?? 0),
        x: Number(a.x) || 0, y: Number(a.y) || 0, z: Number(a.z) || 0,
        vx: Number(a.vx) || 0, vy: Number(a.vy) || 0, vz: Number(a.vz) || 0,
        ax: Number(a.ax) || 0, ay: Number(a.ay) || 0, az: Number(a.az) || 0,
        yaw: Number(a.yaw) || 0, pitch: Number(a.pitch) || 0, roll: Number(a.roll) || 0,
        sleeping: false, sleepTimer: 0, lockRot: a.lockRot != null ? !!a.lockRot : kind !== "dynamic",
        invMass: kind === "dynamic" ? 1 / Math.max(0.001, Number(a.mass) || 1) : 0,
        restitution: Number(a.restitution ?? 0.1), friction: Number(a.friction ?? 0.5),
        damping: Number(a.damping ?? 0.02), sensor: !!a.sensor,
        layer: a.layer == null ? 1 : a.layer >>> 0, mask: a.mask == null ? 0xffffffff : a.mask >>> 0,
        tag: String(a.tag || ""), maxSlopeDeg: Number(a.maxSlopeDeg ?? 45), stepHeight: Number(a.stepHeight ?? 0.45),
        onFloor: false, floorNormal: [0, 1, 0],
      };
      if (idx.has(id)) bodies[idx.get(id)] = b;
      else { idx.set(id, bodies.length); bodies.push(b); }
      return id;
    }
    if (op === "step") {
      const h = Math.max(1e-4, Math.min(0.05, +a.dt || 1 / 60)) / substeps;
      contacts = [];
      for (let s = 0; s < substeps; s++) {
        for (const b of bodies) {
          b.onFloor = false;
          if (b.kind === "dynamic") {
            if (b.sleeping) continue;
            b.vx += g[0] * h; b.vy += g[1] * h; b.vz += g[2] * h;
            const d = Math.max(0, 1 - b.damping * h);
            b.vx *= d; b.vy *= d; b.vz *= d;
            if (!b.lockRot) { const ad = Math.max(0, 1 - 0.06 * h); b.ax *= ad; b.ay *= ad; b.az *= ad; b.pitch += b.ax * h; b.yaw += b.ay * h; b.roll += b.az * h; }
          }
          if (b.kind !== "static" && !b.sleeping) { b.x += b.vx * h; b.y += b.vy * h; b.z += b.vz * h; }
        }
        for (let i = 0; i < bodies.length; i++) {
          for (let j = i + 1; j < bodies.length; j++) {
            const ba = bodies[i], bb = bodies[j];
            if (ba.invMass === 0 && bb.invMass === 0) continue;
            if (!(ba.layer & bb.mask) || !(bb.layer & ba.mask)) continue;
            const hit = collide3(ba, bb);
            if (!hit) continue;
            const sensor = ba.sensor || bb.sensor;
            contacts.push({ a: ba.id, b: bb.id, nx: hit[0], ny: hit[1], nz: hit[2], depth: hit[3], sensor });
            if (sensor) continue;
            const invSum = ba.invMass + bb.invMass;
            const vn = (bb.vx - ba.vx) * hit[0] + (bb.vy - ba.vy) * hit[1] + (bb.vz - ba.vz) * hit[2];
            const jn = Math.max(0, -(1 + Math.max(ba.restitution, bb.restitution)) * vn / invSum);
            ba.vx -= hit[0] * jn * ba.invMass; ba.vy -= hit[1] * jn * ba.invMass; ba.vz -= hit[2] * jn * ba.invMass;
            bb.vx += hit[0] * jn * bb.invMass; bb.vy += hit[1] * jn * bb.invMass; bb.vz += hit[2] * jn * bb.invMass;
            const c = hit[3] * 0.7 / invSum;
            ba.x -= hit[0] * c * ba.invMass; ba.y -= hit[1] * c * ba.invMass; ba.z -= hit[2] * c * ba.invMass;
            bb.x += hit[0] * c * bb.invMass; bb.y += hit[1] * c * bb.invMass; bb.z += hit[2] * c * bb.invMass;
            if (-hit[1] > 0.55) { ba.onFloor = true; ba.floorNormal = [-hit[0], -hit[1], -hit[2]]; }
            if (hit[1] > 0.55) { bb.onFloor = true; bb.floorNormal = [hit[0], hit[1], hit[2]]; }
          }
        }
      }
      return true;
    }
    if (op === "moveAndSlide") {
      const b = bodies[idx.get(String(a.id || ""))];
      if (!b) return null;
      const dt = Math.max(1e-4, Math.min(0.05, +a.dt || 1 / 60));
      let vx = +a.vx || 0, vy = +a.vy || 0, vz = +a.vz || 0;
      const cosSlope = Math.cos((b.maxSlopeDeg * Math.PI) / 180);
      let [hx, hy, hz, hits] = resolveChar(b, b.x + vx * dt, b.y, b.z + vz * dt);
      const wantSq = (vx * dt) ** 2 + (vz * dt) ** 2, gotSq = (hx - b.x) ** 2 + (hz - b.z) ** 2;
      let stepped = false;
      if (wantSq > 1e-8 && gotSq < wantSq * 0.85 && b.stepHeight > 0.01 && (b.onFloor || vy <= 0.1)) {
        const [ux, uy, uz] = resolveChar(b, b.x, b.y + b.stepHeight, b.z);
        const [fx, fy, fz, fHits] = resolveChar(b, ux + vx * dt, uy, uz + vz * dt);
        let dx = fx, dy = fy, dz = fz, dHits = [], landed = false;
        const drop = (b.stepHeight + 0.05) / 12;
        for (let st = 0; st < 12; st++) {
          const [cx, cy, cz, ch] = resolveChar(b, dx, dy - drop, dz);
          if (ch.some((h) => h[2] > 0.1)) {
            const [sx, sy, sz, sh] = resolveChar(b, fx, Math.max(b.y, cy), fz);
            dx = sx; dy = sy; dz = sz; dHits = sh.length ? sh : ch; landed = true; break;
          }
          dx = cx; dy = cy; dz = cz;
        }
        if ((dx - b.x) ** 2 + (dz - b.z) ** 2 > gotSq + 1e-6 && landed) {
          hx = dx; hy = dy; hz = dz; hits = [...fHits, ...dHits]; stepped = true;
        }
      }
      const [fx, fy, fz, vHits] = stepped && vy <= 0 ? [hx, hy, hz, []] : resolveChar(b, hx, hy + vy * dt, hz);
      hits.push(...vHits);
      let onFloor = stepped, onWall = false, onCeiling = false, floorNormal = [0, 1, 0];
      for (const [, nx, ny, nz] of hits) {
        if (ny >= cosSlope) { onFloor = true; floorNormal = [nx, ny, nz]; if (vy < 0) vy = 0; }
        else if (ny < -0.5) { onCeiling = true; if (vy > 0) vy = 0; }
        else { onWall = true; const vn = vx * nx + vy * ny + vz * nz; if (vn < 0) { vx -= nx * vn; vy -= ny * vn; vz -= nz * vn; } }
      }
      b.x = fx; b.y = fy; b.z = fz; b.vx = vx; b.vy = vy; b.vz = vz; b.onFloor = onFloor; b.floorNormal = floorNormal;
      return { x: fx, y: fy, z: fz, vx, vy, vz, onFloor, onWall, onCeiling, floorNormal, hits: [...new Set(hits.map((h) => h[0]))] };
    }
    if (op === "get") { const i = idx.get(String(a.id || "")); return i == null ? null : pub(bodies[i]); }
    if (op === "list") return bodies.map(pub);
    if (op === "setPos") { const b = bodies[idx.get(String(a.id || ""))]; if (!b) return false; if (a.x != null) b.x = +a.x; if (a.y != null) b.y = +a.y; if (a.z != null) b.z = +a.z; b.sleeping = false; return true; }
    if (op === "setVel") { const b = bodies[idx.get(String(a.id || ""))]; if (!b) return false; if (a.vx != null) b.vx = +a.vx; if (a.vy != null) b.vy = +a.vy; if (a.vz != null) b.vz = +a.vz; b.sleeping = false; return true; }
    if (op === "setAngVel") { const b = bodies[idx.get(String(a.id || ""))]; if (!b) return false; if (a.ax != null) b.ax = +a.ax; if (a.ay != null) b.ay = +a.ay; if (a.az != null) b.az = +a.az; b.sleeping = false; return true; }
    if (op === "applyImpulse") { const b = bodies[idx.get(String(a.id || ""))]; if (!b) return false; b.vx += (+a.ix || 0) * b.invMass; b.vy += (+a.iy || 0) * b.invMass; b.vz += (+a.iz || 0) * b.invMass; b.sleeping = false; return true; }
    if (op === "applyTorque") { const b = bodies[idx.get(String(a.id || ""))]; if (!b) return false; if (!b.lockRot) { b.ax += (+a.tx || 0) * b.invMass * 0.25; b.ay += (+a.ty || 0) * b.invMass * 0.25; b.az += (+a.tz || 0) * b.invMass * 0.25; } b.sleeping = false; return true; }
    if (op === "wake") { if (!a.id) { for (const b of bodies) b.sleeping = false; return true; } const b = bodies[idx.get(String(a.id))]; if (!b) return false; b.sleeping = false; return true; }
    if (op === "sleepStats") { let sleeping = 0, awake = 0; for (const b of bodies) if (b.kind === "dynamic") { if (b.sleeping) sleeping++; else awake++; } return { awake, sleeping, total: awake + sleeping }; }
    if (op === "contacts") return a.id ? contacts.filter((c) => c.a === a.id || c.b === a.id) : contacts.slice();
    if (op === "clear") { bodies.length = 0; idx.clear(); contacts = []; return true; }
    return null;
  };
}
