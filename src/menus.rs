use super::*;
use crate::i18n::{self, Language};

// Optional project actions own their label, glyph and handler together.
// A draft or a report appearing between frames cannot shift the next action.
#[derive(Clone, Copy)]
struct ProjectItem(&'static str, &'static str, fn(&mut Nova) -> Result<()>);

fn project_items(s: &Nova) -> Vec<ProjectItem> {
    let mut rows = vec![
        ProjectItem(
            tr("新建或打开项目文件夹…", "New or open project…"),
            "M3 7V5a2 2 0 0 1 2-2h4l2 3h8a2 2 0 0 1 2 2v11H3zM12 9v7M8.5 12.5h7",
            |s| s.choose(true),
        ),
        ProjectItem(tr("打开当前项目目录", "Show project folder"), FOLDER, |s| {
            crate::platform::open(&s.lib.0)
        }),
        ProjectItem(tr("试玩 · 星潮突围", "Play Star Surge"), SPARK, |s| s.start_survival(false)),
        ProjectItem(tr("打开示例 · 轨道防线", "Open Orbital Defense"), PLAY, Nova::open_demo),
        ProjectItem(
            tr("回到设计实验室", "Return to Design Lab"),
            "M4 11l8-7 8 7v9h-6v-6h-4v6H4z",
            |s| {
                anyhow::ensure!(
                    s.busy.is_none(),
                    tr("请等待当前任务结束", "Wait for the current task to finish")
                );
                s.switch_project(crate::library::Library::open(&crate::library::default_dir(), true)?)
            },
        ),
        ProjectItem(tr("语言", "Language"), GLOBE, |s| {
            s.open_menu(Menu::Language);
            Ok(())
        }),
        ProjectItem(tr("软件更新…", "Software update…"), ROTATE, |s| {
            s.open_menu(Menu::Updates);
            s.updater.check();
            Ok(())
        }),
    ];
    if s.draft_pending {
        rows.push(ProjectItem(tr("继续试改", "Resume draft"), LAYERS, Nova::open_trial));
    }
    let dir = s.lib.0.join("Reviews");
    if dir.is_dir() && !dir.is_symlink() {
        rows.push(ProjectItem(
            tr("打开试玩记录目录", "Show reports folder"),
            "M6 3h9l4 4v14H6ZM14 3v6h5M9 13h7M9 17h5",
            |s| {
                let path = s.lib.0.join("Reviews");
                anyhow::ensure!(path.is_dir() && !path.is_symlink(), tr("无效工作区", "Invalid workspace"));
                crate::platform::open(&path)
            },
        ));
    }
    rows
}

