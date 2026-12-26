//! Data-only prototypes. An AI response can describe a level or a decision graph,
//! never executable code. Keyboard input and on-screen controls share transitions.
use crate::{battle::Rules, library::Library};
use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Game {
    Script {
        #[serde(flatten)]
        program: crate::program::Program,
    },
    Battle {
        rules: Box<Rules>,
    },
    World {
        mode: Mode,
        hero: String,
        item: String,
        map: Vec<String>,
        limit: usize,
    },
    Story {
        scenes: Vec<Scene>,
    },
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Collect,
    Deliver,
    Push,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub title: String,
    pub text: String,
    pub choices: Vec<Choice>,
    #[serde(default)]
    pub win: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub label: String,
    pub to: usize,
}
pub fn valid(s: &str, n: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= n && !s.chars().any(char::is_control)
}
impl Game {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Script { .. } => crate::i18n::tr("实时玩法", "Real-time game"),
            Self::Battle { .. } => crate::i18n::tr("回合对战", "Turn-based combat"),
            Self::Story { .. } => crate::i18n::tr("分支剧情", "Branching story"),
            Self::World { mode, .. } => match mode {
                Mode::Collect => crate::i18n::tr("探索收集", "Collect"),
                Mode::Deliver => crate::i18n::tr("往返投递", "Deliver"),
                Mode::Push => crate::i18n::tr("推箱解谜", "Push boxes"),
            },
        }
    }
    pub fn validate(&self, lib: &Library) -> Result<()> {
        match self {
            Self::Script { program } => program.probe()?,
            Self::Battle { rules } => {
                rules.validate(lib)?;
                ensure!(
                    rules.as_ref() != &Rules::default(),
                    crate::i18n::tr("请根据描述设计一份新关卡", "Design a new level for this brief")
                );
                ensure!(
                    !rules.compile()?.path.is_empty(),
                    crate::i18n::tr("生成的关卡无法通关，请重新生成", "Unwinnable level. Try again.")
                );
            }
            Self::Story { scenes } => {
                ensure!(
                    (3..=24).contains(&scenes.len()),
                    crate::i18n::tr("剧情需要 3–24 幕", "A story needs 3–24 scenes")
                );
                for s in scenes {
                    ensure!(
                        valid(&s.title, 24)
                            && valid(&s.text, 170)
                            && s.choices.len() <= 4
                            && (!s.win || s.choices.is_empty())
                            && s.choices.iter().all(|a| valid(&a.label, 28) && a.to < scenes.len()),
                        crate::i18n::tr("剧情内容或跳转无效", "Invalid story or transition")
                    );
                }
                let mut reached = HashSet::new();
                let mut stack = vec![0];
                while let Some(i) = stack.pop() {
                    if reached.insert(i) {
                        stack.extend(scenes[i].choices.iter().map(|a| a.to))
                    }
                }
                ensure!(
                    reached.len() == scenes.len()
                        && scenes.iter().any(|s| s.win)
                        && scenes.iter().any(|s| s.choices.len() >= 2),
                    crate::i18n::tr(
                        "需要可达的分支和成功结局",
                        "Make all scenes reachable with a winning ending"
                    )
                );
            }
            Self::World { hero, item, .. } => {
                ensure!(
                    valid(hero, 14) && valid(item, 10),
                    crate::i18n::tr("请缩短主角或物品名称", "Shorten the hero or item name")
                );
                let b = Board::new(self)?;
                ensure!(
                    b.solvable(),
                    crate::i18n::tr(
                        "地图无法在指定步数内通关，请重试或简化地图",
                        "Move limit too low. Simplify the map."
                    )
                );
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Position {
    at: usize,
    items: Vec<usize>,
    carrying: bool,
}
#[derive(Clone)]
pub struct Board {
    pub mode: Mode,
    pub width: usize,
    pub cells: Vec<u8>,
    pub limit: usize,
    pub total: usize,
    pub steps: usize,
    start: Position,
    state: Position,
    history: Vec<Position>,
}
impl Board {
    pub fn new(game: &Game) -> Result<Self> {
        let Game::World { mode, map, limit, .. } = game else {
            bail!(crate::i18n::tr("缺少地图", "Missing map"))
        };
        ensure!(
            (3..=10).contains(&map.len()) && (1..=300).contains(limit),
            crate::i18n::tr("地图高度或步数无效", "Invalid height or move limit")
        );
        let width = map[0].len();
        ensure!(
            (4..=16).contains(&width)
                && map.iter().all(|r| r.len() == width && r.bytes().all(|v| b".#@*E+".contains(&v))),
            crate::i18n::tr("地图宽度或符号无效", "Invalid map width or symbols")
        );
        let cells = map.concat().into_bytes();
        let find =
            |c| cells.iter().enumerate().filter_map(|(i, v)| (*v == c).then_some(i)).collect::<Vec<_>>();
        let start = find(b'@');
        let items = find(b'*');
        let goals = find(b'+').len();
        let exits = find(b'E').len();
        let total = items.len();
        ensure!(
            start.len() == 1
                && if *mode == Mode::Push {
                    (1..=3).contains(&total) && goals == total && exits == 0
                } else {
                    (1..=8).contains(&total) && exits == 1 && goals == 0
                },
            crate::i18n::tr("请检查起点、目标和物品数量", "Check the start, exit and item count")
        );
        let start = Position { at: start[0], items, carrying: false };
        Ok(Self {
            width,
            cells,
            mode: *mode,
            limit: *limit,
            total,
            start: start.clone(),
            state: start,
            steps: 0,
            history: vec![],
        })
    }
    pub fn at(&self) -> usize {
        self.state.at
    }
    pub fn has(&self, i: usize) -> bool {
        self.state.items.contains(&i)
    }
    pub fn carrying(&self) -> bool {
        self.state.carrying
    }
    pub fn progress(&self) -> usize {
        if self.mode == Mode::Push {
            self.state.items.iter().filter(|&&p| self.cells[p] == b'+').count()
        } else {
            self.total - self.state.items.len() - usize::from(self.state.carrying)
        }
    }
    fn won(&self, p: &Position) -> bool {
        match self.mode {
            Mode::Push => p.items.iter().all(|&i| self.cells[i] == b'+'),
            _ => p.items.is_empty() && !p.carrying && self.cells[p.at] == b'E',
        }
    }
    pub fn outcome(&self) -> i8 {
        if self.won(&self.state) {
            1
        } else if self.steps >= self.limit {
            -1
        } else {
            0
        }
    }
    fn neighbor(&self, p: usize, dir: usize) -> Option<usize> {
        let n = match dir {
            0 => p.checked_sub(self.width)?,
            1 if p % self.width + 1 < self.width => p + 1,
            2 => p + self.width,
            3 if !p.is_multiple_of(self.width) => p - 1,
            _ => return None,
        };
        self.cells.get(n).filter(|&&c| c != b'#').map(|_| n)
    }
    fn advance(&self, p: &Position, dir: usize) -> Option<Position> {
        let at = self.neighbor(p.at, dir)?;
        let mut next = p.clone();
        next.at = at;
        if let Some(k) = next.items.iter().position(|&i| i == at) {
            match self.mode {
                Mode::Push => {
                    let dest = self.neighbor(at, dir)?;
                    if next.items.contains(&dest) {
                        return None;
                    }
                    next.items[k] = dest;
                    next.items.sort_unstable();
                }
                Mode::Deliver if p.carrying => (),
                _ => {
                    next.items.remove(k);
                    next.carrying = self.mode == Mode::Deliver;
                }
            }
        }
        if self.cells[at] == b'E' {
            next.carrying = false
        }
        Some(next)
    }
    pub fn step(&mut self, dir: usize) {
        if self.outcome() == 0
            && let Some(next) = self.advance(&self.state, dir)
        {
            self.history.push(std::mem::replace(&mut self.state, next));
            self.steps += 1;
        }
    }
    pub fn undo(&mut self) {
        if let Some(p) = self.history.pop() {
            self.state = p;
            self.steps -= 1;
        }
    }
    pub fn reset(&mut self) {
        self.state = self.start.clone();
        self.steps = 0;
        self.history.clear();
    }
    fn solvable(&self) -> bool {
        let mut seen = HashSet::from([self.start.clone()]);
        let mut queue = VecDeque::from([(self.start.clone(), 0)]);
        while let Some((state, n)) = queue.pop_front() {
            if self.won(&state) {
                return true;
            }
            if n == self.limit {
                continue;
            }
            for d in 0..4 {
                if let Some(next) = self.advance(&state, d)
                    && seen.insert(next.clone())
                {
                    if seen.len() > 60000 {
                        return false;
                    }
                    queue.push_back((next, n + 1))
                }
            }
        }
        false
    }
}
pub struct Session {
    pub title: String,
    pub game: Game,
    pub machine: Option<crate::program::Machine>,
    pub board: Option<Board>,
    pub scene: usize,
    pub art: std::collections::BTreeMap<String, String>,
}
impl Session {
    pub fn act(&mut self, i: usize) {
        if let Some(b) = &mut self.board {
            b.step(i)
        } else if let Game::Story { scenes } = &self.game
            && let Some(c) = scenes[self.scene].choices.get(i)
        {
            self.scene = c.to
        }
    }
    pub fn reset(&mut self) {
        self.scene = 0;
        if let Some(b) = &mut self.board {
            b.reset()
        }
    }
}
