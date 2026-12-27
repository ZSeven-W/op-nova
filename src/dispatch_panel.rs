//! Settings and queue state. A running job always owns an immutable settings snapshot.
use crate::i18n::tr;
use crate::{
    dispatch::{self, Record},
    routing::{self, Rule, Settings, Target},
    studio::Nova,
};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::Instant,
};
#[derive(Default)]
pub struct Panel {
    pub limit: Arc<AtomicUsize>,
    pub guide: Option<crate::setup::Guide>,
    pub art_only: bool,
    pub open: bool,
    pub tab: usize,
    pub edit: Option<usize>,
    pub selected: Target,
    pub page: usize,
    pub history: Vec<Record>,
    pub excluded: BTreeSet<usize>,
    pub results: Vec<Value>,
    pub queue_plan: Option<crate::design::Plan>,
    pub devices: Vec<routing::Device>,
    pub assignments: Vec<dispatch::Job>,
    pub routes: [routing::Route; 5],
}
impl Nova {
    pub fn update_settings(&mut self, change: impl FnOnce(&mut Settings) -> Result<()>) -> Result<()> {
        let mut cfg = Settings::load()?;
        change(&mut cfg)?;
        cfg.save()?;
        self.panel.limit.store(cfg.workers, Ordering::Relaxed);
        self.settings = cfg;
        self.refresh_dispatch();
        Ok(())
    }
    pub fn refresh_dispatch(&mut self) {
        self.panel.history = dispatch::history(&self.lib);
        self.panel.devices = routing::devices();
        let visual = self.panel.guide.as_ref().and_then(|g| g.image);
        self.panel.routes = std::array::from_fn(|k| routing::resolve(&self.settings, k, visual == Some(k)));
        if let Some(g) = &mut self.panel.guide {
            g.refresh(&self.panel.routes, &self.settings);
        }
        if !self.batch_running {
            self.preview_queue();
        }
    }
    pub fn preview_queue(&mut self) {
        let ids = self.queue_ids();
        self.panel.assignments = if ids.is_empty() {
            vec![]
        } else {
            self.panel
                .queue_plan
                .as_ref()
                .and_then(|plan| dispatch::jobs(&self.settings, plan, self.design.flat, &ids).ok())
                .unwrap_or_default()
        };
    }
    pub fn change_workers(&mut self, delta: isize) -> Result<()> {
        self.update_settings(|s| {
            s.workers = s.workers.saturating_add_signed(delta).clamp(1, routing::MAX_WORKERS);
            Ok(())
        })
    }
    pub fn show_art(&mut self) -> Result<()> {
        if self.batch_running {
            self.show_dispatch(3);
            return Ok(());
        }
        self.show_dispatch(3);
        self.panel.art_only = true;
        self.select_missing(true)?;
        self.preview_queue();
        Ok(())
    }
    fn select_missing(&mut self, art_only: bool) -> Result<()> {
        self.bound = crate::project::art(&self.lib)?;
        if let Some(rules) = crate::project::authored(&self.lib)? {
            let mut include = |role: String, file: &str| {
                if !file.is_empty() {
                    self.bound.insert(role, file.into());
                }
            };
            include("hero".into(), if self.design.flat { &rules.sprite } else { &rules.model });
            include("background".into(), &rules.background);
            for (i, w) in rules.waves.iter().enumerate() {
                include(format!("enemy{}", i + 1), if self.design.flat { &w.sprite } else { &w.model });
            }
        }
        self.bound.retain(|_, f| self.entries.iter().any(|e| e.file == *f));
        if let Some(plan) = &self.panel.queue_plan {
            self.panel.excluded = plan
                .tasks
                .iter()
                .enumerate()
                .filter_map(|(i, t)| {
                    let assigned = t.kind != "battle" && self.bound.contains_key(crate::project::role(t));
                    let done = self.panel.results.iter().any(|r| {
                        r["ok"] == true && r["ids"].as_array().is_some_and(|ids| ids.iter().any(|n| n == i))
                    });
                    ((art_only && t.kind == "battle") || assigned || done).then_some(i)
                })
                .collect();
        }
        Ok(())
    }
    pub fn show_dispatch(&mut self, tab: usize) {
        if tab == crate::setup::TAB {
            if self.panel.guide.is_some() {
                self.panel.edit = None;
                self.panel.page = 0;
                return;
            }
            self.setup_home();
            return;
        }
        self.panel.guide = None;
        if !self.batch_running {
            self.panel.art_only = false;
        }
        self.typing = false;
        self.menu = None;
        self.drag = None;
        self.panel.open = true;
        self.panel.tab = tab;
        self.panel.edit = None;
        self.panel.page = 0;
        if !self.batch_running && self.panel.queue_plan != self.design.plan {
            self.panel.excluded.clear();
            self.panel.results.clear();
            self.panel.queue_plan = self.design.plan.clone();
        }
        if tab == 3 && !self.batch_running {
            let result = self.select_missing(false);
            self.report(result);
        }
        self.refresh_dispatch();
    }
    pub fn edit_route(&mut self, k: usize) {
        self.panel.edit = Some(k);
        self.panel.page = 0;
        self.panel.selected =
            self.panel.routes[k].candidates.first().cloned().unwrap_or_else(|| Target::new("Codex", ""));
    }
    pub fn queue_ids(&self) -> Vec<usize> {
        (0..self.panel.queue_plan.as_ref().map_or(0, |p| p.tasks.len()))
            .filter(|id| !self.panel.excluded.contains(id))
            .collect()
    }
    pub fn start_batch(&mut self) -> Result<()> {
        ensure!(self.busy.is_none(), tr("有任务正在运行", "A task is already running"));
        let plan =
            self.panel.queue_plan.clone().context(tr("还没有制作清单", "Create a task list first"))?;
        let ids = self.queue_ids();
        ensure!(!ids.is_empty(), tr("请先选择任务", "Choose a task first"));
        ensure!(
            !self.panel.assignments.is_empty(),
            tr("没有可自动执行的任务", "No tasks can run automatically")
        );
        let guide = crate::setup::Guide::batch(&self.panel.assignments, self.panel.page);
        if self.needs_setup(guide)? {
            return Ok(());
        }
        self.preview_queue();
        let lib = self.lib.clone();
        let limit = self.panel.limit.clone();
        limit.store(self.settings.workers, Ordering::Relaxed);
        let jobs = self.panel.assignments.clone();
        ensure!(!jobs.is_empty(), tr("没有选中任务", "No tasks selected"));
        let (tx, rx) = mpsc::channel();
        self.busy = Some((rx, Instant::now()));
        self.batch_running = true;
        self.panel.results.retain(|r| {
            r["ok"] == true
                && !ids.iter().any(|i| r["ids"].as_array().is_some_and(|ns| ns.iter().any(|n| n == *i)))
        });
        self.status.clear();
        std::thread::spawn(crate::i18n::inherit(move || {
            let _ = tx.send(dispatch::batch_jobs(&lib, &limit, &plan, jobs));
        }));
        Ok(())
    }
    pub fn dispatch_key(&mut self) {
        if self.panel.edit.is_some() {
            self.panel.edit = None;
            self.panel.page = 0;
        } else if self.panel.guide.as_ref().is_some_and(|g| g.review) {
            if let Some(guide) = self.panel.guide.as_mut() {
                guide.review = false;
            }
            self.panel.page = 0;
        } else {
            self.close_dispatch();
        }
    }
    pub fn finish_batch(&mut self, v: &Value) -> Result<()> {
        self.scan()?;
        self.panel.results.extend(v["batch"].as_array().cloned().unwrap_or_default());
        for row in &self.panel.results {
            if row["ok"] == true
                && let Some(ids) = row["ids"].as_array()
            {
                for i in ids.iter().filter_map(|v| v.as_u64()) {
                    self.panel.excluded.insert(i as usize);
                }
            }
        }
        if self.mode == 3 {
            self.lab.load(&self.lib)?;
            self.load_actors()?;
        }
        if self.mode == 0 {
            self.refresh_preview()?;
        }
        self.refresh_dispatch();
        self.note(tr_format!(
            "已完成 {0} / {1} 项 · 已完成的任务自动取消勾选",
            "Completed {0} / {1} · Finished tasks are now unchecked",
            v["completed"],
            v["total"]
        ));
        Ok(())
    }
    pub fn add_target(&mut self, k: usize) -> Result<()> {
        let selected = self.panel.selected.clone();
        self.update_settings(move |s| {
            let mut rule = s.rules[k].clone();
            rule.priority.push(selected);
            s.set(k, rule)
        })
    }
    pub fn reset_rule(&mut self, k: usize) -> Result<()> {
        self.update_settings(|s| s.set(k, Rule::default()))
    }
    pub fn scan_tools(&mut self) {
        for name in routing::devices()
            .iter()
            .filter(|t| t.status != "未安装" && !self.settings.disabled.contains(&t.name))
        {
            self.discovery.start(&name.name)
        }
        self.refresh_dispatch();
        if self.panel.guide.is_some() {
            self.status.clear();
            self.panel.page = 0;
        } else {
            self.note(tr("正在检测本机工具和模型", "Scanning local tools and models"));
        }
    }
}
