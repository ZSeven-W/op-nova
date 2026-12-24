//! Articulated, world-space default avatar. All pieces share cached geometry
//! and take part in the same depth and shadow passes as the environment.
use super::*;
use crate::art::c;
use jian_ui::Color;
use jian_ui::scene3d::Mat4;
struct Body<'a> {
    parts: &'a mut Vec<Object3d>,
    world: Mat4,
}
impl Body<'_> {
    fn shape(&mut self, p: V, rotation: Quat, size: V, tone: Color, round: bool) {
        let scale = if round { size * 0.5 } else { size };
        let transform = self.world * Mat4::from_scale_rotation_translation(scale, rotation, p);
        self.parts.push(Object3d::new(
            self.parts.len() as u64,
            crate::space::primitive(round),
            transform,
            tone,
        ))
    }
    fn block(&mut self, p: V, r: Quat, size: V, color: u32) {
        self.shape(p, r, size, c(color), false)
    }
    fn oval(&mut self, p: V, r: Quat, size: V, color: u32) {
        self.shape(p, r, size, c(color), true)
    }
    fn link(&mut self, a: V, b: V, width: f32, depth: f32, color: u32) {
        let direction = (b - a).try_normalize().unwrap_or(V::Y);
        self.oval(
            (a + b) * 0.5,
            Quat::from_rotation_arc(V::Y, direction),
            V::new(width, a.distance(b) + width * 0.42, depth),
            color,
        )
    }
}
const RIG: u32 = 0x262e39;
const LEATHER: u32 = 0x68452f;
const WEB: u32 = 0xb68753;
const EDGE: u32 = 0xabb2ab;
const BLACK: u32 = 0x151a23;
pub(super) fn draw(parts: &mut Vec<Object3d>, rig: &Rig, yaw: f32, scale: f32, armed: bool, outfit: Color) {
    let mut b = Body {
        parts,
        world: Mat4::from_scale_rotation_translation(V::splat(scale), Quat::IDENTITY, rig.root),
    };
    let facing = Quat::from_rotation_y(yaw);
    let stride = rig.stride * TAU;
    let twist = stride.sin() * rig.weight;
    let hips = facing * Quat::from_rotation_y(rig.facing + twist * 0.16);
    let hip = rig.pelvis(hips);
    let speed = facing.inverse() * rig.velocity;
    let acceleration = facing.inverse() * rig.acceleration;
    let lean = -(speed.x * 0.034 + acceleration.x * 0.007).clamp(-0.32, 0.32);
    let pitch = (speed.z * 0.039).clamp(-0.34, 0.24) + rig.recoil * 0.05;
    let spine = facing
        * Quat::from_rotation_z(lean)
        * Quat::from_rotation_x(pitch)
        * Quat::from_rotation_y(rig.facing * 0.2 - twist * if armed { 0.065 } else { 0.19 });
    let at = |x, y, z| hip + spine * V::new(x, y, z);
    b.oval(hip, hips, V::new(0.38, 0.252, 0.31), RIG);
    b.block(hip + V::Y * 0.08, hips, V::new(0.405, 0.085, 0.30), BLACK);
    for (idx, foot) in rig.feet.iter().enumerate() {
        let side = idx as f32 * 2. - 1.;
        let start = hip + hips * V::X * (side * 0.112);
        let knee = joint(start, foot.pos, hips * V::new(side * 0.23, 0., -1.), 0.466, 0.443);
        let thigh = Quat::from_rotation_arc(V::Y, (start - knee).normalize());
        let shin = Quat::from_rotation_arc(V::Y, (knee - foot.pos).normalize());
        b.link(start, knee, 0.204, 0.225, 0x394556);
        b.oval(knee, hips, V::new(0.181, 0.176, 0.191), BLACK);
        b.link(knee, foot.pos, 0.145, 0.167, 0x343e4a);
        b.block(
            start.lerp(knee, 0.46) + hips * V::X * (side * 0.082),
            thigh,
            V::new(0.072, 0.166, 0.176),
            LEATHER,
        );
        b.oval(start.lerp(knee, 0.67), thigh, V::new(0.196, 0.055, 0.203), RIG);
        b.oval(knee + hips * V::NEG_Z * 0.055, hips, V::new(0.17, 0.175, 0.1), 0x555b5c);
        b.oval(knee.lerp(foot.pos, 0.72), shin, V::new(0.158, 0.25, 0.18), 0x1a2028);
        b.oval(knee.lerp(foot.pos, 0.54), shin, V::new(0.17, 0.05, 0.188), LEATHER);
        let foot_rot =
            facing * Quat::from_rotation_y(rig.facing - side * 0.08) * Quat::from_rotation_x(foot.roll);
        let boot = foot.pos + foot_rot * V::new(0., -0.024, -0.047);
        b.oval(boot, foot_rot, V::new(0.156, 0.156, 0.325), 0x292526);
        b.block(boot - foot_rot * V::Y * 0.056, foot_rot, V::new(0.134, 0.04, 0.285), 0x10161b);
        for k in 0..3 {
            b.block(
                boot + foot_rot * V::new(0., -0.077, -0.099 + 0.095 * k as f32),
                foot_rot,
                V::new(0.114, 0.012, 0.03),
                0x554b43,
            );
        }
    }
    b.shape(at(0., 0.324, 0.), spine, V::new(0.475, 0.637, 0.345), outfit, true);
    b.oval(at(0., 0.55, 0.), spine, V::new(0.505, 0.266, 0.353), 0x374452);
    b.oval(at(0., 0.648, 0.), spine, V::new(0.275, 0.2, 0.254), LEATHER);
    let head = facing * Quat::from_rotation_z(lean * 0.51) * Quat::from_rotation_x(pitch * 0.5);
    let center = at(0., 0.766, 0.);
    b.oval(center, head, V::new(0.298, 0.317, 0.303), 0x252832);
    b.oval(center + head * V::new(0., 0.055, 0.), head, V::new(0.335, 0.259, 0.368), 0x535f63);
    b.oval(center + head * V::new(0., 0.018, -0.06), head, V::new(0.352, 0.094, 0.38), BLACK);
    b.block(center + head * V::new(0., 0.028, 0.17), head, V::new(0.159, 0.044, 0.024), 0xfb9c42);
    b.block(center + head * V::new(0., 0.039, -0.194), head, V::new(0.2, 0.069, 0.035), 0x41c5d6);
    for side in [-1., 1.] {
        b.oval(center + head * V::X * (side * 0.15), head, V::new(0.066, 0.139, 0.122), RIG);
        b.block(at(0.184 * side, 0.29, 0.038), spine, V::new(0.064, 0.44, 0.26), LEATHER);
        b.block(at(0.184 * side, 0.101, 0.125), spine, V::new(0.10, 0.107, 0.11), WEB);
    }
    // Pack, harness, pouches, and gun are mounted on the upper body.
    b.block(at(0., 0.39, 0.151), spine, V::new(0.349, 0.454, 0.17), 0x533c2d);
    b.block(at(0., 0.42, 0.225), spine, V::new(0.306, 0.328, 0.104), 0x916644);
    b.block(at(0., 0.532, 0.26), spine, V::new(0.332, 0.1, 0.069), WEB);
    for j in [-1., 1.] {
        b.block(at(j * 0.107, 0.414, 0.282), spine, V::new(0.036, 0.33, 0.026), 0x3c3430);
        b.block(at(j * 0.107, 0.45, 0.303), spine, V::new(0.053, 0.041, 0.023), EDGE);
    }
    b.block(at(0., 0.224, 0.253), spine, V::new(0.306, 0.112, 0.127), LEATHER);
    b.block(at(0., 0.322, 0.29), spine, V::new(0.139, 0.041, 0.021), 0xff883e);
    let aim = facing * Quat::from_rotation_x(rig.recoil * 0.13);
    let stock = at(0.148, 0.523, -0.14) + aim * V::Z * (rig.recoil * 0.057);
    for side in [-1., 1.] {
        let shoulder = at(side * 0.23, 0.525, 0.);
        let hand = if armed {
            if side > 0. {
                stock + aim * V::new(0., -0.08, -0.18)
            } else {
                stock + aim * V::new(-0.075, -0.026, -0.38)
            }
        } else {
            at(side * 0.28, 0.096 + 0.06 * twist.abs(), -0.092 - side * twist * 0.3)
        };
        let elbow = joint(shoulder, hand, spine * V::new(side * 0.52, -0.64, 1.), 0.341, 0.321);
        b.link(shoulder, elbow, 0.15, 0.15, 0x374352);
        b.shape(shoulder, spine, V::new(0.201, 0.209, 0.219), outfit, true);
        b.oval(elbow, spine, V::splat(0.151), BLACK);
        b.link(elbow, hand, 0.136, 0.132, LEATHER);
        b.oval(hand, aim, V::splat(0.132), RIG);
    }
    if armed {
        let gun = |y, z| stock + aim * V::new(0., y, z);
        b.block(gun(0., -0.3), aim, V::new(0.093, 0.116, 0.64), BLACK);
        b.block(gun(0.015, -0.755), aim, V::new(0.044, 0.045, 0.371), 0x44494e);
        b.block(gun(0.015, -0.934), aim, V::new(0.069, 0.065, 0.124), RIG);
        b.block(gun(0.082, -0.25), aim, V::new(0.065, 0.071, 0.131), BLACK);
        if rig.firing {
            b.oval(gun(0.014, -1.08), aim, V::new(0.112, 0.11, 0.245), 0xffac27);
            b.oval(gun(0.014, -1.14), aim, V::new(0.072, 0.066, 0.19), 0xffee98);
        }
    }
}
