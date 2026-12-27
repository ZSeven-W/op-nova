//! Desktop onboarding. It inspects the same routes as generation, but never
//! launches a generation job or sends project content. CLI/MCP remain noninteractive.
use crate::{
    dispatch,
    i18n::tr,
    library::atomic,
    routing::{self, FLOW, Settings},
    studio::Nova,
    tools,
};
use anyhow::{Result, ensure};

pub const TAB: usize = 4;
const COMPLETE: &str = "ai-setup-v1.done";

pub struct Guide {
    pub review: bool,
    pub tasks: [bool; 5],
    pub image: Option<usize>,
    queue_page: Option<usize>,
    pub devices: Vec<routing::Device>,
}
impl Guide {
    pub fn single(kind: usize, photo: bool) -> Self {
        Self {
            review: false,
            tasks: std::array::from_fn(|i| i == kind),
            image: photo.then_some(kind),
            queue_page: None,
            devices: vec![],
        }
    }
    pub fn batch(jobs: &[dispatch::Job], page: usize) -> Self {
        Self {
            review: false,
            tasks: std::array::from_fn(|i| jobs.iter().any(|j| j.kind == i)),
            image: None,
            queue_page: Some(page),
            devices: vec![],
        }
    }
    pub fn supports(&self, route: &routing::Route) -> bool {
        route.candidates.first().is_some_and(|t| self.queue_page.is_none() || t.provider != FLOW)
    }
    pub fn ready(&self, routes: &[routing::Route; 5]) -> bool {
        self.tasks.iter().enumerate().any(|(k, required)| *required && self.supports(&routes[k]))
    }
    pub fn refresh(&mut self, routes: &[routing::Route; 5], cfg: &Settings) {
        let mut seen = std::collections::BTreeSet::new();
        self.devices.clear();
        for &k in &routing::ORDER {
            if !self.tasks[k] {
                continue;
            }
            for name in tools::providers(routing::slot(k)) {
                if (name == FLOW
                    && (self.queue_page.is_some()
                        || !routes[k].candidates.iter().any(|t| t.provider == FLOW)))
                    || !seen.insert(name.clone())
                {
                    continue;
                }
                let d = routing::inspect(&name, k);
                if d.status != "未安装"
                    || (matches!(name.as_str(), "Codex" | "OpenCode" | "Claude Code")
                        && (self.image.is_none() || routing::accepts_images(&name)))
                {
                    self.devices.push(d);
                }
            }
        }
        self.devices.sort_by_key(|d| {
            let primary = routes
                .iter()
                .enumerate()
                .any(|(k, r)| self.tasks[k] && r.candidates.first().is_some_and(|t| t.provider == d.name));
            if primary {
                0
            } else if cfg.disabled.contains(&d.name)
                || self.image.is_some() && !routing::accepts_images(&d.name)
            {
                4
            } else if d.usable {
                1
            } else if d.status == "未登录" {
                2
            } else {
                3
            }
        });
    }
    pub fn has_eligible_tool(&self, cfg: &Settings) -> bool {
        self.devices.iter().any(|d| {
            d.usable
                && !cfg.disabled.contains(&d.name)
                && (self.image.is_none() || routing::accepts_images(&d.name))
        })
    }
    fn completed() -> bool {
        std::fs::read(tools::support().join(COMPLETE)).is_ok_and(|v| v == b"1")
    }
}

