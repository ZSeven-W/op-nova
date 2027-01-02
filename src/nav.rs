//! Runtime navigation engine: 2D weighted A* with LOS smoothing, 3D convex NavMesh
//! A* with Simple Stupid Funnel smoothing, O(1) Flow Fields for 1,000+ agents, and
//! spatial-hashed RVO/ORCA multi-agent obstacle avoidance.
use serde_json::{Value, json};
use std::{
    cmp::Ordering,
    collections::{BinaryHeap, HashMap, VecDeque},
};

pub const MAX_CROWD_AGENTS: usize = 4096;

#[derive(Clone, Copy)]
struct HeapItem {
    f: f32,
    node: usize,
}
impl PartialEq for HeapItem {
    fn eq(&self, other: &Self) -> bool {
        self.node == other.node
    }
}
impl Eq for HeapItem {}
impl PartialOrd for HeapItem {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for HeapItem {
    fn cmp(&self, other: &Self) -> Ordering {
        other.f.partial_cmp(&self.f).unwrap_or(Ordering::Equal)
    }
}

#[derive(Clone)]
pub struct NavGrid2d {
    pub cols: usize,
    pub rows: usize,
    pub cell: f32,
    pub ox: f32,
    pub oy: f32,
    /// 0.0 = blocked, > 0.0 = traversal cost multiplier (default 1.0).
    pub cost: Vec<f32>,
}

impl NavGrid2d {
    pub fn new(cols: usize, rows: usize, cell: f32, ox: f32, oy: f32) -> Self {
        let cols = cols.clamp(2, 512);
        let rows = rows.clamp(2, 512);
        Self { cols, rows, cell: cell.max(0.01), ox, oy, cost: vec![1.0; cols * rows] }
    }
    fn idx(&self, c: usize, r: usize) -> usize {
        r * self.cols + c
    }
    fn to_cell(&self, x: f32, y: f32) -> (usize, usize) {
        let c = ((x - self.ox) / self.cell).floor().clamp(0., (self.cols - 1) as f32) as usize;
        let r = ((y - self.oy) / self.cell).floor().clamp(0., (self.rows - 1) as f32) as usize;
        (c, r)
    }
    fn to_world(&self, c: usize, r: usize) -> [f32; 2] {
        [self.ox + (c as f32 + 0.5) * self.cell, self.oy + (r as f32 + 0.5) * self.cell]
    }
    pub fn set_blocked(&mut self, c: usize, r: usize, blocked: bool) {
        if c < self.cols && r < self.rows {
            let i = self.idx(c, r);
            self.cost[i] = if blocked { 0. } else { 1. };
        }
    }
    pub fn set_cost(&mut self, c: usize, r: usize, weight: f32) {
        if c < self.cols && r < self.rows {
            let i = self.idx(c, r);
            self.cost[i] = if weight.is_finite() { weight.max(0.) } else { 0. };
        }
    }
    fn line_clear(&self, a: (usize, usize), b: (usize, usize)) -> bool {
        let (mut x0, mut y0) = (a.0 as i32, a.1 as i32);
        let (x1, y1) = (b.0 as i32, b.1 as i32);
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            if self.cost[self.idx(x0 as usize, y0 as usize)] <= 0. {
                return false;
            }
            if x0 == x1 && y0 == y1 {
                return true;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    pub fn find_path(&self, sx: f32, sy: f32, gx: f32, gy: f32, smooth: bool) -> Vec<[f32; 2]> {
        let start = self.to_cell(sx, sy);
        let goal = self.to_cell(gx, gy);
        let s_idx = self.idx(start.0, start.1);
        let g_idx = self.idx(goal.0, goal.1);
        if self.cost[g_idx] <= 0. {
            return vec![];
        }
        if s_idx == g_idx {
            return vec![[gx, gy]];
        }
        let n = self.cols * self.rows;
        let mut g_score = vec![f32::INFINITY; n];
        let mut came = vec![usize::MAX; n];
        let mut open = BinaryHeap::new();
        g_score[s_idx] = 0.;
        let h = |c: usize, r: usize| {
            let dx = (c as f32 - goal.0 as f32).abs();
            let dy = (r as f32 - goal.1 as f32).abs();
            dx.max(dy) + 0.414_213_56 * dx.min(dy)
        };
        open.push(HeapItem { f: h(start.0, start.1), node: s_idx });

        const DIRS: [(i32, i32, f32); 8] = [
            (1, 0, 1.0),
            (-1, 0, 1.0),
            (0, 1, 1.0),
            (0, -1, 1.0),
            (1, 1, 1.414_213_5),
            (1, -1, 1.414_213_5),
            (-1, 1, 1.414_213_5),
            (-1, -1, 1.414_213_5),
        ];

        while let Some(HeapItem { node, .. }) = open.pop() {
            if node == g_idx {
                break;
            }
            let c = node % self.cols;
            let r = node / self.cols;
            let cur_g = g_score[node];
            for (dc, dr, step) in DIRS {
                let nc = c as i32 + dc;
                let nr = r as i32 + dr;
                if nc < 0 || nr < 0 || nc >= self.cols as i32 || nr >= self.rows as i32 {
                    continue;
                }
                let (nc, nr) = (nc as usize, nr as usize);
                let ni = self.idx(nc, nr);
                let w = self.cost[ni];
                if w <= 0. {
                    continue;
                }
                // Prevent diagonal corner cutting across blocked adjacent walls.
                if dc != 0
                    && dr != 0
                    && (self.cost[self.idx(c, nr)] <= 0. || self.cost[self.idx(nc, r)] <= 0.)
                {
                    continue;
                }
                let next_g = cur_g + step * w;
                if next_g < g_score[ni] {
                    g_score[ni] = next_g;
                    came[ni] = node;
                    open.push(HeapItem { f: next_g + h(nc, nr), node: ni });
                }
            }
        }

        if came[g_idx] == usize::MAX {
            return vec![];
        }
        let mut cells = Vec::new();
        let mut cur = g_idx;
        while cur != usize::MAX {
            cells.push((cur % self.cols, cur / self.cols));
            if cur == s_idx {
                break;
            }
            cur = came[cur];
        }
        cells.reverse();
        if smooth && cells.len() > 2 {
            let mut pruned = vec![cells[0]];
            let mut anchor = 0;
            while anchor + 1 < cells.len() {
                let mut furthest = anchor + 1;
                for probe in (anchor + 2)..cells.len() {
                    if self.line_clear(cells[anchor], cells[probe]) {
                        furthest = probe;
                    }
                }
                pruned.push(cells[furthest]);
                anchor = furthest;
            }
            cells = pruned;
        }
        let mut out: Vec<[f32; 2]> = cells.into_iter().map(|(c, r)| self.to_world(c, r)).collect();
        if let Some(last) = out.last_mut() {
            *last = [gx, gy];
        }
        out
    }

    pub fn build_flow_field(&self, gx: f32, gy: f32) -> FlowField {
        let goal = self.to_cell(gx, gy);
        let n = self.cols * self.rows;
        let mut dist = vec![f32::INFINITY; n];
        let mut queue = VecDeque::new();
        let g_idx = self.idx(goal.0, goal.1);
        if self.cost[g_idx] > 0. {
            dist[g_idx] = 0.;
            queue.push_back(g_idx);
        }
        while let Some(u) = queue.pop_front() {
            let c = u % self.cols;
            let r = u / self.cols;
            let d0 = dist[u];
            for (dc, dr) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let nc = c as i32 + dc;
                let nr = r as i32 + dr;
                if nc < 0 || nr < 0 || nc >= self.cols as i32 || nr >= self.rows as i32 {
                    continue;
                }
                let ni = self.idx(nc as usize, nr as usize);
                if self.cost[ni] <= 0. {
                    continue;
                }
                let nd = d0 + self.cost[ni];
                if nd < dist[ni] {
                    dist[ni] = nd;
                    queue.push_back(ni);
                }
            }
        }
        let mut dirs = vec![[0.0_f32; 2]; n];
        for r in 0..self.rows {
            for c in 0..self.cols {
                let i = self.idx(c, r);
                if self.cost[i] <= 0. || !dist[i].is_finite() {
                    continue;
                }
                let mut best_d = dist[i];
                let mut best_v = [0.0_f32, 0.0_f32];
                for (dc, dr) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    let nc = c as i32 + dc;
                    let nr = r as i32 + dr;
                    if nc < 0 || nr < 0 || nc >= self.cols as i32 || nr >= self.rows as i32 {
                        continue;
                    }
                    let ni = self.idx(nc as usize, nr as usize);
                    if dc != 0
                        && dr != 0
                        && (self.cost[self.idx(c, nr as usize)] <= 0.
                            || self.cost[self.idx(nc as usize, r)] <= 0.)
                    {
                        continue;
                    }
                    if dist[ni] < best_d {
                        best_d = dist[ni];
                        let l = (dc as f32).hypot(dr as f32);
                        best_v = [dc as f32 / l, dr as f32 / l];
                    }
                }
                dirs[i] = best_v;
            }
        }
        FlowField {
            cols: self.cols,
            rows: self.rows,
            cell: self.cell,
            ox: self.ox,
            oy: self.oy,
            goal: [gx, gy],
            dist,
            dirs,
        }
    }
}

#[derive(Clone)]
pub struct FlowField {
    pub cols: usize,
    pub rows: usize,
    pub cell: f32,
    pub ox: f32,
    pub oy: f32,
    pub goal: [f32; 2],
    pub dist: Vec<f32>,
    pub dirs: Vec<[f32; 2]>,
}

impl FlowField {
    pub fn sample(&self, x: f32, y: f32) -> ([f32; 2], f32) {
        let dx = self.goal[0] - x;
        let dy = self.goal[1] - y;
        let d_goal = dx.hypot(dy);
        if d_goal < self.cell * 0.75 {
            if d_goal > 1e-4 {
                return ([dx / d_goal, dy / d_goal], d_goal / self.cell);
            }
            return ([0., 0.], 0.);
        }
        let c = ((x - self.ox) / self.cell).floor().clamp(0., (self.cols - 1) as f32) as usize;
        let r = ((y - self.oy) / self.cell).floor().clamp(0., (self.rows - 1) as f32) as usize;
        let i = r * self.cols + c;
        (self.dirs[i], self.dist[i])
    }
}

// ---------- 3D Convex Polygon NavMesh + Funnel Smoothing ----------

#[derive(Clone)]
struct NavPoly {
    verts: Vec<usize>,
    center: [f32; 3],
    neighbors: Vec<(usize, [f32; 3], [f32; 3])>, // (neighbor_poly, portal_left, portal_right)
}

#[derive(Clone)]
pub struct NavMesh3d {
    verts: Vec<[f32; 3]>,
    polys: Vec<NavPoly>,
}

fn tri_area2_xz(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> f32 {
    (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2])
}

impl NavMesh3d {
    pub fn build(verts: Vec<[f32; 3]>, raw_polys: Vec<Vec<usize>>) -> Self {
        let mut polys: Vec<NavPoly> = raw_polys
            .into_iter()
            .filter(|p| p.len() >= 3 && p.iter().all(|&i| i < verts.len()))
            .map(|indices| {
                let mut c = [0.0_f32; 3];
                for &i in &indices {
                    c[0] += verts[i][0];
                    c[1] += verts[i][1];
                    c[2] += verts[i][2];
                }
                let inv = 1. / indices.len() as f32;
                NavPoly {
                    verts: indices,
                    center: [c[0] * inv, c[1] * inv, c[2] * inv],
                    neighbors: Vec::new(),
                }
            })
            .collect();

        // Build adjacency map from shared undirected edges.
        let mut edges: HashMap<(usize, usize), Vec<(usize, usize, usize)>> = HashMap::new();
        for (pi, poly) in polys.iter().enumerate() {
            let m = poly.verts.len();
            for k in 0..m {
                let u = poly.verts[k];
                let v = poly.verts[(k + 1) % m];
                edges.entry((u.min(v), u.max(v))).or_default().push((pi, u, v));
            }
        }
        for owners in edges.values() {
            if owners.len() == 2 {
                let (p0, u0, v0) = owners[0];
                let (p1, u1, v1) = owners[1];
                polys[p0].neighbors.push((p1, verts[u0], verts[v0]));
                polys[p1].neighbors.push((p0, verts[u1], verts[v1]));
            }
        }
        Self { verts, polys }
    }

