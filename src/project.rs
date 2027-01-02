//! Resolve the playable project independently of the editor's current tab.
use crate::{
    battle::{self, Rules},
    design::{self, Plan, Task},
    library::{Library, atomic},
    play::{Board, Game, Session},
    studio::Nova,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs};

fn version(lib: &Library, file: &str) -> Option<u128> {
    lib.0
        .join(file)
        .metadata()
        .ok()?
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|s| s.as_nanos())
}
pub fn revisions(lib: &Library) -> [Option<u128>; 2] {
    [version(lib, battle::DRAFT), version(lib, battle::LIVE)]
}

pub(crate) fn document(lib: &Library) -> Result<Option<Value>> {
    if !lib.0.join("plan.json").exists() {
        return Ok(None);
    }
    let path = lib.path("plan.json")?;
    ensure!(path.metadata()?.len() < 512 * 1024, crate::i18n::tr("制作清单过大", "Task list too large"));
    let v: Value = serde_json::from_slice(&fs::read(path)?)?;
    Ok(design::matches_project(lib, &v, &design::brief(lib)?).then_some(v))
}
pub fn art(lib: &Library) -> Result<BTreeMap<String, String>> {
    let Some(doc) = document(lib)? else { return Ok(Default::default()) };
    Ok(serde_json::from_value(doc["art"].clone()).unwrap_or_default())
}
pub fn role(t: &Task) -> &str {
    if !t.role.is_empty() {
        return &t.role;
    }
    // Compatibility with plans written before roles were introduced.
    if ["背景", "场景"].iter().any(|w| t.name.contains(w)) {
        "background"
    } else if ["障碍", "墙壁"].iter().any(|w| t.name.contains(w)) {
        "wall"
    } else if ["主角", "玩家"].iter().any(|w| t.name.contains(w)) {
        "hero"
    } else if ["敌人", "敌方", "首领"].iter().any(|w| t.name.contains(w)) {
        "enemy"
    } else {
        ""
    }
}
pub fn attach(lib: &Library, plan: &Plan, index: usize, file: &str) -> Result<()> {
    let task = plan.tasks.get(index).context(crate::i18n::tr("没有此任务", "Task not found"))?;
    if task.kind == "battle" {
        return Ok(());
    }
    let slot = role(task);
    if slot.is_empty() {
        return Ok(());
    }
    let _lock = lib.lock()?;
    let Some(mut doc) = document(lib)? else { return Ok(()) };
    if serde_json::from_value::<Plan>(doc["plan"].clone())? != *plan {
        return Ok(());
    }
    let image = lib
        .list()?
        .into_iter()
        .find(|a| a.file == file)
        .context(crate::i18n::tr("找不到制作结果", "Missing task output"))?
        .image;
    // Board tile roles are image-only. A script can instead put a 3D model
    // at any of those roles and address it through g.model or g.swim.
    let board_only = !matches!(plan.game, Some(Game::Script { .. }))
        && matches!(slot, "background" | "item" | "exit" | "wall");
    if image != (task.kind == "image" || design::flat(lib)) || (board_only && !image) {
        return Ok(());
    }
    doc["art"][slot] = json!(file);
    atomic(&lib.0.join("plan.json"), &serde_json::to_vec_pretty(&doc)?)
}
pub fn fill_art(lib: &Library, r: &mut Rules) -> Result<()> {
    let files = art(lib)?;
    let flat = design::flat(lib);
    let entries = lib.list()?;
    let fill = |dst: &mut String, slot: &str, image: bool| {
        if dst.is_empty()
            && let Some(file) = files.get(slot)
            && entries.iter().any(|e| e.file == *file && e.image == image)
        {
            dst.clone_from(file);
        }
    };
    fill(&mut r.background, "background", true);
    fill(if flat { &mut r.sprite } else { &mut r.model }, "hero", flat);
    for (i, w) in r.waves.iter_mut().enumerate() {
        let dst = if flat { &mut w.sprite } else { &mut w.model };
        fill(dst, &format!("enemy{}", i + 1), flat);
        fill(dst, "enemy", flat);
    }
    Ok(())
}
// A new prototype supersedes previous scripts for preview without overwriting
// draft/live files. Editing or applying creates a new revision of that file.
pub fn authored(lib: &Library) -> Result<Option<Rules>> {
    let doc = document(lib)?;
    let game = doc.as_ref().and_then(|v| v["plan"].get("game"));
    let prior = doc
        .as_ref()
        .and_then(|v| v.get("prior"))
        .and_then(|v| serde_json::from_value::<[Option<u128>; 2]>(v.clone()).ok());
    let stale =
        doc.is_none() && (lib.0.join("plan.json").exists() || !design::brief(lib)?.trim().is_empty());
    let last_change = version(lib, design::BRIEF);
    for (i, file) in [battle::DRAFT, battle::LIVE].iter().enumerate() {
        let Some(ver) = version(lib, file) else { continue };
        if prior.is_some_and(|r| r[i] == Some(ver)) || (stale && Some(ver) <= last_change) {
            continue;
        }
        if let Some(mut r) = battle::read(lib, file)? {
            if game.is_some() {
                fill_art(lib, &mut r)?;
            }
            return Ok(Some(r));
        }
    }
    if let Some(g) = game
        && let Game::Battle { mut rules } = serde_json::from_value(g.clone())?
    {
        fill_art(lib, &mut rules)?;
        rules.validate(lib)?;
        return Ok(Some(*rules));
    }
    Ok(None)
}

