//! Map script world-space commands to one depth-tested Jian viewport.
use crate::art::{self, Media};
use crate::ui::program_ui::{color, number};
use anyhow::{Result, ensure};
use jian_ui::scene3d::{
    Camera3d, EulerRot, Finish3d, Mat4, Mesh3d, Object3d, PointLight3d, Quat, Reflectance3d, Scene3d,
    Sky3d, SurfaceOptics, Texture3d, Tonemap3d, Vec3, Wrap3d,
};
use serde_json::Value;
use std::{cell::RefCell, collections::BTreeMap, sync::OnceLock};

struct TerrainAsset {
    mesh: Mesh3d,
    cols: usize,
    rows: usize,
    cell: f32,
    ox: f32,
    oz: f32,
    heights: Vec<f32>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[u8; 4]>,
    water_y: f32,
}

impl TerrainAsset {
    fn sample(&self, wx: f32, wz: f32) -> (f32, Vec3, [f32; 3]) {
        let fx = ((wx - self.ox) / self.cell).clamp(0., (self.cols - 1) as f32);
        let fz = ((wz - self.oz) / self.cell).clamp(0., (self.rows - 1) as f32);
        let x0 = (fx.floor() as usize).min(self.cols - 1);
        let z0 = (fz.floor() as usize).min(self.rows - 1);
        let x1 = (x0 + 1).min(self.cols - 1);
        let z1 = (z0 + 1).min(self.rows - 1);
        let tx = fx - x0 as f32;
        let tz = fz - z0 as f32;
        let i00 = z0 * self.cols + x0;
        let i10 = z0 * self.cols + x1;
        let i01 = z1 * self.cols + x0;
        let i11 = z1 * self.cols + x1;
        let bilerp = |a: f32, b: f32, c: f32, d: f32| {
            let ab = a + (b - a) * tx;
            let cd = c + (d - c) * tx;
            ab + (cd - ab) * tz
        };
        let h = bilerp(self.heights[i00], self.heights[i10], self.heights[i01], self.heights[i11]);
        let n = Vec3::new(
            bilerp(self.normals[i00][0], self.normals[i10][0], self.normals[i01][0], self.normals[i11][0]),
            bilerp(self.normals[i00][1], self.normals[i10][1], self.normals[i01][1], self.normals[i11][1]),
            bilerp(self.normals[i00][2], self.normals[i10][2], self.normals[i01][2], self.normals[i11][2]),
        )
        .normalize_or_zero();
        let n = if n == Vec3::ZERO { Vec3::Y } else { n };
        let col = [
            bilerp(
                self.colors[i00][0] as f32,
                self.colors[i10][0] as f32,
                self.colors[i01][0] as f32,
                self.colors[i11][0] as f32,
            ),
            bilerp(
                self.colors[i00][1] as f32,
                self.colors[i10][1] as f32,
                self.colors[i01][1] as f32,
                self.colors[i11][1] as f32,
            ),
            bilerp(
                self.colors[i00][2] as f32,
                self.colors[i10][2] as f32,
                self.colors[i01][2] as f32,
                self.colors[i11][2] as f32,
            ),
        ];
        (h, n, col)
    }
}

struct GrassChunk {
    center: Vec3,
    radius: f32,
    near_mesh: Mesh3d,
    far_mesh: Option<Mesh3d>,
}

struct GrassFieldAsset {
    chunks: Vec<GrassChunk>,
    flowers: Vec<(Vec3, f32, Mesh3d)>,
}

type WaterCacheKey = (String, i32, i32, i32, i32, i32);

thread_local! {
    static TERRAINS: RefCell<BTreeMap<String, TerrainAsset>> = const { RefCell::new(BTreeMap::new()) };
    static GRASS_FIELDS: RefCell<BTreeMap<String, GrassFieldAsset>> = const { RefCell::new(BTreeMap::new()) };
    static WATER_CACHE: RefCell<BTreeMap<WaterCacheKey, Mesh3d>> = const { RefCell::new(BTreeMap::new()) };
}

fn tile_hash(ix: i32, iy: i32, period: i32, seed: u32) -> f32 {
    let x = ix.rem_euclid(period) as u32;
    let y = iy.rem_euclid(period) as u32;
    let mut h =
        x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

fn tile_noise(u: f32, v: f32, period: i32, seed: u32) -> f32 {
    let fx = u * period as f32;
    let fy = v * period as f32;
    let ix = fx.floor() as i32;
    let iy = fy.floor() as i32;
    let tx = fx - ix as f32;
    let ty = fy - iy as f32;
    let sx = tx * tx * (3. - 2. * tx);
    let sy = ty * ty * (3. - 2. * ty);
    let a = tile_hash(ix, iy, period, seed);
    let b = tile_hash(ix + 1, iy, period, seed);
    let c = tile_hash(ix, iy + 1, period, seed);
    let d = tile_hash(ix + 1, iy + 1, period, seed);
    let ab = a + (b - a) * sx;
    let cd = c + (d - c) * sx;
    ab + (cd - ab) * sy
}

/// Seamless 512x512 stylized painterly meadow/stone detail albedo + normal map for open-world terrain.
fn terrain_detail_textures() -> &'static (Texture3d, Texture3d) {
    static TEX: OnceLock<(Texture3d, Texture3d)> = OnceLock::new();
    TEX.get_or_init(|| {
        const S: usize = 512;
        let mut hmap = vec![0.0_f32; S * S];
        let mut albedo = vec![255u8; S * S * 4];
        for y in 0..S {
            let v = y as f32 / S as f32;
            for x in 0..S {
                let u = x as f32 / S as f32;
                let macro_n = tile_noise(u, v, 8, 11);
                let med_n = tile_noise(u, v, 24, 29);
                // Crisp directional painterly meadow brushwork + fine blade texture.
                let blade_a = tile_noise(u, v, 64, 53);
                let blade_b =
                    ((u * 22.0 + v * 5.0 + macro_n * 0.85) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                let fine = tile_noise(u, v, 112, 97);
                let h = macro_n * 0.30 + med_n * 0.28 + blade_a * 0.24 + blade_b * 0.09 + fine * 0.09;
                hmap[y * S + x] = h;
                let shade = 0.83 + h * 0.17;
                let warm = (blade_a - 0.5) * 0.075 + (fine - 0.5) * 0.03;
                let idx = (y * S + x) * 4;
                albedo[idx] = ((shade + warm).clamp(0.76, 1.0) * 255.0) as u8;
                albedo[idx + 1] = ((shade + warm * 0.55).clamp(0.79, 1.0) * 255.0) as u8;
                albedo[idx + 2] = ((shade - warm * 0.65).clamp(0.75, 1.0) * 255.0) as u8;
                albedo[idx + 3] = 255;
            }
        }
        let mut normal = vec![255u8; S * S * 4];
        for y in 0..S {
            let ym = (y + S - 1) % S;
            let yp = (y + 1) % S;
            for x in 0..S {
                let xm = (x + S - 1) % S;
                let xp = (x + 1) % S;
                let dx = (hmap[y * S + xm] - hmap[y * S + xp]) * 2.8;
                let dy = (hmap[ym * S + x] - hmap[yp * S + x]) * 2.8;
                let n = Vec3::new(dx, dy, 1.0).normalize_or_zero();
                let idx = (y * S + x) * 4;
                normal[idx] = ((n.x * 0.5 + 0.5).clamp(0., 1.) * 255.0) as u8;
                normal[idx + 1] = ((n.y * 0.5 + 0.5).clamp(0., 1.) * 255.0) as u8;
                normal[idx + 2] = ((n.z * 0.5 + 0.5).clamp(0., 1.) * 255.0) as u8;
                normal[idx + 3] = 255;
            }
        }
        (
            Texture3d::from_rgba8(S as u32, S as u32, albedo).expect("terrain albedo"),
            Texture3d::from_rgba8(S as u32, S as u32, normal).expect("terrain normal"),
        )
    })
}

/// High-frequency seamless 512x512 stylized water ripple normal map.
fn water_normal_texture() -> &'static Texture3d {
    static TEX: OnceLock<Texture3d> = OnceLock::new();
    TEX.get_or_init(|| {
        const S: usize = 512;
        let mut hmap = vec![0.0_f32; S * S];
        for y in 0..S {
            let v = y as f32 / S as f32;
            for x in 0..S {
                let u = x as f32 / S as f32;
                let n1 = tile_noise(u, v, 24, 211);
                let n2 = tile_noise(u, v, 48, 307);
                let n3 = tile_noise(u, v, 96, 419);
                let w1 = ((u * 34.0 + v * 12.0 + n1 * 1.2) * std::f32::consts::TAU).sin();
                let w2 = ((v * 40.0 - u * 16.0 + n2 * 1.0) * std::f32::consts::TAU).cos();
                hmap[y * S + x] = 0.5 + 0.16 * w1 + 0.12 * w2 + 0.08 * (n3 - 0.5);
            }
        }
        let mut normal = vec![255u8; S * S * 4];
        for y in 0..S {
            let ym = (y + S - 1) % S;
            let yp = (y + 1) % S;
            for x in 0..S {
                let xm = (x + S - 1) % S;
                let xp = (x + 1) % S;
                let dx = (hmap[y * S + xm] - hmap[y * S + xp]) * 1.75;
                let dy = (hmap[ym * S + x] - hmap[yp * S + x]) * 1.75;
                let n = Vec3::new(dx, dy, 1.0).normalize_or_zero();
                let idx = (y * S + x) * 4;
                normal[idx] = ((n.x * 0.5 + 0.5).clamp(0., 1.) * 255.0) as u8;
                normal[idx + 1] = ((n.y * 0.5 + 0.5).clamp(0., 1.) * 255.0) as u8;
                normal[idx + 2] = ((n.z * 0.5 + 0.5).clamp(0., 1.) * 255.0) as u8;
                normal[idx + 3] = 255;
            }
        }
        Texture3d::from_rgba8(S as u32, S as u32, normal).expect("water normal")
    })
}

/// 1x1 white cutout-flagged texture (`cutoff = 0.01`, `unlit = false`) so 3D grass blades
/// receive crisp sun shadows without casting noisy shadow acne or paying shadow-pass cost.
fn grass_no_cast_texture() -> &'static Texture3d {
    static TEX: OnceLock<Texture3d> = OnceLock::new();
    TEX.get_or_init(|| {
        let mut t = Texture3d::from_rgba8(1, 1, vec![255, 255, 255, 255]).expect("grass tex");
        t.cutoff = 0.01;
        t
    })
}

/// Soft Gaussian radial contact-shadow decal texture (alpha fades smoothly to 0 at rim).
fn decal_shadow_texture() -> &'static Texture3d {
    static TEX: OnceLock<Texture3d> = OnceLock::new();
    TEX.get_or_init(|| {
        const S: usize = 128;
        let mut px = vec![255u8; S * S * 4];
        for y in 0..S {
            let v = (y as f32 + 0.5) / S as f32 * 2.0 - 1.0;
            for x in 0..S {
                let u = (x as f32 + 0.5) / S as f32 * 2.0 - 1.0;
                let r2 = u * u + v * v;
                let a = if r2 >= 1.0 {
                    0.0
                } else {
                    (-r2 * 3.1).exp() * (1.0 - smoothstep(0.62, 1.0, r2.sqrt()))
                };
                let idx = (y * S + x) * 4;
                px[idx] = 255;
                px[idx + 1] = 255;
                px[idx + 2] = 255;
                px[idx + 3] = (a.clamp(0., 1.) * 255.0) as u8;
            }
        }
        let mut t = Texture3d::from_rgba8(S as u32, S as u32, px).expect("shadow decal");
        t.unlit = true;
        t.cutoff = 0.01;
        t.wrap = [Wrap3d::Clamp; 2];
        t
    })
}

/// Crisp glowing arcane compass-rune ground decal texture for Statues and Elemental domains.
fn decal_rune_texture() -> &'static Texture3d {
    static TEX: OnceLock<Texture3d> = OnceLock::new();
    TEX.get_or_init(|| {
        const S: usize = 256;
        let mut px = vec![0u8; S * S * 4];
        for y in 0..S {
            let v = (y as f32 + 0.5) / S as f32 * 2.0 - 1.0;
            for x in 0..S {
                let u = (x as f32 + 0.5) / S as f32 * 2.0 - 1.0;
                let r = (u * u + v * v).sqrt();
                let ang = v.atan2(u);
                // Delicate concentric arcane rings + subtle outer glow.
                let ring1 = (-((r - 0.88) / 0.018).powi(2)).exp();
                let ring2 = (-((r - 0.78) / 0.012).powi(2)).exp() * 0.72;
                let ring3 = (-((r - 0.48) / 0.014).powi(2)).exp() * 0.65;
                // 8-point compass ticks between ring1 & ring2.
                let tick_ang = ((ang * 8.0 / std::f32::consts::TAU).fract().abs() - 0.5).abs() * 2.0;
                let ticks =
                    if (0.77..=0.89).contains(&r) { smoothstep(0.86, 0.97, tick_ang) * 0.85 } else { 0.0 };
                // 4-point inner star diamond filaments.
                let star4 = (u.abs() + v.abs() - 0.48).abs();
                let star_line =
                    (-((star4) / 0.015).powi(2)).exp() * (1.0 - smoothstep(0.49, 0.53, r)) * 0.75;
                let halo = (-((r - 0.83) / 0.11).powi(2)).exp() * 0.24;
                let edge_fade = 1.0 - smoothstep(0.94, 1.0, r);
                let val = ((ring1 + ring2 + ring3 + ticks + star_line + halo) * edge_fade).clamp(0., 1.);
                let core = (ring1 * 0.7 + star_line * 0.5).clamp(0., 1.);
                let idx = (y * S + x) * 4;
                px[idx] = ((0.85 + 0.15 * core) * 255.0) as u8;
                px[idx + 1] = ((0.92 + 0.08 * core) * 255.0) as u8;
                px[idx + 2] = 255;
                px[idx + 3] = (val * 255.0) as u8;
            }
        }
        let mut t = Texture3d::from_rgba8(S as u32, S as u32, px).expect("rune decal");
        t.unlit = true;
        t.cutoff = 0.01;
        t.wrap = [Wrap3d::Clamp; 2];
        t
    })
}

