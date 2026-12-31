//! Fit the playable viewport first. Use only surplus height for bound artwork.
use super::*;
use crate::art::Media;

const VIEW_TOP: f32 = 46.;
const GAP: f32 = 10.;
const MIN_STRIP: f32 = 68.;
const MAX_STRIP: f32 = 124.;
const TARGET: &str = "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0M17 12a5 5 0 1 1-10 0 5 5 0 0 1 10 0M12 11v2";
const KEYBOARD: &str =
    "M4 5h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2M6 9h1m4 0h1m4 0h1M8 15h8";

pub(super) fn guide(p: &Panel, w: f32, h: f32) -> Div {
    let row_width = w - 34.;
    let hint = |path, label: &str| {
        row().w(row_width).gap(9.).child(ico(path, 15., MUTED)).child(lines(
            label,
            row_width - 26.,
            12.5,
            if h >= 96. { 2 } else { 1 },
            SOFT,
        ))
    };
    let spec = &p.draft.program;
    glass(v_flex().w(w).h(h).px(16.).gap(10.).justify_center(), 0.92)
        .child(hint(TARGET, &spec.goal))
        .child(hint(KEYBOARD, &spec.controls))
}

impl Nova {
    pub(super) fn trial_stage(&self, v: &Entity<Self>, p: &Panel, w: f32, h: f32) -> (Div, f32) {
        let room = h - VIEW_TOP;
        let mut stage = div().size_full();
        let Some((m, (_, art))) = p.preview.as_ref().zip(p.visible_game()) else {
            return (
                stage.child(
                    pos(0., VIEW_TOP, w, room).flex_row().items_center().justify_center().child(lines(
                        crate::trial::changed(),
                        w - 68.,
                        15.,
                        3,
                        0xffb4b0,
                    )),
                ),
                0.,
            );
        };
        let zoom = ((w - 2.) / m.size.0).min((room - 2.) / m.size.1);
        let (a, b) = (m.size.0 * zoom, m.size.1 * zoom);
        let spare = room - b - 2.;
        let media =
            art.iter().filter_map(|(k, f)| self.cache.get(f).map(|o| (k.clone(), o.clone()))).collect();
        let capacity = (spare - GAP).min(MAX_STRIP).floor();
        let mut strip_h = 0.;
        if capacity >= MIN_STRIP
            && let Some(strip) = self.bound_art_strip(v, p, w, capacity, h - RAIL_BODY - 16.)
        {
            strip_h = capacity;
            stage = stage.child(strip.absolute().left(0.).bottom(0.));
        }
        let screen_h = if strip_h > 0. { room - strip_h - GAP } else { room };
        let frame = pos(0., VIEW_TOP, w, screen_h)
            .id("trial-viewport")
            .rounded(12.)
            .overflow_hidden()
            .bg(Color::rgba_u8(6, 8, 17, 0.74))
            .border_1()
            .border_color(c(SUBTLE))
            .child(program_ui::game_frame(m, media, Rect::xywh((w - a) / 2., (screen_h - b) / 2., a, b)));
        (stage.child(frame), strip_h)
    }

