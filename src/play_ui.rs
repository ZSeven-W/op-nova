//! In-engine play view for the currently open project.
use super::*;
use crate::play::{Game, Mode, Session};

const MINT: u32 = 0x79efc3;
const GOLD: u32 = 0xffcd74;
const GEM: &str = "M3 9L8 4H16L21 9L12 21ZM3 9H21M8 4L10 9L12 21L14 9L16 4";
const GATE: &str = "M5 21V8a7 7 0 0 1 14 0V21M3 21H21M9 12H16L13 9M16 12L13 15";
const PERSON: &str = "M8 8a4 4 0 1 0 8 0a4 4 0 1 0-8 0M4 20a8 7 0 0 1 16 0Z";
const CRATE: &str = "M4 4H20V20H4ZM4 4L20 20M20 4L4 20";
fn retry(s: &mut Nova) -> Result<()> {
    if let Some(g) = &mut s.session {
        g.reset()
    }
    Ok(())
}
pub(super) fn emblem(label: &str, size: f32, enemy: bool) -> Div {
    let color = if enemy { 0xff889c } else { MINT };
    let r = size * 0.74;
    div().w(size).h(size).items_center().justify_center().child(
        div()
            .w(r)
            .h(r)
            .rounded_full()
            .bg(c(if enemy { 0x381e36 } else { 0x122d3b }))
            .border_1()
            .border_color(c(color))
            .flex_col()
            .items_center()
            .justify_center()
            .gap(10.)
            .child(ico(if enemy { SWORD } else { PERSON }, r * 0.35, color))
            .child(txt(short(label, (r / 18.).max(3.) as usize), 16., INK, 610)),
    )
}
impl Nova {
    pub(super) fn play_screen(&self, v: &Entity<Self>, w: f32, h: f32, session: &Session) -> Div {
        if session.machine.is_some() {
            return self.program_screen(v, w, h, session);
        }
        let asset = |slot: &str| session.art.get(slot).and_then(|name| self.cache.get(name));
        let mut root = div().size_full().bg(c(0x0a0f20));
        if let Some(bg) = asset("background") {
            root = root
                .child(design_ui::backdrop(w, h, Some(bg)))
                .child(pos(0., 0., w, h).bg(Color::rgba_u8(5, 10, 23, 0.59)));
        }
        let nav = row()
            .w(w - 56. - self.title_inset)
            .h(48.)
            .justify_between()
            .child(
                row()
                    .gap(12.)
                    .child(ico(PLAY, 19., MINT))
                    .child(txt(short(&session.title, 22), 19., INK, 680))
                    .child(txt(session.game.label(), 13., 0xb0bad1, 540)),
            )
            .child(
                row()
                    .gap(10.)
                    .child(action(
                        chip(93., 36., FIELD).child(ico(ROTATE, 16., INK)).child(txt(
                            crate::i18n::tr("重开", "Restart"),
                            14.,
                            INK,
                            560,
                        )),
                        v,
                        "play-reset",
                        retry,
                    ))
                    .child(action(
                        chip(135., 36., ACTIVE).child(txt(
                            crate::i18n::tr("退出试玩   Esc", "Exit   Esc"),
                            13.,
                            INK,
                            590,
                        )),
                        v,
                        "play-stop",
                        Nova::stop_game,
                    )),
            );
        root = root.child(pos(28. + self.title_inset, 18., w - 56. - self.title_inset, 48.).child(nav));
        if let Game::Story { scenes } = &session.game {
            let scene = &scenes[session.scene];
            let cw = (w * 0.65).min(790.);
            let mut card = glass(v_flex().w(cw).p(32.).gap(14.), 0.95)
                .child(txt(
                    if scene.choices.is_empty() {
                        if scene.win {
                            crate::i18n::tr("结局   /   达成目标", "Ending   /   Success").into()
                        } else {
                            crate::i18n::tr("结局   /   另一个选择", "Ending   /   Another path").into()
                        }
                    } else {
                        tr_format!("第 {0} 幕", "Scene {0}", format_args!("{:02}", session.scene + 1))
                    },
                    14.,
                    MINT,
                    610,
                ))
                .child(txt(&scene.title, 24., INK, 690));
            for line in design_ui::wrap(&scene.text, (cw - 84.) / 16.) {
                card = card.child(txt(&scene.text[line], 16., 0xdfe2f3, 470))
            }
            card = card.child(div().h(4.));
            for (i, choice) in scene.choices.iter().enumerate() {
                card = card.child(action(
                    chip(cw - 64., 52., FIELD)
                        .justify_start()
                        .px(17.)
                        .gap(16.)
                        .child(txt(format!("0{}", i + 1), 14., LILAC, 600))
                        .child(txt(&choice.label, 16., INK, 560)),
                    v,
                    ("decision", i),
                    move |s| {
                        if let Some(g) = &mut s.session {
                            g.act(i)
                        }
                        Ok(())
                    },
                ));
            }
            if scene.choices.is_empty() {
                card = card.child(action(
                    chip(138., 44., PRIMARY).child(txt(
                        crate::i18n::tr("重新选择", "Choose again"),
                        15.,
                        INK,
                        590,
                    )),
                    v,
                    "story-again",
                    retry,
                ))
            }
            let x = if asset("hero").is_some() { w - cw - 48. } else { (w - cw) * 0.5 };
            if let Some(hero) = asset("hero") {
                root = root.child(pos(24., (h - x + 48.) * 0.5, x - 48., x - 48.).child(Art {
                    media: Some(hero.clone()),
                    camera: Camera::default(),
                    main: true,
                }));
            }
            return root.child(pos(x, 72., cw, h - 92.).flex_col().justify_center().child(card));
        }
        let Game::World { hero, item, .. } = &session.game else { return root };
        let Some(board) = &session.board else { return root };
        let cols = board.width;
        let rows = board.cells.len() / cols;
        let cell = ((w - 398.) / cols as f32).min((h - 155.) / rows as f32).min(115.).floor();
        let bw = cell * cols as f32;
        let bh = cell * rows as f32;
        let x = (w - bw - 321.) * 0.5;
        let y = (h + 50. - bh) * 0.5;
        let mut map = glass(pos(x - 14., y - 14., bw + 28., bh + 28.), 0.86);
        for (i, &cell_type) in board.cells.iter().enumerate() {
            let wall = cell_type == b'#';
            let at = board.at() == i;
            let cargo = board.has(i);
            let goal = matches!(cell_type, b'+' | b'E');
            let mut tile =
                pos(16. + (i % cols) as f32 * cell, 16. + (i / cols) as f32 * cell, cell - 5., cell - 5.)
                    .rounded((cell * 0.14).min(11.))
                    .items_center()
                    .justify_center()
                    .bg(c(if wall {
                        0x414864
                    } else if at {
                        0x145054
                    } else if goal {
                        0x38305a
                    } else {
                        0x1c2339
                    }))
                    .border_1()
                    .border_color(c(if at {
                        MINT
                    } else if goal {
                        LILAC
                    } else if wall {
                        0x626e90
                    } else {
                        0x28304a
                    }));
            if wall {
                tile = if let Some(media) = asset("wall") {
                    tile.child(div().w(cell - 5.).h(cell - 5.).child(Art {
                        media: Some(media.clone()),
                        camera: Camera::default(),
                        main: true,
                    }))
                } else {
                    tile.child(div().w(cell * 0.48).h(3.).rounded(2.).bg(c(0x596482)))
                };
            } else if at || cargo || goal {
                let (slot, icon, color) = if at {
                    ("hero", PERSON, MINT)
                } else if cargo {
                    (
                        "item",
                        if board.mode == Mode::Push { CRATE } else { GEM },
                        if goal { MINT } else { GOLD },
                    )
                } else {
                    ("exit", if cell_type == b'+' { FIT } else { GATE }, LILAC)
                };
                if let Some(media) = asset(slot) {
                    tile = tile.child(div().w(cell - 8.).h(cell - 8.).child(Art {
                        media: Some(media.clone()),
                        camera: Camera::default(),
                        main: true,
                    }));
                } else {
                    tile = tile.child(ico(icon, cell * 0.49, color));
                }
                if at && board.carrying() {
                    tile = tile.child(pos(cell * 0.57, 3., cell * 0.29, cell * 0.29).child(ico(
                        GEM,
                        cell * 0.25,
                        GOLD,
                    )))
                }
            } else {
                tile = tile.child(div().size(4.).rounded_full().bg(c(0x414961)))
            }
            if !wall
                && let Some(dir) = [
                    board.at().checked_sub(cols),
                    Some(board.at() + 1),
                    Some(board.at() + cols),
                    board.at().checked_sub(1),
                ]
                .iter()
                .position(|n| *n == Some(i))
            {
                tile = action(tile, v, ("step", i), move |s| {
                    if let Some(g) = &mut s.session {
                        g.act(dir)
                    }
                    Ok(())
                });
            }
            map = map.child(tile);
        }
        let objective = match board.mode {
            Mode::Deliver => {
                if board.carrying() {
                    tr_format!("把{0}送到投递点", "Deliver {0} to the exit", item)
                } else {
                    tr_format!("每次运送一个{0}", "Carry one {0} per trip", item)
                }
            }
            Mode::Collect => {
                if board.progress() == board.total {
                    crate::i18n::tr("前往出口", "Reach the exit").into()
                } else {
                    tr_format!("收集全部{0}，从出口离开", "Collect all {0} and reach the exit", item)
                }
            }
            Mode::Push => tr_format!("把{0}推到标记位置", "Push {0} onto the targets", item),
        };
        let mut side = glass(pos(x + bw + 44., (h - 398.) * 0.5, 276., 454.), 0.95)
            .flex_col()
            .p(22.)
            .gap(15.)
            .child(row().child(ico(PERSON, 17., MINT)).child(txt(short(hero, 12), 16., MINT, 650)))
            .child(txt(crate::i18n::tr("当前目标", "Objective"), 13., MUTED, 540));
        for line in design_ui::wrap(&objective, 13.) {
            side = side.child(txt(&objective[line], 17., INK, 620))
        }
        side = side
            .child(
                row()
                    .w(226.)
                    .justify_between()
                    .child(txt(
                        tr_format!(
                            "进度   {0} / {1}",
                            "Progress   {0} / {1}",
                            board.progress(),
                            board.total
                        ),
                        14.,
                        GOLD,
                        620,
                    ))
                    .child(txt(
                        tr_format!("剩余 {0} 步", "{0} moves left", board.limit - board.steps),
                        14.,
                        LILAC,
                        560,
                    )),
            )
            .child(line(228.))
            .child(txt(
                crate::i18n::tr("方向键  /  WASD  /  点击相邻格", "Arrows  /  WASD  /  Tap a nearby tile"),
                13.,
                MUTED,
                500,
            ));
        let mut pad = div().relative().w(228.).h(110.);
        for (i, (dx, dy, d)) in [
            (1, 0, "M5 16L12 9L19 16"),
            (2, 1, "M9 5L16 12L9 19"),
            (1, 1, "M5 8L12 15L19 8"),
            (0, 1, "M15 5L8 12L15 19"),
        ]
        .into_iter()
        .enumerate()
        {
            pad = pad.child(pos(22. + dx as f32 * 64., dy as f32 * 54., 57., 47.).child(action(
                chip(57., 47., 0x2b3352).child(ico(d, 22., INK)),
                v,
                ("move", i),
                move |s| {
                    if let Some(g) = &mut s.session {
                        g.act(i)
                    }
                    Ok(())
                },
            )));
        }
        side = side.child(pad).child(action(
            chip(228., 38., FIELD).child(ico(BACK, 15., MUTED)).child(txt(
                crate::i18n::tr("撤回一步", "Undo"),
                13.,
                INK,
                560,
            )),
            v,
            "step-undo",
            |s| {
                if let Some(b) = s.session.as_mut().and_then(|g| g.board.as_mut()) {
                    b.undo()
                }
                Ok(())
            },
        ));
        root = root.child(map).child(side);
        if board.outcome() != 0 {
            let won = board.outcome() > 0;
            root = root.child(
                glass(pos(x + (bw - 290.) * 0.5, y + (bh - 166.) * 0.5, 290., 166.), 0.97)
                    .flex_col()
                    .gap(13.)
                    .items_center()
                    .justify_center()
                    .child(txt(
                        if won {
                            crate::i18n::tr("任务完成", "Objective complete")
                        } else {
                            crate::i18n::tr("步数用尽", "Out of moves")
                        },
                        24.,
                        if won { MINT } else { GOLD },
                        680,
                    ))
                    .child(txt(
                        tr_format!(
                            "{0} 步  ·  {1} / {2}",
                            "{0} moves  ·  {1} / {2}",
                            board.steps,
                            board.progress(),
                            board.total
                        ),
                        13.,
                        MUTED,
                        500,
                    ))
                    .child(action(
                        chip(132., 37., PRIMARY).child(txt(
                            crate::i18n::tr("再玩一次", "Play again"),
                            14.,
                            INK,
                            620,
                        )),
                        v,
                        "board-again",
                        retry,
                    )),
            );
        }
        root
    }
}
