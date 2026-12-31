//! One private, resumable edit for a script game. Only explicit acceptance
//! replaces plan.json. Every client writes through the same revision check.
use crate::{
    art::Media,
    design::{self, Plan},
    i18n::tr,
    library::{Library, atomic, stamp},
    play::Game,
    program::{Machine, Program},
    project,
    studio::Nova,
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::PathBuf,
};

type Bindings = BTreeMap<String, String>;
const LIMIT: usize = 512 * 1024;
const FILE: &str = "game-draft.json";

pub fn changed() -> &'static str {
    tr("原版或素材已更改，不能覆盖。草稿仍保留。", "The original or an asset changed. Your draft was kept.")
}
pub fn stale() -> &'static str {
    tr("草稿已更新，请重新打开。", "The draft changed. Reopen it.")
}
fn invalid() -> &'static str {
    tr("试改内容无效，已保留上一版。", "Invalid revision. The previous version was kept.")
}
fn no_game() -> &'static str {
    tr("请先打开可玩的脚本游戏", "Open a playable script game first")
}
fn missing() -> &'static str {
    tr("没有待采纳的草稿", "No draft to review")
}
fn path(lib: &Library) -> Result<PathBuf> {
    let dir = lib.0.join(".forge");
    let file = dir.join(FILE);
    ensure!(!dir.is_symlink() && dir.is_dir() && !file.is_symlink(), tr("无效工作区", "Invalid workspace"));
    Ok(file)
}
pub fn pending(lib: &Library) -> bool {
    path(lib).is_ok_and(|p| p.is_file())
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    base: String,
    serial: String,
    pub program: Program,
    pub art: Bindings,
    hashes: Bindings,
    pub summary: String,
}
pub struct Snapshot {
    pub plan: Plan,
    pub art: Bindings,
    pub doc: Value,
    pub revision: String,
    pub raw: Vec<u8>,
}
impl Snapshot {
    pub(crate) fn read(lib: &Library) -> Result<Self> {
        let p = lib.path("plan.json").context(no_game())?;
        ensure!(p.metadata()?.len() < LIMIT as u64, invalid());
        let raw = fs::read(p)?;
        let doc: Value = serde_json::from_slice(&raw)?;
        ensure!(design::matches_project(lib, &doc, &design::brief(lib)?), changed());
        let plan: Plan = serde_json::from_value(doc["plan"].clone())?;
        plan.validate()?;
        let art = if doc["art"].is_null() {
            Bindings::new()
        } else {
            serde_json::from_value(doc["art"].clone())?
        };
        let mut digest = Sha256::new();
        digest.update(design::preference(lib));
        digest.update(&raw);
        let v = Self { plan, art, doc, revision: format!("{:x}", digest.finalize()), raw };
        v.program()?;
        Ok(v)
    }
    pub(crate) fn fingerprint(&self, lib: &Library) -> Result<String> {
        let files = hash_files(lib, &self.art)?;
        let bytes = serde_json::to_vec(&(&self.revision, files))?;
        Ok(format!("{:x}", Sha256::digest(bytes)))
    }
    pub fn program(&self) -> Result<&Program> {
        let Some(Game::Script { program }) = &self.plan.game else { bail!(no_game()) };
        Ok(program)
    }
}

