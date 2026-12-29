//! One execution path for desktop, CLI, MCP and whole-plan runs.
use crate::i18n::tr;
use crate::{
    battle, design,
    library::{Library, atomic, stamp},
    routing::{self, FLOW, NAMES, Route, Settings, Target},
    tools::{self, Product},
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Instant, UNIX_EPOCH},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attempt {
    pub target: Target,
    pub status: String,
    pub ms: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    pub id: String,
    pub kind: usize,
    pub name: String,
    pub time: u64,
    pub attempts: Vec<Attempt>,
    pub status: String,
    pub output: Option<String>,
}
impl Record {
    fn write(&self, lib: &Library) -> Result<()> {
        let dir = lib.0.join(".forge/dispatch");
        fs::create_dir_all(&dir)?;
        atomic(&dir.join(format!("{}.json", self.id)), &serde_json::to_vec_pretty(self)?)
    }
}
pub fn history(lib: &Library) -> Vec<Record> {
    let Ok(folder) = fs::read_dir(lib.0.join(".forge/dispatch")) else { return vec![] };
    let mut paths = folder
        .flatten()
        .map(|e| e.path())
        .filter(|p| !p.is_symlink() && p.extension().is_some_and(|e| e == "json"))
        .collect::<Vec<_>>();
    paths.sort();
    paths
        .into_iter()
        .rev()
        .take(60)
        .filter_map(|p| {
            let item: Record = serde_json::from_slice(&fs::read(p).ok()?).ok()?;
            (item.kind < NAMES.len()).then_some(item)
        })
        .collect()
}
fn save(lib: &Library, project: &str, old: Option<&battle::Rules>, product: Product) -> Result<Value> {
    Ok(match product {
        Product::Plan(plan) => {
            design::publish(lib, project, &plan)?;
            json!({"plan":plan})
        }
        Product::Battle(rules) => {
            battle::save(lib, battle::DRAFT, &rules, old)?;
            json!({"battle":rules,"applied":false})
        }
        Product::Revision(rev, change) => {
            crate::trial::edit(lib, &rev, Some(*change), None, None, None)?.reply(false)
        }
        Product::Text(t) => json!({"text":t}),
        Product::Model(name, m) => json!({"file":lib.add_model(&name,&m)?}),
        Product::File(path, name) => json!({"file":lib.import(&path,name.as_deref())?}),
    })
}
#[derive(Debug, Clone, Serialize)]
pub struct Job {
    #[serde(skip)]
    pub trace: String,
    pub kind: usize,
    pub name: String,
    pub ids: Vec<usize>,
    pub route: Route,
    #[serde(skip)]
    pub prompt: String,
}
impl Job {
    fn run(
        &self,
        lib: &Library,
        source: Option<&str>,
        project: &str,
        dimension: &str,
        draft: Option<&crate::trial::Draft>,
    ) -> Result<Value> {
        let mut record = Record {
            id: self.trace.clone(),
            kind: self.kind,
            name: self.name.clone(),
            time: UNIX_EPOCH.elapsed()?.as_secs(),
            attempts: vec![],
            status: "等待".into(),
            output: None,
        };
        let result = self.try_next(lib, source, project, dimension, &mut record, draft);
        if result.is_err() {
            if let Some(last) = record.attempts.last_mut()
                && matches!(last.status.as_str(), "运行中" | "输出已验证")
            {
                last.status = "项目更新或保存失败".into();
            }
            record.status = "失败".into();
        }
        // A failed log write must not cause a second, billable request.
        if let Err(err) = record.write(lib) {
            eprintln!("{}", tr_format!("记录调度结果失败 {0}", "Failed to log run: {0}", err));
        }
        result
    }
    fn try_next(
        &self,
        lib: &Library,
        source: Option<&str>,
        project: &str,
        dimension: &str,
        record: &mut Record,
        draft: Option<&crate::trial::Draft>,
    ) -> Result<Value> {
        ensure!(
            !self.prompt.trim().is_empty() && self.prompt.len() <= 24000,
            tr("请填写任务要求", "Enter task instructions")
        );
        let old = if self.kind == 3 { Some(battle::current(lib)?) } else { None };
        let revision =
            source.map(|f| lib.path(f)?.metadata()?.modified().map_err(anyhow::Error::from)).transpose()?;
        let refs = if self.kind == 4 { Some(crate::references::list(lib)?) } else { None };
        let preference = design::preference(lib);
        let check = || -> Result<()> {
            if let Some(snapshot) = &refs {
                ensure!(
                    snapshot == &crate::references::list(lib)? && preference == design::preference(lib),
                    crate::i18n::tr(
                        "参考或维度已改变，请重新生成",
                        "Reference or dimension changed. Generate again."
                    )
                );
            }
            ensure!(
                design::brief(lib)? == project && design::dimension(lib) == dimension,
                tr("项目设定已变化，已停止调度", "Stopped because the game brief changed")
            );
            if let Some(script) = &old {
                ensure!(
                    &battle::current(lib)? == script,
                    tr("战斗草稿已更新，已停止调度", "Stopped because the battle draft changed")
                )
            }
            if let Some(file) = source {
                ensure!(
                    Some(lib.path(file)?.metadata()?.modified()?) == revision,
                    tr("参考素材已更新，已停止调度", "Stopped because the reference changed")
                )
            }
            Ok(())
        };
        if self.route.candidates.is_empty() {
            bail!(tr_format!(
                "{0}没有可用工具，请在「模型调度」检查登录和分配规则",
                "No tools for {0}. Check sign-in and Model routing.",
                routing::label(self.kind)
            ))
        }
        let mut errors = Vec::new();
        for t in &self.route.candidates {
            check()?;
            if t.provider == FLOW {
                record.status = "待手动导入".into();
                record.attempts.push(Attempt { target: t.clone(), status: record.status.clone(), ms: 0 });
                return Ok(json!({"manual":true,"provider":FLOW,"model":"","dispatch":record.id}));
            }
            if crate::discovery::status_command(&t.provider).is_some()
                && !fs::read(tools::support().join(format!("{}.login", t.provider)))
                    .is_ok_and(|b| b == b"yes")
                && crate::discovery::login(&t.provider) == Some(false)
            {
                record.attempts.push(Attempt { target: t.clone(), status: "未登录".into(), ms: 0 });
                errors.push(tr_format!("{0} · 未登录", "{0} · Signed out", t.provider));
                continue;
            }
            record.status = "运行中".into();
            record.attempts.push(Attempt { target: t.clone(), status: "运行中".into(), ms: 0 });
            record.write(lib)?;
            let start = Instant::now();
            let output = tools::execute(lib, t, self.kind, &self.prompt, source, old.as_ref(), draft);
            let attempt = record.attempts.last_mut().unwrap();
            attempt.ms = start.elapsed().as_millis() as u64;
            match output {
                Ok(output) => {
                    check()?;
                    // Persist only after a validated result. A local conflict is terminal.
                    attempt.status = "输出已验证".into();
                    let mut value = save(lib, project, old.as_ref(), output)?;
                    attempt.status = "完成".into();
                    record.status = "完成".into();
                    record.output = value["file"].as_str().map(str::to_owned);
                    value["provider"] = json!(t.provider);
                    value["model"] = json!(t.model);
                    value["dispatch"] = json!(record.id);
                    value["attempts"] = json!(record.attempts);
                    return Ok(value);
                }
                Err(e) => {
                    let msg = format!("{e:#}");
                    let reason = if msg.contains("超时")
                        || msg.contains("timed out")
                        || msg.contains(tr("生成超时", "Generation timed out"))
                    {
                        "超时"
                    } else if msg.contains("未登录")
                        || msg.contains("not signed in")
                        || msg.contains(tr("未登录", "Signed out"))
                    {
                        "未登录"
                    } else if msg.contains("JSON") || msg.contains("field") || msg.contains("expected") {
                        "输出无效"
                    } else {
                        "调用失败"
                    };
                    attempt.status = reason.into();
                    errors.push(format!("{} · {}", t.provider, crate::i18n::status(reason)));
                    if reason == "超时"
                        || msg.contains("Permission denied")
                        || e.downcast_ref::<std::io::Error>()
                            .is_some_and(|e| e.kind() != std::io::ErrorKind::NotFound)
                    {
                        return Err(
                            e.context(tr("已暂停，避免重复执行", "Paused to prevent duplicate runs"))
                        );
                    }
                    if self.route.candidates.len() == 1 {
                        return Err(e.context(tr_format!("{0} 任务失败", "{0} task failed", t.provider)));
                    }
                }
            }
        }
        bail!(tr_format!(
            "{0}。详情见设置中的执行记录",
            "{0}. See Run history for details.",
            errors.join(tr("，", ", "))
        ))
    }
}
pub fn uses_image(lib: &Library, k: usize, source: Option<&str>) -> Result<bool> {
    Ok((k == 4 && !crate::references::list(lib)?.is_empty())
        || source.is_some_and(|f| !f.to_lowercase().ends_with(".op")))
}
pub fn generate(
    lib: &Library,
    s: &Settings,
    k: usize,
    prompt: &str,
    source: Option<&str>,
) -> Result<Value> {
    let photo = uses_image(lib, k, source)?;
    if let Some(file) = source {
        lib.path(file)?;
        ensure!(
            matches!(k, 1 | 2) && !crate::imported::external(file) && (k == 2 || photo),
            tr("该任务不支持此类型的参考文件", "Unsupported reference type for this task")
        )
    }
    let route = routing::resolve(s, k, photo);
    Job {
        trace: stamp(),
        kind: k,
        name: routing::label(k).into(),
        ids: vec![],
        route,
        prompt: prompt.into(),
    }
    .run(lib, source, &design::brief(lib)?, design::dimension(lib), None)
}

