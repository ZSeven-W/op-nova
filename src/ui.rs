use crate::i18n::tr;
use crate::{
    art::{Art, Camera, c},
    studio::{Menu, Nova},
    tools::{self, models, providers},
};
use anyhow::Result;
use jian_ui::prelude::*;
use serde_json::json;
use std::process::Command;
#[path = "combat_ui.rs"]
mod combat_ui;
#[path = "composer.rs"]
mod composer;
#[path = "controls.rs"]
mod controls;
use controls::{Tone, tool as ico_btn};
#[path = "design_ui.rs"]
mod design_ui;
#[path = "dispatch_ui.rs"]
mod dispatch_ui;
#[path = "menus.rs"]
mod menus;
#[path = "phone_ui.rs"]
mod phone_ui;
#[path = "play_ui.rs"]
mod play_ui;
#[path = "publish_ui.rs"]
mod publish_ui;
#[path = "toolbar.rs"]
mod toolbar;
#[path = "trial_ui.rs"]
mod trial_ui;
#[path = "tuning_ui.rs"]
mod tuning_ui;
use dispatch_ui::{ROUTE, settings_button};
#[path = "preview.rs"]
mod preview;
#[path = "program_ui.rs"]
pub(crate) mod program_ui;
#[path = "stage.rs"]
mod stage;
#[path = "survival_ui.rs"]
mod survival_ui;
const SWORD: &str = "M3 3l5 1 11 11-4 4L4 8zM14 20l6-6M17 17l4 4M14 7l4-4h3v3l-4 4M8 14l-5 5M4 14l6 6";
const GLOBE: &str = "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M2 12h20M12 2c6 6 6 14 0 20-6-6-6-14 0-20";
const BOOK: &str = "M5 4h14v17H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM7 4v17M11 9h5M11 13h4";

const PLAY: &str = "M7 4l12 8-12 8z";
fn run_button(v: &Entity<Nova>, id: &'static str) -> Div {
    let face = controls::shell(Tone::Primary)
        .h(26.)
        .px(7.)
        .gap(5.)
        .rounded(6.)
        .child(ico(PLAY, 13., INK))
        .child(controls::key("F5"));
    action(row().h(32.).child(face).a11y_label(tr("试玩", "Play")), v, id, Nova::start_game)
}
const BG: u32 = 0x12131d;
const PANEL: u32 = 0x191a27;
const FIELD: u32 = 0x202231;
const LINE: u32 = 0x36384f;
const MUTED: u32 = 0xa4a7bf;
const INK: u32 = 0xf1f2ff;
const LILAC: u32 = 0xbea7ff;
const PRIMARY: u32 = 0x7952eb;
const ACTIVE: u32 = 0x373353;
const FOLDER: &str = "M3 7V5a1.5 1.5 0 0 1 1.5-1.5H9l2.3 2.6h8.2A1.5 1.5 0 0 1 21 7.6V18a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18V7ZM3 9h18";
const FOCUS: &str = "M3 9V4h5M16 4h5v5M21 15v5h-5M8 20H3v-5";
const RESTORE: &str = "M8 4v5H3M21 9h-5V4M16 20v-5h5M3 15h5v5";
fn glass(d: Div, opacity: f32) -> Div {
    d.rounded(14.)
        .bg(Color { a: opacity, ..c(0x121420) })
        .border_1()
        .border_color(Color::rgba_u8(217, 217, 255, 0.13))
        .block_mouse()
        .shadow(BoxShadow {
            offset_x: 0.,
            offset_y: 6.,
            blur_radius: 22.,
            spread_radius: 0.,
            color: Color::rgba_u8(6, 5, 14, 0.21),
        })
}
fn subtle(d: Div) -> Div {
    d.rounded(7.)
        .hover(|s| s.bg(Color::rgba_u8(222, 228, 255, 0.075)))
        .active(|s| s.bg(Color::rgba_u8(222, 228, 255, 0.12)))
}

