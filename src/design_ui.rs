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
            crate::art::draw_cached_image(p, r, *id, data);
        } else {
            crate::art::draw_cached_image(p, r, 0xfe7722, ARENA);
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
        let wide = (0x3000..=0xd7ff).contains(&(ch as u32)) || ch as u32 > 0xffff;
        let n = if ch.is_ascii() {
            0.59
        } else if wide {
            1.
        } else {
            0.68
        };
        if at > start && width + n > max && !ch.is_ascii_whitespace() {
            // CJK and words wider than the field can break at a character.
            let (end, used) = word_start.take().filter(|_| !wide).unwrap_or((at, width));
            lines.push(start..end);
            start = end;
            width -= used;
        }
        width += n;
        if ch.is_whitespace() || wide {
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
    let words = "Игра в мире";
    let lines = wrap(words, 5.2);
    assert_eq!(&words[lines[0].clone()], "Игра в ");
}

impl Nova {
    fn brief_box(&self, v: &Entity<Self>, w: f32, h: f32, win: &Window) -> Div {
        let ideas = crate::starter::ideas();
        if self.design.refs.is_empty()
            && self.design.text.is_empty()
            && self.composing.is_empty()
            && !self.typing
        {
            let (topic, a, b) = ideas[self.design.idea % ideas.len()];
            // Long localized examples get the full field width instead of
            // ellipsizing both sentences at the right edge.
            let mut lines = v_flex().gap(if h < 245. { 2. } else { 5. });
            let hint = |s: &str| txt(s, 15., 0x9ca5be, 450).measured();
            for sentence in [a, b] {
                let whole = hint(sentence);
                if whole.natural_width(win) <= w - 47. {
                    lines = lines.child(whole);
                } else {
                    for part in wrap(sentence, (w - 47.) / 15.) {
                        lines = lines.child(hint(sentence[part].trim()));
                    }
                }
            }
            let ghost = v_flex()
                .w(w)
                .h(h)
                .p(if h < 245. { 16. } else { 21. })
                .rounded(15.)
                .gap(if h < 245. { 10. } else { 14. })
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
                            controls::button(tr("换个灵感", "Another idea"), ROTATE, Tone::Quiet),
                            v,
                            "shuffle",
                            move |s| {
                                s.design.idea = (s.design.idea + 1) % ideas.len();
                                Ok(())
                            },
                        ))
                        .child(action(
                            controls::button(
                                tr("使用示例", "Use idea"),
                                "M5 5h14M5 10h10M5 15h5M17 13v8M13 17h8",
                                Tone::Accent,
                            ),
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
    fn tasks(&self, v: &Entity<Self>, width: f32, height: f32, compact: bool, win: &Window) -> Div {
        let plan = self.design.plan.as_ref().unwrap();
        let inner = width - 48.;
        let can_try = matches!(plan.game, Some(crate::play::Game::Script { .. })) || self.draft_pending;
        let show_tuning = compact
            && !self.draft_pending
            && matches!(plan.game.as_ref(), Some(crate::play::Game::Script {program}) if !program.parameters.is_empty());
        let edit = controls::fit(win, 124., tr("修改整体描述", "Edit brief"), "", Tone::Quiet);
        let actions = row()
            .gap(7.)
            .child(action(edit, v, "edit-brief", |s| {
                s.design.editing = true;
                s.typing = true;
                Ok(())
            }))
            .when(show_tuning, |d| {
                d.child(menu(
                    controls::fit(win, 130., tr("调玩法", "Tune game"), SLIDERS, Tone::Secondary),
                    v,
                    "open-tuning",
                    Menu::Tuning,
                ))
            })
            .when(can_try, |d| {
                let text = if self.draft_pending {
                    tr("继续试改", "Resume draft")
                } else {
                    tr("试改", "Try changes")
                };
                d.child(action(
                    controls::fit(win, 146., text, SPARK, Tone::Accent),
                    v,
                    "open-trial",
                    Nova::open_trial,
                ))
            });
        let header = row()
            .w(inner)
            .h(30.)
            .justify_between()
            .child(div().flex_1().overflow_hidden().child(txt(&plan.title, 21., INK, 670)))
            .child(actions);
        let mut pitch = v_flex().gap(2.);
        let lines = wrap(&plan.pitch, inner / 14. - 2.);
        for line in lines.iter().take(2) {
            pitch = pitch.child(div().h(19.).child(txt(&plan.pitch[line.clone()], 14., 0xc9cbe1, 450)));
        }
        // Keep the list in the card even with a two-line pitch, and clamp the page after a resize.
        let list_h = height - 48. - 3. * 12. - 30. - 30. - if lines.len() > 1 { 40. } else { 19. };
        let count = ((list_h + 7.) / 67.).floor().clamp(3., 7.) as usize;
        let pages = plan.tasks.len().div_ceil(count).max(1);
        let page = self.design.page.min(pages - 1);
        let mut tools = row()
            .gap(7.)
            .child(action(
                controls::fit(win, 142., tr("调度制作", "Task queue"), ROUTE, Tone::Secondary),
                v,
                "queue",
                |s| {
                    s.show_dispatch(3);
                    Ok(())
                },
            ))
            .child(action(
                controls::fit(win, 154., tr("生成美术", "Generate art"), PHOTO, Tone::Primary),
                v,
                "art-plan",
                Nova::show_art,
            ));
        if pages > 1 {
            tools = tools
                .child(controls::divider().mx(3.))
                .child(action(ico_btn("M14 6l-6 6 6 6"), v, "task-prev", move |s| {
                    s.design.page = page.saturating_sub(1);
                    Ok(())
                }))
                .child(txt(format!("{} / {pages}", page + 1), 12., MUTED, 500).measured())
                .child(action(ico_btn("M10 6l6 6-6 6"), v, "task-next", move |s| {
                    s.design.page = (page + 1).min(pages - 1);
                    Ok(())
                }));
        }
        let heading = row()
            .h(30.)
            .w(inner)
            .justify_between()
            .child(div().flex_1().overflow_hidden().child(txt(
                tr_format!("制作清单   ·   {0} 项", "Tasks   ·   {0}", plan.tasks.len()),
                13.,
                LILAC,
                600,
            )))
            .child(tools);
        let mut list = v_flex().gap(7.);
        for (i, t) in plan.tasks.iter().enumerate().skip(page * count).take(count) {
            let task: Task = t.clone();
            let (icon, kind, tint) = match t.kind.as_str() {
                "battle" => (SWORD, tr("战斗脚本", "Battle script"), 0xf6b38e),
                "model" => (CUBE, tr("3D 模型", "3D model"), 0x92c8ff),
                _ => (PHOTO, tr("图像", "Image"), LILAC),
            };
            let label = v_flex()
                .gap(4.)
                .w(inner - 88.)
                .child(
                    row().child(txt(&t.name, 14., INK, 590)).child(txt(kind, 11.5, tint, 500).measured()),
                )
                .child(txt(&t.brief, 12.5, MUTED, 450));
            list = list.child(action(
                row()
                    .w(inner)
                    .h(60.)
                    .px(12.)
                    .rounded(9.)
                    .bg(Color::rgba_u8(132, 146, 205, 0.09))
                    .hover(|h| h.bg(Color::rgba_u8(146, 157, 227, 0.17)))
                    .justify_between()
                    .child(ico(icon, 17., tint))
                    .child(label)
                    .child(ico("M9 5l7 7-7 7", 14., MUTED)),
                v,
                ("task", i),
                move |s| s.task(&task),
            ));
        }
        glass(v_flex().id("task-list").w(width).max_h(height).p(23.).gap(12.), 0.94)
            .child(header)
            .child(pitch)
            .child(heading)
            .child(list)
    }
    fn dimension_tabs(&self, v: &Entity<Self>) -> jian_kit::SegmentedControl {
        use jian_kit::{Density, SegmentItem, SegmentedControl, Theme};
        const MODES: [&str; 3] = ["auto", "2D", "3D"];
        let selected = MODES.iter().position(|&m| m == self.design.requested).unwrap_or(0);
        let state = v.clone();
        let theme = Theme {
            surface_elevated: c(0x0c0e1a),
            surface_hover: c(0x242638),
            accent: c(0x403568),
            accent_foreground: c(0xffffff),
            text_primary: c(0xb8bdd6),
            border: c(0x33364c),
            focus_ring: c(0x9882e6),
            radius_md: 10.,
            radius_sm: 6.,
            ..Theme::dark(Density::Default)
        };
        SegmentedControl::new(
            "dimension",
            tr("游戏设计", "Design"),
            vec![
                SegmentItem::new("auto", tr("自动", "Auto")),
                SegmentItem::new("2D", "2D"),
                SegmentItem::new("3D", "3D"),
            ],
            selected,
        )
        .icon("auto", SPARK)
        .icon("2D", PHOTO)
        .icon("3D", CUBE)
        .min_item_width(74.)
        .spacing(3., 4.)
        .theme(theme)
        .focus_handle(&self.dimension_focus)
        .disabled(self.busy.is_some() || !self.composing.is_empty())
        .on_change(move |index, _, app| {
            state.update(app, |s, cx| {
                let requested = MODES[index];
                let result = crate::design::change_dimension(&s.lib, requested);
                if result.is_ok() {
                    s.design.requested = requested;
                    s.design.flat = crate::design::resolve_flat(&s.lib, requested);
                    s.design.plan = crate::design::read_plan(&s.lib, &s.design.text);
                    s.typing = false;
                    s.select_all = false;
                    s.menu = None;
                }
                s.report(result);
                cx.notify()
            })
        })
    }
    pub(super) fn design_screen(&mut self, v: &Entity<Self>, w: f32, h: f32, win: &Window) -> Div {
        let narrow = w < 950.;
        let starter = self.design.refs.is_empty()
            && self.design.text.is_empty()
            && self.composing.is_empty()
            && self.design.editing;
        if starter && !narrow {
            let key = (self.design.idea, self.design.requested, crate::i18n::resolved());
            if self.starter.as_ref().is_none_or(|p| p.key != key) {
                self.starter = crate::starter::Preview::new(key).ok();
            }
        } else {
            self.starter = None;
        }
        let width = if narrow { (w - 48.).max(600.) } else { (w * 0.57).clamp(618., 850.) };
        let height = if starter { (h - 208.).clamp(488., 536.) } else { (h - 177.).clamp(488., 620.) };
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
            .child(pos(0., 0., w, 50.).bg(Color::rgba_u8(10, 11, 24, 0.76)))
            .child(self.bar(v, w, win));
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
            self.tasks(v, width, height, narrow || w - left - width - 64. < 325., win)
        } else {
            let title = tr("你想做一款什么样的游戏？", "What game do you want to make?");
            let title_width = txt(title, 25., INK, 650).natural_width(win);
            let title_size = (25. * (inner - 2.) / title_width).clamp(21., 25.).floor();
            let help = tr(
                "写一句话，或粘贴游戏截图、视频。Nova 会设计玩法和场景。",
                "Add a sentence, a screenshot or a video. Nova designs the gameplay and scene.",
            );
            let copy = |s: &str| txt(s, 14., 0xbfc2d9, 450).measured();
            let mut lines = v_flex().w(inner).gap(2.);
            let mut help_h = 19.;
            if copy(help).natural_width(win) > inner - 2.
                && let Some((at, sep)) = help
                    .char_indices()
                    .filter(|(_, ch)| ch.is_whitespace() || "。、".contains(*ch))
                    .min_by_key(|(at, ch)| {
                        let sentence = *ch == '。' || help[..*at].ends_with(['.', '।']);
                        (!sentence, at.abs_diff(help.len() / 2))
                    })
            {
                let (first, second) = help.split_at(at + sep.len_utf8());
                lines = lines.child(copy(first.trim_end())).child(copy(second.trim_start()));
                help_h = 40.;
            } else {
                lines = lines.child(copy(help));
            }
            // Reserve the full header, footer, insets and gaps even when a
            // translated example pushes the flexible editor to its minimum.
            let fixed = 48. + 5. * 14. + 42. + 34. + help_h + 17. + controls::MAIN;
            let field_h = height - fixed - if self.design.refs.is_empty() { 0. } else { 72. };
            let caption = if self.busy.is_some() {
                tr("正在生成…", "Generating…")
            } else if starter {
                tr("试玩并修改", "Play & edit")
            } else {
                tr("AI 生成游戏", "Generate game")
            };
            let cta = if starter {
                controls::shortcut(win, inner - 263., caption, PLAY, Tone::Primary, "F5")
            } else {
                controls::fit(win, inner - 263., caption, SPARK, Tone::Primary)
            };
            let edit = glass(v_flex().id("design-card").w(width).h(height).p(23.).gap(14.), 0.91)
                .child(
                    row()
                        .w(inner)
                        .h(42.)
                        .flex_shrink_0()
                        .justify_between()
                        .child(row().child(ico(BOOK, 16., LILAC)).child(txt(
                            tr("游戏设计", "Design"),
                            14.,
                            LILAC,
                            600,
                        )))
                        .child(self.dimension_tabs(v)),
                )
                .child(row().h(34.).w(inner).child(txt(title, title_size, INK, 650).measured()))
                .child(lines.h(help_h))
                .child(self.brief_box(v, inner, field_h, win))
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
                        .h(17.)
                        .child(txt(
                            if starter {
                                tr("试玩会新建项目，不消耗 AI 额度", "Play creates a new project and uses no AI credits.")
                            } else if self.design.text.is_empty() {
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
                        ).measured())
                        .when(!starter, |line| line.child(txt(
                            format!("{} / 5000", self.design.text.chars().count()),
                            12.,
                            MUTED,
                            450,
                        ))),
                );
            edit.child(
                row()
                    .w(inner)
                    .justify_between()
                    .h(controls::MAIN)
                    .child(if self.design.plan.is_some() {
                        action(
                            controls::button(tr("返回制作清单", "Back to tasks"), "", Tone::Quiet),
                            v,
                            "manual",
                            |s| {
                                s.design.editing = false;
                                Ok(())
                            },
                        )
                    } else {
                        action(
                            controls::shortcut(
                                win,
                                250.,
                                tr("粘贴图片或视频", "Paste image or video"),
                                PHOTO,
                                Tone::Quiet,
                                if cfg!(target_os = "macos") { "Cmd V" } else { "Ctrl V" },
                            ),
                            v,
                            "paste-visual",
                            Nova::paste_brief,
                        )
                    })
                    .child(action(cta, v, "split", move |s| if starter { s.try_idea() } else { s.run(4) })),
            )
        };
        body.child(pos(left, y, width, height).flex_col().justify_center().child(panel))
    }
}
