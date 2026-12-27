use super::*;
use crate::publish::{self, CHANNELS};

const GUIDE: &str =
    "M12 6C9 4 6 3.5 2 4.5V19C6 18 9 18.5 12 20C15 18.5 18 18 22 19V4.5C18 3.5 15 4 12 6ZM12 6V20";

fn platform_link(label: &'static str, symbol: &'static str) -> Div {
    subtle(row().h(29.).px(7.).gap(6.)).child(ico(symbol, 15., LILAC)).child(txt(label, 12., LILAC, 550))
}

impl Nova {
    fn paste_channel_field(&mut self, second: bool) -> Result<()> {
        let mut p = self.publishing.profile.clone();
        let id = CHANNELS[self.publishing.selected];
        let val = crate::platform::paste()?.trim().to_string();
        if !second {
            p.appid = val
        } else if id == "taptap" {
            p.dev_id = val
        } else {
            p.version = val
        }
        match p.save(&self.lib, id) {
            Ok(()) => {
                self.publishing.info = serde_json::Value::Null;
                self.publishing.message.clear();
            }
            Err(e) => self.publishing.message = e.to_string(),
        }
        self.open_menu(Menu::Publish);
        self.publishing.profile = publish::Profile::load(&self.lib, id)?;
        Ok(())
    }

    fn select_place(&mut self) -> Result<()> {
        self.open_menu(Menu::Publish);
        if self.publishing.place.is_some() {
            self.publishing.place = None;
        } else if let Some(p) = crate::platform::choose_place()? {
            self.publishing.place = Some(p);
        } else {
            return Ok(());
        }
        self.publishing.info = serde_json::Value::Null;
        self.publishing.preview = None;
        self.publishing.message.clear();
        self.publishing.copied = false;
        Ok(())
    }