pub fn revise(lib: &Library, settings: &Settings, revision: &str, instruction: &str) -> Result<Value> {
    let (_, draft) = crate::trial::current(lib, Some(revision))?;
    let job = Job {
        trace: stamp(),
        kind: 4,
        name: tr("试改", "Try changes").into(),
        ids: vec![],
        route: routing::resolve(settings, 4, false),
        prompt: instruction.into(),
    };
    job.run(lib, None, &design::brief(lib)?, design::dimension(lib), Some(&draft))
}

// Independent assets may run in parallel. All battle requirements are folded into
// one draft after the assets are visible in the project's library.
pub fn jobs(s: &Settings, plan: &design::Plan, flat: bool, ids: &[usize]) -> Result<Vec<Job>> {
    ensure!(
        ids.iter().all(|i| *i < plan.tasks.len()),
        tr("任务编号超出当前清单", "Task index out of range")
    );
    let mut assets = vec![];
    let mut battle: Option<Job> = None;
    let mut load = HashMap::<String, usize>::new();
    for (i, t) in plan.tasks.iter().enumerate() {
        if !ids.is_empty() && !ids.contains(&i) {
            continue;
        }
        let k = if flat && t.kind == "model" { 1 } else { routing::kind(&t.kind)? };
        if k == 3
            && let Some(b) = &mut battle
        {
            b.ids.push(i);
            b.name = tr_format!("合并 {0} 项战斗要求", "Combined combat tasks: {0}", b.ids.len());
            b.prompt.push_str(&tr_format!("\n{0}：{1}", "\n{0}: {1}", t.name, t.brief));
            continue;
        }
        let mut route = routing::resolve(s, k, false);
        if k != 3 && route.preferred == 0 && s.workers > 1 {
            route.candidates.sort_by_key(|c| load.get(&c.provider).copied().unwrap_or_default());
        }
        if let Some(first) = route.candidates.first() {
            *load.entry(first.provider.clone()).or_default() += 1;
        }
        let job = Job {
            trace: stamp(),
            kind: k,
            name: t.name.clone(),
            ids: vec![i],
            route,
            prompt: format!("{}\n{}", t.name, t.brief),
        };
        if k == 3 { battle = Some(job) } else { assets.push(job) }
    }
    assets.extend(battle);
    Ok(assets)
}
pub fn batch(lib: &Library, s: &Settings, plan: &design::Plan, ids: &[usize]) -> Result<Value> {
    batch_jobs(lib, &AtomicUsize::new(s.workers), plan, jobs(s, plan, design::flat(lib), ids)?)
}

