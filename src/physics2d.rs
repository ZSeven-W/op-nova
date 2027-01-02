//! Deterministic 2D rigid-body physics engine with Sequential Impulse solver,
//! Baumgarte stabilization, warm-starting, CCD anti-tunneling, joints, layers/masks,
//! sensors, raycast/overlap queries, and moveAndSlide.
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};

pub const MAX_BODIES_2D: usize = 2048;
pub const MAX_JOINTS_2D: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyKind2d {
    Dynamic,
    Static,
    Kinematic,
}

impl BodyKind2d {
    fn parse(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "static" => Self::Static,
            "kinematic" => Self::Kinematic,
            _ => Self::Dynamic,
        }
    }
    fn as_str(self) -> &'static str {
        match self {
            Self::Dynamic => "dynamic",
            Self::Static => "static",
            Self::Kinematic => "kinematic",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Shape2d {
    Circle { r: f32 },
    Box { hw: f32, hh: f32 },
    Capsule { r: f32, hh: f32 },
    Poly { verts: Vec<[f32; 2]> },
}

impl Shape2d {
    fn bounding_radius(&self) -> f32 {
        match self {
            Self::Circle { r } => *r,
            Self::Box { hw, hh } => hw.hypot(*hh),
            Self::Capsule { r, hh } => r + hh,
            Self::Poly { verts } => verts.iter().map(|v| v[0].hypot(v[1])).fold(0.1_f32, f32::max),
        }
    }
    fn min_extent(&self) -> f32 {
        match self {
            Self::Circle { r } => *r,
            Self::Box { hw, hh } => hw.min(*hh),
            Self::Capsule { r, .. } => *r,
            Self::Poly { verts } => {
                let mut m = f32::INFINITY;
                for v in verts {
                    m = m.min(v[0].hypot(v[1]));
                }
                if m.is_finite() { m.max(0.5) } else { 1. }
            }
        }
    }
    fn inertia(&self, mass: f32) -> f32 {
        match self {
            Self::Circle { r } => 0.5 * mass * r * r,
            Self::Box { hw, hh } => mass * ((2. * hw).powi(2) + (2. * hh).powi(2)) / 12.0,
            Self::Capsule { r, hh } => mass * (0.5 * r * r + (2. * hh).powi(2) / 12.0),
            Self::Poly { .. } => {
                let r = self.bounding_radius();
                0.5 * mass * r * r
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Body2d {
    pub id: String,
    pub kind: BodyKind2d,
    pub shape: Shape2d,
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub vx: f32,
    pub vy: f32,
    pub omega: f32,
    pub fx: f32,
    pub fy: f32,
    pub torque: f32,
    pub inv_mass: f32,
    pub inv_inertia: f32,
    pub restitution: f32,
    pub friction: f32,
    pub linear_damping: f32,
    pub angular_damping: f32,
    #[allow(dead_code)]
    pub fixed_rotation: bool,
    pub ccd: bool,
    #[allow(dead_code)]
    pub sensor: bool,
    pub layer: u32,
    pub mask: u32,
    pub tag: String,
}

impl Body2d {
    fn aabb(&self) -> (f32, f32, f32, f32) {
        let r = self.shape.bounding_radius();
        (self.x - r, self.y - r, self.x + r, self.y + r)
    }
    fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "kind": self.kind.as_str(),
            "x": self.x,
            "y": self.y,
            "angle": self.angle,
            "vx": self.vx,
            "vy": self.vy,
            "omega": self.omega,
            "sensor": self.sensor,
            "layer": self.layer,
            "mask": self.mask,
            "tag": self.tag,
        })
    }
}

#[derive(Clone, Debug)]
pub enum Joint2d {
    Distance { a: String, b: String, length: f32, stiffness: f32, damping: f32 },
    Revolute { a: String, b: String, local_a: [f32; 2], local_b: [f32; 2] },
}

#[derive(Clone, Debug)]
pub struct Contact2d {
    pub a_idx: usize,
    pub b_idx: usize,
    pub nx: f32,
    pub ny: f32,
    pub depth: f32,
    pub px: f32,
    pub py: f32,
    #[allow(dead_code)]
    pub sensor: bool,
    pub jn: f32,
    pub jt: f32,
}

#[derive(Clone, Debug)]
pub struct ContactReport2d {
    pub a: String,
    pub b: String,
    pub nx: f32,
    pub ny: f32,
    pub depth: f32,
    #[allow(dead_code)]
    pub sensor: bool,
}

pub struct World2d {
    pub gx: f32,
    pub gy: f32,
    pub iterations: usize,
    pub substeps: usize,
    pub bodies: Vec<Body2d>,
    index: HashMap<String, usize>,
    joints: BTreeMap<String, Joint2d>,
    warm: HashMap<(String, String), (f32, f32)>,
    pub contacts: Vec<ContactReport2d>,
    next_id: u64,
}

impl Default for World2d {
    fn default() -> Self {
        Self {
            gx: 0.,
            gy: 980.,
            iterations: 8,
            substeps: 4,
            bodies: Vec::new(),
            index: HashMap::new(),
            joints: BTreeMap::new(),
            warm: HashMap::new(),
            contacts: Vec::new(),
            next_id: 1,
        }
    }
}

fn num(v: &Value, k: &str, def: f32) -> f32 {
    v.get(k).and_then(Value::as_f64).map(|x| x as f32).filter(|x| x.is_finite()).unwrap_or(def)
}

fn rot2(angle: f32, x: f32, y: f32) -> (f32, f32) {
    let (s, c) = angle.sin_cos();
    (c * x - s * y, s * x + c * y)
}

fn world_poly(body: &Body2d) -> Vec<[f32; 2]> {
    match &body.shape {
        Shape2d::Box { hw, hh } => {
            let pts = [[-*hw, -*hh], [*hw, -*hh], [*hw, *hh], [-*hw, *hh]];
            pts.iter()
                .map(|&[lx, ly]| {
                    let (rx, ry) = rot2(body.angle, lx, ly);
                    [body.x + rx, body.y + ry]
                })
                .collect()
        }
        Shape2d::Poly { verts } => verts
            .iter()
            .map(|&[lx, ly]| {
                let (rx, ry) = rot2(body.angle, lx, ly);
                [body.x + rx, body.y + ry]
            })
            .collect(),
        _ => vec![],
    }
}

fn capsule_segment(b: &Body2d, hh: f32) -> ([f32; 2], [f32; 2]) {
    let (dx, dy) = rot2(b.angle, 0., hh);
    ([b.x - dx, b.y - dy], [b.x + dx, b.y + dy])
}

fn closest_point_on_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let denom = abx * abx + aby * aby;
    if denom < 1e-8 {
        return a;
    }
    let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / denom).clamp(0., 1.);
    [a[0] + abx * t, a[1] + aby * t]
}

