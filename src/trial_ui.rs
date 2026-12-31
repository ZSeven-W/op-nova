//! Compare the saved game and a draft with the same renderer used for play.
use super::*;
use crate::trial_editor::Panel;
use jian_kit::{Density, SegmentItem, SegmentedControl, Stepper, Theme};

const ACCENT: u32 = 0x88e7cf;
const SOFT: u32 = 0xbec5da;
const SUBTLE: u32 = 0x2c3249;
const SAVE: &str = "M5 12l5 5L20 6";
const LEFT: &str = "M15 5l-7 7 7 7";
const RIGHT: &str = "M9 5l7 7-7 7";
fn measured_text(s: impl Into<String>, size: f32, col: u32, weight: u16) -> TextElement {
    txt(s, size, col, weight).measured()
}
fn rail_height(w: f32, h: f32) -> f32 {
    h - 83. - (w * 0.022).clamp(20., 36.) - 103.
}
fn theme() -> Theme {
    Theme {
        surface: c(0x24283d),
        surface_elevated: c(0x0e111e),
        surface_hover: c(0x303750),
        accent: c(0x674ad2),
        accent_foreground: c(INK),
        text_primary: c(0xc5cbdf),
        border: c(0x353b56),
        focus_ring: c(LILAC),
        radius_md: 12.,
        radius_sm: 8.,
        ..Theme::dark(Density::Default)
    }
}
fn size(s: &str, room: f32, normal: f32) -> f32 {
    let n = s
        .chars()
        .map(|ch| {
            if ch.is_ascii() {
                0.6
            } else if (ch as u32) >= 0x3000 {
                1.
            } else {
                0.72
            }
        })
        .sum::<f32>();
    normal.min(room / n.max(1.)).max(10.5)
}
fn label_box(w: f32, label: &str, symbol: &'static str, color: u32) -> Div {
    let mut d = chip(w, 38., color);
    let has_icon = !symbol.is_empty() && size(label, w - 44., 13.) > 11.;
    if has_icon {
        d = d.child(ico(symbol, 16., INK))
    }
    d.child(measured_text(label, size(label, w - if has_icon { 40. } else { 17. }, 13.), INK, 610))
}
fn lines(s: &str, w: f32, pt: f32, max: usize, tint: u32) -> Div {
    let mut d = v_flex().w(w).gap(3.).overflow_hidden();
    for r in design_ui::wrap(s, w / (pt * 1.02)).into_iter().take(max) {
        d = d.child(div().w(w).h(pt + 3.).child(measured_text(&s[r], pt, tint, 480)));
    }
    d
}
fn link(
    d: Div,
    enabled: bool,
    v: &Entity<Nova>,
    id: impl Into<ElementId>,
    f: impl Fn(&mut Nova) -> Result<()> + 'static,
) -> Div {
    if enabled { action(d, v, id, f) } else { d.opacity(0.42) }
}

