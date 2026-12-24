use super::*;
use crate::design::Task;
pub(super) const ARENA: &[u8] = include_bytes!("../assets/arena.png");
pub(super) fn sky(w: f32, h: f32) -> Div {
    backdrop(w, h, None)
}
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
fn wrap(s: &str, max: f32) -> Vec<std::ops::Range<usize>> {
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
        let n = if ch.is_ascii() { 0.59 } else { 1. };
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
        let ideas: [(&str, &str, &str); 4] = [
            (
                tr("轨道守卫", "Orbital Guard"),
                tr(
                    "我想驾驶一架小飞船，守住星球上空的最后一座灯塔。",
                    "I pilot a small ship guarding the last beacon above the planet.",
                ),
                tr(
                    "敌舰轮番逼近，我要在开火、蓄能和撑起护盾之间做选择。",
                    "As each fleet closes in, I can fire, charge up or raise my shields.",
                ),
            ),
            (
                tr("云端邮局", "Sky Mail"),
                tr(
                    "做一款慢节奏的飞行游戏，玩家给漂浮的小岛送信。",
                    "A slow-paced flying game about delivering mail to floating islands.",
                ),
                tr(
                    "每封回信都会改变航线，最后能拼出一张会唱歌的地图。",
                    "Each reply changes my route until the paths form a singing map.",
                ),
            ),
            (
                tr("深海回声", "Deep Echoes"),
                tr(
                    "我想让玩家驾驶潜水艇，在黑暗的海沟里寻找失联的船队。",
                    "Pilot a submarine into a dark trench to find a missing fleet.",
                ),
                tr(
                    "声呐能照亮残骸，也会惊醒藏在礁石后的巨兽。",
                    "Sonar reveals wrecks, but it also wakes the beasts behind the reef.",
                ),
            ),
            (
                tr("森林夜班车", "Midnight Tram"),
                tr(
                    "玩家开着末班电车穿过森林，乘客都是迷路的小动物。",
                    "Drive the last tram through a forest full of lost animals.",
                ),
                tr(
                    "听它们讲故事，猜出正确的车站，天亮前把大家送回家。",
                    "Listen to their stories to find each stop and get them home by dawn.",
                ),
            ),
        ];
        if self.design.text.is_empty() && self.composing.is_empty() && !self.typing {
            let (topic, a, b) = ideas[self.design.idea % ideas.len()];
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
                    tr_format!("灵感示例   /   {topic}", "Try an idea   /   {topic}"),
                    12.,
                    0xb4a4e5,
                    550,
                )))
                .child(v_flex().gap(7.).child(txt(a, 15., 0x9ca5be, 450)).child(txt(b, 15., 0x9ca5be, 450)))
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
                            chip(108., 32., 0x25243d)
                                .child(txt(tr("使用示例", "Use idea"), 12., 0xd3c6ff, 550))
                                .child(ico("M6 18L18 6M7 6h11v11", 14., LILAC)),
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
    fn tasks(&self, v: &Entity<Self>, width: f32, height: f32) -> Div {
        let plan = self.design.plan.as_ref().unwrap();
        let inner = width - 48.;
        let mut panel = glass(v_flex().w(width).h(height).p(23.).gap(14.), 0.94).child(
            row()
                .w(inner)
                .justify_between()
                .child(div().max_w(inner - 120.).child(txt(&plan.title, 24., INK, 700)))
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
                            tr_format!("制作清单   ·   {} 项", "Tasks   ·   {}", plan.tasks.len()),
                            14.,
                            LILAC,
                            650,
                        ))
                        .child(action(
                            chip(114., 33., PRIMARY).child(ico(ROUTE, 16., INK)).child(txt(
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
    pub(super) fn design_screen(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let width = (w * 0.57).clamp(618., 850.);
        let height = (h - 177.).clamp(488., 620.);
        let y = 60. + (h - 90. - height) * 0.44;
        let left = (w * 0.065).min(140.);
        let inner = width - 48.;
        let mut body = div()
            .size_full()
            .bg(c(BG))
            .child(sky(w, h))
            .child(pos(0., 0., w, h).bg(Color::rgba_u8(7, 10, 25, 0.35)))
            .child(pos(0., 0., w, 60.).bg(Color::rgba_u8(10, 11, 24, 0.76)))
            .child(self.bar(v, w));
        if self.design.flat {
            let side = (w - width - left - 24.).min(h * 0.65);
            body = body.child(pos(w - side - 10., (h - side) * 0.42, side, side).child(Art {
                media: Some(super::combat_ui::builtin_sprite(false)),
                camera: Camera { zoom: 0.86, ..Default::default() },
                main: true,
            }));
        } else if let Some(visual) = self
            .cache
            .get(&self.current)
            .filter(|m| matches!(m, crate::art::Media::Model(_) | crate::art::Media::Imported(_)))
        {
            let side = (w - width - left - 24.).min(h * 0.65);
            body = body.child(pos(w - side - 10., (h - side) * 0.42, side, side).child(Art {
                media: Some(visual.clone()),
                camera: Camera { zoom: 0.92, ..Default::default() },
                main: true,
            }));
        }
        let panel = if self.design.plan.is_some() && !self.design.editing {
            self.tasks(v, width, height)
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
                        .child(row().gap(3.).children([true, false].into_iter().map(|flat| {
                            let name = if flat { "2D" } else { "3D" };
                            action(
                                chip(70., 30., if self.design.flat == flat { ACTIVE } else { FIELD })
                                    .child(ico(if flat { PHOTO } else { CUBE }, 15., INK))
                                    .child(txt(name, 13., INK, 550)),
                                v,
                                name,
                                move |s| {
                                    crate::design::change_dimension(&s.lib, name)?;
                                    s.design.flat = flat;
                                    s.design.plan = crate::design::read_plan(&s.lib, &s.design.text);
                                    Ok(())
                                },
                            )
                        }))),
                )
                .child(txt(tr("你想做一款什么样的游戏？", "What game do you want to make?"), 29., INK, 700))
                .child(txt(
                    tr(
                        "写下你的想法，工坊会把它拆成可以逐项制作的任务。",
                        "Describe your idea and OP Nova will break it down into tasks.",
                    ),
                    14.,
                    0xbfc2d9,
                    450,
                ))
                .child(self.brief_box(v, inner, height - 240.))
                .child(
                    row()
                        .w(inner)
                        .justify_between()
                        .child(txt(
                            if self.design.text.is_empty() {
                                if !cfg!(target_os = "macos") {
                                    tr(
                                        "Enter 换行      /      Ctrl + Enter 拆分任务",
                                        "Enter for a new line      /      Ctrl + Enter to create tasks",
                                    )
                                } else {
                                    tr(
                                        "Enter 换行      /      Cmd + Enter 拆分任务",
                                        "Enter for a new line      /      Cmd + Enter to create tasks",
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
                    .child(action(
                        subtle(row().h(38.).px(9.)).child(txt(
                            if self.design.plan.is_some() { tr("返回制作清单", "Back to tasks") } else { tr("手动拆分", "Plan manually") },
                            13.,
                            MUTED,
                            550,
                        )),
                        v,
                        "manual",
                        |s| {
                            if s.design.plan.is_some() {
                                s.design.editing = false;
                                return Ok(());
                            }
                            anyhow::ensure!(!s.design.text.trim().is_empty(), tr("先写下游戏的整体描述", "Describe your game first"));
                            let plan = crate::design::Plan {
                                title: tr("我的游戏", "My Game").into(),
                                pitch: short(&s.design.text.replace('\n', " "), 100),
                                tasks: [
                                    ("image", tr("设计场景", "Design the scene"), tr("按整体设定设计主场景背景，预留角色和交互空间。", "Design a backdrop that fits the brief. Leave room for characters and interactions.")),
                                    if s.design.flat {
                                        ("image", tr("绘制角色", "Draw the player"), tr("按整体设定绘制透明背景的 2D 角色精灵。", "Draw a 2D player sprite on a transparent background using the game brief."))
                                    } else {
                                        ("model", tr("制作主角", "Model the player"), tr("按整体设定制作可编辑的主角模型。", "Create an editable model of the main character using the game brief."))
                                    },
                                    (
                                        "battle",
                                        tr("设计战斗", "Design combat"),
                                        tr("根据设定设计技能、敌人行为与波次，确保可以通关。", "Design skills and enemy waves that fit the brief and can be beaten."),
                                    ),
                                ]
                                .iter()
                                .map(|(k, n, b)| Task {
                                    kind: k.to_string(),
                                    name: n.to_string(),
                                    brief: b.to_string(),
                                })
                                .collect(),
                            };
                            crate::design::publish(&s.lib, &s.design.text, &plan)?;
                            s.design.plan = Some(plan);
                            s.design.editing = false;
                            s.design_ready = true;
                            Ok(())
                        },
                    ))
                    .child(action(
                        chip(161., 40., PRIMARY).child(ico(SPARK, 17., INK)).child(txt(
                            if self.busy.is_some() { tr("正在拆分…", "Planning…") } else { tr("AI 拆分制作任务", "Plan with AI") },
                            14.,
                            INK,
                            650,
                        )),
                        v,
                        "split",
                        |s| s.run(4),
                    )),
            )
        };
        body.child(pos(left, y, width, height).child(panel))
    }
}