fn sat_poly_poly(
    pa: &[[f32; 2]],
    pb: &[[f32; 2]],
    ca: [f32; 2],
    cb: [f32; 2],
) -> Option<(f32, f32, f32, f32, f32)> {
    if pa.len() < 3 || pb.len() < 3 {
        return None;
    }
    let mut min_overlap = f32::INFINITY;
    let mut best_nx = 0.0_f32;
    let mut best_ny = 0.0_f32;
    for poly in [pa, pb] {
        for i in 0..poly.len() {
            let p1 = poly[i];
            let p2 = poly[(i + 1) % poly.len()];
            let ex = p2[0] - p1[0];
            let ey = p2[1] - p1[1];
            let len = ex.hypot(ey);
            if len < 1e-6 {
                continue;
            }
            let nx = -ey / len;
            let ny = ex / len;
            let project = |pts: &[[f32; 2]]| {
                let mut lo = f32::INFINITY;
                let mut hi = f32::NEG_INFINITY;
                for p in pts {
                    let d = p[0] * nx + p[1] * ny;
                    lo = lo.min(d);
                    hi = hi.max(d);
                }
                (lo, hi)
            };
            let (a0, a1) = project(pa);
            let (b0, b1) = project(pb);
            let overlap = a1.min(b1) - a0.max(b0);
            if overlap <= 0. {
                return None;
            }
            if overlap < min_overlap {
                min_overlap = overlap;
                best_nx = nx;
                best_ny = ny;
            }
        }
    }
    // Orient normal from A to B.
    let dx = cb[0] - ca[0];
    let dy = cb[1] - ca[1];
    if dx * best_nx + dy * best_ny < 0. {
        best_nx = -best_nx;
        best_ny = -best_ny;
    }
    // Approximate contact point as average of deepest support vertices.
    let deepest = |pts: &[[f32; 2]], nx: f32, ny: f32| {
        let mut best_d = f32::NEG_INFINITY;
        for p in pts {
            best_d = best_d.max(p[0] * nx + p[1] * ny);
        }
        let mut sx = 0.;
        let mut sy = 0.;
        let mut c = 0.;
        for p in pts {
            if p[0] * nx + p[1] * ny >= best_d - 1.5 {
                sx += p[0];
                sy += p[1];
                c += 1.;
            }
        }
        if c > 0. { [sx / c, sy / c] } else { pts[0] }
    };
    let sa = deepest(pa, best_nx, best_ny);
    let sb = deepest(pb, -best_nx, -best_ny);
    Some((best_nx, best_ny, min_overlap, 0.5 * (sa[0] + sb[0]), 0.5 * (sa[1] + sb[1])))
}

fn collide_circle_obb(
    cx: f32,
    cy: f32,
    r: f32,
    bx: f32,
    by: f32,
    bangle: f32,
    hw: f32,
    hh: f32,
) -> Option<(f32, f32, f32, f32, f32)> {
    let (lx, ly) = rot2(-bangle, cx - bx, cy - by);
    let clamped_x = lx.clamp(-hw, hw);
    let clamped_y = ly.clamp(-hh, hh);
    let dx = lx - clamped_x;
    let dy = ly - clamped_y;
    let dist_sq = dx * dx + dy * dy;
    if dist_sq > r * r {
        return None;
    }
    let (lnx, lny, depth, lpx, lpy) = if dist_sq > 1e-8 {
        let d = dist_sq.sqrt();
        (-dx / d, -dy / d, r - d, clamped_x, clamped_y)
    } else {
        let px = hw - lx.abs();
        let py = hh - ly.abs();
        if px < py {
            let s = if lx >= 0. { -1. } else { 1. };
            (s, 0., px + r, -s * hw, ly)
        } else {
            let s = if ly >= 0. { -1. } else { 1. };
            (0., s, py + r, lx, -s * hh)
        }
    };
    let (nx, ny) = rot2(bangle, lnx, lny);
    let (rx, ry) = rot2(bangle, lpx, lpy);
    Some((nx, ny, depth, bx + rx, by + ry))
}

fn collide_circle_poly(cx: f32, cy: f32, r: f32, poly: &[[f32; 2]]) -> Option<(f32, f32, f32, f32, f32)> {
    let mut best_sq = f32::INFINITY;
    let mut closest = poly[0];
    let mut inside = true;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let cp = closest_point_on_segment([cx, cy], a, b);
        let dsq = (cx - cp[0]).powi(2) + (cy - cp[1]).powi(2);
        if dsq < best_sq {
            best_sq = dsq;
            closest = cp;
        }
        let cross = (b[0] - a[0]) * (cy - a[1]) - (b[1] - a[1]) * (cx - a[0]);
        if cross < 0. {
            inside = false;
        }
    }
    if !inside && best_sq > r * r {
        return None;
    }
    let d = best_sq.sqrt();
    if d > 1e-6 {
        let sign = if inside { 1. } else { -1. };
        let nx = sign * (cx - closest[0]) / d;
        let ny = sign * (cy - closest[1]) / d;
        let depth = if inside { r + d } else { r - d };
        Some((nx, ny, depth, closest[0], closest[1]))
    } else {
        Some((0., 1., r, closest[0], closest[1]))
    }
}