impl Nova {
    fn choices(&self, m: Menu) -> (&'static str, Vec<String>, Option<usize>) {
        let labels = |xs: &[&str]| xs.iter().map(|v| v.to_string()).collect::<Vec<String>>();
        match m {
            Menu::Acp => {
                let enabled = crate::acp::enabled();
                let mut list = crate::acp::scan()
                    .into_iter()
                    .map(|a| {
                        format!(
                            "{}  {}",
                            if enabled.contains(&a) {
                                tr("停用", "Disable")
                            } else {
                                tr("启用", "Enable")
                            },
                            a.name
                        )
                    })
                    .collect::<Vec<_>>();
                list.push(tr("编辑其他 ACP 启动配置…", "Edit ACP launch settings…").into());
                (tr("自动发现 ACP", "Discover ACP agents"), list, None)
            }
            Menu::Background => {
                let mut names = vec![tr("默认背景", "Default background").to_owned()];
                names.extend(self.entries.iter().filter(|e| e.image).map(|e| e.file.clone()));
                (tr("战场背景", "Battle backdrop"), names, None)
            }
            Menu::Actor(_) => {
                let mut options = vec![tr("默认占位图", "Placeholder").to_string()];
                options.extend(
                    self.entries.iter().filter(|e| e.image == self.design.flat).map(|e| e.file.clone()),
                );
                (tr("绑定模型", "Choose an asset"), options, None)
            }
            Menu::Tool(k) => {
                let names = providers(crate::routing::slot(k));
                let selected = names.iter().position(|n| n == &self.panel.selected.provider);
                (crate::routing::label(k), names, selected)
            }
            Menu::Model(k) => {
                let mut names = models(&self.panel.selected.provider, crate::routing::slot(k));
                let selected = names.iter().position(|n| n == &self.panel.selected.model);
                if crate::discovery::NAMES.contains(&self.panel.selected.provider.as_str()) {
                    for id in names.iter_mut().skip(1) {
                        *id = crate::discovery::display(&self.panel.selected.provider, id);
                    }
                    names.push(if self.discovery.pending(&self.panel.selected.provider) {
                        tr("正在读取模型…", "Loading models…").into()
                    } else {
                        tr("刷新模型列表", "Refresh model list").into()
                    });
                }
                names[0] = tr("自动选择", "Auto").into();
                names.push(tr("输入其他模型 ID…", "Enter a model ID…").into());
                (tr("选择模型", "Choose a model"), names, selected)
            }
            Menu::Part => (
                tr("选择部件", "Choose a part"),
                self.spec().unwrap().parts.iter().map(|p| p.id.clone()).collect(),
                Some(self.active),
            ),
            Menu::Updates => {
                let update = &self.updater;
                let toggle = |v| if v { tr("已开启", "On") } else { tr("已关闭", "Off") };
                let first = if update.busy() {
                    &update.message
                } else if update.ready() {
                    tr("重启并升级", "Restart and update")
                } else if let Some(r) = &update.available {
                    &format!("{} v{}", tr("下载并校验", "Download and verify"), r.version)
                } else {
                    tr("检查更新", "Check for updates")
                };
                (
                    tr("软件更新", "Software update"),
                    vec![
                        first.to_string(),
                        format!(
                            "{}   ·   {}",
                            tr("启动时自动检查", "Check on startup"),
                            toggle(update.enabled)
                        ),
                        format!(
                            "{}   ·   {}",
                            tr("退出时自动升级", "Install on quit"),
                            toggle(update.automatic)
                        ),
                        format!(
                            "{}   ·   v{}",
                            tr("查看发布记录", "Release history"),
                            env!("CARGO_PKG_VERSION")
                        ),
                    ],
                    None,
                )
            }
            Menu::Language => (
                tr("语言", "Language"),
                Language::OPTIONS.iter().map(|l| l.label().to_owned()).collect(),
                Language::OPTIONS.iter().position(|option| *option == i18n::current()),
            ),
            Menu::Project => (
                tr("项目", "Project"),
                project_items(self).iter().map(|item| item.0.to_owned()).collect(),
                None,
            ),
            Menu::Add => {
                let mut items = labels(&[
                    tr("导入图片、.op、GLB 或 glTF…", "Import image, .op, GLB or glTF…"),
                    tr("新建 3D 模型", "New 3D model"),
                ]);
                if self.spec().is_some() {
                    items.extend(
                        [
                            tr("长方体", "Box"),
                            tr("球体", "Sphere"),
                            tr("圆柱", "Cylinder"),
                            tr("圆锥", "Cone"),
                            tr("圆环", "Torus"),
                            tr("胶囊", "Capsule"),
                        ]
                        .iter()
                        .map(|v| tr_format!("添加部件  /  {0}", "Add part  /  {0}", v)),
                    );
                }
                (tr("添加素材", "Add asset"), items, None)
            }
            Menu::View => (
                tr("视角", "View"),
                labels(&[
                    tr("默认透视", "Default perspective"),
                    tr("正面", "Front"),
                    tr("右侧", "Right"),
                    tr("俯视", "Top"),
                    tr("背面", "Back"),
                ]),
                None,
            ),
            Menu::Settings => (
                tr("工具设置", "Tool settings"),
                labels(&[
                    tr("模型调度", "Model routing"),
                    tr("本机工具", "Local tools"),
                    tr("执行记录", "Run history"),
                    tr("编辑 CLI / MCP 工具配置…", "Edit CLI / MCP settings…"),
                    tr("检查工具配置", "Check tool settings"),
                    tr("打开生成日志", "Open generation logs"),
                    tr("制作队列", "Task queue"),
                    tr("自动发现 ACP", "Discover ACP agents"),
                ]),
                None,
            ),
            Menu::Publish | Menu::Tuning => unreachable!(),
            Menu::Package if self.nonbattle() => (
                if self.draft_pending {
                    tr("打包原版 · 未含草稿", "Build original · Draft excluded")
                } else {
                    tr("打包当前游戏", "Build current game")
                },
                labels(&[
                    match std::env::consts::OS {
                        "macos" => crate::i18n::tr("macOS / Apple 芯片 .app", "macOS / Apple silicon .app"),
                        "windows" => crate::i18n::tr("Windows / 本机 .zip", "Windows / Local .zip"),
                        _ => crate::i18n::tr("Linux / 本机 .zip", "Linux / Local .zip"),
                    },
                    tr("Web / 离线网页 .zip", "Web / Offline site .zip"),
                ]),
                None,
            ),
            Menu::Package => (
                if self.lib.0.join(crate::battle::LIVE).exists()
                    || self.design.plan.as_ref().is_some_and(|p| p.game.is_some())
                {
                    tr("打包应用 · 战斗关卡", "Build game")
                } else {
                    tr("打包应用 · 交互式作品集", "Build interactive gallery")
                },
                labels(&crate::package::labels()),
                None,
            ),
            Menu::Developer => (
                tr("开发者工具", "Developer tools"),
                labels(&[
                    tr("命令行   ·   CLI", "Command line   ·   CLI"),
                    tr("MCP 服务   ·   stdio", "MCP server   ·   stdio"),
                    tr("自动发现 ACP", "Discover ACP agents"),
                    tr("接入外部工具…", "Connect tools…"),
                ]),
                None,
            ),
            Menu::CLI => (
                tr("命令行", "Command line"),
                labels(&[
                    tr("复制列出素材的命令", "Copy list assets command"),
                    tr("复制查看提供方的命令", "Copy providers command"),
                    tr("复制命令行帮助", "Copy help command"),
                    tr("打开可执行文件所在目录", "Show executable in folder"),
                ]),
                None,
            ),
            Menu::Mcp => (
                tr("MCP 服务 · stdio", "MCP server · stdio"),
                labels(&[
                    tr("复制 MCP 客户端配置", "Copy MCP client config"),
                    tr("复制服务启动命令", "Copy server command"),
                    tr("编辑外部工具配置…", "Edit tool settings…"),
                ]),
                None,
            ),
        }
    }
    fn choose_option(&mut self, m: Menu, i: usize) -> Result<()> {
        let exe = std::env::current_exe()?;
        let show = |p: &std::path::Path| crate::platform::open(p);
        let cmd = crate::platform::command(&exe, &self.lib.0);
        match m {
            Menu::Acp => {
                if let Some(a) = crate::acp::scan().get(i) {
                    anyhow::ensure!(self.busy.is_none(), tr("已有任务运行中", "A task is already running"));
                    let on = !crate::acp::enabled().contains(a);
                    let name = a.name.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    self.busy = Some((rx, std::time::Instant::now()));
                    std::thread::spawn(crate::i18n::inherit(move || {
                        let _ = tx.send(crate::acp::configure(&name, on));
                    }));
                } else {
                    let file = tools::support().join("acp.json");
                    if !file.exists() {
                        crate::library::atomic(&file, b"[]")?;
                    }
                    crate::platform::edit(file)?;
                }
            }
            Menu::Publish | Menu::Tuning => unreachable!(),
            Menu::Package => self.package(i)?,
            Menu::Background => {
                let name = if i == 0 {
                    String::new()
                } else {
                    self.entries
                        .iter()
                        .filter(|e| e.image)
                        .nth(i - 1)
                        .ok_or_else(|| anyhow::anyhow!(tr("图片已变化", "The image list changed")))?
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
                        .ok_or_else(|| anyhow::anyhow!(tr("素材已变化", "The asset list changed")))?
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
                    .ok_or_else(|| anyhow::anyhow!(tr("工具列表已变更", "The tool list changed")))?;
                if name != self.panel.selected.provider {
                    self.panel.selected = crate::routing::Target::new(&name, "");
                }
                if !self.settings.disabled.contains(&name) {
                    self.discovery.start(&name);
                }
            }
            Menu::Model(k) => {
                let name = self.panel.selected.provider.clone();
                let options = models(&name, crate::routing::slot(k));
                if crate::discovery::NAMES.contains(&name.as_str()) && i == options.len() {
                    self.discovery.start(&name);
                    self.note(tr("正在刷新模型列表…", "Refreshing models…"));
                    return Ok(());
                }
                let model = if let Some(option) = options.get(i) {
                    option.clone()
                } else {
                    let Some(id) = crate::platform::model_id()? else {
                        return Ok(());
                    };
                    id
                };
                self.panel.selected.model = model;
            }
            Menu::Part => self.active = i,
            Menu::Add => match i {
                0 => self.choose(false)?,
                1 => self.blank()?,
                _ => self.add(i - 2)?,
            },
            Menu::Updates => {
                anyhow::ensure!(
                    !(self.updater.ready() && i == 0 && self.busy.is_some()),
                    "{}",
                    tr("请等待制作完成", "Wait for generation to finish")
                );
                self.updater.action(i)?;
                if i != 3 {
                    self.open_menu(Menu::Updates)
                }
            }
            Menu::Language => {
                i18n::select(Language::OPTIONS[i])?;
                self.status.clear();
                self.lab.log.clear();
                // Refresh names in the built-in encounter without resetting a playtest.
                if self.mode == 3
                    && !self.lib.0.join(crate::battle::DRAFT).exists()
                    && !self.lib.0.join(crate::battle::LIVE).exists()
                {
                    self.lab.script = crate::battle::Rules::default();
                }
            }
            Menu::Project => {
                if let Some(item) = project_items(self).get(i) {
                    return (item.2)(self);
                }
            }
            Menu::View => {
                let (yaw, pitch) = [(28., 12.), (0., 0.), (90., 0.), (0., 84.), (180., 0.)][i];
                self.camera = Camera { yaw, pitch, zoom: 1. };
            }
            Menu::Settings | Menu::Mcp if (m == Menu::Settings && i == 3) || (m == Menu::Mcp && i == 2) => {
                let _ = tools::extras();
                crate::platform::edit(tools::tools_path())?;
            }
            Menu::Settings => match i {
                0..=2 => self.show_dispatch(i),
                6 => self.show_dispatch(3),
                7 => self.open_menu(Menu::Acp),
                4 => {
                    let n = tools::extras()?.len();
                    self.note(tr_format!(
                        "已读取 {0} 个外部工具，内置工具可直接选择",
                        "External tools loaded: {0}. Built-in tools are ready.",
                        n
                    ))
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
                self.note(tr("命令已复制", "Command copied"))
            }
            Menu::Mcp => {
                let config =
                    json!({"mcpServers":{"op-nova":{"command":exe,"args":["--project",self.lib.0,"mcp"]}}});
                let text =
                    if i == 0 { serde_json::to_string_pretty(&config)? } else { format!("{cmd} mcp") };
                tools::copy(&text)?;
                self.note(tr("已复制到剪贴板", "Copied to clipboard"))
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
        let projects = if m == Menu::Project { project_items(self) } else { vec![] };
        for (i, name) in options.into_iter().enumerate().skip(start).take(count) {
            let chosen = Some(i) == selected;
            let mut label = row().gap(10.).flex_1().min_w(0.);
            let project = projects.get(i).copied();
            if let Some(item) = project {
                label = label.child(ico(item.1, 16., 0xb6bed5));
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
                choice = choice.child(txt(tr("网页导入", "Web import"), 11., MUTED, 500));
            } else if m == Menu::Developer && i < 2 {
                choice = choice.child(ico("M9 6l6 6-6 6", 14., MUTED));
            }
            sheet = sheet.child(action(choice, v, ("option", i), move |s| {
                if let Some(item) = project { (item.2)(s) } else { s.choose_option(m, i) }
            }));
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
    fn language_menu(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let width = 630f32.min(w - 24.);
        let height = 393.;
        let cell = (width - 56.) / 3.;
        let mut sheet = glass(pos((w - width) * 0.5, (h - height) * 0.5, width, height), 0.99)
            .child(pos(22., 19., width - 90., 28.).child(title(tr("语言", "Language"))))
            .child(action(pos(width - 53., 12., 35., 34.).child(ico_btn(CLOSE)), v, "close", |_| Ok(())));
        for (i, &language) in Language::OPTIONS.iter().enumerate() {
            let current = language == i18n::current();
            let slot = i.saturating_sub(1);
            let (x, y, size) = if i == 0 {
                (20., 59., width - 40.)
            } else {
                (20. + (slot % 3) as f32 * (cell + 8.), 109. + (slot / 3) as f32 * 45., cell)
            };
            let tag = if i == 0 { i18n::resolved().label() } else { language.code() };
            let button = subtle(
                pos(x, y, size, 38.)
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px(11.)
                    .bg(c(if current { ACTIVE } else { FIELD })),
            )
            .child(txt(language.label(), 14., if current { LILAC } else { INK }, 600))
            .child(if current {
                row().child(ico("M5 12l4 4 10-10", 16., LILAC))
            } else {
                row().child(txt(tag, 11., MUTED, 500))
            });
            sheet =
                sheet.child(action(button, v, ("option", i), move |s| s.choose_option(Menu::Language, i)));
        }
        pos(0., 0., w, h)
            .child(action(
                div().size_full().bg(Color::rgba_u8(5, 6, 16, 0.68)),
                v,
                "dismiss-language",
                |_| Ok(()),
            ))
            .child(sheet)
    }
    pub(super) fn popup(&self, v: &Entity<Self>, m: Menu, w: f32, h: f32) -> Div {
        if m == Menu::Tuning {
            return self.tuning_dialog(v, w, h);
        }
        if m == Menu::Language {
            return self.language_menu(v, w, h);
        }
        if m == Menu::Publish {
            return self.publish_panel(v, w, h);
        }
        let (heading, options, current) = self.choices(m);
        let n = options.len();
        if let Some(anchor) = self.menu_anchor {
            return self.dropdown(v, m, Rect::xywh(0., 0., w, h), anchor, options, current);
        }
        let page = 9;
        let start = self.offset.min(n.saturating_sub(1) / page * page);
        let pages = n.div_ceil(page);
        let count = (n - start).min(page);
        let height = 88.
            + if m == Menu::Package { 49. } else { 0. }
            + count as f32 * 45.
            + if pages > 1 { 45. } else { 0. }
            + if m == Menu::Updates { 32. } else { 0. };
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
        if m == Menu::Package {
            let platforms = chip(352., 43., ACTIVE)
                .px(12.)
                .justify_between()
                .child(row().child(ico(SEND, 16., LILAC)).child(txt(
                    tr("小游戏发布", "Game platforms"),
                    14.,
                    INK,
                    650,
                )))
                .child(
                    row()
                        .child(txt(
                            tr_format!("{0} 个平台", "{0} channels", crate::publish::CHANNELS.len()),
                            12.,
                            LILAC,
                            550,
                        ))
                        .child(ico("M9 6l6 6-6 6", 14., LILAC)),
                );
            sheet = sheet
                .child(action(platforms, v, "publish-center", |s| s.select_channel(s.publishing.selected)));
        }
        if m == Menu::Updates {
            sheet = sheet.child(txt(short(&self.updater.message, 40), 12., LILAC, 500));
        }
        for (i, name) in options.into_iter().enumerate().skip(start).take(count) {
            let selected = current == Some(i);
            let hint = match m {
                Menu::Tool(_) => match name.as_str() {
                    "Google Flow" => tr("网页 + 导入", "Web + import"),
                    "Codex" | "Antigravity" | "Claude Code" => "CLI",
                    _ => tr("自定义", "Custom"),
                },
                _ => {
                    if selected {
                        tr("已选", "Selected")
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
                base.child(txt(&name, 14., INK, 550)).child(txt(hint, 11., LILAC, 600))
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
