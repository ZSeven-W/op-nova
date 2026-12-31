//! A dedicated playtest view. The thumbnail and F5 use the same game renderer.
use super::*;
use crate::phone::{Running, Sheet};
#[path = "phone_review.rs"]
mod review;

const PHONE: &str =
    "M8 2.5h8a2 2 0 0 1 2 2v15a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2v-15a2 2 0 0 1 2-2ZM10.5 18.5h3";
const MESSAGE: &str =
    "M8 18H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-6l-5 4zM8 9h8m-8 4h5";
const LEFT: &str = "M15 5l-7 7 7 7";
const RIGHT: &str = "M9 5l7 7-7 7";
const COPY: &str =
    "M10 8h9a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2v-9a2 2 0 0 1 2-2ZM15 4V3H5a2 2 0 0 0-2 2v10h1";
const MINT: u32 = 0x83e9ce;
const SOFT: u32 = 0xbfc7df;
fn text_fit(win: &Window, s: &str, width: f32, size: f32, color: u32, weight: u16) -> TextElement {
    let text = txt(s, size, color, weight).measured();
    let w = text.natural_width(win);
    if w <= width {
        return text;
    }
    txt(s, (size * width / w).max(10.5), color, weight).measured()
}
fn lines(s: &str, w: f32, pt: f32, max: usize, color: u32) -> Div {
    let mut d = v_flex().w(w).gap(3.).overflow_hidden();
    for r in design_ui::wrap(s, w / (pt * 1.025)).into_iter().take(max) {
        d = d.child(div().w(w).h(pt + 4.).child(txt(&s[r], pt, color, 490).measured()));
    }
    d
}
fn button(win: &Window, w: f32, label: &str, symbol: &'static str, primary: bool) -> Div {
    chip(w, 42., if primary { PRIMARY } else { FIELD })
        .gap(8.)
        .child(ico(symbol, 16., if primary { INK } else { LILAC }))
        .child(text_fit(win, label, w - 46., 14., INK, 620))
}
pub(super) fn entry(v: &Entity<Nova>, compact: bool, trial: bool) -> Div {
    let label = tr("手机试玩", "Phone test");
    let body = if compact {
        subtle(row().w(36.).h(34.).justify_center()).child(ico(PHONE, 19., LILAC))
    } else {
        let h = if trial { 40. } else { 34. };
        let wide = label.chars().count() > 14;
        row()
            .h(h)
            .px(11.)
            .rounded(9.)
            .gap(6.)
            .bg(c(0x28253f))
            .border_1()
            .border_color(c(0x544877))
            .child(ico(PHONE, 17., LILAC))
            .child(txt(label, if wide { 11.5 } else { 13. }, 0xe4dcff, 590).measured())
    };
    action(body.a11y_label(label), v, "phone-test", Nova::phone_open)
}

