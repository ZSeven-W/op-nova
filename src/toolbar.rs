//! Title bar actions shared by the design, art and combat workspaces.
use super::*;

impl Nova {
    pub(super) fn bar(&self, v: &Entity<Self>, w: f32, win: &Window) -> Div {
        let folder = if self.default_project {
            tr("设计实验室", "Design Lab").into()
        } else {
            self.lib.0.file_name().unwrap_or_default().to_string_lossy()
        };
        let compact = w < 1190. && self.title_inset > 0.;
        let heading = row()
            .gap(if compact { 6. } else { 10. })
            .child(crate::art::Brand)
            .child(txt("OP Nova", 18., INK, 700))
            .when(!compact, |d| d.child(ico("M16 3L8 21", 16., 0x595d74)))
            .child(menu(
                subtle(
                    row()
                        .h(28.)
                        .px(if compact { 5. } else { 10. })
                        .gap(8.)
                        .when(self.menu == Some(Menu::Project), |d| d.bg(c(FIELD)))
                        .child(ico(FOLDER, 16., 0xc2c6da))
                        .child(
                            div()
                                .max_w(if compact {
                                    85.
                                } else if w < 1320. {
                                    112.
                                } else {
                                    156.
                                })
                                .child(txt(&*folder, 13., 0xd7daeb, 550)),
                        )
                        .child(ico(DOWN, 12., MUTED)),
                ),
                v,
                "project",
                Menu::Project,
            ));
        let mut mode =
            row().gap(2.).h(34.).p(3.).border_1().border_color(c(0x303348)).bg(c(0x101220)).rounded(9.);
        let nonbattle = self.nonbattle();
        for (i, d_path, n) in [
            (0, BOOK, tr("游戏设计", "Design")),
            (1, PHOTO, tr("图片", "Art")),
            (2, CUBE, "3D"),
            (3, SWORD, tr("战斗", "Battle")),
        ] {
            if nonbattle && i == 3 {
                continue;
            }
            let active = self.mode == i;
            let ink = if active { INK } else { 0xb6bdd3 };
            let tab = row()
                .w(if i == 0 { 96. } else { 70. })
                .h(26.)
                .gap(5.)
                .justify_center()
                .rounded(6.)
                .when(active, |d| d.bg(c(0x403568)))
                .when(!active, |d| d.hover(|s| s.bg(c(0x23263b))))
                .a11y_label(n);
            let show_icon =
                txt(n, 12., ink, 550).measured().natural_width(win) <= if i == 0 { 68. } else { 45. };
            mode = mode.child(action(
                tab.when(show_icon, |d| d.child(ico(d_path, 14., if active { 0xded3ff } else { ink })))
                    .child(txt(n, 12., ink, 550)),
                v,
                ("mode", i),
                move |s| s.mode(i),
            ));
        }
        let header =
            pos(0., 0., w, 50.).items_center().child(heading.absolute().left(15. + self.title_inset));
        if w < 950. && self.mode == 0 {
            return header.child(
                row()
                    .absolute()
                    .right(18.)
                    .gap(12.)
                    .child(settings_button(v, false))
                    .child(run_button(v, "run-game"))
                    .when(self.design.plan.as_ref().is_some_and(|p| p.game.is_some()), |d| {
                        d.child(menu(
                            subtle(row().h(28.).px(7.)).child(ico(CUBE, 16., INK)).child(txt(
                                tr("打包", "Build"),
                                13.,
                                INK,
                                550,
                            )),
                            v,
                            "package",
                            Menu::Package,
                        ))
                    }),
            );
        }
        if self.mode == 0 && !self.design_ready {
            let language = tr("语言", "Language");
            let developer = tr("开发者工具", "Developer tools");
            let demo = tr("示例 · 星潮突围", "Star Surge demo");
            let workspace = tr("打开现有工作台", "Open workspace");
            let measure = |label| txt(label, 12., INK, 570).measured().natural_width(win);
            // Reserve the project menu, title bar inset and fixed icon hit targets first.
            let spare = w
                - self.title_inset
                - 595.
                - measure(demo)
                - measure(workspace)
                - measure(tr("配置 AI", "Set up AI"));
            let tool = |label, path, text| {
                if text {
                    controls::header(label, path, Tone::Quiet)
                } else {
                    controls::tool(path).a11y_label(label)
                }
            };
            return header.child(
                row()
                    .absolute()
                    .right(20.)
                    .gap(6.)
                    .child(menu(
                        tool(language, GLOBE, spare > measure(language)),
                        v,
                        "language",
                        Menu::Language,
                    ))
                    .child(dispatch_ui::setup_button(v))
                    .child(menu(
                        tool(
                            developer,
                            CLI,
                            w > 1210. && spare > measure(language) + measure(developer) + 28.,
                        ),
                        v,
                        "developer",
                        Menu::Developer,
                    ))
                    .child(controls::divider().mx(5.))
                    .child(action(controls::header(demo, PLAY, Tone::Quiet), v, "open-demo", |s| {
                        s.start_survival(false)
                    }))
                    .child(action(
                        controls::header(workspace, FOLDER, Tone::Secondary),
                        v,
                        "workspace",
                        |s| s.mode(2),
                    ))
                    .child(run_button(v, "run-game")),
            );
        }
        let header = header.child(mode.absolute().left(w * 0.5 - if nonbattle { 124. } else { 160. }));
        let compact = w < 1290.;
        let mut end = row()
            .gap(3.)
            .child(settings_button(v, !compact))
            .child(action(ico_btn(BACK), v, "undo", |s| s.history(false)))
            .child(action(ico_btn(NEXT), v, "redo", |s| s.history(true)));
        if matches!(self.mode, 1 | 2) {
            end = end.child(action(ico_btn(EXPORT), v, "export", Nova::export));
        }
        end = end
            .child(controls::divider().mx(6.))
            .child(run_button(v, "run-game"))
            .when(
                self.mode == 0
                    && self
                        .design
                        .plan
                        .as_ref()
                        .is_some_and(|p| matches!(p.game, Some(crate::play::Game::Script { .. }))),
                |d| d.child(phone_ui::entry(v, w < 1210.)),
            )
            .child(div().w(3.))
            .child(menu(
                subtle(row().h(28.).px(7.))
                    .child(ico(
                        "M3 7L12 2L21 7V17L12 22L3 17ZM3 7L12 12L21 7M12 12V22M8 4L17 9",
                        16.,
                        0xc9c8da,
                    ))
                    .child(txt(tr("打包", "Build"), 13., 0xe6e4f0, 550))
                    .child(ico(DOWN, 12., MUTED)),
                v,
                "package",
                Menu::Package,
            ));
        header.child(end.absolute().right(18.))
    }
}
