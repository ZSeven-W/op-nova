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

    pub(super) fn publish_panel(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let state = &self.publishing;
        let id = CHANNELS[state.selected];
        let info = &state.info;
        let ready = info["state"] == "prepared";
        let uploaded = info["state"] == "uploaded" || info["state"] == "preview";
        let installed = publish::executable(id).is_some();
        let mut sheet = glass(pos((w - 680.) / 2., (h - 420.) / 2., 680., 420.), 0.99)
            .child(pos(24., 21., 610., 30.).child(title(tr("小游戏发布", "Game platforms"))))
            .child(action(pos(617., 15., 38., 36.).child(ico_btn(CLOSE)), v, "publish-close", |_| Ok(())))
            .child(pos(0., 60., 680., 1.).bg(c(LINE)))
            .child(pos(213., 61., 1., 359.).bg(c(LINE)));
        let colors = [0x6ee6da, 0xff7186, 0x66dd97, 0x7fd5ff, 0x6bdce6];
        for (i, key) in CHANNELS.iter().enumerate() {
            let active = i == state.selected;
            let d = pos(14., 78. + 55. * i as f32, 185., 46.)
                .flex_row()
                .items_center()
                .px(13.)
                .gap(11.)
                .rounded(10.)
                .bg(c(if active { ACTIVE } else { PANEL }))
                .child(div().w(7.).h(7.).rounded(4.).bg(c(colors[i])))
                .child(txt(
                    publish::label(key),
                    14.,
                    if active { INK } else { 0xc8c9d9 },
                    if active { 650 } else { 500 },
                ));
            sheet = sheet.child(if state.pending {
                d
            } else {
                action(d, v, ("publish-channel", i), move |s| s.select_channel(i))
            });
        }
        sheet = sheet.child(action(
            subtle(pos(22., 361., 159., 34.).flex_row().items_center().gap(7.).px(8.))
                .child(ico("M14 6l-6 6 6 6", 14., MUTED))
                .child(txt(tr("返回打包", "Back to build"), 13., MUTED, 500)),
            v,
            "publish-back",
            |s| {
                s.open_menu(Menu::Package);
                Ok(())
            },
        ));
        let mut body = pos(235., 80., 419., 320.);
        let name = if id == "wxgame" {
            tr("小游戏工程", "Game project")
        } else if id == "douyin" {
            tr("H5 转换源包", "H5 source")
        } else {
            "H5 ZIP"
        };
        body = body
            .child(
                pos(0., 0., 418., 25.)
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(title(publish::label(id)))
                    .child(txt(name, 12., LILAC, 550)),
            )
            .child(pos(0., 35., 419., 22.).child(txt(publish::detail(id), 13., MUTED, 450)));
        let cli = if installed { tr("已检测到", "Found") } else { tr("未检测到", "Missing") };
        body = body.child(
            pos(0., 68., 418., 37.)
                .flex_row()
                .items_center()
                .justify_between()
                .rounded(8.)
                .bg(c(FIELD))
                .px(10.)
                .child(txt(
                    format!("{cli}  ·  {}", publish::tool(id)),
                    12.,
                    if installed { 0x82e4c8 } else { MUTED },
                    500,
                ))
                .child(action(
                    platform_link(tr("接入指南", "Setup guide"), GUIDE),
                    v,
                    "channel-guide",
                    move |s| {
                        s.open_menu(Menu::Publish);
                        crate::platform::open(publish::guide(id))
                    },
                )),
        );
        let profile = &state.profile;
        if matches!(id, "taptap" | "wxgame") {
            for second in [false, true] {
                let (field, value) = if !second {
                    ("AppID", &profile.appid)
                } else if id == "taptap" {
                    ("Dev ID", &profile.dev_id)
                } else {
                    (tr("版本", "Version"), &profile.version)
                };
                let text = if value.is_empty() {
                    format!("{} {field}", tr("粘贴", "Paste"))
                } else {
                    format!("{field}  {}", short(value, 18))
                };
                let d = pos(if second { 214. } else { 0. }, 120., 204., 35.)
                    .rounded(8.)
                    .bg(c(FIELD))
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .child(txt(text, 12., INK, 500));
                body = body.child(if state.pending {
                    d
                } else {
                    action(d, v, ("channel-field", second as usize), move |s| s.paste_channel_field(second))
                });
            }
        } else {
            body = body.child(pos(0., 127., 418., 25.).child(txt(
                tr("使用官方 CLI 当前登录的账号", "Uses the account signed in to the official CLI."),
                13.,
                MUTED,
                450,
            )));
        }
        let summary = if state.pending {
            tr("正在处理，请稍候…", "Working…").to_string()
        } else if uploaded {
            tr("已收到平台回执 · 未公开发布", "Platform receipt received. Not published.").to_string()
        } else if ready {
            format!(
                "{}   ·   {:.2} MiB   ·   {}",
                short(info["name"].as_str().unwrap_or(""), 16),
                info["bytes"].as_u64().unwrap_or_default() as f64 / 1048576.,
                if info["portrait"] == true { tr("竖屏", "Portrait") } else { tr("横屏", "Landscape") }
            )
        } else {
            tr("先生成本地包，再确认是否上传", "Build locally, then confirm the upload.").to_string()
        };
        body = body.child(pos(0., 179., 418., 24.).child(txt(
            summary,
            14.,
            if uploaded { 0x81f0ca } else { INK },
            580,
        )));
        let note = if !state.message.is_empty() {
            &state.message
        } else if uploaded {
            tr("回执可复制，后续操作请前往平台后台", "Copy the receipt and continue in the portal.")
        } else if !profile.ready(id) {
            tr("可先离线打包，上传前请粘贴上方两项", "Paste both values before building for upload.")
        } else if id == "douyin" {
            tr("H5 源包需通过小站 CLI 转换后上传", "The official CLI converts this H5 source.")
        } else if !installed {
            tr("可离线打包，直传需要安装对应 CLI", "Local builds work without the upload CLI.")
        } else {
            tr("不会自动提审或公开发布", "No automatic release or review submission.")
        };
        body = body.child(pos(0., 211., 418., 22.).child(txt(
            short(note, if note.is_ascii() { 60 } else { 31 }),
            12.,
            if state.message.is_empty() { MUTED } else { 0xff999f },
            500,
        )));
        if !state.pending {
            let mut buttons = row().gap(8.);
            if ready || uploaded {
                let path = info["path"].as_str().unwrap_or("").to_string();
                buttons = buttons.child(action(
                    chip(100., 38., FIELD).child(txt(tr("查看包", "Show ZIP"), 13., INK, 550)),
                    v,
                    "show-package",
                    move |s| {
                        s.open_menu(Menu::Publish);
                        crate::platform::reveal(&path)
                    },
                ));
            }
            let build_text = if ready || uploaded {
                tr("重新打包", "Rebuild")
            } else {
                tr("本地打包", "Build ZIP")
            };
            buttons = buttons.child(action(
                chip(116., 38., if ready || uploaded { FIELD } else { PRIMARY })
                    .child(txt(build_text, 13., INK, 580)),
                v,
                "channel-build",
                |s| s.publish_job(false),
            ));
            if ready && installed && profile.ready(id) && state.message.is_empty() {
                buttons = buttons.child(action(
                    chip(154., 38., PRIMARY).child(ico(SEND, 15., INK)).child(txt(
                        tr("确认上传", "Confirm upload"),
                        13.,
                        INK,
                        600,
                    )),
                    v,
                    "channel-upload",
                    |s| s.publish_job(true),
                ));
            } else if uploaded {
                let receipt = info["receipt"].to_string();
                buttons = buttons.child(action(
                    chip(142., 38., PRIMARY).child(txt(tr("复制回执", "Copy receipt"), 13., INK, 550)),
                    v,
                    "copy-receipt",
                    move |s| {
                        s.open_menu(Menu::Publish);
                        tools::copy(&receipt)
                    },
                ));
            }
            body = body.child(pos(0., 279., 419., 40.).child(buttons));
        }
        body = body.child(action(
            platform_link(tr("打开平台后台", "Open portal"), GLOBE).absolute().left(-7.).top(235.),
            v,
            "channel-site",
            move |s| {
                s.open_menu(Menu::Publish);
                crate::platform::open(publish::portal(id))
            },
        ));
        sheet = sheet.child(body);
        pos(0., 0., w, h)
            .child(action(
                div().size_full().bg(Color::rgba_u8(4, 5, 14, 171. / 255.)),
                v,
                "dismiss-publish",
                |_| Ok(()),
            ))
            .child(sheet)
    }
}