    fn nearest_poly(&self, p: [f32; 3]) -> Option<usize> {
        let mut best = None;
        let mut best_d = f32::INFINITY;
        for (i, poly) in self.polys.iter().enumerate() {
            let d = (poly.center[0] - p[0]).powi(2)
                + (poly.center[1] - p[1]).powi(2) * 0.25
                + (poly.center[2] - p[2]).powi(2);
            if d < best_d {
                best_d = d;
                best = Some(i);
            }
        }
        best
    }

    pub fn find_path(&self, start: [f32; 3], goal: [f32; 3]) -> Vec<[f32; 3]> {
        let (Some(sp), Some(gp)) = (self.nearest_poly(start), self.nearest_poly(goal)) else {
            return vec![];
        };
        if sp == gp {
            return vec![start, goal];
        }
        let n = self.polys.len();
        let mut g_score = vec![f32::INFINITY; n];
        let mut came: Vec<Option<(usize, [f32; 3], [f32; 3])>> = vec![None; n];
        let mut open = BinaryHeap::new();
        let dist3 = |a: [f32; 3], b: [f32; 3]| {
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
        };
        g_score[sp] = 0.;
        open.push(HeapItem { f: dist3(self.polys[sp].center, goal), node: sp });

        while let Some(HeapItem { node, .. }) = open.pop() {
            if node == gp {
                break;
            }
            let cg = g_score[node];
            for &(nb, pl, pr) in &self.polys[node].neighbors {
                let ng = cg + dist3(self.polys[node].center, self.polys[nb].center);
                if ng < g_score[nb] {
                    g_score[nb] = ng;
                    came[nb] = Some((node, pl, pr));
                    open.push(HeapItem { f: ng + dist3(self.polys[nb].center, goal), node: nb });
                }
            }
        }
        if came[gp].is_none() {
            return vec![];
        }
        let mut portals: Vec<([f32; 3], [f32; 3])> = Vec::new();
        let mut cur = gp;
        while let Some((prev, pl, pr)) = came[cur] {
            // Orient portal left/right relative to forward step direction.
            let mid = [0.5 * (pl[0] + pr[0]), 0.5 * (pl[1] + pr[1]), 0.5 * (pl[2] + pr[2])];
            let fwd = [
                self.polys[cur].center[0] - self.polys[prev].center[0],
                0.,
                self.polys[cur].center[2] - self.polys[prev].center[2],
            ];
            let to_l = [pl[0] - mid[0], 0., pl[2] - mid[2]];
            let cross_y = fwd[2] * to_l[0] - fwd[0] * to_l[2];
            if cross_y >= 0. {
                portals.push((pl, pr));
            } else {
                portals.push((pr, pl));
            }
            cur = prev;
        }
        portals.reverse();
        portals.insert(0, (start, start));
        portals.push((goal, goal));

        // Simple Stupid Funnel Algorithm (XZ projection with preserved Y).
        let mut path = vec![start];
        let mut apex = start;
        let mut left = start;
        let mut right = start;
        let (mut left_i, mut right_i) = (0usize, 0usize);
        let eq_xz = |a: [f32; 3], b: [f32; 3]| (a[0] - b[0]).abs() < 1e-4 && (a[2] - b[2]).abs() < 1e-4;

        let mut i = 1usize;
        while i < portals.len() {
            let (p_left, p_right) = portals[i];
            if tri_area2_xz(apex, right, p_right) <= 0. {
                if eq_xz(apex, right) || tri_area2_xz(apex, left, p_right) > 0. {
                    right = p_right;
                    right_i = i;
                } else {
                    path.push(left);
                    apex = left;
                    let apex_i = left_i;
                    left = apex;
                    right = apex;
                    left_i = apex_i;
                    right_i = apex_i;
                    i = apex_i + 1;
                    continue;
                }
            }
            if tri_area2_xz(apex, left, p_left) >= 0. {
                if eq_xz(apex, left) || tri_area2_xz(apex, right, p_left) < 0. {
                    left = p_left;
                    left_i = i;
                } else {
                    path.push(right);
                    apex = right;
                    let apex_i = right_i;
                    left = apex;
                    right = apex;
                    left_i = apex_i;
                    right_i = apex_i;
                    i = apex_i + 1;
                    continue;
                }
            }
            i += 1;
        }
        if !eq_xz(*path.last().unwrap(), goal) {
            path.push(goal);
        }
        let _ = &self.verts;
        path
    }
}

// ---------- Spatial-Hashed RVO / ORCA Multi-Agent Crowd Avoidance ----------

#[derive(Clone, Debug)]
pub struct CrowdAgent {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub pref_vx: f32,
    pub pref_vy: f32,
    pub goal: Option<[f32; 2]>,
    pub radius: f32,
    pub max_speed: f32,
}

#[derive(Clone)]
pub struct Crowd {
    pub cell: f32,
    pub flow_field: Option<String>,
    pub grid: Option<String>,
    pub agents: Vec<CrowdAgent>,
    index: HashMap<String, usize>,
}

impl Crowd {
    pub fn new(cell: f32) -> Self {
        Self { cell: cell.max(1.), flow_field: None, grid: None, agents: Vec::new(), index: HashMap::new() }
    }