impl Nova {
    pub(super) fn phone_screen(&self, v: &Entity<Self>, s: &Sheet, w: f32, h: f32, win: &Window) -> Div {
        let cover = s.art.get("background").and_then(|f| self.cache.get(f));
        let overlay = pos(0., 0., w, h).bg(Color::rgba_u8(7, 9, 21, 0.75));
        let live =
            s.running.as_ref().is_some_and(|session| session.seconds > 0 && session.viewer.is_none());
        let mut root =
            div().size_full().bg(c(0x0b0e19)).child(design_ui::backdrop(w, h, cover)).child(overlay);
        let heading = row()
            .gap(13.)
            .child(div().w(self.title_inset))
            .child(ico(PHONE, 19., LILAC))
            .child(txt(tr("手机试玩", "Phone test"), 16., 0xd2c2ff, 620).measured())
            .child(div().w(1.).h(18.).bg(c(LINE)))
            .child(text_fit(win, &short(&s.source.title, 22), 338., 16., INK, 630))
            .child(
                row()
                    .h(25.)
                    .px(10.)
                    .rounded(7.)
                    .bg(c(0x243940))
                    .child(txt(s.source.label(), 12., MINT, 590).measured()),
            );
        let close = if live { tr("结束试玩", "End test") } else { tr("返回", "Back") };
        let mut actions = row().gap(12.);
        if let Some(r) = s.running.as_ref().filter(|r| !r.notes.is_empty()) {
            let saved = r.saved.as_ref().is_some_and(|(n, path)| *n == r.notes.len() && path.is_file());
            let label =
                if saved { tr("打开记录", "Open report") } else { tr("保存记录", "Save report") };
            let save = chip(152., 36., FIELD)
                .child(ico(if saved { OPEN } else { EXPORT }, 15., LILAC))
                .child(text_fit(win, label, 114., 13., INK, 580));
            actions = actions.child(action(save, v, "phone-save", Self::phone_save));
        }
        let nav = pos(0., 0., w, 64.)
            .px(22.)
            .flex_row()
            .items_center()
            .justify_between()
            .bg(Color::rgba_u8(13, 15, 28, 0.92))
            .child(heading)
            .child(
                actions.child(action(
                    subtle(row().h(38.).gap(9.).px(11.))
                        .child(ico(if live { CLOSE } else { LEFT }, 16., INK))
                        .child(txt(close, 13., INK, 600).measured())
                        .child(
                            row()
                                .bg(c(0x2e3148))
                                .h(21.)
                                .px(6.)
                                .rounded(5.)
                                .child(txt("Esc", 11., SOFT, 560).measured()),
                        ),
                    v,
                    "phone-close",
                    Self::phone_close,
                )),
            );
        root = root.child(nav);
        if let Some(r) = &s.running
            && let Some(player) = &r.viewer
        {
            return root.child(review::screen(v, s, r, player, w, h, win));
        }
        let width = (w * 0.76).clamp(856., 990.);
        let height = (h * 0.62).clamp(452., 510.);
        let left = (width * 0.46).round();
        let y = (h + 48. - height) * 0.5;
        let card = glass(pos((w - width) * 0.5, y, width, height), 0.99)
            .rounded(23.)
            .child(pos(left, 29., 1., height - 58.).bg(c(0x33364b)));
        let local = s.networks[s.index].ip.is_loopback();
        let visual = if let Some(r) = s.running.as_ref().filter(|r| r.seconds > 0 && !local) {
            qr_panel(r, left, height, win)
        } else {
            self.phone_game(s, left, height, win)
        };
        let rw = width - left - 68.;
        let details = if let Some(r) = &s.running {
            live_panel(v, s, r, rw, height - 68., win)
        } else {
            setup_panel(v, s, rw, height - 68., win)
        };
        root = root.child(card.child(visual).child(pos(left + 34., 34., rw, height - 68.).child(details)));
        if !s.error.is_empty() {
            root = root.child(
                pos((w - width) * 0.5, y + height + 15., width, 70.)
                    .child(lines(&s.error, width, 14., 3, 0xffb49c)),
            );
        }
        root
    }
    fn phone_game(&self, s: &Sheet, w: f32, h: f32, win: &Window) -> Div {
        let m = &s.preview;
        let media =
            s.art.iter().filter_map(|(k, f)| self.cache.get(f).map(|a| (k.clone(), a.clone()))).collect();
        let scale = ((w - 62.) / m.size.0).min((h - 156.) / m.size.1);
        let (pw, ph) = ((m.size.0 * scale).round(), (m.size.1 * scale).round());
        let (x, y) = ((w - pw) / 2., (h - ph) / 2. - 17.);
        let screen = pos(x - 7., y - 7., pw + 14., ph + 14.)
            .rounded(19.)
            .bg(c(0x040714))
            .border_1()
            .border_color(c(0x5c647f))
            .child(pos(6., 6., pw, ph).overflow_hidden().rounded(13.).child(program_ui::game_frame(
                m,
                media,
                Rect::xywh(0., 0., pw, ph),
            )));
        let format = if m.size.0 > m.size.1 { "16 : 9" } else { "9 : 16" };
        let dim = if m.commands.iter().any(|op| op[0] == "camera") { "3D" } else { "2D" };
        pos(0., 0., w, h).child(screen).child(
            pos(24., y + ph + 23., w - 48., 30.)
                .flex_row()
                .items_center()
                .justify_center()
                .gap(10.)
                .child(ico(if dim == "3D" { CUBE } else { PHOTO }, 15., LILAC))
                .child(text_fit(win, &format!("{dim}   ·   {format}"), w - 92., 13., SOFT, 560)),
        )
    }
}
fn qr_panel(r: &Running, w: f32, h: f32, win: &Window) -> Div {
    let size = r.matrix.side;
    let x = ((w - size) / 2.).round();
    let y = ((h - size) / 2. - 12.).round();
    let qr = Art {
        media: Some(crate::art::Media::Photo(r.matrix.pixels.clone(), r.matrix.key, 1.)),
        camera: Camera::default(),
        main: true,
    };
    pos(0., 0., w, h)
        .child(pos(x - 6., y - 6., size + 12., size + 12.).rounded(16.).bg(c(0xffffff)))
        .child(pos(x, y, size, size).child(qr))
        .child(pos(18., y + size + 24., w - 36., 32.).flex_row().justify_center().items_center().child(
            text_fit(win, tr("用手机相机扫码", "Scan with your phone camera"), w - 40., 15., INK, 620),
        ))
}
fn setup_panel(v: &Entity<Nova>, s: &Sheet, w: f32, h: f32, win: &Window) -> Div {
    let local = s.networks[s.index].ip.is_loopback();
    let idle = s.pending.is_none();
    let title =
        if local { tr("本机预览", "Local preview") } else { tr("扫码试玩", "Scan to play") };
    let how = if local {
        tr(
            "仅此电脑可打开。要在手机上玩，请连接同一 Wi-Fi 后切换网络。",
            "Only this computer can connect. Join the same Wi-Fi as your phone and select its network.",
        )
    } else {
        tr(
            "手机与电脑连同一 Wi-Fi，开启后扫码即玩。",
            "Join the same Wi-Fi on both devices. Start a session and scan to play this version.",
        )
    };
    let mut page = div()
        .w(w)
        .h(h)
        .child(pos(0., 4., w, 35.).child(text_fit(win, title, w, 25., INK, 700)))
        .child(pos(0., 56., w, 82.).child(lines(how, w, 15., 4, SOFT)));
    let selected = if local { tr("仅本机", "This computer") } else { tr("局域网", "Local network") };
    let options = s.networks.len();
    let mut chooser = row().gap(5.);
    if options > 1 && idle {
        for (amount, symbol, id) in [(options - 1, LEFT, "address-prev"), (1, RIGHT, "address-next")] {
            chooser = chooser.child(action(ico_btn(symbol), v, id, move |n| {
                if let Some(sheet) = n.phone.as_mut() {
                    sheet.index = (sheet.index + amount) % sheet.networks.len();
                    sheet.error.clear();
                }
                Ok(())
            }));
        }
    }
    if idle {
        chooser = chooser.child(action(ico_btn(ROTATE), v, "address-refresh", |n| {
            if let Some(sheet) = n.phone.as_mut() {
                let current = sheet.networks[sheet.index].ip;
                let offline = sheet.networks.len() == 1;
                sheet.networks = crate::phone_http::networks();
                sheet.index = if offline {
                    0
                } else {
                    sheet.networks.iter().position(|n| n.ip == current).unwrap_or(sheet.networks.len() - 1)
                };
                sheet.error.clear();
            }
            Ok(())
        }));
    }
    let network = pos(0., h * 0.37, w, 70.)
        .rounded(13.)
        .bg(c(0x1b1f31))
        .border_1()
        .border_color(c(0x363b57))
        .flex_row()
        .px(13.)
        .items_center()
        .justify_between()
        .child(
            row().gap(12.).child(ico(GLOBE, 18., LILAC)).child(
                v_flex()
                    .gap(4.)
                    .child(text_fit(win, selected, w - 185., 12., MUTED, 530))
                    .child(txt(s.networks[s.index].ip.to_string(), 15., INK, 590).measured()),
            ),
        )
        .child(chooser);
    page = page.child(network);
    let help = if local {
        tr(
            "试玩持续 15 分钟。离开本页会关闭链接并清空反馈。",
            "The session lasts 15 minutes. Leaving this page stops the link and clears feedback.",
        )
    } else {
        tr(
            "请使用可信网络。同一网络内拿到链接的人可下载游戏。15 分钟后或离开本页时停止。",
            "Use a trusted network. Anyone on it with the link can download this game. Access ends after 15 minutes or when you leave.",
        )
    };
    let start =
        if idle { tr("开启试玩", "Start playtest") } else { tr("正在准备…", "Preparing…") };
    let cta = button(win, w, start, PLAY, true);
    page.child(pos(0., h * 0.37 + 88., w, h * 0.63 - 134.).child(lines(help, w, 13., 5, MUTED))).child(
        pos(0., h - 44., w, 44.).child(if idle {
            action(cta, v, "phone-start", Nova::phone_start)
        } else {
            cta.opacity(0.55)
        }),
    )
}
fn live_panel(v: &Entity<Nova>, s: &Sheet, r: &Running, w: f32, h: f32, win: &Window) -> Div {
    let active = r.seconds > 0;
    let state = if !active {
        tr("试玩已结束", "Playtest ended")
    } else if r.opened {
        tr("游戏已打开", "Game opened")
    } else {
        tr("等待打开", "Waiting for player")
    };
    let tone = if !active {
        MUTED
    } else if r.opened {
        MINT
    } else {
        LILAC
    };
    let mut page = div().w(w).h(h).child(
        pos(0., 0., w, 32.)
            .flex_row()
            .items_center()
            .justify_between()
            .child(row().gap(9.).child(div().size(8.).rounded_full().bg(c(tone))).child(text_fit(
                win,
                state,
                w - 118.,
                17.,
                tone,
                640,
            )))
            .child(txt(format!("{:02}:{:02}", r.seconds / 60, r.seconds % 60), 18., INK, 620).measured()),
    );
    if active {
        let url = r.server.url.clone();
        let copy = if s.copied {
            tr("已复制到剪贴板", "Copied to clipboard")
        } else {
            tr("复制链接", "Copy link")
        };
        let link = button(win, w * 0.49, copy, COPY, false);
        let browse = button(win, w * 0.48, tr("在浏览器打开", "Open in browser"), OPEN, false);
        page = page.child(
            pos(0., 48., w, 45.)
                .flex_row()
                .justify_between()
                .child(action(link, v, "phone-link", move |n| {
                    if let Some(sheet) = n.phone.as_mut() {
                        match tools::copy(&url) {
                            Ok(()) => {
                                sheet.copied = true;
                                sheet.copied_notes = 0;
                                sheet.error.clear();
                            }
                            Err(e) => sheet.error = e.to_string(),
                        }
                    }
                    Ok(())
                }))
                .child(action(browse, v, "phone-browser", |n| {
                    if let Some(sheet) = n.phone.as_mut()
                        && let Some(r) = &sheet.running
                        && let Err(e) = crate::platform::open(&r.server.url)
                    {
                        sheet.error = e.to_string()
                    }
                    Ok(())
                })),
        );
    }
    let mut items = row().gap(8.);
    let clip = r.notes.get(r.selected).and_then(|n| n.clip.as_ref());
    if let Some(c) = clip {
        let (label, icon) = if c.frames.len() > 1 {
            (tr("回放", "Replay"), PLAY)
        } else {
            (tr("查看截图", "Screenshot"), PHOTO)
        };
        items = items.child(action(
            chip(122., 34., ACTIVE)
                .child(ico(icon, 15., LILAC))
                .child(text_fit(win, label, 86., 13., INK, 590)),
            v,
            "phone-view",
            Nova::phone_view,
        ));
    }
    if r.notes.len() > 1 {
        let count = r.notes.len();
        let flip = |step, id, symbol| {
            action(ico_btn(symbol), v, id, move |n| {
                if let Some(r) = n.phone.as_mut().and_then(|p| p.running.as_mut()) {
                    r.selected = (r.selected + step) % count;
                }
                Ok(())
            })
        };
        items = items
            .child(flip(count - 1, "note-prev", LEFT))
            .child(txt(format!("{}/{}", r.selected + 1, count), 12., SOFT, 500).measured())
            .child(flip(1, "note-next", RIGHT));
    }
    let y = if active { 111. } else { 57. };
    page = page.child(pos(0., y, w, 1.).bg(c(0x34384d))).child(
        pos(0., y + 14., w, 36.)
            .flex_row()
            .items_center()
            .justify_between()
            .child(row().gap(9.).child(ico(MESSAGE, 16., LILAC)).child(text_fit(
                win,
                tr("试玩反馈", "Feedback"),
                w - if clip.is_some() && r.notes.len() > 1 { 278. } else { 155. },
                15.,
                INK,
                620,
            )))
            .child(items),
    );
    if let Some(note) = s.current_note() {
        let area = h - y - 123.;
        let mut size = 15.;
        while size > 11.
            && (design_ui::wrap(note, (w - 4.) / (size * 1.025)).len() as f32) * (size + 7.) > area
        {
            size -= 0.5;
        }
        let cta = button(win, w * 0.57, tr("结束并带入试改", "End and edit draft"), SPARK, true);
        let label = if s.copied_notes == r.notes.len() {
            tr("已复制到剪贴板", "Copied to clipboard")
        } else {
            tr("复制全部", "Copy all")
        };
        let save = button(win, w * 0.4, label, COPY, false);
        page.child(pos(1., y + 62., w - 3., area).overflow_hidden().child(lines(
            note,
            w - 4.,
            size,
            12,
            SOFT,
        )))
        .child(
            pos(0., h - 44., w, 44.)
                .flex_row()
                .justify_between()
                .child(action(save, v, "copy-notes", |n| {
                    if let Some(sheet) = n.phone.as_mut()
                        && let Some(r) = &sheet.running
                    {
                        match tools::copy(
                            &r.notes.iter().map(|n| n.request()).collect::<Vec<_>>().join("\n"),
                        ) {
                            Ok(()) => {
                                sheet.copied_notes = r.notes.len();
                                sheet.copied = false;
                                sheet.error.clear();
                            }
                            Err(e) => sheet.error = e.to_string(),
                        }
                    }
                    Ok(())
                }))
                .child(action(cta, v, "phone-use-note", Nova::phone_feedback)),
        )
    } else {
        page.child(pos(0.,y+63.,w,125.).child(lines(tr(
            "试玩时，点对话图标写下建议。反馈只在这里显示，不会自动发给 AI。",
            "Tap the speech bubble in the game to leave feedback. Notes stay here until you choose to use one."
        ),w,14.,5,MUTED)))
    }
}