/// Crisp radial elemental burst / scorch impact decal texture.
fn decal_scorch_texture() -> &'static Texture3d {
    static TEX: OnceLock<Texture3d> = OnceLock::new();
    TEX.get_or_init(|| {
        const S: usize = 128;
        let mut px = vec![0u8; S * S * 4];
        for y in 0..S {
            let v = (y as f32 + 0.5) / S as f32 * 2.0 - 1.0;
            for x in 0..S {
                let u = (x as f32 + 0.5) / S as f32 * 2.0 - 1.0;
                let r = (u * u + v * v).sqrt();
                let ang = v.atan2(u);
                let rays = ((ang * 6.0).sin() * 0.5 + 0.5).powf(2.0) * 0.45 + 0.55;
                let ring = (-((r - 0.62) / 0.12).powi(2)).exp() * rays;
                let core = (-r * r * 5.0).exp() * 0.7;
                let a = ((ring + core) * (1.0 - smoothstep(0.84, 1.0, r))).clamp(0., 1.);
                let idx = (y * S + x) * 4;
                px[idx] = 255;
                px[idx + 1] = 255;
                px[idx + 2] = 255;
                px[idx + 3] = (a * 255.0) as u8;
            }
        }
        let mut t = Texture3d::from_rgba8(S as u32, S as u32, px).expect("scorch decal");
        t.unlit = true;
        t.cutoff = 0.01;
        t.wrap = [Wrap3d::Clamp; 2];
        t
    })
}

/// Streaky anime energy-slash & ribbon texture (white-hot leading edge + feathered energy tail).
fn vfx_slash_texture() -> &'static Texture3d {
    static TEX: OnceLock<Texture3d> = OnceLock::new();
    TEX.get_or_init(|| {
        const W: usize = 256;
        const H: usize = 64;
        let mut px = vec![0u8; W * H * 4];
        for y in 0..H {
            let v = (y as f32 + 0.5) / H as f32; // 0=outer blade edge, 1=inner trailing edge
            for x in 0..W {
                let u = (x as f32 + 0.5) / W as f32; // 0..1 along arc
                let along = smoothstep(0.0, 0.26, u) * (1.0 - smoothstep(0.68, 1.0, u));
                let streak = tile_noise(u, v, 10, 77) * 0.55 + tile_noise(u, v, 24, 131) * 0.45;
                let blade_edge = (-((v - 0.14) / 0.11).powi(2)).exp();
                let body =
                    smoothstep(0.0, 0.12, v) * (1.0 - smoothstep(0.24, 0.94, v + (streak - 0.5) * 0.36));
                let alpha = (along * (blade_edge * 0.98 + body * 0.82)).clamp(0., 1.);
                let hot = (blade_edge * along).clamp(0., 1.);
                let idx = (y * W + x) * 4;
                px[idx] = ((0.76 + 0.24 * hot) * 255.0) as u8;
                px[idx + 1] = ((0.84 + 0.16 * hot) * 255.0) as u8;
                px[idx + 2] = 255;
                px[idx + 3] = (alpha * 255.0) as u8;
            }
        }
        let mut t = Texture3d::from_rgba8(W as u32, H as u32, px).expect("slash tex");
        t.unlit = true;
        t.cutoff = 0.01;
        t.wrap = [Wrap3d::Clamp; 2];
        t
    })
}

fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let u = t.clamp(0., 1.);
    [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u]
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0).max(1e-5)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Register a cached heightfield terrain mesh once from JS (`Float32Array` heights + optional RGBA colors).
/// Uses upward `+Y` winding, smooth central-difference normals, biome vertex colors (4th byte = 0 so
/// Jian's strand channel stays disabled), and curvature-based ambient occlusion.
#[allow(clippy::too_many_arguments)]
pub fn register_terrain(
    id: &str,
    cols: usize,
    rows: usize,
    cell: f32,
    ox: f32,
    oz: f32,
    heights: &[f32],
    colors: Option<&[[u8; 4]]>,
    water_y: f32,
) -> Result<()> {
    ensure!(
        !id.is_empty()
            && (2..=193).contains(&cols)
            && (2..=193).contains(&rows)
            && cell.is_finite()
            && cell > 0.01
            && ox.is_finite()
            && oz.is_finite()
            && heights.len() >= cols * rows,
        "invalid terrain parameters"
    );
    let n = cols * rows;
    let h_at = |x: usize, z: usize| -> f32 {
        let v = heights[z * cols + x];
        if v.is_finite() { v } else { 0. }
    };
    let mut positions = Vec::with_capacity(n);
    let mut normals = Vec::with_capacity(n);
    let mut uvs = Vec::with_capacity(n);
    let mut vcolors = Vec::with_capacity(n);
    let mut occlusion = Vec::with_capacity(n);
    let mut indices = Vec::with_capacity((cols - 1) * (rows - 1) * 6);
    let custom_colors = colors.filter(|c| c.len() >= n);

    for z in 0..rows {
        let zm = z.saturating_sub(1);
        let zp = (z + 1).min(rows - 1);
        for x in 0..cols {
            let xm = x.saturating_sub(1);
            let xp = (x + 1).min(cols - 1);
            let h = h_at(x, z);
            let wx = ox + x as f32 * cell;
            let wz = oz + z as f32 * cell;
            positions.push([wx, h, wz]);
            uvs.push([wx * 0.24, wz * 0.24]);

            let hl = h_at(xm, z);
            let hr = h_at(xp, z);
            let hu = h_at(x, zm);
            let hd = h_at(x, zp);
            let dx_span = if xm == xp { cell } else { (xp - xm) as f32 * cell };
            let dz_span = if zm == zp { cell } else { (zp - zm) as f32 * cell };
            let nrm = Vec3::new((hl - hr) / dx_span, 1.0, (hu - hd) / dz_span).normalize_or_zero();
            let nrm = if nrm == Vec3::ZERO { Vec3::Y } else { nrm };
            normals.push([nrm.x, nrm.y, nrm.z]);

            let avg = (hl + hr + hu + hd) * 0.25;
            let curv = (h - avg) / cell;
            let ao = (0.94 + curv * 0.32).clamp(0.72, 1.0);
            occlusion.push(ao);

            let rgba = if let Some(cc) = custom_colors {
                let c = cc[z * cols + x];
                // Keep 4th byte 0 (Jian treats color[3] as strand/fur density, not alpha).
                [c[0], c[1], c[2], 0]
            } else {
                let slope = 1. - nrm.y.clamp(0., 1.);
                let wave = ((wx * 0.10).sin() * (wz * 0.12).cos() + (wx * 0.042 - wz * 0.052).sin()) * 0.5;
                let meadow_a = [68., 146., 58.];
                let meadow_b = [110., 176., 66.];
                let sunlit_meadow = [134., 184., 74.];
                let highland = [114., 162., 76.];
                let sand = [194., 178., 132.];
                let bed = [56., 108., 118.];
                let cliff = [136., 132., 122.];
                let dark_rock = [86., 86., 84.];

                let mut rgb = lerp_rgb(meadow_a, meadow_b, 0.5 + wave * 0.5);
                let sun_patch = smoothstep(0.15, 0.78, (wx * 0.032 + wz * 0.028).sin() * 0.5 + 0.5);
                rgb = lerp_rgb(rgb, sunlit_meadow, sun_patch * 0.35);
                let high_t = smoothstep(water_y + 8., water_y + 20., h);
                rgb = lerp_rgb(rgb, highland, high_t * 0.5);

                let shore_t = 1. - smoothstep(water_y - 0.15, water_y + 0.42, h);
                rgb = lerp_rgb(rgb, sand, shore_t);
                let deep_t = 1. - smoothstep(water_y - 2.6, water_y - 0.25, h);
                rgb = lerp_rgb(rgb, bed, deep_t);

                let rock_t = smoothstep(0.15, 0.32, slope);
                let rock_col = lerp_rgb(cliff, dark_rock, smoothstep(0.32, 0.62, slope));
                rgb = lerp_rgb(rgb, rock_col, rock_t);

                [
                    rgb[0].clamp(0., 255.) as u8,
                    rgb[1].clamp(0., 255.) as u8,
                    rgb[2].clamp(0., 255.) as u8,
                    0,
                ]
            };
            vcolors.push(rgba);
        }
    }

    for z in 0..(rows - 1) {
        for x in 0..(cols - 1) {
            let a = (z * cols + x) as u32;
            let b = a + 1;
            let c = a + cols as u32;
            let d = c + 1;
            // Counter-clockwise from +Y so face normals point upward.
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    let stored_heights: Vec<f32> =
        heights[..n].iter().map(|&v| if v.is_finite() { v } else { 0. }).collect();
    let stored_normals = normals.clone();
    let stored_colors = vcolors.clone();
    let (detail_albedo, detail_normal) = terrain_detail_textures();
    let mesh = Mesh3d::new(positions, indices)
        .map_err(anyhow::Error::msg)?
        .with_normals(normals)
        .map_err(anyhow::Error::msg)?
        .with_uvs(uvs)
        .map_err(anyhow::Error::msg)?
        .with_texture(detail_albedo.clone())
        .map_err(anyhow::Error::msg)?
        .with_colors(vcolors)
        .map_err(anyhow::Error::msg)?
        .with_occlusion(occlusion)
        .map_err(anyhow::Error::msg)?
        .with_finish(Finish3d {
            metallic: 0.0,
            roughness: 0.88,
            emission: 0.0,
            opacity: 1.0,
            normal_scale: 0.46,
            normal_map: Some(detail_normal.clone()),
        })
        .map_err(anyhow::Error::msg)?
        .with_reflectance(Reflectance3d { specular: 0.22, ..Default::default() })
        .map_err(anyhow::Error::msg)?;

    TERRAINS.with_borrow_mut(|map| {
        if map.len() >= 16 && !map.contains_key(id) {
            map.clear();
        }
        map.insert(
            id.to_owned(),
            TerrainAsset {
                mesh,
                cols,
                rows,
                cell,
                ox,
                oz,
                heights: stored_heights,
                normals: stored_normals,
                colors: stored_colors,
                water_y,
            },
        );
    });
    WATER_CACHE.with_borrow_mut(|c| c.clear());
    Ok(())
}

fn terrain_mesh(id: &str) -> Option<Mesh3d> {
    TERRAINS.with_borrow(|map| map.get(id).map(|t| t.mesh.clone()))
}

fn hash_u32(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x & 0x00ff_ffff) as f32 / 16_777_215.0
}

/// Register a chunked frustum-culled 3D stylized meadow grass & cross-card wildflower field
/// directly baked from a registered heightfield terrain.
#[allow(clippy::too_many_arguments)]
pub fn register_grass(
    id: &str,
    terrain_id: &str,
    seed: u32,
    density: f32,
    min_h: f32,
    max_h: f32,
    blade_w: f32,
    radius_limit: f32,
) -> Result<()> {
    ensure!(!id.is_empty() && !terrain_id.is_empty(), "invalid grass field id");
    let grass_tex = grass_no_cast_texture().clone();
    let asset = TERRAINS.with_borrow(|map| -> Result<GrassFieldAsset> {
        let terr = map.get(terrain_id).ok_or_else(|| anyhow::anyhow!("unknown terrain '{terrain_id}'"))?;
        let world_w = (terr.cols - 1) as f32 * terr.cell;
        let world_d = (terr.rows - 1) as f32 * terr.cell;
        let chunk_sz = 14.0_f32;
        let c_cols = (world_w / chunk_sz).ceil().max(1.) as usize;
        let c_rows = (world_d / chunk_sz).ceil().max(1.) as usize;
        let dens = density.clamp(2.0, 28.0);
        let h_lo = min_h.clamp(0.12, 0.80);
        let h_hi = max_h.clamp(h_lo + 0.04, 1.15);
        let bw = blade_w.clamp(0.025, 0.14);
        let r_lim = radius_limit.clamp(24.0, 120.0);
        let wind_dir = Vec3::new(0.84, 0.0, 0.54).normalize();

        let mut chunks = Vec::new();
        let mut flowers = Vec::new();
        let flower_palettes: [[u8; 3]; 4] = [
            [255, 246, 210], // warm meadow daisy cream-gold
            [132, 206, 255], // sky aster
            [255, 214, 78],  // buttercup gold
            [248, 174, 210], // soft windwheel blossom
        ];

        for cz in 0..c_rows {
            for cx in 0..c_cols {
                let x0 = terr.ox + cx as f32 * chunk_sz;
                let z0 = terr.oz + cz as f32 * chunk_sz;
                let mid_x = x0 + chunk_sz * 0.5;
                let mid_z = z0 + chunk_sz * 0.5;
                if mid_x * mid_x + mid_z * mid_z > (r_lim + chunk_sz).powi(2) {
                    continue;
                }
                let mut pos_near = Vec::new();
                let mut nrm_near = Vec::new();
                let mut uv_near = Vec::new();
                let mut col_near = Vec::new();
                let mut idx_near = Vec::new();

                let mut pos_far = Vec::new();
                let mut nrm_far = Vec::new();
                let mut uv_far = Vec::new();
                let mut col_far = Vec::new();
                let mut idx_far = Vec::new();

                let mut f_pos = Vec::new();
                let mut f_nrm = Vec::new();
                let mut f_uv = Vec::new();
                let mut f_col = Vec::new();
                let mut f_idx = Vec::new();

                let mut min_y = f32::INFINITY;
                let mut max_y = f32::NEG_INFINITY;

                let blades_per_chunk = ((chunk_sz * chunk_sz * dens) as usize).clamp(40, 3400);
                for b in 0..blades_per_chunk {
                    let s0 = seed
                        .wrapping_mul(2_654_435_761)
                        .wrapping_add((cx as u32).wrapping_mul(73_856_093))
                        .wrapping_add((cz as u32).wrapping_mul(19_349_663))
                        .wrapping_add((b as u32).wrapping_mul(83_492_791));
                    let rx = hash_u32(s0);
                    let rz = hash_u32(s0.wrapping_add(1));
                    let wx = x0 + rx * chunk_sz;
                    let wz = z0 + rz * chunk_sz;
                    if wx * wx + wz * wz > r_lim * r_lim {
                        continue;
                    }
                    let (gy, gn, gcol) = terr.sample(wx, wz);
                    // Only grow on lush green meadow above shore & gentler slopes (strictly skips stone plazas, paths, sand & cliffs!).
                    if gy < terr.water_y + 0.45 || gn.y < 0.80 {
                        continue;
                    }
                    if gcol[1] < gcol[0] * 1.11 || gcol[1] < gcol[2] * 1.18 || gcol[1] < 92.0 {
                        continue;
                    }
                    min_y = min_y.min(gy);
                    max_y = max_y.max(gy + h_hi);

                    let r_h = hash_u32(s0.wrapping_add(2));
                    let r_a = hash_u32(s0.wrapping_add(3)) * std::f32::consts::TAU;
                    let bh = h_lo + r_h * (h_hi - h_lo);
                    // Subtle meadow wind wave patch brightening blade tips across rolling swells.
                    let gust = ((wx * 0.16 + wz * 0.11).sin() * 0.5 + 0.5).max(0.0).powf(1.5);
                    let lean_amt = bh * (0.28 + gust * 0.24);
                    let (sa, ca) = r_a.sin_cos();
                    let side = Vec3::new(ca, 0.0, sa) * bw;
                    let lean = wind_dir * lean_amt + Vec3::new(-sa, 0.0, ca) * (bh * 0.12);

                    let root_rgb = [
                        (gcol[0] * 0.90).clamp(0., 255.) as u8,
                        (gcol[1] * 0.92).clamp(0., 255.) as u8,
                        (gcol[2] * 0.88).clamp(0., 255.) as u8,
                        0,
                    ];
                    let tip_boost = 1.0 + gust * 0.10;
                    let tip_rgb = [
                        (gcol[0] * 1.18 * tip_boost).clamp(0., 255.) as u8,
                        (gcol[1] * 1.14 * tip_boost).clamp(0., 255.) as u8,
                        (gcol[2] * 0.85 * tip_boost).clamp(0., 255.) as u8,
                        0,
                    ];
                    let mid_rgb = [
                        ((root_rgb[0] as f32 + tip_rgb[0] as f32) * 0.5) as u8,
                        ((root_rgb[1] as f32 + tip_rgb[1] as f32) * 0.5) as u8,
                        ((root_rgb[2] as f32 + tip_rgb[2] as f32) * 0.5) as u8,
                        0,
                    ];
                    let gn_arr = [gn.x, gn.y, gn.z];

                    // Near LOD: curved 2-segment tapered blade (5 verts, 3 tris).
                    let v0 = pos_near.len() as u32;
                    let p_base = Vec3::new(wx, gy - 0.03, wz);
                    let p_mid = p_base + Vec3::new(0., bh * 0.52, 0.) + lean * 0.36;
                    let p_tip = p_base + Vec3::new(0., bh, 0.) + lean;
                    pos_near.extend_from_slice(&[
                        (p_base - side).to_array(),
                        (p_base + side).to_array(),
                        (p_mid - side * 0.55).to_array(),
                        (p_mid + side * 0.55).to_array(),
                        p_tip.to_array(),
                    ]);
                    nrm_near.extend_from_slice(&[gn_arr; 5]);
                    uv_near.extend_from_slice(&[[0., 0.], [1., 0.], [0.2, 0.5], [0.8, 0.5], [0.5, 1.]]);
                    col_near.extend_from_slice(&[root_rgb, root_rgb, mid_rgb, mid_rgb, tip_rgb]);
                    idx_near.extend_from_slice(&[
                        v0,
                        v0 + 1,
                        v0 + 2, //
                        v0 + 1,
                        v0 + 3,
                        v0 + 2, //
                        v0 + 2,
                        v0 + 3,
                        v0 + 4,
                    ]);

                    // Far LOD: keep 1/4 of blades, wider single-triangle tuft.
                    if (b & 3) == 0 {
                        let fv0 = pos_far.len() as u32;
                        let wide = side * 2.1;
                        pos_far.extend_from_slice(&[
                            (p_base - wide).to_array(),
                            (p_base + wide).to_array(),
                            (p_tip + Vec3::new(0., bh * 0.08, 0.)).to_array(),
                        ]);
                        nrm_far.extend_from_slice(&[gn_arr; 3]);
                        uv_far.extend_from_slice(&[[0., 0.], [1., 0.], [0.5, 1.]]);
                        col_far.extend_from_slice(&[root_rgb, root_rgb, tip_rgb]);
                        idx_far.extend_from_slice(&[fv0, fv0 + 1, fv0 + 2]);
                    }
                }

                // Organic wildflower clusters (cross-card blossoms, 2–3 clumps per grassy chunk).
                let clump_count = 2 + ((cx + cz) % 2);
                for cl in 0..clump_count {
                    let cs = seed
                        .wrapping_mul(1_597_334_677)
                        .wrapping_add((cx as u32).wrapping_mul(31_337))
                        .wrapping_add((cz as u32).wrapping_mul(91_813))
                        .wrapping_add((cl as u32).wrapping_mul(4_999));
                    let fcx = x0 + hash_u32(cs) * chunk_sz;
                    let fcz = z0 + hash_u32(cs.wrapping_add(1)) * chunk_sz;
                    if fcx * fcx + fcz * fcz > (r_lim * 0.85).powi(2) {
                        continue;
                    }
                    let (fgy, fgn, fgcol) = terr.sample(fcx, fcz);
                    if fgy < terr.water_y + 0.55
                        || fgn.y < 0.84
                        || fgcol[1] < fgcol[0] * 1.12
                        || fgcol[1] < fgcol[2] * 1.18
                    {
                        continue;
                    }
                    let pal = flower_palettes[(cs as usize) % flower_palettes.len()];
                    let stem_col = [84u8, 146, 62, 0];
                    let petal_col = [pal[0], pal[1], pal[2], 0];
                    let petals_in_clump = 5 + ((cs >> 3) % 4) as usize;
                    for fp in 0..petals_in_clump {
                        let ps = cs.wrapping_add((fp as u32).wrapping_mul(7919).wrapping_add(17));
                        let ang = hash_u32(ps) * std::f32::consts::TAU;
                        let rad = 0.22 + hash_u32(ps.wrapping_add(1)) * 0.95;
                        let fx = fcx + ang.cos() * rad;
                        let fz = fcz + ang.sin() * rad;
                        let (fy, fnrm, _) = terr.sample(fx, fz);
                        if fy < terr.water_y + 0.45 {
                            continue;
                        }
                        let fh = 0.14 + hash_u32(ps.wrapping_add(2)) * 0.11;
                        let fw = 0.052 + hash_u32(ps.wrapping_add(3)) * 0.028;
                        let fn_arr = [fnrm.x, fnrm.y, fnrm.z];
                        // Two crossed blossom cards forming a delicate star wildflower.
                        for rot_i in 0..2 {
                            let a = ang + rot_i as f32 * std::f32::consts::FRAC_PI_2;
                            let d = Vec3::new(a.cos(), 0., a.sin()) * fw;
                            let base = Vec3::new(fx, fy - 0.02, fz);
                            let mid = base + Vec3::new(0., fh * 0.68, 0.);
                            let top = base + Vec3::new(0., fh * 1.05, 0.);
                            let v = f_pos.len() as u32;
                            f_pos.extend_from_slice(&[
                                (base - d * 0.25).to_array(),
                                (base + d * 0.25).to_array(),
                                (mid - d).to_array(),
                                (mid + d).to_array(),
                                top.to_array(),
                            ]);
                            f_nrm.extend_from_slice(&[fn_arr; 5]);
                            f_uv.extend_from_slice(&[[0., 0.], [1., 0.], [0., 0.7], [1., 0.7], [0.5, 1.]]);
                            f_col.extend_from_slice(&[stem_col, stem_col, petal_col, petal_col, petal_col]);
                            f_idx.extend_from_slice(&[
                                v,
                                v + 1,
                                v + 2, //
                                v + 1,
                                v + 3,
                                v + 2, //
                                v + 2,
                                v + 3,
                                v + 4,
                            ]);
                        }
                    }
                }

                if !idx_near.is_empty() {
                    let cy = (min_y + max_y) * 0.5;
                    let radius = (chunk_sz * 0.75).hypot((max_y - min_y) * 0.5);
                    let make_mesh = |pos, nrm, uv, col, idx| -> Result<Mesh3d> {
                        Mesh3d::new(pos, idx)
                            .map_err(anyhow::Error::msg)?
                            .with_normals(nrm)
                            .map_err(anyhow::Error::msg)?
                            .with_uvs(uv)
                            .map_err(anyhow::Error::msg)?
                            .with_texture(grass_tex.clone())
                            .map_err(anyhow::Error::msg)?
                            .with_colors(col)
                            .map_err(anyhow::Error::msg)?
                            .with_finish(Finish3d {
                                metallic: 0.0,
                                roughness: 0.78,
                                emission: 0.0,
                                opacity: 1.0,
                                normal_scale: 0.0,
                                normal_map: None,
                            })
                            .map_err(anyhow::Error::msg)?
                            .with_reflectance(Reflectance3d {
                                specular: 0.16,
                                sheen: 0.65,
                                sheen_roughness: 0.55,
                                ..Default::default()
                            })
                            .map_err(anyhow::Error::msg)
                    };
                    let near_mesh = make_mesh(pos_near, nrm_near, uv_near, col_near, idx_near)?;
                    let far_mesh = if !idx_far.is_empty() {
                        Some(make_mesh(pos_far, nrm_far, uv_far, col_far, idx_far)?)
                    } else {
                        None
                    };
                    chunks.push(GrassChunk {
                        center: Vec3::new(mid_x, cy, mid_z),
                        radius,
                        near_mesh,
                        far_mesh,
                    });
                }
                if !f_idx.is_empty() {
                    let cy = (min_y + max_y) * 0.5;
                    let radius = (chunk_sz * 0.75).hypot((max_y - min_y) * 0.5);
                    let fm = Mesh3d::new(f_pos, f_idx)
                        .map_err(anyhow::Error::msg)?
                        .with_normals(f_nrm)
                        .map_err(anyhow::Error::msg)?
                        .with_uvs(f_uv)
                        .map_err(anyhow::Error::msg)?
                        .with_texture(grass_tex.clone())
                        .map_err(anyhow::Error::msg)?
                        .with_colors(f_col)
                        .map_err(anyhow::Error::msg)?
                        .with_finish(Finish3d {
                            metallic: 0.0,
                            roughness: 0.72,
                            emission: 0.04,
                            opacity: 1.0,
                            normal_scale: 0.0,
                            normal_map: None,
                        })
                        .map_err(anyhow::Error::msg)?
                        .with_reflectance(Reflectance3d {
                            specular: 0.18,
                            sheen: 0.50,
                            ..Default::default()
                        })
                        .map_err(anyhow::Error::msg)?;
                    flowers.push((Vec3::new(mid_x, cy, mid_z), radius, fm));
                }
            }
        }
        Ok(GrassFieldAsset { chunks, flowers })
    })?;

    GRASS_FIELDS.with_borrow_mut(|map| {
        if map.len() >= 8 && !map.contains_key(id) {
            map.clear();
        }
        map.insert(id.to_owned(), asset);
    });
    Ok(())
}

/// Depth-aware stylized lake water cached per basin coordinates so water never rebuilds on CPU
/// every frame, renders with `SurfaceOptics::Standard` (true sky reflection + crisp sun sparkles),
/// and feathers smoothly to zero alpha along the shoreline with animated-feel foam bands.
fn water_mesh(center: Vec3, w: f32, d: f32, opacity: f32, terrain_id: Option<&str>) -> Result<Mesh3d> {
    let tid = terrain_id.unwrap_or("").to_owned();
    let key: WaterCacheKey = (
        tid.clone(),
        (center.x * 10.).round() as i32,
        (center.y * 100.).round() as i32,
        (center.z * 10.).round() as i32,
        (w * 10.).round() as i32,
        (d * 10.).round() as i32,
    );
    if let Some(cached) = WATER_CACHE.with_borrow(|c| c.get(&key).cloned()) {
        return Ok(cached);
    }

    const SEG: usize = 36;
    let cols = SEG + 1;
    let n = cols * cols;
    let mut positions = Vec::with_capacity(n);
    let mut normals = Vec::with_capacity(n);
    let mut uvs = Vec::with_capacity(n);
    let mut colors = Vec::with_capacity(n);
    let mut indices = Vec::with_capacity(SEG * SEG * 6);

    const TEX_S: usize = 384;
    let mut shore_rgba = vec![255u8; TEX_S * TEX_S * 4];
    let shallow_rgb = [134.0_f32, 232.0, 224.0];
    let mid_rgb = [46.0_f32, 168.0, 206.0];
    let deep_rgb = [24.0_f32, 88.0, 146.0];

    let sample_depth = |wx: f32, wz: f32| -> Option<f32> {
        TERRAINS.with_borrow(|map| {
            let terr = if !tid.is_empty() { map.get(&tid) } else { map.values().next() }?;
            let (gh, _, _) = terr.sample(wx, wz);
            Some(center.y - gh)
        })
    };

    for ty in 0..TEX_S {
        let v = (ty as f32 + 0.5) / TEX_S as f32;
        let wz = center.z + (v - 0.5) * d;
        for tx in 0..TEX_S {
            let u = (tx as f32 + 0.5) / TEX_S as f32;
            let wx = center.x + (u - 0.5) * w;
            let depth = sample_depth(wx, wz).unwrap_or(2.2);
            let nz = tile_noise(u, v, 24, 613) * 0.65 + tile_noise(u, v, 56, 827) * 0.35;
            let caustic_w = ((u * 28.0 + v * 12.0 + nz * 1.4) * std::f32::consts::TAU).sin()
                + ((v * 32.0 - u * 14.0 + nz * 1.2) * std::f32::consts::TAU).cos();
            let caustic = (1.0 - (caustic_w * 0.5).abs().min(1.0)).powf(3.8) * smoothstep(2.2, 0.25, depth);

            let mut rgb = lerp_rgb(shallow_rgb, mid_rgb, smoothstep(0.0, 1.35, depth));
            rgb = lerp_rgb(rgb, deep_rgb, smoothstep(1.35, 3.8, depth));
            rgb = lerp_rgb(rgb, [225., 250., 255.], caustic * 0.24);

            // Rich noisy white shoreline surf collar + secondary advancing foam wave around banks & central islet.
            let d_jit = depth + (nz - 0.5) * 0.22;
            let edge_foam = (1.0 - smoothstep(0.06, 0.52, d_jit)) * smoothstep(-0.10, 0.05, d_jit);
            let wave_ring = smoothstep(0.68, 0.92, (depth * 9.5 + nz * 3.8).sin())
                * (1.0 - smoothstep(0.28, 1.15, depth))
                * smoothstep(0.10, 0.26, depth);
            let foam = (edge_foam * 0.88 + wave_ring * 0.56).clamp(0., 1.);
            rgb = lerp_rgb(rgb, [246., 252., 255.], foam);

            // Feathered shoreline alpha fade (soft surf kiss on beach + wet bank).
            let base_alpha = (0.34 + 0.62 * (1.0 - (-depth.max(0.) * 0.95).exp())).clamp(0., 0.95);
            let shore_fade = smoothstep(-0.04, 0.30, d_jit);
            let a = (base_alpha * shore_fade).max(edge_foam * 0.72).clamp(0., 1.);

            let idx = (ty * TEX_S + tx) * 4;
            shore_rgba[idx] = rgb[0].clamp(0., 255.) as u8;
            shore_rgba[idx + 1] = rgb[1].clamp(0., 255.) as u8;
            shore_rgba[idx + 2] = rgb[2].clamp(0., 255.) as u8;
            shore_rgba[idx + 3] = (a * 255.0) as u8;
        }
    }
    let mut water_tex = Texture3d::from_rgba8(TEX_S as u32, TEX_S as u32, shore_rgba).expect("water tex");
    water_tex.cutoff = 0.01;
    water_tex.wrap = [Wrap3d::Clamp; 2];

    for iz in 0..cols {
        let vz = iz as f32 / SEG as f32;
        let lz = (vz - 0.5) * d;
        for ix in 0..cols {
            let vx = ix as f32 / SEG as f32;
            let lx = (vx - 0.5) * w;
            let wx = center.x + lx;
            let wz = center.z + lz;
            let depth = sample_depth(wx, wz).unwrap_or(2.2);
            let swell = ((lx * 0.26 + lz * 0.18).sin() * 0.5 + (lz * 0.22 - lx * 0.14).cos() * 0.5)
                * 0.022
                * smoothstep(0.0, 0.9, depth);
            positions.push([lx, swell, lz]);
            normals.push([0., 1., 0.]);
            uvs.push([vx, vz]);
            colors.push([255, 255, 255, 0]);
        }
    }
    for iz in 0..SEG {
        for ix in 0..SEG {
            let a = (iz * cols + ix) as u32;
            let b = a + 1;
            let c = a + cols as u32;
            let d_idx = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d_idx]);
        }
    }

    let water_normal = water_normal_texture();
    let mesh = Mesh3d::new(positions, indices)
        .map_err(anyhow::Error::msg)?
        .with_normals(normals)
        .map_err(anyhow::Error::msg)?
        .with_uvs(uvs)
        .map_err(anyhow::Error::msg)?
        .with_texture(water_tex)
        .map_err(anyhow::Error::msg)?
        .with_colors(colors)
        .map_err(anyhow::Error::msg)?
        .with_finish(Finish3d {
            metallic: 0.04,
            roughness: 0.08,
            emission: 0.02,
            opacity: opacity.clamp(0.35, 0.96),
            normal_scale: 0.34,
            normal_map: Some(water_normal.clone()),
        })
        .map_err(anyhow::Error::msg)?
        .with_reflectance(Reflectance3d {
            specular: 0.95,
            clearcoat: 0.86,
            coat_roughness: 0.06,
            ..Default::default()
        })
        .map_err(anyhow::Error::msg)?
        .with_optics(SurfaceOptics::Standard);

    WATER_CACHE.with_borrow_mut(|c| {
        if c.len() >= 16 {
            c.clear();
        }
        c.insert(key, mesh.clone());
    });
    Ok(mesh)
}

