//! Desktop controller for an isolated rehearsal. The regular editor and the
//! exporter continue to see the saved project until a successful acceptance.
use crate::{
    i18n::tr,
    play::Game,
    program::Machine,
    studio::Nova,
    trial::{self, Draft, Snapshot},
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use winit::keyboard::{Key, ModifiersState, NamedKey};

pub struct Panel {
    pub base: Option<Snapshot>,
    pub draft: Draft,
    pub original: bool,
    pub preview: Option<Machine>,
    pub section: usize,
    pub role: usize,
    pub page: usize,
    pub prompt: jian_kit::InputState,
    pub confirming: bool,
    pub exporting: bool,
}
impl Panel {
    pub fn visible_game(
        &self,
    ) -> Option<(&crate::program::Program, &std::collections::BTreeMap<String, String>)> {
        if self.original {
            let s = self.base.as_ref()?;
            Some((s.program().ok()?, &s.art))
        } else {
            Some((&self.draft.program, &self.draft.art))
        }
    }
    pub fn modified(&self) -> bool {
        self.base.as_ref().is_some_and(|base| self.draft.differs(base))
    }
    pub fn task(&self) -> Option<&crate::design::Task> {
        self.base.as_ref()?.plan.tasks.get(self.role)
    }
    pub fn insert(&mut self, s: &str) {
        let value = s.replace("\r\n", "\n").replace('\r', "\n").replace('\0', "");
        let len = self.prompt.value().chars().count() - self.prompt.selected_text().chars().count();
        self.prompt.insert_str(&value.chars().take(1200usize.saturating_sub(len)).collect::<String>())
    }
    pub fn roles(&self) -> Vec<usize> {
        self.base
            .as_ref()
            .map(|s| {
                s.plan
                    .tasks
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| !crate::project::role(t).is_empty())
                    .map(|(i, _)| i)
                    .collect()
            })
            .unwrap_or_default()
    }
}
impl Nova {
    pub fn open_trial(&mut self) -> Result<()> {
        self.trial_idle()?;
        self.scan()?;
        let (base, draft) = match trial::open(&self.lib) {
            Ok((s, d)) => (Some(s), d),
            Err(e) if trial::pending(&self.lib) => {
                // A stale or missing asset must not force the user to lose
                // the draft or silently overwrite the changed original.
                let d = trial::read_existing(&self.lib)?;
                self.report(Err(e));
                (None, d)
            }
            Err(e) => return Err(e),
        };
        self.show_trial(base, draft)
    }
    // A capture is read-only. It must not create a pending draft for the user.
    pub fn show_saved_trial(&mut self) -> Result<()> {
        let (base, draft) = trial::current(&self.lib, None)?;
        draft.validate(&self.lib, &base)?;
        self.show_trial(Some(base), draft)
    }
    fn show_trial(&mut self, base: Option<Snapshot>, draft: Draft) -> Result<()> {
        let tab = if draft.program.parameters.is_empty() { 2 } else { 0 };
        let mut panel = Panel {
            base,
            draft,
            original: false,
            preview: None,
            section: tab,
            role: 0,
            page: 0,
            prompt: jian_kit::InputState::new(""),
            confirming: false,
            exporting: false,
        };
        panel.role = panel.roles().first().copied().unwrap_or(0);
        self.trial = Some(panel);
        self.composing.clear();
        self.typing = false;
        self.menu = None;
        self.select_all = false;
        self.drag = None;
        if self.trial.as_ref().is_some_and(|p| p.base.is_some()) {
            self.trial_compare(false)?;
        }
        Ok(())
    }
    pub fn trial_idle(&self) -> Result<()> {
        ensure!(
            self.busy.is_none() && self.session.is_none(),
            tr("请等待当前任务结束", "Wait for the current task to finish")
        );
        Ok(())
    }
    pub fn trial_compare(&mut self, original: bool) -> Result<()> {
        self.trial_idle()?;
        let panel = self.trial.as_mut().context(trial::stale())?;
        panel.confirming = false;
        let base = panel.base.as_ref().context(trial::changed())?;
        let (spec, art) =
            if original { (base.program()?, &base.art) } else { (&panel.draft.program, &panel.draft.art) };
        let preview = Machine::new(spec, art)?;
        let files = art.values().cloned().collect::<Vec<_>>();
        for file in files {
            self.ensure_loaded(&file)?;
        }
        let p = self.trial.as_mut().unwrap();
        p.original = original;
        p.preview = Some(preview);
        self.status.clear();
        self.alert = false;
        Ok(())
    }
    pub fn trial_edit(&mut self, values: Option<&Value>, bindings: Option<&Value>) -> Result<()> {
        self.trial_idle()?;
        let panel = self.trial.as_ref().context(trial::stale())?;
        let draft =
            trial::edit(&self.lib, &panel.draft.revision(), None, values, bindings, Some(&self.cache))?;
        self.trial.as_mut().unwrap().draft = draft;
        self.trial_compare(false)
    }
    pub fn trial_asset(&mut self, file: Option<&str>) -> Result<()> {
        let t = self.trial.as_ref().and_then(|p| p.task()).context(trial::stale())?;
        self.trial_edit(None, Some(&json!({(crate::project::role(t)):file})))
    }
    pub fn trial_import(&mut self, path: &std::path::Path) -> Result<()> {
        self.trial_idle()?;
        let t =
            self.trial.as_ref().filter(|p| !p.original).and_then(|p| p.task()).context(trial::stale())?;
        let model = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e.to_lowercase().as_str(), "op" | "glb" | "gltf"));
        ensure!(
            model == (t.kind == "model" && !self.design.flat),
            tr("素材类型与任务不符或项目已更改", "Asset type mismatch or the project changed")
        );
        // Library::import validates bytes and allocates a distinct filename.
        // The asset belongs to the library even when its draft binding is dropped.
        let file = self.lib.import(path, None)?;
        self.scan()?;
        self.trial_asset(Some(&file))?;
        self.note(tr("已导入项目", "Imported into project"));
        Ok(())
    }
    pub fn trial_play(&mut self) -> Result<()> {
        self.trial_idle()?;
        ensure!(self.composing.is_empty(), tr("请先确认正在输入的文字", "Finish typing first"));
        let p = self.trial.as_ref().context(trial::stale())?;
        let (snap, d) = trial::current(&self.lib, Some(&p.draft.revision()))?;
        let (game, art, label) = if p.original {
            (snap.plan.game.unwrap(), snap.art, tr("原版", "Original"))
        } else {
            (Game::Script { program: d.program }, d.art, tr("草稿", "Draft"))
        };
        self.scan()?;
        self.start_session(format!("{label} · {}", snap.plan.title), game, art)?;
        self.typing = false;
        self.menu = None;
        self.status.clear();
        Ok(())
    }
    pub fn trial_back(&mut self) -> Result<()> {
        if self.busy.is_none()
            && let Some(p) = &self.trial
            && p.base.is_some()
            && !p.modified()
        {
            // Closing a clean panel need not leave a pending draft behind.
            // Concurrent saves must survive even if this view was still clean.
            if let Ok((_, d)) = trial::current(&self.lib, Some(&p.draft.revision())) {
                trial::finish(&self.lib, &d.revision(), false)?;
            }
        }
        self.trial = None;
        self.typing = false;
        self.select_all = false;
        self.composing.clear();
        self.status.clear();
        self.draft_pending = trial::pending(&self.lib);
        if self.draft_pending {
            self.note(tr(
                "草稿已保留。当前试玩和打包使用原版。",
                "Draft kept. Play and build now use the original.",
            ))
        }
        Ok(())
    }
    pub fn trial_finish(&mut self, apply: bool) -> Result<()> {
        self.trial_idle()?;
        let p = self.trial.as_mut().context(trial::stale())?;
        if !apply && !p.confirming && (p.modified() || p.base.is_none()) {
            p.confirming = true;
            return Ok(());
        }
        trial::finish(&self.lib, &p.draft.revision(), apply)?;
        self.trial = None;
        self.draft_pending = false;
        self.typing = false;
        self.composing.clear();
        self.select_all = false;
        self.menu = None;
        self.design = crate::design::Design::load(&self.lib)?;
        self.design_ready = self.design.plan.is_some();
        self.scan()?;
        self.refresh_preview()?;
        self.note(if apply {
            tr("修改已采纳，按 F5 试玩", "Changes applied. Press F5 to play.")
        } else {
            tr("已放弃草稿，保留原版", "Draft discarded. Original kept.")
        });
        Ok(())
    }
    pub fn trial_export(&mut self) -> Result<()> {
        self.trial_idle()?;
        let p = self.trial.as_mut().context(trial::stale())?;
        let revision = p.draft.revision();
        p.confirming = false;
        p.exporting = true;
        let lib = self.lib.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.busy = Some((rx, std::time::Instant::now()));
        self.typing = false;
        self.status.clear();
        std::thread::spawn(crate::i18n::inherit(move || {
            let _ = tx.send(trial::export_web(&lib, &revision));
        }));
        Ok(())
    }
    pub fn trial_revise(&mut self) -> Result<()> {
        self.trial_idle()?;
        let p = self.trial.as_ref().context(trial::stale())?;
        let prompt = p.prompt.value().trim().to_owned();
        ensure!(!prompt.is_empty(), tr("请填写任务要求", "Enter task instructions"));
        ensure!(self.composing.is_empty(), tr("请先确认正在输入的文字", "Finish typing first"));
        let rev = p.draft.revision();
        if self.needs_setup(crate::setup::Guide::single(4, false))? {
            return Ok(());
        }
        let settings = self.settings.clone();
        let lib = self.lib.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.busy = Some((rx, std::time::Instant::now()));
        self.typing = false;
        self.status.clear();
        std::thread::spawn(crate::i18n::inherit(move || {
            let _ = tx.send(crate::dispatch::revise(&lib, &settings, &rev, &prompt));
        }));
        Ok(())
    }
    pub fn trial_result(&mut self, value: &Value) -> Result<()> {
        self.draft_pending = trial::pending(&self.lib);
        if let Some(p) = self.trial.as_mut() {
            let revision = value["revision"].as_str().context(trial::stale())?;
            let (_, draft) = trial::current(&self.lib, Some(revision))?;
            p.draft = draft;
            p.prompt.set_value("");
            self.trial_compare(false)?;
        }
        self.note(tr("草稿已更新，原版未改动", "Draft updated. Original unchanged."));
        Ok(())
    }
    pub fn trial_key(&mut self, key: &Key, text: Option<&str>, mods: ModifiersState) -> Result<()> {
        if self.session.is_some() || self.trial.is_none() {
            return Ok(());
        }
        let cmd = mods.super_key() || mods.control_key();
        if *key == Key::Named(NamedKey::Escape) {
            let p = self.trial.as_mut().unwrap();
            if p.confirming {
                p.confirming = false;
                return Ok(());
            }
            return self.trial_back();
        }
        if *key == Key::Named(NamedKey::F5) {
            return self.trial_play();
        }
        if self.busy.is_some() {
            return Ok(());
        }
        let p = self.trial.as_mut().unwrap();
        if p.original || p.base.is_none() {
            return Ok(());
        }
        if *key == Key::Named(NamedKey::Tab) {
            p.section = (p.section + if mods.shift_key() { 2 } else { 1 }) % 3;
            self.typing = p.section == 2;
            p.confirming = false;
            self.composing.clear();
            return Ok(());
        }
        if p.section != 2 || !self.typing {
            return Ok(());
        }
        match key {
            Key::Named(NamedKey::Enter) if cmd => return self.trial_revise(),
            Key::Named(NamedKey::Enter) if self.composing.is_empty() => p.insert("\n"),
            Key::Named(NamedKey::Backspace) => p.prompt.backspace(),
            Key::Named(NamedKey::Delete) => p.prompt.delete_forward(),
            Key::Named(NamedKey::ArrowLeft) => p.prompt.move_left(mods.shift_key()),
            Key::Named(NamedKey::ArrowRight) => p.prompt.move_right(mods.shift_key()),
            Key::Named(NamedKey::Home) => p.prompt.set_selection_utf16(0, 0),
            Key::Named(NamedKey::End) => {
                let n = p.prompt.value().encode_utf16().count() as u32;
                p.prompt.set_selection_utf16(n, n)
            }
            Key::Character(s) if cmd => match s.to_ascii_lowercase().as_str() {
                "a" => p.prompt.select_all(),
                "c" | "x" => {
                    crate::tools::copy(p.prompt.selected_text())?;
                    if s.eq_ignore_ascii_case("x") {
                        p.prompt.insert_str("")
                    }
                }
                "v" => p.insert(&crate::platform::paste()?),
                _ => {}
            },
            Key::Character(_) | Key::Named(NamedKey::Space) if !cmd && self.composing.is_empty() => {
                if let Some(s) = text {
                    p.insert(s)
                }
            }
            _ => {}
        }
        Ok(())
    }
}