fn asset_digest(lib: &Library, file: &str) -> Result<String> {
    let mut hash = Sha256::new();
    std::io::copy(&mut fs::File::open(lib.path(file)?)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}
fn hash_files(lib: &Library, art: &Bindings) -> Result<Bindings> {
    art.values()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|file| Ok((file.clone(), asset_digest(lib, file)?)))
        .collect()
}
pub fn read_existing(lib: &Library) -> Result<Draft> {
    let _lock = lib.lock()?;
    load(lib)
}
fn load(lib: &Library) -> Result<Draft> {
    let p = path(lib)?;
    ensure!(p.is_file(), missing());
    ensure!(p.metadata()?.len() < LIMIT as u64, invalid());
    Ok(serde_json::from_slice(&fs::read(p)?)?)
}
fn write(lib: &Library, d: &mut Draft) -> Result<()> {
    d.serial = stamp();
    let bytes = serde_json::to_vec_pretty(&d)?;
    ensure!(bytes.len() < LIMIT, invalid());
    atomic(&path(lib)?, &bytes)
}
impl Draft {
    pub fn revision(&self) -> String {
        format!("{:x}", Sha256::digest(serde_json::to_vec(self).expect("draft is serializable")))
    }
    fn verify(&self, lib: &Library) -> Result<Snapshot> {
        let snap = Snapshot::read(lib).context(changed())?;
        ensure!(snap.revision == self.base, changed());
        let files: BTreeSet<_> = snap.art.values().chain(self.art.values()).collect();
        ensure!(
            files.len() == self.hashes.len() && files.iter().all(|&p| self.hashes.contains_key(p)),
            changed()
        );
        for (file, digest) in &self.hashes {
            ensure!(asset_digest(lib, file).context(changed())? == *digest, changed());
        }
        let old = snap.program()?;
        ensure!(
            old.portrait == self.program.portrait && old.parameters.len() == self.program.parameters.len(),
            invalid()
        );
        for (a, b) in old.parameters.iter().zip(&self.program.parameters) {
            let mut expected = a.clone();
            expected.value = b.value;
            ensure!(&expected == b, invalid());
        }
        Ok(snap)
    }
    pub(crate) fn validate(&self, lib: &Library, base: &Snapshot) -> Result<()> {
        self.validate_cached(lib, base, None)
    }
    fn validate_cached(
        &self,
        lib: &Library,
        base: &Snapshot,
        cache: Option<&HashMap<String, Media>>,
    ) -> Result<()> {
        self.program.probe()?;
        ensure!(self.program.dimension()? == base.doc["dimension"].as_str().unwrap_or("3D"), invalid());
        let original = base.program()?;
        ensure!(
            self.program.portrait == original.portrait && self.summary.chars().count() <= 160,
            invalid()
        );
        let entries = lib.list()?;
        let flat = design::flat(lib);
        let mut assets = BTreeMap::new();
        for (role, file) in &self.art {
            let task = base
                .plan
                .tasks
                .iter()
                .find(|t| project::role(t) == role && !role.is_empty())
                .context(invalid())?;
            let entry = entries.iter().find(|e| e.file == *file).context(invalid())?;
            ensure!(
                entry.image == (task.kind == "image" || flat),
                tr("素材类型与任务不符或项目已更改", "Asset type mismatch or the project changed")
            );
            let media = match cache.and_then(|m| m.get(file)) {
                Some(loaded) => loaded.clone(),
                None => Media::load(lib, entry)?,
            };
            assets.insert(role.clone(), media);
        }
        let mut m = Machine::new(&self.program, &self.art)?;
        ensure!(!m.commands.is_empty(), invalid());
        if m.commands.iter().any(|op| op[0] == "camera") {
            crate::space::build(&m.commands, &assets, m.size.0 / m.size.1, &m.motion.objects)?;
        }
        m.input.key("right", true);
        m.input.click = true;
        m.input.fire = true;
        for _ in 0..4 {
            m.step(1. / 60.)?;
        }
        Ok(())
    }
    pub fn differs(&self, base: &Snapshot) -> bool {
        base.program().ok() != Some(&self.program) || base.art != self.art
    }
    pub fn reply(&self, conflict: bool) -> Value {
        json!({"state":"draft","revision":self.revision(),"art":self.art,"program":self.program,
               "summary":self.summary,"conflict":conflict})
    }
    // Include role IDs and game data. Do not send asset filenames, source
    // references, the contents of the project folder or the original brief.
    pub fn request(&self, directive: &str) -> Result<String> {
        ensure!(
            !directive.trim().is_empty() && directive.chars().count() <= 1200,
            tr("请填写任务要求", "Enter task instructions")
        );
        let payload = json!({"instruction":directive,"program":self.program,
                            "bound_roles":self.art.keys().collect::<Vec<_>>(),
                            "language":crate::i18n::language()});
        Ok(format!("{}\n{}", include_str!("trial_prompt.txt"), payload))
    }
}

