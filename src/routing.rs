//! Resolve task requirements against local programs, cached catalogs and user preferences.
use crate::i18n::tr;
use crate::{
    discovery,
    library::atomic,
    tools::{self, support},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs};
pub const NAMES: [&str; 5] = ["text", "image", "model", "battle", "plan"];
pub const MAX_WORKERS: usize = 5;
pub fn label(k: usize) -> &'static str {
    [
        tr("提示词润色", "Prompt editing"),
        tr("图像生成", "Image creation"),
        tr("3D 建模", "3D modeling"),
        tr("战斗脚本", "Battle script"),
        tr("游戏策划", "Game planning"),
    ][k]
}
pub const ORDER: [usize; 5] = [4, 0, 1, 2, 3];
pub const FLOW: &str = "Google Flow";
pub fn kind(v: &str) -> Result<usize> {
    NAMES.iter().position(|s| *s == v).context(tr(
        "任务需为 plan、text、image、model 或 battle",
        "Choose plan, text, image, model or battle",
    ))
}
pub fn slot(k: usize) -> usize {
    if k == 4 { 0 } else { k }
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub provider: String,
    #[serde(default)]
    pub model: String,
}
impl Target {
    pub fn new(name: &str, id: &str) -> Self {
        Self { provider: name.into(), model: id.into() }
    }
    pub fn description(&self) -> String {
        if self.model.is_empty() {
            self.provider.clone()
        } else {
            format!("{}  /  {}", self.provider, discovery::display(&self.provider, &self.model))
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rule {
    pub auto: bool,
    pub priority: Vec<Target>,
}
impl Default for Rule {
    fn default() -> Self {
        Self { auto: true, priority: vec![] }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub rules: [Rule; 5],
    pub disabled: BTreeSet<String>,
    pub retry: bool,
    pub workers: usize,
}
impl Default for Settings {
    fn default() -> Self {
        Self { rules: Default::default(), disabled: Default::default(), retry: true, workers: 2 }
    }
}

impl Settings {
    pub fn load() -> Result<Self> {
        let path = support().join("dispatch.json");
        if path.exists() {
            let s: Self = serde_json::from_slice(&fs::read(path)?).context(tr(
                "调度配置格式无效，请检查 dispatch.json",
                "Invalid routing settings. Check dispatch.json.",
            ))?;
            ensure!((1..=MAX_WORKERS).contains(&s.workers), tr("并行数应为 1–5", "Set concurrency to 1–5"));
            return Ok(s);
        }
        let mut s = Self::default();
        // A missing legacy entry meant "use the default", not a user override.
        if let Ok(bytes) = fs::read(support().join("settings.json")) {
            let v: Value = serde_json::from_slice(&bytes)
                .context(tr("旧版 settings.json 格式错误", "Invalid legacy settings.json"))?;
            for k in ORDER {
                if let Some(name) = v["provider"][slot(k)].as_str().filter(|s| !s.is_empty()) {
                    let id = v["model"][slot(k)].as_str().unwrap_or("");
                    // Earlier local builds saved Codex even for slots the user never touched.
                    if name != "Codex" || !id.is_empty() {
                        s.rules[k].priority.push(Target::new(name, id));
                    }
                }
            }
        }
        Ok(s)
    }
    pub fn save(&self) -> Result<()> {
        fs::create_dir_all(support())?;
        atomic(&support().join("dispatch.json"), &serde_json::to_vec_pretty(self)?)
    }
    pub fn validate_choice(k: usize, t: &Target) -> Result<()> {
        ensure!(
            tools::providers(slot(k)).contains(&t.provider),
            tr("此工具不支持该任务", "This tool does not support the task")
        );
        ensure!(
            t.model.len() <= 256 && !t.model.starts_with('-') && !t.model.chars().any(char::is_control),
            tr("模型 ID 无效", "Invalid model ID")
        );
        ensure!(
            t.provider != FLOW || t.model.is_empty(),
            tr("Flow 在网页中选择模型", "Choose the Flow model on the web")
        );
        Ok(())
    }
    pub fn set(&mut self, k: usize, r: Rule) -> Result<()> {
        ensure!(
            r.priority.len() <= 8,
            tr("每项最多配置 8 个候选模型", "Choose up to eight models per task")
        );
        for (i, t) in r.priority.iter().enumerate() {
            Self::validate_choice(k, t)?;
            ensure!(!r.priority[..i].contains(t), tr("同一模型不能重复添加", "Model already added"));
        }
        self.rules[k] = r;
        Ok(())
    }
    pub fn select(&mut self, k: usize, name: &str, id: &str) -> Result<()> {
        let t = Target::new(name, id);
        Self::validate_choice(k, &t)?;
        let chain = &mut self.rules[k].priority;
        chain.retain(|v| *v != t);
        chain.insert(0, t);
        chain.truncate(8);
        self.save()
    }
    pub fn configure(&mut self, args: &Value) -> Result<()> {
        if let Some(k) = args.get("kind") {
            self.set(
                kind(k.as_str().context(crate::i18n::tr("任务名无效", "Invalid task name"))?)?,
                serde_json::from_value(args["rule"].clone())?,
            )?;
        }
        if let Some(v) = args.get("disabled") {
            self.disabled = serde_json::from_value(v.clone())?
        }
        if let Some(v) = args.get("retry") {
            self.retry =
                v.as_bool().context(crate::i18n::tr("retry 应为布尔值", "Expected a boolean for retry"))?
        }
        if let Some(v) = args.get("workers") {
            self.workers = v
                .as_u64()
                .filter(|i| (1..=MAX_WORKERS as u64).contains(i))
                .context(crate::i18n::tr("并发数应为 1–5", "Parallel tasks must be 1–5"))?
                as usize
        }
        self.save()
    }
    pub fn catalog(&self) -> Value {
        let list:Vec<_>=NAMES.iter().enumerate().map(|(k,name)|{
            let options:Vec<_>=tools::providers(slot(k)).iter().map(|v|{
                let entry=inspect(v,k);
                json!({"name":v,"models":tools::models(v,slot(k)),"backend":entry.backend,"status":entry.status,"enabled":!self.disabled.contains(v)})
            }).collect();
            json!({"kind":name,"options":options,"rule":self.rules[k],"resolved":resolve(self,k,false)})
        }).collect();
        json!({"selected":self,"config":support().join("dispatch.json"),"tools":list})
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Device {
    pub name: String,
    pub backend: &'static str,
    pub status: &'static str,
    pub usable: bool,
    #[serde(skip)]
    pub signed_in: bool,
    pub count: usize,
}
pub fn inspect(name: &str, k: usize) -> Device {
    let (backend, program) = match name {
        FLOW => ("网页", String::new()),
        "Codex" => ("CLI", "codex".into()),
        "Claude Code" => ("CLI", "claude".into()),
        "Antigravity" => ("CLI", "agy".into()),
        "DSH" => ("CLI", "dsh".into()),
        "OpenCode" => ("CLI", "opencode".into()),
        "Grok Build" => ("CLI", "grok".into()),
        _ if name.ends_with(" · ACP") => (
            "ACP",
            crate::acp::enabled()
                .into_iter()
                .find(|a| a.name == name)
                .map(|a| a.command)
                .unwrap_or_default(),
        ),
        _ => tools::extras()
            .unwrap_or_default()
            .into_iter()
            .find(|t| t.name == name && t.kind == NAMES[slot(k)])
            .map(|t| (if t.tool.is_some() { "MCP" } else { "CLI" }, t.command))
            .unwrap_or(("CLI", String::new())),
    };
    let count = tools::models(name, slot(k)).len().saturating_sub(1);
    let path = tools::find_bin(&program);
    #[cfg(unix)]
    let executable = {
        use std::os::unix::fs::PermissionsExt;
        path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    #[cfg(not(unix))]
    let executable = path.is_file();
    let auth = match name {
        _ if discovery::status_command(name).is_some() => {
            fs::read(support().join(format!("{name}.login"))).ok()
        }
        "Grok Build" if fs::read(support().join("grok-login-required")).is_ok_and(|v| v == b"yes") => {
            Some(b"no".to_vec())
        }
        _ => None,
    };
    let signed_in = executable && auth.as_deref() == Some(b"yes");
    let (status, usable) = if name == FLOW {
        ("手动导入", true)
    } else if !executable {
        ("未安装", false)
    } else if auth.as_deref() == Some(b"no") {
        ("未登录", false)
    } else if count > 0 {
        ("已发现", true)
    } else {
        ("已安装", true)
    };
    Device { name: name.into(), backend, status, usable, count, signed_in }
}
pub fn devices() -> Vec<Device> {
    let mut seen = BTreeSet::new();
    let mut list = vec![];
    for k in ORDER {
        for name in tools::providers(slot(k)) {
            if seen.insert(name.clone()) {
                list.push(inspect(&name, k));
            }
        }
    }
    list
}
#[derive(Debug, Clone, Serialize, Default)]
pub struct Route {
    pub candidates: Vec<Target>,
    pub skipped: Vec<(String, String)>,
    pub preferred: usize,
}
fn priorities(k: usize) -> &'static [&'static str] {
    match k {
        4 => &["Claude Code", "Codex", "Antigravity", "OpenCode", "DSH", "Grok Build"],
        0 => &["DSH", "Antigravity", "Claude Code", "OpenCode", "Codex", "Grok Build"],
        1 => &["Codex"],
        2 => &["Antigravity", "Codex", "Claude Code", "OpenCode", "DSH", "Grok Build"],
        _ => &["Codex", "OpenCode", "Claude Code", "DSH", "Antigravity", "Grok Build"],
    }
}
fn auto_choice(name: &str, k: usize) -> Target {
    let ids = tools::models(name, slot(k));
    let wanted = match (name, k) {
        ("Claude Code", 0) => "haiku",
        ("Claude Code", _) => "sonnet",
        ("Antigravity", 0) => "-medium",
        ("Antigravity", _) => "-high",
        ("DSH", 0) => "flash",
        ("DSH", _) => "pro",
        _ => "",
    };
    let id = if name == "OpenCode" {
        ids.iter()
            .find(|id| id.starts_with("opencode/") && id.ends_with("-free") && id.contains("deepseek"))
    } else if wanted.is_empty() {
        None
    } else {
        ids.iter().skip(1).find(|x| x.contains(wanted))
    };
    Target::new(name, id.map_or("", String::as_str))
}
pub fn accepts_images(name: &str) -> bool {
    !name.ends_with(" · ACP")
        && !matches!(name, FLOW | "DSH" | "Claude Code" | "Antigravity" | "Grok Build")
}
pub fn resolve(s: &Settings, k: usize, photo: bool) -> Route {
    let mut route = Route::default();
    let mut available = tools::providers(slot(k));
    available.dedup();
    let rule = &s.rules[k];
    let mut requests = rule.priority.clone();
    if rule.auto {
        available.sort_by_key(|name| priorities(k).iter().position(|v| *v == name).unwrap_or(99));
        for name in &available {
            if name != FLOW && !requests.iter().any(|v| v.provider == *name) {
                requests.push(auto_choice(name, k))
            }
        }
    }
    for (i, t) in requests.into_iter().enumerate() {
        let name = &t.provider;
        let entry = inspect(name, k);
        let reason = if s.disabled.contains(name) {
            Some("已停用")
        } else if !available.contains(name) {
            Some("未配置")
        } else if !entry.usable {
            Some(entry.status)
        } else if photo && !accepts_images(name) {
            Some("不支持图片参考")
        } else if name == FLOW && !route.candidates.is_empty() {
            Some("网页工具只能作为首选")
        } else {
            None
        };
        if let Some(why) = reason {
            route.skipped.push((name.clone(), why.into()));
            continue;
        }
        if i < rule.priority.len() {
            route.preferred += 1;
        }
        let manual = name == FLOW;
        route.candidates.push(t);
        if manual || !s.retry {
            break;
        }
    }
    route
}