const CUBE: &str = "M12 2L2.8 7.1V17L12 22L21.2 17V7.1L12 2ZM2.8 7.1L12 12.2L21.2 7.1M12 12.2V22";
const DOWN: &str = "M6 9l6 6 6-6";
const PLUS: &str = "M12 4v16M4 12h16";
const BACK: &str = "M9 5l-6 6 6 6M4 11h10a7 7 0 0 1 7 7v1";
const NEXT: &str = "M15 5l6 6-6 6M20 11H10a7 7 0 0 0-7 7v1";
const SEND: &str = "M21 3L3 10l7 4 4 7zM10 14L21 3";
const SPARK: &str = "M10 3C9 10 8 11 2 12C8 13 9 14 10 21C11 14 12 13 18 12C12 11 11 10 10 3ZM19 2v6M16 5h6M19 16v5M16.5 18.5h5";
const PHOTO: &str = "M3 4h18v16H3zM3 16l5-5 4 4 3-3 6 5M16 8h.1";
const EXPORT: &str = "M12 16V3M7 8l5-5 5 5M4 14v6h16v-6";
const OPEN: &str = "M14 4h6v6M10 14L20 4M10 5H4v15h15v-7";
const CLOSE: &str = "M6 6l12 12M18 6L6 18";
const ROTATE: &str = "M4 12a8 8 0 1 1 3 6M3 5v7h7";
const FIT: &str = "M4 10V4h6M14 4h6v6M20 14v6h-6M10 20H4v-6";
const MOVE: &str = "M12 2v20M2 12h20M8 6l4-4 4 4M8 18l4 4 4-4M6 8l-4 4 4 4M18 8l4 4-4 4";
const LAYERS: &str = "M12 2l10 5-10 5L2 7zM2 12l10 5 10-5M2 17l10 5 10-5";
const CLI: &str = "M2 5h20v14H2zM6 9l3 3-3 3M12 15h5";