impl Nova {
    // A pending draft needs a read-only view of its baseline. Direct edits
    // here would invalidate the draft the user just left.
    pub(super) fn saved_overview(
        &self,
        v: &Entity<Self>,
        program: &crate::program::Program,
        w: f32,
        compare: bool,
    ) -> Div {
        let inner = w - 46.;
        let mut card = v_flex()
            .w(w)
            .gap(15.)
            .p(22.)
            .child(row().child(ico(LAYERS, 17., LILAC)).child(title(tr("原版", "Original"))))
            .child(lines(&program.goal, inner, 15., 3, INK))
            .child(lines(&program.controls, inner, 13., 3, SOFT))
            .child(line(inner));
        for param in &program.parameters {
            card = card.child(
                row()
                    .w(inner)
                    .h(32.)
                    .justify_between()
                    .child(div().w(inner - 87.).overflow_hidden().child(measured_text(
                        &param.label,
                        size(&param.label, inner - 87., 14.),
                        SOFT,
                        540,
                    )))
                    .child(measured_text(param.current().to_string(), 15., INK, 640)),
            );
        }
        let button = if compare {
            action(
                label_box(inner, tr("继续试改", "Resume draft"), SPARK, PRIMARY),
                v,
                "back-to-draft",
                |s| s.trial_compare(false),
            )
        } else {
            action(
                label_box(inner, tr("试玩原版", "Play original"), PLAY, FIELD),
                v,
                "run-plan",
                Self::start_game,
            )
        };
        glass(card.child(button), 0.96)
    }
    fn trial_screen_tabs(&self, v: &Entity<Self>, p: &Panel, inner: f32, win: &Window) -> SegmentedControl {
        let state = v.clone();
        let width = ((inner - 18.) / 3.).floor();
        let values = tr("参数", "Values");
        let assets = tr("素材", "Assets");
        let widest = [values, assets]
            .iter()
            .map(|s| measured_text(*s, 14., INK, 550).natural_width(win))
            .fold(0., f32::max);
        let mut style = theme();
        if widest + 24. > width {
            style.density = Density::Compact;
        }
        let mut tabs = SegmentedControl::new(
            "revise",
            tr("试改", "Try changes"),
            vec![
                SegmentItem::new("values", values),
                SegmentItem::new("media", assets),
                SegmentItem::new("ai", tr("AI", "AI")),
            ],
            p.section,
        );
        if widest + 47. <= width {
            tabs = tabs.icon("values", SLIDERS).icon("media", LAYERS).icon("ai", SPARK);
        }
        tabs.min_item_width(width)
            .spacing(4., 4.)
            .theme(style)
            .disabled(self.busy.is_some() || p.base.is_none())
            .on_change(move |i, _, app| {
                state.update(app, |s, cx| {
                    if let Some(p) = s.trial.as_mut() {
                        p.confirming = false;
                        p.section = i;
                    }
                    s.typing = i == 2;
                    s.composing.clear();
                    s.status.clear();
                    cx.notify();
                })
            })
    }
    fn trial_versions(&self, v: &Entity<Self>, p: &Panel) -> SegmentedControl {
        let state = v.clone();
        SegmentedControl::new(
            "version",
            tr("试玩", "Play"),
            vec![
                SegmentItem::new("base", tr("原版", "Original")),
                SegmentItem::new("draft", tr("草稿", "Draft")),
            ],
            usize::from(!p.original),
        )
        .min_item_width(98.)
        .spacing(4., 4.)
        .theme(theme())
        .disabled(self.busy.is_some() || p.base.is_none())
        .on_change(move |i, _, app| {
            state.update(app, |s, cx| {
                s.typing = false;
                s.composing.clear();
                let result = s.trial_compare(i == 0);
                s.report(result);
                cx.notify();
            })
        })
    }
    fn trial_tuning(&self, v: &Entity<Self>, p: &Panel, w: f32, h: f32) -> Div {
        let ready = self.busy.is_none();
        let base = p.base.as_ref().unwrap().program().unwrap();
        let mut d = pos(22., 89., w, h);
        let list = &p.draft.program.parameters;
        d = d.child(pos(0., 0., w, 27.).child(title(tr("调玩法", "Tune game"))));
        if list.is_empty() {
            return d.child(pos(0., 46., w, 86.).child(lines(
                tr(
                    "这个游戏没有开放参数，可以在 AI 页描述想改的规则。",
                    "No exposed values. Use the AI tab to describe a rule change.",
                ),
                w,
                14.,
                4,
                MUTED,
            )));
        }
        let gap = ((h - 104.) / list.len() as f32).clamp(65., 94.);
        let mut reset = json!({});
        for (i, param) in list.iter().enumerate() {
            let id = param.id.clone();
            let from = base.parameters[i].current();
            reset[&id] = json!(from);
            let to = param.current();
            let state = v.clone();
            let stepper =
                Stepper::new(format!("draft-{id}"), param.label.clone(), to, param.min, param.max)
                    .step(param.step)
                    .theme(theme())
                    .on_change(move |value, _, app| {
                        state.update(app, |s, cx| {
                            s.typing = false;
                            let changed = s.trial_edit(Some(&json!({(id.as_str()):value})), None);
                            s.report(changed);
                            cx.notify();
                        })
                    });
            let pct = (to - param.min) as f32 / (param.max - param.min) as f32;
            let y = 46. + gap * i as f32;
            let adjusted = to != from;
            let label = short(&param.label, 14);
            let old = if adjusted {
                format!("{}  {}", tr("原版", "Original"), from)
            } else {
                format!("{} – {}", param.min, param.max)
            };
            let item = pos(0., y, w, 47.)
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    v_flex()
                        .gap(4.)
                        .w(w - 133.)
                        .overflow_hidden()
                        .child(measured_text(&label, size(&label, w - 138., 14.), INK, 580))
                        .child(measured_text(old, 12., if adjusted { ACCENT } else { MUTED }, 490)),
                )
                .child(stepper);
            d = d.child(item).child(pos(0., y + 51., w, 3.).rounded(2.).bg(c(SUBTLE)).child(
                div().h(3.).w(w * pct.clamp(0., 1.)).rounded(2.).bg(c(if adjusted {
                    ACCENT
                } else {
                    0x8069cb
                })),
            ));
        }
        d.child(link(
            subtle(pos(-6., h - 42., w, 36.).flex_row().items_center().gap(9.).px(6.))
                .child(ico(ROTATE, 15., LILAC))
                .child(measured_text(tr("恢复原版数值", "Restore original values"), 13., LILAC, 550)),
            ready && list != &base.parameters,
            v,
            "draft-reset",
            move |s| s.trial_edit(Some(&reset), None),
        ))
    }
    fn asset_page(&self, p: &Panel, image: bool, h: f32) -> (Vec<String>, usize, usize) {
        let count = ((h - 207.) / 61.).floor().clamp(2., 8.) as usize;
        let entries = self.entries.iter().filter(|e| e.image == image);
        let pages = entries.clone().count().div_ceil(count).max(1);
        let page = p.page.min(pages - 1);
        (entries.skip(page * count).take(count).map(|e| e.file.clone()).collect(), page, pages)
    }
    pub(super) fn trial_thumbnails(&mut self, w: f32, h: f32) {
        let Some(p) = self.trial.as_ref().filter(|p| p.section == 1 && !p.original) else { return };
        let Some(t) = p.task() else { return };
        let image = t.kind == "image" || self.design.flat;
        let (files, _, _) = self.asset_page(p, image, rail_height(w, h));
        for file in files {
            let _ = self.ensure_loaded(&file);
        }
    }
    fn trial_assets(&self, v: &Entity<Self>, p: &Panel, w: f32, h: f32) -> Div {
        let idle = self.busy.is_none();
        let mut d = pos(22., 89., w, h);
        let roles = p.roles();
        let Some(t) = p.task().filter(|_| !roles.is_empty()) else {
            return d.child(lines(tr("没有此任务", "Task not found"), w, 14., 2, MUTED));
        };
        let idx = roles.iter().position(|i| *i == p.role).unwrap_or_default();
        let role = crate::project::role(t);
        let image = t.kind == "image" || self.design.flat;
        let current = p.draft.art.get(role);
        let saved = p.base.as_ref().unwrap().art.get(role);
        let pick = |step: usize, glyph, id: &'static str| {
            let target = roles[(idx + step) % roles.len()];
            link(ico_btn(glyph), roles.len() > 1 && idle, v, id, move |s| {
                if let Some(panel) = s.trial.as_mut() {
                    panel.role = target;
                    panel.page = 0;
                    panel.confirming = false;
                }
                Ok(())
            })
        };
        let title = short(&t.name, 12);
        d = d.child(
            pos(0., 0., w, 38.)
                .flex_row()
                .justify_between()
                .items_center()
                .child(row().child(ico(if image { PHOTO } else { CUBE }, 17., LILAC)).child(measured_text(
                    &title,
                    size(&title, w - 124., 16.),
                    INK,
                    630,
                )))
                .child(
                    row()
                        .gap(5.)
                        .child(pick(roles.len() - 1, LEFT, "role-prev"))
                        .child(measured_text(format!("{}/{}", idx + 1, roles.len()), 12., MUTED, 500))
                        .child(pick(1, RIGHT, "role-next")),
                ),
        );
        let selected = current.map_or("—", String::as_str);
        let label = format!("{role}   ·   {}", short(selected, 24));
        d = d.child(pos(0., 46., w, 20.).child(measured_text(
            &label,
            size(&label, w, 12.),
            if current == saved { MUTED } else { ACCENT },
            500,
        )));
        let (files, page, pages) = self.asset_page(p, image, h);
        for (i, file) in files.into_iter().enumerate() {
            let active = current == Some(&file);
            let name = short(&file, 24);
            let thumb = Art {
                media: self.cache.get(&file).cloned(),
                camera: Camera { zoom: 1.07, ..Default::default() },
                main: false,
            };
            let row = pos(0., 76. + 61. * i as f32, w, 54.)
                .rounded(10.)
                .px(6.)
                .flex_row()
                .gap(11.)
                .items_center()
                .bg(c(if active { ACTIVE } else { FIELD }))
                .border_1()
                .border_color(c(if active { 0x967fe6 } else { SUBTLE }))
                .child(div().w(60.).h(42.).rounded(6.).bg(c(0x101324)).overflow_hidden().child(thumb))
                .child(div().w(w - 118.).overflow_hidden().child(measured_text(
                    &name,
                    size(&name, w - 118., 13.),
                    INK,
                    540,
                )))
                .when(active, |d| d.child(ico(SAVE, 16., ACCENT)));
            d = d.child(link(row, idle, v, ("draft-asset", i), move |s| s.trial_asset(Some(&file))));
        }
        if pages > 1 {
            let cycle = |step: usize, glyph, id: &'static str| {
                link(ico_btn(glyph), idle, v, id, move |s| {
                    if let Some(panel) = s.trial.as_mut() {
                        panel.page = (page + step) % pages;
                    }
                    Ok(())
                })
            };
            d = d.child(
                pos(0., h - 126., w, 35.)
                    .flex_row()
                    .justify_center()
                    .items_center()
                    .gap(10.)
                    .child(cycle(pages - 1, LEFT, "media-prev"))
                    .child(measured_text(format!("{}/{pages}", page + 1), 12., MUTED, 500))
                    .child(cycle(1, RIGHT, "media-next")),
            );
        }
        let restore = link(
            label_box(w * 0.43, tr("恢复原版", "Restore"), ROTATE, FIELD),
            idle && current != saved,
            v,
            "asset-reset",
            |s| s.trial_asset(None),
        );
        d.child(
            pos(0., h - 82., w, 39.)
                .flex_row()
                .justify_between()
                .child(link(
                    label_box(w * 0.54, tr("添加素材", "Add asset"), PLUS, FIELD),
                    idle,
                    v,
                    "draft-import",
                    |s| {
                        if let Some(path) = crate::platform::choose(false)? {
                            s.trial_import(&path)?;
                        }
                        Ok(())
                    },
                ))
                .child(restore),
        )
        .child(pos(0., h - 32., w, 36.).child(lines(
            tr("新导入的文件会留在素材库。", "New imports stay in the asset library."),
            w,
            12.,
            2,
            MUTED,
        )))
    }
    fn trial_ai(&self, v: &Entity<Self>, p: &Panel, w: f32, h: f32) -> Div {
        let idle = self.busy.is_none();
        let value = p.prompt.value();
        let typed = value.chars().count();
        let hint = value.is_empty() && self.composing.is_empty();
        let (a, b) = p.prompt.selection_utf16();
        let mut content = if hint {
            tr(
                "比如，让主角受击后无敌两秒。",
                "For example, give the player two seconds of immunity after a hit.",
            )
            .to_string()
        } else {
            value.to_string()
        };
        let caret = if hint {
            0
        } else {
            let mut unit = 0;
            value
                .chars()
                .take_while(|c| {
                    unit += c.len_utf16();
                    unit <= b as usize
                })
                .map(char::len_utf8)
                .sum::<usize>()
        };
        if self.typing {
            content.insert_str(caret, &self.composing);
            content.insert(caret + self.composing.len(), '│');
        }
        let height = (h - 215.).clamp(165., 306.);
        let visible = ((height - 40.) / 23.).floor() as usize;
        let ranges = design_ui::wrap(&content, (w - 36.) / 15.);
        let line_idx = ranges.iter().position(|r| r.end >= caret).unwrap_or(ranges.len() - 1);
        let offset = if self.typing { (line_idx + 1).saturating_sub(visible) } else { 0 };
        let mut area = pos(0., 44., w, height)
            .rounded(12.)
            .border_1()
            .border_color(c(if self.typing { 0xa892f5 } else { LINE }))
            .bg(c(0x0c0f1c))
            .overflow_hidden();
        for (i, r) in ranges.iter().skip(offset).take(visible).enumerate() {
            area = area.child(pos(15., 13. + i as f32 * 23., w - 30., 23.).child(measured_text(
                &content[r.clone()],
                14.,
                if hint {
                    MUTED
                } else if a != b {
                    LILAC
                } else {
                    INK
                },
                490,
            )));
        }
        area =
            area.child(pos(12., height - 29., w - 26., 20.).flex_row().justify_end().child(measured_text(
                format!("{typed} / 1200"),
                11.,
                MUTED,
                440,
            )));
        let shortcut = if cfg!(target_os = "macos") { "Cmd + Enter" } else { "Ctrl + Enter" };
        let ask = link(
            label_box(w, tr("让 AI 修改草稿", "Revise draft with AI"), SPARK, PRIMARY),
            idle && !value.trim().is_empty() && self.composing.is_empty(),
            v,
            "draft-request",
            Self::trial_revise,
        );
        let selected = self.settings.rules[4]
            .priority
            .first()
            .filter(|_| !self.settings.rules[4].auto)
            .map(|r| r.provider.as_str())
            .unwrap_or(tr("自动", "Auto"));
        pos(22., 89., w, h)
            .child(pos(0., 0., w, 28.).child(title(tr("想改哪里？", "What should change?"))))
            .child(link(area, idle, v, "draft-prompt", |s| {
                s.typing = true;
                Ok(())
            }))
            .child(pos(0., height + 59., w, 62.).child(lines(
                tr(
                    "发送修改要求、玩法脚本和角色标识。不会附带参考图或素材文件。",
                    "Sends your request, game script and role IDs. No images or asset files are attached.",
                ),
                w,
                12.5,
                3,
                MUTED,
            )))
            .child(
                pos(0., h - 83., w, 23.)
                    .flex_row()
                    .justify_between()
                    .child(measured_text(short(selected, 23), 12., LILAC, 520))
                    .child(measured_text(shortcut, 12., MUTED, 480)),
            )
            .child(pos(0., h - 47., w, 40.).child(ask))
    }
}

