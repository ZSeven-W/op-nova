//! Authored integer game settings. The same values are visible to desktop,
//! Web and mini-game builds. Values never become JavaScript source text.
use crate::{
    design::Plan,
    i18n::tr,
    library::{Library, atomic},
    play::Game,
    studio::Nova,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    pub id: String,
    pub label: String,
    pub min: i32,
    pub max: i32,
    #[serde(default = "one")]
    pub step: i32,
    pub default: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<i32>,
}
fn one() -> i32 {
    1
}
impl Parameter {
    pub fn current(&self) -> i32 {
        self.value.unwrap_or(self.default)
    }
    fn accepts(&self, n: i32) -> bool {
        (self.min..=self.max).contains(&n)
            && self.step > 0
            && (i64::from(n) - i64::from(self.min)) % i64::from(self.step) == 0
    }
}
pub fn check(params: &[Parameter]) -> Result<()> {
    let mut ids = BTreeSet::new();
    let valid = params.len() <= 4
        && params.iter().all(|p| {
            (1..=28).contains(&p.id.len())
                && p.id.as_bytes()[0].is_ascii_lowercase()
                && p.id.bytes().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == b'_')
                && ids.insert(&p.id)
                && crate::play::valid(&p.label, 24)
                && p.min >= -1_000_000
                && p.max <= 1_000_000
                && p.max > p.min
                && p.accepts(p.max)
                && p.accepts(p.default)
                && p.accepts(p.current())
        });
    ensure!(valid, tr("玩法参数无效，请检查范围和步长", "Check the parameter range and step"));
    Ok(())
}
pub fn values(params: &[Parameter]) -> BTreeMap<&str, i32> {
    params.iter().map(|p| (p.id.as_str(), p.current())).collect()
}
pub(crate) fn amend(parameters: &mut [Parameter], changes: &Value) -> Result<bool> {
    check(parameters)?;
    let err = tr("玩法参数无效，请检查范围和步长", "Check the parameter range and step");
    let input = changes.as_object().context(err)?;
    ensure!(!input.is_empty(), err);
    let mut modified = false;
    for (key, val) in input {
        let p = parameters.iter_mut().find(|p| p.id == *key).context(err)?;
        let value = if val.is_null() {
            p.default
        } else {
            val.as_i64().and_then(|n| i32::try_from(n).ok()).context(err)?
        };
        ensure!(p.accepts(value), err);
        let next_value = (value != p.default).then_some(value);
        modified |= p.value != next_value;
        p.value = next_value;
    }
    Ok(modified)
}
pub fn tune(lib: &Library, expected: &Plan, changes: &Value) -> Result<Plan> {
    let _lock = lib.lock()?;
    let changed = tr("项目已变更，请刷新后运行", "Project changed. Refresh before playing.");
    let mut doc = crate::project::document(lib)?.context(changed)?;
    ensure!(serde_json::from_value::<Plan>(doc["plan"].clone())? == *expected, changed);
    let mut next = expected.clone();
    let Some(Game::Script { program }) = &mut next.game else { anyhow::bail!("{}", changed) };
    let modified = amend(&mut program.parameters, changes)?;
    if !modified {
        return Ok(next);
    }
    // Reject bad combinations without touching the working document.
    program.probe()?;
    ensure!(program.dimension()? == doc["dimension"].as_str().context(changed)?, changed);
    doc["plan"]["game"]["parameters"] = json!(program.parameters);
    let bytes = serde_json::to_vec_pretty(&doc)?;
    ensure!(bytes.len() < 512 * 1024, tr("制作清单过大", "Task list too large"));
    atomic(&lib.0.join("plan.json"), &bytes)?;
    Ok(next)
}
impl Nova {
    pub fn tune_game(&mut self, changes: &Value) -> Result<()> {
        ensure!(
            self.busy.is_none() && self.session.is_none(),
            tr("请等待当前任务结束", "Wait for the current task to finish")
        );
        let plan = self.design.plan.as_ref().context(tr("请先生成游戏", "Generate a game first"))?;
        self.design.plan = Some(tune(&self.lib, plan, changes)?);
        self.status.clear();
        Ok(())
    }
}
