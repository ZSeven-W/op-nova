//! Shared 2D/3D level & entity graph (`level.json`) with Undo/Redo, grid snapping,
//! 2D/3D picking, interactive F2 canvas editing, CLI (`op-nova level`), MCP (`game` op=`level`),
//! and cross-platform Web/WeChat export parity (`g.level`).
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

pub const MAX_ENTITIES: usize = 512;
pub const MAX_HISTORY: usize = 64;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LevelEntity {
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// `"rect" | "circle" | "sprite" | "box" | "sphere" | "cylinder" | "cone" | "model"`
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default)]
    pub z: f32,
    #[serde(default)]
    pub rx: f32,
    #[serde(default)]
    pub ry: f32,
    #[serde(default)]
    pub rz: f32,
    #[serde(default = "default_one")]
    pub sx: f32,
    #[serde(default = "default_one")]
    pub sy: f32,
    #[serde(default = "default_one")]
    pub sz: f32,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub role: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tag: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub parent: String,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub props: Value,
}

fn default_kind() -> String {
    "box".into()
}
fn default_one() -> f32 {
    1.0
}
fn default_color() -> String {
    "#7cc4ff".into()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LevelDoc {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub grid_snap: f32,
    #[serde(default)]
    pub entities: Vec<LevelEntity>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub prefabs: BTreeMap<String, Vec<LevelEntity>>,
}

fn default_version() -> u32 {
    1
}

impl Default for LevelDoc {
    fn default() -> Self {
        Self { version: 1, grid_snap: 0., entities: Vec::new(), prefabs: BTreeMap::new() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GizmoMode {
    #[default]
    Move,
    Rotate,
    Scale,
}

impl GizmoMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Move => "move",
            Self::Rotate => "rotate",
            Self::Scale => "scale",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "rotate" | "rot" | "e" => Self::Rotate,
            "scale" | "r" => Self::Scale,
            _ => Self::Move,
        }
    }
}

pub struct LevelStore {
    path: Option<PathBuf>,
    pub level: LevelDoc,
    undo: Vec<LevelDoc>,
    redo: Vec<LevelDoc>,
    next_id: u64,
    pub edit_mode: bool,
    pub selected: Option<String>,
    pub gizmo_mode: GizmoMode,
}

impl Default for LevelStore {
    fn default() -> Self {
        Self::memory()
    }
}

fn num_opt(v: &Value, k: &str) -> Option<f32> {
    v.get(k).and_then(Value::as_f64).map(|x| x as f32).filter(|x| x.is_finite())
}

fn snap_val(val: f32, grid: f32) -> f32 {
    if grid > 1e-4 { (val / grid).round() * grid } else { val }
}

impl LevelStore {
    pub fn memory() -> Self {
        Self {
            path: None,
            level: LevelDoc::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            next_id: 1,
            edit_mode: false,
            selected: None,
            gizmo_mode: GizmoMode::Move,
        }
    }

    pub fn load(project_root: &Path) -> Self {
        let path = project_root.join("level.json");
        let level = fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<LevelDoc>(&b).ok())
            .unwrap_or_default();
        let next_id = (level.entities.len() as u64) + 1;
        Self {
            path: Some(path),
            level,
            undo: Vec::new(),
            redo: Vec::new(),
            next_id,
            edit_mode: false,
            selected: None,
            gizmo_mode: GizmoMode::Move,
        }
    }

    pub fn save_disk(&self) -> Result<()> {
        if let Some(p) = &self.path {
            if let Some(parent) = p.parent() {
                fs::create_dir_all(parent)?;
            }
            let tmp = p.with_extension("json.tmp");
            fs::write(&tmp, serde_json::to_vec_pretty(&self.level)?)?;
            fs::rename(&tmp, p)?;
        }
        Ok(())
    }

    fn snapshot_undo(&mut self) {
        if self.undo.len() >= MAX_HISTORY {
            self.undo.remove(0);
        }
        self.undo.push(self.level.clone());
        self.redo.clear();
    }

    pub fn add(&mut self, spec: &Value) -> Result<LevelEntity> {
        ensure!(self.level.entities.len() < MAX_ENTITIES, "Entity limit reached");
        self.snapshot_undo();
        let mut id = spec
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty() && s.len() <= 32)
            .map(str::to_owned)
            .unwrap_or_else(|| {
                let s = format!("ent_{}", self.next_id);
                self.next_id += 1;
                s
            });
        while self.level.entities.iter().any(|e| e.id == id) {
            id = format!("ent_{}", self.next_id);
            self.next_id += 1;
        }
        let g = self.level.grid_snap;
        let ent = LevelEntity {
            id: id.clone(),
            name: spec.get("name").and_then(Value::as_str).unwrap_or(&id).chars().take(48).collect(),
            kind: spec.get("kind").and_then(Value::as_str).unwrap_or("box").to_ascii_lowercase(),
            x: snap_val(num_opt(spec, "x").unwrap_or(0.), g),
            y: snap_val(num_opt(spec, "y").unwrap_or(0.), g),
            z: snap_val(num_opt(spec, "z").unwrap_or(0.), g),
            rx: num_opt(spec, "rx").unwrap_or(0.),
            ry: num_opt(spec, "ry").unwrap_or(0.),
            rz: num_opt(spec, "rz").unwrap_or(0.),
            sx: num_opt(spec, "sx").or_else(|| num_opt(spec, "w")).unwrap_or(1.).max(0.05),
            sy: num_opt(spec, "sy").or_else(|| num_opt(spec, "h")).unwrap_or(1.).max(0.05),
            sz: num_opt(spec, "sz").or_else(|| num_opt(spec, "d")).unwrap_or(1.).max(0.05),
            color: spec.get("color").and_then(Value::as_str).unwrap_or("#7cc4ff").to_owned(),
            role: spec.get("role").and_then(Value::as_str).unwrap_or("").to_owned(),
            tag: spec.get("tag").and_then(Value::as_str).unwrap_or("").to_owned(),
            parent: spec.get("parent").and_then(Value::as_str).unwrap_or("").chars().take(32).collect(),
            props: spec.get("props").cloned().unwrap_or(Value::Null),
        };
        self.level.entities.push(ent.clone());
        self.selected = Some(ent.id.clone());
        let _ = self.save_disk();
        Ok(ent)
    }

    pub fn update(&mut self, id: &str, patch: &Value) -> Option<LevelEntity> {
        let idx = self.level.entities.iter().position(|e| e.id == id)?;
        self.snapshot_undo();
        let g = self.level.grid_snap;
        let e = &mut self.level.entities[idx];
        if let Some(s) = patch.get("name").and_then(Value::as_str) {
            e.name = s.chars().take(48).collect();
        }
        if let Some(s) = patch.get("kind").and_then(Value::as_str) {
            e.kind = s.to_ascii_lowercase();
        }
        if let Some(v) = num_opt(patch, "x") {
            e.x = snap_val(v, g);
        }
        if let Some(v) = num_opt(patch, "y") {
            e.y = snap_val(v, g);
        }
        if let Some(v) = num_opt(patch, "z") {
            e.z = snap_val(v, g);
        }
        if let Some(v) = num_opt(patch, "dx") {
            e.x = snap_val(e.x + v, g);
        }
        if let Some(v) = num_opt(patch, "dy") {
            e.y = snap_val(e.y + v, g);
        }
        if let Some(v) = num_opt(patch, "dz") {
            e.z = snap_val(e.z + v, g);
        }
        if let Some(v) = num_opt(patch, "rx") {
            e.rx = v;
        }
        if let Some(v) = num_opt(patch, "ry") {
            e.ry = v;
        }
        if let Some(v) = num_opt(patch, "rz") {
            e.rz = v;
        }
        if let Some(v) = num_opt(patch, "sx").or_else(|| num_opt(patch, "w")) {
            e.sx = v.max(0.05);
        }
        if let Some(v) = num_opt(patch, "sy").or_else(|| num_opt(patch, "h")) {
            e.sy = v.max(0.05);
        }
        if let Some(v) = num_opt(patch, "sz").or_else(|| num_opt(patch, "d")) {
            e.sz = v.max(0.05);
        }
        if let Some(s) = patch.get("color").and_then(Value::as_str) {
            e.color = s.to_owned();
        }
        if let Some(s) = patch.get("role").and_then(Value::as_str) {
            e.role = s.to_owned();
        }
        if let Some(s) = patch.get("tag").and_then(Value::as_str) {
            e.tag = s.to_owned();
        }
        if let Some(s) = patch.get("parent").and_then(Value::as_str) {
            e.parent = s.chars().take(32).collect();
        }
        if let Some(p) = patch.get("props") {
            e.props = p.clone();
        }
        let cloned = e.clone();
        let _ = self.save_disk();
        Some(cloned)
    }

    pub fn duplicate(&mut self, id: &str, dx: f32, dy: f32, dz: f32) -> Result<Option<LevelEntity>> {
        let Some(orig) = self.level.entities.iter().find(|e| e.id == id).cloned() else {
            return Ok(None);
        };
        let mut spec = serde_json::to_value(&orig)?;
        if let Some(obj) = spec.as_object_mut() {
            obj.remove("id");
            obj.insert("x".into(), json!(orig.x + dx));
            obj.insert("y".into(), json!(orig.y + dy));
            obj.insert("z".into(), json!(orig.z + dz));
        }
        Ok(Some(self.add(&spec)?))
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let Some(idx) = self.level.entities.iter().position(|e| e.id == id) else {
            return false;
        };
        self.snapshot_undo();
        self.level.entities.remove(idx);
        if self.selected.as_deref() == Some(id) {
            self.selected = None;
        }
        let _ = self.save_disk();
        true
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo.pop() else { return false };
        self.redo.push(self.level.clone());
        self.level = prev;
        let _ = self.save_disk();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else { return false };
        self.undo.push(self.level.clone());
        self.level = next;
        let _ = self.save_disk();
        true
    }

    pub fn set_snap(&mut self, grid: f32) {
        self.level.grid_snap = grid.clamp(0., 256.);
        let _ = self.save_disk();
    }

    pub fn world_pos(&self, id: &str) -> Option<[f32; 3]> {
        let mut cur = self.level.entities.iter().find(|e| e.id == id)?;
        let mut pos = [cur.x, cur.y, cur.z];
        let mut depth = 0usize;
        while !cur.parent.is_empty() && depth < 16 {
            let Some(p) = self.level.entities.iter().find(|e| e.id == cur.parent) else { break };
            if p.id == id {
                break;
            }
            pos[0] += p.x;
            pos[1] += p.y;
            pos[2] += p.z;
            cur = p;
            depth += 1;
        }
        Some(pos)
    }

    pub fn prefab_save(&mut self, name: &str, root_id: &str) -> bool {
        let key: String = name.trim().chars().take(32).collect();
        if key.is_empty() {
            return false;
        }
        let Some(root) = self.level.entities.iter().find(|e| e.id == root_id).cloned() else {
            return false;
        };
        let mut group = vec![root.clone()];
        let mut frontier = vec![root.id.clone()];
        while let Some(pid) = frontier.pop() {
            for e in &self.level.entities {
                if e.parent == pid && !group.iter().any(|g| g.id == e.id) {
                    group.push(e.clone());
                    frontier.push(e.id.clone());
                }
            }
        }
        // Normalize root coordinates to origin so prefab spawns cleanly at any target point.
        let (ox, oy, oz) = (root.x, root.y, root.z);
        group[0].x = 0.;
        group[0].y = 0.;
        group[0].z = 0.;
        group[0].parent.clear();
        for item in group.iter_mut().skip(1) {
            if item.parent.is_empty() {
                item.x -= ox;
                item.y -= oy;
                item.z -= oz;
            }
        }
        self.snapshot_undo();
        self.level.prefabs.insert(key, group);
        let _ = self.save_disk();
        true
    }

    pub fn prefab_spawn(&mut self, name: &str, x: f32, y: f32, z: f32) -> Result<Vec<LevelEntity>> {
        let Some(template) = self.level.prefabs.get(name).cloned() else {
            return Ok(Vec::new());
        };
        ensure!(self.level.entities.len() + template.len() <= MAX_ENTITIES, "Entity limit reached");
        self.snapshot_undo();
        let g = self.level.grid_snap;
        let mut id_map = BTreeMap::<String, String>::new();
        for item in &template {
            let mut nid = format!("ent_{}", self.next_id);
            self.next_id += 1;
            while self.level.entities.iter().any(|e| e.id == nid) || id_map.values().any(|v| v == &nid) {
                nid = format!("ent_{}", self.next_id);
                self.next_id += 1;
            }
            id_map.insert(item.id.clone(), nid);
        }
        let mut spawned = Vec::with_capacity(template.len());
        for (idx, mut item) in template.into_iter().enumerate() {
            item.id = id_map.get(&item.id).cloned().unwrap_or(item.id);
            if idx == 0 {
                item.x = snap_val(x, g);
                item.y = snap_val(y, g);
                item.z = snap_val(z, g);
                item.parent.clear();
            } else if let Some(mapped_parent) = id_map.get(&item.parent) {
                item.parent = mapped_parent.clone();
            }
            self.level.entities.push(item.clone());
            spawned.push(item);
        }
        if let Some(first) = spawned.first() {
            self.selected = Some(first.id.clone());
        }
        let _ = self.save_disk();
        Ok(spawned)
    }

    pub fn pick_2d(&self, mx: f32, my: f32) -> Option<String> {
        for e in self.level.entities.iter().rev() {
            let wp = self.world_pos(&e.id).unwrap_or([e.x, e.y, e.z]);
            let hit = match e.kind.as_str() {
                "circle" => (mx - wp[0]).hypot(my - wp[1]) <= e.sx.max(12.),
                "sprite" => (mx - wp[0]).abs() <= e.sx * 0.5 && (my - wp[1]).abs() <= e.sy * 0.5,
                _ => mx >= wp[0] && mx <= wp[0] + e.sx && my >= wp[1] && my <= wp[1] + e.sy,
            };
            if hit {
                return Some(e.id.clone());
            }
        }
        None
    }

    pub fn dispatch(&mut self, op: &str, args: &Value) -> Value {
        match op {
            "getAll" | "list" | "entities" => {
                serde_json::to_value(&self.level.entities).unwrap_or_else(|_| json!([]))
            }
            "doc" => json!({
                "version": self.level.version,
                "gridSnap": self.level.grid_snap,
                "editMode": self.edit_mode,
                "selected": self.selected,
                "gizmo": self.gizmo_mode.as_str(),
                "undoDepth": self.undo.len(),
                "redoDepth": self.redo.len(),
                "prefabs": self.level.prefabs.keys().collect::<Vec<_>>(),
                "entities": self.level.entities,
            }),
            "get" => {
                let id = args.get("id").and_then(Value::as_str).unwrap_or("");
                self.level
                    .entities
                    .iter()
                    .find(|e| e.id == id)
                    .and_then(|e| serde_json::to_value(e).ok())
                    .unwrap_or(Value::Null)
            }
            "add" => match self.add(args) {
                Ok(e) => serde_json::to_value(e).unwrap_or(Value::Null),
                Err(_) => Value::Null,
            },
            "set" | "update" | "move" => {
                let id = args.get("id").and_then(Value::as_str).unwrap_or("");
                self.update(id, args).and_then(|e| serde_json::to_value(e).ok()).unwrap_or(Value::Null)
            }
            "duplicate" => {
                let id = args.get("id").and_then(Value::as_str).unwrap_or("");
                let dx = num_opt(args, "dx").unwrap_or(24.);
                let dy = num_opt(args, "dy").unwrap_or(0.);
                let dz = num_opt(args, "dz").unwrap_or(0.);
                self.duplicate(id, dx, dy, dz)
                    .ok()
                    .flatten()
                    .and_then(|e| serde_json::to_value(e).ok())
                    .unwrap_or(Value::Null)
            }
            "remove" | "delete" => {
                let id = args.get("id").and_then(Value::as_str).unwrap_or("");
                json!(self.remove(id))
            }
            "undo" => json!(self.undo()),
            "redo" => json!(self.redo()),
            "snap" => {
                if let Some(g) = num_opt(args, "grid") {
                    self.set_snap(g);
                }
                json!(self.level.grid_snap)
            }
            "select" => {
                self.selected = args.get("id").and_then(Value::as_str).map(str::to_owned);
                json!(self.selected)
            }
            "editMode" => {
                if let Some(b) = args.get("enabled").and_then(Value::as_bool) {
                    self.edit_mode = b;
                } else {
                    self.edit_mode = !self.edit_mode;
                }
                json!(self.edit_mode)
            }
            "pick2d" => {
                let mx = num_opt(args, "x").unwrap_or(0.);
                let my = num_opt(args, "y").unwrap_or(0.);
                json!(self.pick_2d(mx, my))
            }
            "worldPos" => {
                let id = args.get("id").and_then(Value::as_str).unwrap_or("");
                self.world_pos(id).map(|p| json!({"x": p[0], "y": p[1], "z": p[2]})).unwrap_or(Value::Null)
            }
            "gizmo" => {
                if let Some(m) = args.get("mode").and_then(Value::as_str) {
                    self.gizmo_mode = GizmoMode::parse(m);
                }
                json!(self.gizmo_mode.as_str())
            }
            "prefabSave" => {
                let name = args.get("name").and_then(Value::as_str).unwrap_or("");
                let id = args.get("id").and_then(Value::as_str).unwrap_or("");
                json!(self.prefab_save(name, id))
            }
            "prefabSpawn" => {
                let name = args.get("name").and_then(Value::as_str).unwrap_or("");
                let x = num_opt(args, "x").unwrap_or(0.);
                let y = num_opt(args, "y").unwrap_or(0.);
                let z = num_opt(args, "z").unwrap_or(0.);
                self.prefab_spawn(name, x, y, z)
                    .ok()
                    .and_then(|v| serde_json::to_value(v).ok())
                    .unwrap_or_else(|| json!([]))
            }
            "clear" => {
                self.snapshot_undo();
                self.level.entities.clear();
                self.selected = None;
                let _ = self.save_disk();
                json!(true)
            }
            _ => Value::Null,
        }
    }
}

