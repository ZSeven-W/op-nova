//! A persistent gait per actor. Foot contacts are stored in the moving ground
//! frame, so a stationary camera and a scrolling track do not cause foot sliding.
use crate::ui::program_ui::{color, number};
use anyhow::{Result, ensure};
use jian_ui::scene3d::{Object3d, Quat, Vec3 as V};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    f32::consts::{PI, TAU},
    rc::Rc,
};

#[path = "motion_body.rs"]
mod body;
#[derive(Default)]
pub struct Motion {
    rigs: BTreeMap<String, Rig>,
    pub objects: Rc<Vec<Object3d>>,
}
impl Motion {
    pub fn advance(&mut self, commands: &[Value], dt: f32) -> Result<()> {
        if self.rigs.is_empty() && !commands.iter().any(|c| c[0] == "actor") {
            return Ok(());
        }
        let mut live = BTreeSet::new();
        let mut objects = vec![];
        for c in commands.iter().filter(|c| c[0] == "actor") {
            let id = c[1].as_str().unwrap_or_default();
            ensure!(
                !id.is_empty() && id.len() <= 64 && live.len() < 24 && live.insert(id.to_owned()),
                crate::i18n::tr("角色编号必须唯一，最多 24 个", "Actor ids must be unique (max 24)")
            );
            let root = V::new(number(&c[2]), number(&c[3]), number(&c[4]));
            let yaw = number(&c[5]);
            let size = number(&c[6]).clamp(0.25, 8.) / 1.82;
            let run = number(&c[7]).clamp(-12., 12.);
            let armed = c[8] == "rifle";
            let fire = c[9].as_bool().unwrap_or(false);
            let outfit = color(&c[10]);
            let rig = self.rigs.entry(id.into()).or_insert_with(|| Rig::new(root));
            rig.advance(root, yaw, run, size, dt, fire);
            body::draw(&mut objects, rig, yaw, size, armed, outfit);
        }
        self.rigs.retain(|id, _| live.contains(id));
        self.objects = Rc::new(objects);
        Ok(())
    }
}
#[derive(Clone, Copy)]
struct Foot {
    pos: V,
    planted: bool,
    departure: V,
    roll: f32,
}
impl Foot {
    fn new(side: f32) -> Self {
        let pos = V::new(side * 0.145, 0.104, 0.);
        Self { pos, planted: true, departure: pos, roll: 0. }
    }
}
struct Rig {
    root: V,
    velocity: V,
    acceleration: V,
    stride: f32,
    weight: f32,
    feet: [Foot; 2],
    recoil: f32,
    firing: bool,
    facing: f32,
}
impl Rig {
    fn new(root: V) -> Self {
        Self {
            root,
            velocity: V::ZERO,
            acceleration: V::ZERO,
            stride: 0.06,
            weight: 0.,
            feet: [Foot::new(-1.), Foot::new(1.)],
            recoil: 0.,
            firing: false,
            facing: 0.,
        }
    }
    fn advance(&mut self, root: V, yaw: f32, run: f32, scale: f32, dt: f32, fire: bool) {
        let dt = dt.clamp(0.001, 0.08);
        let facing = Quat::from_rotation_y(yaw);
        let mut delta = (root - self.root) / scale;
        if delta.length() > 2.0 {
            *self = Self::new(root);
            delta = V::ZERO;
        }
        self.root = root;
        delta.y = 0.;
        delta += facing * V::NEG_Z * (run * dt / scale);
        let moving = (delta / dt).clamp_length_max(12.);
        let n = (dt * 120.).ceil() as usize;
        for _ in 0..n {
            self.step(moving, facing, dt / n as f32);
        }
        self.recoil *= (-dt * 24.).exp();
        if fire && !self.firing {
            self.recoil = 1.
        }
        self.firing = fire;
    }
    fn step(&mut self, travel: V, facing: Quat, dt: f32) {
        let prior = self.velocity;
        self.velocity = self.velocity.lerp(travel, 1. - (-dt * 19.).exp());
        self.acceleration = self
            .acceleration
            .lerp(((self.velocity - prior) / dt).clamp_length_max(30.), 1. - (-dt * 15.).exp());
        let speed = self.velocity.length();
        let running = ((speed - 1.5) / 2.5).clamp(0., 1.);
        let activity = (speed / 1.25).clamp(0., 1.);
        self.weight += (activity - self.weight) * (1. - (-dt * 20.).exp());
        let local = facing.inverse() * self.velocity;
        // Keep the torso facing the aim direction. The hips and feet turn
        // into the travel vector instead of crossing through one another.
        let desired = (-local.x).atan2(local.z.abs().max(0.3)).clamp(-1.12, 1.12) * activity;
        self.facing += (desired - self.facing) * (1. - (-dt * 18.).exp());
        let forward = self.velocity.normalize_or_zero();
        let right = facing * Quat::from_rotation_y(self.facing) * V::X;
        let rate = (0.78 + speed * 0.25).min(3.1);
        let contact = (0.57 - 0.24 * running).min(0.78 * rate / speed.max(0.01));
        self.stride = (self.stride + dt * rate * activity).fract();
        for (idx, foot) in self.feet.iter_mut().enumerate() {
            let side = idx as f32 * 2. - 1.;
            let neutral = right * (side * 0.145) + V::Y * 0.104;
            let phase = (self.stride + idx as f32 * 0.5).fract();
            let half = forward * (speed * contact * 0.5 / rate);
            if speed < 0.17 {
                foot.pos = foot.pos.lerp(neutral, 1. - (-dt * 24.).exp());
                foot.roll *= (-dt * 20.).exp();
                foot.planted = true;
            } else if phase < contact {
                if !foot.planted {
                    foot.pos = neutral + half;
                    foot.planted = true;
                }
                // Cancel actual ground displacement for the entire stance.
                foot.pos -= travel * dt;
                foot.pos.y = 0.104;
                foot.roll = 0.;
                if (foot.pos - neutral).length() > 0.57 {
                    foot.pos = neutral + (foot.pos - neutral).clamp_length_max(0.57);
                }
            } else {
                if foot.planted {
                    foot.departure = foot.pos;
                    foot.planted = false;
                }
                let u = (phase - contact) / (1. - contact);
                let smooth = u * u * (3. - 2. * u);
                let lift = (PI * u).sin().max(0.);
                foot.pos = foot.departure.lerp(neutral + half, smooth)
                    - forward * (0.15 * (TAU * u).sin() * self.weight)
                    + right * (side * lift * 0.038);
                foot.pos.y = 0.104 + (0.11 + running * 0.25) * self.weight * lift.powf(1.3);
                foot.roll = (-0.6 * (TAU * u).sin() - 0.33 * lift) * self.weight;
            }
        }
    }
    fn pelvis(&self, face: Quat) -> V {
        let bounce = (self.stride * TAU * 2. - 0.7).cos();
        let bob = (0.055 * bounce - 0.065) * self.weight;
        let lateral = -(self.stride * TAU - 0.9).cos() * 0.04 * self.weight;
        let mut hip = V::Y * (0.971 + bob) + face * V::X * lateral;
        // Lower the pelvis when a foot is planted far from the body.
        for (i, f) in self.feet.iter().enumerate() {
            let r = hip + face * V::X * ((i as f32 * 2. - 1.) * 0.112) - f.pos;
            let horizontal = r.x * r.x + r.z * r.z;
            hip.y = hip.y.min(f.pos.y + (0.904_f32.powi(2) - horizontal).max(0.0).sqrt());
        }
        hip
    }
}
fn joint(start: V, end: V, pole: V, a: f32, b: f32) -> V {
    let axis = (end - start).try_normalize().unwrap_or(V::NEG_Y);
    let distance = (end - start).length().clamp((a - b).abs() + 0.0001, a + b - 0.0001);
    let along = (a * a - b * b + distance * distance) / (2. * distance);
    let across = (a * a - along * along).max(0.).sqrt();
    let bend =
        (pole - axis * pole.dot(axis)).try_normalize().unwrap_or_else(|| axis.any_orthonormal_vector());
    start + axis * along + bend * across
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_foot_locks_to_ground_while_the_other_swings() {
        let mut gait = Rig::new(V::ZERO);
        let mut contacts = [0; 2];
        let mut lifts = [0; 2];
        let mut x = 0.;
        let dt = 1. / 120.;
        for i in 0..480 {
            let old = gait.feet;
            let dx = if i < 240 { 2.4 * dt } else { -2.4 * dt };
            x += dx;
            gait.advance(V::new(x, 0., 0.), 0., 5.2, 1., dt, false);
            for j in 0..2 {
                let f = gait.feet[j];
                if i > 80 && f.planted && old[j].planted {
                    let slip = f.pos - old[j].pos + V::new(dx, 0., -5.2 * dt);
                    assert!(slip.length() < 0.001, "foot drift {slip:?}");
                    contacts[j] += 1;
                }
                if f.pos.y > 0.30 {
                    lifts[j] += 1
                }
                assert!(f.pos.y >= 0.1039);
            }
        }
        assert!(contacts.iter().all(|n| *n > 65) && lifts.iter().all(|n| *n > 75));
    }
    #[test]
    fn real_actors_turn_bend_and_release_without_reusing_other_poses() -> Result<()> {
        let mut animation = Motion::default();
        let person = |id, x, firing| {
            serde_json::json!(["actor", id, x, 0, 0, 0, 1.82, 5.2, "rifle", firing, "#526b77"])
        };
        let mut x = 0.;
        for i in 0..180 {
            x += if i < 90 { 0.08 } else { -0.08 };
            animation.advance(&[person("player", x, i % 6 == 0), person("npc", 0., false)], 1. / 60.)?;
            assert!(animation.objects.iter().all(|p| p.transform.is_finite()));
            if i == 70 {
                assert!(animation.rigs["player"].facing < -0.5)
            }
            if i == 160 {
                assert!(animation.rigs["player"].facing > 0.5)
            }
            assert!(animation.rigs["npc"].facing.abs() < 1e-6);
        }
        animation.advance(&[], 1. / 60.)?;
        assert!(animation.rigs.is_empty() && animation.objects.is_empty());
        assert!(animation.advance(&[person("x", 0., false), person("x", 2., false)], 1. / 30.).is_err());
        Ok(())
    }
    #[test]
    fn moving_ground_changes_legs_even_when_camera_and_player_stay_centered() -> Result<()> {
        let mut gait = Motion::default();
        let cmd =
            serde_json::json!(["actor", "hero", 0., 0., 0., 0., 1.82, 4.8, "rifle", false, "#345678"]);
        gait.advance(std::slice::from_ref(&cmd), 1. / 30.)?;
        let first = gait.objects.clone();
        for _ in 0..6 {
            gait.advance(std::slice::from_ref(&cmd), 1. / 30.)?
        }
        assert!(gait.objects.len() > 40);
        assert_ne!(first[2].transform, gait.objects[2].transform);
        assert_ne!(first[9].transform, gait.objects[9].transform);
        Ok(())
    }
}