/// Tapered 3D anime crescent blade-arc slash mesh (`span` radians, razor-tapered ends).
fn slash_mesh(r: f32, span: f32, width: f32, opacity: f32) -> Result<Mesh3d> {
    const SEG: usize = 24;
    let span = span.clamp(0.25, std::f32::consts::TAU);
    let r_out = r.max(0.15);
    let w_max = width.clamp(0.04, r_out * 0.92);
    let mut pos = Vec::with_capacity((SEG + 1) * 2);
    let mut nrm = Vec::with_capacity((SEG + 1) * 2);
    let mut uvs = Vec::with_capacity((SEG + 1) * 2);
    let mut idx = Vec::with_capacity(SEG * 6);
    for i in 0..=SEG {
        let u = i as f32 / SEG as f32;
        let ang = (u - 0.5) * span;
        let taper = (u * std::f32::consts::PI).sin().max(0.0).powf(0.65);
        let r_in = (r_out - w_max * taper).max(0.02);
        let (s, c) = ang.sin_cos();
        // Slight upward sweep along the blade arc for dynamic anime feel.
        let y_lift = (u - 0.5) * w_max * 0.25;
        pos.push([c * r_out, y_lift, s * r_out]);
        nrm.push([0., 1., 0.]);
        uvs.push([u, 0.]);
        pos.push([c * r_in, y_lift * 0.4, s * r_in]);
        nrm.push([0., 1., 0.]);
        uvs.push([u, 1.]);
    }
    for i in 0..SEG {
        let a = (i * 2) as u32;
        idx.extend_from_slice(&[a, a + 2, a + 1, a + 1, a + 2, a + 3]);
    }
    Mesh3d::new(pos, idx)
        .map_err(anyhow::Error::msg)?
        .with_normals(nrm)
        .map_err(anyhow::Error::msg)?
        .with_uvs(uvs)
        .map_err(anyhow::Error::msg)?
        .with_texture(vfx_slash_texture().clone())
        .map_err(anyhow::Error::msg)?
        .with_finish(Finish3d {
            metallic: 0.0,
            roughness: 0.5,
            emission: 1.0,
            opacity: opacity.clamp(0.05, 0.98),
            normal_scale: 0.0,
            normal_map: None,
        })
        .map_err(anyhow::Error::msg)
}

/// Sleek helical rising energy / wind current ribbon mesh.
fn ribbon_mesh(r: f32, height: f32, turns: f32, width: f32, phase: f32, opacity: f32) -> Result<Mesh3d> {
    const SEG: usize = 72;
    let r = r.max(0.08);
    let h = height.max(0.15);
    let turns = turns.clamp(0.25, 4.0);
    let half_w = width.clamp(0.02, 1.5) * 0.5;
    let mut pos = Vec::with_capacity((SEG + 1) * 2);
    let mut nrm = Vec::with_capacity((SEG + 1) * 2);
    let mut uvs = Vec::with_capacity((SEG + 1) * 2);
    let mut idx = Vec::with_capacity(SEG * 6);
    for i in 0..=SEG {
        let u = i as f32 / SEG as f32;
        let ang = phase + u * turns * std::f32::consts::TAU;
        let taper = (u * std::f32::consts::PI).sin().max(0.0).powf(1.65);
        let rad = r * (0.78 + 0.34 * u);
        let (s, c) = ang.sin_cos();
        let y = u * h;
        let hw = half_w * taper;
        pos.push([c * rad, y + hw, s * rad]);
        nrm.push([c, 0.25, s]);
        uvs.push([u, 0.]);
        pos.push([c * rad, y - hw, s * rad]);
        nrm.push([c, 0.25, s]);
        uvs.push([u, 1.]);
    }
    for i in 0..SEG {
        let a = (i * 2) as u32;
        idx.extend_from_slice(&[a, a + 2, a + 1, a + 1, a + 2, a + 3]);
    }
    Mesh3d::new(pos, idx)
        .map_err(anyhow::Error::msg)?
        .with_normals(nrm)
        .map_err(anyhow::Error::msg)?
        .with_uvs(uvs)
        .map_err(anyhow::Error::msg)?
        .with_texture(vfx_slash_texture().clone())
        .map_err(anyhow::Error::msg)?
        .with_finish(Finish3d {
            metallic: 0.0,
            roughness: 0.5,
            emission: 1.0,
            opacity: opacity.clamp(0.05, 0.98),
            normal_scale: 0.0,
            normal_map: None,
        })
        .map_err(anyhow::Error::msg)
}