/// CLI & MCP handler (`op-nova level '{...}'` or MCP `game` op=`level`).
pub fn api(lib: &crate::library::Library, args: &Value) -> Result<Value> {
    let mut store = LevelStore::load(&lib.0);
    let action =
        args.get("action").or_else(|| args.get("level_op")).and_then(Value::as_str).unwrap_or("doc");
    let payload = args.get("patch").or_else(|| args.get("entity")).unwrap_or(args);
    let out = store.dispatch(action, payload);
    Ok(json!({"action": action, "result": out, "doc": store.dispatch("doc", &json!({}))}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_editor_crud_snap_duplicate_undo_redo_and_disk_roundtrip() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut st = LevelStore::load(dir.path());
        st.set_snap(16.0);
        let e1 = st.add(&json!({"id": "plat1", "kind": "rect", "x": 103, "y": 495, "w": 160, "h": 32, "color": "#44aa88"}))?;
        assert_eq!(e1.x, 96.0); // snapped to 16px grid
        assert_eq!(e1.y, 496.0);

        let e2 = st.duplicate("plat1", 180., 0., 0.)?.expect("duplicated");
        assert_eq!(st.level.entities.len(), 2);
        assert_eq!(st.pick_2d(120., 508.), Some("plat1".into()));

        assert!(st.undo());
        assert_eq!(st.level.entities.len(), 1);
        assert!(st.redo());
        assert_eq!(st.level.entities.len(), 2);

        // Reload from disk and verify persistence
        let reloaded = LevelStore::load(dir.path());
        assert_eq!(reloaded.level.entities.len(), 2);
        assert_eq!(reloaded.level.entities[0].id, e1.id);
        assert_eq!(reloaded.level.entities[1].id, e2.id);
        Ok(())
    }

    #[test]
    fn level_hierarchy_world_pos_and_prefabs_work() -> Result<()> {
        let mut st = LevelStore::memory();
        let ship = st.add(&json!({"id": "ship", "kind": "box", "x": 10, "y": 2, "z": 5}))?;
        let turret = st.add(
            &json!({"id": "turret", "kind": "cylinder", "parent": "ship", "x": 1.5, "y": 1.0, "z": -0.5}),
        )?;
        assert_eq!(st.world_pos(&ship.id), Some([10., 2., 5.]));
        assert_eq!(st.world_pos(&turret.id), Some([11.5, 3., 4.5]));

        assert!(st.prefab_save("gunship", "ship"));
        let spawned = st.prefab_spawn("gunship", 40., 0., 12.)?;
        assert_eq!(spawned.len(), 2);
        assert_eq!(spawned[1].parent, spawned[0].id);
        assert_eq!(st.world_pos(&spawned[1].id), Some([41.5, 1.0, 11.5]));
        Ok(())
    }
}
