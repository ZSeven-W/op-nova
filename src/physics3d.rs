//! Deterministic 3D rigid-body physics engine with sphere/box/capsule/plane/heightfield
//! and BVH-accelerated trimesh collision, CCD anti-tunneling, distance joints, raycast/sweepSphere,
//! and a full 3D character controller (moveAndSlide with maxSlopeDeg + stair stepHeight).
use jian_ui::scene3d::{Quat, Vec3};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

pub const MAX_BODIES_3D: usize = 2048;
pub const MAX_TRIMESH_TRIS: usize = 65_536;

#[derive(Clone, Copy, Debug)]
struct Tri3d {
    a: Vec3,
    b: Vec3,
    c: Vec3,
    normal: Vec3,
    min: Vec3,
    max: Vec3,
    centroid: Vec3,
}

#[derive(Clone, Copy, Debug)]
struct BvhNode3d {
    min: Vec3,
    max: Vec3,
    /// When `count > 0`, leaf starting at `left` in `tris`. When `count == 0`, internal node with children `left` and `left + 1`.
    left: u32,
    count: u32,
}

#[derive(Clone, Debug)]
pub struct TrimeshData {
    tris: Vec<Tri3d>,
    nodes: Vec<BvhNode3d>,
    min: Vec3,
    max: Vec3,
    radius: f32,
}

impl TrimeshData {
    pub fn build(verts: &[Vec3], indices: &[u32]) -> Option<Self> {
        let tri_count = (indices.len() / 3).min(MAX_TRIMESH_TRIS);
        let mut tris = Vec::with_capacity(tri_count);
        for chunk in indices.chunks_exact(3).take(MAX_TRIMESH_TRIS) {
            let (Some(&a), Some(&b), Some(&c)) =
                (verts.get(chunk[0] as usize), verts.get(chunk[1] as usize), verts.get(chunk[2] as usize))
            else {
                continue;
            };
            let n = (b - a).cross(c - a);
            let len_sq = n.length_squared();
            if len_sq < 1e-10 {
                continue;
            }
            let min = a.min(b).min(c);
            let max = a.max(b).max(c);
            tris.push(Tri3d {
                a,
                b,
                c,
                normal: n / len_sq.sqrt(),
                min,
                max,
                centroid: (a + b + c) * (1.0 / 3.0),
            });
        }
        if tris.is_empty() {
            return None;
        }
        let len = tris.len();
        let mut nodes = Vec::with_capacity(len * 2);
        let root_idx = build_bvh_node(&mut tris, 0, len, &mut nodes);
        let (min, max) = (nodes[root_idx].min, nodes[root_idx].max);
        let radius = min.length().max(max.length());
        Some(Self { tris, nodes, min, max, radius })
    }

    fn query_aabb(&self, qmin: Vec3, qmax: Vec3, out: &mut Vec<usize>) {
        if self.nodes.is_empty() {
            return;
        }
        let mut stack = [0usize; 64];
        let mut sp = 1usize;
        stack[0] = 0;
        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp]];
            if qmax.x < node.min.x
                || qmin.x > node.max.x
                || qmax.y < node.min.y
                || qmin.y > node.max.y
                || qmax.z < node.min.z
                || qmin.z > node.max.z
            {
                continue;
            }
            if node.count > 0 {
                let start = node.left as usize;
                let end = start + node.count as usize;
                for i in start..end {
                    out.push(i);
                }
            } else if sp + 2 <= stack.len() {
                stack[sp] = node.left as usize;
                stack[sp + 1] = node.left as usize + 1;
                sp += 2;
            }
        }
    }

    fn raycast_local(&self, orig: Vec3, dir: Vec3, max_t: f32, inflate: f32) -> Option<(f32, Vec3)> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv = Vec3::new(
            if dir.x.abs() > 1e-8 { 1. / dir.x } else { 1e30 },
            if dir.y.abs() > 1e-8 { 1. / dir.y } else { 1e30 },
            if dir.z.abs() > 1e-8 { 1. / dir.z } else { 1e30 },
        );
        let pad = Vec3::splat(inflate);
        let mut best_t = max_t;
        let mut best_n = Vec3::Y;
        let mut hit = false;
        let mut stack = [0usize; 64];
        let mut sp = 1usize;
        stack[0] = 0;
        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp]];
            let bmin = node.min - pad;
            let bmax = node.max + pad;
            let t1 = (bmin - orig) * inv;
            let t2 = (bmax - orig) * inv;
            let tmin = t1.min(t2).max_element().max(0.0);
            let tmax = t1.max(t2).min_element().min(best_t);
            if tmin > tmax {
                continue;
            }
            if node.count > 0 {
                let start = node.left as usize;
                let end = start + node.count as usize;
                for tri in &self.tris[start..end] {
                    if inflate <= 1e-4 {
                        if let Some((t, n)) = ray_triangle_mt(orig, dir, best_t, tri) {
                            best_t = t;
                            best_n = n;
                            hit = true;
                        }
                    } else if let Some((t, n)) = sweep_sphere_triangle(orig, dir, best_t, inflate, tri) {
                        best_t = t;
                        best_n = n;
                        hit = true;
                    }
                }
            } else if sp + 2 <= stack.len() {
                stack[sp] = node.left as usize;
                stack[sp + 1] = node.left as usize + 1;
                sp += 2;
            }
        }
        hit.then_some((best_t, best_n))
    }
}

fn build_bvh_node(tris: &mut [Tri3d], start: usize, end: usize, nodes: &mut Vec<BvhNode3d>) -> usize {
    let idx = nodes.len();
    nodes.push(BvhNode3d { min: Vec3::ZERO, max: Vec3::ZERO, left: 0, count: 0 });
    fill_bvh_slot(tris, start, end, idx, nodes);
    idx
}

fn fill_bvh_slot(tris: &mut [Tri3d], start: usize, end: usize, slot: usize, nodes: &mut Vec<BvhNode3d>) {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    let mut cmin = Vec3::splat(f32::INFINITY);
    let mut cmax = Vec3::splat(f32::NEG_INFINITY);
    for t in &tris[start..end] {
        min = min.min(t.min);
        max = max.max(t.max);
        cmin = cmin.min(t.centroid);
        cmax = cmax.max(t.centroid);
    }
    let count = end - start;
    if count <= 4 {
        nodes[slot] = BvhNode3d { min, max, left: start as u32, count: count as u32 };
        return;
    }
    let ext = cmax - cmin;
    let axis = if ext.x >= ext.y && ext.x >= ext.z {
        0
    } else if ext.y >= ext.z {
        1
    } else {
        2
    };
    let mid = start + count / 2;
    tris[start..end]
        .select_nth_unstable_by(mid - start, |a, b| a.centroid[axis].total_cmp(&b.centroid[axis]));
    let first_child = nodes.len();
    nodes.push(BvhNode3d { min, max, left: 0, count: 0 });
    nodes.push(BvhNode3d { min, max, left: 0, count: 0 });
    nodes[slot] = BvhNode3d { min, max, left: first_child as u32, count: 0 };
    fill_bvh_slot(tris, start, mid, first_child, nodes);
    fill_bvh_slot(tris, mid, end, first_child + 1, nodes);
}

