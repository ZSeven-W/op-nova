//! Native zero-allocation high-speed 2D & 3D particle engine (`g.particles`).
//! Simulates up to 16,384 live particles across up to 32 named emitters in Rust
//! and packs 2D emitters directly into GPU batched `"rects"` commands in a single
//! FFI crossing (zero JS per-particle allocations).
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const MAX_EMITTERS: usize = 32;
pub const MAX_PARTICLES_TOTAL: usize = 16_384;

#[derive(Clone, Copy, Debug)]
struct Particle {
    x: f32,
    y: f32,
    z: f32,
    vx: f32,
    vy: f32,
    vz: f32,
    age: f32,
    life: f32,
    size0: f32,
    size1: f32,
}

#[derive(Clone, Debug)]
pub struct Emitter {
    pub is_3d: bool,
    pub max: usize,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub gx: f32,
    pub gy: f32,
    pub gz: f32,
    pub drag: f32,
    pub speed: f32,
    pub speed_var: f32,
    pub angle: f32,
    pub spread: f32,
    pub life: f32,
    pub life_var: f32,
    pub size: f32,
    pub size_end: f32,
    pub color: [u8; 4],
    pub color_end: [u8; 4],
    pub shape_circle: bool,
    pub rate: f32,
    rate_accum: f32,
    particles: Vec<Particle>,
}

fn num(v: &Value, k: &str, def: f32) -> f32 {
    v.get(k).and_then(Value::as_f64).map(|x| x as f32).filter(|x| x.is_finite()).unwrap_or(def)
}

fn parse_hex_rgba(s: &str, fallback: [u8; 4]) -> [u8; 4] {
    let h = s.trim().trim_start_matches('#');
    let hex = |a: usize, b: usize| u8::from_str_radix(&h[a..b], 16).ok();
    match h.len() {
        6 => match (hex(0, 2), hex(2, 4), hex(4, 6)) {
            (Some(r), Some(g), Some(b)) => [r, g, b, 255],
            _ => fallback,
        },
        8 => match (hex(0, 2), hex(2, 4), hex(4, 6), hex(6, 8)) {
            (Some(r), Some(g), Some(b), Some(a)) => [r, g, b, a],
            _ => fallback,
        },
        3 => {
            let d = |i: usize| u8::from_str_radix(&h[i..i + 1], 16).ok().map(|v| v * 17);
            match (d(0), d(1), d(2)) {
                (Some(r), Some(g), Some(b)) => [r, g, b, 255],
                _ => fallback,
            }
        }
        _ => fallback,
    }
}

fn rgba_hex(c: [u8; 4]) -> String {
    if c[3] == 255 {
        format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
    } else {
        format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3])
    }
}

fn lerp_rgba(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    let t = t.clamp(0., 1.);
    let m = |x: u8, y: u8| ((x as f32) + (y as f32 - x as f32) * t).round().clamp(0., 255.) as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2]), m(a[3], b[3])]
}

pub struct ParticleHub {
    emitters: BTreeMap<String, Emitter>,
    rng: u64,
}

impl Default for ParticleHub {
    fn default() -> Self {
        Self { emitters: BTreeMap::new(), rng: 0x9E37_79B9_7F4A_7C15 }
    }
}