fn collide_bodies(a: &Body2d, b: &Body2d) -> Option<(f32, f32, f32, f32, f32)> {
    match (&a.shape, &b.shape) {
        (Shape2d::Circle { r: ra }, Shape2d::Circle { r: rb }) => {
            let dx = b.x - a.x;
            let dy = b.y - a.y;
            let sum = ra + rb;
            let dsq = dx * dx + dy * dy;
            if dsq >= sum * sum {
                return None;
            }
            let d = dsq.sqrt();
            let (nx, ny) = if d > 1e-6 { (dx / d, dy / d) } else { (0., 1.) };
            Some((nx, ny, sum - d, a.x + nx * ra, a.y + ny * ra))
        }
        (Shape2d::Circle { r }, Shape2d::Box { hw, hh }) => {
            collide_circle_obb(a.x, a.y, *r, b.x, b.y, b.angle, *hw, *hh)
        }
        (Shape2d::Box { hw, hh }, Shape2d::Circle { r }) => {
            let (nx, ny, d, px, py) = collide_circle_obb(b.x, b.y, *r, a.x, a.y, a.angle, *hw, *hh)?;
            Some((-nx, -ny, d, px, py))
        }
        (Shape2d::Capsule { r, hh }, Shape2d::Circle { r: rb }) => {
            let (p0, p1) = capsule_segment(a, *hh);
            let cp = closest_point_on_segment([b.x, b.y], p0, p1);
            let dx = b.x - cp[0];
            let dy = b.y - cp[1];
            let sum = r + rb;
            let dsq = dx * dx + dy * dy;
            if dsq >= sum * sum {
                return None;
            }
            let d = dsq.sqrt();
            let (nx, ny) = if d > 1e-6 { (dx / d, dy / d) } else { (0., 1.) };
            Some((nx, ny, sum - d, cp[0] + nx * r, cp[1] + ny * r))
        }
        (Shape2d::Circle { .. }, Shape2d::Capsule { .. }) => {
            let (nx, ny, d, px, py) = collide_bodies(b, a)?;
            Some((-nx, -ny, d, px, py))
        }
        (Shape2d::Capsule { r, hh }, Shape2d::Box { hw, hh: bhh }) => {
            let (p0, p1) = capsule_segment(a, *hh);
            // Sample endpoints & midpoint against OBB for crisp capsule contact.
            let mut best: Option<(f32, f32, f32, f32, f32)> = None;
            for pt in [p0, [a.x, a.y], p1] {
                if let Some(hit) = collide_circle_obb(pt[0], pt[1], *r, b.x, b.y, b.angle, *hw, *bhh)
                    && best.is_none_or(|prev| hit.2 > prev.2)
                {
                    best = Some(hit);
                }
            }
            best
        }
        (Shape2d::Box { .. }, Shape2d::Capsule { .. }) => {
            let (nx, ny, d, px, py) = collide_bodies(b, a)?;
            Some((-nx, -ny, d, px, py))
        }
        (Shape2d::Capsule { r: ra, hh: ha }, Shape2d::Capsule { r: rb, hh: hb }) => {
            let (a0, a1) = capsule_segment(a, *ha);
            let (b0, b1) = capsule_segment(b, *hb);
            let mut best_sq = f32::INFINITY;
            let mut pa = a0;
            let mut pb = b0;
            for &p in &[a0, a1] {
                let q = closest_point_on_segment(p, b0, b1);
                let dsq = (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2);
                if dsq < best_sq {
                    best_sq = dsq;
                    pa = p;
                    pb = q;
                }
            }
            for &q in &[b0, b1] {
                let p = closest_point_on_segment(q, a0, a1);
                let dsq = (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2);
                if dsq < best_sq {
                    best_sq = dsq;
                    pa = p;
                    pb = q;
                }
            }
            let sum = ra + rb;
            if best_sq >= sum * sum {
                return None;
            }
            let d = best_sq.sqrt();
            let (nx, ny) = if d > 1e-6 { ((pb[0] - pa[0]) / d, (pb[1] - pa[1]) / d) } else { (0., 1.) };
            Some((nx, ny, sum - d, pa[0] + nx * ra, pa[1] + ny * ra))
        }
        (Shape2d::Circle { r }, Shape2d::Poly { .. }) => {
            let poly = world_poly(b);
            collide_circle_poly(a.x, a.y, *r, &poly)
        }
        (Shape2d::Poly { .. }, Shape2d::Circle { .. }) => {
            let (nx, ny, d, px, py) = collide_bodies(b, a)?;
            Some((-nx, -ny, d, px, py))
        }
        (Shape2d::Box { .. } | Shape2d::Poly { .. }, Shape2d::Box { .. } | Shape2d::Poly { .. }) => {
            let pa = world_poly(a);
            let pb = world_poly(b);
            sat_poly_poly(&pa, &pb, [a.x, a.y], [b.x, b.y])
        }
        (Shape2d::Capsule { r, hh }, Shape2d::Poly { .. }) => {
            let poly = world_poly(b);
            let (p0, p1) = capsule_segment(a, *hh);
            let mut best: Option<(f32, f32, f32, f32, f32)> = None;
            for pt in [p0, [a.x, a.y], p1] {
                if let Some(hit) = collide_circle_poly(pt[0], pt[1], *r, &poly)
                    && best.is_none_or(|prev| hit.2 > prev.2)
                {
                    best = Some(hit);
                }
            }
            best
        }
        (Shape2d::Poly { .. }, Shape2d::Capsule { .. }) => {
            let (nx, ny, d, px, py) = collide_bodies(b, a)?;
            Some((-nx, -ny, d, px, py))
        }
    }
}

fn ray_vs_body(ox: f32, oy: f32, dx: f32, dy: f32, max_t: f32, b: &Body2d) -> Option<(f32, f32, f32)> {
    match &b.shape {
        Shape2d::Circle { r } | Shape2d::Capsule { r, .. } => {
            let r_eff = match &b.shape {
                Shape2d::Capsule { r, hh } => r + hh * 0.5,
                _ => *r,
            };
            let fx = ox - b.x;
            let fy = oy - b.y;
            let c = fx * fx + fy * fy - r_eff * r_eff;
            if c <= 0. {
                let len = fx.hypot(fy).max(1e-6);
                return Some((0., fx / len, fy / len));
            }
            let b_dot = fx * dx + fy * dy;
            if b_dot >= 0. {
                return None;
            }
            let disc = b_dot * b_dot - c;
            if disc < 0. {
                return None;
            }
            let t = -b_dot - disc.sqrt();
            if t >= 0. && t <= max_t {
                let hx = ox + dx * t - b.x;
                let hy = oy + dy * t - b.y;
                let len = hx.hypot(hy).max(1e-6);
                Some((t, hx / len, hy / len))
            } else {
                None
            }
        }
        Shape2d::Box { hw, hh } => {
            let (lox, loy) = rot2(-b.angle, ox - b.x, oy - b.y);
            let (ldx, ldy) = rot2(-b.angle, dx, dy);
            let mut tmin = 0.0_f32;
            let mut tmax = max_t;
            let mut hit_nx = 0.0_f32;
            let mut hit_ny = 0.0_f32;
            for (o, d, h, axis) in [(lox, ldx, *hw, 0), (loy, ldy, *hh, 1)] {
                if d.abs() < 1e-8 {
                    if o < -h || o > h {
                        return None;
                    }
                } else {
                    let inv = 1. / d;
                    let mut t1 = (-h - o) * inv;
                    let mut t2 = (h - o) * inv;
                    let mut sign = -1.0_f32;
                    if t1 > t2 {
                        std::mem::swap(&mut t1, &mut t2);
                        sign = 1.0;
                    }
                    if t1 > tmin {
                        tmin = t1;
                        hit_nx = if axis == 0 { sign } else { 0. };
                        hit_ny = if axis == 1 { sign } else { 0. };
                    }
                    tmax = tmax.min(t2);
                    if tmin > tmax {
                        return None;
                    }
                }
            }
            let (nx, ny) = rot2(b.angle, hit_nx, hit_ny);
            Some((tmin, nx, ny))
        }
        Shape2d::Poly { .. } => {
            let poly = world_poly(b);
            let mut best_t = max_t + 1.;
            let mut best_n = (0., 1.);
            for i in 0..poly.len() {
                let p1 = poly[i];
                let p2 = poly[(i + 1) % poly.len()];
                let ex = p2[0] - p1[0];
                let ey = p2[1] - p1[1];
                let denom = dx * ey - dy * ex;
                if denom.abs() < 1e-8 {
                    continue;
                }
                let rx = p1[0] - ox;
                let ry = p1[1] - oy;
                let t = (rx * ey - ry * ex) / denom;
                let u = (rx * dy - ry * dx) / denom;
                if t >= 0. && t <= max_t && (0.0..=1.0).contains(&u) && t < best_t {
                    best_t = t;
                    let len = ex.hypot(ey).max(1e-6);
                    let mut nx = -ey / len;
                    let mut ny = ex / len;
                    if nx * dx + ny * dy > 0. {
                        nx = -nx;
                        ny = -ny;
                    }
                    best_n = (nx, ny);
                }
            }
            if best_t <= max_t { Some((best_t, best_n.0, best_n.1)) } else { None }
        }
    }
}

