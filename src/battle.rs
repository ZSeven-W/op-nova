//! Deterministic combat rules. The exported native players use the same reachable state transitions.
use crate::i18n::tr;
use crate::library::{Library, atomic, stamp};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashMap, fs, time::Instant};

pub const DRAFT: &str = "battle.draft.json";
pub const LIVE: &str = "battle.json";
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    pub name: String,
    pub damage: i32,
    pub guard: i32,
    pub heal: i32,
    pub energy: i32,
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Enemy {
    pub name: String,
    pub model: String,
    #[serde(default)]
    pub sprite: String,
    pub hp: i32,
    pub pattern: Vec<i32>,
    pub rage: i32,
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub title: String,
    pub hero: String,
    #[serde(default)]
    pub background: String,
    pub model: String,
    #[serde(default)]
    pub sprite: String,
    pub hp: i32,
    pub turns: i32,
    pub skills: [Skill; 3],
    pub waves: Vec<Enemy>,
}
impl Default for Rules {
    fn default() -> Self {
        Self {
            title: tr("轨道防线", "Orbital Defense").into(),
            hero: tr("探索者", "Explorer").into(),
            background: String::new(),
            model: "".into(),
            sprite: String::new(),
            hp: 100,
            turns: 18,
            skills: [
                Skill {
                    name: tr("脉冲射击", "Pulse Shot").into(),
                    damage: 16,
                    guard: 0,
                    heal: 0,
                    energy: 1,
                },
                Skill {
                    name: tr("折光护盾", "Shield").into(), damage: 5, guard: 22, heal: 5, energy: 1
                },
                Skill {
                    name: tr("星核过载", "Overload").into(),
                    damage: 48,
                    guard: 0,
                    heal: 0,
                    energy: -3,
                },
            ],
            waves: vec![
                Enemy {
                    name: tr("巡弋哨兵", "Sentinel").into(),
                    model: "".into(),
                    sprite: String::new(),
                    hp: 55,
                    pattern: vec![9, 18, 12],
                    rage: 4,
                },
                Enemy {
                    name: tr("干扰者", "Jammer").into(),
                    model: "".into(),
                    sprite: String::new(),
                    hp: 80,
                    pattern: vec![14, 26, 7],
                    rage: 5,
                },
                Enemy {
                    name: tr("赤曜核心", "Crimson Core").into(),
                    model: "".into(),
                    sprite: String::new(),
                    hp: 110,
                    pattern: vec![16, 32, 10],
                    rage: 6,
                },
            ],
        }
    }
}
#[derive(Serialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct State {
    pub turn: i32,
    pub wave: usize,
    pub hp: i32,
    pub enemy: i32,
    pub energy: i32,
    pub beat: usize,
}
impl Rules {
    pub fn validate(&self, lib: &Library) -> Result<()> {
        let label =
            |s: &str| !s.trim().is_empty() && s.chars().count() <= 32 && !s.chars().any(char::is_control);
        ensure!(
            label(&self.title)
                && label(&self.hero)
                && (1..=5).contains(&self.waves.len())
                && (1..=40).contains(&self.turns)
                && (1..=999).contains(&self.hp),
            tr(
                "标题或主角名无效，需 1–5 波，1–40 回合，生命 1–999",
                "Check title and player name. Use 1–5 waves, 1–40 turns and 1–999 HP."
            )
        );
        let model = |s: &str| -> Result<()> {
            if !s.is_empty() {
                if crate::imported::external(s) {
                    lib.path(s)?;
                    return Ok(());
                }
                ensure!(s.to_lowercase().ends_with(".op"), tr("请选择 OP 模型", "Choose an OP model"));
                lib.model(s)?;
            }
            Ok(())
        };
        for file in [&self.sprite, &self.background].into_iter().chain(self.waves.iter().map(|w| &w.sprite))
        {
            if !file.is_empty() {
                ensure!(
                    lib.list()?.iter().any(|e| e.image && e.file == *file),
                    tr_format!("缺少精灵图 {0}", "Missing sprite: {0}", file)
                );
            }
        }
        model(&self.model)?;
        for w in &self.waves {
            ensure!(
                label(&w.name)
                    && (1..=999).contains(&w.hp)
                    && (1..=10).contains(&w.pattern.len())
                    && w.pattern.iter().all(|v| (0..=300).contains(v))
                    && (0..=100).contains(&w.rage),
                tr(
                    "敌人名称、生命、攻击序列或狂暴加成无效",
                    "Invalid enemy name, HP, attack pattern or rage bonus"
                )
            );
            model(&w.model)?;
        }
        for s in &self.skills {
            ensure!(
                label(&s.name)
                    && [s.damage, s.guard, s.heal].iter().all(|v| (0..=300).contains(v))
                    && (-5..=5).contains(&s.energy),
                tr("技能名称或数值无效", "Invalid skill name or stats")
            );
        }
        ensure!(
            self.skills.iter().any(|s| s.energy >= 0) && self.skills.iter().any(|s| s.damage > 0),
            tr("需要可免费使用的技能与伤害来源", "Include a free skill and a source of damage")
        );
        Ok(())
    }
    pub fn start(&self) -> State {
        State { turn: 1, wave: 0, hp: self.hp, enemy: self.waves[0].hp, energy: 2, beat: 0 }
    }
    pub fn result(&self, s: State) -> i32 {
        if s.enemy == 0 && s.wave + 1 == self.waves.len() {
            1
        } else if s.hp <= 0 || s.turn > self.turns {
            -1
        } else {
            0
        }
    }
    pub fn threat(&self, s: State) -> i32 {
        if self.result(s) != 0 {
            return 0;
        }
        let wave = &self.waves[s.wave];
        wave.pattern[s.beat % wave.pattern.len()] + if s.enemy * 2 <= wave.hp { wave.rage } else { 0 }
    }
    pub fn step(&self, mut s: State, i: usize) -> Result<State> {
        ensure!(self.result(s) == 0, tr("本局已结束", "This battle has ended"));
        let skill = self.skills.get(i).context(tr("没有这个技能", "Skill not found"))?;
        ensure!(s.energy + skill.energy >= 0, tr("能量不足", "Not enough energy"));
        let incoming = self.threat(s);
        s.energy = (s.energy + skill.energy).min(5);
        s.hp = (s.hp + skill.heal).min(self.hp);
        s.enemy = (s.enemy - skill.damage).max(0);
        if s.enemy == 0 {
            if s.wave + 1 == self.waves.len() {
                return Ok(s);
            }
            s.wave += 1;
            s.enemy = self.waves[s.wave].hp;
            s.beat = 0;
        } else {
            s.hp = (s.hp - (incoming - skill.guard).max(0)).max(0);
            s.beat = (s.beat + 1) % self.waves[s.wave].pattern.len();
        }
        if s.hp > 0 {
            s.turn += 1
        }
        Ok(s)
    }
    pub fn compile(&self) -> Result<Graph> {
        // Enemy behaviour never depends on player HP. For a fixed state and turn,
        // the path with the most HP dominates every other one for reachability.
        let start = self.start();
        let mut seen = HashMap::from([(State { hp: 0, ..start }, 0i32)]);
        let mut queue = vec![start];
        let mut parent = vec![(0usize, 0usize)];
        let mut rows = vec![];
        let mut win = None;
        while rows.len() < queue.len() {
            let id = rows.len();
            let s = queue[id];
            let outcome = self.result(s);
            if outcome == 1 && win.is_none() {
                win = Some(id)
            }
            let mut row = [
                s.hp,
                s.enemy,
                s.energy,
                s.wave as i32,
                s.turn.min(self.turns),
                self.threat(s),
                outcome,
                -1,
                -1,
                -1,
            ];
            if outcome == 0 {
                for i in 0..3 {
                    if let Ok(next) = self.step(s, i) {
                        let key = State { hp: if next.hp == 0 { -1 } else { 0 }, ..next };
                        let pos = *seen.entry(key).or_insert_with(|| {
                            parent.push((id, i));
                            queue.push(next);
                            (queue.len() - 1) as i32
                        }) as usize;
                        if next.hp > queue[pos].hp {
                            queue[pos] = next;
                            parent[pos] = (id, i);
                        }
                        row[7 + i] = pos as i32;
                    }
                }
            }
            ensure!(
                queue.len() <= 180000,
                tr("战斗分支过多，请简化攻击序列", "Too many branches. Simplify the attack pattern.")
            );
            rows.push(row);
        }
        let mut path = vec![];
        if let Some(mut n) = win {
            while n != 0 {
                let (previous, skill) = parent[n];
                path.push(skill + 1);
                n = previous;
            }
            path.reverse();
        }
        Ok(Graph { rows, path })
    }
}
pub struct Graph {
    pub rows: Vec<[i32; 10]>,
    pub path: Vec<usize>,
}
pub fn read(lib: &Library, file: &str) -> Result<Option<Rules>> {
    if !lib.0.join(file).exists() {
        return Ok(None);
    }
    let bytes = fs::read(lib.path(file)?)?;
    ensure!(bytes.len() < 100000, tr("脚本过大", "Script too large"));
    let r: Rules = serde_json::from_slice(&bytes)
        .with_context(|| tr_format!("检查 {0} 格式", "Check the format of {0}", file))?;
    r.validate(lib)?;
    Ok(Some(r))
}
pub fn current(lib: &Library) -> Result<Rules> {
    Ok(crate::project::authored(lib)?.unwrap_or_default())
}
pub fn save(lib: &Library, file: &str, rules: &Rules, expected: Option<&Rules>) -> Result<()> {
    rules.validate(lib)?;
    if file == LIVE {
        ensure!(
            !rules.compile()?.path.is_empty(),
            tr(
                "当前脚本无法通关，请检查回合上限和敌人生命",
                "No winning path. Check the turn limit and enemy HP."
            )
        )
    }
    let _lock = lib.lock()?;
    if let Some(before) = expected {
        ensure!(
            current(lib)? == *before,
            tr("脚本已被其他操作更新，请重新加载", "The script changed. Reload it first.")
        )
    }
    let path = lib.0.join(file);
    if path.exists() {
        fs::copy(&path, lib.0.join(".forge").join(format!("{}-{file}", stamp())))?;
    }
    atomic(&path, &serde_json::to_vec_pretty(rules)?)
}
pub fn brief(script: &Rules, request: &str, lib: &Library) -> Result<String> {
    let sprites = lib.list()?.into_iter().filter(|e| e.image).map(|e| e.file).collect::<Vec<_>>();
    let models = lib.list()?.into_iter().filter(|e| !e.image).map(|e| e.file).collect::<Vec<_>>();
    let language = crate::i18n::language();
    let known = crate::project::authored(lib)?.is_some();
    let base = if known {
        serde_json::to_string(script)?
    } else {
        r#"{"title":"游戏名","hero":"主角名","model":"","sprite":"","background":"","hp":100,"turns":15,"skills":[{"name":"技能名","damage":18,"guard":0,"heal":0,"energy":1}],"waves":[{"name":"敌人名","model":"","sprite":"","hp":60,"pattern":[6,12],"rage":5}]}"#.to_string()
    };
    let bound = crate::project::art(lib)?;
    let intent = if known {
        "Edit the current project rules to meet the request."
    } else {
        "Create original rules from the project brief. The schema is illustrative only. Replace every name and design all three distinct skills, enemy patterns and wave counts around this project."
    };
    Ok(format!(
        "Write a tactical turn-based combat script. Reply only with a JSON object exactly matching this current schema, no tools or Markdown. {intent} Use {language} names (<=12 characters), 3 skills, 1-5 waves, 1-40 turns, hp in 1..999. damage, guard and heal each 0..300. Skill energy is a signed change -5..5, starts at 2, capped at 5, at least one skill must not cost energy. Enemies cycle their pattern array of 1..10 attacks of damage 0..300. Add rage 0..100 at half health. A kill cancels retaliation. Ensure a winning strategy. For background and sprite use an image filename in {sprites:?} or an empty string. For model choose an exact filename from {models:?}, or empty string for built-in.\nCurrent project asset roles: {bound:?}. Use these exact filenames when available.\nSchema or current rules: {base}\nBrief: {request}"
    ))
}
pub fn api(lib: &Library, args: &Value) -> Result<Value> {
    let mut r = current(lib)?;
    match args["op"].as_str().unwrap_or("get") {
        "get" => {
            return Ok(
                json!({"script":r,"template":crate::project::authored(lib)?.is_none(),"applied":read(lib,LIVE)?.as_ref()==Some(&r)}),
            );
        }
        "draft" => {
            let updated = serde_json::from_value(args["script"].clone())?;
            save(lib, DRAFT, &updated, Some(&r))?;
            r = updated;
        }
        "apply" => save(lib, LIVE, &r, Some(&r))?,
        "simulate" => (),
        _ => bail!(crate::i18n::tr("未知脚本操作", "Unknown battle action")),
    }
    let graph = r.compile()?;
    let mut state = r.start();
    if let Some(moves) = args["actions"].as_array() {
        for i in moves {
            state = r.step(
                state,
                i.as_u64()
                    .filter(|v| (1..=3).contains(v))
                    .context(crate::i18n::tr("使用 1–3 指定技能", "Choose a skill from 1 to 3"))?
                    as usize
                    - 1,
            )?;
        }
    }
    Ok(json!({"state":state,"outcome":r.result(state),"states":graph.rows.len(),"solution":graph.path}))
}
pub struct Lab {
    pub script: Rules,
    pub state: State,
    pub wave: usize,
    pub skill: usize,
    pub authored: bool,
    pub applied: bool,
    pub log: String,
    pub attack: Option<(Instant, usize)>,
    pub before_hit: Option<State>,
    pub undo: Vec<Rules>,
    pub redo: Vec<Rules>,
}
impl Default for Lab {
    fn default() -> Self {
        let script = Rules::default();
        Self {
            state: script.start(),
            script,
            wave: 0,
            skill: 0,
            log: String::new(),
            attack: None,
            before_hit: None,
            authored: false,
            applied: false,
            undo: vec![],
            redo: vec![],
        }
    }
}
impl Lab {
    pub fn reset(&mut self) {
        self.state = self.script.start();
        self.wave = self.wave.min(self.script.waves.len() - 1);
        self.log.clear();
        self.attack = None;
        self.before_hit = None;
    }
    pub fn load(&mut self, lib: &Library) -> Result<bool> {
        let project = crate::project::authored(lib)?;
        let changed = self.authored != project.is_some();
        self.authored = project.is_some();
        let rules = project.unwrap_or_default();
        let changed = changed || self.script != rules;
        if changed {
            self.script = rules;
            self.reset();
            self.undo.clear();
            self.redo.clear();
        }
        let applied = read(lib, LIVE)?.as_ref() == Some(&self.script);
        let dirty = changed || applied != self.applied;
        self.applied = applied;
        Ok(dirty)
    }
    pub fn edit(&mut self, lib: &Library, change: impl FnOnce(&mut Rules)) -> Result<()> {
        let mut next = self.script.clone();
        change(&mut next);
        save(lib, DRAFT, &next, Some(&self.script))?;
        self.authored = true;
        self.undo.push(self.script.clone());
        self.redo.clear();
        self.script = next;
        self.applied = read(lib, LIVE)?.as_ref() == Some(&self.script);
        self.reset();
        Ok(())
    }
    pub fn history(&mut self, lib: &Library, redo: bool) -> Result<()> {
        let next = if redo { &self.redo } else { &self.undo }
            .last()
            .context(tr("没有操作", "No actions yet"))?
            .clone();
        save(lib, DRAFT, &next, Some(&self.script))?;
        if redo {
            self.redo.pop();
            self.undo.push(self.script.clone());
        } else {
            self.undo.pop();
            self.redo.push(self.script.clone());
        }
        self.script = next;
        self.reset();
        self.applied = read(lib, LIVE)?.as_ref() == Some(&self.script);
        Ok(())
    }
    pub fn strike(&mut self, i: usize) -> Result<()> {
        let old = self.state;
        let new = self.script.step(old, i)?;
        self.state = new;
        let skill = &self.script.skills[i];
        let reply = if new.wave != old.wave || new.enemy == 0 {
            tr("击破", "Destroyed").into()
        } else {
            tr_format!("承伤 {0}", "Took {0}", (self.script.threat(old) - skill.guard).max(0))
        };
        self.log = tr_format!(
            "{0}  ·  伤害 {1}  /  {2}",
            "{0}  ·  Dealt {1}  /  {2}",
            skill.name,
            old.enemy.min(skill.damage),
            reply
        );
        self.before_hit = Some(old);
        self.attack = Some((Instant::now(), i));
        Ok(())
    }
}

pub fn sprite(enemy: bool) -> &'static [u8] {
    if enemy { include_bytes!("../assets/rival.png") } else { include_bytes!("../assets/ally.png") }
}
pub fn actor(lib: &Library, file: &str, enemy: bool) -> Result<op_editor_core::model3d::Model3d> {
    let mut model = if file.is_empty() { crate::samples::probe() } else { lib.model(file)? };
    if enemy && file.is_empty() {
        for p in &mut model.parts {
            p.color = match p.color.to_lowercase().as_str() {
                "#ff8c09" => "#fc385d".into(),
                "#eeeae1" => "#5a487f".into(),
                "#32eafa" => "#ff3979".into(),
                "#117391" => "#cc3355".into(),
                _ => p.color.clone(),
            }
        }
    }
    Ok(model)
}
