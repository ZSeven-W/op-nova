//! Real-time top-down survival. Fixed steps are shared by human input and the director.
use crate::i18n::tr;
use jian_ui::Point2D as V;
use serde::{Deserialize, Serialize};
use std::{f32::consts::TAU, time::Instant};

pub const FIELD: V = V::new(1440., 810.);
pub const STEP: f32 = 1. / 60.;
pub fn perk_name(i: usize) -> &'static str {
    [
        tr("扇形弹幕", "Spread Shot"),
        tr("轨道刃", "Orbit Blades"),
        tr("连锁电弧", "Chain Lightning"),
        tr("引力场", "Gravity Field"),
        tr("超频核心", "Overclock"),
        tr("修复装甲", "Armor Repair"),
    ][i]
}
pub fn perk_description(i: usize) -> &'static str {
    [
        tr("每次齐射多两枚弹丸", "Fire two more shots per volley"),
        tr("增加两枚环绕飞刃", "Add two orbiting blades"),
        tr("雷击连续弹跳至敌群", "Lightning jumps between foes"),
        tr("扩大晶体吸附范围", "Collect crystals from farther away"),
        tr("射速与伤害同时提升", "Boost fire rate and damage"),
        tr("恢复 40 生命并强化护盾", "Restore 40 HP and boost shields"),
    ][i]
}
pub const TINT: [u32; 6] = [0x63dfff, 0xffc059, 0xc5a0ff, 0x68fbd0, 0xff83a6, 0x8ceba3];
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    pub speed: f32,
    pub density: f32,
    pub boss_after: f32,
}
impl Default for Config {
    fn default() -> Self {
        Self { speed: 290., density: 1., boss_after: 32. }
    }
}
impl Config {
    pub fn load(lib: &crate::library::Library) -> anyhow::Result<Self> {
        Ok(match std::fs::read(lib.0.join("survival.json")) {
            Ok(raw) => serde_json::from_slice(&raw)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::default(),
            Err(e) => return Err(e.into()),
        })
    }

