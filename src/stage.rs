use super::*;
impl Nova {
    pub(super) fn stage(&self, v: &Entity<Self>, x: f32, w: f32, h: f32) -> Div {
        let view = v.clone();
        let scroll = v.clone();
        let model = self.is_model();
        let area = pos(x, if self.immersive { 0. } else { 60. }, w, h)
            .id("stage")
            .overflow_hidden()
            .on_mouse_down(move |e, win, app| {
                let rect = win.element_bounds(&"stage".into()).unwrap();
                view.update(app, |s, cx| {
                    s.down(e.position, rect);
                    cx.notify()
                });
                true
            })
            .on_scroll_wheel(move |e, _, app| {
                scroll.update(app, |s, cx| {
                    s.show_controls();
                    s.camera.zoom = (s.camera.zoom * (-e.delta_y * 0.002).exp()).clamp(0.4, 2.6);
                    cx.notify()
                });
                true
            })
            .child(Art { media: self.cache.get(&self.current).cloned(), camera: self.camera, main: true });
        if self.immersive {
            return area.when(self.controls_visible, |d| d.child(self.focus_controls(v, w, h)));
        }
        let mut top = glass(row().h(39.).p(3.).gap(2.).absolute().left(14.).top(0.), 0.78).rounded(12.);
        if model {
            top = top
                .child(menu(
                    subtle(row().h(31.).px(10.))
                        .child(txt(tr("透视", "Perspective"), 13., INK, 500))
                        .child(ico(DOWN, 12., MUTED)),
                    v,
                    "view",
                    Menu::View,
                ))
                .child(div().h(16.).w(1.).mx(3.).bg(c(LINE)));
            for (i, d) in [MOVE, ROTATE, FIT].iter().enumerate().filter(|_| self.spec().is_some()) {
                let selected = self.transform == i;
                let tool = subtle(row().w(33.).h(31.).justify_center())
                    .when(selected, |d| d.bg(c(ACTIVE)))
                    .child(ico(d, 16., if selected { LILAC } else { INK }));
                top = top.child(action(tool, v, ("transform", i), move |s| {
                    s.transform = i;
                    Ok(())
                }));
            }
            if self.spec().is_some() {
                top = top.child(div().h(16.).w(1.).mx(3.).bg(c(LINE)));
            }
        }
        top = top.child(action(
            subtle(row().h(31.).px(11.)).child(txt(
                format!("{:.0}%", self.camera.zoom * 100.),
                12.,
                INK,
                500,
            )),
            v,
            "reset",
            |s| {
                s.camera = Camera::default();
                Ok(())
            },
        ));
        let focus = glass(row().absolute().right(14.).top(0.).h(39.).px(12.), 0.78)
            .rounded(12.)
            .child(ico(FOCUS, 16., INK))
            .child(txt(tr("专注", "Focus"), 13., INK, 500))
            .child(txt("Tab", 11., MUTED, 500));
        let mut scene = area.child(top).child(action(focus, v, "focus", |s| {
            s.toggle_focus();
            Ok(())
        }));
        if let Some(m) = self.spec() {
            scene = scene.child(
                row().absolute().right(18.).bottom(10.).gap(5.).child(ico(LAYERS, 14., MUTED)).child(txt(
                    tr_format!("{0} 个部件", "{0} parts", m.parts.len()),
                    12.,
                    MUTED,
                    500,
                )),
            );
        }
        if self.current.is_empty() {
            scene = scene.child(pos(0., h * 0.4, w, 52.).items_center().justify_center().child(txt(
                tr(
                    "拖入图片、.op 模型，或在下方开始创作",
                    "Drop an image or .op model here, or enter a prompt below",
                ),
                16.,
                INK,
                500,
            )));
        }
        scene
    }
    fn focus_controls(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let label = self
            .entries
            .iter()
            .find(|e| e.file == self.current)
            .map(|e| e.name.as_str())
            .unwrap_or(tr("空项目", "Empty project"));
        let button = |path| subtle(row().size(33.).justify_center()).child(ico(path, 17., INK));
        let dock = glass(row().px(7.).gap(5.).h(49.), 0.87)
            .child(action(button("M15 5l-7 7 7 7"), v, "previous-asset", |s| s.browse(-1)))
            .child(txt(short(label, 20), 13., INK, 550))
            .child(action(button("M9 5l7 7-7 7"), v, "next-asset", |s| s.browse(1)))
            .child(div().w(1.).h(18.).bg(c(LINE)))
            .child(action(
                subtle(row().h(33.).px(10.)).child(txt(
                    format!("{:.0}%", self.camera.zoom * 100.),
                    13.,
                    INK,
                    500,
                )),
                v,
                "reset",
                |s| {
                    s.camera = Camera::default();
                    Ok(())
                },
            ))
            .child(div().w(1.).h(18.).bg(c(LINE)))
            .child(action(
                subtle(row().h(33.).px(10.))
                    .child(ico(RESTORE, 16., INK))
                    .child(txt(tr("退出专注", "Exit focus"), 13., INK, 500))
                    .child(txt("Esc", 11., MUTED, 500)),
                v,
                "exit-focus",
                |s| {
                    s.toggle_focus();
                    Ok(())
                },
            ));
        pos(0., h - 74., w, 49.).items_center().justify_center().child(dock)
    }
}