impl Nova {
    pub fn refresh_preview(&mut self) -> Result<()> {
        self.refresh_preview_changed().map(|_| ())
    }
    pub(crate) fn refresh_preview_changed(&mut self) -> Result<bool> {
        let next = art(&self.lib)?;
        let mut changed = self.bound != next;
        self.bound = next;
        if let Some(background) = self.bound.get("background").cloned()
            && self.entries.iter().any(|e| e.file == background)
        {
            self.ensure_loaded(&background)?;
        }
        if self.design.plan.as_ref().is_some_and(|p| matches!(p.game, Some(Game::Battle { .. }))) {
            changed |= self.lab.load(&self.lib)?;
            self.load_actors()?;
        }
        Ok(changed)
    }
    pub fn start_session(
        &mut self,
        title: String,
        game: Game,
        art: BTreeMap<String, String>,
    ) -> Result<()> {
        game.validate(&self.lib)?;
        let board = if matches!(game, Game::World { .. }) { Some(Board::new(&game)?) } else { None };
        for file in art.values() {
            self.ensure_loaded(file)?;
        }
        let machine = if let Game::Script { program } = &game {
            Some(crate::program::Machine::new_interactive(
                program,
                &art,
                &self.lib,
                self.player_only,
                &title,
            )?)
        } else {
            None
        };
        self.session = Some(Session { title, game, machine, board, scene: 0, art });
        Ok(())
    }
    pub fn start_game(&mut self) -> Result<()> {
        ensure!(
            self.busy.is_none(),
            crate::i18n::tr("制作中，请在任务结束后运行", "Wait until production finishes")
        );
        ensure!(
            self.composing.is_empty(),
            crate::i18n::tr("请先确认正在输入的文字", "Finish typing first")
        );
        let fresh = design::Design::load(&self.lib)?;
        ensure!(
            fresh.text == self.design.text && fresh.flat == self.design.flat,
            crate::i18n::tr("项目已变更，请刷新后运行", "Project changed. Refresh before playing.")
        );
        self.scan()?;
        self.design.plan = fresh.plan;
        let plan = self.design.plan.as_ref();
        if let Some(game) = plan.and_then(|p| p.game.clone()).filter(|g| !matches!(g, Game::Battle { .. }))
        {
            self.start_session(plan.unwrap().title.clone(), game, art(&self.lib)?)?;
        } else if authored(&self.lib)?.is_some() {
            let previous = self.return_mode.unwrap_or(self.mode);
            self.mode(3)?;
            self.return_mode = Some(previous);
            self.lab.reset();
            self.immersive = true;
        } else if self.lib.0.join("survival.json").is_file()
            && plan.is_none()
            && self.design.text.trim().is_empty()
        {
            self.start_survival(false)?;
        } else if self.mode == 0
            && self.design.editing
            && self.design.text.is_empty()
            && self.design.refs.is_empty()
            && plan.is_none()
            && !self.lib.0.join("plan.json").exists()
        {
            return self.try_idea();
        } else {
            self.panel.open = false;
            self.mode(0)?;
            self.design.editing = true;
            self.typing = true;
            anyhow::bail!(
                "{}",
                crate::i18n::tr(
                    "当前项目还没有可玩内容。请点击「AI 生成游戏」。",
                    "No playable project yet. Click Generate game."
                )
            );
        }
        self.replay = None;
        self.panel.open = false;
        self.typing = false;
        self.drag = None;
        self.menu = None;
        self.status.clear();
        Ok(())
    }
    pub fn stop_game(&mut self) -> Result<()> {
        self.session = None;
        self.replay = None;
        if let Some(k) = self.return_mode.take() {
            self.mode(k)?;
        }
        Ok(())
    }
    #[cfg(test)]
    pub fn local_plan(&mut self, n: usize) -> Result<()> {
        use crate::play::Mode;
        ensure!(self.busy.is_none(), crate::i18n::tr("请先等待生成结束", "Wait for generation to finish"));
        let text = self.design.text.trim();
        ensure!(!text.is_empty(), crate::i18n::tr("先写下你的游戏构想", "Describe your game first"));
        let title: String = text
            .chars()
            .skip_while(|ch| ch.is_whitespace())
            .take_while(|ch| !ch.is_control() && !"，。！？,.!？".contains(*ch))
            .take(15)
            .collect();
        let title =
            if title.is_empty() { crate::i18n::tr("我的游戏", "My game").to_string() } else { title };
        let pitch = local_modes()[n];
        let game = if n == 3 {
            Game::Battle { rules: Box::new(duel(&title)) }
        } else {
            let (mode, item, map, limit) = match n {
                1 => (
                    Mode::Deliver,
                    crate::i18n::tr("包裹", "Parcel"),
                    vec!["@...#...*", ".##.#.#..", "..*.E.##.", "#.#......", "....##..*"],
                    75,
                ),
                2 => (
                    Mode::Push,
                    crate::i18n::tr("箱子", "Box"),
                    vec!["..#...#..", ".@.*..+..", "..#...#..", "...*..+..", "..#...#.."],
                    38,
                ),
                _ => (
                    Mode::Collect,
                    crate::i18n::tr("晶石", "Crystal"),
                    vec!["@..#...*.", ".#.#.#.#.", "*#...#.#E", ".###.#.#.", "...*..#.."],
                    52,
                ),
            };
            Game::World {
                hero: crate::i18n::tr("旅人", "Traveler").into(),
                item: item.into(),
                mode,
                map: map.into_iter().map(String::from).collect(),
                limit,
            }
        };
        let battle = n == 3;
        let tasks = [
            ("image", "background", crate::i18n::tr("场景背景", "Background")),
            (
                if self.design.flat { "image" } else { "model" },
                "hero",
                crate::i18n::tr("玩家主角", "Player"),
            ),
            if battle {
                ("battle", "", crate::i18n::tr("战斗脚本", "Battle script"))
            } else {
                ("image", "item", crate::i18n::tr("关卡物品", "Level item"))
            },
        ]
        .into_iter()
        .map(|(kind, role, name)| Task {
            kind: kind.into(),
            role: role.into(),
            name: name.into(),
            brief: tr_format!(
                "为《{1}》的{2}制作{0}，结合项目设定。",
                "Create {0} for {1} using the game brief. Mode: {2}.",
                name,
                title,
                pitch
            ),
        })
        .collect();
        let plan = Plan {
            title,
            pitch: tr_format!(
                "本地原型 · {0}。可直接运行，或按清单制作专属素材。",
                "Local game · {0}. Play now or create custom assets.",
                pitch
            ),
            tasks,
            game: Some(game),
        };
        design::publish(&self.lib, &self.design.text, &plan)?;
        self.design.plan = Some(plan);
        self.design.page = 0;
        self.design.editing = false;
        self.design_ready = true;
        self.typing = false;
        self.refresh_preview()
    }
}
#[cfg(test)]
pub fn local_modes() -> [&'static str; 4] {
    [
        crate::i18n::tr("探索收集", "Collect"),
        crate::i18n::tr("往返投递", "Deliver"),
        crate::i18n::tr("推箱解谜", "Push boxes"),
        crate::i18n::tr("回合对战", "Turn-based combat"),
    ]
}
pub fn duel(title: &str) -> Rules {
    use battle::{Enemy, Skill};
    Rules {
        title: title.into(),
        hero: crate::i18n::tr("挑战者", "Challenger").into(),
        model: String::new(),
        background: String::new(),
        sprite: String::new(),
        hp: 80,
        turns: 12,
        skills: [
            Skill {
                name: crate::i18n::tr("突刺", "Thrust").into(),
                damage: 16,
                heal: 0,
                guard: 0,
                energy: 1,
            },
            Skill {
                name: crate::i18n::tr("格挡", "Block").into(),
                damage: 4,
                heal: 4,
                guard: 18,
                energy: 1,
            },
            Skill {
                name: crate::i18n::tr("破阵", "Breakthrough").into(),
                damage: 42,
                heal: 0,
                guard: 0,
                energy: -3,
            },
        ],
        waves: vec![Enemy {
            name: crate::i18n::tr("守关者", "Guardian").into(),
            hp: 135,
            rage: 4,
            pattern: vec![8, 22, 11],
            model: String::new(),
            sprite: String::new(),
        }],
    }
}