    pub fn bound(&mut self) {
        self.speed = self.speed.clamp(180., 460.);
        self.density = self.density.clamp(0.5, 2.0);
        self.boss_after = self.boss_after.clamp(18., 90.);
    }
}
#[derive(Clone, Copy)]
pub struct Enemy {
    pub p: V,
    pub kind: u8,
    pub hp: f32,
    pub cooldown: f32,
    pub face: f32,
    pub flash: f32,
}
impl Enemy {
    pub fn radius(self) -> f32 {
        [16., 21., 29., 74.][self.kind as usize]
    }
}
#[derive(Clone, Copy)]
pub struct Shot {
    pub p: V,
    pub v: V,
    pub red: bool,
    pub age: f32,
}
#[derive(Clone, Copy)]
pub struct Spark {
    pub p: V,
    pub v: V,
    pub color: u32,
    pub life: f32,
    pub max: f32,
}
#[derive(Clone, Copy)]
pub struct Arc {
    pub a: V,
    pub b: V,
    pub life: f32,
}
#[derive(Clone)]
pub struct Arena {
    pub cfg: Config,
    pub now: f32,
    pub hero: V,
    pub facing: f32,
    pub aim: f32,
    pub velocity: V,
    pub hp: i32,
    pub kills: u32,
    pub combo: u32,
    pub streak: f32,
    pub xp: u32,
    pub level: u32,
    pub perks: [u32; 6],
    pub enemies: Vec<Enemy>,
    pub shots: Vec<Shot>,
    pub sparks: Vec<Spark>,
    pub gems: Vec<V>,
    pub arcs: Vec<Arc>,
    pub boss: bool,
    pub ended: i8,
    pub choices: Option<[usize; 3]>,
    pub pick_time: f32,
    pub paused: bool,
    pub editing: bool,
    pub invuln: f32,
    pub hurt: f32,
    pub dash: f32,
    pub recharge: f32,
    pub pulse: f32,
    pub auto: bool,
    pub input: [bool; 4],
    pub target: Option<V>,
    pub prev: Instant,
    pub serial: u64,
    pub step_count: usize,
    pub flash: f32,
    pub message: String,
    fire: f32,
    spawn: f32,
    lightning: f32,
    seed: u32,
    acc: f32,
    direction: V,
}
pub fn unit(a: f32) -> V {
    V::new(a.cos(), a.sin())
}
pub fn angle(v: V) -> f32 {
    v.y.atan2(v.x)
}
impl Arena {
    pub fn new(mut cfg: Config, auto: bool) -> Self {
        cfg.bound();
        let mut s = Self {
            cfg,
            now: 0.,
            hero: FIELD * 0.5,
            facing: 0.,
            aim: 0.,
            velocity: V::ZERO,
            hp: 100,
            kills: 0,
            combo: 0,
            streak: 0.,
            xp: 0,
            level: 1,
            perks: [0; 6],
            enemies: vec![],
            shots: vec![],
            sparks: vec![],
            gems: vec![],
            arcs: vec![],
            boss: false,
            ended: 0,
            choices: None,
            pick_time: 0.,
            paused: false,
            editing: false,
            invuln: 0.7,
            hurt: 0.,
            dash: 0.,
            recharge: 0.,
            pulse: 0.,
            auto,
            input: [false; 4],
            target: None,
            prev: Instant::now(),
            serial: 0,
            step_count: 0,
            flash: 0.,
            message: String::new(),
            fire: 0.,
            spawn: 0.,
            lightning: 0.,
            seed: if auto {
                73191
            } else {
                std::time::UNIX_EPOCH.elapsed().unwrap_or_default().subsec_nanos()
            },
            acc: 0.,
            direction: V::X,
        };
        for i in 0..28 {
            let t = i as f32 * 2.4;
            let r = if i < 13 { 170. + s.rand() * 106. } else { 330. + s.rand() * 230. };
            let p = s.hero + unit(t) * r * V::new(1.28, 0.82);
            s.add(p, if i % 6 == 1 { 1 } else { 0 });
        }
        s
    }
    fn rand(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.
    }
    pub fn need(&self) -> u32 {
        9 + self.level * 3
    }
    pub fn blade(&self, i: u32) -> V {
        let theta = self.now * 3.8 + TAU * i as f32 / (self.perks[1] * 2).max(1) as f32;
        self.hero + unit(theta) * (114. + (self.now * 3.).sin() * 14.)
    }
    fn add(&mut self, p: V, kind: u8) {
        let cooldown = if kind == 3 { 0.73 } else { 0.8 + self.rand() * 2. };
        self.enemies.push(Enemy {
            p,
            kind,
            hp: [9., 19., 38., 810.][kind as usize],
            cooldown,
            face: angle(self.hero - p),
            flash: 0.,
        });
    }
    fn spray(&mut self, p: V, color: u32, n: usize, force: f32) {
        for _ in 0..n {
            let v = unit(self.rand() * TAU) * (0.2 + self.rand()) * force;
            let life = 0.18 + self.rand() * 0.34;
            self.sparks.push(Spark { p, v, color, life, max: life });
        }
    }
    fn offered(&mut self) -> [usize; 3] {
        let mut opts = match self.level {
            2 => [0, 1, 2],
            3 => [2, 4, 3],
            4 => [1, 0, 5],
            _ => {
                let i = (self.rand() * 6.) as usize;
                [i, (i + 2) % 6, (i + 4) % 6]
            }
        };
        for j in 0..3 {
            if self.perks[opts[j]] >= 3 {
                if let Some(next) = (0..6).find(|i| self.perks[*i] < 3 && !opts.contains(i)) {
                    opts[j] = next;
                }
            }
        }
        opts
    }
    pub fn select(&mut self, slot: usize) {
        let Some(options) = self.choices.take() else { return };
        let id = options[slot];
        self.perks[id] = (self.perks[id] + 1).min(5);
        if id == 5 {
            self.hp = (self.hp + 40).min(100);
        }
        self.invuln = 0.7;
        self.fire = 0.;
        self.flash = 0.86;
        self.message = format!("{}   Lv.{}", perk_name(id), self.perks[id]);
        self.spray(self.hero, TINT[id], 36, 340.);
        self.prev = Instant::now();
    }
    fn manual_dir(&self) -> V {
        if let Some(target) = self.target {
            let d = target - self.hero;
            return if d.length_squared() < 16. { V::ZERO } else { (d / 24.).clamp_length_max(1.) };
        }
        V::new(
            self.input[1] as u8 as f32 - self.input[0] as u8 as f32,
            self.input[3] as u8 as f32 - self.input[2] as u8 as f32,
        )
        .normalize_or_zero()
    }
    pub fn boost(&mut self) {
        if self.recharge > 0. || self.paused || self.editing || self.choices.is_some() || self.ended != 0 {
            return;
        }
        if !self.auto && self.manual_dir().length_squared() > 0.01 {
            self.direction = self.manual_dir().normalize();
        }
        self.dash = 0.175;
        self.recharge = 2.25;
        self.invuln = 0.46;
        self.pulse = 0.5;
        self.spray(self.hero, 0x5eeafa, 34, 540.);
        self.shots.retain(|s| !s.red || s.p.distance(self.hero) > 200.);
    }
    pub fn restart(&mut self, auto: bool) {
        *self = Self::new(self.cfg.clone(), auto);
    }
    pub fn tick(&mut self) -> bool {
        let now = Instant::now();
        self.acc += now.duration_since(self.prev).as_secs_f32().min(0.12);
        self.prev = now;
        let redraw = self.acc >= STEP
            && !self.editing
            && !self.paused
            && self.ended == 0
            && (self.auto || self.choices.is_none() || self.pick_time < 0.4);
        while self.acc >= STEP {
            self.acc -= STEP;
            self.step();
        }
        redraw
    }
    fn hit(&mut self, n: i32) {
        if self.invuln > 0. {
            return;
        }
        self.invuln = 0.65;
        self.hurt = 0.33;
        self.hp = (self.hp - (n - self.perks[5] as i32 * 2).max(3)).max(0);
        self.combo = 0;
        self.spray(self.hero, 0xff4767, 19, 280.);
        if self.hp == 0 {
            self.ended = -1;
        }
    }
    fn steer(&mut self) -> V {
        if !self.auto {
            return self.manual_dir();
        }
        // Steer towards a point ahead on a continuous curve. Project hazards onto
        // the turn axis instead of instantly reversing direction at a threshold.
        let a = self.now * 0.79 - 0.58;
        let goal = FIELD * 0.5 + V::new(392. * a.cos(), 208. * (a * 1.42).sin());
        let delta = goal - self.hero;
        let mut v = delta.normalize_or_zero() * 0.94;
        let tangent = V::new(-v.y, v.x);
        let mut danger = 0.0f32;
        for e in &self.enemies {
            let d = self.hero - e.p;
            let strength = (1. - ((d.length() - e.radius()) / 105.)).clamp(0., 1.);
            let sign = if d.dot(tangent) >= 0. { 1. } else { -1. };
            v += tangent * sign * strength * strength * 1.6;
            danger = danger.max(strength);
        }
        for s in self.shots.iter().filter(|s| s.red) {
            let d = self.hero - s.p - s.v * 0.12;
            let risk = (1. - d.length() / 67.).clamp(0., 1.);
            v += d.normalize_or_zero() * risk * risk * 1.75;
        }
        let dir = v.normalize_or_zero();
        let clear = self.hero + dir * 210.;
        if self.recharge <= 0.
            && (self.now > 0.42 && self.now < 0.55 || danger > 0.67)
            && delta.length() > 180.
            && clear.x > 75.
            && clear.x < FIELD.x - 75.
            && clear.y > 122.
            && clear.y < FIELD.y - 95.
        {
            self.direction = dir;
            self.boost();
        }
        dir * (delta.length() / 115.).clamp(0.5, 1.)
    }
    fn arc(&mut self) {
        let mut a = self.hero;
        let mut chain = vec![];
        for _ in 0..(2 + self.perks[2] * 2) {
            let near = self
                .enemies
                .iter()
                .enumerate()
                .filter(|(i, e)| !chain.contains(i) && e.hp > 0. && e.p.distance(a) < 400.)
                .min_by(|(_, l), (_, r)| l.p.distance_squared(a).total_cmp(&r.p.distance_squared(a)))
                .map(|(i, _)| i);
            let Some(i) = near else { break };
            let e = &mut self.enemies[i];
            e.hp -= 21.;
            e.flash = 0.17;
            self.arcs.push(Arc { a, b: e.p, life: 0.26 });
            a = e.p;
            chain.push(i);
        }
    }
    pub fn step(&mut self) {
        if self.paused || self.editing || self.ended != 0 {
            return;
        }
        self.serial += 1;
        if let Some(options) = self.choices {
            self.pick_time += STEP;
            if self.auto && self.pick_time >= 1.18 {
                let id = if self.hp < 50 && options.contains(&5) {
                    5
                } else {
                    [0, 2, 1, 4, 0, 2, 1, 4][(self.level as usize - 2) % 8]
                };
                self.select(options.iter().position(|&o| o == id).unwrap_or(0));
            }
            return;
        }
        self.step_count += 1;
        self.now = self.step_count as f32 * STEP;
        for t in [
            &mut self.invuln,
            &mut self.hurt,
            &mut self.dash,
            &mut self.recharge,
            &mut self.pulse,
            &mut self.flash,
            &mut self.streak,
        ] {
            *t = (*t - STEP).max(0.);
        }
        self.sparks.retain_mut(|p| {
            p.p += p.v * STEP;
            p.v *= 0.96;
            p.life -= STEP;
            p.life > 0.
        });
        self.arcs.retain_mut(|a| {
            a.life -= STEP;
            a.life > 0.
        });
        let drive = if self.dash > 0. { self.direction } else { self.steer() };
        if self.dash > 0. {
            // Lock direction for a short burst and ease out within the dash itself.
            let power = (self.dash / 0.175 * std::f32::consts::FRAC_PI_2).sin();
            self.velocity = self.direction * (self.cfg.speed + 1150. * power);
        } else {
            let desired = drive * self.cfg.speed;
            let response = if self.auto {
                0.13
            } else if drive.length_squared() < 0.01 {
                0.68
            } else {
                0.43
            };
            self.velocity = self
                .velocity
                .clamp_length_max(self.cfg.speed)
                .lerp(desired, response)
                .clamp_length_max(self.cfg.speed);
            if self.velocity.length_squared() < 1. {
                self.velocity = V::ZERO;
            }
            if self.velocity.length() > 30. {
                self.direction = self.velocity.normalize();
            }
        }
        let turn = angle(self.direction) - self.facing;
        self.facing += turn.sin().atan2(turn.cos()).clamp(-0.28, 0.28);
        let intended = self.hero + self.velocity * STEP;
        self.hero = intended.clamp(V::new(48., 98.), FIELD - V::new(48., 70.));
        if intended.x != self.hero.x {
            self.velocity.x = 0.;
        }
        if intended.y != self.hero.y {
            self.velocity.y = 0.;
        }
        if self.now >= self.cfg.boss_after && !self.boss {
            self.boss = true;
            self.add(V::new(if self.hero.x > 720. { 138. } else { 1302. }, 372.), 3);
            for i in 0..18 {
                self.add(
                    FIELD * 0.5 + unit(i as f32 * TAU / 18.) * V::new(661., 350.),
                    if i % 5 == 0 { 1 } else { 0 },
                );
            }
            self.flash = 1.45;
            self.message = tr("警报   /   赤曜母舰进入战区", "Alert   /   Crimson Flagship inbound").into();
        }
        self.spawn -= STEP;
        if self.spawn <= 0. && self.enemies.len() < 106 {
            let side = (self.rand() * 4.) as i32;
            let n = self.rand();
            let p = match side {
                0 => V::new(-30., n * 810.),
                1 => V::new(1470., n * 810.),
                2 => V::new(n * 1440., -25.),
                _ => V::new(n * 1440., 835.),
            };
            let x = self.rand();
            self.add(
                p,
                if x < 0.11 && self.now > 5. {
                    2
                } else if x < 0.39 {
                    1
                } else {
                    0
                },
            );
            if self.boss && self.rand() < 0.36 {
                self.add(V::new(FIELD.x - p.x, FIELD.y - p.y), 0);
            }
            self.spawn = (0.20 - self.now * 0.0046).max(0.073) / self.cfg.density;
        }
        self.fire -= STEP;
        self.lightning -= STEP;
        if self.perks[2] > 0 && self.lightning <= 0. {
            self.arc();
            self.lightning = 1.1;
        }
        if let Some(target) = self
            .enemies
            .iter()
            .filter(|e| e.hp > 0.)
            .min_by(|a, b| a.p.distance_squared(self.hero).total_cmp(&b.p.distance_squared(self.hero)))
        {
            let theta = angle(target.p - self.hero);
            self.aim = theta;
            if self.fire <= 0. {
                let spread = self.perks[0] as i32;
                for j in -spread..=spread {
                    let d = unit(theta + j as f32 * 0.165);
                    self.shots.push(Shot { p: self.hero + d * 19., v: d * 850., red: false, age: 0. });
                }
                self.fire = 0.174 / (1. + self.perks[4] as f32 * 0.21);
            }
        }
        let mut contact = 0;
        let blades: Vec<V> = (0..2 * self.perks[1]).map(|i| self.blade(i)).collect();
        for (i, e) in self.enemies.iter_mut().enumerate() {
            let dir = (self.hero - e.p).normalize_or_zero();
            let side = V::new(-dir.y, dir.x);
            let dist = self.hero.distance(e.p);
            e.face = angle(dir);
            e.flash = (e.flash - STEP).max(0.);
            e.cooldown -= STEP;
            let speed = match e.kind {
                0 => 120. + self.now.min(40.) * 1.65,
                1 => 97.,
                2 => 64.,
                _ => 76.,
            };
            let drift = (self.now * 2.2 + i as f32).sin();
            let mv = if e.kind == 1 && dist < 320. {
                dir * 0.16 + side * drift
            } else if e.kind == 3 && dist < 305. {
                side * drift
            } else {
                dir + side * drift * 0.26
            };
            e.p += mv * speed * STEP;
            if e.cooldown <= 0. && (e.kind == 1 || e.kind == 3) {
                let n = if e.kind == 3 { 14 } else { 1 };
                for k in 0..n {
                    let d = unit(e.face + TAU * k as f32 / n as f32);
                    self.shots.push(Shot {
                        p: e.p + d * e.radius(),
                        v: d * if e.kind == 3 { 213. } else { 182. },
                        age: 0.,
                        red: true,
                    });
                }
                e.cooldown = if e.kind == 3 { if e.hp < 405. { 0.62 } else { 0.98 } } else { 2.8 };
            }
            if self.dash > 0. && dist < e.radius() + 56. {
                e.hp -= 18.;
                e.flash = 0.13;
            }
            if blades.iter().any(|p| e.p.distance(*p) < e.radius() + 21.) {
                e.hp -= 6.;
                e.flash = 0.14;
            }
            if dist < e.radius() + 16. {
                contact = if e.kind == 3 { 28 } else { 12 };
                e.p -= dir * 8.;
            }
        }
        if contact > 0 {
            self.hit(contact);
        }
        let mut clipped = false;
        self.shots.retain_mut(|s| {
            s.p += s.v * STEP;
            s.age += STEP;
            if s.age > 4. || s.p.x < -48. || s.p.y < -48. || s.p.x > 1488. || s.p.y > 858. {
                return false;
            }
            if s.red {
                if s.p.distance(self.hero) < 21. {
                    clipped = true;
                    return false;
                }
            } else if let Some(e) =
                self.enemies.iter_mut().find(|e| e.hp > 0. && s.p.distance(e.p) < e.radius() + 7.)
            {
                e.hp -= 11. + self.perks[4] as f32 * 4.;
                e.flash = 0.12;
                return false;
            }
            true
        });
        if clipped {
            self.hit(10);
        }
        let mut i = 0;
        while i < self.enemies.len() {
            if self.enemies[i].hp > 0. {
                i += 1;
                continue;
            }
            let e = self.enemies.swap_remove(i);
            self.kills += 1;
            self.combo = if self.streak > 0. { self.combo + 1 } else { 1 };
            self.streak = 1.6;
            self.spray(
                e.p,
                if e.kind == 1 { 0xb299ff } else { 0xff9952 },
                if e.kind == 3 { 94 } else { 13 },
                330.,
            );
            self.gems.push(e.p);
            if e.kind == 3 && self.hp > 0 {
                self.ended = 1;
                self.shots.clear();
            }
        }
        let radius = 193. + self.perks[3] as f32 * 100.;
        self.gems.retain_mut(|p| {
            let d = self.hero - *p;
            let len = d.length();
            if len < 29. {
                self.xp += 1;
                return false;
            }
            if len < radius {
                *p += d.normalize_or_zero() * STEP * (720. - len.min(480.));
            }
            true
        });
        if self.xp >= self.need() && self.level < 16 && self.ended == 0 {
            self.xp -= self.need();
            self.level += 1;
            self.pick_time = 0.;
            self.choices = Some(self.offered());
            self.target = None;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn beam_director_and_manual() {
        let mut g = Arena::new(Config::default(), true);
        let mut last = 1;
        for i in 0..5400 {
            g.step();
            if last != g.level || g.ended != 0 || i % 300 == 0 {
                println!(
                    "{i}: t {:.2} hp {} kills {} lv {} {:?} result {}",
                    g.now, g.hp, g.kills, g.level, g.perks, g.ended
                );
                last = g.level;
            }
            if g.ended != 0 {
                break;
            }
        }
        assert_eq!(g.ended, 1);
        let mut hand = Arena::new(Config::default(), false);
        hand.input[0] = true;
        for _ in 0..8 {
            hand.step();
        }
        assert!(hand.hero.x < 720.);
        let speed = hand.velocity.length();
        assert!(speed <= hand.cfg.speed + 0.01);
        let before = hand.hero;
        hand.input = [false; 4];
        for _ in 0..8 {
            hand.step();
        }
        assert!(hand.hero.distance(before) < 3.5);
        hand.input[3] = true;
        hand.boost();
        assert!(hand.direction.y > 0.99);
        assert!(hand.recharge > 2.);
        hand.xp = 100;
        hand.step();
        let tick = hand.step_count;
        hand.step();
        assert_eq!(tick, hand.step_count);
        hand.select(0);
        assert_eq!(hand.perks[0], 1);
        hand = Arena::new(Config::default(), true);
        hand.auto = false;
        for _ in 0..7500 {
            if hand.choices.is_some() {
                hand.select(2);
            }
            hand.step();
            if hand.ended != 0 {
                break;
            }
        }
        assert_eq!(hand.ended, -1);
    }
}

impl crate::studio::Nova {
    pub fn start_survival(&mut self, auto: bool) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.busy.is_none(),
            tr("请等待当前任务结束", "Wait for the current task to finish")
        );
        self.replay = None;
        self.typing = false;
        self.menu = None;
        self.panel.open = false;
        self.drag = None;
        let cfg = Config::load(&self.lib)?;
        self.arena = Some(Arena::new(cfg, auto));
        Ok(())
    }
    pub fn survival_key(&mut self, code: winit::keyboard::KeyCode, pressed: bool, repeat: bool) {
        use winit::keyboard::KeyCode::*;
        let Some(g) = self.arena.as_mut() else { return };
        if code == Escape && pressed && !repeat {
            if g.editing {
                g.editing = false;
            } else {
                self.arena = None;
            }
            return;
        }
        if !self.player_only && code == Tab && pressed && !repeat {
            g.editing = !g.editing;
            g.input = [false; 4];
            return;
        }
        if g.editing {
            return;
        }
        let axis = match code {
            KeyA | ArrowLeft => Some(0),
            KeyD | ArrowRight => Some(1),
            KeyW | ArrowUp => Some(2),
            KeyS | ArrowDown => Some(3),
            _ => None,
        };
        if let Some(i) = axis {
            g.input[i] = pressed;
            if pressed {
                g.auto = false;
                g.target = None;
            }
        }
        if !pressed || repeat {
            return;
        }
        match code {
            F8 => {
                if g.auto && g.ended == 0 {
                    g.auto = false;
                } else {
                    g.restart(true);
                }
            }
            KeyR => g.restart(false),
            KeyP if g.ended == 0 => {
                g.paused = !g.paused;
                g.input = [false; 4];
            }
            Space if g.choices.is_none() => {
                g.auto = false;
                g.boost();
            }
            Digit1 | Digit2 | Digit3 if g.choices.is_some() && !g.paused => {
                g.auto = false;
                g.select(if code == Digit1 {
                    0
                } else if code == Digit2 {
                    1
                } else {
                    2
                });
            }
            _ => (),
        }
    }
}