fn change_summary(p: &Panel) -> String {
    let Some(base) = &p.base else { return crate::trial::changed().to_owned() };
    let mut items = vec![];
    let before = base.program().unwrap();
    for (old, new) in before.parameters.iter().zip(&p.draft.program.parameters) {
        if old.current() != new.current() {
            items.push(format!("{}  {} → {}", old.label, old.current(), new.current()));
        }
    }
    for task in &base.plan.tasks {
        let role = crate::project::role(task);
        if p.draft.art.get(role) != base.art.get(role) {
            items.push(format!("{}  ·  {}", task.name, p.draft.art.get(role).map_or("—", String::as_str)));
        }
    }
    if !p.draft.summary.is_empty() {
        items.push(p.draft.summary.clone());
    } else if before.code != p.draft.program.code
        || before.goal != p.draft.program.goal
        || before.controls != p.draft.program.controls
        || before.systems != p.draft.program.systems
    {
        items.push(tr("玩法脚本", "Game script").into())
    }
    if items.is_empty() {
        tr("修改只保存在草稿里，采纳后才会用于打包。", "Changes stay in the draft until you apply them.")
            .into()
    } else {
        items.join("    /    ")
    }
}
impl Nova {
    pub(super) fn trial_screen(&self, v: &Entity<Self>, p: &Panel, w: f32, h: f32, win: &Window) -> Div {
        let pad = (w * 0.022).clamp(20., 36.);
        let rw = (w * 0.32).clamp(348., 442.);
        let lw = w - rw - 3. * pad;
        let y = 83.;
        let height = h - y - pad;
        let ready = self.busy.is_none();
        let usable = ready && p.base.is_some();
        let mut root = div().size_full().bg(c(0x0b0e19));
        let mut header =
            pos(0., 0., w, 65.).bg(c(0x121523)).flex_row().px(pad).justify_between().items_center();
        let left = row()
            .gap(13.)
            .child(div().w(self.title_inset))
            .child(action(
                subtle(row().w(35.).h(35.).justify_center()).child(ico(LEFT, 20., INK)),
                v,
                "trial-back",
                Nova::trial_back,
            ))
            .child(div().w(1.).h(18.).bg(c(LINE)))
            .child(measured_text(tr("试改", "Try changes"), 15., LILAC, 630))
            .child(measured_text("/", 15., MUTED, 400))
            .child(measured_text(
                short(p.base.as_ref().map(|s| s.plan.title.as_str()).unwrap_or(tr("草稿", "Draft")), 16),
                16.,
                INK,
                650,
            ));
        let discard = if p.confirming {
            tr("确认放弃", "Confirm discard")
        } else {
            tr("放弃草稿", "Discard draft")
        };
        let apply = tr("采纳修改", "Apply changes");
        let mut right = row().gap(13.);
        if p.confirming {
            right = right.child(action(
                label_box(107., tr("取消", "Cancel"), "", FIELD),
                v,
                "trial-cancel",
                |s| {
                    s.trial.as_mut().unwrap().confirming = false;
                    Ok(())
                },
            ));
        }
        let del = if p.confirming {
            label_box(152., discard, "", 0xa23550)
        } else {
            subtle(row().px(13.).h(36.)).child(measured_text(discard, size(discard, 139., 13.), SOFT, 520))
        };
        right = right.child(link(del, ready, v, "trial-discard", |s| s.trial_finish(false)));
        if !p.confirming {
            right = right.child(link(
                label_box(155., apply, SAVE, PRIMARY),
                usable && !p.original && p.modified(),
                v,
                "trial-accept",
                |s| s.trial_finish(true),
            ));
        }
        header = header.child(left).child(right);
        root = root.child(header).child(pos(0., 64., w, 1.).bg(c(0x292d42)));
        let mut stage = pos(pad, y, lw, height);
        let text =
            if p.original { tr("试玩原版", "Play original") } else { tr("试玩草稿", "Play draft") };
        let play = chip(181., 40., 0x183937)
            .border_color(c(0x32625b))
            .gap(8.)
            .child(ico(PLAY, 16., ACCENT))
            .child(measured_text(text, size(text, 108., 13.), ACCENT, 610))
            .child(
                row()
                    .rounded(5.)
                    .h(20.)
                    .px(6.)
                    .bg(c(0x28524c))
                    .child(measured_text("F5", 11., 0xacf5dd, 600)),
            );
        stage = stage.child(
            pos(0., 0., lw, 46.)
                .flex_row()
                .items_center()
                .justify_between()
                .child(self.trial_versions(v, p))
                .child(
                    row()
                        .gap(9.)
                        .when(usable && !p.confirming, |d| d.child(super::phone_ui::entry(v, false, true)))
                        .child(link(play, usable, v, "draft-play", Nova::trial_play)),
                ),
        );
        let sh = height - 196.;
        let mut frame = pos(0., 62., lw, sh)
            .rounded(15.)
            .overflow_hidden()
            .bg(c(0x070912))
            .border_1()
            .border_color(c(SUBTLE));
        if let Some(m) = &p.preview
            && let Some((_, art)) = p.visible_game()
        {
            let zoom = ((lw - 2.) / m.size.0).min((sh - 2.) / m.size.1);
            let (a, b) = (m.size.0 * zoom, m.size.1 * zoom);
            let media =
                art.iter().filter_map(|(k, f)| self.cache.get(f).map(|o| (k.clone(), o.clone()))).collect();
            frame = frame.child(program_ui::game_frame(
                m,
                media,
                Rect::xywh((lw - a) / 2., (sh - b) / 2., a, b),
            ));
        } else {
            frame = frame.flex_row().items_center().justify_center().child(lines(
                crate::trial::changed(),
                lw - 68.,
                15.,
                3,
                0xffb4b0,
            ));
        }
        stage = stage.child(frame);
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
        stage = stage
            .child(
                pos(1., height - 111., lw - 2., 25.)
                    .flex_row()
                    .items_center()
                    .gap(8.)
                    .child(ico(if p.modified() { SAVE } else { LAYERS }, 16., ACCENT))
                    .child(measured_text(tag, 14., ACCENT, 610)),
            )
            .child(pos(2., height - 80., lw - 9., 78.).child(lines(&content, lw - 12., 14., 3, ink)));
        let export = tr("导出草稿 · Web", "Export draft · Web");
        if !p.confirming && !p.original && p.modified() {
            stage = stage.child(link(
                subtle(
                    pos(lw - 216., height - 117., 216., 36.)
                        .flex_row()
                        .justify_end()
                        .items_center()
                        .gap(8.)
                        .px(8.),
                )
                .child(ico(EXPORT, 15., LILAC))
                .child(measured_text(export, size(export, 172., 13.), LILAC, 560)),
                usable,
                v,
                "draft-export",
                Nova::trial_export,
            ));
        }
        let inner = rw - 44.;
        if p.original
            && let Some(base) = &p.base
        {
            let rail = pos(w - rw - pad, y, rw, height)
                .flex_col()
                .justify_center()
                .child(self.saved_overview(v, base.program().unwrap(), rw, true));
            return root.child(stage).child(rail);
        }
        let mut rail = glass(pos(w - rw - pad, y, rw, height), 1.)
            .child(pos(22., 21., inner, 46.).child(self.trial_screen_tabs(v, p, inner, win)));
        if p.base.is_some() {
            let rail_h = rail_height(w, h);
            let body = match p.section {
                0 => self.trial_tuning(v, p, inner, rail_h),
                1 => self.trial_assets(v, p, inner, rail_h),
                _ => self.trial_ai(v, p, inner, rail_h),
            };
            rail = rail.child(body);
        } else {
            rail = rail.child(pos(22., 106., inner, 96.).child(lines(
                crate::trial::changed(),
                inner,
                14.,
                5,
                MUTED,
            )))
        }
        root.child(stage).child(rail)
    }
}
