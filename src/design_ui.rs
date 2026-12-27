use super::*;
use crate::design::Task;
pub(super) const ARENA: &[u8] = include_bytes!("../assets/arena.png");
pub(super) fn backdrop(w: f32, h: f32, media: Option<&crate::art::Media>) -> Div {
    let image = if let Some(crate::art::Media::Photo(bytes, id, _)) = media {
        Some((bytes.clone(), *id))
    } else {
        None
    };
    pos(0., 0., w, h).overflow_hidden().child(Sky(image))
}
struct Sky(Option<(std::sync::Arc<Vec<u8>>, u64)>);
impl IntoElement for Sky {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for Sky {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&ElementId>,
        win: &mut Window,
        _: &mut App,
    ) -> (jian_ui::LayoutId, ()) {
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
        p: &mut dyn jian_ui::Painter,
    ) {
        if let Some((data, id)) = &self.0 {
            p.draw_image(r, *id, data)
        } else {
            p.draw_image(r, 0xfe7722, ARENA);
        }
    }
}
// Keep byte ranges so wrapping a word also moves the caret to the right line.
pub(super) fn wrap(s: &str, max: f32) -> Vec<std::ops::Range<usize>> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut width = 0.;
    let mut word_start = None;
    for (at, ch) in s.char_indices() {
        if ch == '\n' {
            lines.push(start..at);
            start = at + 1;
            width = 0.;
            word_start = None;
            continue;
        }
        let n = if ch.is_ascii() {
            0.59
        } else if (0x3000..=0xd7ff).contains(&(ch as u32)) || ch as u32 > 0xffff {
            1.
        } else {
            0.68
        };
        if at > start && width + n > max && !ch.is_ascii_whitespace() {
            // CJK and words wider than the field can break at a character.
            let (end, used) = word_start.take().filter(|_| ch.is_ascii_graphic()).unwrap_or((at, width));
            lines.push(start..end);
            start = end;
            width -= used;
        }
        width += n;
        if ch.is_whitespace() || !ch.is_ascii() {
            word_start = Some((at + ch.len_utf8(), width));
        }
    }
    lines.push(start..s.len());
    lines
}

#[test]
fn wrap_brief_in_both_languages() {
    let s = "Build a planet\n星球🌍轨道战斗";
    let lines = wrap(s, 4.5);
    let text = lines.iter().map(|r| &s[r.clone()]).collect::<Vec<_>>();
    assert_eq!(text, ["Build a ", "planet", "星球🌍轨", "道战斗"]);
    let long = "Nova abcdefghijkl";
    let pieces = wrap(long, 4.5).into_iter().map(|r| &long[r]).collect::<Vec<_>>();
    assert_eq!(pieces, ["Nova ", "abcdefg", "hijkl"]);
    assert_eq!(pieces.concat(), long);
}