// A lowered limit drains active jobs. Increasing it releases idle lanes
// without interrupting in-flight provider calls.
fn parallel(indices: &[usize], limit: &AtomicUsize, perform: impl Fn(usize) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for lane in 0..indices.len().min(crate::routing::MAX_WORKERS) {
            let (next, perform) = (&next, &perform);
            scope.spawn(crate::i18n::inherit(move || {
                while next.load(Ordering::Relaxed) < indices.len() {
                    if lane >= limit.load(Ordering::Relaxed).max(1) {
                        std::thread::sleep(std::time::Duration::from_millis(75));
                        continue;
                    }
                    let Some(&i) = indices.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
                    perform(i);
                }
            }));
        }
    });
}

fn reserve(lib: &Library, jobs: &[Job]) -> Result<Vec<fs::File>> {
    let folder = lib.0.join(".forge");
    let mut reservations = Vec::new();
    for job in jobs {
        for &id in &job.ids {
            let file = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .open(folder.join(format!("task-{id}.lock")))?;
            file.try_lock().with_context(|| {
                tr_format!(
                    "「{0}」正在另一个队列制作，请等待完成",
                    "Another queue is working on {0}. Please wait.",
                    job.name
                )
            })?;
            reservations.push(file);
        }
    }
    Ok(reservations)
}

