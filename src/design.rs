//! A project-wide game brief, independent of asset and encounter instructions.
use crate::i18n::tr;
use crate::library::{Library, atomic};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;

#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub kind: String,
    pub name: String,
    pub brief: String,
}
#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub title: String,
    pub pitch: String,
    pub tasks: Vec<Task>,
}
impl Plan {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=12).contains(&self.tasks.len())
                && !self.title.trim().is_empty()
                && self.title.len() < 128
                && self.pitch.len() < 1800,
            tr("策划案需要标题及 1–12 个任务", "A plan needs a title and 1–12 tasks")
        );
        for t in &self.tasks {
            ensure!(
                ["image", "model", "battle"].contains(&t.kind.as_str())
                    && !t.name.trim().is_empty()
                    && t.name.len() <= 120
                    && !t.brief.trim().is_empty()
                    && t.brief.len() < 4200,
                tr("任务需要类型、名称和具体描述", "Each task needs a type, name and brief")
            );
        }
        Ok(())
    }
}
pub fn flat(lib: &Library) -> bool {
    fs::read(lib.0.join("dimension.txt")).is_ok_and(|s| s.trim_ascii() == b"2D")
}
pub fn dimension(lib: &Library) -> &'static str {
    if flat(lib) { "2D" } else { "3D" }
}
pub fn change_dimension(lib: &Library, value: &str) -> Result<()> {
    ensure!(matches!(value, "2D" | "3D"), tr("请选择 2D 或 3D", "Choose 2D or 3D"));
    atomic(&lib.0.join("dimension.txt"), value.as_bytes())
}
pub const BRIEF: &str = "game.md";
pub fn brief(lib: &Library) -> Result<String> {
    let path = lib.0.join(BRIEF);
    if !path.exists() {
        return Ok(String::new());
    }
    let s = fs::read_to_string(lib.path(BRIEF)?)?;
    ensure!(
        s.chars().count() <= 5000,
        tr("游戏描述限 5000 字", "Game briefs are limited to 5,000 characters")
    );
    Ok(s)
}
pub fn context(lib: &Library, prompt: &str) -> Result<String> {
    let project = brief(lib)?;
    Ok(if project.trim().is_empty() {
        prompt.into()
    } else {
        tr_format!(
            "{} 游戏。整体游戏设定（保持一致）：\n{project}\n\n本次任务：\n{prompt}",
            "{} game. Stay consistent with this game brief:\n{project}\n\nCurrent task:\n{prompt}",
            dimension(lib)
        )
    })
}
pub fn prompt(idea: &str) -> String {
    if crate::i18n::english() {
        return format!(
            r#"You are a game designer. Turn the creator's full game brief into 3 to 8 concrete production tasks in English. Return only one valid JSON object, no tools or Markdown. Format {{"title":"Game name","pitch":"Describe the player, core loop, goals and win/loss conditions","tasks":[{{"kind":"image","name":"Task name","brief":"Detailed instructions for the specialist"}}]}}. Use only image (visual assets), model (editable 3D models) or battle (combat rules) for kind. Keep characters, art direction and mechanics consistent. For combat games include a battle task defining skills, enemies, encounters and loss conditions. Do not add combat if it conflicts with the idea. Original brief:
{idea}"#
        );
    }
    format!(
        r#"你是游戏策划。先理解创作者对整款游戏的设定，然后拆为具体制作任务。只返回一个严格的 JSON，不执行工具，不要 Markdown。格式 {{"title":"游戏名","pitch":"一段精炼的核心玩法，写明玩家、循环、目标和胜负条件","tasks":[{{"kind":"image","name":"任务名","brief":"能直接交给这个工种的详细指令"}}]}}。用中文，生成 3 至 8 个任务。kind 仅可为 image（图像素材）、model（可编辑 3D 模型）或 battle（战斗规则脚本）。任务之间的角色、美术和玩法保持一致，按游戏需要选择类型。战斗类游戏至少包含一条 battle，详细定义技能、敌人、关卡和失败条件。避免添加违背原始创意的战斗。原始创意：
{idea}"#
    )
}
pub fn publish(lib: &Library, idea: &str, plan: &Plan) -> Result<()> {
    plan.validate()?;
    let _lock = lib.lock()?;
    ensure!(
        brief(lib)? == idea,
        tr(
            "生成期间游戏描述已变化，原计划已保留。请再次拆分",
            "The brief changed. The original plan was kept. Please plan again."
        )
    );
    atomic(
        &lib.0.join("plan.json"),
        &serde_json::to_vec_pretty(&json!({"source":idea,"plan":plan,"dimension":dimension(lib)}))?,
    )
}
pub fn read_plan(lib: &Library, idea: &str) -> Option<Plan> {
    let raw = fs::read(lib.path("plan.json").ok()?).ok()?;
    let v: Value = serde_json::from_slice(&raw).ok()?;
    if v["source"] != idea || v["dimension"].as_str().unwrap_or("3D") != dimension(lib) {
        return None;
    }
    let p: Plan = serde_json::from_value(v["plan"].clone()).ok()?;
    p.validate().ok()?;
    Some(p)
}
#[derive(Default)]
pub struct Design {
    pub idea: usize,
    pub flat: bool,
    pub text: String,
    pub caret: usize,
    pub plan: Option<Plan>,
    pub editing: bool,
    pub page: usize,
    pub prompts: [String; 4],
    pub scroll: usize,
    pub undo: Vec<String>,
    pub redo: Vec<String>,
}
impl Design {
    pub fn load(lib: &Library) -> Result<Self> {
        let text = brief(lib)?;
        let plan = read_plan(lib, &text);
        Ok(Self {
            flat: flat(lib),
            editing: plan.is_none(),
            plan,
            caret: text.len(),
            text,
            ..Default::default()
        })
    }
    pub fn replace(&mut self, lib: &Library, text: String, remember: bool) -> Result<()> {
        ensure!(
            text.chars().count() <= 5000,
            tr("描述最多 5000 字", "Limit the brief to 5,000 characters")
        );
        let _lock = lib.lock()?;
        ensure!(
            brief(lib)? == self.text,
            tr("外部已修改 game.md，请重新打开项目", "game.md changed on disk. Reopen the project.")
        );
        atomic(&lib.0.join(BRIEF), text.as_bytes())?;
        if remember {
            self.undo.push(self.text.clone());
            self.redo.clear();
            if self.undo.len() > 128 {
                self.undo.remove(0);
            }
        }
        self.text = text;
        self.caret = self.text.len();
        self.page = 0;
        self.scroll = 0;
        self.plan = None;
        self.editing = true;
        Ok(())
    }
    pub fn history(&mut self, lib: &Library, redo: bool) -> Result<()> {
        let value = if redo { &self.redo } else { &self.undo }
            .last()
            .cloned()
            .context(tr("暂无操作", "No actions yet"))?;
        let old = self.text.clone();
        self.replace(lib, value, false)?;
        if redo {
            self.redo.pop();
            self.undo.push(old)
        } else {
            self.undo.pop();
            self.redo.push(old)
        }
        Ok(())
    }
    pub fn insert(&mut self, lib: &Library, value: &str, all: bool, backspace: bool) -> Result<()> {
        let mut text = if all { String::new() } else { self.text.clone() };
        let mut caret = if all { 0 } else { self.caret };
        if backspace && caret > 0 {
            let at = text[..caret].char_indices().next_back().unwrap().0;
            text.remove(at);
            caret = at;
        }
        let value = value.replace("\r\n", "\n").replace('\r', "\n");
        text.insert_str(caret, &value);
        self.replace(lib, text, true)?;
        self.caret = caret + value.len();
        Ok(())
    }
}