#[cfg(test)]
mod integration {
    use super::*;
    use crate::program::{Machine, Program};
    #[test]
    fn actor_only_scene_uses_depth_and_resets_on_restart() -> Result<()> {
        let spec = Program {
            parameters: vec![],
            portrait: true,
            goal: "Run".into(),
            controls: "A/D".into(),
            systems: vec!["Run".into()],
            code: r#"function frame(dt,i,g){
                  g.camera(0,5,6,0,1,0);
                  g.actor("runner",0,0,0,{weapon:"rifle",runSpeed:5.2,fire:i.fire});
            }"#
            .into(),
        };
        assert_eq!(spec.dimension()?, "3D");
        let mut run = Machine::new(&spec, &Default::default())?;
        let original = run.motion.objects.clone();
        let scene = crate::space::build(&run.commands, &Default::default(), 9. / 16., &original)?;
        assert_eq!(scene.objects.len(), original.len());
        run.pause(true);
        run.step(1. / 30.)?;
        assert_eq!(run.motion.objects, original);
        run.pause(false);
        run.input.fire = true;
        run.step(1. / 30.)?;
        assert!(run.motion.objects.len() > original.len());
        let restarted = Machine::new(&spec, &Default::default())?;
        assert_eq!(restarted.motion.objects, original);
        Ok(())
    }
}
