//! Parametric model authoring for the local examples. A new project gets
//! ordinary, independently replaceable GLB assets, not a special renderer.
use jian_ui::scene3d::{Mat4, Mesh3d, Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, PI};
mod air;
mod authoring;
pub use authoring::loft_model;
mod coast;
mod glb;
mod woodland;

#[derive(Clone, Copy, Debug)]
pub enum Asset {
    Dart,
    Hunter,
    Courier,
    Island,
    Diver,
    Lionfish,
    Shoal,
    Capsule,
    Tram,
    Rabbit,
    Barricade,
}
impl Asset {
    pub fn name(self) -> &'static str {
        match self {
            Self::Dart => "Aurora",
            Self::Hunter => "Vesper",
            Self::Courier => "Sunbird",
            Self::Island => "Cloudhaven",
            Self::Diver => "Nautilus",
            Self::Lionfish => "Emberfin",
            Self::Shoal => "Moonfish",
            Self::Capsule => "Beacon",
            Self::Tram => "Nightliner",
            Self::Rabbit => "Pip",
            Self::Barricade => "Stopgate",
        }
    }
    pub fn sprite(self) -> &'static [u8] {
        match self {
            Self::Dart => include_bytes!("../../assets/instant/Aurora.png"),
            Self::Hunter => include_bytes!("../../assets/instant/Vesper.png"),
            Self::Courier => include_bytes!("../../assets/instant/Sunbird.png"),
            Self::Island => include_bytes!("../../assets/instant/Cloudhaven.png"),
            Self::Diver => include_bytes!("../../assets/instant/Nautilus.png"),
            Self::Lionfish => include_bytes!("../../assets/instant/Emberfin.png"),
            Self::Shoal => include_bytes!("../../assets/instant/Moonfish.png"),
            Self::Capsule => include_bytes!("../../assets/instant/Beacon.png"),
            Self::Tram => include_bytes!("../../assets/instant/Nightliner.png"),
            Self::Rabbit => include_bytes!("../../assets/instant/Pip.png"),
            Self::Barricade => include_bytes!("../../assets/instant/Stopgate.png"),
        }
    }
    pub fn glb(self) -> Vec<u8> {
        let mut b = Sculpt::default();
        match self {
            Self::Dart => air::dart(&mut b),
            Self::Hunter => air::hunter(&mut b),
            Self::Courier => air::courier(&mut b),
            Self::Island => air::island(&mut b),
            Self::Diver => coast::diver(&mut b),
            Self::Lionfish => coast::fish(&mut b, true),
            Self::Shoal => coast::fish(&mut b, false),
            Self::Capsule => coast::pod(&mut b),
            Self::Tram => woodland::tram(&mut b),
            Self::Rabbit => woodland::rabbit(&mut b),
            Self::Barricade => woodland::gate(&mut b),
        }
        glb::encode(self.name(), &b)
    }
}
#[derive(Default)]
struct Surface {
    vertices: Vec<Vec3>,
    normals: Vec<Vec3>,
    colors: Vec<u32>,
    indices: Vec<u32>,
}
#[derive(Default)]
struct Sculpt {
    surfaces: [Surface; 5],
}
#[derive(Clone, Copy, Debug)]
enum Material {
    Paint,
    Alloy,
    Glass,
    Light,
    Matte,
}
use Material::*;
const WHITE: u32 = 0xfff6dd;
const STEEL: u32 = 0x415470;
const INK: u32 = 0x10223b;
const GOLD: u32 = 0xffac30;
const SKY: u32 = 0x27fff7;
const RED: u32 = 0xf54d36;
const HAZE: u32 = 0x93afcd;
fn rgb(c: u32) -> Vec3 {
    Vec3::new((c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32)
}
fn shade(c: u32, f: f32) -> u32 {
    let c = (rgb(c) * f).clamp(Vec3::ZERO, Vec3::splat(255.)).as_uvec3();
    c.x << 16 | c.y << 8 | c.z
}
fn place(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(Vec3::new(x, y, z))
}
fn roll(a: f32) -> Mat4 {
    Mat4::from_rotation_z(a)
}
fn yaw(a: f32) -> Mat4 {
    Mat4::from_rotation_y(a)
}
fn pitch(a: f32) -> Mat4 {
    Mat4::from_rotation_x(a)
}

impl Sculpt {
    fn add(&mut self, mat: Material, mesh: &Mesh3d, m: Mat4, color: impl Fn(Vec3, Vec3) -> u32) {
        let dst = &mut self.surfaces[mat as usize];
        let first = dst.vertices.len() as u32;
        let inv = m.inverse().transpose();
        for (&v, &n) in mesh.positions().iter().zip(mesh.normals().expect("authored normals")) {
            let v = m.transform_point3(Vec3::from(v));
            let n = inv.transform_vector3(Vec3::from(n)).normalize();
            dst.vertices.push(v);
            dst.normals.push(n);
            dst.colors.push(color(v, n));
        }
        dst.indices.extend(mesh.indices().iter().map(|i| i + first));
    }
    fn profile(&mut self, mat: Material, c: u32, m: Mat4, sides: usize, rows: &[[f32; 5]]) {
        let shape = Mesh3d::loft_z(rows, sides).expect("valid model cross sections");
        self.add(mat, &shape, m, |_, _| c);
    }
    fn oval(&mut self, mat: Material, c: u32, at: [f32; 3], rad: [f32; 3]) {
        self.egg(mat, c, Mat4::from_translation(at.into()), rad);
    }
    fn egg(&mut self, mat: Material, c: u32, m: Mat4, rad: [f32; 3]) {
        let rings = (0..=10)
            .map(|i| {
                let a = i as f32 * PI / 10.;
                let r = a.sin().max(0.005);
                [-a.cos(), r, r, 0., 0.]
            })
            .collect::<Vec<_>>();
        self.profile(mat, c, m * Mat4::from_scale(rad.into()), 16, &rings);
    }
    fn tube(&mut self, mat: Material, c: u32, a: [f32; 3], b: [f32; 3], r: f32, end: f32) {
        let a = Vec3::from(a);
        let d = Vec3::from(b) - a;
        let rot = Quat::from_rotation_arc(Vec3::Z, d.normalize());
        self.profile(
            mat,
            c,
            Mat4::from_rotation_translation(rot, a),
            12,
            &[[0., r, r, 0., 0.], [d.length(), end, end, 0., 0.]],
        );
    }
    fn hoop(&mut self, mat: Material, c: u32, m: Mat4, r: f32, w: f32) {
        let dst = &mut self.surfaces[mat as usize];
        let first = dst.vertices.len() as u32;
        let inv = m.inverse().transpose();
        for i in 0..32 {
            let (s, a) = (i as f32 * PI / 16.).sin_cos();
            let dir = Vec3::new(a, s, 0.);
            for j in 0..8 {
                let (b, k) = (j as f32 * PI / 4.).sin_cos();
                let n = dir * k + Vec3::Z * b;
                dst.vertices.push(m.transform_point3(dir * r + n * w));
                dst.normals.push(inv.transform_vector3(n).normalize());
                dst.colors.push(c);
                let id = |i: u32, j: u32| first + (i % 32) * 8 + (j % 8);
                let (a, b, c, d) = (id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1));
                dst.indices.extend([a, b, c, a, c, d]);
            }
        }
    }
    fn face(&mut self, mat: Material, c: u32, a: Vec3, b: Vec3, d: Vec3) {
        let dst = &mut self.surfaces[mat as usize];
        if let Some(n) = (b - a).cross(d - a).try_normalize() {
            let i = dst.vertices.len() as u32;
            dst.vertices.extend([a, b, d]);
            dst.colors.extend([c; 3]);
            dst.normals.extend([n; 3]);
            dst.indices.extend([i, i + 1, i + 2]);
        }
    }
    // A bevelled panel in the local X/Z plane, with a separately shaded edge.
    // Points follow a convex outline and may be mirrored by the supplied matrix.
    fn plate(&mut self, mat: Material, c: u32, m: Mat4, depth: f32, points: &[[f32; 2]]) {
        let pts = points.iter().map(|p| Vec3::new(p[0], 0., p[1])).collect::<Vec<_>>();
        let mid = pts.iter().copied().sum::<Vec3>() / (pts.len() as f32);
        let up = Vec3::Y * depth;
        let project = |p| m.transform_point3(p);
        let base = project(mid - up * 0.5);
        let center = project(mid + up * 0.5);
        let bevel = |p: Vec3| project(mid.lerp(p, 0.89) + up * 0.5);
        let flip =
            (project(pts[0]) - center).cross(project(pts[1]) - center).dot(m.transform_vector3(Vec3::Y))
                < 0.;
        for i in 0..pts.len() {
            let (mut a, mut b) = (pts[i], pts[(i + 1) % pts.len()]);
            if flip {
                std::mem::swap(&mut a, &mut b);
            }
            let (ta, tb) = (bevel(a), bevel(b));
            let (sa, sb) = (project(a), project(b));
            let (ba, bb) = (project(a - up * 0.5), project(b - up * 0.5));
            self.face(mat, c, center, ta, tb);
            self.face(mat, shade(c, 0.91), ta, sa, sb);
            self.face(mat, shade(c, 0.91), ta, sb, tb);
            self.face(mat, shade(c, 0.62), sa, ba, bb);
            self.face(mat, shade(c, 0.62), sa, bb, sb);
            self.face(mat, shade(c, 0.52), base, bb, ba);
        }
    }
    fn block(&mut self, mat: Material, c: u32, m: Mat4, size: [f32; 3]) {
        let (w, d) = (size[0] * 0.5, size[2] * 0.5);
        let b = w.min(d) * 0.22;
        self.plate(
            mat,
            c,
            m,
            size[1],
            &[
                [-w + b, -d],
                [w - b, -d],
                [w, -d + b],
                [w, d - b],
                [w - b, d],
                [-w + b, d],
                [-w, d - b],
                [-w, -d + b],
            ],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{Asset::*, *};
    use anyhow::Result;
    use jian_ui::scene3d::{Camera3d, Scene3d};
    #[test]
    fn export_original_models_and_project_sprites() -> Result<()> {
        let dir = std::env::var_os("NOVA_ART_OUT").map(std::path::PathBuf::from);
        let mut host =
            if dir.is_some() { Some(jian_ui::WgpuWindowHost::new_offscreen(512, 512, 1.)?) } else { None };
        for (asset, view) in [
            (Dart, pitch(1.10) * roll(-0.09)),
            (Hunter, pitch(1.14)),
            (Courier, pitch(0.98) * roll(-0.14)),
            (Island, pitch(0.55) * yaw(-0.34)),
            (Diver, pitch(0.07) * yaw(-0.24)),
            (Lionfish, pitch(0.07) * yaw(-0.22)),
            (Shoal, yaw(-0.18)),
            (Capsule, pitch(0.09)),
            (Tram, pitch(0.8) * yaw(-0.22)),
            (Rabbit, pitch(0.08)),
            (Barricade, pitch(0.33)),
        ] {
            let data = asset.glb();
            let mut shape = crate::imported::load(&data)?;
            assert!(shape.triangles > 120 && shape.triangles < 45000);
            assert!(
                shape.pieces.iter().all(|o| o.mesh.colors().is_some()
                    && o.mesh.finish().is_some()
                    && !o.mesh.has_strands())
            );
            if let (Some(dir), Some(host)) = (&dir, &mut host) {
                std::fs::create_dir_all(dir)?;
                std::fs::write(dir.join(format!("{}.glb", asset.name())), data)?;
                for o in &mut shape.pieces {
                    o.transform = view * o.transform
                }
                let mut scene = Scene3d {
                    camera: Camera3d {
                        eye: Vec3::Z * 580.,
                        target: Vec3::ZERO,
                        up: Vec3::Y,
                        near: 1.,
                        far: 1050.,
                        orthographic_height: Some(304.),
                        fov_y: 0.75,
                    },
                    light_direction: Vec3::new(-0.54, 0.84, 0.64).normalize(),
                    ambient: 0.52,
                    softbox: true,
                    objects: shape.pieces,
                    ..Default::default()
                };
                scene.shadow = scene.camera.fitted_shadow(1., scene.light_direction, 550., 2048);
                let mut pixels = host.render_viewport_rgba8(&scene)?.to_vec();
                for rgba in pixels.as_chunks_mut::<4>().0 {
                    let alpha = rgba[3] as u16;
                    if alpha > 0 && alpha < 255 {
                        for c in &mut rgba[..3] {
                            *c = ((*c as u16 * 255) / alpha).min(255) as u8;
                        }
                    }
                }
                image::save_buffer(
                    dir.join(format!("{}.png", asset.name())),
                    &pixels,
                    512,
                    512,
                    image::ColorType::Rgba8,
                )?;
                println!("{asset:?} {} tris", shape.triangles);
            }
        }
        Ok(())
    }
}