impl ParticleHub {
    #[inline]
    fn rand01(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.rng >> 40) as u32) as f32 * (1.0 / 16777216.0)
    }

    pub fn total_alive(&self) -> usize {
        self.emitters.values().map(|e| e.particles.len()).sum()
    }

    pub fn create(&mut self, id: &str, cfg: &Value) -> String {
        let id = if id.is_empty() { "p0".to_owned() } else { id.to_owned() };
        if !self.emitters.contains_key(&id) && self.emitters.len() >= MAX_EMITTERS {
            return id;
        }
        let is_3d = cfg.get("mode").and_then(Value::as_str).is_some_and(|m| m.eq_ignore_ascii_case("3d"))
            || cfg.get("is3d").and_then(Value::as_bool).unwrap_or(false);
        let max =
            (num(cfg, "max", if is_3d { 256. } else { 2048. }) as usize).clamp(1, MAX_PARTICLES_TOTAL);
        let col0 = cfg
            .get("color")
            .and_then(Value::as_str)
            .map(|s| parse_hex_rgba(s, [255, 200, 90, 255]))
            .unwrap_or([255, 200, 90, 255]);
        let col1 = cfg
            .get("colorEnd")
            .and_then(Value::as_str)
            .map(|s| parse_hex_rgba(s, [col0[0], col0[1], col0[2], 0]))
            .unwrap_or([col0[0], col0[1], col0[2], 0]);
        let shape_circle = !cfg
            .get("shape")
            .and_then(Value::as_str)
            .is_some_and(|s| s.eq_ignore_ascii_case("rect") || s.eq_ignore_ascii_case("box"));
        let size = num(cfg, "size", if is_3d { 0.25 } else { 8. }).max(0.02);
        let emitter = Emitter {
            is_3d,
            max,
            x: num(cfg, "x", 0.),
            y: num(cfg, "y", 0.),
            z: num(cfg, "z", 0.),
            gx: num(cfg, "gx", 0.),
            gy: num(cfg, "gy", if is_3d { -9.8 } else { 240. }),
            gz: num(cfg, "gz", 0.),
            drag: num(cfg, "drag", 0.05).clamp(0., 20.),
            speed: num(cfg, "speed", if is_3d { 6. } else { 180. }).max(0.),
            speed_var: num(cfg, "speedVar", if is_3d { 2. } else { 60. }).max(0.),
            angle: num(cfg, "angle", -std::f32::consts::FRAC_PI_2),
            spread: num(cfg, "spread", std::f32::consts::TAU).clamp(0., std::f32::consts::TAU),
            life: num(cfg, "life", 0.9).max(0.05),
            life_var: num(cfg, "lifeVar", 0.25).max(0.),
            size,
            size_end: num(cfg, "sizeEnd", size * 0.2).max(0.),
            color: col0,
            color_end: col1,
            shape_circle,
            rate: num(cfg, "rate", 0.).clamp(0., 4000.),
            rate_accum: 0.,
            particles: Vec::with_capacity(max.min(2048)),
        };
        self.emitters.insert(id.clone(), emitter);
        let burst = num(cfg, "burst", 0.) as usize;
        if burst > 0 {
            self.emit(&id, burst, &Value::Null);
        }
        id
    }

    pub fn emit(&mut self, id: &str, count: usize, opts: &Value) -> usize {
        let total = self.total_alive();
        let avail_global = MAX_PARTICLES_TOTAL.saturating_sub(total);
        if avail_global == 0 || count == 0 {
            return 0;
        }
        let Some(e) = self.emitters.get(id) else { return 0 };
        let avail_local = e.max.saturating_sub(e.particles.len());
        let n = count.min(avail_local).min(avail_global);
        if n == 0 {
            return 0;
        }
        let ox = if opts.is_object() { num(opts, "x", e.x) } else { e.x };
        let oy = if opts.is_object() { num(opts, "y", e.y) } else { e.y };
        let oz = if opts.is_object() { num(opts, "z", e.z) } else { e.z };
        let speed = if opts.is_object() { num(opts, "speed", e.speed) } else { e.speed };
        let speed_var = e.speed_var;
        let angle = if opts.is_object() { num(opts, "angle", e.angle) } else { e.angle };
        let spread = if opts.is_object() { num(opts, "spread", e.spread) } else { e.spread };
        let life = e.life;
        let life_var = e.life_var;
        let size0 = if opts.is_object() { num(opts, "size", e.size) } else { e.size };
        let size1 = e.size_end;
        let is_3d = e.is_3d;

        let mut spawned = Vec::with_capacity(n);
        for _ in 0..n {
            let r1 = self.rand01();
            let r2 = self.rand01();
            let r3 = self.rand01();
            let r4 = self.rand01();
            let spd = (speed + (r1 * 2. - 1.) * speed_var).max(0.);
            let lf = (life + (r2 * 2. - 1.) * life_var).max(0.05);
            let (vx, vy, vz) = if is_3d {
                let theta = r3 * std::f32::consts::TAU;
                let cos_phi = 1. - r4 * (1. - (spread * 0.5).cos()).max(0.01);
                let sin_phi = (1. - cos_phi * cos_phi).max(0.).sqrt();
                (sin_phi * theta.cos() * spd, cos_phi * spd, sin_phi * theta.sin() * spd)
            } else {
                let a = angle + (r3 - 0.5) * spread;
                (a.cos() * spd, a.sin() * spd, 0.)
            };
            spawned.push(Particle { x: ox, y: oy, z: oz, vx, vy, vz, age: 0., life: lf, size0, size1 });
        }
        if let Some(em) = self.emitters.get_mut(id) {
            em.particles.extend(spawned);
        }
        n
    }

    pub fn step(&mut self, dt: f32, only_id: Option<&str>) {
        let dt = dt.clamp(1e-4, 0.05);
        let ids: Vec<String> = match only_id {
            Some(id) if !id.is_empty() => vec![id.to_owned()],
            _ => self.emitters.keys().cloned().collect(),
        };
        for id in ids {
            let to_spawn = if let Some(e) = self.emitters.get_mut(&id) {
                let drag_mul = (1. - e.drag * dt).max(0.);
                let (gx, gy, gz) = (e.gx * dt, e.gy * dt, e.gz * dt);
                let mut i = 0;
                while i < e.particles.len() {
                    let p = &mut e.particles[i];
                    p.age += dt;
                    if p.age >= p.life {
                        e.particles.swap_remove(i);
                        continue;
                    }
                    p.vx = (p.vx + gx) * drag_mul;
                    p.vy = (p.vy + gy) * drag_mul;
                    p.vz = (p.vz + gz) * drag_mul;
                    p.x += p.vx * dt;
                    p.y += p.vy * dt;
                    p.z += p.vz * dt;
                    i += 1;
                }
                if e.rate > 0. {
                    e.rate_accum += e.rate * dt;
                    let c = e.rate_accum.floor() as usize;
                    e.rate_accum -= c as f32;
                    c
                } else {
                    0
                }
            } else {
                0
            };
            if to_spawn > 0 {
                self.emit(&id, to_spawn, &Value::Null);
            }
        }
    }

    /// Pack an emitter's live 2D particles into up to 4 life-bucketed GPU `"rects"` batches
    /// directly inside `packed` & `commands` (zero JS overhead). Returns count drawn.
    pub fn pack_2d_draw(
        &self,
        id: &str,
        budget_left: usize,
        packed: &mut Vec<f32>,
        commands: &mut Vec<Value>,
        bytes: &mut usize,
    ) -> usize {
        let Some(e) = self.emitters.get(id) else { return 0 };
        if e.is_3d || e.particles.is_empty() || budget_left == 0 {
            return 0;
        }
        const BUCKETS: usize = 4;
        let cap = e.particles.len().min(budget_left);
        let mut buckets: [Vec<[f32; 5]>; BUCKETS] =
            std::array::from_fn(|_| Vec::with_capacity(cap / BUCKETS + 16));
        for p in e.particles.iter().take(cap) {
            let t = (p.age / p.life).clamp(0., 0.9999);
            let b = ((t * BUCKETS as f32) as usize).min(BUCKETS - 1);
            let sz = (p.size0 + (p.size1 - p.size0) * t).max(0.5);
            let half = sz * 0.5;
            let rad = if e.shape_circle { half } else { 0. };
            buckets[b].push([p.x - half, p.y - half, sz, sz, rad]);
        }
        let mut drawn = 0usize;
        for (bi, list) in buckets.iter().enumerate() {
            if list.is_empty() {
                continue;
            }
            let t = (bi as f32 + 0.5) / BUCKETS as f32;
            let col = rgba_hex(lerp_rgba(e.color, e.color_end, t));
            let start = packed.len();
            packed.reserve(list.len() * 5);
            for item in list {
                packed.extend_from_slice(item);
            }
            *bytes += 24 + col.len();
            commands.push(Value::Array(vec![
                Value::String("rects".into()),
                Value::from(start),
                Value::from(start + list.len() * 5),
                Value::String(col),
            ]));
            drawn += list.len();
        }
        drawn
    }

    /// Emit compact 3D primitive commands (`sphere` or `box`) for a 3D emitter.
    pub fn pack_3d_draw(
        &self,
        id: &str,
        budget_left: usize,
        commands: &mut Vec<Value>,
        bytes: &mut usize,
    ) -> usize {
        let Some(e) = self.emitters.get(id) else { return 0 };
        if !e.is_3d || e.particles.is_empty() || budget_left == 0 {
            return 0;
        }
        let cap = e.particles.len().min(budget_left).min(384);
        let mut drawn = 0usize;
        for p in e.particles.iter().take(cap) {
            let t = (p.age / p.life).clamp(0., 1.);
            let sz = (p.size0 + (p.size1 - p.size0) * t).max(0.02);
            let col = rgba_hex(lerp_rgba(e.color, e.color_end, t));
            let cmd = if e.shape_circle {
                json!(["sphere", p.x, p.y, p.z, sz * 0.5, col])
            } else {
                json!(["box", p.x, p.y, p.z, sz, sz, sz, col, 0, 0, 0])
            };
            *bytes += 44;
            commands.push(cmd);
            drawn += 1;
        }
        drawn
    }

    pub fn dispatch(&mut self, op: &str, args: &Value) -> Value {
        let id = args.get("id").and_then(Value::as_str).unwrap_or("");
        match op {
            "create" => json!(self.create(id, args)),
            "emit" => {
                let count = (num(args, "count", 16.) as usize).clamp(0, MAX_PARTICLES_TOTAL);
                json!(self.emit(id, count, args))
            }
            "setPos" => {
                if let Some(e) = self.emitters.get_mut(id) {
                    e.x = num(args, "x", e.x);
                    e.y = num(args, "y", e.y);
                    e.z = num(args, "z", e.z);
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "step" => {
                let dt = num(args, "dt", 1. / 60.);
                self.step(dt, if id.is_empty() { None } else { Some(id) });
                json!(self.total_alive())
            }
            "clear" => {
                if id.is_empty() {
                    self.emitters.clear();
                } else if let Some(e) = self.emitters.get_mut(id) {
                    e.particles.clear();
                }
                json!(true)
            }
            "stats" => {
                let alive = if id.is_empty() {
                    self.total_alive()
                } else {
                    self.emitters.get(id).map_or(0, |e| e.particles.len())
                };
                json!({ "alive": alive, "emitters": self.emitters.len() })
            }
            _ => Value::Null,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particles_2d_and_3d_simulate_pack_and_expire() {
        let mut hub = ParticleHub::default();
        hub.create(
            "sparks",
            &json!({"mode": "2d", "x": 100, "y": 200, "speed": 120, "life": 0.5, "burst": 64, "color": "#ffaa22", "colorEnd": "#ff220000"}),
        );
        hub.create(
            "smoke3d",
            &json!({"mode": "3d", "x": 0, "y": 1, "z": 0, "speed": 4, "life": 1.0, "burst": 12}),
        );
        assert_eq!(hub.total_alive(), 76);
        hub.step(0.1, None);
        let mut packed = Vec::new();
        let mut cmds = Vec::new();
        let mut bytes = 0usize;
        let d2 = hub.pack_2d_draw("sparks", 1024, &mut packed, &mut cmds, &mut bytes);
        assert_eq!(d2, 64);
        assert_eq!(packed.len(), 64 * 5);
        assert!(!cmds.is_empty());
        let d3 = hub.pack_3d_draw("smoke3d", 512, &mut cmds, &mut bytes);
        assert_eq!(d3, 12);
        for _ in 0..40 {
            hub.step(0.05, None);
        }
        assert_eq!(hub.total_alive(), 0);
    }

    #[test]
    #[ignore = "explicit release 10,000-particle simulation & GPU pack benchmark"]
    fn bench_particles_10k() {
        use std::time::Instant;
        let ticks = 180usize;
        let mut hub = ParticleHub::default();
        hub.create(
            "p10k",
            &json!({"mode": "2d", "max": 10000, "x": 640, "y": 360, "gy": 180, "speed": 220, "life": 6.0, "lifeVar": 0.0, "burst": 10000}),
        );
        let mut packed = Vec::with_capacity(10000 * 5);
        let mut cmds = Vec::with_capacity(16);
        let t0 = Instant::now();
        let mut drawn_total = 0usize;
        for _ in 0..ticks {
            hub.step(1. / 60., Some("p10k"));
            packed.clear();
            cmds.clear();
            let mut bytes = 0usize;
            drawn_total += hub.pack_2d_draw("p10k", 10000, &mut packed, &mut cmds, &mut bytes);
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        let checksum = hub.emitters.get("p10k").and_then(|e| e.particles.last()).map(|p| p.y).unwrap_or(0.);
        println!(
            "BENCH_PARTICLES_JSON {}",
            json!({
                "ticks": ticks,
                "particles": 10000,
                "total_ms": ms,
                "ms_per_tick": ms / ticks as f64,
                "tps": ticks as f64 / (ms / 1000.0),
                "drawn_total": drawn_total,
                "checksum": checksum
            })
        );
    }
}
