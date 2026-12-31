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
    action(
        row()
            .h(34.)
            .px(10.)
            .gap(6.)
            .rounded(10.)
            .bg(c(0x7150dc))
            .border_1()
            .border_color(c(0x997aff))
            .hover(|s| s.bg(c(0x855ff6)))
            .child(ico("M6 4L19 12L6 20Z", 15., INK))
            .child(
                row()
                    .h(19.)
                    .px(5.)
                    .rounded(5.)
                    .bg(Color::rgba_u8(27, 14, 76, 0.27))
                    .child(txt("F5", 11., 0xeee8ff, 580)),
            ),
        v,
        id,
        Nova::start_game,
    )
}
fn toolbar_icon(d: &'static str) -> Div {
    subtle(row().w(30.).h(32.).justify_center()).child(ico(d, 17., 0xc2c4d7))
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
    d.rounded(17.)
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
    d.rounded(9.)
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
fn ico_btn(d: &'static str) -> Div {
    chip(34., 32., FIELD).child(ico(d, 17., INK))
}
fn pick(w: f32, label: &str, symbol: &'static str) -> Div {
    let field = chip(w, 35., FIELD).relative().flex_shrink_0().justify_start().px(10.).gap(7.);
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
                .h(33.)
                .w(14.)
                .items_center()
                .justify_center()
                .child(ico(DOWN, 14., MUTED)),
        )
}
fn title(s: &str) -> TextElement {
    txt(s, 17., INK, 650)
}
fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.into()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}
impl Nova {
    fn bar(&self, v: &Entity<Self>, w: f32) -> Div {
        let folder = if self.default_project {
            tr("设计实验室", "Design Lab").into()
        } else {
            self.lib.0.file_name().unwrap_or_default().to_string_lossy()
        };
        let compact = w < 1190. && self.title_inset > 0.;
        let heading = row()
            .gap(if compact { 6. } else { 10. })
            .child(crate::art::Brand)
            .child(txt("OP Nova", 20., INK, 720))
            .when(!compact, |d| d.child(ico("M16 3L8 21", 16., 0x595d74)))
            .child(menu(
                subtle(
                    row()
                        .h(34.)
                        .px(if compact { 5. } else { 10. })
                        .gap(8.)
                        .when(self.menu == Some(Menu::Project), |d| d.bg(c(FIELD)))
                        .child(ico(FOLDER, 16., 0xc2c6da))
                        .child(
                            div()
                                .max_w(if compact {
                                    85.
                                } else if w < 1320. {
                                    112.
                                } else {
                                    156.
                                })
                                .child(txt(&*folder, 13., 0xd7daeb, 550)),
                        )
                        .child(ico(DOWN, 12., MUTED)),
                ),
                v,
                "project",
                Menu::Project,
            ));
        let mut mode = row().gap(3.).h(39.).p(3.).border_1().border_color(c(LINE)).bg(c(BG)).rounded(11.);
        let nonbattle = self.nonbattle();
        for (i, d, n) in [
            (0, BOOK, tr("游戏设计", "Design")),
            (1, PHOTO, tr("图片", "Art")),
            (2, CUBE, "3D"),
            (3, SWORD, tr("战斗", "Battle")),
        ] {
            if nonbattle && i == 3 {
                continue;
            }
            mode = mode.child(action(
                row()
                    .w(if i == 0 { 100. } else { 72. })
                    .h(31.)
                    .justify_center()
                    .rounded(8.)
                    .bg(c(if self.mode == i { PRIMARY } else { BG }))
                    .child(ico(d, 15., INK))
                    .child(txt(n, 13., INK, 600)),
                v,
                ("mode", i),
                move |s| s.mode(i),
            ));
        }
        let header =
            pos(0., 0., w, 60.).items_center().child(heading.absolute().left(15. + self.title_inset));
        if w < 950. && self.mode == 0 {
            return header.child(
                row()
                    .absolute()
                    .right(18.)
                    .gap(12.)
                    .child(settings_button(v, false))
                    .child(run_button(v, "run-game"))
                    .when(self.design.plan.as_ref().is_some_and(|p| p.game.is_some()), |d| {
                        d.child(menu(
                            subtle(row().h(34.).px(7.)).child(ico(CUBE, 16., INK)).child(txt(
                                tr("打包", "Build"),
                                13.,
                                INK,
                                550,
                            )),
                            v,
                            "package",
                            Menu::Package,
                        ))
                    }),
            );
        }
        if self.mode == 0 && !self.design_ready {
            return header.child(
                row()
                    .absolute()
                    .right(20.)
                    .gap(12.)
                    .child(menu(
                        subtle(row().h(34.).px(8.)).child(ico(GLOBE, 16., MUTED)).child(txt(
                            tr("语言", "Language"),
                            13.,
                            INK,
                            500,
                        )),
                        v,
                        "language",
                        Menu::Language,
                    ))
                    .child(dispatch_ui::setup_button(v))
                    .child(menu(
                        subtle(row().h(34.).px(9.)).child(ico(CLI, 17., MUTED)).when(w > 1210., |d| {
                            d.child(txt(tr("开发者工具", "Developer tools"), 13., INK, 500).measured())
                        }),
                        v,
                        "developer",
                        Menu::Developer,
                    ))
                    .child(action(
                        chip(139., 35., FIELD).child(ico("M7 4l12 8-12 8z", 16., LILAC)).child(txt(
                            tr("示例 · 星潮突围", "Star Surge demo"),
                            13.,
                            INK,
                            600,
                        )),
                        v,
                        "open-demo",
                        |s| s.start_survival(false),
                    ))
                    .child(action(
                        chip(136., 35., FIELD).child(txt(
                            tr("打开现有工作台", "Open workspace"),
                            13.,
                            INK,
                            550,
                        )),
                        v,
                        "workspace",
                        |s| s.mode(2),
                    ))
                    .child(run_button(v, "run-game")),
            );
        }
        let header = header.child(mode.absolute().left(w * 0.5 - if nonbattle { 128. } else { 166. }));
        let compact = w < 1290.;
        let mut end = row()
            .gap(3.)
            .child(settings_button(v, !compact))
            .child(action(toolbar_icon(BACK), v, "undo", |s| s.history(false)))
            .child(action(toolbar_icon(NEXT), v, "redo", |s| s.history(true)));
        if matches!(self.mode, 1 | 2) {
            end = end.child(action(toolbar_icon(EXPORT), v, "export", Nova::export));
        }
        end = end
            .child(div().w(1.).h(17.).mx(8.).bg(c(LINE)))
            .child(run_button(v, "run-game"))
            .when(
                self.mode == 0
                    && self
                        .design
                        .plan
                        .as_ref()
                        .is_some_and(|p| matches!(p.game, Some(crate::play::Game::Script { .. }))),
                |d| d.child(phone_ui::entry(v, w < 1210., false)),
            )
            .child(div().w(3.))
            .child(menu(
                subtle(row().h(34.).px(7.))
                    .child(ico(
                        "M3 7L12 2L21 7V17L12 22L3 17ZM3 7L12 12L21 7M12 12V22M8 4L17 9",
                        16.,
                        0xc9c8da,
                    ))
                    .child(txt(tr("打包", "Build"), 13., 0xe6e4f0, 550))
                    .child(ico(DOWN, 12., MUTED)),
                v,
                "package",
                Menu::Package,
            ));
        header.child(end.absolute().right(18.))
    }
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
                chip((w - 46.) / 3., 29., if on { ACTIVE } else { PANEL }).child(txt(
                    *label,
                    13.,
                    if on { LILAC } else { MUTED },
                    550,
                )),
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
        let terminal = div()
            .size(34.)
            .rounded(10.)
            .bg(c(0x3b335e))
            .items_center()
            .justify_center()
            .child(ico(CLI, 20., 0xc2afff));
        let developer = row().gap(10.).child(terminal).child(
            v_flex().gap(3.).child(txt(tr("开发者工具", "Developer tools"), 13., INK, 600)).child(txt(
                "CLI   /   MCP",
                11.,
                MUTED,
                500,
            )),
        );
        let button = chip(w - 30., 60., 0x222332)
            .rounded(13.)
            .px(12.)
            .justify_between()
            .child(developer)
            .child(ico("M9 5l7 7-7 7", 16., MUTED));
        panel.child(pos(15., h - 76., w - 30., 60.).child(menu(button, v, "developer", Menu::Developer)))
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
                pos(18., 60., width, 69.)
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
        let y = 149.;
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
                        chip(width, 38., FIELD).child(ico(SWORD, 16., LILAC)).child(txt(
                            tr("用作 3D 玩家角色", "Use as 3D player"),
                            13.,
                            INK,
                            550,
                        )),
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
                        chip(width, 35., FIELD).child(ico(CUBE, 15., LILAC)).child(txt(
                            tr("用作建模参考", "Use as model reference"),
                            13.,
                            INK,
                            500,
                        )),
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
        panel.child(
            pos(18., h - 58., width, 40.).child(action(
                chip(width, 40., FIELD)
                    .border_color(c(0x736091))
                    .child(ico(OPEN, 16., LILAC))
                    .child(txt(external, 13., INK, 600)),
                v,
                "open-op",
                |s| s.open_op(),
            )),
        )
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
            return self.survival_screen(&v, w, h);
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
            Rect::xywh(left + 12., 60., center, h - 192.)
        };
        let mut root = if self.mode == 0 {
            self.design_screen(&v, w, h, win)
        } else if self.mode == 3 {
            self.combat_screen(&v, w, h)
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
                    .child(self.bar(&v, w))
                    .child(self.gallery(&v, left, side))
                    .child(self.inspector(&v, w - 12. - right, right, side))
                    .child(self.composer(&v, viewport.origin.x + (center - dock) * 0.5, h - 119., dock));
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
            root = root.child(
                pos(
                    (w - center + 32.) * 0.5,
                    h - if self.panel.open {
                        39.
                    } else if self.mode == 0 {
                        55.
                    } else if self.immersive {
                        120.
                    } else {
                        165.
                    },
                    center - 32.,
                    34.,
                )
                .bg(c(0x242339))
                .border_1()
                .border_color(c(LINE))
                .rounded(9.)
                .px(12.)
                .items_center()
                .justify_center()
                .child(txt(&message, 12., if self.alert { 0xff9987 } else { LILAC }, 500)),
            );
        }
        if let Some(m) = self.menu {
            root = root.child(self.popup(&v, m, w, h))
        }
        root
    }
}
