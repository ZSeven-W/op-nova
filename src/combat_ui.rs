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
fn unit(s: &Forge, file: &str, enemy: bool) -> Option<crate::art::Media> {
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
    v: &Entity<Forge>,
    id: &'static str,
    w: f32,
    label: &str,
    value: i32,
    f: impl Fn(&mut Forge, i32) -> Result<()> + Copy + 'static,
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
        .child(row().w(w).justify_between().child(txt(short(name, 10), 15., INK, 650)).child(txt(
            format!("{value} / {total}"),
            13.,
            color,
            600,
        )))
        .child(
            div()
                .w(w)
                .h(7.)
                .rounded_full()
                .bg(c(0x39394f))
                .child(div().h(7.).w(w * value as f32 / total as f32).rounded_full().bg(c(color))),
        )
}
impl Forge {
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
            .child(row().w(inner).justify_between().child(title("关卡脚本")).child(txt(
                if b.applied { "已应用" } else { "草稿" },
                12.,
                if b.applied { ICE } else { LILAC },
                500,
            )))
            .child(line(inner))
            .child(txt(if self.design.flat { "玩家精灵" } else { "玩家模型" }, 12., MUTED, 500))
            .child(menu(
                pick(
                    inner,
                    if self.design.flat {
                        if r.sprite.is_empty() { "内置战机" } else { &r.sprite }
                    } else if r.model.is_empty() {
                        "探索者"
                    } else {
                        &r.model
                    },
                    if self.design.flat { PHOTO } else { CUBE },
                ),
                v,
                "player-bind",
                Menu::Actor(false),
            ))
            .child(stat(v, "hp", inner, "生命", r.hp, |s, i| s.lab.edit(&s.lib, |r| r.hp += 5 * i)))
            .child(stat(v, "turns", inner, "回合上限", r.turns, |s, i| {
                s.lab.edit(&s.lib, |r| r.turns += i)
            }))
            .child(line(inner))
            .child(
                row().w(inner).justify_between().child(txt("敌人波次", 14., INK, 600)).child(
                    row()
                        .child(action(ico_btn("M5 12h14"), v, "remove-wave", move |s| {
                            anyhow::ensure!(s.lab.script.waves.len() > 1, "至少保留一波");
                            s.lab.edit(&s.lib, |r| {
                                r.waves.remove(wave);
                            })
                        }))
                        .child(action(ico_btn(PLUS), v, "add-wave", move |s| {
                            anyhow::ensure!(s.lab.script.waves.len() < 5, "最多五波");
                            s.lab.edit(&s.lib, |r| {
                                let mut e = r.waves[wave].clone();
                                e.name = format!("守卫 {}", r.waves.len() + 1);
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
                        if e.sprite.is_empty() { "内置敌机" } else { &e.sprite }
                    } else if e.model.is_empty() {
                        "赤曜守卫"
                    } else {
                        &e.model
                    },
                    if self.design.flat { PHOTO } else { CUBE },
                ),
                v,
                "enemy-bind",
                Menu::Actor(true),
            ))
            .child(stat(v, "ehp", inner, "敌方生命", e.hp, move |s, i| {
                s.lab.edit(&s.lib, |r| r.waves[wave].hp += 5 * i)
            }))
            .child(stat(v, "atk", inner, "攻击强度", e.pattern[0], move |s, i| {
                s.lab.edit(&s.lib, |r| {
                    for d in &mut r.waves[wave].pattern {
                        *d = (*d + i).clamp(0, 300)
                    }
                })
            }))
            .child(stat(v, "rage", inner, "半血增伤", e.rage, move |s, i| {
                s.lab.edit(&s.lib, |r| r.waves[wave].rage += i)
            }))
            .child(txt(
                format!(
                    "循环攻击   {}",
                    e.pattern.iter().map(|v| v.to_string()).collect::<Vec<_>>().join("  ›  ")
                ),
                12.,
                MUTED,
                450,
            ));
        d.child(pos(16., h - 101., inner, 35.).child(menu(
            pick(inner, if r.background.is_empty() { "战场背景" } else { &r.background }, PHOTO),
            v,
            "background",
            Menu::Background,
        )))
        .child(pos(16., h - 57., inner, 38.).child(action(
            chip(inner, 38., FIELD).child(ico(CLI, 15., LILAC)).child(txt("编辑脚本源码", 13., INK, 500)),
            v,
            "script",
            |s| {
                if !s.lib.0.join(DRAFT).exists() {
                    battle::save(&s.lib, DRAFT, &s.lab.script, Some(&s.lab.script))?
                }
                Command::new("open").arg("-t").arg(s.lib.0.join(DRAFT)).spawn()?;
                s.note("保存 JSON 后会自动刷新试玩");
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
                chip((inner - 10.) / 3., 32., if i == j { ACTIVE } else { FIELD }).child(txt(
                    short(&t.name, 5),
                    12.,
                    INK,
                    550,
                )),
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
            .child(row().w(inner).justify_between().child(title("技能效果")).child(txt(
                format!("0{} / 03", i + 1),
                12.,
                MUTED,
                500,
            )))
            .child(tabs)
            .child(stat(v, "damage", inner, "伤害", skill.damage, move |s, d| {
                s.lab.edit(&s.lib, |r| r.skills[i].damage += d)
            }))
            .child(stat(v, "guard", inner, "格挡", skill.guard, move |s, d| {
                s.lab.edit(&s.lib, |r| r.skills[i].guard += d)
            }))
            .child(stat(v, "heal", inner, "回复", skill.heal, move |s, d| {
                s.lab.edit(&s.lib, |r| r.skills[i].heal += d)
            }))
            .child(stat(v, "energy", inner, "能量变化", skill.energy, move |s, d| {
                s.lab.edit(&s.lib, |r| r.skills[i].energy += d)
            }))
            .child(line(inner))
            .child(txt("本回合", 14., INK, 650))
            .child(row().w(inner).justify_between().child(txt("当前能量", 13., MUTED, 500)).child(txt(
                format!("{} / 5", b.state.energy),
                14.,
                ICE,
                650,
            )))
            .child(row().w(inner).justify_between().child(txt("敌方下击", 13., MUTED, 500)).child(txt(
                format!("{} 伤害", b.script.threat(b.state)),
                14.,
                RED,
                650,
            )))
            .child(line(inner))
            .child(txt(
                format!("在 {} 回合内击破 {} 波敌人", b.script.turns, b.script.waves.len()),
                13.,
                INK,
                550,
            ))
            .child(txt("按 1、2、3 出招，击破可免反击。", 12., MUTED, 450))
            .child(pos(16., h - 106., inner, 40.).child(action(
                chip(inner, 37., FIELD).child(txt("通关测试与画面验收", 13., INK, 550)),
                v,
                "solve",
                |s| {
                    anyhow::ensure!(s.busy.is_none(), "已有任务正在运行");
                    let exe = std::env::current_exe()?;
                    let root = s.lib.0.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    s.busy = Some((rx, std::time::Instant::now()));
                    std::thread::spawn(move || {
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
                    });
                    Ok(())
                },
            )))
            .child(pos(16., h - 59., inner, 41.).child(action(
                chip(inner, 41., PRIMARY).child(ico("M4 12l5 5L20 6", 16., INK)).child(txt(
                    "应用脚本",
                    14.,
                    INK,
                    600,
                )),
                v,
                "apply",
                |s| {
                    battle::save(&s.lib, LIVE, &s.lab.script, Some(&s.lab.script))?;
                    s.lab.applied = true;
                    s.note("已应用 · 打包应用将包含此关卡");
                    Ok(())
                },
            )))
    }
    pub(super) fn combat_screen(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let focus = self.immersive;
        let b = &self.lab;
        let r = &b.script;
        let t = b.state;
        let enemy = &r.waves[t.wave];
        let left = if focus { 0. } else { (w * 0.19).clamp(230., 285.) };
        let right = if focus { 0. } else { (w * 0.208).clamp(262., 307.) };
        let x = if focus { w * 0.07 } else { left + 36. };
        let width = if focus { w * 0.86 } else { w - left - right - 72. };
        let bottom = h - if focus { 24. } else { 142. };
        let mut d = div()
            .size_full()
            .bg(c(BG))
            .child(design_ui::backdrop(w, h, self.cache.get(&r.background)))
            .child(pos(0., 0., w, h).bg(Color::rgba_u8(4, 5, 18, 0.27)));
        let y = if focus { 36. } else { 68. };
        let finish = r.result(t);
        let progress = b.attack.map(|(at, _)| (at.elapsed().as_secs_f32() / 0.48).min(1.)).unwrap_or(1.);
        let hit = (progress * std::f32::consts::PI).sin();
        let size = (width * 0.437).min((bottom - y - 160.) * 0.89).max(146.);
        let middle = (bottom + y) * 0.5 + 1.;
        for side in [false, true] {
            let model = if self.design.flat {
                if side { &enemy.sprite } else { &r.sprite }
            } else if side {
                &enemy.model
            } else {
                &r.model
            };
            let unit_x = x + width * if side { 0.76 } else { 0.24 };
            let camera = Camera { yaw: if side { 46. } else { -46. }, pitch: 9., zoom: 1. };
            d = d.child(
                pos(
                    unit_x - size * 0.5 + if side { hit * 12. } else { hit * 26. },
                    middle - size * 0.5,
                    size,
                    size,
                )
                .child(Art { media: unit(self, model, side), camera, main: true }),
            );
        }
        if hit > 0.01 {
            d = d.child(
                pos(x + width * 0.35, middle - 3., width * 0.33, 6.).rounded_full().bg(Color::rgba_u8(
                    126,
                    246,
                    255,
                    hit * 0.86,
                )),
            );
        }
        let button = if focus { "退出试玩" } else { "沉浸试玩" };
        let nav = row()
            .w(width)
            .h(36.)
            .justify_between()
            .child(txt(short(&r.title, 14), 17., INK, 650))
            .child(txt(
                format!(
                    "第 {} / {} 波     ·     回合 {} / {}",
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
                    .child(action(ico_btn(ROTATE), v, "restart", |s| {
                        s.lab.reset();
                        Ok(())
                    }))
                    .child(action(
                        chip(110., 34., FIELD)
                            .child(ico(if focus { RESTORE } else { FOCUS }, 16., INK))
                            .child(txt(button, 13., INK, 550)),
                        v,
                        "focus",
                        |s| {
                            s.toggle_focus();
                            Ok(())
                        },
                    )),
            );
        d = d
            .child(pos(x, y, width, 36.).child(nav))
            .child(hp_bar(x, y + 56., width * 0.43, &r.hero, t.hp, r.hp, ICE))
            .child(hp_bar(x + width * 0.57, y + 56., width * 0.43, &enemy.name, t.enemy, enemy.hp, RED));
        let info = if finish == 0 {
            format!("能量   {} / 5       敌方下击   {} 伤害", t.energy, r.threat(t))
        } else if finish == 1 {
            "防线稳固  ·  战斗胜利".into()
        } else {
            "防线失守  ·  战斗失败".into()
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
            let label = format!("{}  {}", i + 1, short(&s.name, 7));
            let effects = [("伤", s.damage), ("防", s.guard), ("疗", s.heal)]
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
                    format!("{effects}  能量{:+}", s.energy),
                    12.,
                    if ready { INK } else { MUTED },
                    500,
                ));
            d = d.child(pos(x + i as f32 * (cardw + 10.), bottom - 71., cardw, 71.).child(action(
                card,
                v,
                ("attack", i),
                move |s| s.lab.strike(i),
            )));
        }
        if finish != 0 {
            d = d.child(pos(x + width * 0.5 - 72., middle - 22., 144., 44.).child(action(
                chip(144., 44., PRIMARY).child(txt("再战一局", 15., INK, 600)),
                v,
                "again",
                |s| {
                    s.lab.reset();
                    Ok(())
                },
            )));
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
