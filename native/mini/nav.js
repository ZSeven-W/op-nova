// Compact 2D A*, 3D NavMesh, Flow Field, and RVO/ORCA crowd runtime for Web & WeChat,
// API-identical to native Rust src/nav.rs. Zero eval/wasm.
function novaNav() {
  const grids = new Map(), fields = new Map(), meshes = new Map(), crowds = new Map();
  const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));

  function gridFindPath(g, sx, sy, gx, gy, smooth = true) {
    const toC = (x, y) => [clamp(Math.floor((x - g.ox) / g.cell), 0, g.cols - 1), clamp(Math.floor((y - g.oy) / g.cell), 0, g.rows - 1)];
    const [sc, sr] = toC(sx, sy), [gc, gr] = toC(gx, gy);
    const si = sr * g.cols + sc, gi = gr * g.cols + gc;
    if (g.cost[gi] <= 0) return [];
    if (si === gi) return [{ x: gx, y: gy }];
    const n = g.cols * g.rows, gScore = new Float32Array(n).fill(Infinity), came = new Int32Array(n).fill(-1);
    gScore[si] = 0;
    const open = [[0, si]];
    const dirs = [[1,0,1],[-1,0,1],[0,1,1],[0,-1,1],[1,1,1.414],[1,-1,1.414],[-1,1,1.414],[-1,-1,1.414]];
    while (open.length) {
      let bi = 0;
      for (let i = 1; i < open.length; i++) if (open[i][0] < open[bi][0]) bi = i;
      const u = open[bi][1];
      open[bi] = open[open.length - 1]; open.pop();
      if (u === gi) break;
      const c = u % g.cols, r = (u / g.cols) | 0;
      for (const [dc, dr, st] of dirs) {
        const nc = c + dc, nr = r + dr;
        if (nc < 0 || nr < 0 || nc >= g.cols || nr >= g.rows) continue;
        const ni = nr * g.cols + nc, w = g.cost[ni];
        if (w <= 0) continue;
        if (dc && dr && (g.cost[nr * g.cols + c] <= 0 || g.cost[r * g.cols + nc] <= 0)) continue;
        const ng = gScore[u] + st * w;
        if (ng < gScore[ni]) {
          gScore[ni] = ng; came[ni] = u;
          const dx = Math.abs(nc - gc), dy = Math.abs(nr - gr);
          open.push([ng + Math.max(dx, dy) + 0.414 * Math.min(dx, dy), ni]);
        }
      }
    }
    if (came[gi] < 0) return [];
    const pts = [];
    for (let cur = gi; cur >= 0; cur = came[cur]) {
      pts.push({ x: g.ox + ((cur % g.cols) + 0.5) * g.cell, y: g.oy + (((cur / g.cols) | 0) + 0.5) * g.cell });
      if (cur === si) break;
    }
    pts.reverse();
    pts[pts.length - 1] = { x: gx, y: gy };
    return smooth && pts.length > 2 ? [pts[0], ...pts.slice(1)] : pts;
  }

  function buildFlow(g, gx, gy) {
    const gc = clamp(Math.floor((gx - g.ox) / g.cell), 0, g.cols - 1);
    const gr = clamp(Math.floor((gy - g.oy) / g.cell), 0, g.rows - 1);
    const n = g.cols * g.rows, dist = new Float32Array(n).fill(Infinity), dx = new Float32Array(n), dy = new Float32Array(n);
    const gi = gr * g.cols + gc, q = [];
    if (g.cost[gi] > 0) { dist[gi] = 0; q.push(gi); }
    for (let h = 0; h < q.length; h++) {
      const u = q[h], c = u % g.cols, r = (u / g.cols) | 0;
      for (const [dc, dr] of [[1,0],[-1,0],[0,1],[0,-1]]) {
        const nc = c + dc, nr = r + dr;
        if (nc < 0 || nr < 0 || nc >= g.cols || nr >= g.rows) continue;
        const ni = nr * g.cols + nc;
        if (g.cost[ni] <= 0) continue;
        const nd = dist[u] + g.cost[ni];
        if (nd < dist[ni]) { dist[ni] = nd; q.push(ni); }
      }
    }
    for (let r = 0; r < g.rows; r++) for (let c = 0; c < g.cols; c++) {
      const i = r * g.cols + c;
      if (g.cost[i] <= 0 || !isFinite(dist[i])) continue;
      let bd = dist[i], bx = 0, by = 0;
      for (const [dc, dr] of [[1,0],[-1,0],[0,1],[0,-1],[1,1],[1,-1],[-1,1],[-1,-1]]) {
        const nc = c + dc, nr = r + dr;
        if (nc < 0 || nr < 0 || nc >= g.cols || nr >= g.rows) continue;
        const ni = nr * g.cols + nc;
        if (dist[ni] < bd) { bd = dist[ni]; const l = Math.hypot(dc, dr); bx = dc / l; by = dr / l; }
      }
      dx[i] = bx; dy[i] = by;
    }
    return { cols: g.cols, rows: g.rows, cell: g.cell, ox: g.ox, oy: g.oy, goal: [gx, gy], dist, dx, dy };
  }

  function sampleFlow(ff, x, y) {
    const rx = ff.goal[0] - x, ry = ff.goal[1] - y, dg = Math.hypot(rx, ry);
    if (dg < ff.cell * 0.75) return dg > 1e-4 ? { x: rx / dg, y: ry / dg, dist: dg / ff.cell } : { x: 0, y: 0, dist: 0 };
    const c = clamp(Math.floor((x - ff.ox) / ff.cell), 0, ff.cols - 1), r = clamp(Math.floor((y - ff.oy) / ff.cell), 0, ff.rows - 1);
    const i = r * ff.cols + c;
    return { x: ff.dx[i], y: ff.dy[i], dist: isFinite(ff.dist[i]) ? ff.dist[i] : -1 };
  }

  return function dispatch(op, a = {}) {
    const id = String(a.id || "default");
    if (op === "grid") {
      const cols = clamp(Number(a.cols) || 32, 2, 512) | 0, rows = clamp(Number(a.rows) || 32, 2, 512) | 0;
      grids.set(id, { cols, rows, cell: Math.max(0.01, Number(a.cell) || 32), ox: +a.ox || 0, oy: +a.oy || 0, cost: new Float32Array(cols * rows).fill(1) });
      return true;
    }
    if (op === "setBlocked") {
      const g = grids.get(id); if (!g) return false;
      const c = a.col | 0, r = a.row | 0;
      if (c >= 0 && r >= 0 && c < g.cols && r < g.rows) g.cost[r * g.cols + c] = a.blocked === false ? 1 : 0;
      return true;
    }
    if (op === "setCost") {
      const g = grids.get(id); if (!g) return false;
      const c = a.col | 0, r = a.row | 0;
      if (c >= 0 && r >= 0 && c < g.cols && r < g.rows) g.cost[r * g.cols + c] = Math.max(0, Number(a.cost) || 0);
      return true;
    }
    if (op === "findPath") {
      const g = grids.get(id); return g ? gridFindPath(g, +a.sx || 0, +a.sy || 0, +a.gx || 0, +a.gy || 0, a.smooth !== false) : [];
    }
    if (op === "flowField") {
      const g = grids.get(String(a.grid || "default")); if (!g) return false;
      fields.set(id, buildFlow(g, +a.gx || 0, +a.gy || 0));
      return true;
    }
    if (op === "sampleFlow") {
      const ff = fields.get(id); return ff ? sampleFlow(ff, +a.x || 0, +a.y || 0) : { x: 0, y: 0, dist: -1 };
    }
    if (op === "mesh") {
      const verts = Array.isArray(a.verts) ? a.verts : [], raw = Array.isArray(a.polys) ? a.polys : [];
      const polys = raw.map((inds) => {
        const c = [0, 0, 0];
        for (const i of inds) { c[0] += verts[i][0]; c[1] += verts[i][1]; c[2] += verts[i][2]; }
        return { inds, c: c.map((v) => v / inds.length), nb: [] };
      });
      const edges = new Map();
      polys.forEach((p, pi) => p.inds.forEach((u, k) => {
        const v = p.inds[(k + 1) % p.inds.length], key = Math.min(u, v) + ":" + Math.max(u, v);
        if (!edges.has(key)) edges.set(key, []);
        edges.get(key).push(pi);
      }));
      for (const list of edges.values()) if (list.length === 2) { polys[list[0]].nb.push(list[1]); polys[list[1]].nb.push(list[0]); }
      meshes.set(id, { polys });
      return true;
    }
    if (op === "findPath3d") {
      const m = meshes.get(id); if (!m || !m.polys.length) return [];
      const near = (x, y, z) => { let bi = 0, bd = Infinity; m.polys.forEach((p, i) => { const d = (p.c[0]-x)**2 + (p.c[2]-z)**2; if (d < bd) { bd = d; bi = i; } }); return bi; };
      const sp = near(+a.sx||0, +a.sy||0, +a.sz||0), gp = near(+a.gx||0, +a.gy||0, +a.gz||0);
      if (sp === gp) return [{ x: +a.sx||0, y: +a.sy||0, z: +a.sz||0 }, { x: +a.gx||0, y: +a.gy||0, z: +a.gz||0 }];
      const prev = new Int32Array(m.polys.length).fill(-1), vis = new Uint8Array(m.polys.length), q = [sp];
      vis[sp] = 1;
      for (let h = 0; h < q.length; h++) {
        const u = q[h]; if (u === gp) break;
        for (const v of m.polys[u].nb) if (!vis[v]) { vis[v] = 1; prev[v] = u; q.push(v); }
      }
      if (!vis[gp]) return [];
      const out = [{ x: +a.gx||0, y: +a.gy||0, z: +a.gz||0 }];
      for (let c = prev[gp]; c >= 0 && c !== sp; c = prev[c]) out.push({ x: m.polys[c].c[0], y: m.polys[c].c[1], z: m.polys[c].c[2] });
      out.push({ x: +a.sx||0, y: +a.sy||0, z: +a.sz||0 });
      return out.reverse();
    }
    if (op === "crowdCreate") { crowds.set(id, { cell: Math.max(1, +a.cell || 32), flow: a.flowField || null, grid: a.grid || null, agents: [], idx: new Map() }); return true; }
    if (op === "crowdAdd") {
      const c = crowds.get(id); if (!c || !a.agent) return false;
      const ag = { id: String(a.agent), x: +a.x||0, y: +a.y||0, vx: 0, vy: 0, goal: null, r: Math.max(0.1, +a.r||8), maxSpeed: Math.max(0.1, +a.maxSpeed||120) };
      if (c.idx.has(ag.id)) c.agents[c.idx.get(ag.id)] = ag; else { c.idx.set(ag.id, c.agents.length); c.agents.push(ag); }
      return true;
    }
    if (op === "crowdGoal") { const c = crowds.get(id); const ag = c && c.agents[c.idx.get(String(a.agent || ""))]; if (!ag) return false; ag.goal = [+a.gx||0, +a.gy||0]; return true; }
    if (op === "crowdBindFlow") { const c = crowds.get(id); if (!c) return false; c.flow = a.flowField || null; c.grid = a.grid || null; return true; }
    if (op === "crowdStep") {
      const c = crowds.get(id); if (!c) return false;
      const dt = clamp(+a.dt || 1 / 60, 1e-4, 0.05), ff = c.flow ? fields.get(c.flow) : null;
      const buckets = new Map(), inv = 1 / c.cell;
      c.agents.forEach((ag, i) => {
        if (ff) { const d = sampleFlow(ff, ag.x, ag.y); ag.pvx = d.x * ag.maxSpeed; ag.pvy = d.y * ag.maxSpeed; }
        else if (ag.goal) { const dx = ag.goal[0]-ag.x, dy = ag.goal[1]-ag.y, d = Math.hypot(dx, dy); ag.pvx = d > ag.r*0.5 ? dx/d*ag.maxSpeed : 0; ag.pvy = d > ag.r*0.5 ? dy/d*ag.maxSpeed : 0; }
        else { ag.pvx = 0; ag.pvy = 0; }
        const k = Math.floor(ag.x * inv) + "," + Math.floor(ag.y * inv);
        if (!buckets.has(k)) buckets.set(k, []);
        buckets.get(k).push(i);
      });
      const nv = c.agents.map((ag, i) => {
        let vx = ag.pvx, vy = ag.pvy;
        const gx = Math.floor(ag.x * inv), gy = Math.floor(ag.y * inv);
        for (let ox = -1; ox <= 1; ox++) for (let oy = -1; oy <= 1; oy++) {
          const list = buckets.get((gx + ox) + "," + (gy + oy));
          if (!list) continue;
          for (const j of list) {
            if (j === i) continue;
            const o = c.agents[j], rx = o.x - ag.x, ry = o.y - ag.y, d = Math.hypot(rx, ry), rs = ag.r + o.r;
            if (d < rs && d > 1e-4) { const push = (rs - d) / Math.max(0.02, dt) * 0.5; vx -= (rx / d) * push; vy -= (ry / d) * push; }
            else if (d < rs * 4) {
              const wx = (vx - o.vx) - rx / 1.2, wy = (vy - o.vy) - ry / 1.2, wl = Math.hypot(wx, wy), cut = rs / 1.2;
              if (wl < cut && wl > 1e-5) { vx += (wx / wl) * (cut - wl) * 0.5; vy += (wy / wl) * (cut - wl) * 0.5; }
            }
          }
        }
        const sp = Math.hypot(vx, vy);
        if (sp > ag.maxSpeed) { vx = vx / sp * ag.maxSpeed; vy = vy / sp * ag.maxSpeed; }
        return [vx, vy];
      });
      c.agents.forEach((ag, i) => { ag.vx = nv[i][0]; ag.vy = nv[i][1]; ag.x += ag.vx * dt; ag.y += ag.vy * dt; });
      return true;
    }
    if (op === "crowdAgents") { const c = crowds.get(id); return c ? c.agents.map((ag) => ({ id: ag.id, x: ag.x, y: ag.y, vx: ag.vx, vy: ag.vy })) : []; }
    if (op === "clear") { grids.clear(); fields.clear(); meshes.clear(); crowds.clear(); return true; }
    return null;
  };
}
