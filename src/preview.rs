//! Small isometric view of the project's actual level, drawn directly over the workspace.
use super::*;
use crate::play::{Game, Mode};
use jian_ui::{LayoutId, Painter, Point2D as P};

struct Diorama(Vec<String>);
impl IntoElement for Diorama {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
fn tint(rgb: u32, a: f32) -> Color {
    Color { a, ..c(rgb) }
}
fn glow(p: &mut dyn Painter, pt: P, rad: f32, col: u32, opacity: f32) {
    p.fill_round_rect_radial_gradient(
        Rect::xywh(pt.x - rad, pt.y - rad, rad * 2., rad * 2.),
        0.,
        &[(0., tint(col, opacity)), (1., tint(col, 0.))],
        0.5,
        0.5,
        0.5,
        1.,
    );
}
impl Element for Diorama {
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
        let w = self.0.first().map_or(0, String::len);
        let h = self.0.len();
        if w == 0 || !self.0.iter().all(|s| s.len() == w) {
            return;
        }
        let center = r.origin + r.size * P::new(0.5, 0.51);
        let unit = (r.size.x / (w + h) as f32).min(r.size.y / (0.54 * (w + h) as f32 + 3.)).min(40.);
        let point = |x: f32, y: f32| center + P::new((x - y) * unit, (x + y) * unit * 0.54);
        let v = P::new(0., unit);
        glow(p, center, r.size.x * 0.63, 0x7058f4, 0.36);
        for (y, row) in self.0.iter().enumerate() {
            for (x, ch) in row.bytes().enumerate() {
                let base = point(x as f32 - (w - 1) as f32 * 0.5, y as f32 - (h - 1) as f32 * 0.5);
                let wall = ch == b'#';
                let height = if wall { 0.72 } else { 0.14 };
                let top = base - v * height;
                let rim = |dx: f32, dy: f32| top + P::new(dx * unit * 0.96, dy * unit * 0.52);
                let [n, e, s, l] = [rim(0., -1.), rim(1., 0.), rim(0., 1.), rim(-1., 0.)];
                let thick = v * (height + 0.36);
                p.fill_polygon(&[l, s, s + thick, l + thick], c(if wall { 0x493b8c } else { 0x2a2357 }));
                p.fill_polygon(&[s, e, e + thick, s + thick], c(if wall { 0x30256d } else { 0x19173f }));
                let cap = if wall { if (x + y) % 2 == 0 { 0x8778de } else { 0x796ad1 } } else { 0x252244 };
                p.fill_polygon(&[n, e, s, l], c(cap));
                p.stroke_polyline(
                    &[l, n, e, s, l],
                    tint(if wall { 0xd4caff } else { 0x877ed0 }, 0.65),
                    0.8,
                );
                if wall {
                    p.stroke_line(l, s, tint(0xf2e4ff, 0.65), 0.95);
                }
                if (x + 1 == w || y + 1 == h) && (x + y) % 3 == 1 {
                    p.stroke_line(s + v * 0.17, s + thick - v * 0.14, tint(0xa58bff, 0.69), 1.3);
                }
            }
        }
        for (y, row) in self.0.iter().enumerate() {
            for (x, ch) in row.bytes().enumerate() {
                let color = match ch {
                    b'@' => 0x6cfff5,
                    b'*' => 0xffc455,
                    b'+' | b'E' => 0xe691ff,
                    _ => continue,
                };
                let base =
                    point(x as f32 - (w - 1) as f32 * 0.5, y as f32 - (h - 1) as f32 * 0.5) - v * 0.19;
                let pts = (0..=28)
                    .map(|k| {
                        let a = k as f32 * std::f32::consts::TAU / 28.;
                        base + P::new(a.cos() * unit * 0.62, a.sin() * unit * 0.32)
                    })
                    .collect::<Vec<_>>();
                p.stroke_polyline(&pts, c(color), 1.6);
                let tall = if ch == b'@' { 1.7 } else { 1.15 };
                let peak = base - v * tall;
                glow(p, peak, unit * 1.5, color, 0.47);
                let a = peak - v * 0.48;
                let b = peak + P::new(unit * 0.36, 0.);
                let d = peak - P::new(unit * 0.36, 0.);
                let low = peak + v * 0.54;
                p.fill_polygon(&[a, b, low, d], c(color));
                p.fill_polygon(&[a, peak, d], c(0xfff7ec));
                p.fill_polygon(&[peak, b, low], tint(0x20105c, 0.32));
                p.stroke_line(low, base, tint(color, 0.76), 1.1);
            }
        }
    }
}
impl Nova {
    pub(super) fn preview(&self, v: &Entity<Self>, game: &Game, bounds: Rect) -> Div {
        let w = bounds.size.x;
        let h = bounds.size.y;
        let mut d = pos(bounds.origin.x, bounds.origin.y, w, h).flex_col().justify_center().items_center();
        let meta = match game {
            Game::Script { program } => {
                if self.draft_pending && w >= 325. {
                    return d.child(self.saved_overview(v, program, (w - 8.).min(426.), false));
                }
                if !program.parameters.is_empty() && w >= 325. {
                    return d.child(self.tuning_card(v, program, (w - 8.).min(426.), false));
                }
                let width = (w - 34.).min(400.);
                let mut overview = glass(v_flex().w(width).gap(16.).p(20.), 0.86).child(
                    row().child(ico(LAYERS, 16., LILAC)).child(txt(
                        tr("玩法设计", "Game systems"),
                        15.,
                        INK,
                        640,
                    )),
                );
                for (k, system) in program.systems.iter().enumerate().take(5) {
                    let mut lines = v_flex().w(width - 82.).gap(5.);
                    for l in design_ui::wrap(system, (width - 82.) / 14.).iter().take(2) {
                        lines = lines.child(txt(&system[l.clone()], 14., INK, 480))
                    }
                    overview = overview.child(
                        row().gap(12.).child(txt(format!("0{}", k + 1), 13., LILAC, 660)).child(lines),
                    );
                }
                return d.child(
                    overview.child(action(
                        chip(width - 40., 38., PRIMARY)
                            .child(ico(PLAY, 16., INK))
                            .child(txt(tr("试玩", "Play"), 14., INK, 600))
                            .child(txt("F5", 11., INK, 550)),
                        v,
                        "run-plan",
                        Nova::start_game,
                    )),
                );
            }
            Game::World { map, mode, limit, item, .. } => {
                let count = map.iter().map(|s| s.matches('*').count()).sum::<usize>();
                let height = (w * 0.71).min(h - 75.);
                d = d.child(div().w(w).h(height).flex_shrink_0().child(Diorama(map.clone())));
                let destination =
                    if *mode == Mode::Push { crate::i18n::tr("目标", "Target") } else { item };
                tr_format!(
                    "{0}    ·    {1} × {2}    ·    {3} 步",
                    "{0}    ·    {1} × {2}    ·    {3} moves",
                    game.label(),
                    short(destination, 7),
                    count,
                    limit
                )
            }
            Game::Battle { rules } => {
                let rules = if self.lab.authored { &self.lab.script } else { rules.as_ref() };
                let size = w * 0.47;
                let mut duel = row().w(w).h(size * 1.15).justify_between().gap(0.);
                for side in [false, true] {
                    let Some(first) = rules.waves.first() else { return d };
                    let (name, sprite, model) = if side {
                        (&first.name, &first.sprite, &first.model)
                    } else {
                        (&rules.hero, &rules.sprite, &rules.model)
                    };
                    let file = if self.design.flat { sprite } else { model };
                    if let Some(visual) = self.cache.get(file) {
                        duel = duel.child(div().w(size).h(size).child(Art {
                            media: Some(visual.clone()),
                            camera: Camera::default(),
                            main: true,
                        }));
                    } else {
                        duel = duel.child(play_ui::emblem(name, size, side));
                    }
                    if !side {
                        duel = duel.child(ico(SWORD, 18., LILAC));
                    }
                }
                d = d.child(duel);
                tr_format!(
                    "{0}    ·    {1} 波敌人    ·    {2} 回合",
                    "{0}    ·    {1} waves    ·    {2} turns",
                    game.label(),
                    rules.waves.len(),
                    rules.turns
                )
            }
            Game::Story { scenes } => {
                if let Some(s) = scenes.first() {
                    let mut intro =
                        v_flex().w(w - 30.).gap(14.).child(txt(short(&s.title, 14), 21., INK, 660));
                    for line in design_ui::wrap(&s.text, (w - 48.) / 15.).iter().take(5) {
                        intro = intro.child(txt(&s.text[line.clone()], 15., 0xdeddf7, 480))
                    }
                    d = d.child(intro).child(div().h(34.));
                }
                tr_format!(
                    "{0}    ·    {1} 幕    ·    {2} 个结局",
                    "{0}    ·    {1} scenes    ·    {2} endings",
                    game.label(),
                    scenes.len(),
                    scenes.iter().filter(|s| s.choices.is_empty()).count()
                )
            }
        };
        action(
            d.child(
                row()
                    .h(32.)
                    .justify_center()
                    .px(14.)
                    .rounded(16.)
                    .bg(tint(0x101124, 0.82))
                    .child(txt(meta, 13., 0xdad4fa, 520)),
            ),
            v,
            "run-plan",
            Nova::start_game,
        )
    }
}