impl Nova {
    fn brief_box(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let ideas = crate::starter::ideas();
        if self.design.refs.is_empty()
            && self.design.text.is_empty()
            && self.composing.is_empty()
            && !self.typing
        {
            let (topic, a, b) = ideas[self.design.idea % ideas.len()];
            // Long localized examples get the full field width instead of
            // ellipsizing both sentences at the right edge.
            let mut lines = v_flex().gap(5.);
            for sentence in [a, b] {
                for part in wrap(sentence, (w - 47.) / 15.) {
                    lines = lines.child(txt(sentence[part].trim(), 15., 0x9ca5be, 450));
                }
            }
            let ghost = v_flex()
                .w(w)
                .h(h)
                .p(21.)
                .rounded(15.)
                .gap(14.)
                .bg(Color::rgba_u8(8, 11, 24, 0.73))
                .border_1()
                .border_color(c(0x383d54))
                .child(row().gap(7.).child(ico(SPARK, 16., 0xab9adf)).child(txt(
                    tr_format!("灵感示例   /   {0}", "Try an idea   /   {0}", topic),
                    12.,
                    0xb4a4e5,
                    550,
                )))
                .child(lines)
                .child(div().flex_1())
                .child(
                    div()
                        .w_full()
                        .h(34.)
                        .flex_shrink_0()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .child(action(
                            subtle(row().h(32.).px(7.)).child(ico(ROTATE, 14., MUTED)).child(txt(
                                tr("换个灵感", "Another idea"),
                                12.,
                                MUTED,
                                500,
                            )),
                            v,
                            "shuffle",
                            move |s| {
                                s.design.idea = (s.design.idea + 1) % ideas.len();
                                Ok(())
                            },
                        ))
                        .child(action(
                            chip(121., 32., 0x25243d)
                                .child(ico("M5 5h14M5 10h10M5 15h5M17 13v8M13 17h8", 15., LILAC))
                                .child(txt(tr("使用示例", "Use idea"), 12., 0xd3c6ff, 550)),
                            v,
                            "example",
                            move |s| {
                                s.design.replace(&s.lib, format!("{a}\n{b}"), true)?;
                                s.typing = true;
                                Ok(())
                            },
                        )),
                );
            return action(ghost, v, "brief", |s| {
                s.typing = true;
                s.design.editing = true;
                Ok(())
            });
        }
        let mut content = self.design.text.clone();
        if self.typing {
            content.insert_str(self.design.caret, &format!("{}│", self.composing));
        }
        let hint = self.design.text.is_empty() && self.composing.is_empty();
        if hint {
            content.push_str(tr(
                " 从一句话开始，写下你的游戏构想…",
                " Start with a sentence about your game…",
            ));
        }
        let cols = (w - 48.) / 16.;
        let lines = wrap(&content, cols);
        let visible = ((h - 36.) / 26.).floor() as usize;
        let offset = if self.typing {
            let caret = self.design.caret + self.composing.len();
            lines.partition_point(|line| line.start <= caret).saturating_sub(visible)
        } else {
            self.design.scroll
        };
        let mut input = v_flex()
            .w(w)
            .h(h)
            .p(18.)
            .gap(0.)
            .rounded(15.)
            .bg(Color::rgba_u8(10, 12, 25, 0.77))
            .border_1()
            .border_color(c(if self.typing { 0xab97ff } else { 0x454966 }))
            .overflow_hidden();
        for line in lines.iter().skip(offset).take(visible) {
            input = input.child(div().w_full().h(26.).flex_shrink_0().child(txt(
                &content[line.clone()],
                16.,
                if hint {
                    MUTED
                } else if self.select_all {
                    LILAC
                } else {
                    INK
                },
                450,
            )));
        }
        let state = v.clone();
        let limit = lines.len().saturating_sub(visible);
        action(
            input.on_scroll_wheel(move |e, _, app| {
                state.update(app, |s, cx| {
                    s.typing = false;
                    s.design.scroll = if e.delta_y > 0. {
                        (s.design.scroll + 1).min(limit)
                    } else {
                        s.design.scroll.saturating_sub(1)
                    };
                    cx.notify()
                });
                true
            }),
            v,
            "brief",
            |s| {
                s.typing = true;
                s.design.editing = true;
                Ok(())
            },
        )
    }
    fn tasks(&self, v: &Entity<Self>, width: f32, height: f32, compact: bool) -> Div {
        let plan = self.design.plan.as_ref().unwrap();
        let inner = width - 48.;
        let show_tuning = compact
            && matches!(plan.game.as_ref(), Some(crate::play::Game::Script {program}) if !program.parameters.is_empty());
        let mut panel = glass(v_flex().w(width).h(height).p(23.).gap(14.), 0.94).child(
            row()
                .w(inner)
                .justify_between()
                .child(txt(
                    short(&plan.title, ((inner - if show_tuning { 250. } else { 136. }) / 24.) as usize),
                    24.,
                    INK,
                    700,
                ))
                .when(show_tuning, |d| {
                    d.child(menu(
                        chip(117., 32., ACTIVE).child(ico(SLIDERS, 15., LILAC)).child(txt(
                            tr("调玩法", "Tune game"),
                            13.,
                            INK,
                            600,
                        )),
                        v,
                        "open-tuning",
                        Menu::Tuning,
                    ))
                })
                .child(action(
                    chip(106., 32., FIELD).child(txt(tr("修改整体描述", "Edit brief"), 12., INK, 550)),
                    v,
                    "edit-brief",
                    |s| {
                        s.design.editing = true;
                        s.typing = true;
                        Ok(())
                    },
                )),
        );
        for line in wrap(&plan.pitch, inner / 14. - 2.).into_iter().take(2) {
            panel = panel.child(txt(&plan.pitch[line], 14., 0xc9cbe1, 450))
        }
        let count = if height > 560. { 4 } else { 3 };
        let pages = plan.tasks.len().div_ceil(count);
        panel = panel.child(
            row()
                .w(inner)
                .justify_between()
                .child(
                    row()
                        .gap(14.)
                        .child(txt(
                            tr_format!("制作清单   ·   {0} 项", "Tasks   ·   {0}", plan.tasks.len()),
                            14.,
                            LILAC,
                            650,
                        ))
                        .child(action(
                            chip(112., 33., PRIMARY).child(ico(PHOTO, 16., INK)).child(txt(
                                tr("生成美术", "Generate art"),
                                13.,
                                INK,
                                630,
                            )),
                            v,
                            "art-plan",
                            Nova::show_art,
                        ))
                        .child(action(
                            chip(106., 33., FIELD).child(ico(ROUTE, 16., INK)).child(txt(
                                tr("调度制作", "Task queue"),
                                13.,
                                INK,
                                600,
                            )),
                            v,
                            "queue",
                            |s| {
                                s.show_dispatch(3);
                                Ok(())
                            },
                        )),
                )
                .child(
                    row()
                        .child(action(ico_btn("M14 6l-6 6 6 6"), v, "task-prev", |s| {
                            s.design.page = s.design.page.saturating_sub(1);
                            Ok(())
                        }))
                        .child(txt(format!("{} / {pages}", self.design.page + 1), 12., MUTED, 500))
                        .child(action(ico_btn("M10 6l6 6-6 6"), v, "task-next", move |s| {
                            s.design.page = (s.design.page + 1).min(pages - 1);
                            Ok(())
                        })),
                ),
        );
        for (i, t) in plan.tasks.iter().enumerate().skip(self.design.page * count).take(count) {
            let task: Task = t.clone();
            let (icon, kind) = match t.kind.as_str() {
                "battle" => (SWORD, tr("战斗脚本", "Battle script")),
                "model" => (CUBE, tr("3D 模型", "3D model")),
                _ => (PHOTO, tr("图像", "Image")),
            };
            let label = v_flex()
                .gap(6.)
                .w(inner - 108.)
                .child(row().child(txt(kind, 12., LILAC, 500)).child(txt(&t.name, 15., INK, 600)))
                .child(txt(&t.brief, 13., MUTED, 450));
            panel = panel.child(action(
                chip(inner, 78., FIELD)
                    .px(14.)
                    .rounded(12.)
                    .justify_between()
                    .child(ico(icon, 21., LILAC))
                    .child(label)
                    .child(ico("M9 5l7 7-7 7", 16., INK)),
                v,
                ("task", i),
                move |s| s.task(&task),
            ));
        }
        panel
    }
    pub(super) fn design_screen(&mut self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let narrow = w < 950.;
        let starter = self.design.refs.is_empty()
            && self.design.text.is_empty()
            && self.composing.is_empty()
            && !self.typing
            && self.design.editing;
        if starter && !narrow {
            let key = (self.design.idea, crate::design::preference(&self.lib), crate::i18n::resolved());
            if self.starter.as_ref().is_none_or(|p| p.key != key) {
                self.starter = crate::starter::Preview::new(key).ok();
            }
        } else {
            self.starter = None;
        }
        let width = if narrow { (w - 48.).max(600.) } else { (w * 0.57).clamp(618., 850.) };
        let height = (h - 177.).clamp(488., 620.);
        let left = if narrow { (w - width) * 0.5 } else { (w * 0.065).min(140.) };
        let y = if narrow && h > 1090. { h - height - 62. } else { 60. + (h - 90. - height) * 0.44 };
        let inner = width - 48.;
        let mut body = div()
            .size_full()
            .bg(c(BG))
            .child(backdrop(
                w,
                h,
                if self.design.editing {
                    None
                } else {
                    self.bound.get("background").and_then(|s| self.cache.get(s))
                },
            ))
            .child(pos(0., 0., w, h).bg(Color::rgba_u8(7, 10, 25, 0.35)))
            .child(pos(0., 0., w, 60.).bg(Color::rgba_u8(10, 11, 24, 0.76)))
            .child(self.bar(v, w));
        if let Some(item) =
            self.design.refs.get(self.design.preview_ref).filter(|_| self.design.editing || narrow)
        {
            let (cx, cy, maxw, maxh) = if narrow {
                (w * 0.5, 60. + (y - 60.) * 0.5, w - 80., (y - 100.).max(0.))
            } else {
                let x = left + width + 24.;
                ((w + x - 24.) * 0.5, y + height * 0.5, w - x - 24., height - 32.)
            };
            if maxh > 50. {
                let ph = maxh.min(maxw / item.ratio);
                let pw = ph * item.ratio;
                let photo = crate::art::Media::Photo(item.bytes.clone(), item.key, item.ratio);
                body = body.child(
                    glass(pos(cx - pw * 0.5 - 6., cy - ph * 0.5 - 6., pw + 12., ph + 12.), 0.85)
                        .rounded(14.)
                        .child(pos(5., 5., pw, ph).child(Art {
                            media: Some(photo),
                            camera: Camera::default(),
                            main: false,
                        })),
                );
            }
        } else if let Some(preview) = &self.starter {
            let right = left + width + 26.;
            let pw = (w - right - 25.).min(560.);
            let ph = pw * 9. / 16.;
            let card =
                glass(pos((w + right - 25. - pw) * 0.5, y + (height - ph - 99.) * 0.5, pw, ph + 99.), 0.95)
                    .child(
                        pos(15., 13., pw - 30., 24.)
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(row().child(div().size(7.).rounded_full().bg(c(0x60eec6))).child(txt(
                                short(&preview.title, 24),
                                15.,
                                INK,
                                630,
                            )))
                            .child(txt(if preview.is3d { "3D" } else { "2D" }, 12., LILAC, 650)),
                    )
                    .child(program_ui::game_frame(
                        &preview.game,
                        preview.media.clone(),
                        Rect::xywh(1., 48., pw - 4., ph),
                    ))
                    .child(
                        pos(14., ph + 61., pw - 28., 24.)
                            .flex_row()
                            .items_center()
                            .gap(8.)
                            .child(ico(PLAY, 15., LILAC))
                            .child(txt(&preview.goal, 13., INK, 500)),
                    );
            body = body.child(action(card, v, "play-idea", Nova::try_idea));
        } else if !narrow && self.design.flat && self.design.text.is_empty() {
            let side = (w - width - left - 24.).min(h * 0.65);
            body = body.child(pos(w - side - 10., (h - side) * 0.42, side, side).child(Art {
                media: Some(super::combat_ui::builtin_sprite(false)),
                camera: Camera { zoom: 0.86, ..Default::default() },
                main: true,
            }));
        } else if let Some(visual) = self.cache.get(&self.current).filter(|m| {
            !narrow
                && self.design.text.is_empty()
                && matches!(m, crate::art::Media::Model(_) | crate::art::Media::Imported(_))
        }) {
            let side = (w - width - left - 24.).min(h * 0.65);
            body = body.child(pos(w - side - 10., (h - side) * 0.42, side, side).child(Art {
                media: Some(visual.clone()),
                camera: Camera { zoom: 0.92, ..Default::default() },
                main: true,
            }));
        }
        if !narrow
            && !self.design.editing
            && let Some(game) = self.design.plan.as_ref().and_then(|p| p.game.as_ref())
        {
            let x = left + width + 32.;
            let pw = (w - x - 32.).min(605.);
            body = body.child(self.preview(v, game, Rect::xywh((w + x - 32. - pw) * 0.5, y, pw, height)));
        }
        let panel = if self.design.plan.is_some() && !self.design.editing {
            self.tasks(v, width, height, narrow || w - left - width - 64. < 325.)
        } else {
            let edit = glass(v_flex().w(width).h(height).p(23.).gap(14.), 0.91)
                .child(
                    row()
                        .w(inner)
                        .h(31.)
                        .justify_between()
                        .child(row().child(ico(BOOK, 19., LILAC)).child(txt(
                            tr("游戏设计", "Design"),
                            15.,
                            LILAC,
                            600,
                        )))
                        .child(row().gap(3.).children(["auto", "2D", "3D"].into_iter().map(|name| {
                            action(
                                chip(
                                    70.,
                                    30.,
                                    if crate::design::preference(&self.lib) == name {
                                        ACTIVE
                                    } else {
                                        FIELD
                                    },
                                )
                                .child(ico(
                                    match name {
                                        "auto" => SPARK,
                                        "2D" => PHOTO,
                                        _ => CUBE,
                                    },
                                    15.,
                                    INK,
                                ))
                                .child(txt(
                                    if name == "auto" { tr("自动", "Auto") } else { name },
                                    13.,
                                    INK,
                                    550,
                                )),
                                v,
                                name,
                                move |s| {
                                    crate::design::change_dimension(&s.lib, name)?;
                                    s.design.flat = crate::design::flat(&s.lib);
                                    s.design.plan = crate::design::read_plan(&s.lib, &s.design.text);
                                    Ok(())
                                },
                            )
                        }))),
                )
                .child(txt(tr("你想做一款什么样的游戏？", "What game do you want to make?"), 29., INK, 700))
                .child(txt(
                    tr(
                        "写一句话，或粘贴游戏截图、视频。Nova 会设计玩法和场景。",
                        "Add a sentence, a screenshot or a video. Nova designs the gameplay and scene.",
                    ),
                    14.,
                    0xbfc2d9,
                    450,
                ))
                .child(self.brief_box(
                    v,
                    inner,
                    height - 240. - if self.design.refs.is_empty() { 0. } else { 72. },
                ))
                .when(!self.design.refs.is_empty(), |edit| {
                    let mut strip = row().w(inner).h(58.).gap(8.);
                    for (index, reference) in self.design.refs.iter().enumerate() {
                        let name = reference.item.id.clone();
                        let pic = crate::art::Media::Photo(
                            reference.bytes.clone(),
                            reference.key,
                            reference.ratio,
                        );
                        let label = if reference.item.video {
                            tr_format!("视频 · {0}帧", "Video · {0}", reference.item.frames)
                        } else {
                            tr("图片", "Image").into()
                        };
                        strip = strip.child(
                            chip(133., 52., FIELD)
                                .gap(5.)
                                .child(action(
                                    div().w(42.).h(42.).child(Art {
                                        media: Some(pic),
                                        camera: Camera::default(),
                                        main: false,
                                    }),
                                    v,
                                    ("preview-ref", index),
                                    move |s| {
                                        s.design.preview_ref = index;
                                        Ok(())
                                    },
                                ))
                                .child(txt(label, 11., INK, 540))
                                .child(action(
                                    subtle(row().w(18.).h(28.)).child(ico(CLOSE, 14., MUTED)),
                                    v,
                                    format!("remove-{name}"),
                                    move |s| s.remove_ref(&name),
                                )),
                        );
                    }
                    edit.child(strip)
                })
                .child(
                    row()
                        .w(inner)
                        .justify_between()
                        .child(txt(
                            if self.design.text.is_empty() {
                                if !cfg!(target_os = "macos") {
                                    tr(
                                        "Enter 换行      /      Ctrl + Enter 生成游戏",
                                        "Enter for a new line      /      Ctrl + Enter to generate game",
                                    )
                                } else {
                                    tr(
                                        "Enter 换行      /      Cmd + Enter 生成游戏",
                                        "Enter for a new line      /      Cmd + Enter to generate game",
                                    )
                                }
                            } else {
                                tr("已保存到项目  ·  game.md", "Saved to project  ·  game.md")
                            },
                            12.,
                            MUTED,
                            450,
                        ))
                        .child(txt(
                            format!("{} / 5000", self.design.text.chars().count()),
                            12.,
                            MUTED,
                            450,
                        )),
                );
            edit.child(
                row()
                    .w(inner)
                    .justify_between()
                    .child(if self.design.plan.is_some() {
                        action(
                            subtle(row().h(38.).px(9.)).child(txt(
                                tr("返回制作清单", "Back to tasks"),
                                13.,
                                MUTED,
                                550,
                            )),
                            v,
                            "manual",
                            |s| {
                                s.design.editing = false;
                                Ok(())
                            },
                        )
                    } else {
                        action(
                            subtle(row().px(6.).h(36.))
                                .child(ico(PHOTO, 16., LILAC))
                                .child(txt(tr("粘贴图片或视频", "Paste image or video"), 13., INK, 550))
                                .child(txt(
                                    if cfg!(target_os = "macos") { "Cmd V" } else { "Ctrl V" },
                                    11.,
                                    MUTED,
                                    500,
                                )),
                            v,
                            "paste-visual",
                            Nova::paste_brief,
                        )
                    })
                    .child(action(
                        chip(174., 40., PRIMARY)
                            .child(ico(if starter { PLAY } else { SPARK }, 17., INK))
                            .child(txt(
                                if self.busy.is_some() {
                                    tr("正在生成…", "Generating…")
                                } else if starter {
                                    tr("试玩并修改", "Play & edit")
                                } else {
                                    tr("AI 生成游戏", "Generate game")
                                },
                                14.,
                                INK,
                                650,
                            )),
                        v,
                        "split",
                        move |s| if starter { s.try_idea() } else { s.run(4) },
                    )),
            )
        };
        body.child(pos(left, y, width, height).child(panel))
    }
}