pub fn open(lib: &Library) -> Result<(Snapshot, Draft)> {
    let _lock = lib.lock()?;
    if path(lib)?.try_exists()? {
        let draft = load(lib)?;
        let snap = draft.verify(lib)?;
        draft.validate(lib, &snap)?;
        return Ok((snap, draft));
    }
    let base = Snapshot::read(lib)?;
    let mut draft = Draft {
        base: base.revision.clone(),
        serial: String::new(),
        program: base.program()?.clone(),
        art: base.art.clone(),
        hashes: hash_files(lib, &base.art)?,
        summary: String::new(),
    };
    draft.validate(lib, &base)?;
    write(lib, &mut draft)?;
    Ok((base, draft))
}
pub fn current(lib: &Library, expected: Option<&str>) -> Result<(Snapshot, Draft)> {
    let _lock = lib.lock()?;
    current_locked(lib, expected)
}
pub(crate) fn current_locked(lib: &Library, expected: Option<&str>) -> Result<(Snapshot, Draft)> {
    let d = load(lib)?;
    ensure!(expected.is_none_or(|s| d.revision() == s), stale());
    Ok((d.verify(lib)?, d))
}
pub fn state(lib: &Library) -> Result<Value> {
    let _lock = lib.lock()?;
    if !path(lib)?.try_exists()? {
        return Ok(json!({"state":"none"}));
    }
    let d = load(lib)?;
    Ok(d.reply(d.verify(lib).is_err()))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Substitution {
    before: String,
    after: String,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    #[serde(default)]
    edits: Vec<Substitution>,
    #[serde(default)]
    values: Option<Value>,
    #[serde(default)]
    summary: String,
    goal: Option<String>,
    controls: Option<String>,
    systems: Option<Vec<String>>,
}

impl Change {
    fn apply(self, d: &mut Draft) -> Result<()> {
        let old = &d.program;
        ensure!(
            self.edits.len() <= 16
                && self.summary.chars().count() <= 160
                && !self.summary.chars().any(char::is_control),
            invalid()
        );
        let mut targets = Vec::new();
        for sub in self.edits {
            let code = &old.code;
            ensure!(!sub.before.trim().is_empty() && sub.before.len() < code.len(), invalid());
            let start = code.find(&sub.before).context(invalid())?;
            let next = start + sub.before.chars().next().unwrap().len_utf8();
            ensure!(!code[next..].contains(&sub.before), invalid());
            targets.push((start, start + sub.before.len(), sub.after));
        }
        // Resolve anchors on the same input revision so replacements cannot
        // accidentally apply to an earlier replacement in the same response.
        targets.sort_by_key(|t| t.0);
        ensure!(targets.windows(2).all(|p| p[0].1 <= p[1].0), invalid());
        let mut p = old.clone();
        for (a, b, text) in targets.into_iter().rev() {
            p.code.replace_range(a..b, &text)
        }
        if let Some(v) = self.values {
            crate::tuning::amend(&mut p.parameters, &v)?;
        }
        if let Some(v) = self.controls {
            p.controls = v
        }
        if let Some(v) = self.goal {
            p.goal = v
        }
        if let Some(v) = self.systems {
            p.systems = v
        }
        ensure!(p != *old, invalid());
        d.program = p;
        d.summary = self.summary;
        Ok(())
    }
}

// All proposed changes are applied to a private in-memory copy, then checked
// against both the saved game and the current draft under the project lock.
pub fn edit(
    lib: &Library,
    revision: &str,
    change: Option<Change>,
    values: Option<&Value>,
    bindings: Option<&Value>,
    cache: Option<&HashMap<String, Media>>,
) -> Result<Draft> {
    let _lock = lib.lock()?;
    let mut d = load(lib)?;
    ensure!(revision == d.revision(), stale());
    let base = d.verify(lib)?;
    let old = d.clone();
    if let Some(update) = change {
        update.apply(&mut d)?;
    }
    if let Some(values) = values
        && crate::tuning::amend(&mut d.program.parameters, values)?
    {
        // A later manual adjustment may invalidate the planner's description.
        d.summary.clear();
    }
    if let Some(map) = bindings {
        let edits = map.as_object().context(invalid())?;
        ensure!(!edits.is_empty(), invalid());
        for (role, value) in edits {
            ensure!(
                !role.is_empty() && base.plan.tasks.iter().any(|t| project::role(t) == role),
                invalid()
            );
            if value.is_null() {
                if let Some(file) = base.art.get(role) {
                    d.art.insert(role.clone(), file.clone());
                } else {
                    d.art.remove(role);
                }
            } else {
                let file = value.as_str().context(invalid())?;
                lib.path(file)?;
                d.art.insert(role.clone(), file.into());
            }
        }
        // Preserve the original digests, including when a file changes while
        // a new binding is being prepared. Hash only newly referenced files.
        let files = base.art.values().chain(d.art.values()).collect::<BTreeSet<_>>();
        d.hashes.retain(|file, _| files.contains(file));
        for file in files {
            if !d.hashes.contains_key(file) {
                d.hashes.insert(file.clone(), asset_digest(lib, file)?);
            }
        }
    }
    if old == d {
        return Ok(d);
    }
    // Only the in-editor numeric stepper supplies cached, previously validated
    // media. Both digest checks and the bound script probe still run.
    d.validate_cached(lib, &base, cache.filter(|_| bindings.is_none()))?;
    ensure!(old == load(lib)?, stale());
    d.verify(lib)?;
    write(lib, &mut d)?;
    Ok(d)
}
pub fn finish(lib: &Library, revision: &str, accept: bool) -> Result<()> {
    let _lock = lib.lock()?;
    let d = load(lib)?;
    ensure!(d.revision() == revision, stale());
    if accept {
        let base = d.verify(lib)?;
        d.validate(lib, &base)?;
        if d.differs(&base) {
            let mut doc = base.doc.clone();
            doc["plan"]["game"] = serde_json::to_value(Game::Script { program: d.program.clone() })?;
            doc["art"] = json!(d.art);
            let bytes = serde_json::to_vec_pretty(&doc)?;
            ensure!(bytes.len() < LIMIT, tr("制作清单过大", "Task list too large"));
            let backup = lib.0.join(".forge").join(format!("{}-plan.json", stamp()));
            atomic(&backup, &base.raw)?;
            ensure!(d == load(lib)?, stale());
            d.verify(lib)?;
            atomic(&lib.0.join("plan.json"), &bytes)?;
        }
    }
    fs::remove_file(path(lib)?)?;
    Ok(())
}

pub fn export_web(lib: &Library, revision: &str) -> Result<Value> {
    let _lock = lib.lock()?;
    let draft = load(lib)?;
    ensure!(draft.revision() == revision, stale());
    let base = draft.verify(lib)?;
    draft.validate(lib, &base)?;
    crate::mini::draft_web(lib, base.plan, &draft)
}

pub fn api(lib: &Library, settings: &crate::routing::Settings, a: &Value) -> Result<Value> {
    let action = a["action"].as_str().unwrap_or("status");
    if action == "status" {
        return state(lib);
    }
    if action == "start" {
        return Ok(open(lib)?.1.reply(false));
    }
    let revision = a["revision"].as_str().context(stale())?;
    match action {
        "edit" => {
            let patch = a.get("patch").cloned().map(serde_json::from_value).transpose()?;
            ensure!(patch.is_some() || a.get("values").is_some() || a.get("bindings").is_some(), invalid());
            Ok(edit(lib, revision, patch, a.get("values"), a.get("bindings"), None)?.reply(false))
        }
        "revise" => {
            crate::dispatch::revise(lib, settings, revision, a["prompt"].as_str().context(invalid())?)
        }
        "export" => export_web(lib, revision),
        "accept" | "discard" => {
            finish(lib, revision, action == "accept")?;
            Ok(json!({"state":if action=="accept"{"accepted"}else{"discarded"}}))
        }
        _ => bail!(tr("未知游戏设计操作", "Unknown design action")),
    }
}

impl Nova {
    pub fn preview_saved_draft(&mut self) -> Result<()> {
        let (base, d) = current(&self.lib, None)?;
        d.validate(&self.lib, &base)?;
        self.start_session(
            format!("{} · {}", tr("草稿", "Draft"), base.plan.title),
            Game::Script { program: d.program },
            d.art,
        )
    }
}
