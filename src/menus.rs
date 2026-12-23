use super::*;

impl Nova {
    fn choices(&self, m: Menu) -> (&'static str, Vec<String>, Option<usize>) {
        let labels = |xs: &[&str]| xs.iter().map(|v| v.to_string()).collect();
        match m {
            Menu::Acp => {
                let enabled = crate::acp::enabled();
                let mut list = crate::acp::scan()
                    .into_iter()
                    .map(|a| format!("{}  {}", if enabled.contains(&a) { "停用" } else { "启用" }, a.name))
                    .collect::<Vec<_>>();
                list.push("编辑其他 ACP 启动配置…".into());
                ("自动发现 ACP", list, None)
            }
            Menu::Background => {
                let mut names = vec!["内置轨道站".to_owned()];
                names.extend(self.entries.iter().filter(|e| e.image).map(|e| e.file.clone()));
                ("战场背景", names, None)
            }
            Menu::Actor(_) => {
                let mut options = vec!["内置飞行器".to_string()];
                options.extend(
                    self.entries.iter().filter(|e| e.image == self.design.flat).map(|e| e.file.clone()),
                );
                ("绑定模型", options, None)
            }
            Menu::Tool(k) => {
                let names = providers(crate::routing::slot(k));
                let selected = names.iter().position(|n| n == &self.panel.selected.provider);
                (crate::routing::LABELS[k], names, selected)
            }
            Menu::Model(k) => {
                let mut names = models(&self.panel.selected.provider, crate::routing::slot(k));
                let selected = names.iter().position(|n| n == &self.panel.selected.model);
                if crate::discovery::NAMES.contains(&self.panel.selected.provider.as_str()) {
                    for id in names.iter_mut().skip(1) {
                        *id = crate::discovery::display(&self.panel.selected.provider, id);
                    }
                    names.push(if self.discovery.pending(&self.panel.selected.provider) {
                        "正在读取模型…".into()
                    } else {
                        "刷新模型列表".into()
                    });
                }
                names[0] = "自动选择".into();
                names.push("输入其他模型 ID…".into());
                ("选择模型", names, selected)
            }
            Menu::Part => (
                "选择部件",
                self.spec().unwrap().parts.iter().map(|p| p.id.clone()).collect(),
                Some(self.active),
            ),
            Menu::Project => (
                "项目",
                labels(&["新建或打开项目文件夹…", "在 Finder 中打开当前项目", "回到设计实验室"]),
                None,
            ),
            Menu::Add => {
                let mut items = labels(&["导入图片、.op、GLB 或 glTF…", "新建 3D 模型"]);
                if self.spec().is_some() {
                    items.extend(
                        ["长方体", "球体", "圆柱", "圆锥", "圆环", "胶囊"]
                            .iter()
                            .map(|v| format!("添加部件  /  {v}")),
                    );
                }
                ("添加素材", items, None)
            }
            Menu::View => ("视角", labels(&["默认透视", "正面", "右侧", "俯视", "背面"]), None),
            Menu::Settings => (
                "工具设置",
                labels(&[
                    "模型调度",
                    "本机工具",
                    "执行记录",
                    "编辑 CLI / MCP 工具配置…",
                    "检查工具配置",
                    "打开生成日志",
                    "制作队列",
                    "自动发现 ACP",
                ]),
                None,
            ),
            Menu::Package => (
                if self.lib.0.join(crate::battle::LIVE).exists() {
                    "打包应用 · 战斗关卡"
                } else {
                    "打包应用 · 交互式作品集"
                },
                labels(&crate::package::LABELS),
                None,
            ),
            Menu::Developer => (
                "开发者工具",
                labels(&["命令行   ·   CLI", "MCP 服务   ·   stdio", "自动发现 ACP", "接入外部工具…"]),
                None,
            ),
            Menu::CLI => (
                "命令行",
                labels(&[
                    "复制列出素材的命令",
                    "复制查看提供方的命令",
                    "复制命令行帮助",
                    "打开可执行文件所在目录",
                ]),
                None,
            ),
            Menu::Mcp => (
                "MCP 服务 · stdio",
                labels(&["复制 MCP 客户端配置", "复制服务启动命令", "编辑外部工具配置…"]),
                None,
            ),
        }
    }
    fn choose_option(&mut self, m: Menu, i: usize) -> Result<()> {
        let exe = std::env::current_exe()?;
        let show = |p: &std::path::Path| -> Result<()> {
            Command::new("open").arg(p).spawn()?;
            Ok(())
        };
        let quote = |p: &std::path::Path| format!("'{}'", p.to_string_lossy().replace('\'', "'\"'\"'"));
        let cmd = format!("{} --project {}", quote(&exe), quote(&self.lib.0));
        match m {
            Menu::Acp => {
                if let Some(a) = crate::acp::scan().get(i) {
                    anyhow::ensure!(self.busy.is_none(), "已有任务运行中");
                    let on = !crate::acp::enabled().contains(a);
                    let name = a.name.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    self.busy = Some((rx, std::time::Instant::now()));
                    std::thread::spawn(move || {
                        let _ = tx.send(crate::acp::configure(&name, on));
                    });
                } else {
                    let file = tools::support().join("acp.json");
                    if !file.exists() {
                        crate::library::atomic(&file, b"[]")?;
                    }
                    Command::new("open").arg("-t").arg(file).spawn()?;
                }
            }
            Menu::Package => self.package(i)?,
            Menu::Background => {
                let name = if i == 0 {
                    String::new()
                } else {
                    self.entries
                        .iter()
                        .filter(|e| e.image)
                        .nth(i - 1)
                        .ok_or_else(|| anyhow::anyhow!("图片已变化"))?
                        .file
                        .clone()
                };
                self.lab.edit(&self.lib, |r| r.background = name)?;
                self.load_actors()?;
            }
            Menu::Actor(enemy) => {
                let name = if i == 0 {
                    String::new()
                } else {
                    self.entries
                        .iter()
                        .filter(|e| e.image == self.design.flat)
                        .nth(i - 1)
                        .ok_or_else(|| anyhow::anyhow!("素材已变化"))?
                        .file
                        .clone()
                };
                let wave = self.lab.wave;
                let flat = self.design.flat;
                self.lab.edit(&self.lib, |r| {
                    if flat {
                        if enemy { r.waves[wave].sprite = name } else { r.sprite = name }
                    } else if enemy {
                        r.waves[wave].model = name
                    } else {
                        r.model = name
                    }
                })?;
                self.load_actors()?;
            }
            Menu::Developer => match i {
                0 => self.open_menu(Menu::CLI),
                1 => self.open_menu(Menu::Mcp),
                2 => self.open_menu(Menu::Acp),
                _ => self.choose_option(Menu::Settings, 3)?,
            },
            Menu::Tool(k) => {
                let name = providers(crate::routing::slot(k))
                    .get(i)
                    .cloned()
                    .ok_or_else(|| anyhow::anyhow!("工具列表已变更"))?;
                if name != self.panel.selected.provider {
                    self.panel.selected = crate::routing::Target::new(&name, "");
                }
                self.discovery.start(&name);
            }
            Menu::Model(k) => {
                let name = self.panel.selected.provider.clone();
                let options = models(&name, crate::routing::slot(k));
                if crate::discovery::NAMES.contains(&name.as_str()) && i == options.len() {
                    self.discovery.start(&name);
                    self.note("正在刷新模型列表…");
                    return Ok(());
                }
                let model = if let Some(option) = options.get(i) {
                    option.clone()
                } else {
                    let output=Command::new("osascript").args(["-e","text returned of (display dialog \"输入工具支持的模型 ID\" default answer \"\")"]).output()?;
                    if !output.status.success() {
                        return Ok(());
                    }
                    String::from_utf8(output.stdout)?.trim().to_owned()
                };
                self.panel.selected.model = model;
            }
            Menu::Part => self.active = i,
            Menu::Add => match i {
                0 => self.choose(false)?,
                1 => self.blank()?,
                _ => self.add(i - 2)?,
            },
            Menu::Project => match i {
                0 => self.choose(true)?,
                1 => show(&self.lib.0)?,
                _ => {
                    anyhow::ensure!(self.busy.is_none(), "请等待当前任务结束");
                    self.switch_project(crate::library::Library::open(
                        &crate::library::default_dir(),
                        true,
                    )?)?
                }
            },
            Menu::View => {
                let (yaw, pitch) = [(28., 12.), (0., 0.), (90., 0.), (0., 84.), (180., 0.)][i];
                self.camera = Camera { yaw, pitch, zoom: 1. };
            }
            Menu::Settings | Menu::Mcp if (m == Menu::Settings && i == 3) || (m == Menu::Mcp && i == 2) => {
                let _ = tools::extras();
                Command::new("open").arg("-t").arg(tools::tools_path()).spawn()?;
            }
            Menu::Settings => match i {
                0..=2 => self.show_dispatch(i),
                6 => self.show_dispatch(3),
                7 => self.open_menu(Menu::Acp),
                4 => {
                    let n = tools::extras()?.len();
                    self.note(format!("已读取 {n} 个外部工具，内置工具可直接选择"))
                }
                _ => {
                    let logs = tools::support().join("Runs");
                    std::fs::create_dir_all(&logs)?;
                    show(&logs)?
                }
            },
            Menu::CLI => {
                if i == 3 {
                    return show(exe.parent().unwrap());
                }
                tools::copy(&format!("{} {}", cmd, ["assets", "providers", "--help"][i]))?;
                self.note("命令已复制")
            }
            Menu::Mcp => {
                let config =
                    json!({"mcpServers":{"op-nova":{"command":exe,"args":["--project",self.lib.0,"mcp"]}}});
                let text =
                    if i == 0 { serde_json::to_string_pretty(&config)? } else { format!("{cmd} mcp") };
                tools::copy(&text)?;
                self.note("已复制到剪贴板")
            }
        }
        Ok(())
    }
    fn dropdown(
        &self,
        v: &Entity<Self>,
        m: Menu,
        frame: Rect,
        anchor: Rect,
        options: Vec<String>,
        selected: Option<usize>,
    ) -> Div {
        let (w, h) = (frame.size.x, frame.size.y);
        let width = match m {
            Menu::Project => 248.,
            Menu::View => 166.,
            Menu::Add | Menu::Settings | Menu::Developer => 246.,
            _ => anchor.size.x.max(235.),
        };
        let pages = options.len().div_ceil(9);
        let start = self.offset.min(pages.saturating_sub(1) * 9);
        let count = (options.len() - start).min(9);
        let height = 16. + count as f32 * 36. + if pages > 1 { 38. } else { 0. };
        let left = if anchor.origin.x > w * 0.66 {
            anchor.origin.x + anchor.size.x - width
        } else {
            anchor.origin.x
        };
        let below = anchor.origin.y + anchor.size.y + 7.;
        let top = if below + height < h - 8. { below } else { anchor.origin.y - height - 7. };
        let mut sheet = glass(
            pos(left.clamp(10., w - width - 10.), top.clamp(8., h - height - 8.), width, height),
            0.99,
        )
        .id("dropdown")
        .rounded(13.)
        .border_color(c(0x414454))
        .flex_col()
        .p(7.);
        for (i, name) in options.into_iter().enumerate().skip(start).take(count) {
            let chosen = Some(i) == selected;
            let mut label = row().gap(10.).flex_1().min_w(0.);
            if m == Menu::Project {
                let glyph = [
                    "M3 7V5a2 2 0 0 1 2-2h4l2 3h8a2 2 0 0 1 2 2v11H3zM12 9v7M8.5 12.5h7",
                    FOLDER,
                    "M4 11l8-7 8 7v9h-6v-6h-4v6H4z",
                ][i];
                label = label.child(ico(glyph, 16., 0xb6bed5));
            }
            label = label.child(txt(
                name,
                13.,
                if chosen { LILAC } else { INK },
                if chosen { 600 } else { 480 },
            ));
            let mut choice = subtle(row().h(36.).w_full().px(10.).justify_between()).child(label);
            if chosen {
                choice = choice.child(ico("M5 12l4.5 4.5L19 7", 16., LILAC));
            } else if m == Menu::Tool(1) && i == 1 {
                choice = choice.child(txt("网页导入", 11., MUTED, 500));
            } else if m == Menu::Developer && i < 2 {
                choice = choice.child(ico("M9 6l6 6-6 6", 14., MUTED));
            }
            sheet = sheet.child(action(choice, v, ("option", i), move |s| s.choose_option(m, i)));
        }
        if pages > 1 {
            let mut buttons = row().h(38.).w_full().justify_between();
            for (index, glyph) in ["M14 6l-6 6 6 6", "M10 6l6 6-6 6"].iter().enumerate() {
                if index == 1 {
                    buttons = buttons.child(txt(format!("{} / {pages}", start / 9 + 1), 12., MUTED, 500));
                }
                buttons = buttons.child(action(
                    subtle(row().size(30.).justify_center()).child(ico(glyph, 15., INK)),
                    v,
                    ("page", index),
                    move |s| {
                        s.menu = Some(m);
                        s.offset = if index == 0 {
                            start.saturating_sub(9)
                        } else {
                            (start + 9).min((pages - 1) * 9)
                        };
                        Ok(())
                    },
                ));
            }
            sheet = sheet.child(buttons);
        }
        let state = v.clone();
        pos(0., 0., w, h)
            .child(div().size_full().block_mouse().on_click(move |_, _, app| {
                state.update(app, |s, cx| {
                    s.menu = None;
                    cx.notify()
                })
            }))
            .child(sheet)
    }
    pub(super) fn popup(&self, v: &Entity<Self>, m: Menu, w: f32, h: f32) -> Div {
        let (heading, options, current) = self.choices(m);
        let n = options.len();
        if let Some(anchor) = self.menu_anchor {
            return self.dropdown(v, m, Rect::xywh(0., 0., w, h), anchor, options, current);
        }
        let page = 9;
        let start = self.offset.min(n.saturating_sub(1) / page * page);
        let pages = n.div_ceil(page);
        let count = (n - start).min(page);
        let height = 88. + count as f32 * 45. + if pages > 1 { 45. } else { 0. };
        let mut sheet = pos((w - 392.) * 0.5, (h - height) * 0.5, 392., height)
            .bg(c(PANEL))
            .border_1()
            .border_color(c(0x585475))
            .rounded(17.)
            .shadow_md()
            .flex_col()
            .p(19.)
            .gap(6.)
            .block_mouse()
            .child(row().w(352.).h(38.).justify_between().child(title(heading)).child(action(
                ico_btn(CLOSE),
                v,
                "close",
                |_| Ok(()),
            )));
        for (i, name) in options.into_iter().enumerate().skip(start).take(count) {
            let selected = current == Some(i);
            let hint = match m {
                Menu::Tool(_) => match name.as_str() {
                    "Google Flow" => "网页 + 导入",
                    "Codex" | "Antigravity" | "Claude Code" => "CLI",
                    _ => "自定义",
                },
                _ => {
                    if selected {
                        "已选"
                    } else {
                        ""
                    }
                }
            };
            let base = chip(352., 39., if selected { ACTIVE } else { FIELD }).px(12.).justify_between();
            let opt = if m == Menu::Package {
                // File types have a dedicated column, even at the smallest window size.
                let (platform, rest) = name.split_once('/').unwrap_or((&name, ""));
                let (detail, extension) = rest.trim().rsplit_once(' ').unwrap_or((rest, ""));
                base.child(
                    row()
                        .gap(10.)
                        .child(div().w(93.).child(txt(platform.trim(), 14., INK, 600)))
                        .child(txt(detail.trim(), 12., MUTED, 450)),
                )
                .child(txt(extension, 13., LILAC, 650))
            } else {
                base.child(txt(short(&name, 26), 14., INK, 550)).child(txt(hint, 11., LILAC, 600))
            };
            sheet = sheet.child(action(opt, v, ("option", i), move |s| s.choose_option(m, i)));
        }
        if pages > 1 {
            sheet = sheet.child(
                row()
                    .w(352.)
                    .justify_between()
                    .child(action(ico_btn("M14 6l-6 6 6 6"), v, "back-page", move |s| {
                        s.menu = Some(m);
                        s.offset = start.saturating_sub(page);
                        Ok(())
                    }))
                    .child(txt(format!("{} / {pages}", start / page + 1), 12., MUTED, 500))
                    .child(action(ico_btn("M10 6l6 6-6 6"), v, "next-page", move |s| {
                        s.menu = Some(m);
                        s.offset = (start + page).min((pages - 1) * page);
                        Ok(())
                    })),
            );
        }
        let state = v.clone();
        pos(0., 0., w, h)
            .child(div().size_full().block_mouse().bg(Color::rgba_u8(4, 5, 14, 0.66)).on_click(
                move |_, _, app| {
                    state.update(app, |s, cx| {
                        s.menu = None;
                        cx.notify();
                    })
                },
            ))
            .child(sheet)
    }
}