    pub(super) fn publish_panel(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let p = &self.publishing;
        let id = CHANNELS[p.selected];
        let info = &p.info;
        let place = p.place.is_some();
        let handoff = crate::creator::creator(id) && !place;
        let ready = info["state"] == "prepared";
        let sent = matches!(info["state"].as_str(), Some("uploaded" | "preview" | "saved"));
        let installed = !handoff && publish::executable(id).is_some();
        let (symbol, tone) = mark(id);
        let mut sheet = glass(pos((w - 840.) * 0.5, (h - 548.) * 0.5, 840., 548.), 1.)
            .overflow_hidden()
            .child(pos(0., 0., 246., 548.).bg(c(0x161926)))
            .child(pos(245., 0., 1., 548.).bg(c(0x2b2e42)))
            .child(
                pos(25., 17., 210., 34.)
                    .flex_row()
                    .gap(10.)
                    .items_center()
                    .child(ico(LAYERS, 17., LILAC))
                    .child(title(tr("小游戏发布", "Game platforms"))),
            )
            .child(action(
                subtle(pos(787., 16., 34., 34.).flex_row().items_center().justify_center())
                    .child(ico(CLOSE, 16., MUTED)),
                v,
                "publish-close",
                |_| Ok(()),
            ))
            .child(pos(23., 265., 198., 1.).bg(c(0x2d3041)))
            .child(pos(23., 490., 198., 1.).bg(c(0x2d3041)));
        for (i, &key) in CHANNELS.iter().enumerate() {
            let active = i == p.selected;
            let (glyph, color) = mark(key);
            let y = 57. + 40. * i as f32 + if i >= 5 { 18. } else { 0. };
            let name = if key == "youtube" { "YouTube Playables" } else { publish::label(key) };
            let mut d = pos(12., y, 221., 37.)
                .flex_row()
                .items_center()
                .gap(12.)
                .px(14.)
                .rounded(9.)
                .child(ico(glyph, 17., color))
                .child(txt(
                    name,
                    fit(name, 159., 13.5),
                    if active { INK } else { 0xc2c5d6 },
                    if active { 640 } else { 510 },
                ));
            if active {
                d = d.bg(c(0x302e4d)).child(pos(0., 9., 3., 19.).bg(c(0xad90ff)).rounded(2.));
            } else {
                d = subtle(d)
            }
            sheet = sheet.child(if p.pending {
                d
            } else {
                action(d, v, ("publish-channel", i), move |s| s.select_channel(i))
            });
        }
        sheet = sheet.child(action(
            subtle(pos(13., 501., 218., 35.).flex_row().items_center().gap(10.).px(12.))
                .child(ico("M14 5l-7 7 7 7", 16., MUTED))
                .child(txt(tr("返回打包", "Back to build"), 13., MUTED, 520)),
            v,
            "publish-back",
            |s| {
                s.open_menu(Menu::Package);
                Ok(())
            },
        ));
        let format = match id {
            "wxgame" => tr("小游戏工程", "Game project"),
            "douyin" => tr("H5 转换源包", "H5 source"),
            "youtube" => "Playables SDK   /   HTML5",
            "playground" => "PNG   /   JPG   /   TXT",
            "unity-spark" => "GLB   /   glTF   /   PNG   /   JPG",
            "roblox" if place => "Roblox Open Cloud   /   Place",
            "roblox" => "Build   /   Roblox Studio",
            "meta-horizon" => "Create   /   Studio   /   Quest PWA",
            _ => "H5 ZIP",
        };
        let mut body = pos(276., 30., 532., 490.)
            .child(
                pos(0., 0., 50., 50.)
                    .rounded(14.)
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .bg(Color { a: 0.105, ..c(tone) })
                    .child(ico(symbol, 27., tone)),
            )
            .child(pos(65., 0., 415., 28.).child(txt(publish::label(id), 21., INK, 670)))
            .child(pos(66., 31., 415., 20.).child(txt(format, 12., tone, 560)));
        body = body.child(blurb(68., publish::detail(id), 14., 0xc3c6d8));
        let mut card = pos(0., 129., 532., 156.)
            .bg(c(0x1a1d2b))
            .rounded(14.)
            .border_1()
            .border_color(c(0x2c3042))
            .overflow_hidden();
        if handoff {
            let (a, b) = match id {
                "youtube" => ("index.html   +   youtube.js", "runtime.js   +   game.js"),
                "playground" => ("Preview.png", "PNG   /   JPG"),
                "unity-spark" => ("Assets   /   GLB   +   glTF", "PNG   /   JPG"),
                "roblox" => ("Studio   /   GLB   +   glTF", "PNG   /   JPG"),
                _ => ("manifest.webmanifest", "sw.js   +   index.html"),
            };
            if ready {
                let portrait = info["portrait"] == true;
                let mut x = 21.;
                if let Some(preview) = p.preview.as_ref() {
                    let (width, height) = if portrait { (72., 128.) } else { (210., 118.125) };
                    card = card.child(
                        pos(15., (154. - height) / 2., width, height)
                            .rounded(8.)
                            .overflow_hidden()
                            .child(design_ui::backdrop(width, height, Some(preview))),
                    );
                    x += width + 13.;
                }
                let width = 510. - x;
                let name = short(info["name"].as_str().unwrap_or(""), 16);
                card =
                    card.child(pos(x, 25., width, 23.).child(txt(&name, fit(&name, width, 16.), INK, 640)));
                let meta = format!(
                    "{}   ·   {}   ·   {:.2} MiB",
                    info["dimension"].as_str().unwrap_or(""),
                    if portrait { tr("竖屏", "Portrait") } else { tr("横屏", "Landscape") },
                    mib(info)
                );
                card = card.child(pos(x, 58., width, 24.).child(txt(meta, 13., MUTED, 500)));
                let entries = info["handoff"]["assets"].as_array().map_or(0, Vec::len);
                let status = if entries > 0 {
                    format!("Prompt.txt   +   {entries} {}", tr("素材", "Assets"))
                } else if p.preview.is_some() {
                    "Prompt.txt   +   Preview.png".into()
                } else {
                    "Prompt.txt".into()
                };
                card = card.child(pos(x, 98., width, 24.).child(txt(
                    &status,
                    fit(&status, width, 13.),
                    0x89ddc6,
                    550,
                )));
            } else {
                let outputs = [
                    (SPARK, "Prompt.txt"),
                    (if id == "playground" { PHOTO } else { CUBE }, a),
                    (if matches!(id, "youtube" | "meta-horizon") { GLOBE } else { PHOTO }, b),
                ];
                for (i, (glyph, value)) in outputs.iter().enumerate() {
                    let y = 13. + 44. * i as f32;
                    card = card.child(
                        pos(20., y, 486., 40.)
                            .flex_row()
                            .items_center()
                            .gap(12.)
                            .child(ico(glyph, 17., if i == 0 { LILAC } else { MUTED }))
                            .child(txt(*value, 13., INK, 520)),
                    );
                    if i != 2 {
                        card = card.child(pos(48., y + 42., 462., 1.).bg(c(0x2b2e41)))
                    }
                }
            }
        } else {
            let cli = if installed { tr("已检测到", "Found") } else { tr("未检测到", "Missing") };
            let top = if let Some(path) = p.place.as_ref() {
                short(path.file_name().and_then(|f| f.to_str()).unwrap_or("Place"), 28)
            } else {
                publish::tool(id).into()
            };
            card = card.child(
                pos(20., 17., 492., 30.)
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        row()
                            .child(ico(if place { FOLDER } else { TERMINAL_MARK }, 17., LILAC))
                            .child(txt(top, 13., INK, 610)),
                    )
                    .child(txt(cli, 12., if installed { 0x8cdec7 } else { MUTED }, 550)),
            );
            card = card.child(pos(20., 61., 492., 1.).bg(c(0x303347)));
            if matches!(id, "taptap" | "wxgame" | "roblox") {
                for second in [false, true] {
                    let x = if second { 272. } else { 19. };
                    if place && second {
                        let auth = if crate::roblox::has_key() {
                            tr("已检测到", "Found")
                        } else {
                            tr("未检测到", "Missing")
                        };
                        card = card.child(
                            pos(x, 82., 238., 44.).flex_row().items_center().justify_center().child(txt(
                                format!("API Key   ·   {auth}"),
                                13.,
                                MUTED,
                                520,
                            )),
                        );
                        continue;
                    }
                    let (field, value) = match (id, second) {
                        ("roblox", false) => ("Place ID", &p.profile.appid),
                        (_, false) => ("AppID", &p.profile.appid),
                        ("taptap", true) => ("Dev ID", &p.profile.dev_id),
                        _ => (tr("版本", "Version"), &p.profile.version),
                    };
                    let text = if value.is_empty() {
                        format!("{}  {field}", tr("粘贴", "Paste"))
                    } else {
                        format!("{field}   {}", short(value, 21))
                    };
                    let d = pos(x, 82., 240., 44.)
                        .rounded(9.)
                        .bg(c(0x24283b))
                        .border_1()
                        .border_color(c(LINE))
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .child(txt(&text, fit(&text, 215., 13.), INK, 540));
                    card = card.child(if p.pending {
                        d
                    } else {
                        action(d, v, ("channel-field", second as usize), move |s| {
                            s.paste_channel_field(second)
                        })
                    });
                }
            } else {
                let note =
                    tr("使用官方 CLI 当前登录的账号", "Uses the account signed in to the official CLI.");
                card =
                    card.child(pos(20., 92., 492., 34.).child(txt(note, fit(note, 492., 13.), MUTED, 490)));
            }
        }
        body = body.child(card);
        let mut links = pos(-6., 302., 544., 36.).flex_row().items_center().gap(12.);
        let open = if handoff {
            tr("打开平台", "Open platform")
        } else {
            tr("打开平台后台", "Open portal")
        };
        let site = if place { publish::console(id) } else { publish::portal(id) };
        links = links.child(action(platform_link(open, GLOBE), v, "channel-site", move |s| {
            s.open_menu(Menu::Publish);
            crate::platform::open(site)
        }));
        if id == "youtube" || id == "unity-spark" {
            let label =
                if id == "youtube" { tr("开发者后台", "Developer portal") } else { "→ Playground" };
            links = links.child(action(platform_link(label, LAYERS), v, "channel-console", move |s| {
                s.open_menu(Menu::Publish);
                crate::platform::open(publish::console(id))
            }));
        }
        if id == "roblox" && !p.pending {
            links = links.child(action(
                platform_link(
                    if place { "Roblox Build" } else { tr("选择 Place", "Choose Place") },
                    if place { BACK } else { FOLDER },
                ),
                v,
                "select-place",
                Self::select_place,
            ));
        }
        links = links.child(action(
            platform_link(tr("接入指南", "Setup guide"), GUIDE),
            v,
            "channel-guide",
            move |s| {
                s.open_menu(Menu::Publish);
                crate::platform::open(publish::guide(id))
            },
        ));
        body = body.child(links).child(pos(0., 351., 532., 1.).bg(c(0x2b2e42)));
        let summary = if p.pending {
            tr("正在处理，请稍候…", "Working…").to_string()
        } else if sent {
            tr("已收到平台回执 · 未公开发布", "Platform receipt received. Not published.").to_string()
        } else if ready && handoff {
            tr("创作包已就绪 · 尚未上传", "Creator kit ready. Nothing uploaded.").to_string()
        } else if ready {
            format!(
                "{}   ·   {:.2} MiB   ·   {}",
                short(info["name"].as_str().unwrap_or(""), 18),
                mib(info),
                if place {
                    "Roblox Studio"
                } else if info["portrait"] == true {
                    tr("竖屏", "Portrait")
                } else {
                    tr("横屏", "Landscape")
                }
            )
        } else if handoff {
            tr("生成本地创作包", "Prepare a local creator kit").into()
        } else {
            tr("先生成本地包，再确认是否上传", "Build locally, then confirm the upload.").into()
        };
        body = body.child(pos(0., 371., 532., 24.).child(txt(
            &summary,
            fit(&summary, 520., 15.),
            if sent || ready { 0x89e5c9 } else { INK },
            610,
        )));
        let note = if !p.message.is_empty() {
            &p.message
        } else if sent {
            tr("回执可复制，后续操作请前往平台后台", "Copy the receipt and continue in the portal.")
        } else if p.copied {
            tr("已复制到剪贴板", "Copied to clipboard")
        } else if handoff && ready {
            tr("请在平台内完成导入", "Complete the import on the platform")
        } else if handoff {
            tr("仅使用当前游戏和已绑定的素材", "Uses only the current game and its linked assets.")
        } else if place && !crate::roblox::has_key() {
            tr("请设置 OP_NOVA_ROBLOX_API_KEY", "Set OP_NOVA_ROBLOX_API_KEY")
        } else if place {
            tr("仅保存未发布版本", "Save an unpublished revision only")
        } else if !p.profile.ready(id) {
            tr("可先离线打包，上传前请粘贴上方两项", "Paste both values before building for upload.")
        } else if id == "douyin" {
            tr("H5 源包需通过小站 CLI 转换后上传", "The official CLI converts this H5 source.")
        } else if !installed {
            tr("可离线打包，直传需要安装对应 CLI", "Local builds work without the upload CLI.")
        } else {
            tr("不会自动提审或公开发布", "No automatic release or review submission.")
        };
        body = body.child(blurb(399., note, 12.5, if p.message.is_empty() { MUTED } else { 0xff999f }));
        if !p.pending {
            let mut buttons = pos(0., 449., 532., 41.).flex_row().items_center().gap(9.).justify_end();
            if ready || sent {
                let path = info["path"].as_str().unwrap_or("").to_string();
                buttons = buttons.child(action(
                    button(107., tr("查看包", "Show ZIP"), FIELD, None),
                    v,
                    "show-package",
                    move |s| {
                        s.open_menu(Menu::Publish);
                        crate::platform::reveal(&path)
                    },
                ));
                if let Some(kit) = info["kit"].as_str() {
                    let dir = kit.to_owned();
                    buttons = buttons.child(action(
                        button(106., tr("素材", "Assets"), FIELD, Some(FOLDER)),
                        v,
                        "show-kit",
                        move |s| {
                            s.open_menu(Menu::Publish);
                            crate::platform::open(&dir)
                        },
                    ));
                }
            }
            let label = if ready || sent {
                tr("重新打包", "Rebuild")
            } else if handoff {
                tr("生成创作包", "Build kit")
            } else {
                tr("本地打包", "Build ZIP")
            };
            buttons = buttons.child(action(
                button(
                    if ready || sent { 116. } else { 168. },
                    label,
                    if ready || sent { FIELD } else { PRIMARY },
                    if ready || sent { None } else { Some(CUBE) },
                ),
                v,
                "channel-build",
                |s| s.publish_job(false),
            ));
            if ready && handoff {
                let prompt = info["prompt"].as_str().unwrap_or("").to_string();
                buttons = buttons.child(action(
                    button(163., tr("复制创意", "Copy prompt"), PRIMARY, Some(COPY_MARK)),
                    v,
                    "copy-prompt",
                    move |s| {
                        s.open_menu(Menu::Publish);
                        tools::copy(&prompt)?;
                        s.publishing.copied = true;
                        Ok(())
                    },
                ));
            } else if ready && installed && p.profile.ready(id) && p.message.is_empty() {
                buttons = buttons.child(action(
                    button(
                        198.,
                        if place {
                            tr("仅保存未发布版本", "Save an unpublished revision only")
                        } else {
                            tr("确认上传", "Confirm upload")
                        },
                        PRIMARY,
                        Some(SEND),
                    ),
                    v,
                    "channel-upload",
                    |s| s.publish_job(true),
                ));
            } else if sent {
                let receipt = info["receipt"].to_string();
                buttons = buttons.child(action(
                    button(158., tr("复制回执", "Copy receipt"), PRIMARY, Some(COPY_MARK)),
                    v,
                    "copy-receipt",
                    move |s| {
                        s.open_menu(Menu::Publish);
                        tools::copy(&receipt)
                    },
                ));
            }
            body = body.child(buttons);
        }
        pos(0., 0., w, h)
            .child(action(
                div().size_full().bg(Color::rgba_u8(4, 5, 14, 170. / 255.)),
                v,
                "dismiss-publish",
                |_| Ok(()),
            ))
            .child(sheet.child(body))
    }
}