/// Real renderer with deterministic 60 Hz gameplay and 30 fps frame transport.
pub fn frames(lib: crate::library::Library) -> anyhow::Result<()> {
    use crate::studio::Nova;
    use std::io::Write;
    let mut s = Nova::new(lib)?;
    s.start_survival(true)?;
    let mut host = jian_ui::WgpuWindowHost::new_offscreen(1920, 1080, 4. / 3.)?;
    let view = host.new_entity(|_| s);
    host.mount_root_view(&view);
    let mut out = std::io::stdout().lock();
    let mut tail = 0;
    for i in 0..3600 {
        let finished = host.update_entity(&view, |s, cx| {
            let g = s.arena.as_mut().unwrap();
            for _ in 0..2 {
                g.step();
            }
            if std::env::var_os("OP_NOVA_FRAME_LOG").is_some() {
                eprintln!(
                    "frame {i} {:.2} {} {} {} {} {} {} {} {} {}",
                    g.now,
                    g.hp,
                    g.level,
                    g.kills,
                    u8::from(g.choices.is_some()),
                    g.ended,
                    g.shots.len(),
                    g.gems.len(),
                    g.arcs.len(),
                    u8::from(g.dash > 0.)
                );
            }
            if tail > 43 {
                g.editing = true;
            }
            cx.notify();
            g.ended != 0
        });
        let (_, rgba) = host.render_offscreen_frame()?;
        out.write_all(&rgba)?;
        if finished {
            tail += 1;
            if tail >= 90 {
                break;
            }
        }
    }
    Ok(())
}