    fn bound_art_strip(&self, v: &Entity<Self>, p: &Panel, w: f32, h: f32, body_h: f32) -> Option<Div> {
        let base = p.base.as_ref()?;
        let (_, bindings) = p.visible_game()?;
        let slots = base
            .plan
            .tasks
            .iter()
            .enumerate()
            .filter_map(|(i, task)| {
                let role = crate::project::role(task);
                let file = bindings.get(role)?;
                Some((i, task, file, self.cache.get(file)?))
            })
            .collect::<Vec<_>>();
        if slots.is_empty() {
            return None;
        }
        let gap = if slots.len() > 6 { 6. } else { 10. };
        let cell = ((w + gap) / slots.len() as f32 - gap).floor();
        let thumb_h = (h - 24.).min(98.);
        let mut strip = row().id("trial-art-strip").w(w).h(h).gap(gap).justify_between();
        for (i, task, file, media) in slots {
            let selected = !p.original && p.section == 1 && p.role == i;
            let photo = matches!(media, Media::Photo(..));
            let background = crate::project::role(task) == "background";
            let wide = cell >= 231.;
            let art = Art {
                media: Some(media.clone()),
                camera: Camera { zoom: if photo { 0.92 } else { 1.06 }, ..Camera::default() },
                main: photo && !background,
            };
            let width = if wide { (cell * 0.44).min(176.) } else { cell };
            let thumb = div()
                .w(width)
                .h(thumb_h)
                .flex_shrink_0()
                .rounded(8.)
                .overflow_hidden()
                .bg(c(0x1b2032))
                .border_1()
                .border_color(c(if selected { LILAC } else { 0x303449 }))
                .child(art);
            let label = row()
                .w(if wide { cell - width - 12. } else { cell })
                .gap(5.)
                .overflow_hidden()
                .when(cell >= 90., |d| {
                    d.child(ico(
                        if photo { PHOTO } else { CUBE },
                        13.,
                        if selected { LILAC } else { MUTED },
                    ))
                })
                .child(txt(&task.name, 12., if selected { 0xe2d8ff } else { SOFT }, 540));
            let item = if wide {
                row().w(cell).h(h).gap(10.).child(thumb).child(
                    v_flex()
                        .w(cell - width - 12.)
                        .gap(5.)
                        .overflow_hidden()
                        .child(label)
                        .child(txt(file, 11., MUTED, 460)),
                )
            } else {
                v_flex().w(cell).gap(6.).child(thumb).child(label)
            }
            .a11y_label(format!("{} · {}", task.name, file));
            // In the read-only original, these are previews, not draft edit targets.
            let item = if p.original || self.busy.is_some() || p.confirming {
                item
            } else {
                action(
                    item.rounded(8.).hover(|s| s.bg(Color::rgba_u8(143, 124, 229, 0.12))),
                    v,
                    ("trial-bound", i),
                    move |s| s.select_slot(i, body_h),
                )
            };
            strip = strip.child(item);
        }
        Some(strip)
    }

    pub(super) fn draft_footer(&self, v: &Entity<Self>, p: &Panel, w: f32, win: &Window) -> (Div, f32) {
        let content = if let Some((_, started)) = &self.busy {
            if p.exporting {
                tr("正在导出草稿…", "Exporting draft…").to_owned()
            } else {
                tr_format!("正在修改草稿 · {0} 秒", "Revising draft · {0} s", started.elapsed().as_secs())
            }
        } else if self.alert && !self.status.is_empty() {
            self.status.clone()
        } else if p.confirming {
            tr(
                "放弃后将无法恢复这份草稿，原版不变。",
                "Discarding removes this draft. The original stays intact.",
            )
            .into()
        } else {
            change_summary(p)
        };
        let tag = if p.modified() { tr("草稿已保存", "Draft saved") } else { tr("草稿", "Draft") };
        let ink = if self.alert && !self.status.is_empty() || p.confirming { 0xffaa9b } else { SOFT };

        let export = tr("导出草稿 · Web", "Export draft · Web");
        let can_export = !p.confirming && !p.original && p.modified();
        let name = measured_text(tag, 12.5, ACCENT, 570);
        let tag_w = name.natural_width(win).ceil() + 20.;
        let export_w = if can_export {
            (measured_text(export, 12.5, SOFT, 520).natural_width(win).ceil() + 40.).min(220.)
        } else {
            0.
        };
        let width = w - tag_w - export_w - 62.;
        let count = design_ui::wrap(&content, width / (12.5 * 1.02)).len().clamp(1, 3);
        let h = if count == 1 { 40. } else { 16. + count as f32 * 19. };
        let d = row()
            .w(w)
            .h(h)
            .px(11.)
            .gap(10.)
            .id("trial-summary")
            .rounded(9.)
            .bg(Color::rgba_u8(21, 25, 42, 0.9))
            .border_1()
            .border_color(c(0x2b3047))
            .child(
                row()
                    .w(tag_w)
                    .gap(6.)
                    .child(ico(if p.modified() { SAVE } else { LAYERS }, 14., ACCENT))
                    .child(name),
            )
            .child(controls::divider())
            .child(lines(&content, width, 12.5, count, ink))
            .when(can_export, |d| {
                d.child(link(
                    controls::fit(win, export_w, export, EXPORT, Tone::Quiet),
                    self.busy.is_none() && p.base.is_some(),
                    v,
                    "draft-export",
                    Nova::trial_export,
                ))
            });
        (d, h)
    }
}