pub fn batch_jobs(
    lib: &Library,
    limit: &AtomicUsize,
    plan: &design::Plan,
    jobs: Vec<Job>,
) -> Result<Value> {
    let project = design::brief(lib)?;
    let dimension = design::dimension(lib);
    ensure!(
        design::read_plan(lib, &project).as_ref() == Some(plan),
        crate::i18n::tr("制作清单已改变，请重新预览", "Task list changed. Preview again.")
    );
    // The CLI, MCP and the desktop queue can be open on one project. Reserve
    // selected tasks before starting any provider, including tasks still waiting.
    let _reservations = reserve(lib, &jobs)?;
    let original = crate::project::revisions(lib);
    let results = Mutex::new(vec![Value::Null; jobs.len()]);
    let perform = |i: usize| {
        let j = &jobs[i];
        let execute = || -> Result<Value> {
            if j.kind == 3 {
                ensure!(
                    original == crate::project::revisions(lib),
                    crate::i18n::tr(
                        "队列运行期间战斗草稿已更改，未覆盖",
                        "The battle draft changed and was preserved."
                    )
                );
            }
            ensure!(
                design::read_plan(lib, &project).as_ref() == Some(plan),
                crate::i18n::tr("制作清单已更新", "Task list updated")
            );
            let value = j.run(lib, None, &project, dimension, None)?;
            if let Some(file) = value["file"].as_str() {
                crate::project::attach(lib, plan, j.ids[0], file)?;
            }
            Ok(value)
        };
        let mut result = match execute() {
            Ok(v) => {
                json!({"ok":v["manual"]!=true,"manual":v["manual"]==true,"provider":v["provider"],"model":v["model"],"file":v["file"],"dispatch":v["dispatch"]})
            }
            Err(err) => json!({"ok":false,"error":err.to_string()}),
        };
        result["ids"] = json!(j.ids);
        result["name"] = json!(j.name);
        results.lock().unwrap()[i] = result;
    };
    // Each independent asset runs in its own output directory. Workers take a new
    // job as soon as they finish, including when all requests share one provider.
    let assets = (0..jobs.len()).filter(|&i| jobs[i].kind != 3).collect::<Vec<_>>();
    parallel(&assets, limit, perform);
    // Only after every worker has committed its assets can the script reference them.
    for (i, job) in jobs.iter().enumerate() {
        if job.kind == 3 {
            perform(i)
        }
    }
    let rows = results.into_inner().unwrap();
    let completed = rows.iter().filter(|r| r["ok"] == true).count();
    Ok(json!({"batch":rows,"completed":completed,"total":rows.len()}))
}
pub fn api(lib: &Library, mut s: Settings, args: &Value) -> Result<Value> {
    let op = args["op"].as_str().unwrap_or("preview");
    if op == "history" {
        return Ok(json!({"history":history(lib)}));
    }
    if op == "configure" {
        s.configure(args)?;
        return Ok(json!({"settings":s}));
    }
    if op == "batch" || op == "queue" {
        let plan =
            design::Design::load(lib)?.plan.context(tr("请先拆分制作清单", "Create a task list first"))?;
        let ids = if let Some(items) = args.get("indices") {
            let ids: Vec<usize> = serde_json::from_value(items.clone())?;
            ensure!(!ids.is_empty(), tr("请至少选择一项", "Choose at least one task"));
            ids
        } else {
            vec![]
        };
        if op == "batch" {
            return batch(lib, &s, &plan, &ids);
        }
        return Ok(json!({"jobs":jobs(&s,&plan,design::flat(lib),&ids)?,"workers":s.workers}));
    }
    ensure!(op == "preview", crate::i18n::tr("未知调度操作", "Unknown scheduling action"));
    let mut routes = json!({});
    for k in routing::ORDER {
        routes[NAMES[k]] =
            json!(routing::resolve(&s, k, args["reference_image"] == true && matches!(k, 1 | 2 | 4)));
    }
    Ok(json!({"routes":routes,"settings":s,"devices":routing::devices()}))
}

#[cfg(test)]
mod parallel_tests {
    use super::*;
    #[test]
    fn changing_lanes_fills_free_slots_before_the_slowest_job_finishes() {
        let limit = AtomicUsize::new(1);
        let (tx, rx) = std::sync::mpsc::channel();
        let gate = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                parallel(&[0, 1, 2, 3], &limit, |n| {
                    tx.send(n).unwrap();
                    if n == 0 {
                        gate.wait();
                    }
                })
            });
            assert_eq!(rx.recv().unwrap(), 0);
            limit.store(2, Ordering::Relaxed);
            let mut seen = vec![];
            for _ in 0..3 {
                if let Ok(i) = rx.recv_timeout(std::time::Duration::from_secs(3)) {
                    seen.push(i)
                } else {
                    break;
                }
            }
            gate.wait();
            assert_eq!(seen, vec![1, 2, 3]);
        });
    }
}
