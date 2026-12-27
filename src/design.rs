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
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub role: String,
    pub kind: String,
    pub name: String,
    pub brief: String,
}
#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game: Option<crate::play::Game>,
    pub title: String,
    pub pitch: String,
    pub tasks: Vec<Task>,
}
impl Plan {
    pub fn validate(&self) -> Result<()> {
        if let Some(crate::play::Game::Script { program }) = &self.game {
            crate::tuning::check(&program.parameters)?;
        }
        ensure!(
            (1..=12).contains(&self.tasks.len())
                && !self.title.trim().is_empty()
                && self.title.len() < 128
                && self.pitch.len() < 1800,
            tr("策划案需要标题及 1–12 个任务", "A plan needs a title and 1–12 tasks")
        );
        if self.game.as_ref().is_some_and(|g| !matches!(g, crate::play::Game::Battle { .. })) {
            ensure!(
                self.tasks.iter().all(|t| t.kind != "battle"),
                crate::i18n::tr(
                    "非战斗原型不能添加战斗脚本任务",
                    "Only battles can have combat script tasks"
                )
            );
        }
        for t in &self.tasks {
            ensure!(
                t.role.len() <= 32
                    && t.role.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
                crate::i18n::tr("任务的素材用途无效", "Invalid asset role")
            );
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
pub fn preference(lib: &Library) -> &'static str {
    match fs::read(lib.0.join("dimension.txt")).unwrap_or_default().trim_ascii() {
        b"2D" => "2D",
        b"3D" => "3D",
        _ => "auto",
    }
}
pub fn flat(lib: &Library) -> bool {
    resolve_flat(lib, preference(lib))
}
pub fn resolve_flat(lib: &Library, choice: &str) -> bool {
    match choice {
        "2D" => true,
        "3D" => false,
        _ => lib
            .path("plan.json")
            .ok()
            .and_then(|p| fs::read(p).ok())
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .is_some_and(|p| p["dimension"] == "2D"),
    }
}
pub fn matches_project(lib: &Library, doc: &Value, idea: &str) -> bool {
    let Ok(refs) = crate::references::list(lib) else { return false };
    let ids = refs.iter().map(|r| &r.id).collect::<Vec<_>>();
    doc["source"] == idea
        && (if doc["references"].is_null() { refs.is_empty() } else { doc["references"] == json!(ids) })
        && (doc["plan"]["game"].is_null() || doc["dimension"].as_str().unwrap_or("3D") == dimension(lib))
}
pub fn dimension(lib: &Library) -> &'static str {
    if flat(lib) { "2D" } else { "3D" }
}
pub fn change_dimension(lib: &Library, value: &str) -> Result<()> {
    ensure!(matches!(value, "auto" | "2D" | "3D"), tr("请选择 2D 或 3D", "Choose 2D or 3D"));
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
            "{0} 游戏。整体游戏设定（保持一致）：\n{1}\n\n本次任务：\n{2}",
            "{0} game. Stay consistent with this game brief:\n{1}\n\nCurrent task:\n{2}",
            dimension(lib),
            project,
            prompt
        )
    })
}
pub fn prompt(idea: &str) -> String {
    format!(
        "{}\n原始创意\n{idea}\n{}",
        include_str!("plan_prompt.txt"),
        format_args!(
            "Write the title, controls, player-facing text, prompts, HUD strings and tasks in {}. This overrides earlier language instructions. Keep protocol keys, file names and role identifiers unchanged.",
            crate::i18n::language()
        )
    )
}
pub fn publish(lib: &Library, idea: &str, plan: &Plan) -> Result<()> {
    plan.validate()?;
    if let Some(game) = &plan.game {
        game.validate(lib)?;
    }
    let detected = match &plan.game {
        Some(crate::play::Game::Script { program }) => Some(program.dimension()?),
        _ => None,
    };
    let _lock = lib.lock()?;
    let selected = preference(lib);
    if let Some(d) = detected {
        ensure!(
            selected == "auto" || selected == d,
            "{}",
            tr(
                "实际生成维度与指定的维度不一致，请重试",
                "The generated scene did not match the requested dimension. Retry."
            )
        );
    }
    let effective = detected.unwrap_or_else(|| dimension(lib));
    ensure!(
        brief(lib)? == idea,
        crate::i18n::tr(
            "生成期间游戏描述已变化，原计划已保留。请再次拆分",
            "The brief changed. Previous plan kept. Generate again."
        )
    );
    let path = lib.0.join("plan.json");
    if path.exists() {
        fs::copy(
            lib.path("plan.json")?,
            lib.0.join(".forge").join(format!("{}-plan.json", crate::library::stamp())),
        )?;
    }
    let references = crate::references::list(lib)?.into_iter().map(|item| item.id).collect::<Vec<_>>();
    let prior = if plan.game.is_some() || !idea.trim().is_empty() && lib.0.join("plan.json").is_file() {
        Some(crate::project::revisions(lib))
    } else {
        None
    };
    atomic(
        &path,
        &serde_json::to_vec_pretty(
            &json!({"source":idea,"plan":plan,"dimension":effective,"prior":prior,"references":references}),
        )?,
    )
}
pub fn read_plan(lib: &Library, idea: &str) -> Option<Plan> {
    let raw = fs::read(lib.path("plan.json").ok()?).ok()?;
    let v: Value = serde_json::from_slice(&raw).ok()?;
    if !matches_project(lib, &v, idea) {
        return None;
    }
    let p: Plan = serde_json::from_value(v["plan"].clone()).ok()?;
    p.validate().ok()?;
    Some(p)
}
#[derive(Default)]
pub struct Design {
    pub refs: Vec<crate::references::Preview>,
    pub preview_ref: usize,
    pub idea: usize,
    // Keep the selected mode separate from the effective dimension. An
    // automatic choice can resolve to either a flat or a 3D project.
    pub requested: &'static str,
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
        let requested = preference(lib);
        Ok(Self {
            refs: crate::references::previews(lib)?,
            requested,
            flat: resolve_flat(lib, requested),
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