impl Nova {
    pub fn open_setup(&mut self, guide: Guide) {
        self.panel.guide = Some(guide);
        self.menu = None;
        self.typing = false;
        self.drag = None;
        self.panel.open = true;
        self.panel.tab = TAB;
        self.panel.edit = None;
        self.panel.page = 0;
        self.status.clear();
        self.refresh_dispatch();
        // The editor already checks Codex and Claude Code at startup. Probe
        // Antigravity lazily when an installed, enabled tool is relevant.
        let name = crate::discovery::AGY;
        if !self.settings.disabled.contains(name)
            && self
                .panel
                .guide
                .as_ref()
                .is_some_and(|g| g.image.is_none() && g.devices.iter().any(|d| d.name == name))
        {
            self.discovery.start(name);
        }
    }
    pub fn setup_home(&mut self) {
        if self.panel.open && self.panel.tab == 3 && !self.panel.assignments.is_empty() {
            self.open_setup(Guide::batch(&self.panel.assignments, self.panel.page));
            return;
        }
        let kind = if self.mode == 0 { 4 } else { self.mode };
        let visual = if kind == 4 {
            !self.design.refs.is_empty()
        } else {
            matches!(kind, 1 | 2)
                && self.reference
                && !self.current.is_empty()
                && !self.current.to_lowercase().ends_with(".op")
        };
        self.open_setup(Guide::single(kind, visual));
    }
    /// The first AI request only opens the guide. If a tool disappears or a
    /// new visual reference needs a different route, offer the guide again.
    pub fn needs_setup(&mut self, guide: Guide) -> Result<bool> {
        self.settings = Settings::load()?;
        if Guide::completed()
            && guide.tasks.iter().enumerate().any(|(k, required)| {
                *required && guide.supports(&routing::resolve(&self.settings, k, guide.image == Some(k)))
            })
        {
            return Ok(false);
        }
        self.open_setup(guide);
        Ok(true)
    }

    pub fn setup_review(&mut self, review: bool) -> Result<()> {
        self.settings = Settings::load()?;
        if let Some(g) = self.panel.guide.as_mut() {
            g.review = review;
            self.panel.page = 0;
            self.panel.edit = None;
            self.refresh_dispatch();
        }
        Ok(())
    }
    pub fn setup_checking(&self) -> bool {
        self.panel.guide.as_ref().is_some_and(|guide| {
            guide.tasks.iter().enumerate().any(|(k, needed)| {
                *needed
                    && self.panel.routes[k]
                        .candidates
                        .first()
                        .is_some_and(|t| self.discovery.pending(&t.provider))
            })
        })
    }
    pub fn finish_setup(&mut self) -> Result<()> {
        self.settings = Settings::load()?;
        self.refresh_dispatch();
        ensure!(!self.setup_checking(), tr("正在检测…", "Scanning…"));
        ensure!(
            self.panel.guide.as_ref().is_some_and(|g| g.review && g.ready(&self.panel.routes)),
            tr("暂无可用工具", "No tools available")
        );
        atomic(&tools::support().join(COMPLETE), b"1")?;
        self.close_dispatch();
        self.note(tr(
            "已完成配置。点击生成时才会发送内容。",
            "Setup complete. Content is sent only when you generate.",
        ));
        Ok(())
    }
    pub fn close_dispatch(&mut self) {
        self.panel.edit = None;
        self.menu = None;
        if let Some(page) = self.panel.guide.take().and_then(|g| g.queue_page) {
            self.panel.tab = 3;
            self.panel.page = page;
            self.preview_queue();
        } else {
            self.panel.open = false;
        }
    }
}

// These are allowlisted documentation and sign-in entry points. Never turn
// user-defined tool names, paths or a model response into shell commands.
pub fn docs(name: &str) -> Option<&'static str> {
    match name {
        "Codex" => Some("https://developers.openai.com/codex/cli/"),
        "Claude Code" => Some("https://code.claude.com/docs/en/quickstart"),
        "OpenCode" => Some("https://opencode.ai/docs/"),
        "DSH" => {
            Some("https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/user/guide/index.md")
        }
        _ => None,
    }
}
pub fn sign_in(name: &str) -> Option<&'static str> {
    match name {
        "Codex" => Some("codex login"),
        "Claude Code" => Some("claude auth login"),
        "Grok Build" => Some("grok login"),
        "OpenCode" => Some("opencode auth login"),
        "Antigravity" => Some("agy login"),
        _ => None,
    }
}