/// Terrain-conforming ground decal mesh (contact shadows, rotating arcane runes, elemental scorch).
fn decal_mesh(
    center: Vec3,
    r: f32,
    rot: f32,
    kind: &str,
    opacity: f32,
    terrain_id: Option<&str>,
) -> Result<Mesh3d> {
    let seg: usize = if r > 1.5 { 10 } else { 4 };
    let cols = seg + 1;
    let r = r.max(0.08);
    let (sr, cr) = rot.sin_cos();
    let tid = terrain_id.unwrap_or("");
    let mut pos = Vec::with_capacity(cols * cols);
    let mut nrm = Vec::with_capacity(cols * cols);
    let mut uvs = Vec::with_capacity(cols * cols);
    let mut idx = Vec::with_capacity(seg * seg * 6);
    let lift = if kind == "shadow" { 0.045 } else { 0.065 };

    for iz in 0..cols {
        let vz = iz as f32 / seg as f32;
        let lz = (vz * 2.0 - 1.0) * r;
        for ix in 0..cols {
            let vx = ix as f32 / seg as f32;
            let lx = (vx * 2.0 - 1.0) * r;
            let rx = lx * cr - lz * sr;
            let rz = lx * sr + lz * cr;
            let wx = center.x + rx;
            let wz = center.z + rz;
            let (wy, wn) = TERRAINS
                .with_borrow(|map| {
                    let terr = if !tid.is_empty() { map.get(tid) } else { map.values().next() }?;
                    let (h, n, _) = terr.sample(wx, wz);
                    Some((h + lift, n))
                })
                .unwrap_or((center.y + lift, Vec3::Y));
            pos.push([wx, wy, wz]);
            nrm.push([wn.x, wn.y, wn.z]);
            uvs.push([vx, vz]);
        }
    }
    for iz in 0..seg {
        for ix in 0..seg {
            let a = (iz * cols + ix) as u32;
            let b = a + 1;
            let c = a + cols as u32;
            let d = c + 1;
            idx.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    let tex = match kind {
        "rune" => decal_rune_texture().clone(),
        "scorch" => decal_scorch_texture().clone(),
        _ => decal_shadow_texture().clone(),
    };
    Mesh3d::new(pos, idx)
        .map_err(anyhow::Error::msg)?
        .with_normals(nrm)
        .map_err(anyhow::Error::msg)?
        .with_uvs(uvs)
        .map_err(anyhow::Error::msg)?
        .with_texture(tex)
        .map_err(anyhow::Error::msg)?
        .with_finish(Finish3d {
            metallic: 0.0,
            roughness: 0.8,
            emission: 0.0,
            opacity: opacity.clamp(0.02, 0.98),
            normal_scale: 0.0,
            normal_map: None,
        })
        .map_err(anyhow::Error::msg)
}
fn vec3(v: &Value, start: usize) -> Vec3 {
    Vec3::new(number(&v[start]), number(&v[start + 1]), number(&v[start + 2]))
}
pub(crate) fn primitive(ball: bool) -> Mesh3d {
    static CUBE: OnceLock<Mesh3d> = OnceLock::new();
    static ROUND: OnceLock<Mesh3d> = OnceLock::new();
    if !ball {
        return CUBE.get_or_init(Mesh3d::cube).clone();
    }
    ROUND
        .get_or_init(|| {
            let mut positions = vec![];
            let mut indices = vec![];
            const N: u32 = 24;
            for y in 0..=N / 2 {
                let (s, c) = (std::f32::consts::PI * y as f32 / (N / 2) as f32).sin_cos();
                for x in 0..=N {
                    let (u, v) = (std::f32::consts::TAU * x as f32 / N as f32).sin_cos();
                    positions.push([s * v, c, s * u]);
                    let a = y * (N + 1) + x;
                    let b = a + N + 1;
                    if y < N / 2 && x < N {
                        indices.extend([a, a + 1, b, b, a + 1, b + 1]);
                    }
                }
            }
            Mesh3d::new(positions.clone(), indices).unwrap().with_normals(positions).unwrap()
        })
        .clone()
}
fn cylinder_mesh() -> Mesh3d {
    static CYL: OnceLock<Mesh3d> = OnceLock::new();
    CYL.get_or_init(|| {
        const SEG: u32 = 20;
        let mut pos = vec![];
        let mut norm = vec![];
        let mut idx = vec![];
        for i in 0..=SEG {
            let (s, c) = (std::f32::consts::TAU * i as f32 / SEG as f32).sin_cos();
            pos.push([c * 0.5, 0.5, s * 0.5]);
            norm.push([c, 0., s]);
            pos.push([c * 0.5, -0.5, s * 0.5]);
            norm.push([c, 0., s]);
        }
        for i in 0..SEG {
            let a = i * 2;
            idx.extend([a, a + 2, a + 1, a + 1, a + 2, a + 3]);
        }
        for (y, ny) in [(0.5_f32, 1.0_f32), (-0.5_f32, -1.0_f32)] {
            let center = pos.len() as u32;
            pos.push([0., y, 0.]);
            norm.push([0., ny, 0.]);
            for i in 0..=SEG {
                let (s, c) = (std::f32::consts::TAU * i as f32 / SEG as f32).sin_cos();
                pos.push([c * 0.5, y, s * 0.5]);
                norm.push([0., ny, 0.]);
            }
            for i in 0..SEG {
                if ny > 0. {
                    idx.extend([center, center + 1 + i + 1, center + 1 + i]);
                } else {
                    idx.extend([center, center + 1 + i, center + 1 + i + 1]);
                }
            }
        }
        Mesh3d::new(pos, idx).unwrap().with_normals(norm).unwrap()
    })
    .clone()
}
fn cone_mesh() -> Mesh3d {
    static CONE: OnceLock<Mesh3d> = OnceLock::new();
    CONE.get_or_init(|| {
        const SEG: u32 = 18;
        let mut pos = vec![];
        let mut norm = vec![];
        let mut idx = vec![];
        let slope = 1.0_f32 / (1.0_f32 + 0.25_f32).sqrt();
        for i in 0..=SEG {
            let (s, c) = (std::f32::consts::TAU * i as f32 / SEG as f32).sin_cos();
            let n = [c * slope, 0.5 * slope, s * slope];
            pos.push([0., 0.5, 0.]);
            norm.push(n);
            pos.push([c * 0.5, -0.5, s * 0.5]);
            norm.push(n);
        }
        for i in 0..SEG {
            let a = i * 2;
            idx.extend([a, a + 3, a + 1]);
        }
        let center = pos.len() as u32;
        pos.push([0., -0.5, 0.]);
        norm.push([0., -1., 0.]);
        for i in 0..=SEG {
            let (s, c) = (std::f32::consts::TAU * i as f32 / SEG as f32).sin_cos();
            pos.push([c * 0.5, -0.5, s * 0.5]);
            norm.push([0., -1., 0.]);
        }
        for i in 0..SEG {
            idx.extend([center, center + 1 + i, center + 1 + i + 1]);
        }
        Mesh3d::new(pos, idx).unwrap().with_normals(norm).unwrap()
    })
    .clone()
}
fn ring3d_mesh() -> Mesh3d {
    static RING: OnceLock<Mesh3d> = OnceLock::new();
    RING.get_or_init(|| {
        const SEG: u32 = 28;
        const INNER: f32 = 0.84;
        let mut pos = vec![];
        let mut norm = vec![];
        let mut idx = vec![];
        for (y, ny) in [(0.5_f32, 1.0_f32), (-0.5_f32, -1.0_f32)] {
            let base = pos.len() as u32;
            for i in 0..=SEG {
                let (s, c) = (std::f32::consts::TAU * i as f32 / SEG as f32).sin_cos();
                pos.push([c, y, s]);
                norm.push([0., ny, 0.]);
                pos.push([c * INNER, y, s * INNER]);
                norm.push([0., ny, 0.]);
            }
            for i in 0..SEG {
                let a = base + i * 2;
                if ny < 0. {
                    idx.extend([a, a + 2, a + 1, a + 1, a + 2, a + 3]);
                } else {
                    idx.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
                }
            }
        }
        // Separate side vertices keep the rims sharp. The inner wall faces
        // the hole, so both its normals and triangle winding are reversed.
        for (radius, sign) in [(1., 1.), (INNER, -1.)] {
            let base = pos.len() as u32;
            for i in 0..=SEG {
                let (s, c) = (std::f32::consts::TAU * i as f32 / SEG as f32).sin_cos();
                for y in [0.5, -0.5] {
                    pos.push([c * radius, y, s * radius]);
                    norm.push([c * sign, 0., s * sign]);
                }
            }
            for i in 0..SEG {
                let a = base + i * 2;
                if sign > 0. {
                    idx.extend([a, a + 2, a + 1, a + 1, a + 2, a + 3]);
                } else {
                    idx.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
                }
            }
        }
        Mesh3d::new(pos, idx).unwrap().with_normals(norm).unwrap()
    })
    .clone()
}
// Cache bounded profiles by value. Author animation through transforms so
// an unchanged surface keeps the same GPU allocation on subsequent frames.
fn loft(profile: &Value) -> Result<Mesh3d> {
    use std::cell::RefCell;
    type LoftCache = BTreeMap<([u32; 120], usize), Mesh3d>;
    thread_local! {static LOFTS:RefCell<LoftCache>=const{RefCell::new(BTreeMap::new())};}
    let list = profile.as_array().ok_or_else(|| {
        anyhow::anyhow!(crate::i18n::tr("3D 场景的几何体过多", "3D scene exceeds geometry budget"))
    })?;
    ensure!(
        (2..=24).contains(&list.len()),
        crate::i18n::tr("3D 场景的几何体过多", "3D scene exceeds geometry budget")
    );
    let mut rows = [[0.0_f32; 5]; 24];
    let mut bits = [0u32; 120];
    for (i, item) in list.iter().enumerate() {
        let Some(arr) = item.as_array() else {
            anyhow::bail!(crate::i18n::tr("3D 场景的几何体过多", "3D scene exceeds geometry budget"));
        };
        ensure!(arr.len() == 5, crate::i18n::tr("3D 场景的几何体过多", "3D scene exceeds geometry budget"));
        for k in 0..5 {
            let v = arr[k].as_f64().ok_or_else(|| {
                anyhow::anyhow!(crate::i18n::tr("3D 场景的几何体过多", "3D scene exceeds geometry budget"))
            })? as f32;
            rows[i][k] = v;
            bits[i * 5 + k] = v.to_bits();
        }
    }
    let key = (bits, list.len());
    LOFTS.with_borrow_mut(|cache| {
        if let Some(mesh) = cache.get(&key) {
            return Ok(mesh.clone());
        }
        let mesh = Mesh3d::loft_z(&rows[..list.len()], 16).map_err(anyhow::Error::msg)?;
        if cache.len() >= 96 {
            cache.clear();
        }
        cache.insert(key, mesh.clone());
        Ok(mesh)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SurfaceEffect3d {
    None,
    Water,
    Foliage,
    Dissolve,
    Toon,
    Hologram,
}

#[derive(Clone)]
struct MaterialOverride {
    finish: Finish3d,
    reflectance: Reflectance3d,
    optics: SurfaceOptics,
    effect: SurfaceEffect3d,
    effect_param: f32,
    effect_time: f32,
}

fn parse_material_override(v: &Value) -> Option<MaterialOverride> {
    let obj = v.as_object()?;
    let f = |k: &str, d: f32| {
        obj.get(k).and_then(Value::as_f64).map(|x| x as f32).filter(|x| x.is_finite()).unwrap_or(d)
    };
    let effect = match obj.get("effect").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase().as_str()
    {
        "water" | "ocean" | "wave" => SurfaceEffect3d::Water,
        "foliage" | "wind" | "leaf" => SurfaceEffect3d::Foliage,
        "dissolve" | "burn" => SurfaceEffect3d::Dissolve,
        "toon" | "cel" => SurfaceEffect3d::Toon,
        "hologram" | "holo" | "scan" => SurfaceEffect3d::Hologram,
        _ => SurfaceEffect3d::None,
    };
    let effect_param = f("effectParam", f("param", 0.35)).clamp(0., 2.);
    let effect_time = f("time", 0.);
    let mut finish = Finish3d {
        metallic: f("metallic", 0.).clamp(0., 1.),
        roughness: f("roughness", 0.55).clamp(0., 1.),
        emission: f("emission", 0.).clamp(0., 1.),
        opacity: f("opacity", 1.).clamp(0., 1.),
        normal_scale: f("normalScale", 1.).clamp(0., 4.),
        normal_map: None,
    };
    let mut reflectance = Reflectance3d {
        specular: f("specular", 1.).clamp(0., 1.),
        clearcoat: f("clearcoat", 0.).clamp(0., 1.),
        coat_roughness: f("coatRoughness", 0.15).clamp(0., 1.),
        sheen: f("sheen", 0.).clamp(0., 1.),
        sheen_roughness: f("sheenRoughness", 0.45).clamp(0., 1.),
        anisotropy: f("anisotropy", 0.).clamp(0., 1.),
    };
    let mut optics =
        match obj.get("optics").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase().as_str() {
            "patent" => SurfaceOptics::Patent,
            "sheer" => SurfaceOptics::Sheer,
            "hair" => SurfaceOptics::Hair,
            "nacre" => SurfaceOptics::Nacre,
            _ => SurfaceOptics::Standard,
        };
    match effect {
        SurfaceEffect3d::Water => {
            finish.roughness = finish.roughness.min(0.12);
            finish.opacity = finish.opacity.min(0.86);
            reflectance.clearcoat = reflectance.clearcoat.max(0.85);
            reflectance.coat_roughness = reflectance.coat_roughness.min(0.08);
            if optics == SurfaceOptics::Standard {
                optics = SurfaceOptics::Nacre;
            }
        }
        SurfaceEffect3d::Foliage => {
            finish.roughness = finish.roughness.max(0.68);
            reflectance.sheen = reflectance.sheen.max(0.45);
        }
        SurfaceEffect3d::Toon => {
            finish.roughness = finish.roughness.max(0.92);
            finish.emission = finish.emission.max(0.14);
            reflectance.specular = reflectance.specular.min(0.15);
        }
        SurfaceEffect3d::Hologram => {
            let pulse = 0.55 + 0.14 * (effect_time * 4.5).sin();
            finish.opacity = (finish.opacity * pulse).clamp(0.25, 0.85);
            finish.emission = finish.emission.max(0.72);
            optics = SurfaceOptics::Sheer;
        }
        SurfaceEffect3d::Dissolve => {
            let cut = effect_param.clamp(0., 1.);
            finish.opacity = (finish.opacity * (1. - cut * 0.92)).clamp(0.05, 1.);
            finish.emission = (finish.emission + cut * 0.65).clamp(0., 1.);
        }
        SurfaceEffect3d::None => {}
    }
    Some(MaterialOverride { finish, reflectance, optics, effect, effect_param, effect_time })
}

fn apply_effect_transform(
    mut center: Vec3,
    mut scale: Vec3,
    mut rot: Quat,
    ov: Option<&MaterialOverride>,
) -> (Vec3, Vec3, Quat) {
    let Some(m) = ov else { return (center, scale, rot) };
    let t = m.effect_time;
    let p = m.effect_param;
    match m.effect {
        SurfaceEffect3d::Water => {
            let amp = (0.04 * p).clamp(0., 0.35);
            center.y += (t * 2.4 + center.x * 0.65 + center.z * 0.45).sin() * amp;
            let tilt = (t * 1.9 + center.x * 0.5).cos() * amp * 0.35;
            rot *= Quat::from_euler(EulerRot::YXZ, 0., tilt, -tilt * 0.6);
        }
        SurfaceEffect3d::Foliage => {
            let sway = (t * 2.2 + center.x * 0.7 + center.z * 0.5).sin() * 0.05 * p.clamp(0., 1.5);
            rot *= Quat::from_euler(EulerRot::YXZ, 0., sway * 0.4, sway);
        }
        SurfaceEffect3d::Dissolve => {
            let shrink = (1. - p.clamp(0., 1.) * 0.25).max(0.1);
            scale *= shrink;
        }
        _ => {}
    }
    (center, scale, rot)
}

fn apply_override(mut mesh: Mesh3d, ov: Option<&MaterialOverride>) -> Result<Mesh3d> {
    let Some(m) = ov else { return Ok(mesh) };
    let mut finish = m.finish.clone();
    if let Some(existing) = mesh.finish()
        && existing.normal_map.is_some()
    {
        finish.normal_map = existing.normal_map.clone();
    }
    mesh = mesh
        .with_finish(finish)
        .map_err(anyhow::Error::msg)?
        .with_reflectance(m.reflectance)
        .map_err(anyhow::Error::msg)?
        .with_optics(m.optics);
    Ok(mesh)
}

pub fn build(
    commands: &[Value],
    assets: &BTreeMap<String, Media>,
    aspect: f32,
    actors: &[Object3d],
) -> Result<Scene3d> {
    build_eye(commands, assets, aspect, actors, 0.)
}

fn sphere_lod_low() -> Mesh3d {
    static LOW: OnceLock<Mesh3d> = OnceLock::new();
    LOW.get_or_init(|| {
        let mut positions = vec![];
        let mut indices = vec![];
        const N: u32 = 10;
        for y in 0..=N / 2 {
            let (s, c) = (std::f32::consts::PI * y as f32 / (N / 2) as f32).sin_cos();
            for x in 0..=N {
                let (u, v) = (std::f32::consts::TAU * x as f32 / N as f32).sin_cos();
                positions.push([s * v, c, s * u]);
                let a = y * (N + 1) + x;
                let b = a + N + 1;
                if y < N / 2 && x < N {
                    indices.extend([a, a + 1, b, b, a + 1, b + 1]);
                }
            }
        }
        Mesh3d::new(positions.clone(), indices).unwrap().with_normals(positions).unwrap()
    })
    .clone()
}

struct Frustum3d {
    planes: [[f32; 4]; 6],
    eye: Vec3,
}

impl Frustum3d {
    fn from_camera(cam: &Camera3d, aspect: f32) -> Option<Self> {
        let vp = cam.view_projection(aspect)?;
        let cols = vp.to_cols_array_2d();
        let row = |r: usize| [cols[0][r], cols[1][r], cols[2][r], cols[3][r]];
        let (r0, r1, r2, r3) = (row(0), row(1), row(2), row(3));
        let norm = |p: [f32; 4]| -> [f32; 4] {
            let l = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt().max(1e-6);
            [p[0] / l, p[1] / l, p[2] / l, p[3] / l]
        };
        let add = |a: [f32; 4], b: [f32; 4]| [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]];
        let sub = |a: [f32; 4], b: [f32; 4]| [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]];
        Some(Self {
            planes: [
                norm(add(r3, r0)), // left
                norm(sub(r3, r0)), // right
                norm(add(r3, r1)), // bottom
                norm(sub(r3, r1)), // top
                norm(r2),          // near (wgpu 0..1 depth)
                norm(sub(r3, r2)), // far
            ],
            eye: cam.eye,
        })
    }

    fn sphere_visible(&self, center: Vec3, radius: f32) -> bool {
        // Keep close objects (within shadow caster radius) so off-screen casters behind camera don't pop shadows.
        if (center - self.eye).length_squared() <= (radius + 14.0).powi(2) {
            return true;
        }
        let r = radius * 1.15 + 0.25;
        for p in &self.planes {
            let dist = p[0] * center.x + p[1] * center.y + p[2] * center.z + p[3];
            if dist < -r {
                return false;
            }
        }
        true
    }
}

pub fn build_eye(
    commands: &[Value],
    assets: &BTreeMap<String, Media>,
    aspect: f32,
    actors: &[Object3d],
    eye_offset: f32,
) -> Result<Scene3d> {
    let mut scene =
        Scene3d { objects: actors.to_vec(), ambient: 0.44, softbox: true, ..Default::default() };
    let mut instances = BTreeMap::<String, Vec<Object3d>>::new();
    let mut mat_override: Option<MaterialOverride> = None;
    let mut frustum: Option<Frustum3d> = None;
    let mut triangles = 0;
    let mut shadow_span: f32 = 45.;
    let mut explicit_shadow_span = false;
    for v in commands {
        match v[0].as_str() {
            Some("material") => {
                mat_override = parse_material_override(&v[1]);
                if let Some(m) = mat_override.as_ref()
                    && m.effect_time > 0.
                {
                    scene.time = m.effect_time;
                }
            }
            Some("pointLight") => {
                if scene.point_lights.len() < 8 {
                    let pos = vec3(v, 1);
                    let col = color(&v[4]);
                    let intensity = number(&v[5]).clamp(0., 64.);
                    let radius = number(&v[6]).clamp(0.1, 500.);
                    scene.point_lights.push(PointLight3d::point(pos, col, intensity, radius));
                }
            }
            Some("spotLight") => {
                if scene.point_lights.len() < 8 {
                    let pos = vec3(v, 1);
                    let dir = vec3(v, 4).normalize_or_zero();
                    let col = color(&v[7]);
                    let intensity = number(&v[8]).clamp(0., 64.);
                    let radius = number(&v[9]).clamp(0.1, 500.);
                    let outer = number(&v[10]).clamp(2., 89.);
                    let inner = number(&v[11]).clamp(0., outer);
                    scene
                        .point_lights
                        .push(PointLight3d::spot(pos, dir, col, intensity, radius, outer, inner));
                }
            }
            Some("sky") => {
                if let Some(obj) = v[1].as_object() {
                    let mut sky = Sky3d::default();
                    if let Some(c) = obj.get("top") {
                        sky.top = color(c);
                    }
                    if let Some(c) = obj.get("horizon") {
                        sky.horizon = color(c);
                    }
                    if let Some(c) = obj.get("ground").or_else(|| obj.get("bottom")) {
                        sky.ground = color(c);
                    }
                    if let Some(c) = obj.get("sunColor") {
                        sky.sun_color = color(c);
                    }
                    if let Some(n) = obj.get("sunSize").and_then(Value::as_f64) {
                        sky.sun_size = (n as f32).clamp(0.01, 0.25);
                    }
                    if let Some(n) = obj.get("iblIntensity").and_then(Value::as_f64) {
                        sky.ibl_intensity = (n as f32).clamp(0., 2.5);
                    }
                    if let Some(n) = obj.get("exposure").and_then(Value::as_f64) {
                        scene.exposure = (n as f32).clamp(0.1, 8.);
                    }
                    if let Some(n) = obj.get("time").and_then(Value::as_f64) {
                        scene.time = n as f32;
                    }
                    if let Some(tm) = obj.get("tonemap").and_then(Value::as_str) {
                        scene.tonemap = if tm.eq_ignore_ascii_case("aces") {
                            Tonemap3d::Aces
                        } else {
                            Tonemap3d::Legacy
                        };
                    }
                    scene.sky = Some(sky);
                } else {
                    scene.sky = None;
                }
            }
            Some("tonemap") => {
                let mode = v[1].as_str().unwrap_or("aces");
                scene.tonemap =
                    if mode.eq_ignore_ascii_case("aces") { Tonemap3d::Aces } else { Tonemap3d::Legacy };
                let exp = number(&v[2]);
                if exp > 0.05 {
                    scene.exposure = exp.clamp(0.1, 8.);
                }
            }
            Some("camera") => {
                let mut eye = vec3(v, 1);
                let mut target = vec3(v, 4);
                let dir = (target - eye).normalize_or_zero();
                ensure!(
                    dir != Vec3::ZERO,
                    crate::i18n::tr("相机位置和目标点不能相同", "Camera position and target must differ")
                );
                let up = if dir.y.abs() > 0.999 { Vec3::NEG_Z } else { Vec3::Y };
                if eye_offset.abs() > 1e-5 {
                    let right = dir.cross(up).normalize_or_zero();
                    eye += right * eye_offset;
                    target += right * eye_offset;
                }
                scene.camera = Camera3d {
                    eye,
                    target,
                    up,
                    fov_y: number(&v[7]).clamp(18., 110.).to_radians(),
                    orthographic_height: v[8].as_f64().filter(|n| *n > 0.).map(|n| n as f32),
                    near: 0.035,
                    far: 1500.,
                };
                frustum = Frustum3d::from_camera(&scene.camera, aspect);
            }
            Some("light") => {
                if let Some(direction) = vec3(v, 1).try_normalize() {
                    scene.light_direction = direction;
                }
                scene.ambient = number(&v[4]).clamp(0.05, 1.);
                if number(&v[6]) > 0. {
                    scene.fog = Some((color(&v[5]), number(&v[6]) * 0.32, number(&v[6])));
                }
                let span = number(&v[7]);
                if span > 8. {
                    shadow_span = span.clamp(12., 180.);
                    explicit_shadow_span = true;
                }
            }
            Some("terrain") => {
                let id = v[1].as_str().unwrap_or("");
                if let Some(base_mesh) = terrain_mesh(id) {
                    let mesh = apply_override(base_mesh, mat_override.as_ref())?;
                    triangles += mesh.indices().len() / 3;
                    let tint = if v[2].is_string() { color(&v[2]) } else { jian_ui::Color::WHITE };
                    scene.objects.push(Object3d::new(
                        scene.objects.len() as u64,
                        mesh,
                        Mat4::IDENTITY,
                        tint,
                    ));
                    if !explicit_shadow_span {
                        shadow_span = shadow_span.max(76.);
                    }
                }
            }
            Some("grass") => {
                let id = v[1].as_str().unwrap_or("");
                let tint = if v[2].is_string() { color(&v[2]) } else { jian_ui::Color::WHITE };
                let max_dist =
                    v.get(3).and_then(Value::as_f64).map(|x| x as f32).unwrap_or(68.0).clamp(18., 120.);
                GRASS_FIELDS.with_borrow(|map| {
                    if let Some(field) = map.get(id) {
                        for ch in &field.chunks {
                            if let Some(fr) = &frustum {
                                if !fr.sphere_visible(ch.center, ch.radius) {
                                    continue;
                                }
                                let dist = (ch.center - fr.eye).length();
                                if dist > max_dist + ch.radius {
                                    continue;
                                }
                                let mesh = if dist > 30.0 {
                                    ch.far_mesh.as_ref().unwrap_or(&ch.near_mesh).clone()
                                } else {
                                    ch.near_mesh.clone()
                                };
                                triangles += mesh.indices().len() / 3;
                                scene.objects.push(Object3d::new(
                                    scene.objects.len() as u64,
                                    mesh,
                                    Mat4::IDENTITY,
                                    tint,
                                ));
                            } else {
                                triangles += ch.near_mesh.indices().len() / 3;
                                scene.objects.push(Object3d::new(
                                    scene.objects.len() as u64,
                                    ch.near_mesh.clone(),
                                    Mat4::IDENTITY,
                                    tint,
                                ));
                            }
                        }
                        for (fc, frad, fmesh) in &field.flowers {
                            if let Some(fr) = &frustum {
                                if !fr.sphere_visible(*fc, *frad) || (*fc - fr.eye).length() > 46.0 + *frad
                                {
                                    continue;
                                }
                            }
                            triangles += fmesh.indices().len() / 3;
                            scene.objects.push(Object3d::new(
                                scene.objects.len() as u64,
                                fmesh.clone(),
                                Mat4::IDENTITY,
                                tint,
                            ));
                        }
                    }
                });
            }
            Some("water") => {
                let center = vec3(v, 1);
                let w = number(&v[4]);
                let d = number(&v[5]);
                if w > 0.1 && d > 0.1 {
                    let tint = if v[6].is_string() { color(&v[6]) } else { jian_ui::Color::WHITE };
                    let time = number(&v[7]);
                    if time > 0. {
                        scene.time = time;
                    }
                    let opacity = v.get(8).and_then(Value::as_f64).map(|x| x as f32).unwrap_or(0.92);
                    let tid = v.get(9).and_then(Value::as_str);
                    let mesh =
                        apply_override(water_mesh(center, w, d, opacity, tid)?, mat_override.as_ref())?;
                    triangles += mesh.indices().len() / 3;
                    scene.objects.push(Object3d::new(
                        scene.objects.len() as u64,
                        mesh,
                        Mat4::from_translation(center),
                        tint,
                    ));
                }
            }
            Some("slash") => {
                let center = vec3(v, 1);
                let r = number(&v[4]);
                let span = number(&v[5]);
                let width = number(&v[6]);
                let rot = Quat::from_euler(EulerRot::YXZ, number(&v[7]), number(&v[8]), number(&v[9]));
                let col = color(&v[10]);
                let opacity = v.get(11).and_then(Value::as_f64).map(|x| x as f32).unwrap_or(0.92);
                if r > 0.05 && width > 0.01 {
                    let mesh = slash_mesh(r, span, width, opacity)?;
                    triangles += mesh.indices().len() / 3;
                    scene.objects.push(Object3d::new(
                        scene.objects.len() as u64,
                        mesh,
                        Mat4::from_rotation_translation(rot, center),
                        col,
                    ));
                }
            }
            Some("ribbon") => {
                let center = vec3(v, 1);
                let r = number(&v[4]);
                let height = number(&v[5]);
                let turns = number(&v[6]);
                let width = number(&v[7]);
                let phase = number(&v[8]);
                let col = color(&v[9]);
                let opacity = v.get(10).and_then(Value::as_f64).map(|x| x as f32).unwrap_or(0.75);
                if r > 0.05 && height > 0.05 {
                    let mesh = ribbon_mesh(r, height, turns, width, phase, opacity)?;
                    triangles += mesh.indices().len() / 3;
                    scene.objects.push(Object3d::new(
                        scene.objects.len() as u64,
                        mesh,
                        Mat4::from_translation(center),
                        col,
                    ));
                }
            }
            Some("decal") => {
                let center = vec3(v, 1);
                let r = number(&v[4]);
                let rot = number(&v[5]);
                let kind = v[6].as_str().unwrap_or("shadow");
                let col = color(&v[7]);
                let opacity = v.get(8).and_then(Value::as_f64).map(|x| x as f32).unwrap_or(0.55);
                let tid = v.get(9).and_then(Value::as_str);
                if r > 0.05 {
                    if let Some(fr) = &frustum
                        && !fr.sphere_visible(center, r * 1.35)
                    {
                        continue;
                    }
                    let mesh = decal_mesh(center, r, rot, kind, opacity, tid)?;
                    triangles += mesh.indices().len() / 3;
                    scene.objects.push(Object3d::new(
                        scene.objects.len() as u64,
                        mesh,
                        Mat4::IDENTITY,
                        col,
                    ));
                }
            }
            Some("loft") => {
                let mesh = apply_override(loft(&v[4])?, mat_override.as_ref())?;
                triangles += mesh.indices().len() / 3;
                let rot = Quat::from_euler(EulerRot::YXZ, number(&v[6]), number(&v[7]), number(&v[8]));
                scene.objects.push(Object3d::new(
                    scene.objects.len() as u64,
                    mesh,
                    Mat4::from_rotation_translation(rot, vec3(v, 1)),
                    color(&v[5]),
                ));
            }
            Some("box" | "sphere" | "ellipsoid") => {
                let ball = v[0] == "sphere";
                let scale = if ball { Vec3::splat(number(&v[4])) } else { vec3(v, 4) };
                if scale.min_element() <= 0. {
                    continue;
                }
                let center = vec3(v, 1);
                let bound_r = if ball { scale.x } else { scale.length() * 0.55 };
                if let Some(fr) = &frustum
                    && !fr.sphere_visible(center, bound_r)
                {
                    continue;
                }
                let rot = Quat::from_euler(EulerRot::YXZ, number(&v[8]), number(&v[9]), number(&v[10]));
                let (center, scale, rot) =
                    apply_effect_transform(center, scale, rot, mat_override.as_ref());
                let transform = Mat4::from_scale_rotation_translation(scale, rot, center);
                let use_low_lod = (ball || v[0] == "ellipsoid")
                    && frustum
                        .as_ref()
                        .is_some_and(|fr| (center - fr.eye).length() > (bound_r * 38.0).max(45.0));
                let base_mesh =
                    if use_low_lod { sphere_lod_low() } else { primitive(ball || v[0] == "ellipsoid") };
                let mesh = apply_override(base_mesh, mat_override.as_ref())?;
                triangles += mesh.indices().len() / 3;
                scene.objects.push(Object3d::new(
                    scene.objects.len() as u64,
                    mesh,
                    transform,
                    color(&v[if ball { 5 } else { 7 }]),
                ));
            }
            Some("cylinder" | "cone" | "ring3d") => {
                let r = number(&v[4]);
                let h = number(&v[5]);
                let is_ring = v[0] == "ring3d";
                let scale = if is_ring { Vec3::new(r, h, r) } else { Vec3::new(r * 2., h, r * 2.) };
                if scale.min_element() <= 0. {
                    continue;
                }
                let center = vec3(v, 1);
                let bound_r = (r.max(h * 0.5)) * 1.45;
                if let Some(fr) = &frustum
                    && !fr.sphere_visible(center, bound_r)
                {
                    continue;
                }
                let rot = Quat::from_euler(EulerRot::YXZ, number(&v[7]), number(&v[8]), number(&v[9]));
                let (center, scale, rot) =
                    apply_effect_transform(center, scale, rot, mat_override.as_ref());
                let transform = Mat4::from_scale_rotation_translation(scale, rot, center);
                let mesh = apply_override(
                    match v[0].as_str() {
                        Some("cylinder") => cylinder_mesh(),
                        Some("cone") => cone_mesh(),
                        _ => ring3d_mesh(),
                    },
                    mat_override.as_ref(),
                )?;
                triangles += mesh.indices().len() / 3;
                scene.objects.push(Object3d::new(
                    scene.objects.len() as u64,
                    mesh,
                    transform,
                    color(&v[6]),
                ));
                ensure!(
                    scene.objects.len() <= 4096 && triangles <= 3_000_000,
                    crate::i18n::tr("3D 场景的几何体过多", "3D scene exceeds geometry budget")
                );
            }
            Some("model" | "modelFloor" | "swim") => {
                let key = v[1].as_str().unwrap_or("");
                let Some(media) = assets.get(key) else { continue };
                let pos_world = vec3(v, 2);
                let size_m = number(&v[5]).abs();
                if size_m <= 1e-4 {
                    continue;
                }
                let floor_grounded = v[0] == "modelFloor";
                let bound_center =
                    if floor_grounded { pos_world + Vec3::new(0., size_m * 0.5, 0.) } else { pos_world };
                if let Some(fr) = &frustum
                    && !fr.sphere_visible(bound_center, size_m * 1.15)
                {
                    continue;
                }
                let swimming = v[0] == "swim" && matches!(media, Media::Imported(_));
                struct AnimSocketCtx<'a> {
                    clip_name: Option<&'a str>,
                    clip_idx: Option<usize>,
                    time: f32,
                    looping: bool,
                    adj_fit: Mat4,
                    prev: Option<(Option<&'a str>, Option<usize>, f32, Mat4, f32)>,
                }
                let mut socket_ctx: Option<AnimSocketCtx<'_>> = None;
                let posed_owned: Option<Vec<Object3d>> = match media {
                    Media::Imported(m)
                        if !swimming && v.as_array().is_some_and(|a| a.len() > 9) && m.clips > 0 =>
                    {
                        let clip_name = v[9].as_str();
                        let clip_idx = v[9].as_u64().map(|n| n as usize);
                        let time = number(&v[10]);
                        let looping = v.get(11).and_then(Value::as_bool).unwrap_or(true);
                        let in_place = v.get(15).and_then(Value::as_bool).unwrap_or(floor_grounded);
                        let (cur, cur_fit) = m.pose_clip_and_fit(
                            floor_grounded,
                            clip_name,
                            clip_idx,
                            time,
                            looping,
                            in_place,
                        )?;
                        let blend = v.get(14).map(number).unwrap_or(1.0).clamp(0.0, 1.0);
                        let prev_val = v.get(12);
                        let has_prev = prev_val.is_some_and(|p| !p.is_null());
                        let mut posed = if has_prev && blend > 0.001 && blend < 0.999 {
                            let prev_name = prev_val.and_then(Value::as_str);
                            let prev_idx = prev_val.and_then(Value::as_u64).map(|n| n as usize);
                            let prev_time = v.get(13).map(number).unwrap_or(0.0);
                            let (prev, prev_fit) = m.pose_clip_and_fit(
                                floor_grounded,
                                prev_name,
                                prev_idx,
                                prev_time,
                                true,
                                in_place,
                            )?;
                            socket_ctx = Some(AnimSocketCtx {
                                clip_name,
                                clip_idx,
                                time,
                                looping,
                                adj_fit: cur_fit,
                                prev: Some((prev_name, prev_idx, prev_time, prev_fit, blend)),
                            });
                            crate::imported::blend_poses(&prev, &cur, blend)?
                        } else {
                            socket_ctx = Some(AnimSocketCtx {
                                clip_name,
                                clip_idx,
                                time,
                                looping,
                                adj_fit: cur_fit,
                                prev: None,
                            });
                            cur
                        };
                        if let Some(cloth_obj) = v.get(17).and_then(Value::as_object) {
                            let params = crate::imported::ClothParams {
                                speed: cloth_obj.get("speed").map(number).unwrap_or(0.0),
                                turn: cloth_obj.get("turn").map(number).unwrap_or(0.0),
                                glide: cloth_obj.get("glide").map(number).unwrap_or(0.0),
                                swing: cloth_obj.get("swing").map(number).unwrap_or(0.0),
                                wind: cloth_obj.get("wind").map(number).unwrap_or(0.25),
                                time: cloth_obj.get("time").map(number).unwrap_or(time),
                            };
                            m.apply_cloth_flow(&mut posed, params)?;
                        }
                        Some(m.expand_pbr_submeshes(&posed)?)
                    }
                    _ => None,
                };
                let models: &[Object3d] = match (&posed_owned, media) {
                    (Some(posed), _) => posed.as_slice(),
                    (_, Media::Imported(m)) if swimming => m.swimming_parts()?,
                    (_, Media::Imported(m)) if floor_grounded => &m.floor_pieces,
                    (_, Media::Imported(m)) => &m.pieces,
                    (_, Media::Model(m)) => instances
                        .entry(key.into())
                        .or_insert_with(|| art::scene(m, Default::default(), 1.).objects.clone()),
                    (_, Media::Photo(..)) => continue,
                };
                let scale = number(&v[5]) / if matches!(media, Media::Imported(_)) { 258. } else { 200. };
                let rot = Quat::from_euler(EulerRot::YXZ, number(&v[6]), number(&v[7]), number(&v[8]));
                let root = Mat4::from_scale_rotation_translation(Vec3::splat(scale), rot, vec3(v, 2));
                for model in models {
                    let mut object = model.clone();
                    if swimming {
                        crate::swim::pose(&mut object, number(&v[9]))?;
                    }
                    if mat_override.is_some() {
                        object.mesh = apply_override(object.mesh, mat_override.as_ref())?;
                    }
                    object.transform = root * object.transform;
                    object.id = scene.objects.len() as u64;
                    triangles += object.mesh.indices().len() / 3;
                    scene.objects.push(object);
                    ensure!(
                        scene.objects.len() <= 4096 && triangles <= 3_000_000,
                        crate::i18n::tr("3D 场景的几何体过多", "3D scene exceeds geometry budget")
                    );
                }
                if let Media::Imported(m) = media
                    && let Some(attach_list) = v.get(16).and_then(Value::as_array)
                {
                    let read_vec3 = |val: Option<&Value>| -> Vec3 {
                        val.and_then(Value::as_array)
                            .filter(|a| a.len() >= 3)
                            .map(|a| Vec3::new(number(&a[0]), number(&a[1]), number(&a[2])))
                            .unwrap_or(Vec3::ZERO)
                    };
                    for att in attach_list {
                        let Some(role) = att.get("role").and_then(Value::as_str) else { continue };
                        let Some(bone) = att.get("bone").and_then(Value::as_str) else { continue };
                        let Some(child_media) = assets.get(role) else { continue };
                        let child_size = att.get("size").map(number).unwrap_or(1.0).abs();
                        if child_size <= 1e-4 {
                            continue;
                        }
                        let cur_sock = if let Some(ctx) = &socket_ctx {
                            m.bone_socket(
                                ctx.clip_name,
                                ctx.clip_idx,
                                ctx.time,
                                ctx.looping,
                                ctx.adj_fit,
                                bone,
                            )
                        } else {
                            let base_fit = if floor_grounded { m.floor_fit } else { m.fit };
                            m.bone_socket(None, None, 0.0, false, base_fit, bone)
                        };
                        let Some(mut sock_norm) = cur_sock else { continue };
                        if let Some(ctx) = &socket_ctx
                            && let Some((pn, pi, pt, pfit, b)) = ctx.prev
                            && let Some(prev_sock) = m.bone_socket(pn, pi, pt, true, pfit, bone)
                        {
                            sock_norm = crate::imported::blend_mat4(prev_sock, sock_norm, b);
                        }
                        let (_, bone_rot, bone_pos) = (root * sock_norm).to_scale_rotation_translation();
                        let inherit_rot = att.get("inheritRot").and_then(Value::as_bool).unwrap_or(true);
                        let base_rot = if inherit_rot { bone_rot } else { rot };
                        let off = read_vec3(att.get("offset"));
                        let rot_e = read_vec3(att.get("rot"));
                        let local_rot = Quat::from_euler(EulerRot::YXZ, rot_e.x, rot_e.y, rot_e.z);
                        let child_rot = base_rot * local_rot;
                        let child_pos = bone_pos + base_rot * off;
                        let child_floor = att.get("floor").and_then(Value::as_bool).unwrap_or(false);
                        let child_models: &[Object3d] = match child_media {
                            Media::Imported(cm) if child_floor => &cm.floor_pieces,
                            Media::Imported(cm) => &cm.pieces,
                            Media::Model(cm) => instances
                                .entry(role.into())
                                .or_insert_with(|| art::scene(cm, Default::default(), 1.).objects.clone()),
                            Media::Photo(..) => continue,
                        };
                        let child_scale = child_size
                            / if matches!(child_media, Media::Imported(_)) { 258. } else { 200. };
                        let child_root = Mat4::from_scale_rotation_translation(
                            Vec3::splat(child_scale),
                            child_rot,
                            child_pos,
                        );
                        for cm in child_models {
                            let mut object = cm.clone();
                            if mat_override.is_some() {
                                object.mesh = apply_override(object.mesh, mat_override.as_ref())?;
                            }
                            object.transform = child_root * object.transform;
                            object.id = scene.objects.len() as u64;
                            triangles += object.mesh.indices().len() / 3;
                            scene.objects.push(object);
                            ensure!(
                                scene.objects.len() <= 4096 && triangles <= 3_000_000,
                                crate::i18n::tr("3D 场景的几何体过多", "3D scene exceeds geometry budget")
                            );
                        }
                    }
                }
            }
            _ => (),
        }
    }
    // World-sky scenes leave Jian's studio softbox so sky IBL, sun tint, and all 8 point lights apply cleanly.
    scene.softbox = scene.sky.is_none();
    ensure!(
        scene.objects.len() <= 4096 && triangles <= 3_000_000,
        crate::i18n::tr("3D 场景的几何体过多", "3D scene exceeds geometry budget")
    );
    ensure!(
        scene.camera.view_projection(aspect).is_some() && !scene.objects.is_empty(),
        crate::i18n::tr("3D 视图为空或无效", "Empty or invalid 3D view")
    );
    scene.shadow = scene.camera.fitted_shadow(aspect, scene.light_direction, shadow_span, 2048);
    Ok(scene)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_primitives_have_outward_faces() {
        for (kind, mesh, faces) in [
            ("ring3d", ring3d_mesh(), 28 * 8),
            ("cylinder", cylinder_mesh(), 20 * 4),
            ("cone", cone_mesh(), 18 * 2),
        ] {
            assert_eq!(mesh.indices().len(), faces * 3, "{kind} missing faces");
            let normals = mesh.normals().unwrap();
            let mut walls = [0; 2];
            for tri in mesh.indices().chunks_exact(3) {
                let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| Vec3::from(mesh.positions()[i as usize]));
                let face = (b - a).cross(c - a);
                for &index in tri {
                    let n = Vec3::from(normals[index as usize]);
                    assert!(face.dot(n) > 0., "{kind} winding disagrees with its normals");
                }
                if kind == "ring3d" && face.y.abs() < 1e-6 {
                    let inner = a.length_squared() < 1.;
                    assert_eq!(face.dot(a) < 0., inner);
                    walls[inner as usize] += 1;
                }
            }
            if kind == "ring3d" {
                assert_eq!(walls, [56, 56]);
            }
        }
    }

    #[test]
    fn frustum_culling_drops_distant_offscreen_primitives_and_uses_distance_lod() -> Result<()> {
        let cmds = vec![
            serde_json::json!(["camera", 0, 2, 10, 0, 2, 0, 60]),
            serde_json::json!(["sphere", 0, 2, 0, 1.0, "#ffffff"]), // visible near -> high poly
            serde_json::json!(["sphere", 0, 2, -120, 1.0, "#ffffff"]), // visible far -> low poly LOD
            serde_json::json!(["sphere", 200, 2, 0, 1.0, "#ff0000"]), // far off-right -> culled
            serde_json::json!(["box", 0, 2, 200, 1, 1, 1, "#00ff00", 0, 0, 0]), // far behind -> culled
        ];
        let scene = build(&cmds, &BTreeMap::new(), 16. / 9., &[])?;
        assert_eq!(scene.objects.len(), 2, "expected 2 visible objects, got {}", scene.objects.len());
        assert!(
            scene.objects[1].mesh.indices().len() < scene.objects[0].mesh.indices().len(),
            "far sphere should use lower-poly LOD"
        );
        Ok(())
    }

    #[test]
    fn multi_light_skybox_tonemap_and_surface_fx_build_scene() -> Result<()> {
        let cmds = vec![
            serde_json::json!(["camera", 0, 3, 10, 0, 1, 0, 60]),
            serde_json::json!(["sky", {"top": "#102050", "horizon": "#88aacc", "bottom": "#221e1a", "iblIntensity": 0.9, "tonemap": "aces", "exposure": 1.25}]),
            serde_json::json!(["pointLight", -3, 2, 1, "#ff8844", 3.5, 16]),
            serde_json::json!(["spotLight", 3, 4, 2, -1, -1, 0, "#44ccff", 4.0, 20, 30, 15]),
            serde_json::json!(["material", {"effect": "water", "effectParam": 0.8, "time": 1.5}]),
            serde_json::json!(["box", 0, 0, 0, 8, 0.2, 8, "#2277aa", 0, 0, 0]),
            serde_json::json!(["material", {"effect": "hologram", "time": 0.7}]),
            serde_json::json!(["sphere", 0, 2, 0, 0.8, "#44ffee"]),
        ];
        let scene = build(&cmds, &BTreeMap::new(), 16. / 9., &[])?;
        assert_eq!(scene.point_lights.len(), 2);
        assert!(scene.sky.is_some());
        assert_eq!(scene.tonemap, Tonemap3d::Aces);
        assert!((scene.exposure - 1.25).abs() < 1e-4);
        assert_eq!(scene.objects.len(), 2);
        assert_eq!(scene.objects[0].mesh.optics(), SurfaceOptics::Nacre);
        assert_eq!(scene.objects[1].mesh.optics(), SurfaceOptics::Sheer);
        Ok(())
    }

    #[test]
    fn terrain_and_water_have_upward_faces_and_open_world_shadow_span() -> Result<()> {
        let heights = vec![
            0.0_f32, 0.4, 0.9, 1.2, //
            0.2, 0.8, 1.4, 1.6, //
            0.1, 0.6, 1.1, 1.3, //
            -0.2, 0.2, 0.5, 0.7,
        ];
        register_terrain("test_valley", 4, 4, 2.0, -3.0, -3.0, &heights, None, 0.0)?;
        let cmds = vec![
            serde_json::json!(["camera", 0, 8, 14, 0, 1, 0, 58]),
            serde_json::json!(["light", 0.5, 0.9, 0.3, 0.42, "#c8e0f8", 180]),
            serde_json::json!(["terrain", "test_valley", "#ffffff"]),
            serde_json::json!(["water", 0, 0.1, 0, 12, 12, "#2e96b8", 1.25, 0.78]),
        ];
        let scene = build(&cmds, &BTreeMap::new(), 16. / 9., &[])?;
        assert_eq!(scene.objects.len(), 2);
        for obj in &scene.objects {
            let pos = obj.mesh.positions();
            for tri in obj.mesh.indices().chunks_exact(3) {
                let a = Vec3::from(pos[tri[0] as usize]);
                let b = Vec3::from(pos[tri[1] as usize]);
                let c = Vec3::from(pos[tri[2] as usize]);
                let face = (b - a).cross(c - a);
                assert!(face.y > 0., "terrain/water triangle must face +Y, got {face:?}");
            }
        }
        assert_eq!(scene.objects[1].mesh.optics(), SurfaceOptics::Standard);
        Ok(())
    }

    #[test]
    fn sky_exits_softbox_and_grass_and_vfx_primitives_build() -> Result<()> {
        let heights = vec![
            1.0_f32, 1.2, 1.4, 1.5, //
            1.1, 1.3, 1.6, 1.7, //
            1.0, 1.2, 1.5, 1.6, //
            0.9, 1.1, 1.4, 1.5,
        ];
        register_terrain("grass_valley", 4, 4, 4.0, -6.0, -6.0, &heights, None, 0.0)?;
        register_grass("meadow_test", "grass_valley", 7, 10.0, 0.28, 0.52, 0.06, 40.0)?;
        let cmds = vec![
            serde_json::json!(["camera", 0, 5, 12, 0, 1, 0, 58]),
            serde_json::json!(["sky", {"top": "#1c4a98", "horizon": "#a8d4f0", "sunColor": "#fff2d8", "time": 2.5}]),
            serde_json::json!(["terrain", "grass_valley", "#ffffff"]),
            serde_json::json!(["grass", "meadow_test", "#ffffff", 60.0]),
            serde_json::json!(["slash", 0, 2, 0, 2.2, 2.4, 0.65, 0.4, 0.1, 0.0, "#7ff0d2", 0.9]),
            serde_json::json!(["ribbon", 2, 1, 0, 1.2, 4.0, 1.5, 0.14, 0.5, "#9cf8de", 0.72]),
            serde_json::json!(["decal", 0, 1.2, 0, 2.5, 0.3, "rune", "#7ff0d2", 0.85, "grass_valley"]),
        ];
        let scene = build(&cmds, &BTreeMap::new(), 16. / 9., &[])?;
        assert!(!scene.softbox, "world sky scenes must exit studio softbox");
        assert!((scene.time - 2.5).abs() < 1e-4);
        assert!(scene.objects.len() >= 5, "expected terrain + grass + vfx objects");
        Ok(())
    }

    #[test]
    fn bone_socket_attachment_tracks_animated_joint() -> Result<()> {
        let glb = crate::imported::tests::animated_pbr_textured_glb();
        let mut assets = BTreeMap::new();
        assets
            .insert("hero".to_owned(), Media::Imported(std::sync::Arc::new(crate::imported::load(&glb)?)));
        assets
            .insert("blade".to_owned(), Media::Imported(std::sync::Arc::new(crate::imported::load(&glb)?)));
        let build_at = |t: f32| -> Result<f32> {
            let cmds = vec![
                serde_json::json!(["camera", 0, 2, 8, 0, 1, 0, 58]),
                serde_json::json!([
                    "modelFloor",
                    "hero",
                    0, 0, 0,
                    2.0,
                    0, 0, 0,
                    "Wave",
                    t,
                    true,
                    null,
                    0,
                    1.0,
                    false,
                    [{"role": "blade", "bone": "TipJoint", "size": 1.0, "floor": true, "inheritRot": true}]
                ]),
            ];
            let scene = build(&cmds, &assets, 16. / 9., &[])?;
            assert_eq!(scene.objects.len(), 2, "hero + attached blade");
            Ok(scene.objects[1].transform.transform_point3(Vec3::ZERO).y)
        };
        let y0 = build_at(0.0)?;
        let y1 = build_at(0.8)?;
        assert!(
            (y1 - y0) > 1.2,
            "attached blade must track animated TipJoint vertical motion ({y0} -> {y1})"
        );
        Ok(())
    }
}
