//! One continuous surface under the viewport and floating controls.
use crate::art::c;
use jian_ui::{LayoutId, Painter, prelude::*};
use std::f32::consts::TAU;

fn tint(color: u32, a: f32) -> Color {
    Color { a, ..c(color) }
}

pub struct Backdrop {
    pub viewport: Rect,
    pub model: bool,
    pub focused: bool,
}

impl IntoElement for Backdrop {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for Backdrop {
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
        if r.size.min_element() <= 0. {
            return;
        }
        if !self.model {
            p.fill_round_rect_radial_gradient(
                r,
                0.,
                &[(0., c(0x222535)), (1., c(0x0e0f16))],
                0.5,
                0.5,
                0.78,
                1.,
            );
            return;
        }
        let Rect { origin, size } = self.viewport;
        let cx = origin.x + size.x * 0.5;
        let cy = origin.y + size.y * 0.61;
        p.fill_round_rect_radial_gradient(
            r,
            0.,
            &[(0., c(0x555979)), (0.34, c(0x383c59)), (0.72, c(0x1d2032)), (1., c(0x10121d))],
            cx / r.size.x,
            cy / r.size.y,
            0.715,
            1.,
        );
        let span = size.x.min(size.y * 1.37);
        let pt = |x: f32, y: f32| Point2D::new(cx + x * span, origin.y + y * size.y);
        let horizon = 0.656;
        let base = 0.858;
        let end = (r.size.y - origin.y) / size.y;
        // The floor extends underneath the dock. Fade the grid into the sky.
        p.save();
        p.clip_rect(r);
        for i in -28..=28 {
            let x = i as f32 * 0.082;
            p.stroke_line(
                pt(x * 0.4, horizon),
                pt(x * (0.4 + 1.8 * (end - horizon)), end),
                tint(0xb3bcfa, 0.12),
                0.8,
            );
        }
        for i in 0..20 {
            let y = horizon + 0.002 * (i * i) as f32;
            if y > end {
                break;
            }
            p.stroke_line(pt(-2., y), pt(2., y), tint(0xc6c9ff, 0.12), 0.85);
        }
        let floor =
            Rect { origin: pt(-0.32, base - 0.079), size: Point2D::new(0.64 * span, 0.158 * size.y) };
        p.fill_round_rect_radial_gradient(
            floor,
            0.,
            &[(0., tint(0x090919, 0.93)), (1., tint(0x111027, 0.))],
            0.50,
            0.5,
            0.5,
            1.,
        );
        for (rx, ry, alpha, stroke) in
            [(0.336, 0.074, 0.1, 5.), (0.336, 0.074, 0.7, 1.), (0.348, 0.078, 0.22, 0.8)]
        {
            let dots = (0..=160)
                .map(|i| {
                    let t = i as f32 / 160. * TAU;
                    pt(rx * t.cos(), base + ry * t.sin())
                })
                .collect::<Vec<_>>();
            p.stroke_polyline(&dots, tint(0xb99dff, alpha), stroke);
        }
        let fade = Rect::xywh(0., r.size.y * 0.80, r.size.x, r.size.y * 0.20);
        if !self.focused {
            p.fill_round_rect_linear_gradient(
                fade,
                0.,
                &[(0., tint(0x10101c, 0.)), (1., tint(0x10101c, 0.58))],
                90.,
                1.,
            );
        }
        p.restore();
    }
}
