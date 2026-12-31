//! A local frame inspector. Only the selected frame and a small, fixed filmstrip
//! are painted. The immutable clip remains attached to its original feedback.
use super::*;
use crate::feedback::{Frame, Viewer};

const PIN: &str = "M12 22s7-7.2 7-13a7 7 0 0 0-14 0c0 5.8 7 13 7 13ZM15 9a3 3 0 1 1-6 0 3 3 0 1 1 6 0";
const PREV: &str = "M5 5v14M18 5 8 12l10 7Z";
const NEXT_FRAME: &str = "M19 5v14M6 5l10 7-10 7Z";
const STOP: &str = "M8 5v14M16 5v14";
const CORAL: u32 = 0xff557b;

fn photo(frame: &Frame, portrait: bool, fit: bool) -> Art {
    Art {
        media: Some(crate::art::Media::Photo(
            frame.bytes.clone(),
            frame.key,
            if portrait { 9. / 16. } else { 16. / 9. },
        )),
        camera: Camera::default(),
        main: fit,
    }
}
fn control(
    v: &Entity<Nova>,
    id: &'static str,
    label: &str,
    icon: &'static str,
    active: bool,
    change: impl Fn(&mut Viewer) + 'static,
) -> Div {
    let body = if id == "clip-toggle" {
        row()
            .size(30.)
            .justify_center()
            .rounded_full()
            .bg(c(0x302956))
            .hover(|s| s.bg(c(0x443776)))
            .child(ico(icon, 16., 0xe6ddff))
    } else {
        controls::tool(icon)
    }
    .a11y_label(label);
    if !active {
        return body.opacity(0.36);
    }
    action(body, v, id, move |n| {
        if let Some(player) = n.phone_player_mut() {
            change(player)
        }
        Ok(())
    })
}
fn track(v: &Entity<Nova>, p: &Viewer, w: f32) -> Div {
    let f = &p.clip.frames[p.index];
    let mut strip = div()
        .id("clip-track")
        .w(w)
        .h(55.)
        .rounded(10.)
        .overflow_hidden()
        .bg(c(0x0c0e1b))
        .cursor_pointer()
        .block_mouse()
        .a11y_role(jian_ui::accesskit::Role::Slider)
        .a11y_label(tr("回放", "Replay"))
        .a11y_value(format!("{} ms", f.ms));
    let count = ((w / 82.).round().clamp(5., 12.) as usize).min(p.clip.frames.len());
    let cell = w / count as f32;
    let duration = p.clip.duration();
    for i in 0..count {
        let ms = duration * i as u32 / (count - 1) as u32;
        let frame = &p.clip.frames[p.clip.index(ms)];
        strip = strip.child(pos(i as f32 * cell, 3., cell - 2., 49.).child(photo(
            frame,
            p.clip.portrait,
            false,
        )));
    }
    let x = (w - 4.) * f.ms as f32 / duration as f32;
    strip = strip.child(pos(x + 4., 0., (w - x - 4.).max(0.), 55.).bg(Color::rgba_u8(5, 7, 24, 0.45)));
    if let Some(mark) = p.clip.mark {
        let at = p.clip.frames[mark.frame].ms;
        let mx = (w - 9.) * at as f32 / duration as f32;
        strip = strip
            .child(pos(mx, 3., 9., 9.).bg(c(CORAL)).border_1().border_color(c(0xffffff)).rounded_full());
    }
    let down = v.clone();
    let up = v.clone();
    strip
        .child(pos(x, 0., 4., 55.).rounded(2.).bg(c(MINT)))
        .on_mouse_down(move |ev, win, cx| {
            if let Some(b) = win.element_bounds(&"clip-track".into()) {
                down.update(cx, |n, c| {
                    if let Some(p) = n.phone_player_mut() {
                        p.track = Some((b.origin.x, b.size.x));
                        p.scrub(ev.position.x);
                    }
                    c.notify();
                });
            }
            true
        })
        .on_mouse_up(move |_, _, cx| {
            up.update(cx, |n, _| {
                if let Some(p) = n.phone_player_mut() {
                    p.track = None;
                }
            });
            true
        })
}
fn transport(v: &Entity<Nova>, p: &Viewer, w: f32) -> Div {
    let i = p.index;
    let t = p.clip.frames[i].ms;
    let label = if p.playing() { tr("暂停", "Pause") } else { tr("播放", "Play") };
    let controls = row()
        .gap(5.)
        .child(control(v, "clip-prev", tr("上一帧", "Previous frame"), PREV, i > 0, |p| {
            p.select(p.index.saturating_sub(1))
        }))
        .child(control(
            v,
            "clip-toggle",
            label,
            if p.playing() { STOP } else { PLAY },
            true,
            Viewer::toggle,
        ))
        .child(control(
            v,
            "clip-next",
            tr("下一帧", "Next frame"),
            NEXT_FRAME,
            i + 1 < p.clip.frames.len(),
            |p| p.select(p.index + 1),
        ))
        .child(controls::divider())
        .child(action(
            subtle(row().w(46.).h(controls::ICON).justify_center()).child(
                txt(if p.slow { "0.5×" } else { "1×" }, 12.5, if p.slow { LILAC } else { SOFT }, 580)
                    .measured(),
            ),
            v,
            "clip-speed",
            |n| {
                if let Some(p) = n.phone_player_mut() {
                    p.speed();
                }
                Ok(())
            },
        ));
    row().w(w).justify_between().child(controls).child(
        txt(
            format!("{:.2}  /  {:.2} s", t as f32 / 1000., p.clip.duration() as f32 / 1000.),
            13.,
            SOFT,
            540,
        )
        .measured(),
    )
}
pub(super) fn screen(
    v: &Entity<Nova>,
    s: &Sheet,
    r: &Running,
    p: &Viewer,
    w: f32,
    h: f32,
    win: &Window,
) -> Div {
    let gap = 18.;
    let width = (w - 48.).min(1540.);
    let x = (w - width) * 0.5;
    let y = controls::HEADER + 18.;
    let height = h - y - 20.;
    let rail = (width * 0.30).clamp(322., 418.);
    let stage = width - gap - rail;
    let clip = &p.clip;
    let still = clip.frames.len() == 1;
    let title = if still { tr("查看截图", "Screenshot") } else { tr("回放", "Replay") };
    let body = pos(x, y, width, height);
    let mut canvas = glass(pos(0., 0., stage, height), 0.97);
    let room = stage - 40.;
    let sh = height - if still { 74. } else { 179. };
    let ratio = if clip.portrait { 9. / 16. } else { 16. / 9. };
    let pw = room.min(sh * ratio);
    let ph = pw / ratio;
    let sx = (stage - pw) / 2.;
    let sy = 54. + (sh - ph) / 2.;
    let frame = &clip.frames[p.index];
    let status = if still {
        format!("{} × {}", frame.size.0, frame.size.1)
    } else {
        format!("{} / {}", p.index + 1, clip.frames.len())
    };
    let top = row()
        .w(room)
        .justify_between()
        .child(row().child(ico(if still { PHOTO } else { PLAY }, 16., MINT)).child(text_fit(
            win,
            title,
            room - 130.,
            15.,
            INK,
            620,
        )))
        .child(txt(status, 13., MUTED, 530).measured());
    canvas = canvas
        .child(pos(20., 11., room, 32.).flex_row().items_center().child(top))
        .child(pos(20., 54., room, sh).rounded(12.).bg(c(0x080b16)))
        .child(pos(sx, sy, pw, ph).rounded(9.).overflow_hidden().child(photo(frame, clip.portrait, true)));
    if let Some(mark) = clip.mark.filter(|m| m.frame == p.index) {
        let x = sx + pw * mark.x as f32 / 1000.;
        let y = sy + ph * mark.y as f32 / 1000.;
        canvas = canvas
            .child(
                pos(x - 17., y - 17., 34., 34.)
                    .bg(Color::rgba_u8(255, 68, 108, 0.25))
                    .rounded_full()
                    .border_width(3.)
                    .border_color(c(CORAL)),
            )
            .child(
                pos(x - 13., y - 13., 26., 26.).rounded_full().border_width(2.).border_color(c(0xffffff)),
            )
            .child(pos(x - 4., y - 4., 8., 8.).rounded_full().bg(c(0xffffff)));
    }
    if !still {
        canvas = canvas
            .child(pos(20., height - 111., room, 55.).child(track(v, p, room)))
            .child(pos(20., height - 44., room, 30.).child(transport(v, p, room)));
    }
    let rw = rail - 42.;
    let mut feedback = v_flex().w(rw).gap(14.).child(lines(&r.notes[r.selected].text, rw, 15., 11, INK));
    if let Some(mark) = clip.mark {
        let at = clip.frames[mark.frame].ms;
        let label = tr("标记位置", "Marked position");
        let location = format!("{:.1}%  ×  {:.1}%", mark.x as f32 / 10., mark.y as f32 / 10.);
        let marker = row()
            .h(30.)
            .px(8.)
            .gap(5.)
            .rounded(7.)
            .bg(c(0x302033))
            .hover(|h| h.bg(c(0x43273f)))
            .child(ico(PIN, 14., 0xff88aa))
            .child(text_fit(win, label, rw - if still { 152. } else { 202. }, 12., 0xffb0c4, 560))
            .when(!still, |d| {
                d.child(txt(format!("{:.2} s", at as f32 / 1000.), 12., 0xffccda, 580).measured())
            });
        feedback = feedback.child(
            row()
                .gap(10.)
                .child(action(marker, v, "clip-mark", move |n| {
                    if let Some(p) = n.phone_player_mut() {
                        p.select(mark.frame)
                    }
                    Ok(())
                }))
                .child(txt(location, 12., MUTED, 500).measured()),
        );
    }
    let details = glass(pos(stage + gap, 0., rail, height), 0.97)
        .child(
            pos(21., 11., rw, 32.)
                .flex_row()
                .items_center()
                .justify_between()
                .child(row().child(ico(MESSAGE, 16., LILAC)).child(text_fit(
                    win,
                    tr("试玩反馈", "Feedback"),
                    rw - 94.,
                    15.,
                    INK,
                    620,
                )))
                .child(txt(format!("{} / {}", r.selected + 1, r.notes.len()), 13., MUTED, 520).measured()),
        )
        .child(pos(21., 54., rw, 1.).bg(c(0x2a2e40)))
        .child(pos(21., 74., rw, height - 248.).child(feedback));
    let message = if s.error.is_empty() {
        tr(
            "只带入文字和标记位置。画面不会发给 AI。",
            "Only text and marked coordinates go into the draft. Images stay local.",
        )
    } else {
        &s.error
    };
    let cta = controls::fit(win, rw, tr("结束并带入试改", "End and edit draft"), SPARK, Tone::Primary);
    let footer = v_flex()
        .w(rw)
        .items_end()
        .gap(16.)
        .child(line(rw))
        .child(lines(message, rw, 13., 4, if s.error.is_empty() { MUTED } else { 0xff93ac }))
        .child(action(cta, v, "clip-use", Nova::phone_feedback));
    body.child(canvas).child(details.child(footer.absolute().bottom(20.).left(21.)))
}
