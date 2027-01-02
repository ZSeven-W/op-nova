//! Deterministic 3D rigid-body physics engine with sphere/box/capsule/plane/heightfield
//! collision, CCD anti-tunneling, distance joints, raycast/sweepSphere, and a full
//! 3D character controller (moveAndSlide with maxSlopeDeg + stair stepHeight).
use jian_ui::scene3d::{Quat, Vec3};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};

pub const MAX_BODIES_3D: usize = 2048;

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
}

impl Shape3d {
    fn bounding_radius(&self) -> f32 {
        match self {
            Self::Sphere { r } => *r,
            Self::Box { hx, hy, hz } => Vec3::new(*hx, *hy, *hz).length(),
            Self::Capsule { r, hh } => r + hh,
            Self::Plane { .. } | Self::Heightfield { .. } => 1e6,
        }
    }
    fn min_extent(&self) -> f32 {
        match self {
            Self::Sphere { r } => *r,
            Self::Box { hx, hy, hz } => hx.min(*hy).min(*hz),
            Self::Capsule { r, .. } => *r,
            Self::Plane { .. } | Self::Heightfield { .. } => 0.1,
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
}

#[derive(Clone, Debug)]
pub struct Body3d {
    pub id: String,
    pub kind: BodyKind3d,
    pub shape: Shape3d,
    pub pos: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    pub force: Vec3,
    pub inv_mass: f32,
    pub restitution: f32,
    pub friction: f32,
    pub damping: f32,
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
    fn to_json(&self) -> Value {
        let (yaw, pitch, roll) = self.rot.to_euler(jian_ui::scene3d::EulerRot::YXZ);
        json!({
            "id": self.id, "kind": self.kind.as_str(),
            "x": self.pos.x, "y": self.pos.y, "z": self.pos.z,
            "vx": self.vel.x, "vy": self.vel.y, "vz": self.vel.z,
            "yaw": yaw, "pitch": pitch, "roll": roll,
            "onFloor": self.on_floor,
            "floorNormal": [self.floor_normal.x, self.floor_normal.y, self.floor_normal.z],
            "sensor": self.sensor, "layer": self.layer, "mask": self.mask, "tag": self.tag
        })
    }
}

#[derive(Clone, Debug)]
struct DistanceJoint3d {
    a: String,
    b: String,
    length: f32,
    stiffness: f32,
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
    pub bodies: Vec<Body3d>,
    index: HashMap<String, usize>,
    joints: BTreeMap<String, DistanceJoint3d>,
    pub contacts: Vec<ContactReport3d>,
    next_id: u64,
}

impl Default for World3d {
    fn default() -> Self {
        Self {
            gravity: Vec3::new(0., -18., 0.),
            iterations: 6,
            substeps: 3,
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
    }
}

impl World3d {
    pub fn reset(&mut self, cfg: &Value) {
        self.gravity = Vec3::new(num(cfg, "gx", 0.), num(cfg, "gy", -18.), num(cfg, "gz", 0.));
        self.iterations = (num(cfg, "iterations", 6.) as usize).clamp(1, 24);
        self.substeps = (num(cfg, "substeps", 3.) as usize).clamp(1, 12);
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
            _ => Shape3d::Box {
                hx: (num(cfg, "w", num(cfg, "sx", 1.)) * 0.5).max(0.05),
                hy: (num(cfg, "h", num(cfg, "sy", 1.)) * 0.5).max(0.05),
                hz: (num(cfg, "d", num(cfg, "sz", 1.)) * 0.5).max(0.05),
            },
        };
        let mass = num(cfg, "mass", 1.0).max(0.001);
        let inv_mass = if kind == BodyKind3d::Dynamic { 1. / mass } else { 0. };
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
            force: Vec3::ZERO,
            inv_mass,
            restitution: num(cfg, "restitution", 0.1).clamp(0., 1.),
            friction: num(cfg, "friction", 0.5).clamp(0., 2.),
            damping: num(cfg, "damping", 0.02).clamp(0., 10.),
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
            for b in &mut self.bodies {
                b.on_floor = false;
                if b.kind == BodyKind3d::Dynamic {
                    b.vel += (self.gravity + b.force * b.inv_mass) * h;
                    b.vel *= (1. - b.damping * h).max(0.);
                }
                b.force = Vec3::ZERO;
            }

            // Swept CCD for fast 3D projectiles.
            for i in 0..self.bodies.len() {
                if self.bodies[i].kind != BodyKind3d::Dynamic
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
                if b.kind == BodyKind3d::Dynamic
                    && b.ccd
                    && !b.sensor
                    && (b.vel * h).length() > b.shape.min_extent() * 0.5
                {
                    continue;
                }
                if b.kind != BodyKind3d::Static {
                    b.pos += b.vel * h;
                }
            }

            // Detect contacts (spatial hash for dynamic/small bodies + global list for planes/large).
            let cell = 4.0_f32;
            let mut grid: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
            let mut large = Vec::new();
            for (i, b) in self.bodies.iter().enumerate() {
                let r = b.shape.bounding_radius();
                if r > 24. {
                    large.push(i);
                    continue;
                }
                let x0 = ((b.pos.x - r) / cell).floor() as i32;
                let y0 = ((b.pos.y - r) / cell).floor() as i32;
                let z0 = ((b.pos.z - r) / cell).floor() as i32;
                let x1 = ((b.pos.x + r) / cell).floor() as i32;
                let y1 = ((b.pos.y + r) / cell).floor() as i32;
                let z1 = ((b.pos.z + r) / cell).floor() as i32;
                if (x1 - x0 + 1) * (y1 - y0 + 1) * (z1 - z0 + 1) > 64 {
                    large.push(i);
                } else {
                    for gx in x0..=x1 {
                        for gy in y0..=y1 {
                            for gz in z0..=z1 {
                                grid.entry((gx, gy, gz)).or_default().push(i);
                            }
                        }
                    }
                }
            }

            let mut pairs = Vec::new();
            let mut seen = HashMap::<(usize, usize), ()>::new();
            for bucket in grid.values() {
                for a_pos in 0..bucket.len() {
                    let i = bucket[a_pos];
                    for &j in &bucket[a_pos + 1..] {
                        let key = (i.min(j), i.max(j));
                        if seen.insert(key, ()).is_none() {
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
                    if seen.insert(key, ()).is_none() {
                        pairs.push(key);
                    }
                }
            }

            let mut active = Vec::<(usize, usize, Vec3, f32)>::new();
            for (i, j) in pairs {
                let (ba, bb) = (&self.bodies[i], &self.bodies[j]);
                if ba.inv_mass == 0. && bb.inv_mass == 0. {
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
                        if -n.y > 0.55 {
                            self.bodies[i].on_floor = true;
                            self.bodies[i].floor_normal = -n;
                        }
                        if n.y > 0.55 {
                            self.bodies[j].on_floor = true;
                            self.bodies[j].floor_normal = n;
                        }
                        active.push((i, j, n, depth));
                    }
                }
            }

            for _ in 0..self.iterations {
                for &(i, j, n, depth) in &active {
                    let inv_sum = self.bodies[i].inv_mass + self.bodies[j].inv_mass;
                    if inv_sum <= 1e-8 {
                        continue;
                    }
                    let rv = self.bodies[j].vel - self.bodies[i].vel;
                    let vn = rv.dot(n);
                    let e = if vn < -1.5 {
                        self.bodies[i].restitution.max(self.bodies[j].restitution)
                    } else {
                        0.
                    };
                    let bias = 0.2 * (depth - 0.005).max(0.) / h;
                    let jn = (-(1. + e) * vn + bias).max(0.) / inv_sum;
                    let im_a = self.bodies[i].inv_mass;
                    let im_b = self.bodies[j].inv_mass;
                    self.bodies[i].vel -= n * (jn * im_a);
                    self.bodies[j].vel += n * (jn * im_b);

                    // Friction
                    let rv2 = self.bodies[j].vel - self.bodies[i].vel;
                    let tang = rv2 - n * rv2.dot(n);
                    let tl = tang.length();
                    if tl > 1e-5 {
                        let tdir = tang / tl;
                        let mu = (self.bodies[i].friction * self.bodies[j].friction).sqrt();
                        let jt = (tl / inv_sum).min(jn * mu);
                        self.bodies[i].vel += tdir * (jt * im_a);
                        self.bodies[j].vel -= tdir * (jt * im_b);
                    }
                }

                // Distance joints
                let joints: Vec<DistanceJoint3d> = self.joints.values().cloned().collect();
                for jnt in joints {
                    let (Some(&ia), Some(&ib)) = (self.index.get(&jnt.a), self.index.get(&jnt.b)) else {
                        continue;
                    };
                    let inv_sum = self.bodies[ia].inv_mass + self.bodies[ib].inv_mass;
                    if inv_sum <= 1e-8 {
                        continue;
                    }
                    let delta = self.bodies[ib].pos - self.bodies[ia].pos;
                    let d = delta.length().max(1e-6);
                    let n = delta / d;
                    let err = d - jnt.length;
                    let rv = (self.bodies[ib].vel - self.bodies[ia].vel).dot(n);
                    let imp = -(rv + jnt.stiffness * err / h) / inv_sum;
                    let ma = self.bodies[ia].inv_mass;
                    let mb = self.bodies[ib].inv_mass;
                    self.bodies[ia].vel -= n * (imp * ma);
                    self.bodies[ib].vel += n * (imp * mb);
                }
            }

            // Positional projection
            for &(i, j, n, depth) in &active {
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
                let a = args.get("a").and_then(Value::as_str).unwrap_or("").to_owned();
                let b = args.get("b").and_then(Value::as_str).unwrap_or("").to_owned();
                let length = num(args, "length", 2.0).max(0.05);
                let stiffness = num(args, "stiffness", 0.85).clamp(0.01, 1.);
                self.joints.insert(id.clone(), DistanceJoint3d { a, b, length, stiffness });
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
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "applyForce" => {
                if let Some(&i) = args.get("id").and_then(Value::as_str).and_then(|s| self.index.get(s)) {
                    let b = &mut self.bodies[i];
                    b.force += Vec3::new(num(args, "fx", 0.), num(args, "fy", 0.), num(args, "fz", 0.));
                    json!(true)
                } else {
                    json!(false)
                }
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
}
