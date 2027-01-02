use super::*;
use crate::{
    art::Media,
    play::{Game, Session},
};
use jian_ui::{LayoutId, Painter, Point2D as P};
use serde_json::Value;
use std::{collections::BTreeMap, rc::Rc};

pub(crate) fn area(w: f32, h: f32, (cw, ch): (f32, f32)) -> Rect {
    let scale = (w / cw).min(h / ch);
    Rect::xywh((w - cw * scale) * 0.5, (h - ch * scale) * 0.5, cw * scale, ch * scale)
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
    shaders: Rc<std::cell::RefCell<crate::shader_dsl::ShaderLibrary>>,
    profiler: Rc<std::cell::RefCell<crate::gamepad::FrameProfiler>>,
    level: Rc<std::cell::RefCell<crate::level_edit::LevelStore>>,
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
        let shake = self.data.iter().rev().find(|v| v[0] == "postfx" && v[1] == "shake");
        let shake_off = shake.map_or(P::ZERO, |s| {
            P::new(s[2].get("x").map(number).unwrap_or(0.) * z, s[2].get("y").map(number).unwrap_or(0.) * z)
        });
        let origin = r.origin + shake_off;
        let pt = |x: &Value, y: &Value| origin + P::new(number(x), number(y)) * z;
        let stereo_ipd = self
            .data
            .iter()
            .rev()
            .find(|v| v[0] == "xr")
            .map(|v| number(&v[1]).clamp(0., 0.3))
            .unwrap_or(0.);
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
                    if stereo_ipd > 0.001 {
                        let hw = r.size.x * 0.5;
                        let aspect = hw / r.size.y.max(1.);
                        let left_r = Rect { origin: r.origin, size: P::new(hw, r.size.y) };
                        let right_r =
                            Rect { origin: r.origin + P::new(hw, 0.), size: P::new(hw, r.size.y) };
                        if let Ok(wl) = crate::space::build_eye(
                            &self.data,
                            &self.art,
                            aspect,
                            &self.actors,
                            -stereo_ipd * 0.5,
                        ) {
                            p.draw_scene_3d(left_r, std::sync::Arc::new(wl));
                        }
                        if let Ok(wr) = crate::space::build_eye(
                            &self.data,
                            &self.art,
                            aspect,
                            &self.actors,
                            stereo_ipd * 0.5,
                        ) {
                            p.draw_scene_3d(right_r, std::sync::Arc::new(wr));
                        }
                        p.stroke_line(
                            P::new(r.origin.x + hw, r.origin.y),
                            P::new(r.origin.x + hw, r.origin.y + r.size.y),
                            Color::rgba_u8(0, 0, 0, 0.7),
                            2.,
                        );
                    } else if let Ok(world) =
                        crate::space::build(&self.data, &self.art, r.size.x / r.size.y, &self.actors)
                    {
                        p.draw_scene_3d(r, std::sync::Arc::new(world));
                    }
                }
                "shader" if n(4) > 0. && n(5) > 0. => {
                    let name = v[1].as_str().unwrap_or("");
                    if let Some(compiled) = self.shaders.borrow().shaders.get(name) {
                        let opts = &v[6];
                        let dest = Rect { origin: pos(2), size: P::new(n(4), n(5)) };
                        let radius = opts
                            .get("radius")
                            .map(number)
                            .unwrap_or(0.)
                            .clamp(0., dest.size.x.min(dest.size.y) * 0.5)
                            * z;
                        let opacity = opts
                            .get("opacity")
                            .and_then(Value::as_f64)
                            .map(|x| x as f32)
                            .unwrap_or(1.)
                            .clamp(0., 1.);
                        let t = opts.get("t").or_else(|| opts.get("u_time")).map(number).unwrap_or(0.);
                        let res_arr = [dest.size.x.max(1.), dest.size.y.max(1.)];
                        let mut owned_vals: Vec<(String, Vec<f32>)> = Vec::with_capacity(16);
                        owned_vals.push(("u_res".into(), res_arr.to_vec()));
                        owned_vals.push(("u_time".into(), vec![t]));
                        for k in 0..8 {
                            let key = format!("u{k}");
                            let val = opts.get(&key).map(number).unwrap_or(0.);
                            owned_vals.push((key, vec![val]));
                        }
                        if let Some(obj) = opts.as_object() {
                            for (k, val) in obj {
                                if matches!(
                                    k.as_str(),
                                    "t" | "u_time"
                                        | "u_res"
                                        | "res"
                                        | "radius"
                                        | "opacity"
                                        | "u0"
                                        | "u1"
                                        | "u2"
                                        | "u3"
                                        | "u4"
                                        | "u5"
                                        | "u6"
                                        | "u7"
                                ) || owned_vals.len() >= 16
                                {
                                    continue;
                                }
                                if let Some(f) = val.as_f64() {
                                    owned_vals.push((k.clone(), vec![f as f32]));
                                } else if let Some(arr) = val.as_array() {
                                    let floats: Vec<f32> = arr
                                        .iter()
                                        .take(4)
                                        .map(|x| x.as_f64().unwrap_or(0.) as f32)
                                        .collect();
                                    if !floats.is_empty() {
                                        owned_vals.push((k.clone(), floats));
                                    }
                                }
                            }
                        }
                        let uniform_refs: Vec<(&str, &[f32])> =
                            owned_vals.iter().map(|(k, v)| (k.as_str(), v.as_slice())).collect();
                        p.fill_round_rect_shader(
                            dest,
                            radius,
                            compiled.to_sksl(),
                            &uniform_refs,
                            opacity,
                            Color::rgba_u8(48, 72, 118, 0.85),
                        );
                    }
                }
                "postfx" => {
                    let kind = v[1].as_str().unwrap_or("");
                    let opts = &v[2];
                    let opt_f = |k: &str, d: f32| {
                        opts.get(k).and_then(Value::as_f64).map(|x| x as f32).unwrap_or(d)
                    };
                    match kind {
                        "vignette" => {
                            let strength = opt_f("strength", 0.45).clamp(0., 1.);
                            let col = opts.get("color").map(color).unwrap_or(Color::rgba_u8(0, 0, 0, 1.));
                            p.fill_round_rect_radial_gradient(
                                r,
                                0.,
                                &[
                                    (0., Color { a: 0., ..col }),
                                    (0.55, Color { a: strength * 0.25, ..col }),
                                    (1., Color { a: strength, ..col }),
                                ],
                                0.5,
                                0.5,
                                0.72,
                                1.,
                            );
                        }
                        "bloom" => {
                            let intensity = opt_f("intensity", 0.25).clamp(0., 0.85);
                            let col =
                                opts.get("color").map(color).unwrap_or(Color::rgba_u8(255, 240, 210, 1.));
                            p.fill_round_rect_radial_gradient(
                                r,
                                0.,
                                &[
                                    (0., Color { a: intensity * 0.45, ..col }),
                                    (0.6, Color { a: intensity * 0.14, ..col }),
                                    (1., Color { a: 0., ..col }),
                                ],
                                0.5,
                                0.5,
                                0.65,
                                1.,
                            );
                        }
                        "crt" => {
                            let strength = opt_f("strength", 0.22).clamp(0., 0.8);
                            let step = (opt_f("scanlines", 4.) * z).max(2.5);
                            let line_col = Color::rgba_u8(0, 0, 0, strength);
                            let mut y = r.origin.y;
                            let end_y = r.origin.y + r.size.y;
                            while y < end_y {
                                p.fill_round_rect(
                                    Rect { origin: P::new(r.origin.x, y), size: P::new(r.size.x, 1.) },
                                    0.,
                                    line_col,
                                );
                                y += step;
                            }
                        }
                        "chromatic" => {
                            let strength = opt_f("strength", 0.18).clamp(0., 0.6);
                            let strip = (opt_f("offset", 6.) * z).clamp(2., 24.);
                            p.fill_round_rect(
                                Rect { origin: r.origin, size: P::new(strip, r.size.y) },
                                0.,
                                Color::rgba_u8(255, 30, 80, strength),
                            );
                            p.fill_round_rect(
                                Rect {
                                    origin: P::new(r.origin.x + r.size.x - strip, r.origin.y),
                                    size: P::new(strip, r.size.y),
                                },
                                0.,
                                Color::rgba_u8(30, 220, 255, strength),
                            );
                        }
                        "grade" => {
                            let col =
                                opts.get("tint").map(color).unwrap_or(Color::rgba_u8(255, 220, 180, 0.15));
                            let alpha = opt_f("strength", col.a.min(0.45)).clamp(0., 0.8);
                            p.fill_round_rect(r, 0., Color { a: alpha, ..col });
                        }
                        "shockwave" => {
                            let cx = r.origin.x + opt_f("x", self.logical_width * 0.5) * z;
                            let cy = r.origin.y + opt_f("y", r.size.y * 0.5 / z.max(1e-4)) * z;
                            let rad = opt_f("radius", 120.) * z;
                            let w = (opt_f("width", 14.) * z).clamp(1., 64.);
                            let col =
                                opts.get("color").map(color).unwrap_or(Color::rgba_u8(160, 235, 255, 0.65));
                            if rad > 0. {
                                let sq =
                                    Rect { origin: P::new(cx - rad, cy - rad), size: P::splat(rad * 2.) };
                                p.stroke_round_rect(sq, rad, col, w);
                            }
                        }
                        "blur" | "backdropBlur" => {
                            let sigma = opt_f("sigma", 8.).clamp(0.5, 48.) * z;
                            let box_r = if opts.get("w").is_some() && opts.get("h").is_some() {
                                Rect {
                                    origin: origin + P::new(opt_f("x", 0.), opt_f("y", 0.)) * z,
                                    size: P::new(opt_f("w", 0.), opt_f("h", 0.)) * z,
                                }
                            } else {
                                r
                            };
                            if box_r.size.x > 0. && box_r.size.y > 0. {
                                let rad = (opt_f("radius", 0.) * z)
                                    .clamp(0., box_r.size.x.min(box_r.size.y) * 0.5);
                                let tint =
                                    opts.get("tint").map(color).unwrap_or(Color::rgba_u8(14, 18, 28, 0.18));
                                p.save();
                                p.clip_rect(box_r);
                                p.push_backdrop_blur_layer(sigma);
                                p.fill_round_rect(box_r, rad, tint);
                                p.restore();
                                p.restore();
                            }
                        }
                        "glass" => {
                            let sigma = opt_f("sigma", 10.).clamp(0.5, 48.) * z;
                            let box_r = if opts.get("w").is_some() && opts.get("h").is_some() {
                                Rect {
                                    origin: origin + P::new(opt_f("x", 0.), opt_f("y", 0.)) * z,
                                    size: P::new(opt_f("w", 0.), opt_f("h", 0.)) * z,
                                }
                            } else {
                                r
                            };
                            if box_r.size.x > 0. && box_r.size.y > 0. {
                                let rad = (opt_f("radius", 14.) * z)
                                    .clamp(0., box_r.size.x.min(box_r.size.y) * 0.5);
                                let tint = opts
                                    .get("tint")
                                    .map(color)
                                    .unwrap_or(Color::rgba_u8(210, 232, 255, 0.14));
                                let glass = jian_widgets::GlassRefraction {
                                    rect: box_r,
                                    radii: [rad; 4],
                                    strength: opt_f("strength", 0.35).clamp(0., 2.),
                                    width: (opt_f("rim", 16.) * z).clamp(2., 64.),
                                    dispersion: opt_f("dispersion", 0.2).clamp(0., 1.),
                                    merge: None,
                                };
                                p.save();
                                p.clip_rect(box_r);
                                p.push_glass_layer(sigma, glass);
                                p.fill_round_rect(box_r, rad, tint);
                                p.restore();
                                p.restore();
                            }
                        }
                        _ => {}
                    }
                }
                "gradient" if n(3) > 0. && n(4) > 0. => {
                    let dest = Rect { origin: pos(1), size: P::new(n(3), n(4)) };
                    if let Some(arr) = v[5].as_array() {
                        let stops: Vec<(f32, Color)> = arr
                            .iter()
                            .take(12)
                            .filter_map(|item| {
                                let pair = item.as_array()?;
                                if pair.len() < 2 {
                                    return None;
                                }
                                Some((number(&pair[0]).clamp(0., 1.), color(&pair[1])))
                            })
                            .collect();
                        if stops.len() >= 2 {
                            let angle = number(&v[6]);
                            let rad = n(7).clamp(0., n(3).min(n(4)) * 0.5);
                            p.fill_round_rect_linear_gradient(dest, rad, &stops, angle, 1.);
                        }
                    } else {
                        p.fill_round_rect_linear_gradient(
                            dest,
                            n(8).clamp(0., n(3).min(n(4)) * 0.5),
                            &[(0., color(&v[5])), (1., color(&v[6]))],
                            number(&v[7]),
                            1.,
                        );
                    }
                }
                "shadow" if n(3) > 0. && n(4) > 0. => {
                    let dest = Rect { origin: pos(1), size: P::new(n(3), n(4)) };
                    let rad = n(5).clamp(0., n(3).min(n(4)) * 0.5);
                    let blur = n(6).clamp(0.5, 160.);
                    p.fill_drop_shadow(dest, rad, blur, color(&v[7]));
                }
                "path" if n(4) > 0. => {
                    if let Some(d) = v[1].as_str() {
                        let sz = n(4);
                        let top_left = pos(2) - P::splat(sz * 0.5);
                        let viewbox =
                            v.get(8).and_then(Value::as_f64).map(|x| x as f32).unwrap_or(24.).max(1.);
                        if let Some(fill_s) = v[5].as_str().filter(|s| !s.is_empty()) {
                            p.fill_svg_path(d, top_left, sz, viewbox, color(&Value::String(fill_s.into())));
                        }
                        if let Some(stroke_s) = v[6].as_str().filter(|s| !s.is_empty()) {
                            p.stroke_svg_path(
                                d,
                                top_left,
                                sz,
                                color(&Value::String(stroke_s.into())),
                                width(7),
                            );
                        }
                    }
                }
                "circleFill" if n(3) > 0. => {
                    let radius = n(3);
                    let frac = number(&v[4]).clamp(0., 1.);
                    if frac > 0.001 {
                        let square =
                            Rect { origin: pos(1) - P::splat(radius), size: P::splat(radius * 2.) };
                        let fill_h = radius * 2. * frac;
                        let fill_r = Rect {
                            origin: P::new(square.origin.x, square.origin.y + radius * 2. - fill_h),
                            size: P::new(radius * 2., fill_h),
                        };
                        p.save();
                        p.clip_oval(square);
                        p.fill_round_rect(fill_r, 0., color(&v[5]));
                        p.restore();
                    }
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
                    let rad = n(3);
                    let start = number(&v[4]);
                    let span = (number(&v[5]) - start).clamp(0., std::f32::consts::TAU);
                    if span > 1e-4 {
                        let count = ((rad * span / 3.2).ceil() as usize).clamp(4, 128);
                        let mut pts = Vec::with_capacity(count + 1);
                        let center = pos(1);
                        for j in 0..=count {
                            let a = start + span * j as f32 / count as f32;
                            pts.push(center + P::new(a.cos(), a.sin()) * rad);
                        }
                        p.stroke_polyline(&pts, color(&v[6]), width(7));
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
                        let points: Vec<P> = if list.first().is_some_and(Value::is_array) {
                            list.iter()
                                .take(64)
                                .filter_map(|item| {
                                    let xy = item.as_array()?;
                                    (xy.len() >= 2).then(|| pt(&xy[0], &xy[1]))
                                })
                                .collect()
                        } else {
                            list.chunks_exact(2).take(64).map(|xy| pt(&xy[0], &xy[1])).collect()
                        };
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
                            if let Some(mask_s) = v.get(8).and_then(Value::as_str) {
                                if mask_s == "circle" || mask_s == "oval" {
                                    let side = size.x.min(size.y);
                                    let oval = Rect {
                                        origin: pos(2) - P::splat(side * 0.5),
                                        size: P::splat(side),
                                    };
                                    p.clip_oval(oval);
                                }
                            } else if let Some(rad) = v.get(8).and_then(Value::as_f64).filter(|&x| x > 0.) {
                                p.clip_round_rect(dest, (rad as f32 * z).min(size.x.min(size.y) * 0.5));
                            }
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
        {
            let prof = self.profiler.borrow();
            if prof.overlay {
                let pad_x = r.origin.x + 12. * z;
                let pad_y = r.origin.y + 12. * z;
                let cw = 264. * z;
                let ch = (96. + (prof.scopes().len().min(4) as f32) * 14.) * z;
                let box_r = Rect { origin: P::new(pad_x, pad_y), size: P::new(cw, ch) };
                p.fill_round_rect(box_r, 8. * z, Color::rgba_u8(8, 12, 22, 0.84));
                p.stroke_round_rect(box_r, 8. * z, Color::rgba_u8(120, 210, 255, 0.35), 1.);
                let hist = prof.history();
                if !hist.is_empty() {
                    let gx = pad_x + 10. * z;
                    let gy = pad_y + 44. * z;
                    let gw = cw - 20. * z;
                    let gh = 38. * z;
                    p.fill_round_rect(
                        Rect { origin: P::new(gx, gy), size: P::new(gw, gh) },
                        4. * z,
                        Color::rgba_u8(20, 28, 46, 0.9),
                    );
                    let bw = (gw / hist.len().max(1) as f32).max(1.);
                    for (idx, &ms) in hist.iter().enumerate() {
                        let bh = ((ms / 33.33).clamp(0.05, 1.) * gh).max(1.);
                        let bar_col = if ms > 22. {
                            Color::rgba_u8(255, 92, 108, 0.9)
                        } else if ms > 17. {
                            Color::rgba_u8(255, 200, 88, 0.9)
                        } else {
                            Color::rgba_u8(88, 240, 180, 0.9)
                        };
                        p.fill_round_rect(
                            Rect {
                                origin: P::new(gx + idx as f32 * bw, gy + gh - bh),
                                size: P::new((bw - 0.5).max(1.), bh),
                            },
                            0.,
                            bar_col,
                        );
                    }
                }
            }
        }
        // F2 Visual Scene Editor overlay: grid, selection outline, interactive W/E/R Transform Gizmo & Inspector panel.
        {
            let lv = self.level.borrow();
            if lv.edit_mode {
                if lv.level.grid_snap >= 4. {
                    let step = lv.level.grid_snap * z;
                    let gcol = Color::rgba_u8(140, 190, 255, 0.11);
                    let mut gx = r.origin.x + step;
                    while gx < r.origin.x + r.size.x {
                        p.fill_round_rect(
                            Rect { origin: P::new(gx, r.origin.y), size: P::new(1., r.size.y) },
                            0.,
                            gcol,
                        );
                        gx += step;
                    }
                    let mut gy = r.origin.y + step;
                    while gy < r.origin.y + r.size.y {
                        p.fill_round_rect(
                            Rect { origin: P::new(r.origin.x, gy), size: P::new(r.size.x, 1.) },
                            0.,
                            gcol,
                        );
                        gy += step;
                    }
                }
                if let Some(sel_id) = lv.selected.as_deref()
                    && let Some(ent) = lv.level.entities.iter().find(|e| e.id == sel_id)
                {
                    let wp = lv.world_pos(sel_id).unwrap_or([ent.x, ent.y, ent.z]);
                    let (cx, cy, bw, bh) = match ent.kind.as_str() {
                        "circle" => (wp[0], wp[1], ent.sx.max(12.) * 2., ent.sx.max(12.) * 2.),
                        "sprite" => (wp[0], wp[1], ent.sx.max(16.), ent.sy.max(16.)),
                        "rect" => {
                            (wp[0] + ent.sx * 0.5, wp[1] + ent.sy * 0.5, ent.sx.max(12.), ent.sy.max(12.))
                        }
                        _ => (self.logical_width * 0.5, r.size.y * 0.5 / z.max(1e-4), 48., 48.),
                    };
                    let sx = r.origin.x + (cx - bw * 0.5) * z;
                    let sy = r.origin.y + (cy - bh * 0.5) * z;
                    let sel_r = Rect { origin: P::new(sx, sy), size: P::new(bw * z, bh * z) };
                    p.stroke_round_rect(sel_r, 3. * z, Color::rgba_u8(56, 189, 248, 0.92), 2.);
                    let gx = r.origin.x + cx * z;
                    let gy = r.origin.y + cy * z;
                    match lv.gizmo_mode {
                        crate::level_edit::GizmoMode::Move => {
                            let len = 46. * z;
                            p.fill_round_rect(
                                Rect { origin: P::new(gx, gy - 1.5 * z), size: P::new(len, 3. * z) },
                                1.,
                                Color::rgba_u8(248, 113, 113, 0.95),
                            );
                            p.fill_round_rect(
                                Rect {
                                    origin: P::new(gx + len - 4. * z, gy - 5. * z),
                                    size: P::new(10. * z, 10. * z),
                                },
                                2. * z,
                                Color::rgba_u8(248, 113, 113, 1.0),
                            );
                            p.fill_round_rect(
                                Rect { origin: P::new(gx - 1.5 * z, gy - len), size: P::new(3. * z, len) },
                                1.,
                                Color::rgba_u8(74, 222, 128, 0.95),
                            );
                            p.fill_round_rect(
                                Rect {
                                    origin: P::new(gx - 5. * z, gy - len - 6. * z),
                                    size: P::new(10. * z, 10. * z),
                                },
                                2. * z,
                                Color::rgba_u8(74, 222, 128, 1.0),
                            );
                        }
                        crate::level_edit::GizmoMode::Rotate => {
                            let rad = 36. * z;
                            p.stroke_round_rect(
                                Rect { origin: P::new(gx - rad, gy - rad), size: P::splat(rad * 2.) },
                                rad,
                                Color::rgba_u8(56, 189, 248, 0.95),
                                2.5,
                            );
                            let hx = gx + ent.rz.cos() * rad;
                            let hy = gy + ent.rz.sin() * rad;
                            p.fill_round_rect(
                                Rect { origin: P::new(hx - 5. * z, hy - 5. * z), size: P::splat(10. * z) },
                                5. * z,
                                Color::rgba_u8(250, 204, 21, 1.0),
                            );
                        }
                        crate::level_edit::GizmoMode::Scale => {
                            let len = 42. * z;
                            let col = Color::rgba_u8(251, 191, 36, 0.95);
                            p.fill_round_rect(
                                Rect { origin: P::new(gx, gy - 1.5 * z), size: P::new(len, 3. * z) },
                                1.,
                                col,
                            );
                            p.fill_round_rect(
                                Rect { origin: P::new(gx - 1.5 * z, gy - len), size: P::new(3. * z, len) },
                                1.,
                                col,
                            );
                            p.fill_round_rect(
                                Rect {
                                    origin: P::new(gx + len - 4. * z, gy - 5. * z),
                                    size: P::splat(10. * z),
                                },
                                1.,
                                col,
                            );
                            p.fill_round_rect(
                                Rect {
                                    origin: P::new(gx - 5. * z, gy - len - 6. * z),
                                    size: P::splat(10. * z),
                                },
                                1.,
                                col,
                            );
                        }
                    }
                }
                let iw = 274. * z;
                let ih = 96. * z;
                let ix = r.origin.x + r.size.x - iw - 12. * z;
                let iy = r.origin.y + 12. * z;
                let box_r = Rect { origin: P::new(ix, iy), size: P::new(iw, ih) };
                p.fill_round_rect(box_r, 8. * z, Color::rgba_u8(10, 14, 26, 0.88));
                p.stroke_round_rect(box_r, 8. * z, Color::rgba_u8(56, 189, 248, 0.45), 1.2);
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
            shaders: m.shaders.clone(),
            profiler: m.profiler.clone(),
            level: m.level.clone(),
        });
    {
        let prof = m.profiler.borrow();
        if prof.overlay {
            let (fps, ms, p95, low1, draws, script_ms) = prof.summary();
            let line1 = format!("FPS {fps:.0} · {ms:.1}ms · P95 {p95:.1}ms");
            let line2 = format!("1%L {low1:.0} · JS {script_ms:.2}ms · Draws {draws}");
            scene =
                scene
                    .child(pos(22. * z, 18. * z, 250. * z, 16. * z).child(
                        text(line1).size((11.5 * z).max(8.)).weight(650).color(c(0x8ff5d4)).measured(),
                    ))
                    .child(pos(22. * z, 34. * z, 250. * z, 15. * z).child(
                        text(line2).size((10.5 * z).max(7.5)).weight(500).color(c(0xd5e2ff)).measured(),
                    ));
            for (idx, (name, sms)) in prof.scopes().iter().take(4).enumerate() {
                let sl = format!("{name}: {sms:.2}ms");
                scene = scene.child(
                    pos(22. * z, (98. + idx as f32 * 14.) * z, 240. * z, 14. * z)
                        .child(text(sl).size((10. * z).max(7.)).weight(500).color(c(0xaab8d8)).measured()),
                );
            }
        }
    }
    {
        let lv = m.level.borrow();
        if lv.edit_mode {
            let ix = m.size.0 - 276.;
            let header = format!(
                "F2 SCENE · {} · Snap {} · {} ents",
                lv.gizmo_mode.as_str().to_uppercase(),
                lv.level.grid_snap as i32,
                lv.level.entities.len()
            );
            let sel_line = if let Some(id) = lv.selected.as_deref()
                && let Some(e) = lv.level.entities.iter().find(|x| x.id == id)
            {
                let pfx = if e.parent.is_empty() { String::new() } else { format!(" ←{}", e.parent) };
                format!("{} ({}){}  [{:.0},{:.0},{:.0}]", e.id, e.kind, pfx, e.x, e.y, e.z)
            } else {
                "Click entity · W Move · E Rot · R Scale".into()
            };
            let hint = "Arrows nudge · D dup · G grid · Z/Y undo";
            scene =
                scene
                    .child(pos(ix * z, 20. * z, 258. * z, 16. * z).child(
                        text(header).size((11. * z).max(8.)).weight(680).color(c(0x38bdf8)).measured(),
                    ))
                    .child(pos(ix * z, 40. * z, 258. * z, 16. * z).child(
                        text(sel_line).size((10.5 * z).max(7.5)).weight(560).color(c(0xe2e8f0)).measured(),
                    ))
                    .child(pos(ix * z, 60. * z, 258. * z, 15. * z).child(
                        text(hint).size((9.5 * z).max(7.)).weight(480).color(c(0x94a3b8)).measured(),
                    ));
        }
    }
    for t in m.commands.iter().filter(|v| v[0] == "text").take(512) {
        let Some(label) = t[1].as_str() else { continue };
        // The small starter view should keep the HUD in proportion to the
        // world. An 8 px lower bound clips instructions in narrow previews.
        let size = (number(&t[4]) * z).clamp(if z < 0.5 { 4. } else { 8. }, 90.);
        let x = number(&t[2]) * z;
        let y = number(&t[3]) * z;
        let weight = t[7].as_u64().unwrap_or(620).clamp(200, 900) as u16;
        let short_label = short(label, 96);
        let shadow_col = match t.get(8) {
            Some(Value::String(s)) if !s.is_empty() => Some(color(&Value::String(s.clone()))),
            Some(Value::Bool(true)) => Some(Color::rgba_u8(8, 12, 22, 0.78)),
            _ => None,
        };
        if let Some(scol) = shadow_col {
            let off = (1.15 * z).clamp(0.8, 2.5);
            let mut sline = pos(x + off * 0.4, y - size + off, 900., size * 2.).flex_row().items_center();
            match t[6].as_str() {
                Some("center") => sline = sline.left(x + off * 0.4 - 450.).justify_center(),
                Some("right") => sline = sline.left(x + off * 0.4 - 900.).justify_end(),
                _ => (),
            }
            scene = scene.child(
                sline.child(text(short_label.clone()).size(size).weight(weight).color(scol).measured()),
            );
        }
        let mut line = pos(x, y - size, 900., size * 2.).flex_row().items_center();
        match t[6].as_str() {
            Some("center") => line = line.left(x - 450.).justify_center(),
            Some("right") => line = line.left(x - 900.).justify_end(),
            _ => (),
        }
        scene = scene
            .child(line.child(text(short_label).size(size).weight(weight).color(color(&t[5])).measured()));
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
        let controls = pos(w - 154., 10., 142., 32.)
            .rounded(16.)
            .bg(Color::rgba_u8(12, 16, 28, 0.42))
            .px(6.)
            .flex_row()
            .gap(4.)
            .items_center()
            .justify_end()
            .child(action(
                ico_btn(if m.paused { PLAY } else { "M8 5v14M16 5v14" }),
                v,
                "pause-script",
                toggle,
            ))
            .child(action(ico_btn(ROTATE), v, "play-reset", Nova::restart_program))
            .child(div().w(1.).h(12.).bg(Color::rgba_u8(255, 255, 255, 0.16)).mx(2.))
            .child(action(
                row()
                    .h(26.)
                    .px(6.)
                    .gap(3.)
                    .items_center()
                    .child(ico(CLOSE, 13., 0xdbe3f4))
                    .child(txt("Esc", 11., 0xdbe3f4, 580)),
                v,
                "play-stop",
                Nova::stop_game,
            ));
        let mut root = div().size_full().bg(c(0x0b0d16)).child(scene).child(controls);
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
                pos(0., 0., w, h)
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
