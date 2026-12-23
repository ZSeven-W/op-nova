use super::*;
use crate::routing::{self, FLOW, LABELS, ORDER};
pub(super) const ROUTE: &str =
    "M3 6h5c5 0 3 12 9 12h4M18 15l3 3-3 3M3 18h4c2 0 3-1 4-3M13 9c1-2 2-3 4-3h4M18 3l3 3-3 3";
const DEVICE: &str = "M4 4h16v12H4zM8 20h8M12 16v4M7 8l3 2-3 2M13 12h3";
const LOG: &str = "M4 11a8 8 0 1 1 2 7M4 5v6h6M12 7v5l4 2";
const LIST: &str = "M9 6h12M9 12h12M9 18h12M3 5l1 1 2-2M3 11l1 1 2-2M3 17l1 1 2-2";
const GREEN: u32 = 0x79e8c5;
const AMBER: u32 = 0xf5bc77;
const DIM: u32 = 0x858aa8;
const LABEL: [&str; 4] = ["分配规则", "本机工具", "执行记录", "制作队列"];
const SYMBOL: [&str; 4] = [ROUTE, DEVICE, LOG, LIST];
fn glyph(k: usize) -> &'static str {
    [SPARK, PHOTO, CUBE, SWORD, BOOK][k]
}
fn paint(k: usize) -> u32 {
    [0xf6bb86, 0xf29dc3, 0x77c8ff, 0x78e0cb, 0xb8a3ff][k]
}
pub(super) fn settings_button(v: &Entity<Forge>, wide: bool) -> Div {
    let d = if wide {
        subtle(row().px(10.).h(34.)).child(ico(ROUTE, 17., LILAC)).child(txt("模型调度", 13., INK, 550))
    } else {
        ico_btn(ROUTE)
    };
    action(d, v, "routing", |s| {
        s.show_dispatch(0);
        Ok(())
    })
}
fn toggle(on: bool) -> Div {
    row()
        .w(34.)
        .h(20.)
        .rounded(10.)
        .bg(c(if on { PRIMARY } else { 0x393c51 }))
        .px(3.)
        .when(on, |d| d.justify_end())
        .child(div().size(14.).rounded_full().bg(c(if on { INK } else { 0xa3a7bc })))
}
fn tag(text: &str, color: u32) -> Div {
    row().h(23.).px(9.).rounded(6.).bg(Color { a: 0.11, ..c(color) }).child(txt(text, 11., color, 600))
}
fn heading(label: &str, sub: &str) -> Div {
    v_flex().gap(7.).child(txt(label, 21., INK, 680)).child(txt(sub, 13., MUTED, 450))
}
fn slim(w: f32, h: f32) -> Div {
    row().w(w).h(h).px(13.).justify_between().rounded(11.).bg(c(FIELD)).border_1().border_color(c(0x303249))
}
fn dock_button(label: &str, w: f32) -> Div {
    chip(w, 34., FIELD).child(txt(label, 13., INK, 500))
}
fn switch(
    v: &Entity<Forge>,
    id: &'static str,
    label: &str,
    on: bool,
    task: impl Fn(&mut Forge) -> Result<()> + 'static,
) -> Div {
    action(
        subtle(row().gap(10.).px(6.).h(32.)).child(txt(label, 13., INK, 550)).child(toggle(on)),
        v,
        id,
        task,
    )
}
impl Forge {
    pub(super) fn dispatch_page(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let width = (w - 92.).clamp(940., 1052.);
        let height = (h - 88.).clamp(605., 700.);
        let side = 203.;
        let inner = width - side - 52.;
        let x = (w - width) / 2.;
        let y = (h - height) / 2.;
        let tab = self.panel.tab;
        let mut sidebar = pos(0., 0., side, height)
            .bg(c(0x141521))
            .p(16.)
            .flex_col()
            .gap(6.)
            .child(row().h(50.).gap(10.).child(ico(ROUTE, 22., LILAC)).child(txt(
                "模型调度",
                18.,
                INK,
                680,
            )))
            .child(div().h(12.));
        for (i, name) in LABEL.iter().enumerate() {
            let color = if tab == i { LILAC } else { MUTED };
            let item = subtle(row().h(43.).px(13.).gap(11.))
                .when(tab == i, |d| d.bg(c(0x2e2848)))
                .child(ico(SYMBOL[i], 17., color))
                .child(txt(*name, 14., if tab == i { INK } else { MUTED }, 560));
            sidebar = sidebar.child(action(item, v, ("dispatch-tab", i), move |s| {
                s.show_dispatch(i);
                Ok(())
            }));
        }
        let found = self
            .panel
            .devices
            .iter()
            .filter(|d| d.usable && d.name != FLOW && !self.settings.disabled.contains(&d.name))
            .count();
        sidebar = sidebar
            .child(div().flex_1())
            .child(line(side - 32.))
            .child(
                row()
                    .h(32.)
                    .pl(8.)
                    .child(div().size(7.).rounded_full().bg(c(if found > 0 { GREEN } else { AMBER })))
                    .child(txt(format!("已发现 {found} 个执行工具"), 12., MUTED, 500)),
            )
            .child(menu(
                subtle(row().h(33.).px(7.)).child(ico(CLI, 16., MUTED)).child(txt(
                    "开发者工具",
                    12.,
                    MUTED,
                    500,
                )),
                v,
                "dispatch-dev",
                Menu::Developer,
            ));
        let content = match tab {
            0 => {
                if let Some(k) = self.panel.edit {
                    self.editor(v, k, inner, height)
                } else {
                    self.rules(v, inner, height)
                }
            }
            1 => self.devices_page(v, inner, height),
            2 => self.records(v, inner, height),
            _ => self.queue(v, inner, height),
        };
        let sheet = glass(pos(x, y, width, height), 1.)
            .bg(c(0x1a1b29))
            .rounded(20.)
            .overflow_hidden()
            .child(sidebar)
            .child(pos(side, 0., 1., height).bg(c(LINE)))
            .child(pos(side + 26., 24., inner, height - 48.).child(content))
            .child(pos(width - 55., 19., 34., 32.).child(action(
                ico_btn(CLOSE),
                v,
                "routing-close",
                |s| {
                    s.panel.open = false;
                    Ok(())
                },
            )));
        pos(0., 0., w, h)
            .child(action(div().size_full().bg(Color::rgba_u8(4, 5, 13, 0.68)), v, "routing-shade", |s| {
                s.panel.open = false;
                Ok(())
            }))
            .child(sheet)
    }
    fn rules(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let mut d = v_flex()
            .w(w)
            .gap(10.)
            .child(heading("分配规则", "按任务匹配工具和模型。点击一行可设置优先顺序，修改会自动保存。"))
            .child(div().h(3.));
        let line_h = ((h - 262.) / 5.).min(79.);
        for k in ORDER {
            let route = &self.panel.routes[k];
            let rule = &self.settings.rules[k];
            let first = route.candidates.first();
            let hint =
                if first.is_none() { "暂无可用工具".into() } else { first.unwrap().description() };
            let kind = if first.is_none() {
                "待配置"
            } else if first.unwrap().provider == FLOW {
                "网页"
            } else if !rule.auto {
                "仅指定"
            } else if route.preferred == 0 {
                if rule.priority.is_empty() { "自动" } else { "已补位" }
            } else {
                "优先"
            };
            let rest = route.candidates.len().saturating_sub(1);
            let box_ = slim(w, line_h)
                .child(
                    row()
                        .w(157.)
                        .gap(11.)
                        .child(
                            div()
                                .size(35.)
                                .rounded(10.)
                                .items_center()
                                .justify_center()
                                .bg(Color { a: 0.115, ..c(paint(k)) })
                                .child(ico(glyph(k), 18., paint(k))),
                        )
                        .child(txt(LABELS[k], 14., INK, 620)),
                )
                .child(
                    v_flex()
                        .w(w - 384.)
                        .gap(4.)
                        .child(txt(hint, 14., if first.is_none() { AMBER } else { INK }, 500))
                        .child(txt(
                            if rest > 0 {
                                format!(
                                    "备选  ·  {}",
                                    route
                                        .candidates
                                        .iter()
                                        .skip(1)
                                        .take(3)
                                        .map(|t| t.provider.clone())
                                        .collect::<Vec<_>>()
                                        .join("、")
                                )
                            } else if !route.skipped.is_empty() {
                                format!("已跳过 {} 个不可用选项", route.skipped.len())
                            } else {
                                "无备选".into()
                            },
                            11.,
                            DIM,
                            450,
                        )),
                )
                .child(
                    row()
                        .w(146.)
                        .justify_end()
                        .gap(14.)
                        .child(tag(
                            kind,
                            if first.is_none() {
                                AMBER
                            } else if rule.auto {
                                GREEN
                            } else {
                                LILAC
                            },
                        ))
                        .child(ico("M9 5l7 7-7 7", 15., MUTED)),
                );
            d = d.child(action(box_, v, ("rule", k), move |s| {
                s.edit_route(k);
                Ok(())
            }));
        }
        let policy = row()
            .w(w)
            .justify_between()
            .child(switch(
                v,
                "fallback",
                "调用失败后尝试下一个模型",
                self.settings.retry,
                |s| {
                    s.update_settings(|c| {
                        c.retry = !c.retry;
                        Ok(())
                    })
                },
            ))
            .child(
                row()
                    .child(txt("最大并行任务", 13., MUTED, 500))
                    .child(action(ico_btn("M5 12h14"), v, "fewer", |s| {
                        s.update_settings(|c| {
                            c.workers = c.workers.saturating_sub(1).max(1);
                            Ok(())
                        })
                    }))
                    .child(txt(self.settings.workers.to_string(), 15., INK, 650))
                    .child(action(ico_btn(PLUS), v, "more", |s| {
                        s.update_settings(|c| {
                            c.workers = (c.workers + 1).min(3);
                            Ok(())
                        })
                    })),
            );
        d.child(div().h(2.)).child(line(w)).child(policy).child(txt(
            "自动补位可能将任务和参考素材交给其他已启用的服务，并使用对应账号的额度。",
            12.,
            MUTED,
            450,
        ))
    }
    fn editor(&self, v: &Entity<Self>, k: usize, w: f32, h: f32) -> Div {
        let rule = &self.settings.rules[k];
        let t = &self.panel.selected;
        let mut d = v_flex()
            .w(w)
            .gap(10.)
            .child(action(
                subtle(row().h(26.)).child(ico("M14 6l-6 6 6 6", 16., LILAC)).child(txt(
                    "全部规则",
                    13.,
                    LILAC,
                    500,
                )),
                v,
                "rules-back",
                |s| {
                    s.dispatch_key();
                    Ok(())
                },
            ))
            .child(heading(LABELS[k], "从上到下依次尝试。选择不同模型，可以把同一工具加入多次。"))
            .child(div().h(3.));
        let model = crate::discovery::display(&t.provider, &t.model);
        let mut options =
            row().w(w).gap(9.).child(menu(pick(191., &t.provider, CLI), v, "choice-tool", Menu::Tool(k)));
        if t.provider != FLOW {
            options = options.child(menu(pick(w - 333., &model, ""), v, "choice-model", Menu::Model(k)));
        } else {
            options = options.child(div().w(w - 333.).child(txt(
                "仅支持手动导入，不能自动批量生成",
                12.,
                AMBER,
                500,
            )));
        }
        d = d.child(options.child(action(
            chip(124., 36., PRIMARY).child(ico(PLUS, 16., INK)).child(txt("加入顺序", 13., INK, 620)),
            v,
            "priority-add",
            move |s| {
                s.add_target(k)?;
                s.panel.page = (s.settings.rules[k].priority.len() - 1) / 4;
                Ok(())
            },
        )));
        let count = rule.priority.len();
        let page = self.panel.page.min(count.saturating_sub(1) / 4);
        d = d.child(
            row()
                .w(w)
                .h(34.)
                .justify_between()
                .child(txt(format!("优先顺序  ·  {count}"), 13., MUTED, 560))
                .child(action(
                    subtle(row().px(8.).h(30.)).child(ico(ROTATE, 14., LILAC)).child(txt(
                        "恢复自动",
                        12.,
                        LILAC,
                        500,
                    )),
                    v,
                    "rule-reset",
                    move |s| s.reset_rule(k),
                )),
        );
        if count == 0 {
            let route = &self.panel.routes[k];
            d = d.child(
                v_flex()
                    .w(w)
                    .h(139.)
                    .p(20.)
                    .gap(12.)
                    .bg(c(FIELD))
                    .rounded(12.)
                    .child(txt(
                        if rule.auto {
                            "工坊将按本机能力分配"
                        } else {
                            "请添加至少一个工具"
                        },
                        15.,
                        INK,
                        600,
                    ))
                    .child(txt(
                        route
                            .candidates
                            .iter()
                            .take(4)
                            .map(|t| t.provider.clone())
                            .collect::<Vec<_>>()
                            .join("    →    "),
                        14.,
                        LILAC,
                        500,
                    ))
                    .child(txt("图像参考只分配给能读取图片的工具。", 12., MUTED, 450)),
            );
        }
        for (i, choice) in rule.priority.iter().enumerate().skip(page * 4).take(4) {
            let info = routing::inspect(&choice.provider, k);
            let disabled = self.settings.disabled.contains(&choice.provider);
            let label = if disabled {
                "已停用"
            } else if !info.usable || choice.provider == FLOW {
                info.status
            } else if i == 0 {
                "首选"
            } else {
                "备选"
            };
            let mut buttons = row().gap(5.);
            for (op, path) in ["M6 14l6-6 6 6", DOWN, CLOSE].into_iter().enumerate() {
                buttons = buttons.child(action(
                    subtle(row().size(29.).justify_center()).child(ico(path, 15., MUTED)),
                    v,
                    ("move", i * 3 + op),
                    move |s| {
                        s.update_settings(|cfg| {
                            let items = &mut cfg.rules[k].priority;
                            anyhow::ensure!(i < items.len(), "顺序已改变");
                            match op {
                                0 if i > 0 => items.swap(i, i - 1),
                                1 if i + 1 < items.len() => items.swap(i, i + 1),
                                2 => {
                                    items.remove(i);
                                }
                                _ => {}
                            }
                            Ok(())
                        })?;
                        s.panel.page = match op {
                            0 => i.saturating_sub(1) / 4,
                            1 => (i + 1).min(s.settings.rules[k].priority.len().saturating_sub(1)) / 4,
                            _ => i.saturating_sub(1) / 4,
                        };
                        Ok(())
                    },
                ));
            }
            d = d.child(
                slim(w, 48.)
                    .child(txt(format!("{:02}", i + 1), 12., MUTED, 500))
                    .child(div().w(w - 300.).child(txt(choice.description(), 13., INK, 550)))
                    .child(tag(label, if disabled || !info.usable { AMBER } else { LILAC }))
                    .child(buttons),
            );
        }
        if count > 4 {
            d = d.child(self.pages(v, w, count, 4));
        }
        d.child(
            pos(0., h - 137., w, 85.)
                .flex_col()
                .gap(9.)
                .child(line(w))
                .child(switch(v, "auto", "允许其他已启用工具自动补位", rule.auto, move |s| {
                    s.update_settings(|c| {
                        c.rules[k].auto = !c.rules[k].auto;
                        Ok(())
                    })
                }))
                .child(txt("关闭后，只使用上面列出的工具和模型。没有可用候选时会停止。", 12., MUTED, 450)),
        )
    }
    fn pages(&self, v: &Entity<Self>, w: f32, n: usize, size: usize) -> Div {
        let max = n.div_ceil(size).max(1);
        row()
            .w(w)
            .h(32.)
            .justify_end()
            .child(action(ico_btn("M14 6l-6 6 6 6"), v, "previous", |s| {
                s.panel.page = s.panel.page.saturating_sub(1);
                Ok(())
            }))
            .child(txt(format!(" {} / {max} ", (self.panel.page + 1).min(max)), 12., MUTED, 500))
            .child(action(ico_btn("M10 6l6 6-6 6"), v, "following", move |s| {
                s.panel.page = (s.panel.page + 1).min(max - 1);
                Ok(())
            }))
    }
    fn devices_page(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let mut d = v_flex()
            .w(w)
            .gap(9.)
            .child(heading("本机工具", "停用后不再分配新任务。发现模型不代表账号有剩余额度。"))
            .child(
                row()
                    .h(40.)
                    .gap(9.)
                    .child(action(
                        dock_button(if self.discovery.scanning() { "正在检测…" } else { "重新检测" }, 110.),
                        v,
                        "rescan",
                        |s| {
                            s.scan_tools();
                            Ok(())
                        },
                    ))
                    .child(menu(dock_button("接入 ACP", 110.), v, "connect-acp", Menu::Acp))
                    .child(menu(dock_button("工具设置", 110.), v, "settings", Menu::Settings)),
            );
        let list = &self.panel.devices;
        let size = if h > 648. { 8 } else { 7 };
        for (i, dev) in list.iter().enumerate().skip(self.panel.page * size).take(size) {
            let name = dev.name.clone();
            let on = !self.settings.disabled.contains(&name);
            let label = if self.discovery.pending(&name) { "检测中" } else { dev.status };
            let item = slim(w, 48.)
                .child(row().w(w - 350.).child(ico(DEVICE, 17., LILAC)).child(txt(&name, 14., INK, 560)))
                .child(div().w(55.).child(txt(dev.backend, 12., MUTED, 500)))
                .child(div().w(88.).child(txt(
                    if dev.count > 0 { format!("{} 个模型", dev.count) } else { "默认".into() },
                    12.,
                    MUTED,
                    500,
                )))
                .child(tag(label, if dev.usable { GREEN } else { AMBER }))
                .child(toggle(on));
            d = d.child(action(item, v, ("device", i), move |s| {
                s.update_settings(|c| {
                    if !c.disabled.remove(&name) {
                        c.disabled.insert(name.clone());
                    }
                    Ok(())
                })
            }));
        }
        if list.len() > size {
            d = d.child(self.pages(v, w, list.len(), size))
        }
        d
    }
    fn records(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let mut d = v_flex()
            .w(w)
            .gap(9.)
            .child(heading(
                "执行记录",
                "当前项目最近的调度记录，按时间倒序排列。记录中不保存提示词和凭据。",
            ))
            .child(div().h(2.));
        let n = self.panel.history.len();
        let size = if h > 650. { 7 } else { 6 };
        if n == 0 {
            d = d.child(slim(w, 88.).child(txt(
                "还没有任务。生成素材或拆分游戏后，这里会显示实际调用顺序。",
                13.,
                MUTED,
                500,
            )));
        }
        for r in self.panel.history.iter().skip(self.panel.page * size).take(size) {
            let chain = r
                .attempts
                .iter()
                .map(|a| format!("{} · {}", a.target.description(), a.status))
                .collect::<Vec<_>>()
                .join("   →   ");
            let elapsed = r.attempts.iter().map(|a| a.ms).sum::<u64>() as f64 / 1000.;
            let ago = std::time::UNIX_EPOCH.elapsed().unwrap_or_default().as_secs().saturating_sub(r.time);
            d = d.child(
                slim(w, 64.)
                    .child(ico(glyph(r.kind), 18., paint(r.kind)))
                    .child(v_flex().w(w - 260.).gap(5.).child(txt(&r.name, 13., INK, 580)).child(txt(
                        if chain.is_empty() { "未自动执行".into() } else { chain },
                        12.,
                        MUTED,
                        460,
                    )))
                    .child(txt(format!("{elapsed:.1}s  ·  {} 分钟前", ago / 60), 11., MUTED, 450))
                    .child(tag(&r.status, if r.status == "完成" { GREEN } else { AMBER })),
            );
        }
        if n > size {
            d = d.child(self.pages(v, w, n, size));
        }
        d
    }
    fn queue(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let mut d = v_flex()
            .w(w)
            .gap(8.)
            .child(heading(
                "制作队列",
                "先并行制作素材，再合并生成一份战斗草稿。开始后将使用对应服务的额度。",
            ))
            .child(div().h(3.));
        let Some(plan) = &self.panel.queue_plan else {
            return d.child(slim(w, 85.).child(txt("请先在游戏设计中拆分制作任务。", 14., MUTED, 550)));
        };
        let ids = self.queue_ids();
        let jobs = &self.panel.assignments;
        let n = plan.tasks.len();
        let size = if h >= 675. { 7 } else { 6 };
        for (i, t) in plan.tasks.iter().enumerate().skip(self.panel.page * size).take(size) {
            let k = if t.kind == "battle" {
                3
            } else if t.kind == "model" && !self.design.flat {
                2
            } else {
                1
            };
            let selected = ids.contains(&i);
            let job = jobs.iter().find(|j| j.ids.contains(&i));
            let progress = job
                .filter(|_| self.batch_running)
                .and_then(|j| self.panel.history.iter().find(|r| r.id == j.trace));
            let route = progress
                .and_then(|r| r.attempts.last().map(|a| &a.target))
                .or_else(|| job.and_then(|j| j.route.candidates.first()));
            let past = self
                .panel
                .results
                .iter()
                .find(|v| v["ids"].as_array().is_some_and(|a| a.iter().any(|n| n == i)));
            let status = match past {
                _ if progress.is_some() => match progress.unwrap().status.as_str() {
                    "完成" => "已完成",
                    "失败" => "失败",
                    "待手动导入" => "网页导入",
                    _ => "运行中",
                },
                Some(v) if v["ok"] == true && !selected => "已完成",
                Some(v) if v["ok"] == true => "重新制作",
                Some(v) if v["manual"] == true => "网页导入",
                Some(_) if selected => "待重试",
                Some(_) => "失败",
                None if !selected => "已跳过",
                None if route.is_none() => "未配置",
                None if route.unwrap().provider == FLOW => "网页导入",
                _ => "待制作",
            };
            let desc = route
                .map(|t| t.description())
                .or_else(|| past.and_then(|v| v["provider"].as_str()).map(str::to_owned))
                .unwrap_or_default();
            let item = slim(w, 56.)
                .child(
                    chip(22., 22., if selected { PRIMARY } else { FIELD })
                        .when(selected, |d| d.child(ico("M5 12l5 5L19 7", 15., INK))),
                )
                .child(ico(glyph(k), 17., paint(k)))
                .child(div().w(w * 0.34).child(txt(short(&t.name, 16), 14., INK, 550)))
                .child(div().w(w * 0.34).child(txt(desc, 12., MUTED, 450)))
                .child(tag(
                    status,
                    match status {
                        "已完成" | "运行中" => GREEN,
                        "未配置" | "失败" => AMBER,
                        _ => LILAC,
                    },
                ));
            d = d.child(action(item, v, ("queue-item", i), move |s| {
                if !s.batch_running && !s.panel.excluded.remove(&i) {
                    s.panel.excluded.insert(i);
                }
                if !s.batch_running {
                    s.preview_queue();
                }
                Ok(())
            }));
        }
        if n > size {
            d = d.child(self.pages(v, w, n, size))
        }
        let running = self.batch_running;
        let ready = jobs.iter().any(|j| j.route.candidates.first().is_some_and(|t| t.provider != FLOW));
        d.child(
            pos(0., h - 99., w, 44.)
                .flex_row()
                .items_center()
                .justify_between()
                .child(txt(
                    format!("已选 {} 项   ·   最多 {} 项并行", ids.len(), self.settings.workers),
                    13.,
                    MUTED,
                    500,
                ))
                .child(action(
                    chip(149., 39., if ready { PRIMARY } else { FIELD }).child(ico(ROUTE, 16., INK)).child(
                        txt(
                            if running {
                                "正在制作…"
                            } else if !self.panel.results.is_empty() {
                                "执行所选项"
                            } else {
                                "开始制作"
                            },
                            14.,
                            INK,
                            620,
                        ),
                    ),
                    v,
                    "start-batch",
                    move |s| {
                        anyhow::ensure!(ready, "没有可自动执行的任务");
                        s.start_batch()
                    },
                )),
        )
    }
}
