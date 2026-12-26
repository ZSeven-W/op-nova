use super::*;
use crate::battle::{self, DRAFT, LIVE};
use std::sync::{Arc, OnceLock};
const RED: u32 = 0xff6d8f;
const ICE: u32 = 0x62e2f8;

pub(super) fn builtin_sprite(enemy: bool) -> crate::art::Media {
    static PIX: [OnceLock<crate::art::Media>; 2] = [const { OnceLock::new() }; 2];
    PIX[enemy as usize]
        .get_or_init(|| {
            crate::art::Media::Photo(Arc::new(battle::sprite(enemy).to_vec()), 0xa4301 + enemy as u64, 1.)
        })
        .clone()
}
fn unit(s: &Nova, file: &str, enemy: bool) -> Option<crate::art::Media> {
    use crate::art::Media;
    static SHIPS: [OnceLock<Media>; 2] = [const { OnceLock::new() }; 2];
    if s.design.flat && file.is_empty() {
        return Some(builtin_sprite(enemy));
    }
    if file.is_empty() {
        Some(
            SHIPS[enemy as usize]
                .get_or_init(|| Media::Model(Arc::new(battle::actor(&s.lib, "", enemy).unwrap())))
                .clone(),
        )
    } else {
        s.cache.get(file).cloned()
    }
}
fn stat(
    v: &Entity<Nova>,
    id: &'static str,
    w: f32,
    label: &str,
    value: i32,
    f: impl Fn(&mut Nova, i32) -> Result<()> + Copy + 'static,
) -> Div {
    let button = |direction| {
        subtle(row().size(30.).justify_center()).child(ico(
            if direction < 0 { "M5 12h14" } else { PLUS },
            14.,
            INK,
        ))
    };
    row().w(w).h(32.).justify_between().child(txt(label, 13., MUTED, 500)).child(
        chip(118., 31., FIELD)
            .justify_between()
            .child(action(button(-1), v, format!("{id}-"), move |s| f(s, -1)))
            .child(txt(value.to_string(), 13., INK, 550))
            .child(action(button(1), v, format!("{id}+"), move |s| f(s, 1))),
    )
}
fn hp_bar(x: f32, y: f32, w: f32, name: &str, value: i32, total: i32, color: u32) -> Div {
    pos(x, y, w, 57.)
        .flex_col()
        .gap(8.)
        .child(
            row()
                .w(w)
                .justify_between()
                .child(div().max_w(w - 90.).child(txt(name, 15., INK, 650)))
                .child(txt(format!("{value} / {total}"), 13., color, 600)),
        )
        .child(
            div()
                .w(w)
                .h(7.)
                .rounded_full()
                .bg(c(0x39394f))
                .child(div().h(7.).w(w * value as f32 / total as f32).rounded_full().bg(c(color))),
        )
}
impl Nova {
    fn encounter_panel(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let inner = w - 34.;
        let b = &self.lab;
        let r = &b.script;
        let wave = b.wave;
        let e = &r.waves[wave];
        let mut d = glass(pos(12., 60., w, h), 0.93)
            .p(16.)
            .flex_col()
            .gap(if h < 695. { 8. } else { 12. })
            .child(row().w(inner).justify_between().child(title(tr("关卡脚本", "Battle script"))).child(
                txt(
                    if b.applied { tr("已应用", "Applied") } else { tr("草稿", "Draft") },
                    12.,
                    if b.applied { ICE } else { LILAC },
                    500,
                ),
            ))
            .child(line(inner))
            .child(txt(
                if self.design.flat {
                    tr("玩家精灵", "Player sprite")
                } else {
                    tr("玩家模型", "Player model")
                },
                12.,
                MUTED,
                500,
            ))
            .child(menu(
                pick(
                    inner,
                    if self.design.flat {
                        if r.sprite.is_empty() {
                            tr("主角占位图", "Player placeholder")
                        } else {
                            &r.sprite
                        }
                    } else if r.model.is_empty() {
                        tr("主角占位图", "Player placeholder")
                    } else {
                        &r.model
                    },
                    if self.design.flat { PHOTO } else { CUBE },
                ),
                v,
                "player-bind",
                Menu::Actor(false),
            ))
            .child(stat(v, "hp", inner, tr("生命", "Health"), r.hp, |s, i| {
                s.lab.edit(&s.lib, |r| r.hp += 5 * i)
            }))
            .child(stat(v, "turns", inner, tr("回合上限", "Turn limit"), r.turns, |s, i| {
                s.lab.edit(&s.lib, |r| r.turns += i)
            }))
            .child(line(inner))
            .child(
                row()
                    .w(inner)
                    .justify_between()
                    .child(txt(tr("敌人波次", "Enemy waves"), 14., INK, 600))
                    .child(
                        row()
                            .child(action(ico_btn("M5 12h14"), v, "remove-wave", move |s| {
                                anyhow::ensure!(
                                    s.lab.script.waves.len() > 1,
                                    tr("至少保留一波", "Keep at least one wave")
                                );
                                s.lab.edit(&s.lib, |r| {
                                    r.waves.remove(wave);
                                })
                            }))
                            .child(action(ico_btn(PLUS), v, "add-wave", move |s| {
                                anyhow::ensure!(
                                    s.lab.script.waves.len() < 5,
                                    tr("最多五波", "Up to five waves")
                                );
                                s.lab.edit(&s.lib, |r| {
                                    let mut e = r.waves[wave].clone();
                                    e.name = tr_format!("守卫 {0}", "Guard {0}", r.waves.len() + 1);
                                    r.waves.push(e)
                                })?;
                                s.lab.wave = s.lab.script.waves.len() - 1;
                                Ok(())
                            })),
                    ),
            );
        let mut tabs = row().gap(5.);
        for i in 0..r.waves.len() {
            tabs = tabs.child(action(
                chip((inner - 20.) / 5., 30., if i == wave { ACTIVE } else { FIELD }).child(txt(
                    format!("{:02}", i + 1),
                    12.,
                    INK,
                    600,
                )),
                v,
                ("wave", i),
                move |s| {
                    s.lab.wave = i;
                    Ok(())
                },
            ));
        }
        d = d
            .child(tabs)
            .child(txt(&e.name, 14., INK, 600))
            .child(menu(
                pick(
                    inner,
                    if self.design.flat {
                        if e.sprite.is_empty() {
                            tr("敌方占位图", "Enemy placeholder")
                        } else {
                            &e.sprite
                        }
                    } else if e.model.is_empty() {
                        tr("敌方占位图", "Enemy placeholder")
                    } else {
                        &e.model
                    },
                    if self.design.flat { PHOTO } else { CUBE },
                ),
                v,
                "enemy-bind",
                Menu::Actor(true),
            ))
            .child(stat(v, "ehp", inner, tr("敌方生命", "Enemy HP"), e.hp, move |s, i| {
                s.lab.edit(&s.lib, |r| r.waves[wave].hp += 5 * i)
            }))
            .child(stat(v, "atk", inner, tr("攻击强度", "Attack"), e.pattern[0], move |s, i| {
                s.lab.edit(&s.lib, |r| {
                    for d in &mut r.waves[wave].pattern {
                        *d = (*d + i).clamp(0, 300)
                    }
                })
            }))
            .child(stat(v, "rage", inner, tr("半血增伤", "Rage bonus"), e.rage, move |s, i| {
                s.lab.edit(&s.lib, |r| r.waves[wave].rage += i)
            }))
            .child(txt(
                tr_format!(
                    "循环攻击   {0}",
                    "Pattern   {0}",
                    e.pattern.iter().map(|v| v.to_string()).collect::<Vec<_>>().join("  ›  ")
                ),
                12.,
                MUTED,
                450,
            ));
        d.child(pos(16., h - 101., inner, 35.).child(menu(
            pick(
                inner,
                if r.background.is_empty() { tr("战场背景", "Battle backdrop") } else { &r.background },
                PHOTO,
            ),
            v,
            "background",
            Menu::Background,
        )))
        .child(pos(16., h - 57., inner, 38.).child(action(
            chip(inner, 38., FIELD).child(ico(CLI, 15., LILAC)).child(txt(
                tr("编辑脚本源码", "Edit script JSON"),
                13.,
                INK,
                500,
            )),
            v,
            "script",
            |s| {
                if !s.lib.0.join(DRAFT).exists() {
                    battle::save(&s.lib, DRAFT, &s.lab.script, Some(&s.lab.script))?
                }
                crate::platform::edit(s.lib.0.join(DRAFT))?;
                s.note(tr("保存 JSON 后会自动刷新试玩", "Save the JSON to refresh the playtest"));
                Ok(())
            },
        )))
    }
    fn script_panel(&self, v: &Entity<Self>, x: f32, w: f32, h: f32) -> Div {
        let inner = w - 34.;
        let b = &self.lab;
        let i = b.skill;
        let skill = &b.script.skills[i];
        let mut tabs = row().gap(5.);
        for (j, t) in b.script.skills.iter().enumerate() {
            tabs = tabs.child(action(
                chip((inner - 10.) / 3., 32., if i == j { ACTIVE } else { FIELD })
                    .child(txt(&t.name, 12., INK, 550)),
                v,
                ("skill", j),
                move |s| {
                    s.lab.skill = j;
                    Ok(())
                },
            ));
        }
        glass(pos(x, 60., w, h), 0.93)
            .p(16.)
            .flex_col()
            .gap(if h < 710. { 10. } else { 14. })
            .child(
                row().w(inner).justify_between().child(title(tr("技能效果", "Skill effects"))).child(txt(
                    format!("0{} / 03", i + 1),
                    12.,
                    MUTED,
                    500,
                )),
            )
            .child(tabs)
            .child(stat(v, "damage", inner, tr("伤害", "Damage"), skill.damage, move |s, d| {
                s.lab.edit(&s.lib, |r| r.skills[i].damage += d)
            }))
            .child(stat(v, "guard", inner, tr("格挡", "Block"), skill.guard, move |s, d| {
                s.lab.edit(&s.lib, |r| r.skills[i].guard += d)
            }))
            .child(stat(v, "heal", inner, tr("回复", "Heal"), skill.heal, move |s, d| {
                s.lab.edit(&s.lib, |r| r.skills[i].heal += d)
            }))
            .child(stat(v, "energy", inner, tr("能量变化", "Energy"), skill.energy, move |s, d| {
                s.lab.edit(&s.lib, |r| r.skills[i].energy += d)
            }))
            .child(line(inner))
            .child(txt(tr("本回合", "This turn"), 14., INK, 650))
            .child(
                row()
                    .w(inner)
                    .justify_between()
                    .child(txt(tr("当前能量", "Energy left"), 13., MUTED, 500))
                    .child(txt(format!("{} / 5", b.state.energy), 14., ICE, 650)),
            )
            .child(
                row()
                    .w(inner)
                    .justify_between()
                    .child(txt(tr("敌方下击", "Next hit"), 13., MUTED, 500))
                    .child(txt(
                        tr_format!("{0} 伤害", "{0} damage", b.script.threat(b.state)),
                        14.,
                        RED,
                        650,
                    )),
            )
            .child(line(inner))
            .child(txt(
                tr_format!(
                    "在 {0} 回合内击破 {1} 波敌人",
                    "{0} turns to clear {1} waves",
                    b.script.turns,
                    b.script.waves.len()
                ),
                13.,
                INK,
                550,
            ))
            .child(txt(
                tr("按 1、2、3 出招，击破可免反击。", "1–3 to act. Kills stop counters."),
                12.,
                MUTED,
                450,
            ))
            .when(self.design.plan.is_some(), |d| {
                d.child(pos(16., h - 151., inner, 38.).child(action(
                    chip(inner, 37., ACTIVE).child(ico(PHOTO, 16., LILAC)).child(txt(
                        tr("生成美术", "Generate art"),
                        13.,
                        INK,
                        610,
                    )),
                    v,
                    "art-battle",
                    Nova::show_art,
                )))
            })
            .child(pos(16., h - 106., inner, 40.).child(action(
                chip(inner, 37., FIELD).child(txt(
                    tr("通关测试与画面验收", "Test and review"),
                    13.,
                    INK,
                    550,
                )),
                v,
                "solve",
                |s| {
                    anyhow::ensure!(s.busy.is_none(), tr("已有任务正在运行", "A task is already running"));
                    let exe = std::env::current_exe()?;
                    let root = s.lib.0.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    s.busy = Some((rx, std::time::Instant::now()));
                    std::thread::spawn(crate::i18n::inherit(move || {
                        let run = || -> Result<serde_json::Value> {
                            let output =
                                Command::new(exe).arg("--project").arg(root).arg("review").output()?;
                            anyhow::ensure!(
                                output.status.success(),
                                "{}",
                                String::from_utf8_lossy(&output.stderr)
                            );
                            Ok(serde_json::from_slice(&output.stdout)?)
                        };
                        let _ = tx.send(run());
                    }));
                    Ok(())
                },
            )))
            .child(pos(16., h - 59., inner, 41.).child(action(
                chip(inner, 41., PRIMARY).child(ico("M4 12l5 5L20 6", 16., INK)).child(txt(
                    tr("应用脚本", "Apply script"),
                    14.,
                    INK,
                    600,
                )),
                v,
                "apply",
                |s| {
                    battle::save(&s.lib, LIVE, &s.lab.script, Some(&s.lab.script))?;
                    s.lab.applied = true;
                    s.note(tr(
                        "已应用 · 打包应用将包含此关卡",
                        "Script applied. Your build will include this battle.",
                    ));
                    Ok(())
                },
            )))
    }
    pub(super) fn combat_screen(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        if !self.lab.authored {
            let width = (w - 80.).min(680.);
            return div()
                .size_full()
                .bg(c(BG))
                .child(self.bar(v, w))
                .child(
                    glass(pos((w - width) * 0.5, (h - 236.) * 0.43, width, 236.), 0.96)
                        .flex_col()
                        .gap(18.)
                        .justify_center()
                        .items_center()
                        .child(ico(SWORD, 32., LILAC))
                        .child(txt(tr("还没有战斗关卡", "No battle yet"), 24., INK, 680))
                        .child(txt(
                            tr(
                                "在下方填写要求生成脚本，或从一场可编辑的对战开始。",
                                "Describe the battle below or start from an editable duel.",
                            ),
                            14.,
                            MUTED,
                            500,
                        ))
                        .child(action(
                            chip(158., 39., PRIMARY).child(txt(
                                tr("新建回合对战", "Create battle"),
                                14.,
                                INK,
                                630,
                            )),
                            v,
                            "new-battle",
                            |s| {
                                let title = s
                                    .design
                                    .plan
                                    .as_ref()
                                    .map(|p| short(&p.title, 20))
                                    .unwrap_or_else(|| crate::i18n::tr("我的对战", "My battle").into());
                                let mut rules = crate::project::duel(&title);
                                crate::project::fill_art(&s.lib, &mut rules)?;
                                battle::save(&s.lib, DRAFT, &rules, Some(&s.lab.script))?;
                                s.mode(3)
                            },
                        )),
                )
                .child(self.composer(v, (w - width) * 0.5, h - 139., width));
        }
        let focus = self.immersive;
        let b = &self.lab;
        let r = &b.script;

        let left = if focus { 0. } else { (w * 0.19).clamp(230., 285.) };
        let right = if focus { 0. } else { (w * 0.208).clamp(262., 307.) };
        let x = if focus { w * 0.07 } else { left + 36. };
        let width = if focus { w * 0.86 } else { w - left - right - 72. };
        let bottom = h - if focus { 24. } else { 142. };
        let placeholder = r.title != tr("轨道防线", "Orbital Defense");
        let mut d = div()
            .size_full()
            .bg(c(0x11182c))
            .when(!placeholder || !r.background.is_empty(), |d| {
                d.child(design_ui::backdrop(w, h, self.cache.get(&r.background)))
            })
            .child(pos(0., 0., w, h).bg(Color::rgba_u8(4, 5, 18, 0.27)));
        let y = if focus { 36. } else { 68. };

        let clock = self.replay.as_ref().map(|v| v.seconds).unwrap_or_default();
        let progress = b
            .attack
            .map(|(at, _)| {
                let elapsed = if let Some(replay) = &self.replay {
                    replay.elapsed_since_action()
                } else {
                    at.elapsed().as_secs_f32()
                };
                (elapsed / 0.76).clamp(0., 1.)
            })
            .unwrap_or(1.);
        let previous = b.before_hit.filter(|old| old.wave < r.waves.len()).unwrap_or(b.state);
        let changed = previous.wave != b.state.wave;
        let defeated = changed || b.state.enemy == 0;
        let t = if progress < 0.36 || (defeated && progress < 0.89) { previous } else { b.state };
        let enemy = &r.waves[t.wave];
        let finish = if progress < 0.95 { 0 } else { r.result(t) };
        let skill = b.attack.map(|a| a.1).unwrap_or(0);
        let over = skill == 2;
        let block = skill == 1;
        let hit = (progress * std::f32::consts::PI).sin();
        let size = (width * 0.437).min((bottom - y - 160.) * 0.89).max(146.);
        let middle = (bottom + y) * 0.5 + 1.;
        for side in [false, true] {
            if side && defeated && progress > 0.55 && (!changed || progress < 0.90) {
                continue;
            }
            let model = if self.design.flat {
                if side { &enemy.sprite } else { &r.sprite }
            } else if side {
                &enemy.model
            } else {
                &r.model
            };
            let unit_x = x + width * if side { 0.76 } else { 0.24 };
            let phase = clock * 1.65 + if side { 2.5 } else { 0. };
            let drift = if self.replay.is_some() { phase.sin() } else { 0. };
            let camera = Camera {
                yaw: (if side { 42. } else { -46. }) + drift * 7. + hit * if side { -13. } else { 7. },
                pitch: 9. + drift * 3.,
                zoom: 1. + hit * 0.035,
            };
            let size = if side && t.wave == 2 { size * 1.1 } else { size };
            let impulse = if side {
                hit * if over { 32. } else { 15. }
            } else if block {
                -hit * 9.
            } else {
                hit * 25.
            };
            d = d.child(
                pos(unit_x - size * 0.5 + impulse, middle - size * 0.5 + drift * size * 0.027, size, size)
                    .when(placeholder && model.is_empty(), |d| {
                        d.child(play_ui::emblem(if side { &enemy.name } else { &r.hero }, size, side))
                    })
                    .when(!placeholder || !model.is_empty(), |d| {
                        d.child(Art { media: unit(self, model, side), camera, main: true })
                    }),
            );
        }
        if hit > 0.01 {
            // A projecting shield, a narrow pulse or a multi-beam overload.
            let color = if over {
                (255, 154, 62)
            } else if block {
                (72, 255, 193)
            } else {
                (76, 218, 255)
            };
            let tint = |alpha: f32| Color::rgba_u8(color.0, color.1, color.2, (hit * alpha).min(1.));
            let from = x + width * 0.35;
            let to = x + width * 0.69;
            let end = from + (to - from) * (progress * 3.).min(1.);
            if block {
                for (scale, alpha) in [(0.98, 0.07), (0.94, 0.11), (0.90, 0.09)] {
                    let r = size * scale * 0.5;
                    d = d.child(
                        pos(x + width * 0.24 - r, middle - r, 2. * r, 2. * r)
                            .rounded_full()
                            .border_1()
                            .border_color(tint(1.))
                            .bg(tint(alpha)),
                    );
                }
            }
            let spread = if over { 3 } else { 1 };
            for j in 0..spread {
                let cy = middle + (j as f32 - (spread - 1) as f32 * 0.5) * size * 0.055;
                for (thick, a) in [(26., 0.09), (13., 0.23), (6., 0.92), (2., 1.)] {
                    let height = thick * if block { 0.5 } else { 1. };
                    d = d.child(
                        pos(from, cy - height * 0.5, end - from, height)
                            .rounded_full()
                            .bg(if thick == 2. { Color::rgba_u8(255, 255, 255, hit) } else { tint(a) }),
                    );
                }
            }
            if progress > 0.27 {
                let distance = size * (progress - 0.27);
                let burst = if defeated { 52 } else { 22 };
                let center = if defeated && progress > 0.48 { x + width * 0.75 } else { to };
                for j in 0..burst {
                    let rad = j as f32 * 2.4;
                    let r = distance * (0.25 + (j % 5) as f32 * 0.12) * if defeated { 1.4 } else { 1. };
                    let radius = (2. + (j % 4) as f32) * if over { 1.6 } else { 1. };
                    d = d.child(
                        pos(center + r * rad.cos(), middle + r * rad.sin(), radius, radius)
                            .rounded_full()
                            .bg(tint(1.)),
                    );
                }
                let power = if defeated {
                    1.25
                } else if over {
                    0.88
                } else {
                    0.45
                };
                for j in (1..=16).rev() {
                    let r = size * power * hit * (j as f32 / 50.);
                    d = d.child(
                        pos(center - r, middle - r, r * 2., r * 2.)
                            .rounded_full()
                            .bg(tint((17 - j) as f32 * 0.011)),
                    );
                }
                for j in 0..3 {
                    let rad = size * power * ((progress - 0.27) * 0.6 + j as f32 * 0.03);
                    d = d.child(
                        pos(center - rad, middle - rad, rad * 2., rad * 2.)
                            .rounded_full()
                            .border_1()
                            .border_color(tint(0.75)),
                    );
                }
                let core = size * power * hit * 0.046;
                d = d.child(
                    pos(center - core, middle - core, core * 2., core * 2.)
                        .rounded_full()
                        .bg(Color::rgba_u8(255, 255, 236, hit)),
                );
            }
        }
        let button = if focus { tr("退出试玩", "Exit") } else { tr("专注", "Focus") };
        let nav = row()
            .w(width)
            .h(36.)
            .justify_between()
            .child(
                div()
                    .max_w(if width < 610. { width - 386. } else { width - 436. })
                    .child(txt(&r.title, 17., INK, 650)),
            )
            .child(txt(
                tr_format!(
                    "第 {0} / {1} 波     ·     回合 {2} / {3}",
                    "Wave {0}/{1}   ·   Turn {2}/{3}",
                    t.wave + 1,
                    r.waves.len(),
                    t.turn.min(r.turns),
                    r.turns
                ),
                13.,
                INK,
                550,
            ))
            .child(
                row()
                    .child(action(
                        chip(if width < 610. { 50. } else { 90. }, 34., ACTIVE).child(txt(
                            if self.replay.is_some() {
                                tr("接管", "Play")
                            } else if width < 610. {
                                tr("演示", "Demo")
                            } else {
                                tr("演示  F8", "Demo  F8")
                            },
                            13.,
                            INK,
                            600,
                        )),
                        v,
                        "auto-replay",
                        |s| s.play_solution(),
                    ))
                    .child(action(ico_btn(ROTATE), v, "restart", |s| {
                        s.replay = None;
                        s.lab.reset();
                        Ok(())
                    }))
                    .child(action(
                        chip(if focus { 110. } else { 78. }, 34., FIELD)
                            .child(ico(if focus { RESTORE } else { FOCUS }, 16., INK))
                            .child(txt(button, 13., INK, 550)),
                        v,
                        "focus",
                        |s| {
                            if s.return_mode.is_some() {
                                s.stop_game()
                            } else {
                                s.toggle_focus();
                                Ok(())
                            }
                        },
                    )),
            );
        d = d
            .child(pos(x, y, width, 36.).child(nav))
            .child(hp_bar(x, y + 56., width * 0.43, &r.hero, t.hp, r.hp, ICE))
            .child(hp_bar(x + width * 0.57, y + 56., width * 0.43, &enemy.name, t.enemy, enemy.hp, RED));
        let info = if finish == 0 {
            tr_format!(
                "能量   {0} / 5       敌方下击   {1} 伤害",
                "Energy   {0} / 5       Next hit   {1} damage",
                t.energy,
                r.threat(t)
            )
        } else if finish == 1 {
            tr("挑战完成  ·  战斗胜利", "Victory").into()
        } else {
            tr("挑战结束  ·  战斗失败", "Defeat").into()
        };
        let cardw = (width - 20.) / 3.;
        if !b.log.is_empty() {
            d = d.child(
                pos(x, bottom - 144., width, 26.)
                    .justify_center()
                    .items_center()
                    .child(txt(&b.log, 13., INK, 550)),
            );
        }
        d = d.child(pos(x, bottom - 115., width, 32.).items_center().justify_center().child(
            glass(row().h(32.).px(18.), 0.93).child(txt(
                info,
                14.,
                if finish < 0 { RED } else { INK },
                650,
            )),
        ));
        for (i, s) in r.skills.iter().enumerate() {
            let ready = finish == 0 && t.energy + s.energy >= 0;
            let tint = [ICE, 0x99edbf, 0xd5afff][i];
            let label = format!("{}  {}", i + 1, s.name);
            let effects = [(tr("伤", "D"), s.damage), (tr("防", "B"), s.guard), (tr("疗", "H"), s.heal)]
                .iter()
                .filter(|(_, n)| *n != 0)
                .map(|(k, n)| format!("{k}{n}"))
                .collect::<Vec<_>>()
                .join(" ");
            let card = glass(v_flex().w(cardw).h(71.).justify_center().items_center().gap(6.), 0.95)
                .rounded(13.)
                .border_color(c(if ready { tint } else { LINE }))
                .child(txt(label, 15., if ready { tint } else { MUTED }, 650))
                .child(txt(
                    tr_format!("{0}  能量{1}", "{0}  EN{1}", effects, format_args!("{:+}", s.energy)),
                    12.,
                    if ready { INK } else { MUTED },
                    500,
                ));
            d = d.child(pos(x + i as f32 * (cardw + 10.), bottom - 71., cardw, 71.).child(action(
                card,
                v,
                ("attack", i),
                move |s| {
                    s.replay = None;
                    s.lab.strike(i)
                },
            )));
        }
        if finish != 0 {
            d = d.child(
                pos(x + width * 0.5 - 108., middle - 72., 216., 145.)
                    .rounded(18.)
                    .bg(Color::rgba_u8(9, 13, 33, 0.94))
                    .items_center()
                    .justify_center()
                    .flex_col()
                    .gap(8.)
                    .child(txt(
                        if finish == 1 {
                            tr("战斗胜利", "Victory")
                        } else {
                            tr("战斗失败", "Defeat")
                        },
                        24.,
                        if finish == 1 { ICE } else { RED },
                        710,
                    ))
                    .child(txt(
                        tr_format!(
                            "{0} 回合    ·    剩余生命 {1}",
                            "Turn {0}    ·    {1} HP left",
                            t.turn.min(r.turns),
                            t.hp
                        ),
                        13.,
                        INK,
                        500,
                    ))
                    .child(action(
                        chip(144., 44., PRIMARY).child(txt(tr("再战一局", "Play again"), 15., INK, 600)),
                        v,
                        "again",
                        |s| {
                            s.replay = None;
                            s.lab.reset();
                            Ok(())
                        },
                    )),
            );
        }
        if !focus {
            d = d
                .child(pos(0., 0., w, 60.).bg(Color::rgba_u8(9, 10, 22, 0.74)))
                .child(self.bar(v, w))
                .child(self.encounter_panel(v, left, h - 72.))
                .child(self.script_panel(v, w - right - 12., right, h - 72.))
                .child(self.composer(v, x, h - 119., width));
        }
        d
    }
}
