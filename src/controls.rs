//! Desktop editor actions. A width budget is a ceiling, never a column to fill.
//! Game input and phone touch targets keep their own sizing.
use super::*;
use jian_kit::Density;

pub(super) const ICON: f32 = Density::Default.control_height_sm();
pub(super) const MAIN: f32 = 30.;
const GAP: f32 = 6.;
const GLYPH: f32 = 14.;
const FONT: f32 = 12.5;
pub(super) const HEADER: f32 = 44.;

#[derive(Clone, Copy)]
pub(super) enum Tone {
    Primary,
    Secondary,
    Quiet,
    Accent,
    Play,
    Danger,
}
use Tone::*;

pub(super) fn shell(tone: Tone) -> Div {
    let (fill, edge, hover) = match tone {
        Primary => (0x6a48d4, 0x9276ee, 0x7858e3),
        Secondary => (0x202333, 0x35394e, 0x2a2e42),
        Accent => (0x25233c, 0x484166, 0x352f55),
        Play => (0x153331, 0x2b5551, 0x234a45),
        Danger => (0x942f4b, 0xb74967, 0xac3c59),
        Quiet => return subtle(base(tone)).rounded(7.),
    };
    base(tone).bg(c(fill)).border_1().border_color(c(edge)).hover(move |s| s.bg(c(hover)))
}

fn padding(tone: Tone) -> f32 {
    match tone {
        Primary | Danger => 11.,
        Quiet => Density::Compact.padding_x(),
        _ => 9.,
    }
}

fn base(tone: Tone) -> Div {
    row()
        .h(if matches!(tone, Primary | Danger) { MAIN } else { ICON })
        .px(padding(tone))
        .gap(GAP)
        .rounded(7.)
        .justify_center()
        .flex_shrink_0()
}

fn label(label: &str, symbol: &'static str, tone: Tone, pt: f32, glyph: f32) -> Div {
    let (ink, tint, weight) = match tone {
        Primary | Danger => (0xffffff, 0xffffff, 600),
        Play => (0x93ecd6, 0x83e9ce, 580),
        Accent => (0xe3dbff, LILAC, 560),
        Quiet => (0xc2c7dc, 0xb3b9d4, 520),
        Secondary => (0xe3e6f6, 0xc3c6e0, 550),
    };
    shell(tone)
        .when(!symbol.is_empty(), |d| d.child(ico(symbol, glyph, tint).stroke(1.75)))
        .child(txt(label, pt, ink, weight).measured())
}

pub(super) fn button(text: &str, symbol: &'static str, tone: Tone) -> Div {
    label(text, symbol, tone, FONT, GLYPH)
}

/// Keep a forgiving vertical hit area around the smaller title-bar surface.
pub(super) fn header(text: &str, symbol: &'static str, tone: Tone) -> Div {
    row().h(Density::Compact.control_height_lg()).justify_center().a11y_label(text).child(
        label(text, symbol, tone, 12., 13.)
            .h(Density::Compact.control_height())
            .px(Density::Compact.padding_x())
            .rounded(6.)
            .gap(4.),
    )
}

/// A translated label takes priority over its decorative icon in a tight row.
pub(super) fn fit(win: &Window, limit: f32, text: &str, symbol: &'static str, tone: Tone) -> Div {
    let width = txt(text, FONT, INK, 600).measured().natural_width(win);
    let room = (limit - 2. * padding(tone) - 4.).max(1.);
    let icon = !symbol.is_empty() && width + GLYPH + GAP <= room;
    let available = if icon { room - GLYPH - GAP } else { room };
    let pt = (FONT * available / width.max(1.)).clamp(10.5, FONT);
    label(text, if icon { symbol } else { "" }, tone, pt, GLYPH).max_w(limit)
}

/// Measure the keycap before fitting the translated label. Appending it after
/// layout can otherwise truncate longer captions even if the row has room.
pub(super) fn shortcut(
    win: &Window,
    limit: f32,
    text: &str,
    icon: &'static str,
    tone: Tone,
    hotkey: &str,
) -> Div {
    let cap = key_label(hotkey).natural_width(win).ceil() + 2. * KEY_PAD + GAP;
    fit(win, limit - cap, text, icon, tone).max_w(limit).child(key(hotkey))
}

pub(super) fn tool(path: &'static str) -> Div {
    subtle(row().size(ICON).justify_center())
        .rounded(6.)
        .flex_shrink_0()
        .child(ico(path, 16., 0xc8cce1).stroke(1.8))
}

const KEY_PAD: f32 = 4.;
fn key_label(text: &str) -> TextElement {
    txt(text, 10.5, 0xe3e6fa, 550).measured()
}

pub(super) fn key(text: &str) -> Div {
    row().h(16.).px(KEY_PAD).rounded(4.).bg(Color::rgba_u8(213, 217, 255, 0.12)).child(key_label(text))
}

pub(super) fn divider() -> Div {
    div().w(1.).h(16.).bg(c(0x34384e)).flex_shrink_0()
}