fn mib(v: &serde_json::Value) -> f64 {
    v["bytes"].as_u64().unwrap_or_default() as f64 / 1048576.
}
fn fit(label: &str, w: f32, size: f32) -> f32 {
    let units = label
        .chars()
        .map(|c| {
            if c.is_ascii() {
                0.58
            } else if c as u32 >= 0x3000 {
                1.
            } else {
                0.71
            }
        })
        .sum::<f32>();
    size.min(w / units.max(1.)).max(10.5)
}
fn button(w: f32, label: &str, fill: u32, symbol: Option<&'static str>) -> Div {
    let mut b = chip(w, 40., fill);
    let mut text_width = w - 18.;
    if let Some(symbol) = symbol
        && fit(label, w - 38., 13.) >= 11.5
    {
        b = b.child(ico(symbol, 16., INK));
        text_width -= 22.;
    }
    b.child(txt(label, fit(label, text_width, 13.), INK, 590))
}
fn blurb(y: f32, s: &str, size: f32, col: u32) -> Div {
    let mut d = pos(0., y, 532., 47.).overflow_hidden();
    for (i, r) in design_ui::wrap(s, 510. / size).iter().take(2).enumerate() {
        d = d.child(pos(0., (size + 5.) * i as f32, 531., size + 6.).child(txt(
            &s[r.clone()],
            size,
            col,
            470,
        )));
    }
    d
}
const TERMINAL_MARK: &str = "M3 4h18v16H3zM7 9l3 3-3 3M13 15h4";
const COPY_MARK: &str = "M8 8h12v13H8zM15 5V3H3v13h2";
fn mark(id: &str) -> (&'static str, u32) {
    match id {
        "douyin" => {
            ("M10 16a4 4 0 1 1-4-4M10 16V3h4c.5 3 2 5 6 5v4c-2 0-4-.6-6-2v6a8 8 0 0 1-1 4", 0x67dfd5)
        }
        "xiaohongshu" => ("M6 3h14v18H6c-2 0-3-2-3-4V7c0-2 1-4 3-4ZM8 3v18M12 9h4m-4 4h3", 0xff8294),
        "wxgame" => ("M3 4h18v16H3zM6 12h6M9 9v6M15 13h.1M18 10h.1", 0x79deb0),
        "btoy" => (
            "M5 6h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2ZM7 3l3 3m7-3-3 3M8 11v3m8-3v3",
            0x7ebef5,
        ),
        "taptap" => ("M4 5h16v5h-5v9H9v-9H4z", 0x7adce8),
        "youtube" => ("M3 8Q3 5 7 5H17Q21 5 21 8V16Q21 19 17 19H7Q3 19 3 16ZM10 9l5 3-5 3z", 0xff7e86),
        "playground" => (SPARK, 0xf7c777),
        "unity-spark" => (CUBE, 0xc5cbde),
        "roblox" => ("M6 2l16 4-4 16-16-4zM10 9l5 1-1 5-5-1z", 0x9bbaff),
        _ => ("M2 15C3 6 7 4 11 10L15 16C18 21 23 19 21 12C19 4 15 5 12 10L8 16C5 21 1 19 2 15Z", 0x87baff),
    }
}
