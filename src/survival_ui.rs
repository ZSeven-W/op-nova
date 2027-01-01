//! Native Jian UI playfield and HUD. Only the star field and spacecraft use images.
use super::*;
use crate::survival::{Arena, FIELD, TINT, perk_description, perk_name, unit};
use jian_ui::Point2D as V;
use jian_ui::{LayoutId, Painter};
use std::f32::consts::{PI, TAU};
const AQUA: u32 = 0x46f6ff;
const GOLD: u32 = 0xffc969;
const RED: u32 = 0xff586e;
const LIME: u32 = 0x5bffb1;
fn alpha(hex: u32, a: f32) -> Color {
    Color { a: a.clamp(0., 1.), ..c(hex) }
}
const SPRITES: [&[u8]; 4] = [
    include_bytes!("../assets/striker.png"),
    include_bytes!("../assets/rival.png"),
    include_bytes!("../assets/interceptor.png"),
    include_bytes!("../assets/dreadnought.png"),
];
struct Sky(Arena);
impl IntoElement for Sky {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for Sky {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn request_layout(&mut self, _: Option<&ElementId>, win: &mut Window, _: &mut App) -> (LayoutId, ()) {
        let full = taffy::Dimension::Percent(1.);
        (
            win.request_layout(
                taffy::Style { size: taffy::Size { width: full, height: full }, ..Default::default() },
                &[],
            ),
            (),
        )
    }
    fn prepaint(&mut self, _: Option<&ElementId>, _: Rect, _: &mut (), _: &mut Window, _: &mut App) {}
    fn paint(
        &mut self,
        _: Option<&ElementId>,
        r: Rect,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
        p: &mut dyn Painter,
    ) {
        let g = &self.0;
        let scale = r.size / FIELD;
        let z = scale.min_element();
        let center = |v: V| r.origin + v * scale;
        let square = |v: V, radius: f32| Rect {
            origin: center(v) - V::splat(radius * z),
            size: V::splat(2. * radius * z),
        };
        let glow = |p: &mut dyn Painter, v: V, radius: f32, col: u32, strength: f32| {
            let opacity = strength.clamp(0., 1.);
            if opacity <= 0. {
                return;
            }
            p.fill_round_rect_radial_gradient(
                square(v, radius),
                0.,
                &[(0., alpha(col, 1.)), (0.38, alpha(col, 0.37)), (1., alpha(col, 0.))],
                0.5,
                0.5,
                0.5,
                opacity,
            );
        };
        let line = |p: &mut dyn Painter, a: V, b: V, col: u32, weight: f32, opacity: f32| {
            p.stroke_line(center(a), center(b), alpha(col, opacity), weight * z);
        };
        let dot = |p: &mut dyn Painter, v: V, rad: f32, col: u32, a: f32| {
            p.fill_round_rect(square(v, rad), rad * z, alpha(col, a));
        };
        let ring = |p: &mut dyn Painter, v: V, rad: f32, col: u32, w: f32, a: f32| {
            p.stroke_round_rect(square(v, rad), rad * z, alpha(col, a), w * z);
        };
        let ship = |p: &mut dyn Painter, v: V, face: f32, rad: f32, asset: usize| {
            p.save();
            p.rotate(face, center(v));
            crate::art::draw_cached_image(p, square(v, rad), 0xab7124 + asset as u64, SPRITES[asset]);
            p.restore();
        };
        p.save();
        p.clip_rect(r);
        crate::art::draw_cached_image(p, r, 0xab7120, include_bytes!("../assets/nebula.png"));
        let t = g.now;
        for k in 0..95 {
            let x = ((k * 1973 + 19) % 1481) as f32;
            let y = ((k * 571 + 27) % 821) as f32;
            let f = 0.3 + (k % 7) as f32 * 0.11;
            let v = V::new((x - t * 16. * f).rem_euclid(FIELD.x), y) + (FIELD * 0.5 - g.hero) * f * 0.08;
            dot(p, v, f + 0.33, 0xc1dcff, 0.65 + 0.3 * (t * 1.6 + k as f32).sin());
        }
        for &j in &g.gems {
            glow(p, j, 22., LIME, 0.44);
            p.save();
            p.rotate(PI * 0.25, center(j));
            p.fill_round_rect(square(j, 5.), 1.5 * z, c(0x17c58a));
            p.fill_round_rect(square(j, 3.), 1. * z, c(0xa2ffdc));
            p.restore();
        }
        // Batch by primitive family while preserving visual z-order (trails under
        // hulls, hit flashes and bright cores on top) to avoid per-entity pipeline flips.
        for e in &g.enemies {
            let radius = e.radius();
            let color = [0xff4763, 0xd054ff, 0xff9545, 0xff6540][e.kind as usize];
            let trail = e.p - unit(e.face) * radius;
            glow(p, trail, radius * 1.55, color, 0.35);
            if e.kind == 3 {
                ring(p, e.p, 105. + 5. * (t * 4.).cos(), RED, 1.6, 0.62);
            }
        }
        for e in &g.enemies {
            let radius = e.radius();
            let color = [0xff4763, 0xd054ff, 0xff9545, 0xff6540][e.kind as usize];
            let dir = unit(e.face);
            let trail = e.p - dir * radius;
            line(p, trail, trail - dir * radius * 0.84, color, 3., 0.75);
            if e.kind == 3 {
                for j in 0..14 {
                    let d = unit(e.face + TAU * j as f32 / 14.);
                    line(p, e.p + d * 101., e.p + d * 113., 0xff8c57, 3., 0.8);
                    if e.cooldown < 0.4 {
                        line(p, e.p + d * 120., e.p + d * 260., RED, 1.4, 0.6);
                    }
                }
            }
        }
        for e in &g.enemies {
            let radius = e.radius();
            ship(
                p,
                e.p,
                e.face + PI,
                radius * if e.kind == 3 { 1.59 } else { 1.69 },
                match e.kind {
                    1 => 2,
                    2 | 3 => 3,
                    _ => 1,
                },
            );
        }
        for e in &g.enemies {
            if e.flash > 0. {
                glow(p, e.p, e.radius() * 1.8, 0xffe4b3, e.flash * 6.);
            }
        }
        for shot in &g.shots {
            let v = shot.p;
            if shot.red {
                line(p, v, v - shot.v * 0.076, RED, 3., 0.65);
            } else {
                let a = v - shot.v * 0.052;
                line(p, a, v, AQUA, 10., 0.16);
                line(p, a, v, AQUA, 4.3, 0.94);
                line(p, a, v, 0xf1ffff, 1.8, 1.);
            }
        }
        for shot in &g.shots {
            let v = shot.p;
            if shot.red {
                glow(p, v, 21., 0xff3838, 0.8);
                dot(p, v, 6.3, RED, 1.);
                dot(p, v, 3., 0xffe9cc, 1.);
            } else {
                glow(p, v, 15., 0x5edfff, 0.65);
            }
        }
        for bolt in &g.arcs {
            let mut last = bolt.a;
            let d = (bolt.a - bolt.b).normalize_or_zero();
            let perp = V::new(-d.y, d.x);
            for i in 1..=10 {
                let q = if i == 10 {
                    bolt.b
                } else {
                    bolt.a.lerp(bolt.b, i as f32 / 10.) + perp * (31.9 * i as f32 + t * 25.).sin() * 11.
                };
                for (thick, c, a) in [(15., 0x8044ff, 0.24), (6., 0xa478ff, 0.78), (2.4, 0xfcf1ff, 1.)] {
                    line(p, last, q, c, thick, bolt.life * 5. * a);
                }
                last = q;
            }
        }
        if g.perks[1] > 0 {
            ring(p, g.hero, 114. + (t * 3.).sin() * 14., GOLD, 1., 0.38);
            let blade_count = 2 * g.perks[1];
            for i in 0..blade_count {
                let v = g.blade(i);
                let dir = crate::survival::angle(v - g.hero);
                let dist = v.distance(g.hero);
                let mut last = v;
                for k in 1..=9 {
                    let q = g.hero + unit(dir - 0.09 * k as f32) * dist;
                    line(p, last, q, 0xffad43, 8. - 0.75 * k as f32, 1. - k as f32 * 0.101);
                    last = q;
                }
            }
            for i in 0..blade_count {
                let v = g.blade(i);
                glow(p, v, 32., 0xffa632, 0.9);
                dot(p, v, 8., GOLD, 1.);
                dot(p, v, 4., 0xfffee8, 1.);
            }
        }
        for frag in &g.sparks {
            line(p, frag.p, frag.p - frag.v * 0.045, frag.color, 2.6, frag.life / frag.max);
        }
        for frag in &g.sparks {
            dot(p, frag.p, 1.7, 0xfffbdd, frag.life / frag.max);
        }
        if g.pulse > 0. {
            let a = g.pulse * 2.;
            ring(p, g.hero, 201. - 150. * a, AQUA, 3. * a, a);
            ring(p, g.hero, 190. - 150. * a, 0xefecff, 1., a);
            line(p, g.hero, g.hero - g.velocity * 0.13, AQUA, 26., a * 0.45);
        }
        let forward = unit(g.facing);
        let aft = g.hero - forward * 35.;
        let side = V::new(-forward.y, forward.x);
        for k in [-1., 1.] {
            let v = aft + side * k * 9.;
            let end = v - forward * (13. + (t * 47.).cos() * 3. + g.velocity.length() * 0.06);
            line(p, v, end, 0x17bfff, 12., 0.3);
            line(p, v, end, 0x46f6ff, 5., 0.8);
            line(p, v, end.lerp(v, 0.23), 0xffffff, 2., 0.96);
        }
        glow(p, g.hero, 82., 0x368fff, 0.51);
        ship(p, g.hero, g.facing + PI * 0.5, 42., 0);
        let turret = g.hero + unit(g.aim) * 38.;
        glow(p, turret, 16., AQUA, 1.);
        dot(p, turret, 3., 0xffffff, 1.);
        for k in [-1., 1.] {
            line(p, g.hero + unit(g.aim + k * 0.12) * 49., g.hero + unit(g.aim) * 56., AQUA, 2., 0.92);
        }
        if g.invuln > 0. {
            ring(p, g.hero, 51., AQUA, 2.2, 0.85);
            glow(p, g.hero, 77., AQUA, 0.22);
        }
        if g.hurt > 0. {
            p.stroke_rect(r, alpha(RED, g.hurt * 1.9), 15. * z);
        }
        p.fill_round_rect_linear_gradient(
            Rect::xywh(r.origin.x, r.origin.y, r.size.x, 166. * z),
            0.,
            &[(0., alpha(0x030717, 0.92)), (1., alpha(0x030717, 0.))],
            90.,
            1.,
        );
        p.fill_round_rect_linear_gradient(
            Rect::xywh(r.origin.x, r.origin.y + r.size.y - 132. * z, r.size.x, 132. * z),
            0.,
            &[(0., alpha(0x020417, 0.)), (1., alpha(0x020417, 0.86))],
            90.,
            1.,
        );
        p.restore();
    }
}

struct CardArt(usize);
impl IntoElement for CardArt {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for CardArt {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn request_layout(&mut self, _: Option<&ElementId>, win: &mut Window, _: &mut App) -> (LayoutId, ()) {
        let full = taffy::Dimension::Percent(1.);
        (
            win.request_layout(
                taffy::Style { size: taffy::Size { width: full, height: full }, ..Default::default() },
                &[],
            ),
            (),
        )
    }
    fn prepaint(&mut self, _: Option<&ElementId>, _: Rect, _: &mut (), _: &mut Window, _: &mut App) {}
    fn paint(
        &mut self,
        _: Option<&ElementId>,
        r: Rect,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
        p: &mut dyn Painter,
    ) {
        let w = r.size.x * 1.025;
        let h = w * 0.75;
        let x = r.origin.x - (w - r.size.x) / 2. - (self.0 % 3) as f32 * w;
        let y = r.origin.y - (h - r.size.y) / 2. - (self.0 / 3) as f32 * h;
        p.save();
        p.clip_round_rect(r, 16.);
        crate::art::draw_cached_image(
            p,
            Rect::xywh(x, y, 3. * w, 2. * h),
            0xab7155,
            include_bytes!("../assets/upgrades.png"),
        );
        p.fill_round_rect_linear_gradient(
            r,
            0.,
            &[(0., alpha(0x101426, 0.)), (0.60, alpha(0x101426, 0.)), (1., c(0x101426))],
            90.,
            1.,
        );
        p.restore();
    }
}

fn metric(id: usize, n: u32) -> String {
    match id {
        0 => tr_format!(
            "每轮弹数    {0}   →   {1}",
            "Shots per volley    {0}   →   {1}",
            1 + 2 * n,
            3 + 2 * n
        ),
        1 => tr_format!("环绕飞刃    {0}   →   {1}", "Blades    {0}   →   {1}", 2 * n, 2 + 2 * n),
        2 => tr_format!(
            "最大目标    {0}   →   {1}",
            "Targets    {0}   →   {1}",
            if n == 0 { 0 } else { 2 + n * 2 },
            4 + 2 * n
        ),
        3 => tr_format!(
            "吸附半径    {0}   →   {1}",
            "Pickup radius    {0}   →   {1}",
            193 + 100 * n,
            293 + 100 * n
        ),
        4 => tr_format!("单发伤害    {0}   →   {1}", "Damage    {0}   →   {1}", 11 + 4 * n, 15 + 4 * n),
        _ => tr_format!("单次减伤    {0}   →   {1}", "Armor    {0}   →   {1}", 2 * n, 2 * n + 2),
    }
}
fn strip(width: f32, ratio: f32, col: u32) -> Div {
    div()
        .relative()
        .w(width)
        .h(6.)
        .rounded(4.)
        .bg(c(0x323650))
        .child(pos(0., 0., width * ratio.clamp(0., 1.), 6.).rounded(4.).bg(c(col)))
}
fn pill(w: f32, title: &str, color: u32) -> Div {
    glass(row().w(w).h(36.).justify_center(), 0.85).child(txt(title, 14., color, 630))
}
const GLYPHS: [&str; 6] = [
    "M3 18L12 9L21 18M3 11L12 2L21 11M12 9V22",
    "M12 3a9 9 0 1 0 9 9M12 3L16 2L14 7zM9 12a3 3 0 1 0 6 0a3 3 0 1 0-6 0",
    "M13 2L4 14H11L10 22L21 9H14Z",
    "M3 4V12a9 9 0 0 0 18 0V4H15V12a3 3 0 0 1-6 0V4zM3 8H9M15 8H21",
    "M3 16L9 10L13 14L21 5M13 5H21V13",
    "M12 22Q2 16 3 6L12 2L21 6Q22 16 12 22M8 12H16M12 8V16",
];
impl Nova {
    pub(super) fn survival_screen(&self, v: &Entity<Self>, w: f32, h: f32, win: &Window) -> Div {
        let g = self.arena.as_ref().unwrap();
        let mut d = div().size_full().bg(c(0x060c21)).child(Sky(g.clone()));
        // HUD uses an edge fade so the field stays readable behind it.
        let status = div()
            .flex_col()
            .w(256.)
            .gap(6.)
            .child(
                row()
                    .w(256.)
                    .justify_between()
                    .child(txt(tr("星潮突围", "Star Surge"), 20., INK, 770))
                    .child(txt(format!("{}   /   100", g.hp), 15., INK, 660)),
            )
            .child(strip(256., g.hp as f32 * 0.01, if g.hp < 36 { RED } else { LIME }))
            .child(row().gap(10.).child(txt(format!("LV. {:02}", g.level), 13., AQUA, 740)).child(strip(
                202.,
                g.xp as f32 / g.need() as f32,
                AQUA,
            )));
        d = d.child(pos(29., 22., 256., 83.).child(status));
        let timer = if let Some(boss) = g.enemies.iter().find(|e| e.kind == 3) {
            div()
                .flex_col()
                .w(342.)
                .gap(9.)
                .child(
                    row()
                        .w(342.)
                        .justify_between()
                        .child(txt(tr("赤曜母舰", "Crimson Flagship"), 19., 0xff9172, 740))
                        .child(txt(format!("{:.0}%", boss.hp / 8.1), 15., INK, 620)),
                )
                .child(strip(342., boss.hp / 810., RED))
        } else {
            let secs = (g.cfg.boss_after - g.now).max(0.).ceil() as i32;
            div()
                .flex_col()
                .items_center()
                .w(342.)
                .gap(2.)
                .child(txt(format!("{:02}:{:02}", secs / 60, secs % 60), 30., INK, 760))
                .child(txt(
                    if g.ended == 1 {
                        tr("航道已清空", "Route clear")
                    } else {
                        tr("首领抵达", "Boss arrival")
                    },
                    13.,
                    0xbfc9e2,
                    560,
                ))
        };
        d = d.child(pos(w * 0.5 - 171., 18., 342., 73.).child(timer));
        let toolbar = row()
            .gap(8.)
            .child(action(
                controls::fit(
                    win,
                    116.,
                    if g.auto && g.ended == 0 {
                        tr("手动接管", "Take over")
                    } else {
                        tr("演示 F8", "Demo F8")
                    },
                    PLAY,
                    Tone::Play,
                ),
                v,
                "survival-auto",
                |s| {
                    let g = s.arena.as_mut().unwrap();
                    if g.auto && g.ended == 0 {
                        g.auto = false;
                    } else {
                        g.restart(true);
                    }
                    Ok(())
                },
            ))
            .child(action(ico_btn(SLIDERS), v, "survival-edit", |s| {
                s.arena.as_mut().unwrap().editing = true;
                Ok(())
            }))
            .child(action(ico_btn(CLOSE), v, "survival-exit", |s| {
                s.arena = None;
                Ok(())
            }));
        if !self.player_only {
            d = d.child(pos(w - 217., 22., 201., 38.).child(toolbar));
        }
        d = d.child(pos(w - 222., 70., 193., 31.).justify_end().child(txt(
            tr_format!("击破   {0}", "Kills   {0}", format_args!("{:03}", g.kills)),
            15.,
            INK,
            640,
        )));
        if g.combo >= 3 && g.streak > 0. {
            d = d.child(
                pos(w - 282., 94., 253., 52.)
                    .justify_end()
                    .items_center()
                    .gap(10.)
                    .child(txt(format!("×{}", g.combo), 36., GOLD, 830))
                    .child(txt(tr("连击", "Combo"), 16., GOLD, 720)),
            );
        }
        let mut loadout = row().h(58.).gap(8.);
        for (id, level) in g.perks.iter().enumerate().filter(|(_, lvl)| **lvl > 0) {
            loadout = loadout.child(
                div().relative().w(69.).h(53.).rounded(12.).overflow_hidden().child(CardArt(id)).child(
                    pos(44., 27., 23., 23.)
                        .rounded(9.)
                        .bg(c(0x101325))
                        .items_center()
                        .justify_center()
                        .child(txt(level.to_string(), 13., TINT[id], 720)),
                ),
            );
        }
        d = d.child(pos(27., h - 81., w - 260., 59.).child(loadout));
        let boost = div()
            .w(169.)
            .h(46.)
            .gap(7.)
            .flex_col()
            .justify_center()
            .child(
                row()
                    .justify_between()
                    .w(169.)
                    .child(txt(tr("相位冲刺", "Phase dash"), 15., INK, 660))
                    .child(txt(
                        if g.recharge > 0. { format!("{:.1}s", g.recharge) } else { "SPACE".into() },
                        13.,
                        AQUA,
                        710,
                    )),
            )
            .child(strip(169., 1. - g.recharge / 2.25, AQUA));
        d = d.child(pos(w - 196., h - 73., 169., 46.).child(action(boost, v, "boost", |s| {
            let g = s.arena.as_mut().unwrap();
            g.auto = false;
            g.boost();
            Ok(())
        })));
        if g.flash > 0. && g.choices.is_none() {
            d = d.child(pos(w * 0.5 - 158., 100., 316., 40.).child(pill(
                316.,
                &g.message,
                if g.message.starts_with(tr("警报", "Alert")) { RED } else { AQUA },
            )));
        }
        if g.now < 4. && !g.auto {
            d = d.child(pos(w * 0.5 - 205., h - 114., 410., 38.).child(pill(
                410.,
                tr(
                    "WASD / 方向键 移动    ·    自动开火    ·    P 暂停",
                    "WASD / Arrows to move    ·    Auto-fire    ·    P to pause",
                ),
                INK,
            )));
        }
        if g.editing || g.choices.is_some() || g.ended != 0 || g.paused {
            d = d.child(pos(0., 0., w, h).bg(alpha(0x04071a, 0.66)).block_mouse());
        }
        if g.editing {
            let mut panel = glass(div().flex_col().w(430.).p(25.).gap(15.), 0.98)
                .child(txt(tr("OP Nova     /     星潮突围", "OP Nova     /     Star Surge"), 18., INK, 650))
                .child(txt(
                    tr(
                        "保存参数后可重开，或导出本机独立游戏。",
                        "Save to restart or export a standalone desktop game.",
                    ),
                    13.,
                    MUTED,
                    500,
                ));
            for (i, title, value) in [
                (0, tr("飞行速度", "Flight speed"), format!("{:.0}", g.cfg.speed)),
                (1, tr("敌群密度", "Enemy density"), format!("{:.1} ×", g.cfg.density)),
                (
                    2,
                    tr("首领出现", "Boss arrival"),
                    tr_format!("{0} 秒", "{0} s", format_args!("{:.0}", g.cfg.boss_after)),
                ),
            ] {
                let mut line = row().w(378.).justify_between().child(txt(title, 14., INK, 560));
                let mut opts = row();
                for direction in [-1, 1] {
                    if direction == 1 {
                        opts = opts.child(div().w(92.).justify_center().child(txt(&value, 15., AQUA, 620)));
                    }
                    opts = opts.child(action(
                        ico_btn(if direction < 0 { "M5 12H19" } else { PLUS }),
                        v,
                        ("survival-tune", i * 2 + usize::from(direction > 0)),
                        move |s| {
                            let cfg = &mut s.arena.as_mut().unwrap().cfg;
                            let dir = direction as f32;
                            match i {
                                0 => cfg.speed += dir * 20.,
                                1 => cfg.density += dir * 0.1,
                                _ => cfg.boss_after += dir * 2.,
                            }
                            cfg.bound();
                            Ok(())
                        },
                    ));
                }
                line = line.child(opts);
                panel = panel.child(line);
            }
            let save = action(
                controls::fit(win, 176., tr("保存并重新开始", "Save and restart"), ROTATE, Tone::Primary),
                v,
                "survival-apply",
                |s| {
                    let g = s.arena.as_mut().unwrap();
                    crate::library::atomic(
                        &s.lib.0.join("survival.json"),
                        &serde_json::to_vec_pretty(&g.cfg)?,
                    )?;
                    g.restart(false);
                    Ok(())
                },
            );
            let export = action(
                controls::fit(win, 190., tr("打包本机游戏", "Build desktop game"), EXPORT, Tone::Secondary),
                v,
                "survival-export",
                |s| {
                    let result = crate::star_pack::pack(&s.lib, &s.arena.as_ref().unwrap().cfg)
                        .and_then(crate::platform::reveal);
                    let g = s.arena.as_mut().unwrap();
                    g.message = match result {
                        Ok(()) => {
                            tr("打包完成，已打开所在目录", "Build complete. Output folder opened.").into()
                        }
                        Err(e) => tr_format!("打包失败 · {0}", "Build failed · {0}", e),
                    };
                    g.flash = 3.;
                    g.editing = false;
                    Ok(())
                },
            );
            panel = panel
                .child(line(378.))
                .child(row().w(378.).gap(8.).justify_end().child(export).child(save));
            return d.child(pos(0., 0., w, h).items_center().justify_center().child(panel));
        }
        if g.paused || g.ended != 0 {
            let title = match g.ended {
                1 => tr("突围成功", "Breakthrough"),
                -1 => tr("舰体损毁", "Ship destroyed"),
                _ => tr("已暂停", "Paused"),
            };
            let panel =
                glass(div().w(370.).h(204.).flex_col().items_center().justify_center().gap(19.), 0.98)
                    .child(txt(title, 30., if g.ended < 0 { RED } else { AQUA }, 750))
                    .child(txt(
                        tr_format!(
                            "生存 {0} 秒   /   击破 {1}   /   LV. {2}",
                            "{0} s survived   /   {1} kills   /   LV. {2}",
                            format_args!("{:.1}", g.now),
                            g.kills,
                            g.level
                        ),
                        15.,
                        INK,
                        600,
                    ))
                    .child(action(
                        controls::button(
                            if g.ended == 0 {
                                tr("继续", "Resume")
                            } else {
                                tr("再来一局    R", "Retry    R")
                            },
                            PLAY,
                            Tone::Primary,
                        ),
                        v,
                        "survival-retry",
                        |s| {
                            let g = s.arena.as_mut().unwrap();
                            if g.ended != 0 {
                                g.restart(false);
                            } else {
                                g.paused = false;
                            }
                            Ok(())
                        },
                    ));
            return d.child(pos(w * 0.5 - 185., h * 0.5 - 102., 370., 204.).child(panel));
        }
        if let Some(choices) = g.choices {
            let y = h * 0.5 - 226.;
            let width = (w * 0.228).clamp(284., 342.);
            let left = (w - 3. * width - 44.) * 0.5;
            let art_h = width * 0.70;
            let card_h = art_h + 151.;
            let lift = (g.pick_time * 4.).min(1.);
            d = d.child(
                pos(w * 0.5 - 222., y - 35., 444., 52.)
                    .justify_center()
                    .items_center()
                    .gap(14.)
                    .child(txt(tr("战机升级", "Upgrade your ship"), 32., INK, 800))
                    .child(chip(85., 30., 0x163e57).rounded(15.).child(txt(
                        format!("LV. {:02}", g.level),
                        15.,
                        AQUA,
                        750,
                    ))),
            );
            for (i, id) in choices.into_iter().enumerate() {
                let color = TINT[id];
                let level = g.perks[id];
                let card = div()
                    .relative()
                    .w(width)
                    .h(card_h)
                    .rounded(19.)
                    .border_1()
                    .bg(c(0x101426))
                    .border_color(alpha(color, 0.78))
                    .overflow_hidden()
                    .child(pos(2., 2., width - 4., art_h).child(CardArt(id)))
                    .child(
                        pos(16., 16., 37., 37.)
                            .bg(alpha(0x050814, 0.85))
                            .rounded(10.)
                            .border_1()
                            .border_color(alpha(color, 0.7))
                            .items_center()
                            .justify_center()
                            .child(txt((i + 1).to_string(), 18., INK, 740)),
                    )
                    .child(
                        pos(21., art_h - 14., width - 42., 39.)
                            .items_center()
                            .justify_between()
                            .child(txt(perk_name(id), 23., INK, 770))
                            .child(txt(
                                if level == 0 {
                                    tr("新技能", "New skill").to_string()
                                } else {
                                    format!("Lv. {} → {}", level, level + 1)
                                },
                                14.,
                                color,
                                680,
                            )),
                    )
                    .child(pos(21., art_h + 33., width - 42., 28.).child(txt(
                        perk_description(id),
                        15.,
                        0xbcc7df,
                        530,
                    )))
                    .child(
                        pos(18., art_h + 77., width - 36., 51.)
                            .items_center()
                            .justify_center()
                            .gap(11.)
                            .bg(alpha(color, 0.115))
                            .rounded(10.)
                            .child(ico(GLYPHS[id], 22., color))
                            .child(txt(metric(id, level), 16., color, 680)),
                    );
                let button = action(card, v, ("survival-upgrade", i), move |s| {
                    let g = s.arena.as_mut().unwrap();
                    g.auto = false;
                    g.select(i);
                    Ok(())
                })
                .hover(move |v| v.bg(c(0x1c2640)).border_color(c(color)));
                d = d.child(
                    pos(
                        left + i as f32 * (width + 22.),
                        y + 41. + (1. - lift).powi(3) * 23.,
                        width,
                        card_h,
                    )
                    .child(button),
                );
            }
            d = d.child(pos(w * 0.5 - 226., y + card_h + 69., 452., 35.).justify_center().child(txt(
                tr(
                    "选择一项强化    ·    点击卡片或按 1 / 2 / 3",
                    "Choose an upgrade    ·    Click a card or press 1 / 2 / 3",
                ),
                15.,
                0xd1ddf5,
                550,
            )));
        }
        d
    }
}