/// Christer Ericson's exact closest point on triangle ABC to point P.
fn closest_point_on_tri(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0. && d2 <= 0. {
        return a;
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0. && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0. && d1 >= 0. && d3 <= 0. {
        let v = d1 / (d1 - d3);
        return a + ab * v;
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0. && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0. && d2 >= 0. && d6 <= 0. {
        let w = d2 / (d2 - d6);
        return a + ac * w;
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0. && (d4 - d3) >= 0. && (d5 - d6) >= 0. {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return b + (c - b) * w;
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    a + ab * v + ac * w
}

fn ray_triangle_mt(orig: Vec3, dir: Vec3, max_t: f32, tri: &Tri3d) -> Option<(f32, Vec3)> {
    let e1 = tri.b - tri.a;
    let e2 = tri.c - tri.a;
    let pvec = dir.cross(e2);
    let det = e1.dot(pvec);
    if det.abs() < 1e-7 {
        return None;
    }
    let inv_det = 1.0 / det;
    let tvec = orig - tri.a;
    let u = tvec.dot(pvec) * inv_det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let qvec = tvec.cross(e1);
    let v = dir.dot(qvec) * inv_det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(qvec) * inv_det;
    if t >= 0.0 && t <= max_t { Some((t, if det > 0.0 { tri.normal } else { -tri.normal })) } else { None }
}

fn sweep_sphere_triangle(orig: Vec3, dir: Vec3, max_t: f32, r: f32, tri: &Tri3d) -> Option<(f32, Vec3)> {
    let n = if dir.dot(tri.normal) <= 0. { tri.normal } else { -tri.normal };
    let denom = dir.dot(n);
    let dist0 = (orig - tri.a).dot(n);
    if dist0.abs() <= r {
        let cp = closest_point_on_tri(orig, tri.a, tri.b, tri.c);
        let d = orig - cp;
        if d.length_squared() <= r * r {
            let nl = d.length();
            return Some((0., if nl > 1e-6 { d / nl } else { n }));
        }
    }
    if denom.abs() > 1e-7 {
        let t = (r - dist0) / denom;
        if t >= 0. && t <= max_t {
            let p = orig + dir * t;
            let cp = closest_point_on_tri(p, tri.a, tri.b, tri.c);
            let d = p - cp;
            if d.length_squared() <= (r + 1e-3).powi(2) {
                let nl = d.length();
                return Some((t, if nl > 1e-6 { d / nl } else { n }));
            }
        }
    }
    None
}

fn collide_sphere_trimesh(
    center: Vec3,
    r: f32,
    bpos: Vec3,
    brot: Quat,
    mesh: &TrimeshData,
) -> Option<(Vec3, f32)> {
    let inv_rot = brot.inverse();
    let lc = inv_rot * (center - bpos);
    let pad = Vec3::splat(r);
    if lc.x + r < mesh.min.x
        || lc.x - r > mesh.max.x
        || lc.y + r < mesh.min.y
        || lc.y - r > mesh.max.y
        || lc.z + r < mesh.min.z
        || lc.z - r > mesh.max.z
    {
        return None;
    }
    let mut cands = Vec::with_capacity(16);
    mesh.query_aabb(lc - pad, lc + pad, &mut cands);
    let mut best: Option<(Vec3, f32)> = None;
    for ti in cands {
        let tri = &mesh.tris[ti];
        let cp = closest_point_on_tri(lc, tri.a, tri.b, tri.c);
        let delta = lc - cp;
        let dsq = delta.length_squared();
        if dsq >= r * r {
            continue;
        }
        let d = dsq.sqrt();
        let depth = r - d;
        // Normal from sphere A toward trimesh B is `-delta / d` (or `-tri.normal` when centered on face).
        let ln = if d > 1e-6 { -delta / d } else { -tri.normal };
        if best.is_none_or(|prev| depth > prev.1) {
            best = Some(((brot * ln).normalize_or_zero(), depth));
        }
    }
    best
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyKind3d {
    Dynamic,
    Static,
    Kinematic,
}

impl BodyKind3d {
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
pub enum Shape3d {
    Sphere { r: f32 },
    Box { hx: f32, hy: f32, hz: f32 },
    Capsule { r: f32, hh: f32 },
    Plane { normal: Vec3, d: f32 },
    Heightfield { cols: usize, rows: usize, cell: f32, heights: Vec<f32> },
    Trimesh(Arc<TrimeshData>),
}

impl Shape3d {
    fn bounding_radius(&self) -> f32 {
        match self {
            Self::Sphere { r } => *r,
            Self::Box { hx, hy, hz } => Vec3::new(*hx, *hy, *hz).length(),
            Self::Capsule { r, hh } => r + hh,
            Self::Trimesh(m) => m.radius,
            Self::Plane { .. } | Self::Heightfield { .. } => 1e6,
        }
    }
    fn min_extent(&self) -> f32 {
        match self {
            Self::Sphere { r } => *r,
            Self::Box { hx, hy, hz } => hx.min(*hy).min(*hz),
            Self::Capsule { r, .. } => *r,
            Self::Plane { .. } | Self::Heightfield { .. } | Self::Trimesh(_) => 0.1,
        }
    }
    fn half_height(&self) -> f32 {
        match self {
            Self::Sphere { r } => *r,
            Self::Box { hy, .. } => *hy,
            Self::Capsule { r, hh } => r + hh,
            _ => 0.5,
        }
    }
    fn inv_inertia_local(&self, inv_mass: f32) -> Vec3 {
        if inv_mass <= 0. {
            return Vec3::ZERO;
        }
        let m = 1. / inv_mass;
        match self {
            Self::Sphere { r } => {
                let i = (0.4 * m * r * r).max(1e-4);
                Vec3::splat(1. / i)
            }
            Self::Box { hx, hy, hz } => {
                let (w, h, d) = (hx * 2., hy * 2., hz * 2.);
                let ix = (m * (h * h + d * d) / 12.).max(1e-4);
                let iy = (m * (w * w + d * d) / 12.).max(1e-4);
                let iz = (m * (w * w + h * h) / 12.).max(1e-4);
                Vec3::new(1. / ix, 1. / iy, 1. / iz)
            }
            Self::Capsule { r, hh } => {
                let h_tot = hh * 2. + r * 2.;
                let ix = (m * (r * r * 0.25 + h_tot * h_tot / 12.)).max(1e-4);
                let iy = (m * r * r * 0.5).max(1e-4);
                Vec3::new(1. / ix, 1. / iy, 1. / ix)
            }
            _ => Vec3::ZERO,
        }
    }
}

#[inline]
fn inv_inertia_world_mul(rot: Quat, inv_i_local: Vec3, v: Vec3) -> Vec3 {
    if inv_i_local == Vec3::ZERO {
        return Vec3::ZERO;
    }
    rot * (inv_i_local * (rot.inverse() * v))
}

#[derive(Clone, Debug)]
pub struct Body3d {
    pub id: String,
    pub kind: BodyKind3d,
    pub shape: Shape3d,
    pub pos: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    pub ang_vel: Vec3,
    pub force: Vec3,
    pub torque: Vec3,
    pub inv_mass: f32,
    pub inv_inertia_local: Vec3,
    pub restitution: f32,
    pub friction: f32,
    pub damping: f32,
    pub ang_damping: f32,
    pub lock_rot: bool,
    pub sleeping: bool,
    pub sleep_timer: f32,
    pub ccd: bool,
    pub sensor: bool,
    pub layer: u32,
    pub mask: u32,
    pub tag: String,
    pub max_slope_deg: f32,
    pub step_height: f32,
    pub on_floor: bool,
    pub floor_normal: Vec3,
}

impl Body3d {
    #[inline]
    pub fn wake(&mut self) {
        self.sleeping = false;
        self.sleep_timer = 0.;
    }

    fn to_json(&self) -> Value {
        let (yaw, pitch, roll) = self.rot.to_euler(jian_ui::scene3d::EulerRot::YXZ);
        json!({
            "id": self.id, "kind": self.kind.as_str(),
            "x": self.pos.x, "y": self.pos.y, "z": self.pos.z,
            "vx": self.vel.x, "vy": self.vel.y, "vz": self.vel.z,
            "ax": self.ang_vel.x, "ay": self.ang_vel.y, "az": self.ang_vel.z,
            "yaw": yaw, "pitch": pitch, "roll": roll,
            "sleeping": self.sleeping,
            "onFloor": self.on_floor,
            "floorNormal": [self.floor_normal.x, self.floor_normal.y, self.floor_normal.z],
            "sensor": self.sensor, "layer": self.layer, "mask": self.mask, "tag": self.tag
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JointKind3d {
    Distance,
    Ball,
    Hinge,
    Spring,
}

#[derive(Clone, Debug)]
struct Joint3d {
    kind: JointKind3d,
    a: String,
    b: String,
    anchor_a: Vec3,
    anchor_b: Vec3,
    axis: Vec3,
    length: f32,
    stiffness: f32,
    damping: f32,
    motor: f32,
}

#[derive(Clone, Debug)]
pub struct ContactReport3d {
    pub a: String,
    pub b: String,
    pub normal: Vec3,
    pub depth: f32,
    pub sensor: bool,
}

pub struct World3d {
    pub gravity: Vec3,
    pub iterations: usize,
    pub substeps: usize,
    pub allow_sleep: bool,
    pub bodies: Vec<Body3d>,
    index: HashMap<String, usize>,
    joints: BTreeMap<String, Joint3d>,
    pub contacts: Vec<ContactReport3d>,
    next_id: u64,
}

impl Default for World3d {
    fn default() -> Self {
        Self {
            gravity: Vec3::new(0., -18., 0.),
            iterations: 6,
            substeps: 3,
            allow_sleep: true,
            bodies: Vec::new(),
            index: HashMap::new(),
            joints: BTreeMap::new(),
            contacts: Vec::new(),
            next_id: 1,
        }
    }
}

fn num(v: &Value, k: &str, def: f32) -> f32 {
    v.get(k).and_then(Value::as_f64).map(|x| x as f32).filter(|x| x.is_finite()).unwrap_or(def)
}

fn sample_heightfield(
    pos: Vec3,
    cols: usize,
    rows: usize,
    cell: f32,
    heights: &[f32],
    p: Vec3,
) -> Option<(f32, Vec3)> {
    let fx = (p.x - pos.x) / cell + (cols - 1) as f32 * 0.5;
    let fz = (p.z - pos.z) / cell + (rows - 1) as f32 * 0.5;
    if fx < 0. || fz < 0. || fx >= (cols - 1) as f32 || fz >= (rows - 1) as f32 {
        return None;
    }
    let ix = fx.floor() as usize;
    let iz = fz.floor() as usize;
    let tx = fx - ix as f32;
    let tz = fz - iz as f32;
    let h00 = heights[iz * cols + ix];
    let h10 = heights[iz * cols + ix + 1];
    let h01 = heights[(iz + 1) * cols + ix];
    let h11 = heights[(iz + 1) * cols + ix + 1];
    let hx0 = h00 * (1. - tx) + h10 * tx;
    let hx1 = h01 * (1. - tx) + h11 * tx;
    let h = pos.y + hx0 * (1. - tz) + hx1 * tz;
    let dhdx = ((h10 - h00) * (1. - tz) + (h11 - h01) * tz) / cell;
    let dhdz = ((h01 - h00) * (1. - tx) + (h11 - h10) * tx) / cell;
    let n = Vec3::new(-dhdx, 1., -dhdz).normalize_or_zero();
    Some((h, n))
}

fn collide_sphere_obb(center: Vec3, r: f32, bpos: Vec3, brot: Quat, half: Vec3) -> Option<(Vec3, f32)> {
    let local = brot.inverse() * (center - bpos);
    let clamped = local.clamp(-half, half);
    let delta = local - clamped;
    let dsq = delta.length_squared();
    if dsq >= r * r {
        return None;
    }
    let (ln, depth) = if dsq > 1e-8 {
        let d = dsq.sqrt();
        (-delta / d, r - d)
    } else {
        let pen = half - local.abs();
        if pen.x <= pen.y && pen.x <= pen.z {
            (Vec3::new(if local.x >= 0. { -1. } else { 1. }, 0., 0.), pen.x + r)
        } else if pen.y <= pen.z {
            (Vec3::new(0., if local.y >= 0. { -1. } else { 1. }, 0.), pen.y + r)
        } else {
            (Vec3::new(0., 0., if local.z >= 0. { -1. } else { 1. }), pen.z + r)
        }
    };
    Some(((brot * ln).normalize_or_zero(), depth))
}

fn box_axes(rot: Quat) -> [Vec3; 3] {
    [rot * Vec3::X, rot * Vec3::Y, rot * Vec3::Z]
}

fn collide_obb_obb(pa: Vec3, ra: Quat, ha: Vec3, pb: Vec3, rb: Quat, hb: Vec3) -> Option<(Vec3, f32)> {
    let ax = box_axes(ra);
    let bx = box_axes(rb);
    let t = pb - pa;
    let mut min_pen = f32::INFINITY;
    let mut best_axis = Vec3::Y;

    let mut test_axis = |axis: Vec3| -> bool {
        let len_sq = axis.length_squared();
        if len_sq < 1e-8 {
            return true;
        }
        let u = axis / len_sq.sqrt();
        let proj_a = ha.x * ax[0].dot(u).abs() + ha.y * ax[1].dot(u).abs() + ha.z * ax[2].dot(u).abs();
        let proj_b = hb.x * bx[0].dot(u).abs() + hb.y * bx[1].dot(u).abs() + hb.z * bx[2].dot(u).abs();
        let dist = t.dot(u).abs();
        let pen = proj_a + proj_b - dist;
        if pen <= 0. {
            return false;
        }
        if pen < min_pen {
            min_pen = pen;
            best_axis = if t.dot(u) >= 0. { u } else { -u };
        }
        true
    };

    for &u in &ax {
        if !test_axis(u) {
            return None;
        }
    }
    for &u in &bx {
        if !test_axis(u) {
            return None;
        }
    }
    for &u in &ax {
        for &v in &bx {
            if !test_axis(u.cross(v)) {
                return None;
            }
        }
    }
    Some((best_axis, min_pen))
}

fn collide_3d(a: &Body3d, b: &Body3d) -> Option<(Vec3, f32)> {
    // Returns normal pointing from A toward B and penetration depth > 0.
    match (&a.shape, &b.shape) {
        (Shape3d::Sphere { r: ra }, Shape3d::Sphere { r: rb }) => {
            let d = b.pos - a.pos;
            let sum = ra + rb;
            let lsq = d.length_squared();
            if lsq >= sum * sum {
                return None;
            }
            let l = lsq.sqrt();
            let n = if l > 1e-6 { d / l } else { Vec3::Y };
            Some((n, sum - l))
        }
        (Shape3d::Sphere { r }, Shape3d::Box { hx, hy, hz }) => {
            collide_sphere_obb(a.pos, *r, b.pos, b.rot, Vec3::new(*hx, *hy, *hz))
        }
        (Shape3d::Box { .. }, Shape3d::Sphere { .. }) => {
            let (n, d) = collide_3d(b, a)?;
            Some((-n, d))
        }
        (Shape3d::Box { hx: ax, hy: ay, hz: az }, Shape3d::Box { hx: bx, hy: by, hz: bz }) => {
            collide_obb_obb(a.pos, a.rot, Vec3::new(*ax, *ay, *az), b.pos, b.rot, Vec3::new(*bx, *by, *bz))
        }
        (Shape3d::Capsule { r, hh }, Shape3d::Box { hx, hy, hz }) => {
            let up = a.rot * Vec3::Y;
            let half = Vec3::new(*hx, *hy, *hz);
            let mut best: Option<(Vec3, f32)> = None;
            for s in [-1.0_f32, 0.0, 1.0] {
                if let Some(hit) = collide_sphere_obb(a.pos + up * (s * *hh), *r, b.pos, b.rot, half)
                    && best.is_none_or(|prev| hit.1 > prev.1)
                {
                    best = Some(hit);
                }
            }
            best
        }
        (Shape3d::Box { .. }, Shape3d::Capsule { .. }) => {
            let (n, d) = collide_3d(b, a)?;
            Some((-n, d))
        }
        (Shape3d::Capsule { r, hh }, Shape3d::Sphere { r: rb }) => {
            let up = a.rot * Vec3::Y;
            let t = (b.pos - a.pos).dot(up).clamp(-*hh, *hh);
            let closest = a.pos + up * t;
            let d = b.pos - closest;
            let sum = r + rb;
            let lsq = d.length_squared();
            if lsq >= sum * sum {
                return None;
            }
            let l = lsq.sqrt();
            Some((if l > 1e-6 { d / l } else { Vec3::Y }, sum - l))
        }
        (Shape3d::Sphere { .. }, Shape3d::Capsule { .. }) => {
            let (n, d) = collide_3d(b, a)?;
            Some((-n, d))
        }
        (Shape3d::Capsule { r: ra, hh: ha }, Shape3d::Capsule { r: rb, hh: hb }) => {
            let ua = a.rot * Vec3::Y;
            let ub = b.rot * Vec3::Y;
            let mut best_sq = f32::INFINITY;
            let mut best_d = Vec3::Y;
            for sa in [-1.0_f32, 0.0, 1.0] {
                let pa = a.pos + ua * (sa * *ha);
                let tb = (pa - b.pos).dot(ub).clamp(-*hb, *hb);
                let pb = b.pos + ub * tb;
                let d = pb - pa;
                if d.length_squared() < best_sq {
                    best_sq = d.length_squared();
                    best_d = d;
                }
            }
            let sum = ra + rb;
            if best_sq >= sum * sum {
                return None;
            }
            let l = best_sq.sqrt();
            Some((if l > 1e-6 { best_d / l } else { Vec3::Y }, sum - l))
        }
        (_, Shape3d::Plane { normal, d }) => {
            let n = normal.normalize_or_zero();
            let extent = match &a.shape {
                Shape3d::Sphere { r } => *r,
                Shape3d::Capsule { r, hh } => r + (a.rot * Vec3::Y).dot(n).abs() * *hh,
                Shape3d::Box { hx, hy, hz } => {
                    let axes = box_axes(a.rot);
                    *hx * axes[0].dot(n).abs() + *hy * axes[1].dot(n).abs() + *hz * axes[2].dot(n).abs()
                }
                _ => return None,
            };
            let dist = a.pos.dot(n) - *d;
            if dist >= extent {
                return None;
            }
            // Normal points from A to B (into plane -> -n).
            Some((-n, extent - dist))
        }
        (Shape3d::Plane { .. }, _) => {
            let (n, d) = collide_3d(b, a)?;
            Some((-n, d))
        }
        (_, Shape3d::Heightfield { cols, rows, cell, heights }) => {
            let (h, n) = sample_heightfield(b.pos, *cols, *rows, *cell, heights, a.pos)?;
            let bottom = a.pos.y - a.shape.half_height();
            if bottom >= h {
                return None;
            }
            Some((-n, (h - bottom) * n.y.max(0.2)))
        }
        (Shape3d::Heightfield { .. }, _) => {
            let (n, d) = collide_3d(b, a)?;
            Some((-n, d))
        }
        (Shape3d::Sphere { r }, Shape3d::Trimesh(mesh)) => {
            collide_sphere_trimesh(a.pos, *r, b.pos, b.rot, mesh)
        }
        (Shape3d::Capsule { r, hh }, Shape3d::Trimesh(mesh)) => {
            let up = a.rot * Vec3::Y;
            let mut best: Option<(Vec3, f32)> = None;
            for s in [-1.0_f32, -0.5, 0.0, 0.5, 1.0] {
                if let Some(hit) = collide_sphere_trimesh(a.pos + up * (s * *hh), *r, b.pos, b.rot, mesh)
                    && best.is_none_or(|prev| hit.1 > prev.1)
                {
                    best = Some(hit);
                }
            }
            best
        }
        (Shape3d::Box { hx, hy, hz }, Shape3d::Trimesh(mesh)) => {
            let r = hx.min(*hy).min(*hz);
            let axes = box_axes(a.rot);
            let mut best =
                collide_sphere_trimesh(a.pos, Vec3::new(*hx, *hy, *hz).length() * 0.62, b.pos, b.rot, mesh);
            for sx in [-1.0_f32, 1.0] {
                for sy in [-1.0_f32, 1.0] {
                    for sz in [-1.0_f32, 1.0] {
                        let corner = a.pos
                            + axes[0] * (sx * (*hx - r * 0.5).max(0.))
                            + axes[1] * (sy * (*hy - r * 0.5).max(0.))
                            + axes[2] * (sz * (*hz - r * 0.5).max(0.));
                        if let Some(hit) = collide_sphere_trimesh(corner, r * 0.55, b.pos, b.rot, mesh)
                            && best.is_none_or(|prev| hit.1 > prev.1)
                        {
                            best = Some(hit);
                        }
                    }
                }
            }
            best
        }
        (Shape3d::Trimesh(_), Shape3d::Trimesh(_)) => None,
        (Shape3d::Trimesh(_), _) => {
            let (n, d) = collide_3d(b, a)?;
            Some((-n, d))
        }
    }
}

fn ray_vs_body_3d(origin: Vec3, dir: Vec3, max_t: f32, inflate: f32, b: &Body3d) -> Option<(f32, Vec3)> {
    match &b.shape {
        Shape3d::Sphere { r } | Shape3d::Capsule { r, .. } => {
            let re = match &b.shape {
                Shape3d::Capsule { r, hh } => r + hh * 0.5 + inflate,
                _ => *r + inflate,
            };
            let f = origin - b.pos;
            let c = f.length_squared() - re * re;
            if c <= 0. {
                return Some((0., f.normalize_or_zero()));
            }
            let bdot = f.dot(dir);
            if bdot >= 0. {
                return None;
            }
            let disc = bdot * bdot - c;
            if disc < 0. {
                return None;
            }
            let t = -bdot - disc.sqrt();
            if t >= 0. && t <= max_t {
                Some((t, ((origin + dir * t) - b.pos).normalize_or_zero()))
            } else {
                None
            }
        }
        Shape3d::Box { hx, hy, hz } => {
            let inv_rot = b.rot.inverse();
            let lo = inv_rot * (origin - b.pos);
            let ld = inv_rot * dir;
            let half = Vec3::new(*hx + inflate, *hy + inflate, *hz + inflate);
            let mut tmin = 0.0_f32;
            let mut tmax = max_t;
            let mut ln = Vec3::Y;
            for axis in 0..3 {
                let (o, d, h) = (lo[axis], ld[axis], half[axis]);
                if d.abs() < 1e-8 {
                    if o < -h || o > h {
                        return None;
                    }
                } else {
                    let inv = 1. / d;
                    let mut t1 = (-h - o) * inv;
                    let mut t2 = (h - o) * inv;
                    let mut s = -1.0_f32;
                    if t1 > t2 {
                        std::mem::swap(&mut t1, &mut t2);
                        s = 1.0;
                    }
                    if t1 > tmin {
                        tmin = t1;
                        ln = Vec3::ZERO;
                        ln[axis] = s;
                    }
                    tmax = tmax.min(t2);
                    if tmin > tmax {
                        return None;
                    }
                }
            }
            Some((tmin, (b.rot * ln).normalize_or_zero()))
        }
        Shape3d::Plane { normal, d } => {
            let n = normal.normalize_or_zero();
            let denom = dir.dot(n);
            if denom.abs() < 1e-7 {
                return None;
            }
            let t = (*d + inflate - origin.dot(n)) / denom;
            if t >= 0. && t <= max_t { Some((t, if denom < 0. { n } else { -n })) } else { None }
        }
        Shape3d::Heightfield { cols, rows, cell, heights } => {
            let steps = 32;
            let dt = max_t / steps as f32;
            for s in 0..=steps {
                let t = s as f32 * dt;
                let p = origin + dir * t;
                if let Some((h, n)) = sample_heightfield(b.pos, *cols, *rows, *cell, heights, p)
                    && p.y <= h + inflate
                {
                    return Some((t, n));
                }
            }
            None
        }
        Shape3d::Trimesh(mesh) => {
            let inv_rot = b.rot.inverse();
            let lo = inv_rot * (origin - b.pos);
            let ld = inv_rot * dir;
            let (t, ln) = mesh.raycast_local(lo, ld, max_t, inflate)?;
            Some((t, (b.rot * ln).normalize_or_zero()))
        }
    }
}

impl World3d {
    pub fn reset(&mut self, cfg: &Value) {
        self.gravity = Vec3::new(num(cfg, "gx", 0.), num(cfg, "gy", -18.), num(cfg, "gz", 0.));
        self.iterations = (num(cfg, "iterations", 6.) as usize).clamp(1, 24);
        self.substeps = (num(cfg, "substeps", 3.) as usize).clamp(1, 12);
        self.allow_sleep = cfg.get("sleep").and_then(Value::as_bool).unwrap_or(true);
        self.bodies.clear();
        self.index.clear();
        self.joints.clear();
        self.contacts.clear();
    }

    pub fn add_body(&mut self, cfg: &Value) -> String {
        let id = cfg
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| {
                let s = format!("b3_{}", self.next_id);
                self.next_id += 1;
                s
            });
        let kind =
            cfg.get("kind").and_then(Value::as_str).map(BodyKind3d::parse).unwrap_or(BodyKind3d::Dynamic);
        let shape_name = cfg.get("shape").and_then(Value::as_str).unwrap_or("box").to_ascii_lowercase();
        let shape = match shape_name.as_str() {
            "sphere" => Shape3d::Sphere { r: num(cfg, "r", num(cfg, "radius", 0.5)).max(0.05) },
            "capsule" => {
                let r = num(cfg, "r", num(cfg, "radius", 0.35)).max(0.05);
                let h = num(cfg, "h", num(cfg, "height", 1.8));
                Shape3d::Capsule { r, hh: (h * 0.5 - r).max(0.05) }
            }
            "plane" => Shape3d::Plane {
                normal: Vec3::new(num(cfg, "nx", 0.), num(cfg, "ny", 1.), num(cfg, "nz", 0.))
                    .normalize_or_zero(),
                d: num(cfg, "d", num(cfg, "y", 0.)),
            },
            "heightfield" => {
                let cols = (num(cfg, "cols", 2.) as usize).clamp(2, 128);
                let rows = (num(cfg, "rows", 2.) as usize).clamp(2, 128);
                let cell = num(cfg, "cell", 1.).max(0.1);
                let mut heights: Vec<f32> = cfg
                    .get("heights")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.) as f32).collect())
                    .unwrap_or_default();
                heights.resize(cols * rows, 0.);
                Shape3d::Heightfield { cols, rows, cell, heights }
            }
            "trimesh" => {
                let verts: Vec<Vec3> = cfg
                    .get("verts")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| {
                                let arr = v.as_array()?;
                                if arr.len() >= 3 {
                                    Some(Vec3::new(
                                        arr[0].as_f64()? as f32,
                                        arr[1].as_f64()? as f32,
                                        arr[2].as_f64()? as f32,
                                    ))
                                } else {
                                    None
                                }
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let indices: Vec<u32> = cfg
                    .get("indices")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(|v| v.as_u64().map(|n| n as u32)).collect())
                    .unwrap_or_else(|| (0..verts.len() as u32).collect());
                if let Some(mesh) = TrimeshData::build(&verts, &indices) {
                    Shape3d::Trimesh(Arc::new(mesh))
                } else {
                    Shape3d::Box { hx: 0.5, hy: 0.5, hz: 0.5 }
                }
            }
            _ => Shape3d::Box {
                hx: (num(cfg, "w", num(cfg, "sx", 1.)) * 0.5).max(0.05),
                hy: (num(cfg, "h", num(cfg, "sy", 1.)) * 0.5).max(0.05),
                hz: (num(cfg, "d", num(cfg, "sz", 1.)) * 0.5).max(0.05),
            },
        };
        let mass = num(cfg, "mass", 1.0).max(0.001);
        let inv_mass = if kind == BodyKind3d::Dynamic { 1. / mass } else { 0. };
        let lock_rot = cfg.get("lockRot").and_then(Value::as_bool).unwrap_or(kind != BodyKind3d::Dynamic);
        let inv_inertia_local = if lock_rot || kind != BodyKind3d::Dynamic {
            Vec3::ZERO
        } else {
            shape.inv_inertia_local(inv_mass)
        };
        let rot = Quat::from_euler(
            jian_ui::scene3d::EulerRot::YXZ,
            num(cfg, "yaw", 0.),
            num(cfg, "pitch", 0.),
            num(cfg, "roll", 0.),
        );
        let body = Body3d {
            id: id.clone(),
            kind,
            shape,
            pos: Vec3::new(num(cfg, "x", 0.), num(cfg, "y", 0.), num(cfg, "z", 0.)),
            rot,
            vel: Vec3::new(num(cfg, "vx", 0.), num(cfg, "vy", 0.), num(cfg, "vz", 0.)),
            ang_vel: Vec3::new(num(cfg, "ax", 0.), num(cfg, "ay", 0.), num(cfg, "az", 0.)),
            force: Vec3::ZERO,
            torque: Vec3::ZERO,
            inv_mass,
            inv_inertia_local,
            restitution: num(cfg, "restitution", 0.1).clamp(0., 1.),
            friction: num(cfg, "friction", 0.5).clamp(0., 2.),
            damping: num(cfg, "damping", 0.02).clamp(0., 10.),
            ang_damping: num(cfg, "angDamping", 0.06).clamp(0., 10.),
            lock_rot,
            sleeping: false,
            sleep_timer: 0.,
            ccd: cfg.get("ccd").and_then(Value::as_bool).unwrap_or(false),
            sensor: cfg.get("sensor").and_then(Value::as_bool).unwrap_or(false),
            layer: cfg.get("layer").and_then(Value::as_u64).unwrap_or(1) as u32,
            mask: cfg.get("mask").and_then(Value::as_u64).unwrap_or(0xFFFF_FFFF) as u32,
            tag: cfg.get("tag").and_then(Value::as_str).unwrap_or("").to_owned(),
            max_slope_deg: num(cfg, "maxSlopeDeg", 45.).clamp(5., 85.),
            step_height: num(cfg, "stepHeight", 0.45).clamp(0., 4.),
            on_floor: false,
            floor_normal: Vec3::Y,
        };
        if let Some(&idx) = self.index.get(&id) {
            self.bodies[idx] = body;
        } else if self.bodies.len() < MAX_BODIES_3D {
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

    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(1e-4, 0.05);
        let h = dt / self.substeps as f32;
        self.contacts.clear();
        let mut reported = HashMap::<(usize, usize), ContactReport3d>::new();

        for _ in 0..self.substeps {
            let mut any_awake = false;
            for b in &mut self.bodies {
                if b.kind == BodyKind3d::Dynamic {
                    if b.sleeping {
                        b.force = Vec3::ZERO;
                        b.torque = Vec3::ZERO;
                        continue;
                    }
                    any_awake = true;
                    b.on_floor = false;
                    b.vel += (self.gravity + b.force * b.inv_mass) * h;
                    b.vel *= (1. - b.damping * h).max(0.);
                    if !b.lock_rot {
                        let ang_acc = inv_inertia_world_mul(b.rot, b.inv_inertia_local, b.torque);
                        b.ang_vel += ang_acc * h;
                        b.ang_vel *= (1. - b.ang_damping * h).max(0.);
                    }
                } else {
                    b.on_floor = false;
                }
                b.force = Vec3::ZERO;
                b.torque = Vec3::ZERO;
            }
            if !any_awake && self.joints.is_empty() {
                continue;
            }

            // Swept CCD for fast 3D projectiles.
            for i in 0..self.bodies.len() {
                if self.bodies[i].kind != BodyKind3d::Dynamic
                    || self.bodies[i].sleeping
                    || !self.bodies[i].ccd
                    || self.bodies[i].sensor
                {
                    continue;
                }
                let step = self.bodies[i].vel * h;
                let dist = step.length();
                let min_e = self.bodies[i].shape.min_extent();
                if dist <= min_e * 0.5 {
                    continue;
                }
                let dir = step / dist;
                let (orig, layer, mask) = (self.bodies[i].pos, self.bodies[i].layer, self.bodies[i].mask);
                let mut earliest: Option<(f32, Vec3, usize)> = None;
                for j in 0..self.bodies.len() {
                    if i == j || self.bodies[j].sensor {
                        continue;
                    }
                    let bj = &self.bodies[j];
                    if (layer & bj.mask) == 0 || (bj.layer & mask) == 0 {
                        continue;
                    }
                    if let Some((t, n)) = ray_vs_body_3d(orig, dir, dist + min_e, min_e * 0.5, bj)
                        && earliest.is_none_or(|e| t < e.0)
                    {
                        earliest = Some((t, n, j));
                    }
                }
                if let Some((t, n, j)) = earliest {
                    self.bodies[i].pos = orig + dir * t.max(0.);
                    self.bodies[j].wake();
                    let vn = self.bodies[i].vel.dot(n);
                    if vn < 0. {
                        let e = self.bodies[i].restitution.max(self.bodies[j].restitution);
                        self.bodies[i].vel -= (1. + e) * vn * n;
                    }
                    reported.insert(
                        (i.min(j), i.max(j)),
                        ContactReport3d {
                            a: self.bodies[i].id.clone(),
                            b: self.bodies[j].id.clone(),
                            normal: -n,
                            depth: 0.01,
                            sensor: false,
                        },
                    );
                } else {
                    self.bodies[i].pos += step;
                }
            }

            for b in &mut self.bodies {
                if b.kind == BodyKind3d::Static || b.sleeping {
                    continue;
                }
                if b.kind == BodyKind3d::Dynamic
                    && b.ccd
                    && !b.sensor
                    && (b.vel * h).length() > b.shape.min_extent() * 0.5
                {
                    continue;
                }
                b.pos += b.vel * h;
                if !b.lock_rot && b.ang_vel.length_squared() > 1e-10 {
                    let wq = Quat::from_xyzw(b.ang_vel.x, b.ang_vel.y, b.ang_vel.z, 0.);
                    let dq = wq * b.rot;
                    let q = Quat::from_xyzw(
                        b.rot.x + 0.5 * h * dq.x,
                        b.rot.y + 0.5 * h * dq.y,
                        b.rot.z + 0.5 * h * dq.z,
                        b.rot.w + 0.5 * h * dq.w,
                    );
                    if q.length_squared() > 1e-10 {
                        b.rot = q.normalize();
                    }
                }
            }

            // Zero-alloc reusable flat spatial hash broadphase (open-addressed buckets + sorted unique pairs).
            const BUCKETS: usize = 4096;
            const BUCKET_MASK: usize = BUCKETS - 1;
            let cell = 2.5_f32;
            let inv_cell = 1.0 / cell;
            let mut heads = [u32::MAX; BUCKETS];
            let mut nodes_next = Vec::with_capacity(self.bodies.len() * 2);
            let mut nodes_body = Vec::with_capacity(self.bodies.len() * 2);
            let mut large = Vec::with_capacity(16);
            let mut touched = Vec::with_capacity(self.bodies.len() * 2);

            let hash_cell = |gx: i32, gy: i32, gz: i32| -> usize {
                ((gx.wrapping_mul(73856093) ^ gy.wrapping_mul(19349663) ^ gz.wrapping_mul(83492791))
                    as usize)
                    & BUCKET_MASK
            };

            for (i, b) in self.bodies.iter().enumerate() {
                let r = b.shape.bounding_radius();
                if r > 18. {
                    large.push(i);
                    continue;
                }
                let x0 = ((b.pos.x - r) * inv_cell).floor() as i32;
                let y0 = ((b.pos.y - r) * inv_cell).floor() as i32;
                let z0 = ((b.pos.z - r) * inv_cell).floor() as i32;
                let x1 = ((b.pos.x + r) * inv_cell).floor() as i32;
                let y1 = ((b.pos.y + r) * inv_cell).floor() as i32;
                let z1 = ((b.pos.z + r) * inv_cell).floor() as i32;
                if (x1 - x0 + 1) * (y1 - y0 + 1) * (z1 - z0 + 1) > 27 {
                    large.push(i);
                } else {
                    for gx in x0..=x1 {
                        for gy in y0..=y1 {
                            for gz in z0..=z1 {
                                let h = hash_cell(gx, gy, gz);
                                if heads[h] == u32::MAX {
                                    touched.push(h);
                                }
                                let nid = nodes_body.len() as u32;
                                nodes_body.push(i as u32);
                                nodes_next.push(heads[h]);
                                heads[h] = nid;
                            }
                        }
                    }
                }
            }

            let mut pairs = Vec::with_capacity(self.bodies.len() * 4);
            let mut bucket_items = Vec::with_capacity(32);
            for &h in &touched {
                bucket_items.clear();
                let mut cur = heads[h];
                while cur != u32::MAX {
                    bucket_items.push(nodes_body[cur as usize] as usize);
                    cur = nodes_next[cur as usize];
                }
                for a_pos in 0..bucket_items.len() {
                    let i = bucket_items[a_pos];
                    let bi_sleep = self.bodies[i].sleeping || self.bodies[i].inv_mass == 0.;
                    let ri = self.bodies[i].shape.bounding_radius();
                    let pi = self.bodies[i].pos;
                    for &j in &bucket_items[a_pos + 1..] {
                        if bi_sleep && (self.bodies[j].sleeping || self.bodies[j].inv_mass == 0.) {
                            continue;
                        }
                        let sum = ri + self.bodies[j].shape.bounding_radius();
                        if (self.bodies[j].pos - pi).length_squared() <= sum * sum {
                            let (lo, hi) = if i < j { (i, j) } else { (j, i) };
                            pairs.push(((lo as u64) << 32) | hi as u64);
                        }
                    }
                }
            }
            for &li in &large {
                let li_sleep = self.bodies[li].sleeping || self.bodies[li].inv_mass == 0.;
                for j in 0..self.bodies.len() {
                    if li == j {
                        continue;
                    }
                    if li_sleep && (self.bodies[j].sleeping || self.bodies[j].inv_mass == 0.) {
                        continue;
                    }
                    let (lo, hi) = if li < j { (li, j) } else { (j, li) };
                    pairs.push(((lo as u64) << 32) | hi as u64);
                }
            }
            pairs.sort_unstable();
            pairs.dedup();

            let mut active = Vec::<(usize, usize, Vec3, f32, Vec3, Vec3)>::new();
            for packed in pairs {
                let i = (packed >> 32) as usize;
                let j = (packed & 0xFFFF_FFFF) as usize;
                let (ba, bb) = (&self.bodies[i], &self.bodies[j]);
                if (ba.inv_mass == 0. || ba.sleeping) && (bb.inv_mass == 0. || bb.sleeping) {
                    continue;
                }
                if (ba.layer & bb.mask) == 0 || (bb.layer & ba.mask) == 0 {
                    continue;
                }
                if let Some((n, depth)) = collide_3d(ba, bb) {
                    let sensor = ba.sensor || bb.sensor;
                    reported.insert(
                        (i, j),
                        ContactReport3d { a: ba.id.clone(), b: bb.id.clone(), normal: n, depth, sensor },
                    );
                    if !sensor {
                        // Estimate world-space contact lever arms (r_a, r_b) for realistic 3D angular torque.
                        let support_point = |b: &Body3d, dir: Vec3| -> Vec3 {
                            match &b.shape {
                                Shape3d::Sphere { r } => b.pos + dir * *r,
                                Shape3d::Box { hx, hy, hz } => {
                                    let ld = b.rot.inverse() * dir;
                                    let pick = |v: f32, half: f32| {
                                        if v.abs() < 0.08 {
                                            0.
                                        } else if v > 0. {
                                            half
                                        } else {
                                            -half
                                        }
                                    };
                                    let corner =
                                        Vec3::new(pick(ld.x, *hx), pick(ld.y, *hy), pick(ld.z, *hz));
                                    b.pos + b.rot * corner
                                }
                                Shape3d::Capsule { r, hh } => {
                                    let up = b.rot * Vec3::Y;
                                    let tip = if dir.dot(up) >= 0. { up * *hh } else { -up * *hh };
                                    b.pos + tip + dir * *r
                                }
                                _ => b.pos,
                            }
                        };
                        let cp = if ba.inv_mass > 0. && bb.inv_mass == 0. {
                            support_point(ba, n) - n * (depth * 0.5)
                        } else if bb.inv_mass > 0. && ba.inv_mass == 0. {
                            support_point(bb, -n) + n * (depth * 0.5)
                        } else {
                            (support_point(ba, n) + support_point(bb, -n)) * 0.5
                        };
                        let ra = if ba.inv_mass > 0. { cp - ba.pos } else { Vec3::ZERO };
                        let rb = if bb.inv_mass > 0. { cp - bb.pos } else { Vec3::ZERO };
                        let wake_i = ba.sleeping && bb.vel.length_squared() > 0.25;
                        let wake_j = bb.sleeping && ba.vel.length_squared() > 0.25;
                        if wake_i {
                            self.bodies[i].wake();
                        }
                        if wake_j {
                            self.bodies[j].wake();
                        }
                        if -n.y > 0.55 {
                            self.bodies[i].on_floor = true;
                            self.bodies[i].floor_normal = -n;
                        }
                        if n.y > 0.55 {
                            self.bodies[j].on_floor = true;
                            self.bodies[j].floor_normal = n;
                        }
                        active.push((i, j, n, depth, ra, rb));
                    }
                }
            }

            for _ in 0..self.iterations {
                for &(i, j, n, depth, ra, rb) in &active {
                    let im_a = self.bodies[i].inv_mass;
                    let im_b = self.bodies[j].inv_mass;
                    let inv_sum = im_a + im_b;
                    if inv_sum <= 1e-8 {
                        continue;
                    }
                    let (rot_a, ii_a, lock_a) =
                        (self.bodies[i].rot, self.bodies[i].inv_inertia_local, self.bodies[i].lock_rot);
                    let (rot_b, ii_b, lock_b) =
                        (self.bodies[j].rot, self.bodies[j].inv_inertia_local, self.bodies[j].lock_rot);
                    let va_c = self.bodies[i].vel + self.bodies[i].ang_vel.cross(ra);
                    let vb_c = self.bodies[j].vel + self.bodies[j].ang_vel.cross(rb);
                    let rv = vb_c - va_c;
                    let vn = rv.dot(n);
                    let e = if vn < -1.5 {
                        self.bodies[i].restitution.max(self.bodies[j].restitution)
                    } else {
                        0.
                    };
                    let ra_x_n = ra.cross(n);
                    let rb_x_n = rb.cross(n);
                    let ang_a = if !lock_a {
                        inv_inertia_world_mul(rot_a, ii_a, ra_x_n).cross(ra).dot(n)
                    } else {
                        0.
                    };
                    let ang_b = if !lock_b {
                        inv_inertia_world_mul(rot_b, ii_b, rb_x_n).cross(rb).dot(n)
                    } else {
                        0.
                    };
                    let denom = (inv_sum + ang_a + ang_b).max(1e-8);
                    let bias = 0.2 * (depth - 0.005).max(0.) / h;
                    let jn = (-(1. + e) * vn + bias).max(0.) / denom;
                    let imp_n = n * jn;
                    self.bodies[i].vel -= imp_n * im_a;
                    self.bodies[j].vel += imp_n * im_b;
                    if !lock_a {
                        self.bodies[i].ang_vel -= inv_inertia_world_mul(rot_a, ii_a, ra.cross(imp_n));
                    }
                    if !lock_b {
                        self.bodies[j].ang_vel += inv_inertia_world_mul(rot_b, ii_b, rb.cross(imp_n));
                    }

                    // Friction (linear + angular spin)
                    let va_c2 = self.bodies[i].vel + self.bodies[i].ang_vel.cross(ra);
                    let vb_c2 = self.bodies[j].vel + self.bodies[j].ang_vel.cross(rb);
                    let rv2 = vb_c2 - va_c2;
                    let tang = rv2 - n * rv2.dot(n);
                    let tl = tang.length();
                    if tl > 1e-5 {
                        let tdir = tang / tl;
                        let ra_x_t = ra.cross(tdir);
                        let rb_x_t = rb.cross(tdir);
                        let tang_a = if !lock_a {
                            inv_inertia_world_mul(rot_a, ii_a, ra_x_t).cross(ra).dot(tdir)
                        } else {
                            0.
                        };
                        let tang_b = if !lock_b {
                            inv_inertia_world_mul(rot_b, ii_b, rb_x_t).cross(rb).dot(tdir)
                        } else {
                            0.
                        };
                        let t_denom = (inv_sum + tang_a + tang_b).max(1e-8);
                        let mu = (self.bodies[i].friction * self.bodies[j].friction).sqrt();
                        let jt = (tl / t_denom).min(jn * mu);
                        let imp_t = tdir * jt;
                        self.bodies[i].vel += imp_t * im_a;
                        self.bodies[j].vel -= imp_t * im_b;
                        if !lock_a {
                            self.bodies[i].ang_vel += inv_inertia_world_mul(rot_a, ii_a, ra.cross(imp_t));
                        }
                        if !lock_b {
                            self.bodies[j].ang_vel -= inv_inertia_world_mul(rot_b, ii_b, rb.cross(imp_t));
                        }
                    }
                }

                // 3D Joints: Distance, Ball (socket/ragdoll), Hinge (revolute + motor), Spring (suspension)
                let joints: Vec<Joint3d> = self.joints.values().cloned().collect();
                for jnt in joints {
                    let (Some(&ia), Some(&ib)) = (self.index.get(&jnt.a), self.index.get(&jnt.b)) else {
                        continue;
                    };
                    let ma = self.bodies[ia].inv_mass;
                    let mb = self.bodies[ib].inv_mass;
                    let inv_sum = ma + mb;
                    if inv_sum <= 1e-8 {
                        continue;
                    }
                    let ra = self.bodies[ia].rot * jnt.anchor_a;
                    let rb = self.bodies[ib].rot * jnt.anchor_b;
                    let pa = self.bodies[ia].pos + ra;
                    let pb = self.bodies[ib].pos + rb;
                    match jnt.kind {
                        JointKind3d::Distance => {
                            let delta = pb - pa;
                            let d = delta.length().max(1e-6);
                            let n = delta / d;
                            let err = d - jnt.length;
                            let rv = (self.bodies[ib].vel - self.bodies[ia].vel).dot(n);
                            let imp = -(rv + jnt.stiffness * err / h) / inv_sum;
                            self.bodies[ia].vel -= n * (imp * ma);
                            self.bodies[ib].vel += n * (imp * mb);
                        }
                        JointKind3d::Spring => {
                            let delta = pb - pa;
                            let d = delta.length().max(1e-6);
                            let n = delta / d;
                            let stretch = d - jnt.length;
                            let rv = (self.bodies[ib].vel - self.bodies[ia].vel).dot(n);
                            let f = -(jnt.stiffness * stretch + jnt.damping * rv) * h;
                            self.bodies[ia].vel -= n * (f * ma);
                            self.bodies[ib].vel += n * (f * mb);
                        }
                        JointKind3d::Ball | JointKind3d::Hinge => {
                            let err = pb - pa;
                            let (rot_a, ii_a, lock_a) = (
                                self.bodies[ia].rot,
                                self.bodies[ia].inv_inertia_local,
                                self.bodies[ia].lock_rot || ma <= 0.,
                            );
                            let (rot_b, ii_b, lock_b) = (
                                self.bodies[ib].rot,
                                self.bodies[ib].inv_inertia_local,
                                self.bodies[ib].lock_rot || mb <= 0.,
                            );
                            let bias_scale = jnt.stiffness * 0.25 / h;
                            for ax in [Vec3::X, Vec3::Y, Vec3::Z] {
                                let va = self.bodies[ia].vel + self.bodies[ia].ang_vel.cross(ra);
                                let vb = self.bodies[ib].vel + self.bodies[ib].ang_vel.cross(rb);
                                let ra_x_a = ra.cross(ax);
                                let rb_x_a = rb.cross(ax);
                                let ka = if !lock_a {
                                    inv_inertia_world_mul(rot_a, ii_a, ra_x_a).cross(ra).dot(ax)
                                } else {
                                    0.
                                };
                                let kb = if !lock_b {
                                    inv_inertia_world_mul(rot_b, ii_b, rb_x_a).cross(rb).dot(ax)
                                } else {
                                    0.
                                };
                                let denom = (inv_sum + ka + kb).max(1e-8);
                                let j = -((vb - va).dot(ax) + err.dot(ax) * bias_scale) / denom;
                                let imp = ax * j;
                                self.bodies[ia].vel -= imp * ma;
                                self.bodies[ib].vel += imp * mb;
                                if !lock_a {
                                    self.bodies[ia].ang_vel -=
                                        inv_inertia_world_mul(rot_a, ii_a, ra.cross(imp));
                                }
                                if !lock_b {
                                    self.bodies[ib].ang_vel +=
                                        inv_inertia_world_mul(rot_b, ii_b, rb.cross(imp));
                                }
                            }
                            if jnt.kind == JointKind3d::Hinge {
                                // Align angular velocity along hinge axis & optionally drive motor.
                                let axis_w = (self.bodies[ia].rot * jnt.axis).normalize_or_zero();
                                if axis_w.length_squared() > 0.5 {
                                    let rel_w = self.bodies[ib].ang_vel - self.bodies[ia].ang_vel;
                                    let along = axis_w * rel_w.dot(axis_w);
                                    let perp = rel_w - along;
                                    if !lock_a {
                                        self.bodies[ia].ang_vel += perp * 0.35;
                                    }
                                    if !lock_b {
                                        self.bodies[ib].ang_vel -= perp * 0.35;
                                        if jnt.motor.abs() > 1e-4 {
                                            let motor_err = jnt.motor - rel_w.dot(axis_w);
                                            self.bodies[ib].ang_vel += axis_w * (motor_err * 0.25);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Positional projection
            for &(i, j, n, depth, _, _) in &active {
                let inv_sum = self.bodies[i].inv_mass + self.bodies[j].inv_mass;
                if inv_sum <= 1e-8 {
                    continue;
                }
                let corr = (depth - 0.002).max(0.) * 0.65 / inv_sum;
                let ma = self.bodies[i].inv_mass;
                let mb = self.bodies[j].inv_mass;
                self.bodies[i].pos -= n * (corr * ma);
                self.bodies[j].pos += n * (corr * mb);
            }

            // Sleeping island update for resting dynamic rigid bodies.
            if self.allow_sleep {
                for b in &mut self.bodies {
                    if b.kind != BodyKind3d::Dynamic || b.sleeping {
                        continue;
                    }
                    let v2 = b.vel.length_squared();
                    let w2 = b.ang_vel.length_squared();
                    if v2 < 0.04 && w2 < 0.06 && b.on_floor {
                        b.sleep_timer += h;
                        if b.sleep_timer >= 0.35 {
                            b.sleeping = true;
                            b.vel = Vec3::ZERO;
                            b.ang_vel = Vec3::ZERO;
                        }
                    } else {
                        b.sleep_timer = 0.;
                    }
                }
            }
        }
        self.contacts = reported.into_values().collect();
    }

    fn resolve_character_overlap(&self, idx: usize, test_pos: Vec3) -> (Vec3, Vec<(usize, Vec3, f32)>) {
        let mut probe = self.bodies[idx].clone();
        probe.pos = test_pos;
        let mut hits = Vec::new();
        for _ in 0..4 {
            let mut moved = false;
            for j in 0..self.bodies.len() {
                if j == idx || self.bodies[j].sensor {
                    continue;
                }
                let bj = &self.bodies[j];
                if (probe.layer & bj.mask) == 0 || (bj.layer & probe.mask) == 0 {
                    continue;
                }
                if let Some((n, depth)) = collide_3d(&probe, bj) {
                    probe.pos -= n * depth;
                    hits.push((j, -n, depth));
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        (probe.pos, hits)
    }

    /// Godot-grade 3D character controller: slope-aware floor detection, smooth
    /// sliding along walls & slopes, and automatic stair climbing up to `stepHeight`.
    pub fn move_and_slide(&mut self, id: &str, vel: Vec3, dt: f32) -> Value {
        let Some(&idx) = self.index.get(id) else { return Value::Null };
        let dt = dt.clamp(1e-4, 0.05);
        let max_slope_cos = self.bodies[idx].max_slope_deg.to_radians().cos();
        let step_h = self.bodies[idx].step_height;
        let was_on_floor = self.bodies[idx].on_floor;

        let start = self.bodies[idx].pos;
        let mut cur_vel = vel;
        let horiz = Vec3::new(cur_vel.x * dt, 0., cur_vel.z * dt);
        let vert = Vec3::new(0., cur_vel.y * dt, 0.);

        // 1. Try horizontal move.
        let (h_pos, h_hits) = self.resolve_character_overlap(idx, start + horiz);
        let mut best_pos = h_pos;
        let mut all_hits = h_hits;
        let blocked_horiz = horiz.length_squared() > 1e-8
            && ((h_pos - start).length_squared() < horiz.length_squared() * 0.85);

        // 2. Auto stair step-up when horizontally blocked on or near a floor.
        let mut stepped = false;
        if blocked_horiz && step_h > 0.01 && (was_on_floor || cur_vel.y <= 0.1) {
            let (up_pos, up_hits) = self.resolve_character_overlap(idx, start + Vec3::Y * step_h);
            if up_hits.is_empty() || up_pos.y > start.y + step_h * 0.3 {
                let (fwd_pos, fwd_hits) = self.resolve_character_overlap(idx, up_pos + horiz);
                // Sweep downward in fine increments so the capsule rests on the
                // step surface instead of teleporting into its vertical front face.
                let mut down_pos = fwd_pos;
                let mut down_hits = Vec::new();
                let mut landed = false;
                let sweep_steps = 12;
                let drop_step = (step_h + 0.05) / sweep_steps as f32;
                for _ in 0..sweep_steps {
                    let (cand, hits) = self.resolve_character_overlap(idx, down_pos - Vec3::Y * drop_step);
                    if hits.iter().any(|(_, n, _)| n.y > 0.1) {
                        // Keep horizontal progress while resting on the step height.
                        down_pos = Vec3::new(fwd_pos.x, cand.y.max(start.y), fwd_pos.z);
                        let (settled, sh) = self.resolve_character_overlap(idx, down_pos);
                        down_pos = settled;
                        down_hits = if sh.is_empty() { hits } else { sh };
                        landed = true;
                        break;
                    }
                    down_pos = cand;
                }
                let step_progress =
                    Vec3::new(down_pos.x - start.x, 0., down_pos.z - start.z).length_squared();
                let direct_progress = Vec3::new(h_pos.x - start.x, 0., h_pos.z - start.z).length_squared();
                if step_progress > direct_progress + 1e-6 && landed {
                    best_pos = down_pos;
                    all_hits = fwd_hits;
                    all_hits.extend(down_hits);
                    stepped = true;
                }
            }
        }

        // 3. Apply vertical displacement + floor/ceiling/slope classification.
        let (final_pos, v_hits) = if stepped && vert.y <= 0. {
            (best_pos, Vec::new())
        } else {
            self.resolve_character_overlap(idx, best_pos + vert)
        };
        all_hits.extend(v_hits);

        let mut on_floor = stepped;
        let mut on_wall = false;
        let mut on_ceiling = false;
        let mut floor_normal = Vec3::Y;
        let mut hit_ids = Vec::new();
        for (j, n, _) in &all_hits {
            if n.y >= max_slope_cos {
                on_floor = true;
                floor_normal = *n;
                if cur_vel.y < 0. {
                    cur_vel.y = 0.;
                }
            } else if n.y < -0.5 {
                on_ceiling = true;
                if cur_vel.y > 0. {
                    cur_vel.y = 0.;
                }
            } else {
                on_wall = true;
                let vn = cur_vel.dot(*n);
                if vn < 0. {
                    cur_vel -= *n * vn;
                }
            }
            let hid = &self.bodies[*j].id;
            if !hit_ids.contains(hid) {
                hit_ids.push(hid.clone());
            }
        }

        self.bodies[idx].pos = final_pos;
        self.bodies[idx].vel = cur_vel;
        self.bodies[idx].on_floor = on_floor;
        self.bodies[idx].floor_normal = floor_normal;

        json!({
            "x": final_pos.x, "y": final_pos.y, "z": final_pos.z,
            "vx": cur_vel.x, "vy": cur_vel.y, "vz": cur_vel.z,
            "onFloor": on_floor, "onWall": on_wall, "onCeiling": on_ceiling,
            "floorNormal": [floor_normal.x, floor_normal.y, floor_normal.z],
            "hits": hit_ids
        })
    }

    pub fn raycast(
        &self,
        origin: Vec3,
        dir: Vec3,
        max_dist: f32,
        inflate: f32,
        mask: u32,
    ) -> Option<Value> {
        let d = dir.try_normalize()?;
        if max_dist <= 0. {
            return None;
        }
        let mut best: Option<(f32, Vec3, &Body3d)> = None;
        for b in &self.bodies {
            if (b.layer & mask) == 0 {
                continue;
            }
            if let Some((t, n)) = ray_vs_body_3d(origin, d, max_dist, inflate, b)
                && best.is_none_or(|p| t < p.0)
            {
                best = Some((t, n, b));
            }
        }
        best.map(|(t, n, b)| {
            let p = origin + d * t;
            json!({
                "id": b.id, "tag": b.tag, "t": t,
                "x": p.x, "y": p.y, "z": p.z,
                "nx": n.x, "ny": n.y, "nz": n.z
            })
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
            "joint" => {
                let id = args.get("id").and_then(Value::as_str).map(str::to_owned).unwrap_or_else(|| {
                    let s = format!("j3_{}", self.next_id);
                    self.next_id += 1;
                    s
                });
                let kind = match args
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("distance")
                    .to_ascii_lowercase()
                    .as_str()
                {
                    "ball" | "socket" | "ragdoll" => JointKind3d::Ball,
                    "hinge" | "revolute" => JointKind3d::Hinge,
                    "spring" | "suspension" => JointKind3d::Spring,
                    _ => JointKind3d::Distance,
                };
                let a = args.get("a").and_then(Value::as_str).unwrap_or("").to_owned();
                let b = args.get("b").and_then(Value::as_str).unwrap_or("").to_owned();
                let anchor_a = Vec3::new(num(args, "ax", 0.), num(args, "ay", 0.), num(args, "az", 0.));
                let anchor_b = Vec3::new(num(args, "bx", 0.), num(args, "by", 0.), num(args, "bz", 0.));
                let axis =
                    Vec3::new(num(args, "axisX", 0.), num(args, "axisY", 1.), num(args, "axisZ", 0.))
                        .normalize_or_zero();
                let length = num(args, "length", num(args, "restLength", 2.0)).max(0.0);
                let stiffness =
                    num(args, "stiffness", if kind == JointKind3d::Spring { 35.0 } else { 0.85 }).max(0.01);
                let damping = num(args, "damping", 4.0).max(0.0);
                let motor = num(args, "motor", 0.0);
                self.joints.insert(
                    id.clone(),
                    Joint3d { kind, a, b, anchor_a, anchor_b, axis, length, stiffness, damping, motor },
                );
                json!(id)
            }
            "step" => {
                self.step(num(args, "dt", 1. / 60.));
                json!(true)
            }
            "get" => args
                .get("id")
                .and_then(Value::as_str)
                .and_then(|s| self.index.get(s))
                .map(|&i| self.bodies[i].to_json())
                .unwrap_or(Value::Null),
            "list" => Value::Array(self.bodies.iter().map(Body3d::to_json).collect()),
            "setPos" => {
                if let Some(&i) = args.get("id").and_then(Value::as_str).and_then(|s| self.index.get(s)) {
                    let b = &mut self.bodies[i];
                    b.pos = Vec3::new(
                        num(args, "x", b.pos.x),
                        num(args, "y", b.pos.y),
                        num(args, "z", b.pos.z),
                    );
                    b.wake();
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "setVel" => {
                if let Some(&i) = args.get("id").and_then(Value::as_str).and_then(|s| self.index.get(s)) {
                    let b = &mut self.bodies[i];
                    b.vel = Vec3::new(
                        num(args, "vx", b.vel.x),
                        num(args, "vy", b.vel.y),
                        num(args, "vz", b.vel.z),
                    );
                    b.wake();
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "setAngVel" => {
                if let Some(&i) = args.get("id").and_then(Value::as_str).and_then(|s| self.index.get(s)) {
                    let b = &mut self.bodies[i];
                    b.ang_vel = Vec3::new(
                        num(args, "ax", b.ang_vel.x),
                        num(args, "ay", b.ang_vel.y),
                        num(args, "az", b.ang_vel.z),
                    );
                    b.wake();
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "applyImpulse" => {
                if let Some(&i) = args.get("id").and_then(Value::as_str).and_then(|s| self.index.get(s)) {
                    let b = &mut self.bodies[i];
                    b.vel += Vec3::new(num(args, "ix", 0.), num(args, "iy", 0.), num(args, "iz", 0.))
                        * b.inv_mass;
                    b.wake();
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "applyForce" => {
                if let Some(&i) = args.get("id").and_then(Value::as_str).and_then(|s| self.index.get(s)) {
                    let b = &mut self.bodies[i];
                    b.force += Vec3::new(num(args, "fx", 0.), num(args, "fy", 0.), num(args, "fz", 0.));
                    b.wake();
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "applyTorque" => {
                if let Some(&i) = args.get("id").and_then(Value::as_str).and_then(|s| self.index.get(s)) {
                    let b = &mut self.bodies[i];
                    b.torque += Vec3::new(num(args, "tx", 0.), num(args, "ty", 0.), num(args, "tz", 0.));
                    b.wake();
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "wake" => {
                let id = args.get("id").and_then(Value::as_str).unwrap_or("");
                if id.is_empty() {
                    for b in &mut self.bodies {
                        b.wake();
                    }
                    json!(true)
                } else if let Some(&i) = self.index.get(id) {
                    self.bodies[i].wake();
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "sleepStats" => {
                let sleeping =
                    self.bodies.iter().filter(|b| b.kind == BodyKind3d::Dynamic && b.sleeping).count();
                let awake =
                    self.bodies.iter().filter(|b| b.kind == BodyKind3d::Dynamic && !b.sleeping).count();
                json!({ "awake": awake, "sleeping": sleeping, "total": awake + sleeping })
            }
            "moveAndSlide" => self.move_and_slide(
                args.get("id").and_then(Value::as_str).unwrap_or(""),
                Vec3::new(num(args, "vx", 0.), num(args, "vy", 0.), num(args, "vz", 0.)),
                num(args, "dt", 1. / 60.),
            ),
            "raycast" => self
                .raycast(
                    Vec3::new(num(args, "x", 0.), num(args, "y", 0.), num(args, "z", 0.)),
                    Vec3::new(num(args, "dx", 0.), num(args, "dy", 0.), num(args, "dz", -1.)),
                    num(args, "maxDist", 200.),
                    0.,
                    args.get("mask").and_then(Value::as_u64).unwrap_or(0xFFFF_FFFF) as u32,
                )
                .unwrap_or(Value::Null),
            "sweepSphere" => self
                .raycast(
                    Vec3::new(num(args, "x", 0.), num(args, "y", 0.), num(args, "z", 0.)),
                    Vec3::new(num(args, "dx", 0.), num(args, "dy", 0.), num(args, "dz", -1.)),
                    num(args, "maxDist", 200.),
                    num(args, "r", 0.5).max(0.01),
                    args.get("mask").and_then(Value::as_u64).unwrap_or(0xFFFF_FFFF) as u32,
                )
                .unwrap_or(Value::Null),
            "contacts" => {
                let filter = args.get("id").and_then(Value::as_str);
                Value::Array(
                    self.contacts
                        .iter()
                        .filter(|c| filter.is_none_or(|f| c.a == f || c.b == f))
                        .map(|c| {
                            json!({
                                "a": c.a, "b": c.b,
                                "nx": c.normal.x, "ny": c.normal.y, "nz": c.normal.z,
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
    fn character_climbs_stairs_and_slides_on_steep_slope() {
        let mut w = World3d::default();
        w.reset(&json!({"gy": -18}));
        // Ground at y=0
        w.add_body(&json!({"id": "ground", "kind": "static", "shape": "plane", "ny": 1, "d": 0}));
        // Stair step: height 0.35 (under stepHeight 0.5), from z=1.0 to z=4.0
        w.add_body(&json!({"id": "step1", "kind": "static", "shape": "box", "x": 0, "y": 0.175, "z": 2.5, "w": 4, "h": 0.35, "d": 3}));
        // Player capsule standing on ground at z=0, bottom at y=0 -> center y=0.9 (r=0.35, h=1.8)
        w.add_body(&json!({
            "id": "player", "kind": "kinematic", "shape": "capsule",
            "x": 0, "y": 0.9, "z": 0.0, "r": 0.35, "h": 1.8, "stepHeight": 0.5, "maxSlopeDeg": 45
        }));
        for _ in 0..45 {
            w.move_and_slide("player", Vec3::new(0., -4.0, 3.0), 1. / 60.);
        }
        let p = &w.bodies[*w.index.get("player").unwrap()];
        assert!(p.pos.z > 1.4, "character failed to climb onto stair: z={}", p.pos.z);
        assert!(p.pos.y > 1.15, "character did not rise onto stair top: y={}", p.pos.y);
        assert!(p.on_floor);
    }

    #[test]
    fn dynamic_box_lands_on_heightfield_and_ccd_stops_fast_sphere() {
        let mut w = World3d::default();
        w.reset(&json!({"gy": -20}));
        w.add_body(&json!({
            "id": "terrain", "kind": "static", "shape": "heightfield",
            "x": 0, "y": 0, "z": 0, "cols": 5, "rows": 5, "cell": 2.0,
            "heights": vec![1.0; 25]
        }));
        w.add_body(&json!({"id": "crate", "kind": "dynamic", "shape": "box", "x": 0, "y": 5, "z": 0, "w": 1, "h": 1, "d": 1}));
        for _ in 0..90 {
            w.step(1. / 60.);
        }
        let c = &w.bodies[*w.index.get("crate").unwrap()];
        assert!((c.pos.y - 1.5).abs() < 0.15, "crate did not rest on terrain height 1.0: y={}", c.pos.y);

        // Thin wall + fast CCD projectile
        w.add_body(&json!({"id": "wall", "kind": "static", "shape": "box", "x": 10, "y": 5, "z": 0, "w": 0.2, "h": 6, "d": 6}));
        w.add_body(&json!({"id": "shot", "kind": "dynamic", "shape": "sphere", "x": 0, "y": 5, "z": 0, "r": 0.2, "vx": 240, "ccd": true, "restitution": 0.5}));
        for _ in 0..10 {
            w.step(1. / 60.);
        }
        let s = &w.bodies[*w.index.get("shot").unwrap()];
        assert!(s.pos.x < 10.0, "3D CCD bullet tunneled! x={}", s.pos.x);
    }

    #[test]
    fn trimesh_bvh_supports_character_walk_dynamic_bounce_and_raycast() {
        let mut w = World3d::default();
        w.reset(&json!({"gy": -18}));
        // Build a 10x10 subdivided sloped ramp (200 triangles) rising from y=0 at z=0 to y=3 at z=10.
        let n = 10usize;
        let mut verts = Vec::new();
        for iz in 0..=n {
            for ix in 0..=n {
                let x = ix as f32 - 5.0;
                let z = iz as f32;
                let y = z * 0.30; // ~16.7 deg slope (< 45 deg maxSlopeDeg)
                verts.push(json!([x, y, z]));
            }
        }
        let mut indices = Vec::new();
        for iz in 0..n {
            for ix in 0..n {
                let a = (iz * (n + 1) + ix) as u32;
                let b = a + 1;
                let c = a + (n + 1) as u32;
                let d = c + 1;
                indices.extend([a, c, b, b, c, d]);
            }
        }
        w.add_body(&json!({
            "id": "ramp", "kind": "static", "shape": "trimesh",
            "verts": verts, "indices": indices
        }));
        // Dynamic sphere drops onto ramp at z=5 (height=1.5)
        w.add_body(&json!({"id": "ball", "kind": "dynamic", "shape": "sphere", "x": 0, "y": 5.0, "z": 5.0, "r": 0.4, "restitution": 0.2}));
        // Kinematic capsule walks up the trimesh ramp
        w.add_body(&json!({"id": "hero", "kind": "kinematic", "shape": "capsule", "x": 2.0, "y": 1.2, "z": 1.0, "r": 0.35, "h": 1.8, "maxSlopeDeg": 45}));

        for _ in 0..90 {
            w.step(1. / 60.);
            w.move_and_slide("hero", Vec3::new(0., -6.0, 3.0), 1. / 60.);
        }
        let ball = &w.bodies[*w.index.get("ball").unwrap()];
        assert!(ball.pos.y > 0.5 && ball.pos.y < 3.5, "sphere fell through trimesh: y={}", ball.pos.y);

        let hero = &w.bodies[*w.index.get("hero").unwrap()];
        assert!(hero.pos.z > 4.5, "character did not walk up trimesh ramp: z={}", hero.pos.z);
        assert!(hero.pos.y > 1.8, "character did not climb trimesh elevation: y={}", hero.pos.y);
        assert!(hero.on_floor, "character should stay grounded on trimesh slope");

        // BVH raycast straight down at (0, 10, 6) should hit ramp at y = 1.8 (t = 8.2)
        let hit = w.raycast(Vec3::new(0., 10., 6.), Vec3::new(0., -1., 0.), 20., 0., 0xFFFF_FFFF);
        let hit = hit.expect("trimesh BVH raycast missed");
        assert_eq!(hit["id"], "ramp");
        assert!((hit["y"].as_f64().unwrap() - 1.8).abs() < 0.05, "unexpected raycast y={}", hit["y"]);
    }

    #[test]
    #[ignore = "explicit release 3D physics + BVH trimesh raycast benchmark"]
    fn bench_physics3d_and_trimesh() {
        use std::time::Instant;
        let ticks = 180usize;

        // Workload A: 500 dynamic 3D spheres dropping into a walled 3D box arena (180 ticks @ 60 Hz).
        let mut w = World3d::default();
        w.reset(&json!({"gx": 0, "gy": -18, "gz": 0, "iterations": 4, "substeps": 2}));
        w.add_body(&json!({"id": "floor", "kind": "static", "shape": "plane", "ny": 1, "d": 0}));
        w.add_body(&json!({"id": "w_l", "kind": "static", "shape": "box", "x": -12, "y": 8, "z": 0, "w": 1, "h": 16, "d": 24}));
        w.add_body(&json!({"id": "w_r", "kind": "static", "shape": "box", "x": 12, "y": 8, "z": 0, "w": 1, "h": 16, "d": 24}));
        w.add_body(&json!({"id": "w_f", "kind": "static", "shape": "box", "x": 0, "y": 8, "z": -12, "w": 24, "h": 16, "d": 1}));
        w.add_body(&json!({"id": "w_b", "kind": "static", "shape": "box", "x": 0, "y": 8, "z": 12, "w": 24, "h": 16, "d": 1}));
        for i in 0..500 {
            let ix = i % 10;
            let iz = (i / 10) % 10;
            let iy = i / 100;
            w.add_body(&json!({
                "id": format!("s{i}"), "kind": "dynamic", "shape": "sphere",
                "x": -9.0 + ix as f32 * 2.0, "y": 2.0 + iy as f32 * 2.2, "z": -9.0 + iz as f32 * 2.0,
                "r": 0.45, "vx": ((i % 5) as f32 - 2.0) * 1.8, "vz": ((i % 7) as f32 - 3.0) * 1.2,
                "restitution": 0.35, "friction": 0.4
            }));
        }
        let t0 = Instant::now();
        for _ in 0..ticks {
            w.step(1. / 60.);
        }
        let phys3d_ms = t0.elapsed().as_secs_f64() * 1000.0;

        // Workload B: 10,000-triangle terrain trimesh BVH build + 5,000 raycasts.
        let n = 71usize; // 71*71*2 = 10,082 triangles
        let mut verts = Vec::with_capacity((n + 1) * (n + 1));
        for iz in 0..=n {
            for ix in 0..=n {
                let x = ix as f32 - n as f32 * 0.5;
                let z = iz as f32 - n as f32 * 0.5;
                let y = (x * 0.15).sin() * (z * 0.15).cos() * 2.0;
                verts.push(Vec3::new(x, y, z));
            }
        }
        let mut indices = Vec::with_capacity(n * n * 6);
        for iz in 0..n {
            for ix in 0..n {
                let a = (iz * (n + 1) + ix) as u32;
                let b = a + 1;
                let c = a + (n + 1) as u32;
                let d = c + 1;
                indices.extend([a, c, b, b, c, d]);
            }
        }
        let t_bvh0 = Instant::now();
        let mesh = TrimeshData::build(&verts, &indices).unwrap();
        let bvh_build_ms = t_bvh0.elapsed().as_secs_f64() * 1000.0;
        let mut hit_sum = 0.0_f64;
        let mut hits = 0usize;
        let t_ray0 = Instant::now();
        for r in 0..5000usize {
            let rx = ((r % 100) as f32 - 50.0) * 0.65;
            let rz = ((r / 100) as f32 - 25.0) * 1.25;
            if let Some((t, _)) = mesh.raycast_local(Vec3::new(rx, 15.0, rz), Vec3::NEG_Y, 40.0, 0.0) {
                hit_sum += t as f64;
                hits += 1;
            }
        }
        let ray_5k_ms = t_ray0.elapsed().as_secs_f64() * 1000.0;

        println!(
            "BENCH3D_JSON {}",
            json!({
                "ticks": ticks,
                "phys3d_500_total_ms": phys3d_ms,
                "phys3d_500_ms_per_tick": phys3d_ms / ticks as f64,
                "phys3d_500_tps": ticks as f64 / (phys3d_ms / 1000.0),
                "phys3d_checksum": w.bodies.last().map(|b| b.pos.y).unwrap_or(0.),
                "trimesh_tris": indices.len() / 3,
                "bvh_build_ms": bvh_build_ms,
                "ray_5000_total_ms": ray_5k_ms,
                "ray_5000_us_per_ray": ray_5k_ms * 1000.0 / 5000.0,
                "ray_hits": hits,
                "ray_checksum": hit_sum
            })
        );
    }

    #[test]
    fn angular_dynamics_sleeping_islands_and_advanced_3d_joints_work() {
        let mut w = World3d::default();
        w.reset(&json!({"gy": -18, "iterations": 6, "substeps": 2, "sleep": true}));
        w.add_body(&json!({"id": "floor", "kind": "static", "shape": "plane", "ny": 1, "d": 0}));
        // Tilted box dropped onto floor must experience real 3D angular torque and rotate.
        w.add_body(&json!({
            "id": "crate", "kind": "dynamic", "shape": "box",
            "x": 0, "y": 2.0, "z": 0, "w": 1.0, "h": 1.0, "d": 1.0,
            "pitch": 0.45, "roll": 0.3, "restitution": 0.2, "friction": 0.6
        }));
        let q0 = w.bodies[*w.index.get("crate").unwrap()].rot;
        for _ in 0..45 {
            w.step(1. / 60.);
        }
        let crate_mid = &w.bodies[*w.index.get("crate").unwrap()];
        assert!(
            q0.angle_between(crate_mid.rot) > 0.05,
            "tilted box should rotate on oblique floor contact"
        );

        // Flat resting box settles and transitions to sleeping island.
        w.add_body(&json!({
            "id": "sleeper", "kind": "dynamic", "shape": "box",
            "x": 4, "y": 0.55, "z": 0, "w": 1.0, "h": 1.0, "d": 1.0, "restitution": 0.0, "friction": 0.8
        }));
        for _ in 0..90 {
            w.step(1. / 60.);
        }
        assert!(w.bodies[*w.index.get("sleeper").unwrap()].sleeping, "resting box should enter sleep");
        w.dispatch("applyImpulse", &json!({"id": "sleeper", "ix": 5, "iy": 2}));
        assert!(!w.bodies[*w.index.get("sleeper").unwrap()].sleeping, "impulse must wake sleeping body");

        // Ball + Hinge + Spring joints hold linked dynamic bodies cleanly.
        w.add_body(&json!({"id": "anchor", "kind": "static", "shape": "sphere", "x": -4, "y": 5, "z": 0, "r": 0.2}));
        w.add_body(&json!({"id": "pend", "kind": "dynamic", "shape": "box", "x": -2.5, "y": 5, "z": 0, "w": 0.6, "h": 0.6, "d": 0.6}));
        w.dispatch("joint", &json!({"id": "j_ball", "kind": "ball", "a": "anchor", "b": "pend", "ax": 0, "ay": 0, "az": 0, "bx": -1.5, "by": 0, "bz": 0}));
        w.add_body(&json!({"id": "wheel", "kind": "dynamic", "shape": "sphere", "x": -8, "y": 3, "z": 0, "r": 0.4}));
        w.dispatch("joint", &json!({"id": "j_spring", "kind": "spring", "a": "anchor", "b": "wheel", "length": 2.0, "stiffness": 40, "damping": 5}));
        for _ in 0..60 {
            w.step(1. / 60.);
        }
        let pa = w.bodies[*w.index.get("anchor").unwrap()].pos;
        let pb = w.bodies[*w.index.get("pend").unwrap()].pos;
        assert!(
            pa.distance(pb) < 2.2,
            "ball joint should constrain pendulum radius: dist={}",
            pa.distance(pb)
        );
    }

    #[test]
    #[ignore = "explicit release 1,000 stacked 3D rigid boxes (angular + sleeping) benchmark"]
    fn bench_physics3d_stacked_1000() {
        use std::time::Instant;
        let ticks = 180usize;
        let mut w = World3d::default();
        w.reset(&json!({"gx": 0, "gy": -18, "gz": 0, "iterations": 4, "substeps": 2, "sleep": true}));
        w.add_body(&json!({"id": "floor", "kind": "static", "shape": "plane", "ny": 1, "d": 0}));
        // 1000 dynamic boxes laid out on a 25x20x2 low-drop grid that settle & sleep cleanly.
        for i in 0..1000usize {
            let ix = i % 25;
            let iz = (i / 25) % 20;
            let iy = i / 500;
            w.add_body(&json!({
                "id": format!("b{i}"), "kind": "dynamic", "shape": "box",
                "x": (ix as f32 - 12.0) * 1.4, "y": 0.55 + iy as f32 * 1.05, "z": (iz as f32 - 9.5) * 1.4,
                "w": 1.0, "h": 1.0, "d": 1.0, "restitution": 0.0, "friction": 0.7
            }));
        }
        let t0 = Instant::now();
        for _ in 0..ticks {
            w.step(1. / 60.);
        }
        let total_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let sleeping = w.bodies.iter().filter(|b| b.kind == BodyKind3d::Dynamic && b.sleeping).count();
        let checksum = w.bodies.last().map(|b| b.pos.y).unwrap_or(0.);
        println!(
            "BENCH3D_STACK_JSON {}",
            json!({
                "ticks": ticks,
                "boxes": 1000,
                "total_ms": total_ms,
                "ms_per_tick": total_ms / ticks as f64,
                "tps": ticks as f64 / (total_ms / 1000.0),
                "sleeping_at_end": sleeping,
                "checksum": checksum
            })
        );
    }
}