const SLIDERS: &str = "M9 5l1-3h4l1 3 3 1 2-1 2 4-2 2v2l2 2-2 4-2-1-3 1-1 3h-4l-1-3-3-1-2 1-2-4 2-2v-2L2 9l2-4 2 1zM15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0";
const PALETTE: [u32; 7] = [0xff8c09, 0xeeeae1, 0xfc5158, 0xa690ff, 0x32eafa, 0x3876ff, 0x202332];
fn pos(x: f32, y: f32, w: f32, h: f32) -> Div {
    div().absolute().left(x).top(y).w(w).h(h)
}
fn row() -> Div {
    h_flex().items_center().gap(7.)
}
fn line(w: f32) -> Div {
    div().h(1.).w(w).bg(c(LINE))
}
fn txt(s: impl Into<String>, size: f32, col: u32, weight: u16) -> TextElement {
    text(s).size(size).weight(weight).color(c(col))
}
fn ico(d: &'static str, size: f32, col: u32) -> IconElement {
    icon(d).size(size).color(c(col)).stroke(1.9)
}
fn chip(w: f32, h: f32, fill: u32) -> Div {
    row().w(w).h(h).justify_center().rounded(8.).bg(c(fill)).border_1().border_color(c(if fill == ACTIVE {
        0x9873f2
    } else if fill == PRIMARY {
        0xa78bff
    } else {
        LINE
    }))
}
fn action(
    d: Div,
    v: &Entity<Nova>,
    id: impl Into<ElementId>,
    f: impl Fn(&mut Nova) -> Result<()> + 'static,
) -> Div {
    let state = v.clone();
    d.id(id)
        .block_mouse()
        .cursor_pointer()
        .hover(|h| h.border_color(c(0x6d708b)))
        .active(|a| a.opacity(0.78))
        .on_click(move |_, _, app| {
            state.update(app, |s, cx| {
                s.typing = false;
                s.select_all = false;
                s.menu = None;
                let result = f(s);
                s.report(result);
                cx.notify();
            })
        })
}
fn menu(d: Div, v: &Entity<Nova>, id: &'static str, m: Menu) -> Div {
    let state = v.clone();
    d.id(id)
        .block_mouse()
        .cursor_pointer()
        .hover(|h| h.border_color(c(0x70748a)))
        .active(|a| a.opacity(0.80))
        .on_click(move |_, win, app| {
            let anchor = win.element_bounds(&id.into());
            state.update(app, |s, cx| {
                s.open_menu(m);
                if !matches!(m, Menu::Package | Menu::Tuning) {
                    s.menu_anchor = anchor;
                }
                cx.notify();
            })
        })
}
fn pick(w: f32, label: &str, symbol: &'static str) -> Div {
    let field = chip(w, 32., FIELD).rounded(7.).relative().flex_shrink_0().justify_start().px(10.).gap(7.);
    let inner = if symbol.is_empty() { field } else { field.child(ico(symbol, 16., LILAC)) };
    inner
        .child(
            div()
                .w((w - if symbol.is_empty() { 44. } else { 67. }).max(1.))
                .h(23.)
                .overflow_hidden()
                .items_center()
                .child(txt(label, 13., INK, 500)),
        )
        .child(
            div()
                .absolute()
                .right(10.)
                .top(0.)
                .h(30.)
                .w(14.)
                .items_center()
                .justify_center()
                .child(ico(DOWN, 14., MUTED)),
        )
}
fn title(s: &str) -> TextElement {
    txt(s, 16., INK, 620)
}
fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.into()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}
impl Nova {
    fn gallery(&mut self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let mut panel = glass(pos(12., 60., w, h), 0.91).child(
            pos(17., 14., w - 34., 32.)
                .flex_row()
                .justify_between()
                .items_center()
                .child(title(tr("素材库", "Assets")))
                .child(menu(ico_btn(PLUS), v, "add", Menu::Add)),
        );
        let mut tabs = row().absolute().left(17.).top(58.).gap(6.);
        for (i, label) in [tr("全部", "All"), tr("图片", "Art"), tr("模型", "Models")].iter().enumerate()
        {
            let on = i == self.filter;
            tabs = tabs.child(action(
                subtle(row().w((w - 46.) / 3.).h(28.).justify_center())
                    .when(on, |d| d.bg(c(ACTIVE)))
                    .child(txt(*label, 13., if on { LILAC } else { MUTED }, 550)),
                v,
                ("filter", i),
                move |s| {
                    s.filter = i;
                    s.page = 0;
                    Ok(())
                },
            ));
        }
        panel = panel.child(tabs);
        let tile = (w - 43.) * 0.5;
        let rows = ((h - 202.) / (tile + 27.)).floor().clamp(2., 4.) as usize;
        let rows = if h >= 629. { rows.max(3) } else { rows };
        self.page_size = rows * 2;
        let files: Vec<_> = self.filtered().into_iter().cloned().collect();
        let pages = files.len().div_ceil(self.page_size).max(1);
        self.page = self.page.min(pages - 1);
        let th = ((h - 216.) / rows as f32 - 34.).min(tile * 1.08);
        for (idx, e) in files.iter().skip(self.page * self.page_size).take(self.page_size).enumerate() {
            let selected = e.file == self.current;
            let _ = self.ensure_loaded(&e.file);
            let art = Art {
                media: self.cache.get(&e.file).cloned(),
                camera: Camera { zoom: 1.06, ..Default::default() },
                main: false,
            };
            let file = e.file.clone();
            let tilebutton = div()
                .size_full()
                .rounded(10.)
                .overflow_hidden()
                .border_width(if selected { 2. } else { 1. })
                .border_color(c(if selected { 0xb696ff } else { 0x404059 }))
                .p(1.)
                .child(art);
            panel = panel.child(
                pos(16. + (tile + 11.) * (idx % 2) as f32, 107. + (th + 35.) * (idx / 2) as f32, tile, th)
                    .child(action(tilebutton, v, ("tile", idx), move |s| s.select(file.clone())))
                    .child(
                        pos(1., th + 6., tile, 18.)
                            .flex_row()
                            .items_center()
                            .gap(4.)
                            .child(ico(
                                if e.image { PHOTO } else { CUBE },
                                12.,
                                if selected { LILAC } else { MUTED },
                            ))
                            .child(txt(&e.name, 12., if selected { INK } else { 0xc6c7da }, 500)),
                    ),
            );
        }
        if files.is_empty() {
            panel = panel.child(pos(17., 124., w - 34., 48.).child(txt(
                tr("点击 + 或拖入素材", "Click + or drop files here"),
                13.,
                MUTED,
                400,
            )));
        }
        if pages > 1 {
            panel = panel.child(
                pos(15., h - 115., w - 30., 31.)
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(action(ico_btn("M14 6l-6 6 6 6"), v, "prev", |s| {
                        s.page = s.page.saturating_sub(1);
                        Ok(())
                    }))
                    .child(txt(format!("{} / {pages}", self.page + 1), 12., MUTED, 500))
                    .child(action(ico_btn("M10 6l6 6-6 6"), v, "next", move |s| {
                        s.page = (s.page + 1).min(pages - 1);
                        Ok(())
                    })),
            );
        }
        let developer = subtle(row().w(w - 30.).h(36.).px(8.).gap(8.))
            .a11y_label(tr("开发者工具", "Developer tools"))
            .child(ico(CLI, 16., LILAC))
            .child(txt("CLI   /   MCP", 12., 0xc4c9de, 550).measured())
            .child(div().flex_1())
            .child(ico("M9 5l7 7-7 7", 14., MUTED));
        panel
            .child(pos(16., h - 58., w - 32., 1.).bg(c(0x2d3045)))
            .child(pos(15., h - 48., w - 30., 36.).child(menu(developer, v, "developer", Menu::Developer)))
    }
    fn inspector(&self, v: &Entity<Self>, x: f32, w: f32, h: f32) -> Div {
        let width = w - 36.;
        let tight = h < 715.;
        let entry = self.entries.iter().find(|e| e.file == self.current);
        let mut panel = glass(pos(x, 60., w, h), 0.91)
            .child(
                pos(18., 14., width, 32.)
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(title(tr("素材属性", "Inspector")))
                    .child(menu(ico_btn(SLIDERS), v, "settings", Menu::Settings)),
            )
            .child(
                pos(18., 56., width, 58.)
                    .rounded(11.)
                    .bg(c(FIELD))
                    .flex_row()
                    .items_center()
                    .px(13.)
                    .gap(12.)
                    .child(ico(if self.is_model() { CUBE } else { PHOTO }, 22., LILAC))
                    .child(
                        v_flex()
                            .w(width - 62.)
                            .gap(5.)
                            .child(txt(
                                entry.map_or(tr("未选择素材", "No asset selected"), |e| {
                                    e.name.as_str()
                                }),
                                14.,
                                INK,
                                600,
                            ))
                            .child(txt(
                                if let Some(m) = self.spec() {
                                    tr_format!(
                                        "OP Studio   ·   {0} 个部件",
                                        "OP Studio   ·   {0} parts",
                                        m.parts.len()
                                    )
                                } else if self.is_model() {
                                    tr("导入模型", "Imported model").into()
                                } else {
                                    tr("图像", "Image").into()
                                },
                                12.,
                                MUTED,
                                500,
                            )),
                    ),
            );
        let y = 130.;
        panel = panel.child(pos(18., y, width, 1.).bg(c(LINE)));
        if let Some(m) = self.spec() {
            let part = &m.parts[self.active];
            let mut section = pos(18., y + 13., width, if tight { 273. } else { 309. })
                .flex_col()
                .gap(if tight { 7. } else { 10. });
            let transform =
                [tr("位置", "Position"), tr("旋转", "Rotation"), tr("尺寸", "Size")][self.transform];
            section = section
                .child(
                    row()
                        .w(width)
                        .justify_between()
                        .child(txt(tr("部件属性", "Part"), 15., INK, 650))
                        .child(action(
                            row()
                                .h(22.)
                                .child(ico("M5 6h14M8 6V4h8v2M7 6l1 14h8l1-14M10 9v8M14 9v8", 15., MUTED))
                                .child(txt(tr("移除", "Remove"), 11., MUTED, 500)),
                            v,
                            "remove",
                            |s| s.remove_part(),
                        )),
                )
                .child(menu(pick(width, &part.id, LAYERS), v, "part", Menu::Part))
                .child(row().w(width).justify_between().child(txt(transform, 12., MUTED, 500)).child(txt(
                    if self.transform == 1 {
                        tr("角度 °", "Degrees °")
                    } else {
                        tr("OP 单位", "OP units")
                    },
                    11.,
                    MUTED,
                    450,
                )));
            let values = [part.at, part.rotate, part.size][self.transform];
            for (i, axis) in ["X", "Y", "Z"].iter().enumerate() {
                let inner = row()
                    .w(width - 30.)
                    .h(29.)
                    .justify_between()
                    .bg(c(FIELD))
                    .rounded(7.)
                    .border_1()
                    .border_color(c(LINE))
                    .child(action(
                        div()
                            .w(32.)
                            .h(28.)
                            .items_center()
                            .justify_center()
                            .child(ico("M5 12h14", 14., MUTED)),
                        v,
                        ("minus", i),
                        move |s| s.nudge(i, -1.),
                    ))
                    .child(txt(format!("{:.2}", values[i]), 13., INK, 500))
                    .child(action(
                        div().w(32.).h(28.).items_center().justify_center().child(ico(PLUS, 14., MUTED)),
                        v,
                        ("plus", i),
                        move |s| s.nudge(i, 1.),
                    ));
                section = section.child(
                    row()
                        .w(width)
                        .justify_between()
                        .child(txt(*axis, 13., [0xff7a83, 0x69dfbb, 0x739aff][i], 650))
                        .child(inner),
                );
            }
            section = section.child(line(width)).child(
                row()
                    .w(width)
                    .justify_between()
                    .child(txt(tr("颜色", "Color"), 12., MUTED, 500))
                    .child(txt(part.color.to_uppercase(), 12., MUTED, 500)),
            );
            let mut palette = row().w(width).justify_between().gap(2.);
            for (i, col) in PALETTE.into_iter().enumerate() {
                let hex = format!("#{col:06x}");
                let chosen = part.color.eq_ignore_ascii_case(&hex);
                let swatch = div()
                    .size(28.)
                    .p(2.)
                    .rounded_full()
                    .border_width(if chosen { 2. } else { 1. })
                    .border_color(c(if chosen { 0xc6a7ff } else { 0x414357 }))
                    .child(div().size_full().rounded_full().bg(c(col)));
                palette =
                    palette.child(action(swatch, v, ("swatch", i), move |s| s.patch(json!({"color":hex}))));
            }
            panel = panel.child(section.child(palette));
        } else if let Some(crate::art::Media::Imported(mesh)) = self.cache.get(&self.current) {
            panel = panel.child(
                pos(18., y + 15., width, 240.)
                    .flex_col()
                    .gap(14.)
                    .child(title(tr("导入模型", "Imported model")))
                    .child(txt(&self.current, 14., INK, 550))
                    .child(txt(
                        tr_format!(
                            "{0} 个网格   ·   {1} 个三角面",
                            "{0} meshes   ·   {1} triangles",
                            mesh.pieces.len(),
                            mesh.triangles
                        ),
                        13.,
                        MUTED,
                        500,
                    ))
                    .child(txt(
                        tr_format!(
                            "{0} 个动画片段   ·   静态预览",
                            "{0} clips   ·   Static preview",
                            mesh.clips
                        ),
                        13.,
                        MUTED,
                        500,
                    ))
                    .child(action(
                        controls::button(
                            tr("用作 3D 玩家角色", "Use as 3D player"),
                            SWORD,
                            Tone::Secondary,
                        )
                        .max_w(width),
                        v,
                        "bind-import",
                        |s| {
                            let file = s.current.clone();
                            anyhow::ensure!(
                                !s.design.flat,
                                tr("请在游戏设计里切换到 3D", "Switch to 3D in Design first")
                            );
                            s.mode(3)?;
                            s.lab.edit(&s.lib, |r| r.model = file)?;
                            s.load_actors()?;
                            s.note(tr(
                                "已绑定为玩家模型，试玩后可应用脚本",
                                "Player model set. Playtest before applying the script.",
                            ));
                            Ok(())
                        },
                    )),
            );
        } else {
            let mut settings =
                pos(18., y + 18., width, 170.).flex_col().gap(16.).child(title(tr("图片素材", "Image")));
            if let Some(crate::art::Media::Photo(bytes, _, _)) = self.cache.get(&self.current) {
                let meta = image::ImageReader::new(std::io::Cursor::new(&**bytes))
                    .with_guessed_format()
                    .ok()
                    .and_then(|r| r.into_dimensions().ok())
                    .unwrap_or_default();
                settings = settings
                    .child(txt(&self.current, 13., INK, 500))
                    .child(txt(
                        format!("{} × {} px    ·    {:.2} MB", meta.0, meta.1, bytes.len() as f32 / 1e6),
                        13.,
                        MUTED,
                        500,
                    ))
                    .child(action(
                        controls::button(
                            tr("用作建模参考", "Use as model reference"),
                            CUBE,
                            Tone::Secondary,
                        )
                        .max_w(width),
                        v,
                        "refer",
                        |s| {
                            s.mode = 2;
                            s.reference = true;
                            s.typing = true;
                            Ok(())
                        },
                    ));
            }
            panel = panel.child(settings);
        }
        let external = if self.spec().is_some() {
            tr("在 OP Studio 中编辑", "Edit in OP Studio")
        } else if self.is_model() {
            tr("在文件夹中显示", "Show in folder")
        } else {
            tr("打开原始图片", "Open original image")
        };
        panel.child(pos(18., h - 48., width, 30.).flex_row().justify_center().child(action(
            controls::button(external, OPEN, Tone::Quiet).max_w(width),
            v,
            "open-op",
            |s| s.open_op(),
        )))
    }
}
impl Render for Nova {
    fn render(&mut self, win: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let v = cx.entity();
        let (w, h) = win.viewport_size();
        if let Some(sheet) = &self.phone {
            return self.phone_screen(&v, sheet, w, h, win);
        }
        if let Some(session) = &self.session {
            return self.play_screen(&v, w, h, session);
        }
        if self.arena.is_some() {
            return self.survival_screen(&v, w, h, win);
        }
        if self.trial.is_some() && !self.panel.open {
            self.trial_thumbnails(w, h);
            return self.trial_screen(&v, self.trial.as_ref().unwrap(), w, h, win);
        }
        let left = (0.194 * w).clamp(224., 302.).floor();
        let right = (0.211 * w).clamp(270., 325.).floor();
        let center = if self.mode == 0 { (w - 40.).min(800.) } else { w - right - left - 24. };
        let side = h - 72.;
        let viewport = if self.immersive {
            Rect::xywh(0., 0., w, h)
        } else {
            Rect::xywh(left + 12., 60., center, h - 178.)
        };
        let mut root = if self.mode == 0 {
            self.design_screen(&v, w, h, win)
        } else if self.mode == 3 {
            self.combat_screen(&v, w, h, win)
        } else {
            let mut root = div()
                .size_full()
                .bg(c(BG))
                .child(crate::backdrop::Backdrop {
                    viewport,
                    model: self.is_model(),
                    focused: self.immersive,
                })
                .child(self.stage(&v, viewport.origin.x, viewport.size.x, viewport.size.y));
            if !self.immersive {
                let dock = (center - 30.).min(860.);
                root = root
                    .child(self.bar(&v, w, win))
                    .child(self.gallery(&v, left, side))
                    .child(self.inspector(&v, w - 12. - right, right, side))
                    .child(self.composer(
                        &v,
                        viewport.origin.x + (center - dock) * 0.5,
                        h - 105.,
                        dock,
                        win,
                    ));
            }
            root
        };
        if self.panel.open {
            root = root.child(self.dispatch_page(&v, w, h));
        }
        let message = if let Some((_, since)) = &self.busy {
            if self.batch_running {
                tr_format!(
                    "制作清单运行中   ·   {0} s",
                    "Running queue   ·   {0} s",
                    since.elapsed().as_secs()
                )
            } else {
                tr_format!(
                    "正在处理    {0} s   ·   可以继续编辑其他素材",
                    "Working   ·   {0} s   ·   You can edit other assets",
                    since.elapsed().as_secs()
                )
            }
        } else {
            self.status.clone()
        };
        if !message.is_empty() {
            // The battle editor reserves a strip between its skill cards and composer.
            // Full-screen play uses the space above the battle HUD instead.
            let top = if self.panel.open {
                h - 38.
            } else if self.mode == 0 {
                h - 50.
            } else if self.mode == 3 && self.immersive {
                4.
            } else if self.immersive {
                h - 114.
            } else {
                h - 137.
            };
            let ink = if self.alert { 0xffb09f } else { 0xd4c9f9 };
            let caption = txt(&message, 12., ink, 500).measured();
            let width = (caption.natural_width(win).ceil() + 36.).min(center - 32.);
            root = root.child(
                pos(((w - width) / 2.).round(), top, width, 27.)
                    .id("workspace-status")
                    .bg(Color::rgba_u8(27, 28, 45, 0.96))
                    .border_1()
                    .border_color(c(0x37394e))
                    .rounded(7.)
                    .px(10.)
                    .gap(7.)
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .child(div().size(5.).rounded_full().bg(c(ink)))
                    .child(div().w(width - 34.).overflow_hidden().child(txt(&message, 12., ink, 500))),
            );
        }
        if let Some(m) = self.menu {
            root = root.child(self.popup(&v, m, w, h, win))
        }
        root
    }
}
