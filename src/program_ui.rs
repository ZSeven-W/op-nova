use super::*;
use crate::{
    art::Media,
    play::{Game, Session},
};
use jian_ui::{LayoutId, Painter, Point2D as P};
use serde_json::Value;
use std::{collections::BTreeMap, rc::Rc};

pub(crate) fn area(w: f32, h: f32, (cw, ch): (f32, f32)) -> Rect {
    let scale = (w / cw).min((h - 46.) / ch);
    Rect::xywh((w - cw * scale) * 0.5, 46. + (h - 46. - ch * scale) * 0.5, cw * scale, ch * scale)
}
pub(crate) fn number(v: &Value) -> f32 {
    v.as_f64().unwrap_or_default().clamp(-20000., 20000.) as f32
}
pub(crate) fn color(v: &Value) -> Color {
    let s = v.as_str().unwrap_or("").trim_start_matches('#');
    let val = u32::from_str_radix(s, 16).unwrap_or(0xffffff);
    match s.len() {
        8 => Color { a: (val & 255) as f32 / 255., ..c(val >> 8) },
        3 => c(((val & 0xf00) << 8 | (val & 0xf0) << 4 | val & 15) * 17),
        _ => c(val),
    }
}
struct Canvas {
    logical_width: f32,
    actors: Rc<Vec<jian_ui::scene3d::Object3d>>,
    data: Rc<Vec<Value>>,
    packed: Rc<Vec<f32>>,
    art: BTreeMap<String, Media>,
}
impl IntoElement for Canvas {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for Canvas {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn request_layout(&mut self, _: Option<&ElementId>, win: &mut Window, _: &mut App) -> (LayoutId, ()) {
        let f = taffy::Dimension::Percent(1.);
        (
            win.request_layout(
                taffy::Style { size: taffy::Size { width: f, height: f }, ..Default::default() },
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
        let z = r.size.x / self.logical_width;
        let pt = |x: &Value, y: &Value| r.origin + P::new(number(x), number(y)) * z;
        let mut models = 0;
        let mut drawn = false;
        let mut shapes = Vec::new();
        p.save();
        p.clip_rect(r);
        for v in self.data.iter() {
            let n = |k: usize| number(&v[k]) * z;
            let pos = |i: usize| pt(&v[i], &v[i + 1]);
            let width = |i: usize| n(i).clamp(0.3, 128.);
            match v[0].as_str().unwrap_or("") {
                "camera" if !drawn => {
                    drawn = true;
                    if let Ok(world) =
                        crate::space::build(&self.data, &self.art, r.size.x / r.size.y, &self.actors)
                    {
                        p.draw_scene_3d(r, std::sync::Arc::new(world));
                    }
                }
                "gradient" if n(3) > 0. && n(4) > 0. => {
                    let dest = Rect { origin: pos(1), size: P::new(n(3), n(4)) };
                    p.fill_round_rect_linear_gradient(
                        dest,
                        n(8).clamp(0., n(3).min(n(4)) * 0.5),
                        &[(0., color(&v[5])), (1., color(&v[6]))],
                        number(&v[7]),
                        1.,
                    );
                }
                "glow" if n(3) > 0. => {
                    let radius = n(3);
                    let base = color(&v[4]);
                    p.fill_round_rect_radial_gradient(
                        Rect { origin: pos(1) - P::splat(radius), size: P::splat(radius * 2.) },
                        0.,
                        &[
                            (0., base),
                            (0.4, Color { a: base.a * 0.42, ..base }),
                            (1., Color { a: 0., ..base }),
                        ],
                        0.5,
                        0.5,
                        0.5,
                        1.,
                    );
                }
                "rects" => {
                    let from = v[1].as_u64().unwrap_or_default() as usize;
                    let to = v[2].as_u64().unwrap_or_default() as usize;
                    let fill = color(&v[3]);
                    let scaled = |x: f32| x.clamp(-20000., 20000.) * z;
                    let coords = self.packed[from..to].as_chunks::<5>().0;
                    shapes.clear();
                    shapes.reserve(coords.len().saturating_sub(shapes.capacity()));
                    for item in coords {
                        let (w, h) = (scaled(item[2]), scaled(item[3]));
                        if w > 0. && h > 0. {
                            let origin = r.origin + P::new(scaled(item[0]), scaled(item[1]));
                            shapes.push((
                                Rect { origin, size: P::new(w, h) },
                                scaled(item[4]).clamp(0., w.min(h) * 0.5),
                            ));
                        }
                    }
                    p.fill_round_rects(&shapes, fill);
                }
                "rect" if n(3) > 0. && n(4) > 0. => {
                    p.fill_round_rect(
                        Rect { origin: pos(1), size: P::new(n(3), n(4)) },
                        n(6).clamp(0., n(3).min(n(4)) * 0.5),
                        color(&v[5]),
                    );
                }
                "strokeRect" if n(3) > 0. && n(4) > 0. => {
                    p.stroke_round_rect(
                        Rect { origin: pos(1), size: P::new(n(3), n(4)) },
                        n(6).clamp(0., n(3).min(n(4)) * 0.5),
                        color(&v[5]),
                        width(7),
                    );
                }
                "line" => p.stroke_line(pos(1), pos(3), color(&v[5]), width(6)),
                "arc" if n(3) > 0. => {
                    let r = n(3);
                    let start = number(&v[4]);
                    let span = (number(&v[5]) - start).clamp(0., std::f32::consts::TAU);
                    let count = ((r * span / 5.).ceil() as usize).clamp(2, 96);
                    let at = |j: usize| {
                        let a = start + span * j as f32 / count as f32;
                        pos(1) + P::new(a.cos(), a.sin()) * r
                    };
                    for j in 0..count {
                        p.stroke_line(at(j), at(j + 1), color(&v[6]), width(7));
                    }
                }
                "circle" | "ring" if n(3) > 0. => {
                    let radius = n(3);
                    let square = Rect { origin: pos(1) - P::splat(radius), size: P::splat(radius * 2.) };
                    if v[0] == "circle" {
                        p.fill_round_rect(square, radius, color(&v[4]))
                    } else {
                        p.stroke_round_rect(square, radius, color(&v[4]), width(5))
                    }
                }
                "poly" => {
                    if let Some(list) = v[1].as_array() {
                        let points =
                            list.chunks_exact(2).take(64).map(|xy| pt(&xy[0], &xy[1])).collect::<Vec<_>>();
                        if points.len() >= 3 {
                            p.fill_polygon(&points, color(&v[2]))
                        }
                    }
                }
                "sprite" if n(4) > 0. && n(5) > 0. => {
                    let Some(media) = self.art.get(v[1].as_str().unwrap_or("")) else { continue };
                    let size = P::new(n(4), n(5));
                    let dest = Rect { origin: pos(2) - size * 0.5, size };
                    if dest.origin.x >= r.origin.x + r.size.x
                        || dest.origin.y >= r.origin.y + r.size.y
                        || dest.origin.x + size.x <= r.origin.x
                        || dest.origin.y + size.y <= r.origin.y
                    {
                        continue;
                    }
                    match media {
                        Media::Photo(data, id, _) => {
                            p.save();
                            if number(&v[6]) != 0. {
                                p.rotate(number(&v[6]), pos(2))
                            }
                            if v[7] == true {
                                p.scale(P::new(-1., 1.), pos(2));
                            }
                            crate::art::draw_cached_image(p, dest, *id, data);
                            p.restore();
                        }
                        _ if models < 12 => {
                            models += 1;
                            let cam = Camera { yaw: 28. + number(&v[6]).to_degrees(), ..Camera::default() };
                            let aspect = size.x / size.y;
                            if let Media::Model(m) = media {
                                p.draw_scene_3d(dest, crate::art::scene(m, cam, aspect));
                            } else if let Media::Imported(m) = media {
                                let mut sc = crate::art::scene(&Default::default(), cam, aspect);
                                let scene = std::sync::Arc::make_mut(&mut sc);
                                scene.objects = m.pieces.clone();
                                scene.camera.near = 0.45;
                                p.draw_scene_3d(dest, sc);
                            }
                        }
                        _ => (),
                    }
                }
                _ => (),
            }
        }
        p.restore()
    }
}
pub(super) fn game_frame(m: &crate::program::Machine, media: BTreeMap<String, Media>, r: Rect) -> Div {
    let z = r.size.x / m.size.0;
    let mut scene =
        pos(r.origin.x, r.origin.y, r.size.x, r.size.y).bg(c(0x0d1020)).overflow_hidden().child(Canvas {
            actors: m.motion.objects.clone(),
            logical_width: m.size.0,
            data: m.commands.clone(),
            packed: m.packed.clone(),
            art: media,
        });
    for t in m.commands.iter().filter(|v| v[0] == "text").take(96) {
        let Some(label) = t[1].as_str() else { continue };
        // The small starter view should keep the HUD in proportion to the
        // world. An 8 px lower bound clips instructions in narrow previews.
        let size = (number(&t[4]) * z).clamp(if z < 0.5 { 4. } else { 8. }, 90.);
        let x = number(&t[2]) * z;
        let y = number(&t[3]) * z;
        let mut line = pos(x, y - size, 900., size * 2.).flex_row().items_center();
        match t[6].as_str() {
            Some("center") => line = line.left(x - 450.).justify_center(),
            Some("right") => line = line.left(x - 900.).justify_end(),
            _ => (),
        }
        scene = scene.child(
            line.child(
                text(short(label, 96))
                    .size(size)
                    .weight(t[7].as_u64().unwrap_or(620).clamp(200, 900) as u16)
                    .color(color(&t[5]))
                    .measured(),
            ),
        );
    }
    scene
}
impl Nova {
    pub(super) fn program_screen(&self, v: &Entity<Self>, w: f32, h: f32, session: &Session) -> Div {
        let m = session.machine.as_ref().unwrap();
        let Game::Script { program } = &session.game else { unreachable!() };
        let r = area(w, h, m.size);
        let media = session
            .art
            .iter()
            .filter_map(|(k, path)| self.cache.get(path).map(|a| (k.clone(), a.clone())))
            .collect();
        let scene = game_frame(m, media, r);
        let toggle = |s: &mut Nova| {
            if let Some(m) = s.machine_mut() {
                m.pause(!m.paused)
            }
            Ok(())
        };
        let controls = pos(w - 191., 0., 176., 46.)
            .flex_row()
            .gap(6.)
            .items_center()
            .justify_end()
            .child(action(
                ico_btn(if m.paused { PLAY } else { "M8 5v14M16 5v14" }),
                v,
                "pause-script",
                toggle,
            ))
            .child(action(ico_btn(ROTATE), v, "play-reset", Nova::restart_program))
            .child(div().w(1.).h(15.).bg(c(LINE)).mx(4.))
            .child(action(
                subtle(row().h(30.).px(9.))
                    .child(ico(CLOSE, 14., 0xbec6d9))
                    .child(txt("Esc", 12., 0xbec6d9, 580)),
                v,
                "play-stop",
                Nova::stop_game,
            ));
        let mut root = div()
            .size_full()
            .bg(c(0x0b0d16))
            .child(scene)
            .child(
                pos(self.title_inset + 18., 0., w - self.title_inset - 228., 46.)
                    .flex_row()
                    .items_center()
                    .gap(14.)
                    .child(div().size(7.).rounded_full().bg(c(0xa589ff)))
                    .child(txt(short(&session.title, 22), 15., INK, 640))
                    .child(div().w(1.).h(14.).bg(c(0x37394a)))
                    .child(txt(
                        short(&program.goal, ((w - 690.) / 13.).max(20.) as usize),
                        13.,
                        0xabb3c9,
                        480,
                    )),
            )
            .child(controls);
        if m.paused || m.end.is_some() {
            let (headline, note) = match &m.end {
                Some((ok, msg)) => (
                    if *ok {
                        tr("目标达成", "Objective complete")
                    } else {
                        tr("本局结束", "Game over")
                    },
                    msg.as_str(),
                ),
                None => (tr("已暂停", "Paused"), program.goal.as_str()),
            };
            let mut panel = glass(v_flex().w(490.).p(26.).gap(13.).items_center(), 0.98)
                .child(txt(headline, 22., INK, 660))
                .child(txt(short(note, 32), 14., 0xe0d9ff, 550))
                .child(line(430.));
            for span in design_ui::wrap(&program.controls, 32.).into_iter().take(4) {
                panel = panel.child(txt(&program.controls[span], 14., 0xc2c9dc, 460));
            }
            let resume = controls::button(
                if m.end.is_some() {
                    tr("再玩一局", "Play again")
                } else {
                    tr("继续游戏", "Resume")
                },
                PLAY,
                Tone::Primary,
            );
            panel = panel.child(action(resume, v, "resume-script", |s| {
                if let Some(m) = s.machine_mut()
                    && m.end.is_none()
                {
                    m.pause(false);
                    Ok(())
                } else {
                    s.restart_program()
                }
            }));
            root = root.child(
                pos(0., 46., w, h - 46.)
                    .bg(Color::rgba_u8(1, 3, 12, 0.58))
                    .block_mouse()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .child(panel),
            );
        }
        root
    }
}

#[cfg(test)]
#[path = "field_bench.rs"]
mod field_bench;