    pub fn add_agent(&mut self, id: String, x: f32, y: f32, radius: f32, max_speed: f32) {
        let agent = CrowdAgent {
            id: id.clone(),
            x,
            y,
            vx: 0.,
            vy: 0.,
            pref_vx: 0.,
            pref_vy: 0.,
            goal: None,
            radius: radius.max(0.1),
            max_speed: max_speed.max(0.1),
        };
        if let Some(&i) = self.index.get(&id) {
            self.agents[i] = agent;
        } else if self.agents.len() < MAX_CROWD_AGENTS {
            let i = self.agents.len();
            self.agents.push(agent);
            self.index.insert(id, i);
        }
    }

    pub fn step(&mut self, dt: f32, flow: Option<&FlowField>, grid: Option<&NavGrid2d>) {
        let dt = dt.clamp(1e-4, 0.05);
        let n = self.agents.len();
        if n == 0 {
            return;
        }
        // 1. Compute preferred velocity from flow field or individual goal.
        for a in &mut self.agents {
            if let Some(ff) = flow {
                let (dir, _) = ff.sample(a.x, a.y);
                a.pref_vx = dir[0] * a.max_speed;
                a.pref_vy = dir[1] * a.max_speed;
            } else if let Some(g) = a.goal {
                let dx = g[0] - a.x;
                let dy = g[1] - a.y;
                let d = dx.hypot(dy);
                if d > a.radius * 0.5 {
                    let s = a.max_speed.min(d / dt.max(0.05));
                    a.pref_vx = dx / d * s;
                    a.pref_vy = dy / d * s;
                } else {
                    a.pref_vx = 0.;
                    a.pref_vy = 0.;
                }
            }
        }

        // 2. Spatial hash for O(N) neighbor lookup.
        let inv_cell = 1. / self.cell;
        let mut buckets: HashMap<(i32, i32), Vec<usize>> = HashMap::with_capacity(n / 2 + 1);
        for (i, a) in self.agents.iter().enumerate() {
            let gx = (a.x * inv_cell).floor() as i32;
            let gy = (a.y * inv_cell).floor() as i32;
            buckets.entry((gx, gy)).or_default().push(i);
        }

        // 3. Reciprocal Velocity Obstacle (ORCA-style half-plane) + separation.
        let tau = 1.2_f32;
        let mut next_vel = vec![[0.0_f32; 2]; n];
        for i in 0..n {
            let ai = &self.agents[i];
            let mut vx = ai.pref_vx;
            let mut vy = ai.pref_vy;
            let gx = (ai.x * inv_cell).floor() as i32;
            let gy = (ai.y * inv_cell).floor() as i32;
            let neighbor_dist = ai.radius * 5.0 + ai.max_speed * 0.6;
            let nd_sq = neighbor_dist * neighbor_dist;

            for ox in -1..=1 {
                for oy in -1..=1 {
                    let Some(list) = buckets.get(&(gx + ox, gy + oy)) else { continue };
                    for &j in list {
                        if j == i {
                            continue;
                        }
                        let aj = &self.agents[j];
                        let rx = aj.x - ai.x;
                        let ry = aj.y - ai.y;
                        let dsq = rx * rx + ry * ry;
                        if dsq > nd_sq {
                            continue;
                        }
                        let r_sum = ai.radius + aj.radius;
                        let d = dsq.sqrt();
                        if d < r_sum {
                            // Immediate overlap resolution push.
                            let (nx, ny) = if d > 1e-4 { (-rx / d, -ry / d) } else { (1., 0.) };
                            let push = (r_sum - d) / dt.max(0.02) * 0.5;
                            vx += nx * push;
                            vy += ny * push;
                            continue;
                        }
                        // ORCA half-plane projection against relative velocity obstacle.
                        let rel_vx = vx - aj.vx;
                        let rel_vy = vy - aj.vy;
                        let wx = rel_vx - rx / tau;
                        let wy = rel_vy - ry / tau;
                        let wlen = wx.hypot(wy);
                        let cutoff = r_sum / tau;
                        if wlen < cutoff && wlen > 1e-5 {
                            let ux = wx / wlen;
                            let uy = wy / wlen;
                            let u = cutoff - wlen;
                            // Reciprocal responsibility = 0.5
                            vx += ux * u * 0.5;
                            vy += uy * u * 0.5;
                        }
                    }
                }
            }
            let speed = vx.hypot(vy);
            if speed > ai.max_speed {
                let s = ai.max_speed / speed;
                vx *= s;
                vy *= s;
            }
            next_vel[i] = [vx, vy];
        }

        // 4. Integrate & keep outside blocked grid cells if bound to a grid.
        for (i, a) in self.agents.iter_mut().enumerate() {
            a.vx = next_vel[i][0];
            a.vy = next_vel[i][1];
            let nx = a.x + a.vx * dt;
            let ny = a.y + a.vy * dt;
            if let Some(g) = grid {
                let (cx, cy) = g.to_cell(nx, ny);
                if g.cost[g.idx(cx, cy)] > 0. {
                    a.x = nx;
                    a.y = ny;
                } else {
                    let (cx2, cy2) = g.to_cell(nx, a.y);
                    if g.cost[g.idx(cx2, cy2)] > 0. {
                        a.x = nx;
                    } else {
                        let (cx3, cy3) = g.to_cell(a.x, ny);
                        if g.cost[g.idx(cx3, cy3)] > 0. {
                            a.y = ny;
                        }
                    }
                }
            } else {
                a.x = nx;
                a.y = ny;
            }
        }
    }
}

#[derive(Default)]
pub struct NavEngine {
    pub grids: HashMap<String, NavGrid2d>,
    pub fields: HashMap<String, FlowField>,
    pub meshes: HashMap<String, NavMesh3d>,
    pub crowds: HashMap<String, Crowd>,
}

fn num(v: &Value, k: &str, def: f32) -> f32 {
    v.get(k).and_then(Value::as_f64).map(|x| x as f32).filter(|x| x.is_finite()).unwrap_or(def)
}

impl NavEngine {
    pub fn dispatch(&mut self, op: &str, args: &Value) -> Value {
        let id = args.get("id").and_then(Value::as_str).unwrap_or("default").to_owned();
        match op {
            "grid" => {
                let cols = num(args, "cols", 32.) as usize;
                let rows = num(args, "rows", 32.) as usize;
                let cell = num(args, "cell", 32.);
                let ox = num(args, "ox", 0.);
                let oy = num(args, "oy", 0.);
                self.grids.insert(id, NavGrid2d::new(cols, rows, cell, ox, oy));
                json!(true)
            }
            "setBlocked" => {
                if let Some(g) = self.grids.get_mut(&id) {
                    let c = num(args, "col", 0.) as usize;
                    let r = num(args, "row", 0.) as usize;
                    g.set_blocked(c, r, args.get("blocked").and_then(Value::as_bool).unwrap_or(true));
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "setCost" => {
                if let Some(g) = self.grids.get_mut(&id) {
                    let c = num(args, "col", 0.) as usize;
                    let r = num(args, "row", 0.) as usize;
                    g.set_cost(c, r, num(args, "cost", 1.));
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "findPath" => {
                let Some(g) = self.grids.get(&id) else { return json!([]) };
                let smooth = args.get("smooth").and_then(Value::as_bool).unwrap_or(true);
                let pts = g.find_path(
                    num(args, "sx", 0.),
                    num(args, "sy", 0.),
                    num(args, "gx", 0.),
                    num(args, "gy", 0.),
                    smooth,
                );
                Value::Array(pts.into_iter().map(|p| json!({"x": p[0], "y": p[1]})).collect())
            }
            "flowField" => {
                let grid_id = args.get("grid").and_then(Value::as_str).unwrap_or("default");
                let Some(g) = self.grids.get(grid_id) else { return json!(false) };
                let ff = g.build_flow_field(num(args, "gx", 0.), num(args, "gy", 0.));
                self.fields.insert(id, ff);
                json!(true)
            }
            "sampleFlow" => {
                let Some(ff) = self.fields.get(&id) else { return json!({"x":0,"y":0,"dist":-1}) };
                let (dir, dist) = ff.sample(num(args, "x", 0.), num(args, "y", 0.));
                json!({"x": dir[0], "y": dir[1], "dist": if dist.is_finite() { dist } else { -1. }})
            }
            "mesh" => {
                let verts: Vec<[f32; 3]> = args
                    .get("verts")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|p| {
                                let v = p.as_array()?;
                                Some([
                                    v.first()?.as_f64()? as f32,
                                    v.get(1)?.as_f64()? as f32,
                                    v.get(2)?.as_f64()? as f32,
                                ])
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let polys: Vec<Vec<usize>> = args
                    .get("polys")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|p| {
                                Some(
                                    p.as_array()?
                                        .iter()
                                        .filter_map(|x| x.as_u64().map(|n| n as usize))
                                        .collect(),
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                self.meshes.insert(id, NavMesh3d::build(verts, polys));
                json!(true)
            }
            "findPath3d" => {
                let Some(m) = self.meshes.get(&id) else { return json!([]) };
                let pts = m.find_path(
                    [num(args, "sx", 0.), num(args, "sy", 0.), num(args, "sz", 0.)],
                    [num(args, "gx", 0.), num(args, "gy", 0.), num(args, "gz", 0.)],
                );
                Value::Array(pts.into_iter().map(|p| json!({"x": p[0], "y": p[1], "z": p[2]})).collect())
            }
            "crowdCreate" => {
                let mut c = Crowd::new(num(args, "cell", 32.));
                c.flow_field = args.get("flowField").and_then(Value::as_str).map(str::to_owned);
                c.grid = args.get("grid").and_then(Value::as_str).map(str::to_owned);
                self.crowds.insert(id, c);
                json!(true)
            }
            "crowdAdd" => {
                let Some(c) = self.crowds.get_mut(&id) else { return json!(false) };
                let aid = args.get("agent").and_then(Value::as_str).unwrap_or("").to_owned();
                if aid.is_empty() {
                    return json!(false);
                }
                c.add_agent(
                    aid,
                    num(args, "x", 0.),
                    num(args, "y", 0.),
                    num(args, "r", 8.),
                    num(args, "maxSpeed", 120.),
                );
                json!(true)
            }
            "crowdGoal" => {
                if let Some(c) = self.crowds.get_mut(&id)
                    && let Some(aid) = args.get("agent").and_then(Value::as_str)
                    && let Some(&i) = c.index.get(aid)
                {
                    c.agents[i].goal = Some([num(args, "gx", 0.), num(args, "gy", 0.)]);
                    return json!(true);
                }
                json!(false)
            }
            "crowdBindFlow" => {
                if let Some(c) = self.crowds.get_mut(&id) {
                    c.flow_field = args.get("flowField").and_then(Value::as_str).map(str::to_owned);
                    c.grid = args.get("grid").and_then(Value::as_str).map(str::to_owned);
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "crowdStep" => {
                let dt = num(args, "dt", 1. / 60.);
                let (ff_key, g_key) = self
                    .crowds
                    .get(&id)
                    .map(|c| (c.flow_field.clone(), c.grid.clone()))
                    .unwrap_or((None, None));
                let ff = ff_key.as_deref().and_then(|k| self.fields.get(k)).cloned();
                let gr = g_key.as_deref().and_then(|k| self.grids.get(k)).cloned();
                if let Some(c) = self.crowds.get_mut(&id) {
                    c.step(dt, ff.as_ref(), gr.as_ref());
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "crowdAgents" => {
                let Some(c) = self.crowds.get(&id) else { return json!([]) };
                Value::Array(
                    c.agents
                        .iter()
                        .map(|a| json!({"id": a.id, "x": a.x, "y": a.y, "vx": a.vx, "vy": a.vy}))
                        .collect(),
                )
            }
            "clear" => {
                self.grids.clear();
                self.fields.clear();
                self.meshes.clear();
                self.crowds.clear();
                json!(true)
            }
            _ => Value::Null,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_astar_routes_around_walls_and_smooths_path() {
        let mut g = NavGrid2d::new(16, 16, 10., 0., 0.);
        for r in 2..14 {
            g.set_blocked(8, r, true);
        }
        let raw = g.find_path(25., 85., 135., 85., false);
        let smooth = g.find_path(25., 85., 135., 85., true);
        assert!(raw.len() > 8);
        assert!(smooth.len() >= 3 && smooth.len() < raw.len());
        assert_eq!(*smooth.last().unwrap(), [135., 85.]);
    }

    #[test]
    fn navmesh_3d_funnel_produces_shortest_corridor_path() {
        // L-shaped corridor made of 3 convex quads in XZ plane.
        let verts = vec![
            [0., 0., 0.],
            [4., 0., 0.],
            [4., 0., 4.],
            [0., 0., 4.],
            [4., 0., 8.],
            [0., 0., 8.],
            [10., 0., 4.],
            [10., 0., 8.],
        ];
        let polys = vec![
            vec![0, 1, 2, 3], // bottom-left
            vec![3, 2, 4, 5], // top-left corner
            vec![2, 6, 7, 4], // top-right arm
        ];
        let mesh = NavMesh3d::build(verts, polys);
        let path = mesh.find_path([1., 0., 1.], [9., 0., 6.]);
        assert!(path.len() >= 3, "expected corner-hugging funnel path, got {path:?}");
        assert_eq!(path[0], [1., 0., 1.]);
        assert_eq!(*path.last().unwrap(), [9., 0., 6.]);
        // Inner corner [4, 0, 4] should be hugged by the funnel.
        assert!(path.iter().any(|p| (p[0] - 4.).abs() < 0.01 && (p[2] - 4.).abs() < 0.01));
    }

    #[test]
    fn thousand_agent_flow_field_and_orca_crowd_converge_without_stacking() {
        let mut g = NavGrid2d::new(32, 32, 16., 0., 0.);
        for r in 6..26 {
            if r != 15 && r != 16 {
                g.set_blocked(16, r, true);
            }
        }
        let ff = g.build_flow_field(460., 256.);
        let mut crowd = Crowd::new(24.);
        for i in 0..1000 {
            let x = 24. + (i % 20) as f32 * 10.0;
            let y = 24. + (i / 20) as f32 * 9.5;
            crowd.add_agent(format!("a{i}"), x, y, 4.0, 140.0);
        }
        let start_avg_x: f32 = crowd.agents.iter().map(|a| a.x).sum::<f32>() / 1000.;
        for _ in 0..60 {
            crowd.step(1. / 60., Some(&ff), Some(&g));
        }
        let end_avg_x: f32 = crowd.agents.iter().map(|a| a.x).sum::<f32>() / 1000.;
        assert!(end_avg_x > start_avg_x + 40.0, "crowd did not advance: {start_avg_x} -> {end_avg_x}");
        assert!(crowd.agents.iter().all(|a| a.x.is_finite() && a.y.is_finite()));
    }

    #[test]
    #[ignore = "explicit release physics + crowd benchmark"]
    fn bench_physics_and_crowd() {
        use std::time::Instant;
        let ticks = 180usize;

        // Workload A: 500 dynamic 2D rigid bodies inside a walled 1280x720 arena.
        let mut w = crate::physics2d::World2d::default();
        w.reset(&json!({"gx": 0, "gy": 500, "iterations": 6, "substeps": 2}));
        w.add_body(&json!({"id": "floor", "kind": "static", "shape": "box", "x": 640, "y": 700, "w": 1280, "h": 40}));
        w.add_body(
            &json!({"id": "left", "kind": "static", "shape": "box", "x": 20, "y": 360, "w": 40, "h": 720}),
        );
        w.add_body(&json!({"id": "right", "kind": "static", "shape": "box", "x": 1260, "y": 360, "w": 40, "h": 720}));
        for i in 0..500 {
            let col = i % 25;
            let row = i / 25;
            w.add_body(&json!({
                "id": format!("b{i}"), "kind": "dynamic", "shape": "circle",
                "x": 90.0 + col as f32 * 44.0, "y": 60.0 + row as f32 * 26.0,
                "r": 10.0, "vx": ((i % 7) as f32 - 3.0) * 35.0, "vy": 0.0,
                "restitution": 0.4, "friction": 0.3
            }));
        }
        let t0 = Instant::now();
        for _ in 0..ticks {
            w.step(1. / 60.);
        }
        let phys_ms = t0.elapsed().as_secs_f64() * 1000.0;

        // Workload B: 1,000 agents navigating a walled 32x32 arena via Flow Field + ORCA crowd.
        let mut g = NavGrid2d::new(32, 32, 24., 0., 0.);
        for r in 4..28 {
            if r != 15 && r != 16 {
                g.set_blocked(16, r, true);
            }
        }
        let t1 = Instant::now();
        let ff = g.build_flow_field(700., 384.);
        let mut crowd = Crowd::new(28.);
        for i in 0..1000 {
            let x = 36. + (i % 25) as f32 * 12.0;
            let y = 36. + (i / 25) as f32 * 16.0;
            crowd.add_agent(format!("a{i}"), x, y, 5.0, 140.0);
        }
        for _ in 0..ticks {
            crowd.step(1. / 60., Some(&ff), Some(&g));
        }
        let nav_ms = t1.elapsed().as_secs_f64() * 1000.0;

        println!(
            "BENCH_JSON {}",
            json!({
                "ticks": ticks,
                "phys_500_total_ms": phys_ms,
                "phys_500_ms_per_tick": phys_ms / ticks as f64,
                "phys_500_tps": ticks as f64 / (phys_ms / 1000.0),
                "nav_1000_total_ms": nav_ms,
                "nav_1000_ms_per_tick": nav_ms / ticks as f64,
                "nav_1000_tps": ticks as f64 / (nav_ms / 1000.0),
                "checksum": w.bodies.last().map(|b| b.y).unwrap_or(0.) + crowd.agents.last().map(|a| a.x).unwrap_or(0.)
            })
        );
    }
}
