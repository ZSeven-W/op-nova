//! Guided entry into the existing routing page. The editor for an individual
//! rule is shared with the advanced view so there is only one settings store.
use super::*;
use crate::setup::{self, Guide};

pub(in crate::ui) fn setup_button(v: &Entity<Nova>) -> Div {
    action(
        row()
            .h(35.)
            .px(13.)
            .rounded(10.)
            .bg(c(0x27223f))
            .border_1()
            .border_color(c(0x494164))
            .hover(|s| s.bg(c(0x332957)))
            .child(ico(SPARK, 16., LILAC))
            .child(txt(tr("配置 AI", "Set up AI"), 13., 0xe3dbff, 600).measured()),
        v,
        "routing",
        |s| {
            s.setup_home();
            Ok(())
        },
    )
}

fn label(s: impl Into<String>, size: f32, ink: u32, weight: u16) -> TextElement {
    txt(s, size, ink, weight).measured()
}
fn progress(review: bool) -> Div {
    let item = |step: u8, active: bool, caption: &str| {
        row()
            .gap(9.)
            .child(
                row()
                    .size(25.)
                    .rounded_full()
                    .justify_center()
                    .bg(c(if active { PRIMARY } else { 0x303244 }))
                    .child(label(step.to_string(), 12., if active { INK } else { MUTED }, 680)),
            )
            .child(label(caption, 13., if active { INK } else { MUTED }, 570))
    };
    row()
        .h(30.)
        .gap(15.)
        .child(item(1, !review, tr("检查工具", "Check tools")))
        .child(line(44.))
        .child(item(2, review, tr("确认分工", "Review assignments")))
}

fn plain_button(caption: &str) -> Div {
    subtle(row().px(11.).h(33.).justify_center()).child(label(caption, 13., LILAC, 590))
}

fn primary_button(caption: &str) -> Div {
    row()
        .gap(8.)
        .px(21.)
        .min_w(126.)
        .h(39.)
        .justify_center()
        .rounded(10.)
        .bg(c(PRIMARY))
        .hover(|s| s.bg(c(0x8763fa)))
        .child(label(caption, 14., INK, 640))
}

fn rescan(v: &Entity<Nova>, scanning: bool, primary: bool) -> Div {
    let caption =
        if scanning { tr("正在检测…", "Scanning…") } else { tr("重新检测", "Rescan") };
    let d = if primary {
        primary_button(caption)
    } else {
        subtle(row().h(34.).px(10.)).child(ico(ROTATE, 15., LILAC)).child(label(caption, 13., LILAC, 550))
    };
    if scanning {
        d.opacity(0.7)
    } else {
        action(d, v, "setup-rescan", |s| {
            s.scan_tools();
            Ok(())
        })
    }
}

impl Nova {
    pub(super) fn setup_view(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let guide = self.panel.guide.as_ref().expect("open setup");
        let intro = if guide.review {
            tr("每项任务会交给谁？", "Who handles each task?")
        } else if self.setup_checking() {
            tr("正在检测本机工具和模型", "Scanning local tools and models")
        } else if guide.ready(&self.panel.routes) {
            tr("已为你匹配本机工具", "Local tools matched")
        } else {
            tr("先连接一个 AI 工具", "Connect an AI tool")
        };
        let mut page = v_flex()
            .id("setup-view")
            .w(w)
            .h(h)
            .gap(14.)
            .child(progress(guide.review))
            .child(div().h(1.))
            .child(label(intro, 24., INK, 680));
        page = if guide.review {
            page.child(self.assignments_step(v, guide, w))
        } else {
            page.child(self.tools_step(v, guide, w))
        };
        let action_bar = row().w(w).h(42.).justify_between();
        let ready = guide.ready(&self.panel.routes);
        let footer = if guide.review {
            let back = action(plain_button(tr("上一步", "Previous step")), v, "setup-back", |s| {
                s.setup_review(false)
            });
            let finish = if self.setup_checking() {
                primary_button(tr("正在检测…", "Scanning…")).opacity(0.65)
            } else if ready {
                action(primary_button(tr("完成配置", "Finish setup")), v, "setup-done", Nova::finish_setup)
            } else {
                action(primary_button(tr("检查工具", "Check tools")), v, "setup-check", |s| {
                    s.setup_review(false)
                })
            };
            action_bar.child(back).child(finish)
        } else if !guide.has_eligible_tool(&self.settings) {
            action_bar
                .child(action(plain_button(tr("稍后再说", "Later")), v, "setup-later", |s| {
                    s.close_dispatch();
                    Ok(())
                }))
                .child(rescan(v, self.discovery.scanning(), true))
        } else {
            action_bar.child(rescan(v, self.discovery.scanning(), false)).child(action(
                primary_button(tr("下一步", "Next step")),
                v,
                "setup-next",
                |s| s.setup_review(true),
            ))
        };
        page.child(div().flex_1().min_h(0.)).child(line(w)).child(footer)
    }

