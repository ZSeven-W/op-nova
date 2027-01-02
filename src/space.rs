//! Map script world-space commands to one depth-tested Jian viewport.
use crate::art::{self, Media};
use crate::ui::program_ui::{color, number};
use anyhow::{Result, ensure};
use jian_ui::scene3d::{
    Camera3d, EulerRot, Finish3d, Mat4, Mesh3d, Object3d, PointLight3d, Quat, Reflectance3d, Scene3d,
    Sky3d, SurfaceOptics, Tonemap3d, Vec3,
};
use serde_json::Value;
use std::{collections::BTreeMap, sync::OnceLock};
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
        const INNER: f32 = 0.78;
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
            Some("model" | "swim") => {
                let key = v[1].as_str().unwrap_or("");
                let Some(media) = assets.get(key) else { continue };
                let swimming = v[0] == "swim" && matches!(media, Media::Imported(_));
                let posed_owned: Option<Vec<Object3d>> = match media {
                    Media::Imported(m)
                        if !swimming && v.as_array().is_some_and(|a| a.len() > 9) && m.clips > 0 =>
                    {
                        let clip_name = v[9].as_str();
                        let clip_idx = v[9].as_u64().map(|n| n as usize);
                        let time = number(&v[10]);
                        let looping = v.get(11).and_then(Value::as_bool).unwrap_or(true);
                        Some(m.pose_clip(clip_name, clip_idx, time, looping)?)
                    }
                    _ => None,
                };
                let models: &[Object3d] = match (&posed_owned, media) {
                    (Some(posed), _) => posed.as_slice(),
                    (_, Media::Imported(m)) if swimming => m.swimming_parts()?,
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
            }
            _ => (),
        }
    }
    ensure!(
        scene.objects.len() <= 4096 && triangles <= 3_000_000,
        crate::i18n::tr("3D 场景的几何体过多", "3D scene exceeds geometry budget")
    );
    ensure!(
        scene.camera.view_projection(aspect).is_some() && !scene.objects.is_empty(),
        crate::i18n::tr("3D 视图为空或无效", "Empty or invalid 3D view")
    );
    scene.shadow = scene.camera.fitted_shadow(aspect, scene.light_direction, 45., 2048);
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
}