impl World2d {
    pub fn reset(&mut self, cfg: &Value) {
        self.gx = num(cfg, "gx", 0.);
        self.gy = num(cfg, "gy", 980.);
        self.iterations = (num(cfg, "iterations", 8.) as usize).clamp(1, 32);
        self.substeps = (num(cfg, "substeps", 4.) as usize).clamp(1, 16);
        self.bodies.clear();
        self.index.clear();
        self.joints.clear();
        self.warm.clear();
        self.contacts.clear();
    }

    pub fn add_body(&mut self, cfg: &Value) -> String {
        let id = cfg
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| {
                let s = format!("b{}", self.next_id);
                self.next_id += 1;
                s
            });
        let kind =
            cfg.get("kind").and_then(Value::as_str).map(BodyKind2d::parse).unwrap_or(BodyKind2d::Dynamic);
        let shape_name = cfg.get("shape").and_then(Value::as_str).unwrap_or("box").to_ascii_lowercase();
        let shape = match shape_name.as_str() {
            "circle" => Shape2d::Circle { r: num(cfg, "r", num(cfg, "radius", 16.)).max(0.5) },
            "capsule" => Shape2d::Capsule {
                r: num(cfg, "r", num(cfg, "radius", 12.)).max(0.5),
                hh: (num(cfg, "h", num(cfg, "height", 48.)) * 0.5 - num(cfg, "r", 12.)).max(0.5),
            },
            "poly" | "polygon" => {
                let verts: Vec<[f32; 2]> = cfg
                    .get("verts")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .take(16)
                            .filter_map(|p| {
                                let a = p.as_array()?;
                                Some([a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32])
                            })
                            .collect()
                    })
                    .filter(|v: &Vec<[f32; 2]>| v.len() >= 3)
                    .unwrap_or_else(|| vec![[-16., -16.], [16., -16.], [0., 16.]]);
                Shape2d::Poly { verts }
            }
            _ => Shape2d::Box {
                hw: (num(cfg, "w", num(cfg, "width", 32.)) * 0.5).max(0.5),
                hh: (num(cfg, "h", num(cfg, "height", 32.)) * 0.5).max(0.5),
            },
        };
        let fixed_rotation = cfg.get("fixedRotation").and_then(Value::as_bool).unwrap_or(false);
        let mass = num(cfg, "mass", 1.0).max(0.001);
        let inv_mass = if kind == BodyKind2d::Dynamic { 1. / mass } else { 0. };
        let inv_inertia = if kind == BodyKind2d::Dynamic && !fixed_rotation {
            1. / shape.inertia(mass).max(1e-4)
        } else {
            0.
        };
        let body = Body2d {
            id: id.clone(),
            kind,
            shape,
            x: num(cfg, "x", 0.),
            y: num(cfg, "y", 0.),
            angle: num(cfg, "angle", 0.),
            vx: num(cfg, "vx", 0.),
            vy: num(cfg, "vy", 0.),
            omega: num(cfg, "omega", 0.),
            fx: 0.,
            fy: 0.,
            torque: 0.,
            inv_mass,
            inv_inertia,
            restitution: num(cfg, "restitution", 0.1).clamp(0., 1.),
            friction: num(cfg, "friction", 0.45).clamp(0., 2.),
            linear_damping: num(cfg, "damping", 0.01).clamp(0., 10.),
            angular_damping: num(cfg, "angularDamping", 0.05).clamp(0., 10.),
            fixed_rotation,
            ccd: cfg.get("ccd").and_then(Value::as_bool).unwrap_or(false),
            sensor: cfg.get("sensor").and_then(Value::as_bool).unwrap_or(false),
            layer: cfg.get("layer").and_then(Value::as_u64).unwrap_or(1) as u32,
            mask: cfg.get("mask").and_then(Value::as_u64).unwrap_or(0xFFFF_FFFF) as u32,
            tag: cfg.get("tag").and_then(Value::as_str).unwrap_or("").to_owned(),
        };
        if let Some(&idx) = self.index.get(&id) {
            self.bodies[idx] = body;
        } else if self.bodies.len() < MAX_BODIES_2D {
            let idx = self.bodies.len();
            self.bodies.push(body);
            self.index.insert(id.clone(), idx);
        }
        id
    }

    pub fn remove_body(&mut self, id: &str) -> bool {
        let Some(idx) = self.index.remove(id) else { return false };
        self.bodies.swap_remove(idx);
        if let Some(moved) = self.bodies.get(idx) {
            self.index.insert(moved.id.clone(), idx);
        }
        true
    }

    pub fn add_joint(&mut self, cfg: &Value) -> String {
        let id = cfg
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| {
                let s = format!("j{}", self.next_id);
                self.next_id += 1;
                s
            });
        let a = cfg.get("a").and_then(Value::as_str).unwrap_or("").to_owned();
        let b = cfg.get("b").and_then(Value::as_str).unwrap_or("").to_owned();
        let kind = cfg.get("kind").and_then(Value::as_str).unwrap_or("distance");
        let joint = if kind == "revolute" {
            Joint2d::Revolute {
                a,
                b,
                local_a: [num(cfg, "ax", 0.), num(cfg, "ay", 0.)],
                local_b: [num(cfg, "bx", 0.), num(cfg, "by", 0.)],
            }
        } else {
            let default_len = match (self.index.get(&a), self.index.get(&b)) {
                (Some(&ia), Some(&ib)) => {
                    (self.bodies[ib].x - self.bodies[ia].x).hypot(self.bodies[ib].y - self.bodies[ia].y)
                }
                _ => 64.,
            };
            Joint2d::Distance {
                a,
                b,
                length: num(cfg, "length", default_len).max(0.1),
                stiffness: num(cfg, "stiffness", 0.85).clamp(0.01, 1.),
                damping: num(cfg, "damping", 0.1).clamp(0., 1.),
            }
        };
        if self.joints.len() < MAX_JOINTS_2D {
            self.joints.insert(id.clone(), joint);
        }
        id
    }

    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(1e-4, 0.05);
        let h = dt / self.substeps as f32;
        self.contacts.clear();
        let mut reported = HashMap::<(usize, usize), ContactReport2d>::new();

        for _ in 0..self.substeps {
            // 1. Integrate velocities (forces + gravity + damping).
            for b in &mut self.bodies {
                if b.kind == BodyKind2d::Dynamic {
                    b.vx += (self.gx + b.fx * b.inv_mass) * h;
                    b.vy += (self.gy + b.fy * b.inv_mass) * h;
                    b.omega += b.torque * b.inv_inertia * h;
                    let ld = (1. - b.linear_damping * h).max(0.);
                    let ad = (1. - b.angular_damping * h).max(0.);
                    b.vx *= ld;
                    b.vy *= ld;
                    b.omega *= ad;
                }
                b.fx = 0.;
                b.fy = 0.;
                b.torque = 0.;
            }

            // 2. Swept CCD clamp for high-speed bodies so bullets never tunnel through thin walls.
            for i in 0..self.bodies.len() {
                if self.bodies[i].kind != BodyKind2d::Dynamic
                    || !self.bodies[i].ccd
                    || self.bodies[i].sensor
                {
                    continue;
                }
                let step_dx = self.bodies[i].vx * h;
                let step_dy = self.bodies[i].vy * h;
                let dist = step_dx.hypot(step_dy);
                let min_e = self.bodies[i].shape.min_extent();
                if dist <= min_e * 0.5 {
                    continue;
                }
                let (dir_x, dir_y) = (step_dx / dist, step_dy / dist);
                let (ox, oy, layer, mask) =
                    (self.bodies[i].x, self.bodies[i].y, self.bodies[i].layer, self.bodies[i].mask);
                let mut earliest: Option<(f32, f32, f32, usize)> = None;
                for j in 0..self.bodies.len() {
                    if i == j || self.bodies[j].sensor {
                        continue;
                    }
                    let bj = &self.bodies[j];
                    if (layer & bj.mask) == 0 || (bj.layer & mask) == 0 {
                        continue;
                    }
                    if let Some((t, nx, ny)) = ray_vs_body(ox, oy, dir_x, dir_y, dist + min_e, bj)
                        && earliest.is_none_or(|e| t < e.0)
                    {
                        earliest = Some((t, nx, ny, j));
                    }
                }
                if let Some((t, nx, ny, j)) = earliest {
                    let advance = (t - min_e * 0.5).max(0.);
                    self.bodies[i].x = ox + dir_x * advance;
                    self.bodies[i].y = oy + dir_y * advance;
                    let vn = self.bodies[i].vx * nx + self.bodies[i].vy * ny;
                    if vn < 0. {
                        let e = self.bodies[i].restitution.max(self.bodies[j].restitution);
                        self.bodies[i].vx -= (1. + e) * vn * nx;
                        self.bodies[i].vy -= (1. + e) * vn * ny;
                    }
                    reported.insert(
                        (i.min(j), i.max(j)),
                        ContactReport2d {
                            a: self.bodies[i].id.clone(),
                            b: self.bodies[j].id.clone(),
                            nx: -nx,
                            ny: -ny,
                            depth: 0.01,
                            sensor: false,
                        },
                    );
                    continue;
                }
                self.bodies[i].x += step_dx;
                self.bodies[i].y += step_dy;
                self.bodies[i].angle += self.bodies[i].omega * h;
            }

            // 3. Integrate remaining positions.
            for b in &mut self.bodies {
                if b.kind == BodyKind2d::Dynamic && b.ccd && !b.sensor {
                    let dist = (b.vx * h).hypot(b.vy * h);
                    if dist > b.shape.min_extent() * 0.5 {
                        continue;
                    }
                }
                if b.kind != BodyKind2d::Static {
                    b.x += b.vx * h;
                    b.y += b.vy * h;
                    b.angle += b.omega * h;
                }
            }

            // 4. Spatial-hash broadphase + narrowphase collision detection.
            let cell_size = 64.0_f32;
            let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
            for (i, b) in self.bodies.iter().enumerate() {
                let (x0, y0, x1, y1) = b.aabb();
                let gx0 = (x0 / cell_size).floor() as i32;
                let gy0 = (y0 / cell_size).floor() as i32;
                let gx1 = (x1 / cell_size).floor() as i32;
                let gy1 = (y1 / cell_size).floor() as i32;
                if (gx1 - gx0 + 1) * (gy1 - gy0 + 1) > 64 {
                    // Large ground/wall body: place in sentinel cell checked against all bodies.
                    grid.entry((i32::MIN, i32::MIN)).or_default().push(i);
                } else {
                    for gx in gx0..=gx1 {
                        for gy in gy0..=gy1 {
                            grid.entry((gx, gy)).or_default().push(i);
                        }
                    }
                }
            }

            let mut pairs = Vec::new();
            let mut seen_pair = HashMap::<(usize, usize), ()>::new();
            let large = grid.remove(&(i32::MIN, i32::MIN)).unwrap_or_default();
            for bucket in grid.values() {
                for a_pos in 0..bucket.len() {
                    let i = bucket[a_pos];
                    for &j in &bucket[a_pos + 1..] {
                        let key = (i.min(j), i.max(j));
                        if seen_pair.insert(key, ()).is_none() {
                            pairs.push(key);
                        }
                    }
                }
            }
            for &li in &large {
                for j in 0..self.bodies.len() {
                    if li == j {
                        continue;
                    }
                    let key = (li.min(j), li.max(j));
                    if seen_pair.insert(key, ()).is_none() {
                        pairs.push(key);
                    }
                }
            }

            let mut contacts = Vec::new();
            for (i, j) in pairs {
                let (ba, bb) = (&self.bodies[i], &self.bodies[j]);
                if ba.inv_mass == 0. && bb.inv_mass == 0. {
                    continue;
                }
                if (ba.layer & bb.mask) == 0 || (bb.layer & ba.mask) == 0 {
                    continue;
                }
                let (ax0, ay0, ax1, ay1) = ba.aabb();
                let (bx0, by0, bx1, by1) = bb.aabb();
                if ax1 < bx0 || bx1 < ax0 || ay1 < by0 || by1 < ay0 {
                    continue;
                }
                if let Some((nx, ny, depth, px, py)) = collide_bodies(ba, bb) {
                    let sensor = ba.sensor || bb.sensor;
                    reported.insert(
                        (i, j),
                        ContactReport2d { a: ba.id.clone(), b: bb.id.clone(), nx, ny, depth, sensor },
                    );
                    if !sensor {
                        let wkey = (ba.id.clone(), bb.id.clone());
                        let (jn, jt) = self.warm.get(&wkey).copied().unwrap_or((0., 0.));
                        contacts.push(Contact2d {
                            a_idx: i,
                            b_idx: j,
                            nx,
                            ny,
                            depth,
                            px,
                            py,
                            sensor,
                            jn: jn * 0.8,
                            jt: jt * 0.8,
                        });
                    }
                }
            }

            // 5. Warm-start impulses.
            for c in &contacts {
                let (tx, ty) = (-c.ny, c.nx);
                let px = c.nx * c.jn + tx * c.jt;
                let py = c.ny * c.jn + ty * c.jt;
                let (rax, ray) = (c.px - self.bodies[c.a_idx].x, c.py - self.bodies[c.a_idx].y);
                let (rbx, rby) = (c.px - self.bodies[c.b_idx].x, c.py - self.bodies[c.b_idx].y);
                let a = &mut self.bodies[c.a_idx];
                a.vx -= px * a.inv_mass;
                a.vy -= py * a.inv_mass;
                a.omega -= (rax * py - ray * px) * a.inv_inertia;
                let b = &mut self.bodies[c.b_idx];
                b.vx += px * b.inv_mass;
                b.vy += py * b.inv_mass;
                b.omega += (rbx * py - rby * px) * b.inv_inertia;
            }

            // 6. Sequential Impulse velocity & joint solver.
            for _ in 0..self.iterations {
                for c in &mut contacts {
                    let (a, b) = (&self.bodies[c.a_idx], &self.bodies[c.b_idx]);
                    let (rax, ray) = (c.px - a.x, c.py - a.y);
                    let (rbx, rby) = (c.px - b.x, c.py - b.y);
                    let rvx = (b.vx - b.omega * rby) - (a.vx - a.omega * ray);
                    let rvy = (b.vy + b.omega * rbx) - (a.vy + a.omega * rax);
                    let vn = rvx * c.nx + rvy * c.ny;

                    let ran = rax * c.ny - ray * c.nx;
                    let rbn = rbx * c.ny - rby * c.nx;
                    let inv_k =
                        a.inv_mass + b.inv_mass + ran * ran * a.inv_inertia + rbn * rbn * b.inv_inertia;
                    if inv_k <= 1e-8 {
                        continue;
                    }
                    let e = if vn < -40. { a.restitution.max(b.restitution) } else { 0. };
                    let slop = 0.05;
                    let bias = 0.2 * (c.depth - slop).max(0.) / h;
                    let mut djn = (-(1. + e) * vn + bias) / inv_k;
                    let old_jn = c.jn;
                    c.jn = (old_jn + djn).max(0.);
                    djn = c.jn - old_jn;

                    let ix = c.nx * djn;
                    let iy = c.ny * djn;
                    {
                        let a = &mut self.bodies[c.a_idx];
                        a.vx -= ix * a.inv_mass;
                        a.vy -= iy * a.inv_mass;
                        a.omega -= ran * djn * a.inv_inertia;
                    }
                    {
                        let b = &mut self.bodies[c.b_idx];
                        b.vx += ix * b.inv_mass;
                        b.vy += iy * b.inv_mass;
                        b.omega += rbn * djn * b.inv_inertia;
                    }

                    // Friction tangent impulse.
                    let (a, b) = (&self.bodies[c.a_idx], &self.bodies[c.b_idx]);
                    let rvx = (b.vx - b.omega * rby) - (a.vx - a.omega * ray);
                    let rvy = (b.vy + b.omega * rbx) - (a.vy + a.omega * rax);
                    let (tx, ty) = (-c.ny, c.nx);
                    let vt = rvx * tx + rvy * ty;
                    let rat = rax * ty - ray * tx;
                    let rbt = rbx * ty - rby * tx;
                    let inv_kt =
                        a.inv_mass + b.inv_mass + rat * rat * a.inv_inertia + rbt * rbt * b.inv_inertia;
                    if inv_kt > 1e-8 {
                        let mu = (a.friction * b.friction).sqrt();
                        let mut djt = -vt / inv_kt;
                        let max_f = c.jn * mu;
                        let old_jt = c.jt;
                        c.jt = (old_jt + djt).clamp(-max_f, max_f);
                        djt = c.jt - old_jt;
                        let fx = tx * djt;
                        let fy = ty * djt;
                        {
                            let a = &mut self.bodies[c.a_idx];
                            a.vx -= fx * a.inv_mass;
                            a.vy -= fy * a.inv_mass;
                            a.omega -= rat * djt * a.inv_inertia;
                        }
                        {
                            let b = &mut self.bodies[c.b_idx];
                            b.vx += fx * b.inv_mass;
                            b.vy += fy * b.inv_mass;
                            b.omega += rbt * djt * b.inv_inertia;
                        }
                    }
                }

                // Solve joints.
                let joint_list: Vec<Joint2d> = self.joints.values().cloned().collect();
                for joint in joint_list {
                    match joint {
                        Joint2d::Distance { a, b, length, stiffness, damping } => {
                            let (Some(&ia), Some(&ib)) = (self.index.get(&a), self.index.get(&b)) else {
                                continue;
                            };
                            let inv_sum = self.bodies[ia].inv_mass + self.bodies[ib].inv_mass;
                            if inv_sum <= 1e-8 {
                                continue;
                            }
                            let dx = self.bodies[ib].x - self.bodies[ia].x;
                            let dy = self.bodies[ib].y - self.bodies[ia].y;
                            let d = dx.hypot(dy).max(1e-6);
                            let (nx, ny) = (dx / d, dy / d);
                            let err = d - length;
                            let rv = (self.bodies[ib].vx - self.bodies[ia].vx) * nx
                                + (self.bodies[ib].vy - self.bodies[ia].vy) * ny;
                            let imp = -(rv * (1. - damping) + stiffness * err / h) / inv_sum;
                            let im_a = self.bodies[ia].inv_mass;
                            let im_b = self.bodies[ib].inv_mass;
                            self.bodies[ia].vx -= nx * imp * im_a;
                            self.bodies[ia].vy -= ny * imp * im_a;
                            self.bodies[ib].vx += nx * imp * im_b;
                            self.bodies[ib].vy += ny * imp * im_b;
                        }
                        Joint2d::Revolute { a, b, local_a, local_b } => {
                            let (Some(&ia), Some(&ib)) = (self.index.get(&a), self.index.get(&b)) else {
                                continue;
                            };
                            let (rax, ray) = rot2(self.bodies[ia].angle, local_a[0], local_a[1]);
                            let (rbx, rby) = rot2(self.bodies[ib].angle, local_b[0], local_b[1]);
                            let pax = self.bodies[ia].x + rax;
                            let pay = self.bodies[ia].y + ray;
                            let pbx = self.bodies[ib].x + rbx;
                            let pby = self.bodies[ib].y + rby;
                            let inv_sum = self.bodies[ia].inv_mass + self.bodies[ib].inv_mass;
                            if inv_sum <= 1e-8 {
                                continue;
                            }
                            let cx = (pbx - pax) * 0.4 / h;
                            let cy = (pby - pay) * 0.4 / h;
                            let rvx = (self.bodies[ib].vx - self.bodies[ia].vx) + cx;
                            let rvy = (self.bodies[ib].vy - self.bodies[ia].vy) + cy;
                            let ix = -rvx / inv_sum;
                            let iy = -rvy / inv_sum;
                            let im_a = self.bodies[ia].inv_mass;
                            let im_b = self.bodies[ib].inv_mass;
                            self.bodies[ia].vx -= ix * im_a;
                            self.bodies[ia].vy -= iy * im_a;
                            self.bodies[ib].vx += ix * im_b;
                            self.bodies[ib].vy += iy * im_b;
                        }
                    }
                }
            }

            // 7. Positional projection + save warm-start cache.
            self.warm.clear();
            for c in &contacts {
                let key = (self.bodies[c.a_idx].id.clone(), self.bodies[c.b_idx].id.clone());
                self.warm.insert(key, (c.jn, c.jt));
                let inv_sum = self.bodies[c.a_idx].inv_mass + self.bodies[c.b_idx].inv_mass;
                if inv_sum <= 1e-8 {
                    continue;
                }
                let corr = (c.depth - 0.02).max(0.) * 0.6 / inv_sum;
                let ma = self.bodies[c.a_idx].inv_mass;
                let mb = self.bodies[c.b_idx].inv_mass;
                self.bodies[c.a_idx].x -= c.nx * corr * ma;
                self.bodies[c.a_idx].y -= c.ny * corr * ma;
                self.bodies[c.b_idx].x += c.nx * corr * mb;
                self.bodies[c.b_idx].y += c.ny * corr * mb;
            }
        }
        self.contacts = reported.into_values().collect();
    }

    pub fn raycast(&self, ox: f32, oy: f32, dx: f32, dy: f32, max_dist: f32, mask: u32) -> Option<Value> {
        let len = dx.hypot(dy);
        if len < 1e-6 || max_dist <= 0. {
            return None;
        }
        let (ux, uy) = (dx / len, dy / len);
        let mut best: Option<(f32, f32, f32, &Body2d)> = None;
        for b in &self.bodies {
            if (b.layer & mask) == 0 {
                continue;
            }
            if let Some((t, nx, ny)) = ray_vs_body(ox, oy, ux, uy, max_dist, b)
                && best.is_none_or(|p| t < p.0)
            {
                best = Some((t, nx, ny, b));
            }
        }
        best.map(|(t, nx, ny, b)| {
            json!({
                "id": b.id, "tag": b.tag, "t": t,
                "x": ox + ux * t, "y": oy + uy * t,
                "nx": nx, "ny": ny
            })
        })
    }

    pub fn overlap_circle(&self, x: f32, y: f32, r: f32, mask: u32) -> Vec<String> {
        let probe = Body2d {
            id: String::new(),
            kind: BodyKind2d::Kinematic,
            shape: Shape2d::Circle { r: r.max(0.1) },
            x,
            y,
            angle: 0.,
            vx: 0.,
            vy: 0.,
            omega: 0.,
            fx: 0.,
            fy: 0.,
            torque: 0.,
            inv_mass: 0.,
            inv_inertia: 0.,
            restitution: 0.,
            friction: 0.,
            linear_damping: 0.,
            angular_damping: 0.,
            fixed_rotation: true,
            ccd: false,
            sensor: true,
            layer: 0xFFFF_FFFF,
            mask,
            tag: String::new(),
        };
        self.bodies
            .iter()
            .filter(|b| (b.layer & mask) != 0 && collide_bodies(&probe, b).is_some())
            .map(|b| b.id.clone())
            .collect()
    }

    pub fn move_and_slide(&mut self, id: &str, vx: f32, vy: f32, dt: f32) -> Value {
        let Some(&idx) = self.index.get(id) else {
            return Value::Null;
        };
        let dt = dt.clamp(1e-4, 0.05);
        self.bodies[idx].vx = vx;
        self.bodies[idx].vy = vy;
        self.bodies[idx].x += vx * dt;
        self.bodies[idx].y += vy * dt;
        let mut on_floor = false;
        let mut on_wall = false;
        let mut hits = Vec::new();
        for _ in 0..3 {
            let mut moved = false;
            for j in 0..self.bodies.len() {
                if j == idx || self.bodies[j].sensor {
                    continue;
                }
                let (ba, bb) = (&self.bodies[idx], &self.bodies[j]);
                if (ba.layer & bb.mask) == 0 || (bb.layer & ba.mask) == 0 {
                    continue;
                }
                if let Some((nx, ny, depth, _, _)) = collide_bodies(ba, bb) {
                    self.bodies[idx].x -= nx * depth;
                    self.bodies[idx].y -= ny * depth;
                    let vn = self.bodies[idx].vx * nx + self.bodies[idx].vy * ny;
                    if vn > 0. {
                        self.bodies[idx].vx -= vn * nx;
                        self.bodies[idx].vy -= vn * ny;
                    }
                    if ny > 0.55 {
                        on_floor = true;
                    } else if nx.abs() > 0.55 {
                        on_wall = true;
                    }
                    hits.push(self.bodies[j].id.clone());
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        let b = &self.bodies[idx];
        json!({
            "x": b.x, "y": b.y, "vx": b.vx, "vy": b.vy,
            "onFloor": on_floor, "onWall": on_wall, "hits": hits
        })
    }

    pub fn dispatch(&mut self, op: &str, args: &Value) -> Value {
        match op {
            "world" | "reset" => {
                self.reset(args);
                json!(true)
            }
            "body" => json!(self.add_body(args)),
            "remove" => json!(self.remove_body(args.get("id").and_then(Value::as_str).unwrap_or(""))),
            "joint" => json!(self.add_joint(args)),
            "step" => {
                self.step(num(args, "dt", 1. / 60.));
                json!(true)
            }
            "get" => {
                let id = args.get("id").and_then(Value::as_str).unwrap_or("");
                self.index.get(id).map(|&i| self.bodies[i].to_json()).unwrap_or(Value::Null)
            }
            "list" => Value::Array(self.bodies.iter().map(Body2d::to_json).collect()),
            "setPos" => {
                if let Some(&i) = args.get("id").and_then(Value::as_str).and_then(|s| self.index.get(s)) {
                    let b = &mut self.bodies[i];
                    b.x = num(args, "x", b.x);
                    b.y = num(args, "y", b.y);
                    if args.get("angle").is_some() {
                        b.angle = num(args, "angle", b.angle);
                    }
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "setVel" => {
                if let Some(&i) = args.get("id").and_then(Value::as_str).and_then(|s| self.index.get(s)) {
                    let b = &mut self.bodies[i];
                    b.vx = num(args, "vx", b.vx);
                    b.vy = num(args, "vy", b.vy);
                    if args.get("omega").is_some() {
                        b.omega = num(args, "omega", b.omega);
                    }
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "applyImpulse" => {
                if let Some(&i) = args.get("id").and_then(Value::as_str).and_then(|s| self.index.get(s)) {
                    let b = &mut self.bodies[i];
                    b.vx += num(args, "ix", 0.) * b.inv_mass;
                    b.vy += num(args, "iy", 0.) * b.inv_mass;
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "applyForce" => {
                if let Some(&i) = args.get("id").and_then(Value::as_str).and_then(|s| self.index.get(s)) {
                    let b = &mut self.bodies[i];
                    b.fx += num(args, "fx", 0.);
                    b.fy += num(args, "fy", 0.);
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "raycast" => self
                .raycast(
                    num(args, "x", 0.),
                    num(args, "y", 0.),
                    num(args, "dx", 1.),
                    num(args, "dy", 0.),
                    num(args, "maxDist", 1000.),
                    args.get("mask").and_then(Value::as_u64).unwrap_or(0xFFFF_FFFF) as u32,
                )
                .unwrap_or(Value::Null),
            "overlapCircle" => json!(self.overlap_circle(
                num(args, "x", 0.),
                num(args, "y", 0.),
                num(args, "r", 16.),
                args.get("mask").and_then(Value::as_u64).unwrap_or(0xFFFF_FFFF) as u32,
            )),
            "moveAndSlide" => self.move_and_slide(
                args.get("id").and_then(Value::as_str).unwrap_or(""),
                num(args, "vx", 0.),
                num(args, "vy", 0.),
                num(args, "dt", 1. / 60.),
            ),
            "contacts" => {
                let filter = args.get("id").and_then(Value::as_str);
                Value::Array(
                    self.contacts
                        .iter()
                        .filter(|c| filter.is_none_or(|f| c.a == f || c.b == f))
                        .map(|c| {
                            json!({
                                "a": c.a, "b": c.b, "nx": c.nx, "ny": c.ny,
                                "depth": c.depth, "sensor": c.sensor
                            })
                        })
                        .collect(),
                )
            }
            "clear" => {
                self.bodies.clear();
                self.index.clear();
                self.joints.clear();
                self.warm.clear();
                self.contacts.clear();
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
    fn ten_box_stack_remains_stable_for_three_seconds() {
        let mut w = World2d::default();
        w.reset(&json!({"gx": 0, "gy": 600, "iterations": 12, "substeps": 4}));
        w.add_body(&json!({"id": "floor", "kind": "static", "shape": "box", "x": 640, "y": 680, "w": 1000, "h": 40}));
        for i in 0..10 {
            w.add_body(&json!({
                "id": format!("box{i}"), "kind": "dynamic", "shape": "box",
                "x": 640.0, "y": 640.0 - i as f32 * 32.0, "w": 32, "h": 32,
                "friction": 0.7, "restitution": 0.0, "fixedRotation": true
            }));
        }
        for _ in 0..180 {
            w.step(1. / 60.);
        }
        let top = &w.bodies[*w.index.get("box9").unwrap()];
        let bottom = &w.bodies[*w.index.get("box0").unwrap()];
        assert!((bottom.y - 644.0).abs() < 4.0, "bottom sank or bounced: y={}", bottom.y);
        assert!(top.y > 320.0 && top.y < 380.0, "stack collapsed: top.y={}", top.y);
        assert!(top.vy.abs() < 15.0, "top still oscillating wildly: vy={}", top.vy);
    }

    #[test]
    fn ccd_bullet_stops_at_thin_wall_without_tunneling() {
        let mut w = World2d::default();
        w.reset(&json!({"gx": 0, "gy": 0, "substeps": 2}));
        w.add_body(
            &json!({"id": "wall", "kind": "static", "shape": "box", "x": 200, "y": 100, "w": 4, "h": 200}),
        );
        w.add_body(&json!({
            "id": "bullet", "kind": "dynamic", "shape": "circle",
            "x": 50, "y": 100, "r": 4, "vx": 3600, "vy": 0, "ccd": true, "restitution": 0.5
        }));
        for _ in 0..10 {
            w.step(1. / 60.);
        }
        let b = &w.bodies[*w.index.get("bullet").unwrap()];
        assert!(b.x < 200.0, "bullet tunneled through thin wall! x={}", b.x);
        assert!(b.vx < 0.0, "bullet did not bounce back! vx={}", b.vx);
    }

    #[test]
    fn sensors_layers_masks_raycast_and_distance_joint_work() {
        let mut w = World2d::default();
        w.reset(&json!({"gx": 0, "gy": 0}));
        w.add_body(&json!({"id": "a", "kind": "dynamic", "shape": "circle", "x": 0, "y": 0, "r": 10, "layer": 1, "mask": 1}));
        w.add_body(&json!({"id": "ghost", "kind": "static", "shape": "box", "x": 10, "y": 0, "w": 20, "h": 20, "layer": 2, "mask": 2}));
        w.add_body(&json!({"id": "zone", "kind": "static", "shape": "circle", "x": 8, "y": 0, "r": 10, "sensor": true, "layer": 1, "mask": 1}));
        w.step(1. / 60.);
        assert!(w.contacts.iter().any(|c| (c.a == "zone" || c.b == "zone") && c.sensor));
        assert!(!w.contacts.iter().any(|c| c.a == "ghost" || c.b == "ghost"));

        let hit = w.raycast(-40., 0., 1., 0., 100., 2).expect("layer 2 hit");
        assert_eq!(hit["id"], "ghost");

        w.add_body(&json!({"id": "p0", "kind": "static", "shape": "circle", "x": 100, "y": 0, "r": 5}));
        w.add_body(&json!({"id": "p1", "kind": "dynamic", "shape": "circle", "x": 200, "y": 0, "r": 5}));
        w.add_joint(&json!({"kind": "distance", "a": "p0", "b": "p1", "length": 50}));
        for _ in 0..40 {
            w.step(1. / 60.);
        }
        let p1 = &w.bodies[*w.index.get("p1").unwrap()];
        assert!((p1.x - 150.).abs() < 8.0, "joint did not pull toward rest length: x={}", p1.x);
    }
}