    fn tools_step(&self, v: &Entity<Self>, guide: &Guide, w: f32) -> Div {
        let visual = guide.image.is_some();
        let caption = if visual {
            tr(
                "当前任务需要能读取图片的工具。检测不会发送图片或视频。",
                "This task needs image input. The check sends no images or videos.",
            )
        } else if guide.ready(&self.panel.routes) {
            tr(
                "确认已在工具中登录。检测不会发送你的创意或素材。",
                "Check that you’re signed in. Detection sends no brief or assets.",
            )
        } else if guide.has_eligible_tool(&self.settings) {
            tr(
                "启用已安装的工具，或检查任务分配规则。",
                "Enable an installed tool or check its routing rule.",
            )
        } else if guide.devices.iter().any(|d| d.status != "未安装") {
            tr("请启用工具或完成登录，然后重新检测。", "Enable the tool or sign in, then rescan.")
        } else {
            tr(
                "任选一种工具，按官方指南安装并登录，再点「重新检测」。",
                "Install one tool using its official guide, sign in, then rescan.",
            )
        };
        let mut list = v_flex().w(w).gap(10.).child(label(caption, 14., MUTED, 450)).child(div().h(2.));
        let count = guide.devices.len();
        let size = 4;
        let page = self.panel.page.min(count.saturating_sub(1) / size);
        for (i, d) in guide.devices.iter().enumerate().skip(page * size).take(size) {
            let name = d.name.clone();
            let off = self.settings.disabled.contains(&name);
            let unsupported = visual && !routing::accepts_images(&name);
            let scanning = self.discovery.pending(&name);
            let missing = d.status == "未安装";
            let (status, ink) = if unsupported {
                (tr("不支持图片参考", "Image references unsupported"), MUTED)
            } else if missing {
                (crate::i18n::status(d.status), AMBER)
            } else if off {
                (tr("已停用", "Disabled"), MUTED)
            } else if scanning {
                (tr("检测中", "Scanning"), LILAC)
            } else if !d.usable {
                (crate::i18n::status(d.status), AMBER)
            } else if d.signed_in {
                (tr("已登录", "Signed in"), GREEN)
            } else if d.name == FLOW {
                (crate::i18n::status(d.status), LILAC)
            } else if !crate::discovery::NAMES.contains(&d.name.as_str()) && d.name != "Codex" {
                (crate::i18n::status(d.status), GREEN)
            } else {
                (tr("登录未确认", "Sign-in unverified"), MUTED)
            };
            let detail = if missing {
                let roles = match name.as_str() {
                    "Codex" => [4, 1, 2],
                    "OpenCode" => [4, 2, 3],
                    _ => [4, 0, 3],
                };
                roles.map(routing::label).join("  ·  ")
            } else if d.name == FLOW {
                crate::i18n::status(d.backend).to_owned()
            } else if d.count > 0 {
                format!("{}   ·   {}", d.backend, tr_format!("{0} 个模型", "{0} models", d.count))
            } else {
                format!("{}   ·   {}", d.backend, tr("默认模型", "Default model"))
            };
            let (symbol, tint) = match name.as_str() {
                "Codex" => (SPARK, 0x8edaf7),
                "Claude Code" => (BOOK, 0xf5b087),
                "OpenCode" => (CLI, 0xacb5ff),
                "Antigravity" => (CUBE, 0xaf94ff),
                FLOW => (GLOBE, GREEN),
                _ => (CLI, LILAC),
            };
            let info = row()
                .gap(13.)
                .child(
                    row()
                        .size(37.)
                        .rounded(10.)
                        .bg(Color { a: 0.11, ..c(tint) })
                        .justify_center()
                        .child(ico(symbol, 19., tint)),
                )
                .child(
                    v_flex()
                        .w(w - 430.)
                        .gap(3.)
                        .child(label(&name, 15., INK, 610))
                        .child(label(detail, 12., MUTED, 460)),
                );
            let mut right = row().gap(10.).child(tag(status, ink));
            if !unsupported && !scanning {
                if off && !missing {
                    right = right.child(action(
                        plain_button(tr("启用", "Enable")),
                        v,
                        ("setup-enable", i),
                        move |s| {
                            s.update_settings(|cfg| {
                                cfg.disabled.remove(&name);
                                Ok(())
                            })?;
                            s.discovery.start(&name);
                            Ok(())
                        },
                    ));
                } else if !missing
                    && !d.signed_in
                    && let Some(cmd) = setup::sign_in(&name)
                {
                    right = right.child(action(
                        plain_button(tr("复制登录命令", "Copy sign-in command")),
                        v,
                        ("setup-login", i),
                        move |s| {
                            tools::copy(cmd)?;
                            s.note(tr(
                                "在终端粘贴并运行，登录后点「重新检测」。",
                                "Paste and run in a terminal, sign in, then rescan.",
                            ));
                            Ok(())
                        },
                    ));
                } else if !d.signed_in
                    && let Some(url) = setup::docs(&name)
                {
                    right = right.child(action(
                        plain_button(tr("官方指南", "Official guide")),
                        v,
                        ("setup-docs", i),
                        move |_| crate::platform::open(url),
                    ));
                }
            }
            list = list.child(slim(w, 61.).child(info).child(right));
        }
        if count > size {
            list = list.child(self.pages(v, w, count, size));
        }
        if count == 0 {
            list = list.child(label(tr("暂无可用工具", "No tools available"), 14., AMBER, 500));
        }
        list
    }

    fn assignments_step(&self, v: &Entity<Self>, guide: &Guide, w: f32) -> Div {
        let mut list = v_flex()
            .w(w)
            .gap(8.)
            .child(label(
                tr(
                    "点击任务可调整工具和模型，修改会自动保存。",
                    "Choose a task to change tools and models. Changes save automatically.",
                ),
                13.,
                MUTED,
                480,
            ))
            .child(div().h(1.));
        for k in ORDER {
            let route = &self.panel.routes[k];
            let required = guide.tasks[k];
            let ok = if required { guide.supports(route) } else { !route.candidates.is_empty() };
            let hint = if let Some(first) = route.candidates.first().filter(|_| ok) {
                if first.model.is_empty() && self.discovery.pending(&first.provider) {
                    format!("{}  ·  {}", first.provider, tr("检测中", "Scanning"))
                } else if first.model.is_empty() && first.provider != FLOW {
                    format!("{}  ·  {}", first.provider, tr("默认模型", "Default model"))
                } else {
                    first.description()
                }
            } else if required {
                tr("暂无可用工具", "No tools available").into()
            } else {
                tr("可稍后设置", "Set up later").into()
            };
            let ink = if !ok && required {
                AMBER
            } else if ok {
                INK
            } else {
                MUTED
            };
            let label_group = row().w(w * 0.32).gap(11.).child(ico(glyph(k), 17., paint(k))).child(label(
                routing::label(k),
                14.,
                INK,
                550,
            ));
            let mut field = slim(w, 49.)
                .child(label_group)
                .child(div().w(w * 0.68 - 160.).child(label(hint, 13., ink, 500)));
            field = field.child(
                row()
                    .w(112.)
                    .justify_end()
                    .gap(10.)
                    .when(required, |d| d.child(tag(tr("当前", "Current"), if ok { GREEN } else { AMBER })))
                    .child(ico(SLIDERS, 16., MUTED)),
            );
            list = list.child(action(field, v, ("setup-task", k), move |s| {
                s.edit_route(k);
                Ok(())
            }));
        }
        list.child(label(tr("自动补位可能将任务和参考素材交给其他已启用的服务，并使用对应账号的额度。", "Fallbacks may send tasks and references to other enabled services and use their account credits."),12.,MUTED,450))
    }
}
