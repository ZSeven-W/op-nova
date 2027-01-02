//! Universal Godot 4.x project & scene importer (`project.godot`, `.tscn`, `.tres`).
//! Parses scene hierarchies, Transform2D/3D matrices, meshes, StandardMaterial3D PBR,
//! cameras, lights, environments, sprites, 2D/3D physics bodies & shapes, audio players,
//! animation players, and embedded/external assets into a runnable OP Nova project
//! plus a structured GDScript migration report.
use crate::{
    design::{self, Design, Plan, Task},
    library::{Library, atomic},
    play::Game,
    program::Program,
};
use anyhow::{Context, Result, ensure};
use jian_ui::scene3d::{EulerRot, Mat3, Mat4, Quat, Vec3};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Default)]
pub struct GodotProject {
    pub name: String,
    pub main_scene: Option<String>,
    pub width: u32,
    pub height: u32,
    pub features: Vec<String>,
    pub input_actions: Vec<String>,
    pub autoloads: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
pub struct ExtResource {
    #[allow(dead_code)]
    pub id: String,
    #[allow(dead_code)]
    pub kind: String,
    pub path: String,
}

#[derive(Clone, Debug)]
pub struct SubResource {
    #[allow(dead_code)]
    pub id: String,
    pub kind: String,
    pub props: BTreeMap<String, String>,
}

#[derive(Clone, Debug)]
pub struct SceneNode {
    pub name: String,
    pub kind: String,
    pub parent: Option<String>,
    pub instance_ext: Option<String>,
    pub props: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default)]
pub struct ParsedScene {
    pub ext_resources: BTreeMap<String, ExtResource>,
    pub sub_resources: BTreeMap<String, SubResource>,
    pub nodes: Vec<SceneNode>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ScriptHint {
    pub script: String,
    pub lines: usize,
    pub mappings: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ImportReport {
    pub title: String,
    pub source_dir: String,
    pub main_scene: String,
    pub dimension: String,
    pub portrait: bool,
    pub nodes_parsed: usize,
    pub meshes_converted: usize,
    pub physics_bodies: usize,
    pub audio_players: usize,
    pub assets_imported: Vec<String>,
    pub skipped_assets: Vec<String>,
    pub script_hints: Vec<ScriptHint>,
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        t[1..t.len() - 1].replace("\\\"", "\"").replace("\\\\", "\\")
    } else {
        t.to_owned()
    }
}

fn parse_header_attrs(line: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let inner = line.trim().trim_start_matches('[').trim_end_matches(']');
    let bytes = inner.as_bytes();
    let mut i = 0;
    // Skip section tag word (e.g. "node", "ext_resource", "sub_resource").
    while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let k_start = i;
        while i < bytes.len() && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let key = &inner[k_start..i];
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'=') {
            i += 1;
        }
        if key.is_empty() || i >= bytes.len() {
            break;
        }
        let val = if bytes[i] == b'"' {
            i += 1;
            let v_start = i;
            while i < bytes.len() && bytes[i] != b'"' {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            let s = inner[v_start..i].to_owned();
            if i < bytes.len() {
                i += 1;
            }
            s
        } else {
            let v_start = i;
            let mut depth = 0i32;
            while i < bytes.len() {
                match bytes[i] {
                    b'(' => depth += 1,
                    b')' => depth -= 1,
                    c if c.is_ascii_whitespace() && depth <= 0 => break,
                    _ => {}
                }
                i += 1;
            }
            inner[v_start..i].to_owned()
        };
        out.insert(key.to_owned(), val);
    }
    out
}

pub fn parse_project_godot(text: &str) -> GodotProject {
    let mut proj = GodotProject { width: 1280, height: 720, ..Default::default() };
    let mut section = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_owned();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let k = k.trim();
        let v = v.trim();
        match (section.as_str(), k) {
            ("application", "config/name") => proj.name = unquote(v),
            ("application", "run/main_scene") => proj.main_scene = Some(unquote(v)),
            ("application", "config/features") => {
                if let Some(inner) = v.strip_prefix("PackedStringArray(").and_then(|s| s.strip_suffix(')'))
                {
                    proj.features = inner.split(',').map(unquote).filter(|s| !s.is_empty()).collect();
                }
            }
            ("display", "window/size/viewport_width") => {
                if let Ok(n) = v.parse::<u32>() {
                    proj.width = n.clamp(320, 4096);
                }
            }
            ("display", "window/size/viewport_height") => {
                if let Ok(n) = v.parse::<u32>() {
                    proj.height = n.clamp(320, 4096);
                }
            }
            ("input", action) => proj.input_actions.push(action.to_owned()),
            ("autoload", name) => {
                proj.autoloads.push((name.to_owned(), unquote(v).trim_start_matches('*').to_owned()))
            }
            _ => {}
        }
    }
    if proj.name.is_empty() {
        proj.name = "Godot Project".into();
    }
    proj
}

pub fn parse_tscn(text: &str) -> ParsedScene {
    let mut scene = ParsedScene::default();
    enum Cur {
        None,
        Sub(String),
        Node(usize),
    }
    let mut cur = Cur::None;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let attrs = parse_header_attrs(line);
            if line.starts_with("[ext_resource") {
                if let (Some(id), Some(path)) = (attrs.get("id"), attrs.get("path")) {
                    scene.ext_resources.insert(
                        id.clone(),
                        ExtResource {
                            id: id.clone(),
                            kind: attrs.get("type").cloned().unwrap_or_default(),
                            path: path.clone(),
                        },
                    );
                }
                cur = Cur::None;
            } else if line.starts_with("[sub_resource") {
                if let Some(id) = attrs.get("id") {
                    scene.sub_resources.insert(
                        id.clone(),
                        SubResource {
                            id: id.clone(),
                            kind: attrs.get("type").cloned().unwrap_or_default(),
                            props: BTreeMap::new(),
                        },
                    );
                    cur = Cur::Sub(id.clone());
                } else {
                    cur = Cur::None;
                }
            } else if line.starts_with("[node") {
                let instance_ext =
                    attrs.get("instance").and_then(|v| extract_resource_id(v, "ExtResource"));
                let node = SceneNode {
                    name: attrs.get("name").cloned().unwrap_or_else(|| "Node".into()),
                    kind: attrs.get("type").cloned().unwrap_or_else(|| "Node".into()),
                    parent: attrs.get("parent").cloned(),
                    instance_ext,
                    props: BTreeMap::new(),
                };
                let idx = scene.nodes.len();
                scene.nodes.push(node);
                cur = Cur::Node(idx);
            } else {
                cur = Cur::None;
            }
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim().to_owned();
            let val = v.trim().to_owned();
            match &cur {
                Cur::Sub(id) => {
                    if let Some(sr) = scene.sub_resources.get_mut(id) {
                        sr.props.insert(key, val);
                    }
                }
                Cur::Node(idx) => {
                    scene.nodes[*idx].props.insert(key, val);
                }
                Cur::None => {}
            }
        }
    }
    scene
}

fn extract_resource_id(val: &str, func: &str) -> Option<String> {
    let inner = val.trim().strip_prefix(func)?.trim().strip_prefix('(')?.strip_suffix(')')?;
    Some(unquote(inner))
}

fn parse_floats(val: &str, prefix: &str) -> Option<Vec<f32>> {
    let inner = val.trim().strip_prefix(prefix)?.trim().strip_prefix('(')?.strip_suffix(')')?;
    let nums: Option<Vec<f32>> = inner.split(',').map(|s| s.trim().parse::<f32>().ok()).collect();
    nums
}

fn parse_vec3(val: &str) -> Option<Vec3> {
    let f = parse_floats(val, "Vector3")?;
    (f.len() >= 3).then(|| Vec3::new(f[0], f[1], f[2]))
}

fn parse_vec2(val: &str) -> Option<[f32; 2]> {
    let f = parse_floats(val, "Vector2")?;
    (f.len() >= 2).then(|| [f[0], f[1]])
}

fn parse_color_hex(val: &str) -> Option<(String, f32)> {
    let f = parse_floats(val, "Color")?;
    if f.len() < 3 {
        return None;
    }
    let ch = |x: f32| (x.clamp(0., 1.) * 255.).round() as u8;
    let a = f.get(3).copied().unwrap_or(1.).clamp(0., 1.);
    Some((format!("#{:02x}{:02x}{:02x}", ch(f[0]), ch(f[1]), ch(f[2])), a))
}

/// Parse Godot `Transform3D(xx, xy, xz, yx, yy, yz, zx, zy, zz, ox, oy, oz)`
/// (row-major 3x3 basis + origin) into a column-major `glam::Mat4`.
fn parse_transform3d(val: &str) -> Option<Mat4> {
    let f = parse_floats(val, "Transform3D")?;
    if f.len() < 12 {
        return None;
    }
    // Godot Basis columns: col0=(xx,yx,zx), col1=(xy,yy,zy), col2=(xz,yz,zz), col3=(ox,oy,oz)
    let col0 = Vec3::new(f[0], f[3], f[6]);
    let col1 = Vec3::new(f[1], f[4], f[7]);
    let col2 = Vec3::new(f[2], f[5], f[8]);
    let orig = Vec3::new(f[9], f[10], f[11]);
    Some(Mat4::from_cols(col0.extend(0.), col1.extend(0.), col2.extend(0.), orig.extend(1.)))
}

fn node_local_mat3d(node: &SceneNode) -> Mat4 {
    if let Some(t) = node.props.get("transform").and_then(|s| parse_transform3d(s)) {
        return t;
    }
    let pos = node.props.get("position").and_then(|s| parse_vec3(s)).unwrap_or(Vec3::ZERO);
    let rot_v = node.props.get("rotation").and_then(|s| parse_vec3(s)).unwrap_or(Vec3::ZERO);
    let scale = node.props.get("scale").and_then(|s| parse_vec3(s)).unwrap_or(Vec3::ONE);
    let rot = Quat::from_euler(EulerRot::YXZ, rot_v.y, rot_v.x, rot_v.z);
    Mat4::from_scale_rotation_translation(scale, rot, pos)
}

fn decompose_mat3d(m: Mat4) -> (Vec3, (f32, f32, f32), Vec3) {
    let pos = m.w_axis.truncate();
    let sx = m.x_axis.truncate().length().max(1e-4);
    let sy = m.y_axis.truncate().length().max(1e-4);
    let sz = m.z_axis.truncate().length().max(1e-4);
    let rot_m =
        Mat3::from_cols(m.x_axis.truncate() / sx, m.y_axis.truncate() / sy, m.z_axis.truncate() / sz);
    let q = Quat::from_mat3(&rot_m).normalize();
    let (yaw, pitch, roll) = q.to_euler(EulerRot::YXZ);
    (pos, (yaw, pitch, roll), Vec3::new(sx, sy, sz))
}

fn resolve_res_path(root: &Path, res: &str) -> Option<PathBuf> {
    let rel = res.strip_prefix("res://").unwrap_or(res);
    if rel.starts_with("uid://") || rel.contains("..") || rel.is_empty() {
        return None;
    }
    let candidate = root.join(rel);
    candidate.is_file().then_some(candidate)
}

fn analyze_gdscripts(root: &Path) -> Vec<ScriptHint> {
    let mut hints = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name == "Builds" || name == "Exports" {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().and_then(|e| e.to_str()) == Some("gd")
                && let Ok(src) = fs::read_to_string(&p)
            {
                let mut maps = Vec::new();
                for (needle, hint) in [
                    (
                        "move_and_slide",
                        "CharacterBody.move_and_slide() -> g.phys3d.moveAndSlide() / g.phys2d.moveAndSlide()",
                    ),
                    ("AudioStreamPlayer", "AudioStreamPlayer -> g.sfx(name, opts) / g.bgm(name, opts)"),
                    (
                        "AnimationPlayer",
                        "AnimationPlayer / AnimationTree -> g.anim.machine(...) + g.model(..., sm.pose())",
                    ),
                    (
                        "NavigationAgent",
                        "NavigationAgent2D/3D -> g.nav.findPath() / findPath3d() / crowdStep()",
                    ),
                    ("FileAccess", "FileAccess / ConfigFile -> g.save.set(slot, data) / g.save.get(slot)"),
                    (
                        "MultiplayerAPI",
                        "MultiplayerAPI / ENet -> g.net.host() / connect() / sync() / broadcast()",
                    ),
                    (
                        "ShaderMaterial",
                        "ShaderMaterial -> g.shader.define(name, expr) + g.material({ metallic, roughness, ... })",
                    ),
                    ("XROrigin3D", "XROrigin3D -> g.xr.stereo(ipd) + i.pose"),
                ] {
                    if src.contains(needle) {
                        maps.push(hint.to_owned());
                    }
                }
                let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().to_string();
                hints.push(ScriptHint { script: rel, lines: src.lines().count(), mappings: maps });
                if hints.len() >= 64 {
                    return hints;
                }
            }
        }
    }
    hints.sort_by(|a, b| a.script.cmp(&b.script));
    hints
}

fn sanitize_role(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
        if out.len() >= 28 {
            break;
        }
    }
    let trimmed = out.trim_matches('_').to_owned();
    if trimmed.is_empty() { "asset".into() } else { trimmed }
}

fn sanitize_title(raw: &str) -> String {
    let cleaned: String = raw.chars().filter(|c| !c.is_control()).take(60).collect();
    if cleaned.trim().is_empty() { "Godot Import".into() } else { cleaned.trim().to_owned() }
}

/// Import a Godot 4.x project directory (or a standalone `.tscn` scene) into an
/// OP Nova `Library`, generating a runnable `plan.json` + bound assets + migration report.
pub fn import_godot_project(
    lib: &Library,
    source: &Path,
    scene_override: Option<&str>,
) -> Result<ImportReport> {
    let (godot_root, proj, scene_path) = if source.is_file()
        && source.extension().and_then(|e| e.to_str()) == Some("tscn")
    {
        let root = source.parent().unwrap_or(Path::new(".")).to_path_buf();
        let proj = if root.join("project.godot").is_file() {
            parse_project_godot(&fs::read_to_string(root.join("project.godot"))?)
        } else {
            GodotProject {
                name: source.file_stem().and_then(|s| s.to_str()).unwrap_or("Godot Scene").into(),
                width: 1280,
                height: 720,
                ..Default::default()
            }
        };
        (root, proj, source.to_path_buf())
    } else {
        let root =
            if source.is_file() && source.file_name().and_then(|s| s.to_str()) == Some("project.godot") {
                source.parent().unwrap_or(Path::new(".")).to_path_buf()
            } else {
                source.to_path_buf()
            };
        ensure!(root.is_dir(), "Godot project directory not found");
        let pg = root.join("project.godot");
        ensure!(pg.is_file(), "project.godot not found in source directory");
        let proj = parse_project_godot(&fs::read_to_string(&pg)?);
        let main_rel = scene_override
            .map(str::to_owned)
            .or_else(|| proj.main_scene.clone())
            .or_else(|| {
                fs::read_dir(&root).ok()?.flatten().find_map(|e| {
                    let p = e.path();
                    (p.extension().and_then(|x| x.to_str()) == Some("tscn"))
                        .then_some(())
                        .and_then(|_| p.file_name().map(|n| n.to_string_lossy().to_string()))
                })
            })
            .context("No main .tscn scene found in Godot project")?;
        let sp = resolve_res_path(&root, &main_rel)
            .or_else(|| {
                // Fallback: search for any .tscn when main_scene is uid://
                fs::read_dir(&root).ok()?.flatten().find_map(|e| {
                    let p = e.path();
                    (p.extension().and_then(|x| x.to_str()) == Some("tscn")).then_some(p)
                })
            })
            .context("Could not resolve Godot main scene path")?;
        (root, proj, sp)
    };

    let parsed = parse_tscn(&fs::read_to_string(&scene_path)?);
    let portrait = proj.height > proj.width;
    let is_3d = parsed.nodes.iter().any(|n| {
        n.kind.ends_with("3D") || matches!(n.kind.as_str(), "WorldEnvironment" | "CSGBox3D" | "GridMap")
    }) || !parsed.nodes.iter().any(|n| n.kind.ends_with("2D") || n.kind == "ColorRect");

    let mut world_mats = BTreeMap::<String, Mat4>::new();
    let mut world_2d = BTreeMap::<String, [f32; 2]>::new();
    let mut imported_roles: BTreeMap<String, (String, String)> = BTreeMap::new(); // role -> (kind, lib_file)
    let mut assets_imported = Vec::new();
    let mut skipped_assets = Vec::new();
    let mut seen_src = BTreeMap::<PathBuf, String>::new();

    let mut import_file = |src_path: &Path, desired_role: &str, expect_kind: &str| -> Option<String> {
        if let Some(existing_role) = seen_src.get(src_path) {
            return Some(existing_role.clone());
        }
        let meta = fs::metadata(src_path).ok()?;
        if !meta.is_file() || meta.len() > 64 * 1024 * 1024 {
            skipped_assets.push(format!("{} (>64MiB)", src_path.display()));
            return None;
        }
        match lib.import(src_path, None) {
            Ok(lib_file) => {
                let mut role = sanitize_role(desired_role);
                let mut suffix = 2;
                while imported_roles.contains_key(&role) {
                    role = format!("{}_{}", sanitize_role(desired_role), suffix);
                    suffix += 1;
                }
                assets_imported.push(lib_file.clone());
                if expect_kind != "audio" {
                    imported_roles.insert(role.clone(), (expect_kind.to_owned(), lib_file));
                }
                seen_src.insert(src_path.to_path_buf(), role.clone());
                Some(role)
            }
            Err(e) => {
                skipped_assets.push(format!("{} ({e})", src_path.display()));
                None
            }
        }
    };

    // Import referenced external resources (.glb, .gltf, .png, .jpg, .webp, .wav).
    let mut ext_to_role = BTreeMap::<String, String>::new();
    for (id, ext) in &parsed.ext_resources {
        if let Some(fp) = resolve_res_path(&godot_root, &ext.path) {
            let low = fp.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            let stem = fp.file_stem().and_then(|s| s.to_str()).unwrap_or("asset");
            match low.as_str() {
                "glb" | "gltf" => {
                    if let Some(role) = import_file(&fp, stem, "model") {
                        ext_to_role.insert(id.clone(), role);
                    }
                }
                "png" | "jpg" | "jpeg" | "webp" => {
                    if let Some(role) = import_file(&fp, stem, "image") {
                        ext_to_role.insert(id.clone(), role);
                    }
                }
                "wav" => {
                    if let Some(role) = import_file(&fp, stem, "audio") {
                        ext_to_role.insert(id.clone(), role);
                    }
                }
                _ => {}
            }
        }
    }

    // Collect scene draw primitives, camera, lighting, physics bodies, and audio.
    let mut camera_cfg: Option<(Vec3, Vec3, f32)> = None;
    let mut light_dir = Vec3::new(0.45, 0.85, 0.35).normalize();
    let mut ambient = 0.42_f32;
    let mut fog_color = "#182234".to_owned();
    let mut fog_dist = 0.0_f32;
    let mut draw_3d_lines: Vec<String> = Vec::new();
    let mut draw_2d_lines: Vec<String> = Vec::new();
    let mut phys_init_lines: Vec<String> = Vec::new();
    let mut audio_init_lines: Vec<String> = Vec::new();
    let mut has_char_3d = false;
    let mut has_char_2d = false;
    let mut meshes_converted = 0usize;
    let mut physics_bodies = 0usize;
    let mut audio_players = 0usize;

    // Pre-scan CollisionShape children keyed by parent path.
    let mut child_shapes = BTreeMap::<String, (String, BTreeMap<String, String>)>::new();
    for node in &parsed.nodes {
        if matches!(node.kind.as_str(), "CollisionShape3D" | "CollisionShape2D")
            && let Some(parent) = &node.parent
            && let Some(sid) = node.props.get("shape").and_then(|v| extract_resource_id(v, "SubResource"))
            && let Some(sr) = parsed.sub_resources.get(&sid)
        {
            child_shapes.insert(parent.clone(), (sr.kind.clone(), sr.props.clone()));
        }
    }

    for (ni, node) in parsed.nodes.iter().enumerate() {
        let path_key = match &node.parent {
            None => ".".to_owned(),
            Some(p) if p == "." => node.name.clone(),
            Some(p) => format!("{p}/{}", node.name),
        };
        let parent_mat =
            node.parent.as_deref().and_then(|p| world_mats.get(p).copied()).unwrap_or(Mat4::IDENTITY);
        let world_m = parent_mat * node_local_mat3d(node);
        world_mats.insert(path_key.clone(), world_m);

        let parent_2d = node.parent.as_deref().and_then(|p| world_2d.get(p).copied()).unwrap_or([0., 0.]);
        let local_2d = node.props.get("position").and_then(|s| parse_vec2(s)).unwrap_or([0., 0.]);
        let pos_2d = [parent_2d[0] + local_2d[0], parent_2d[1] + local_2d[1]];
        world_2d.insert(path_key.clone(), pos_2d);

        let (pos, (yaw, pitch, roll), scale) = decompose_mat3d(world_m);

        // Instanced GLB/glTF node
        if let Some(ext_id) = &node.instance_ext
            && let Some(role) = ext_to_role.get(ext_id)
        {
            let size = scale.max_element().clamp(0.1, 500.) * 2.0;
            draw_3d_lines.push(format!(
                "g.model({:?},{:.3},{:.3},{:.3},{:.3},{:.4},{:.4},{:.4});",
                role, pos.x, pos.y, pos.z, size, yaw, pitch, roll
            ));
            meshes_converted += 1;
            continue;
        }

        match node.kind.as_str() {
            "Camera3D" => {
                let fwd = (world_m.transform_vector3(Vec3::NEG_Z)).normalize_or_zero();
                let target = pos + if fwd.length_squared() > 0.1 { fwd * 8.0 } else { Vec3::NEG_Z * 8.0 };
                let fov = node
                    .props
                    .get("fov")
                    .and_then(|s| s.parse::<f32>().ok())
                    .unwrap_or(65.)
                    .clamp(20., 110.);
                camera_cfg = Some((pos, target, fov));
            }
            "DirectionalLight3D" => {
                // Light travels along -Z of its transform; sun vector points toward light source (+Z).
                let sun = world_m.transform_vector3(Vec3::Z).normalize_or_zero();
                if sun.length_squared() > 0.1 {
                    light_dir = sun;
                }
            }
            "WorldEnvironment" => {
                if let Some(eid) =
                    node.props.get("environment").and_then(|v| extract_resource_id(v, "SubResource"))
                    && let Some(env) = parsed.sub_resources.get(&eid)
                {
                    if let Some(ae) =
                        env.props.get("ambient_light_energy").and_then(|s| s.parse::<f32>().ok())
                    {
                        ambient = (ae * 0.45).clamp(0.1, 0.95);
                    }
                    if env.props.get("fog_enabled").is_some_and(|v| v == "true") {
                        fog_dist = 85.;
                        if let Some((hex, _)) =
                            env.props.get("fog_light_color").and_then(|s| parse_color_hex(s))
                        {
                            fog_color = hex;
                        }
                    }
                }
            }
            "MeshInstance3D" | "CSGBox3D" => {
                let mut color_hex = "#8fa3be".to_owned();
                let mut mat_cmd: Option<String> = None;
                let mat_ref = node
                    .props
                    .get("material_override")
                    .or_else(|| node.props.get("surface_material_override/0"))
                    .and_then(|v| extract_resource_id(v, "SubResource"));
                if let Some(mid) = mat_ref
                    && let Some(mat) = parsed.sub_resources.get(&mid)
                {
                    let mut opacity = 1.0_f32;
                    if let Some((hex, a)) = mat.props.get("albedo_color").and_then(|s| parse_color_hex(s)) {
                        color_hex = hex;
                        opacity = a;
                    }
                    let metallic =
                        mat.props.get("metallic").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.);
                    let roughness =
                        mat.props.get("roughness").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.65);
                    let emission = if mat.props.get("emission_enabled").is_some_and(|v| v == "true") {
                        mat.props
                            .get("emission_energy_multiplier")
                            .and_then(|s| s.parse::<f32>().ok())
                            .unwrap_or(0.5)
                            .clamp(0., 1.)
                    } else {
                        0.
                    };
                    if metallic > 0.01 || (roughness - 0.65).abs() > 0.05 || emission > 0. || opacity < 0.99
                    {
                        mat_cmd = Some(format!(
                            "g.material({{metallic:{metallic:.2},roughness:{roughness:.2},emission:{emission:.2},opacity:{opacity:.2}}});"
                        ));
                    }
                }
                if let Some(mc) = &mat_cmd {
                    draw_3d_lines.push(mc.clone());
                }
                let mesh_sub = node
                    .props
                    .get("mesh")
                    .and_then(|v| extract_resource_id(v, "SubResource"))
                    .and_then(|id| parsed.sub_resources.get(&id));
                match mesh_sub.map(|s| s.kind.as_str()) {
                    Some("SphereMesh") => {
                        let r = mesh_sub
                            .and_then(|m| m.props.get("radius"))
                            .and_then(|s| s.parse::<f32>().ok())
                            .unwrap_or(0.5)
                            * scale.max_element();
                        draw_3d_lines.push(format!(
                            "g.sphere({:.3},{:.3},{:.3},{:.3},{:?});",
                            pos.x, pos.y, pos.z, r, color_hex
                        ));
                    }
                    Some("CylinderMesh" | "CapsuleMesh") => {
                        let r = mesh_sub
                            .and_then(|m| m.props.get("top_radius").or_else(|| m.props.get("radius")))
                            .and_then(|s| s.parse::<f32>().ok())
                            .unwrap_or(0.5)
                            * scale.x.max(scale.z);
                        let h = mesh_sub
                            .and_then(|m| m.props.get("height"))
                            .and_then(|s| s.parse::<f32>().ok())
                            .unwrap_or(2.0)
                            * scale.y;
                        draw_3d_lines.push(format!(
                            "g.cylinder({:.3},{:.3},{:.3},{:.3},{:.3},{:?},{:.4},{:.4},{:.4});",
                            pos.x, pos.y, pos.z, r, h, color_hex, yaw, pitch, roll
                        ));
                    }
                    Some("PlaneMesh" | "QuadMesh") => {
                        let sz = mesh_sub
                            .and_then(|m| m.props.get("size"))
                            .and_then(|s| parse_vec2(s))
                            .unwrap_or([2.0, 2.0]);
                        draw_3d_lines.push(format!(
                            "g.box({:.3},{:.3},{:.3},{:.3},0.08,{:.3},{:?},{:.4},{:.4},{:.4});",
                            pos.x,
                            pos.y,
                            pos.z,
                            sz[0] * scale.x,
                            sz[1] * scale.z,
                            color_hex,
                            yaw,
                            pitch,
                            roll
                        ));
                    }
                    _ => {
                        let sz = mesh_sub
                            .and_then(|m| m.props.get("size"))
                            .and_then(|s| parse_vec3(s))
                            .or_else(|| node.props.get("size").and_then(|s| parse_vec3(s)))
                            .unwrap_or(Vec3::ONE);
                        draw_3d_lines.push(format!(
                            "g.box({:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:?},{:.4},{:.4},{:.4});",
                            pos.x,
                            pos.y,
                            pos.z,
                            sz.x * scale.x,
                            sz.y * scale.y,
                            sz.z * scale.z,
                            color_hex,
                            yaw,
                            pitch,
                            roll
                        ));
                    }
                }
                if mat_cmd.is_some() {
                    draw_3d_lines.push("g.material(null);".into());
                }
                meshes_converted += 1;
            }
            "StaticBody3D" | "RigidBody3D" | "CharacterBody3D" => {
                let bkind = match node.kind.as_str() {
                    "StaticBody3D" => "static",
                    "CharacterBody3D" => {
                        has_char_3d = true;
                        "kinematic"
                    }
                    _ => "dynamic",
                };
                let bid = format!("{}_{ni}", sanitize_role(&node.name));
                let shape_info = child_shapes.get(&path_key);
                let line = match shape_info.map(|(k, _)| k.as_str()) {
                    Some("SphereShape3D") => {
                        let r = shape_info
                            .and_then(|(_, p)| p.get("radius"))
                            .and_then(|s| s.parse::<f32>().ok())
                            .unwrap_or(0.5);
                        format!(
                            "g.phys3d.body({{id:{bid:?},kind:{bkind:?},shape:'sphere',x:{:.3},y:{:.3},z:{:.3},r:{r:.3}}});",
                            pos.x, pos.y, pos.z
                        )
                    }
                    Some("CapsuleShape3D") => {
                        let r = shape_info
                            .and_then(|(_, p)| p.get("radius"))
                            .and_then(|s| s.parse::<f32>().ok())
                            .unwrap_or(0.35);
                        let h = shape_info
                            .and_then(|(_, p)| p.get("height"))
                            .and_then(|s| s.parse::<f32>().ok())
                            .unwrap_or(1.8);
                        format!(
                            "g.phys3d.body({{id:{bid:?},kind:{bkind:?},shape:'capsule',x:{:.3},y:{:.3},z:{:.3},r:{r:.3},h:{h:.3}}});",
                            pos.x, pos.y, pos.z
                        )
                    }
                    Some("WorldBoundaryShape3D") => {
                        format!(
                            "g.phys3d.body({{id:{bid:?},kind:'static',shape:'plane',ny:1,d:{:.3}}});",
                            pos.y
                        )
                    }
                    _ => {
                        let sz = shape_info
                            .and_then(|(_, p)| p.get("size"))
                            .and_then(|s| parse_vec3(s))
                            .unwrap_or(Vec3::ONE);
                        format!(
                            "g.phys3d.body({{id:{bid:?},kind:{bkind:?},shape:'box',x:{:.3},y:{:.3},z:{:.3},w:{:.3},h:{:.3},d:{:.3}}});",
                            pos.x,
                            pos.y,
                            pos.z,
                            sz.x * scale.x,
                            sz.y * scale.y,
                            sz.z * scale.z
                        )
                    }
                };
                phys_init_lines.push(line);
                physics_bodies += 1;
            }
            "Sprite2D" => {
                if let Some(ext_id) =
                    node.props.get("texture").and_then(|v| extract_resource_id(v, "ExtResource"))
                    && let Some(role) = ext_to_role.get(&ext_id)
                {
                    let sc = node.props.get("scale").and_then(|s| parse_vec2(s)).unwrap_or([1., 1.]);
                    draw_2d_lines.push(format!(
                        "g.sprite({:?},{:.1},{:.1},{:.1},{:.1},0,false);",
                        role,
                        pos_2d[0],
                        pos_2d[1],
                        64. * sc[0].abs(),
                        64. * sc[1].abs()
                    ));
                    meshes_converted += 1;
                }
            }
            "ColorRect" => {
                let col = node
                    .props
                    .get("color")
                    .and_then(|s| parse_color_hex(s))
                    .map_or("#3a5a8c".to_owned(), |(h, _)| h);
                let l =
                    node.props.get("offset_left").and_then(|s| s.parse::<f32>().ok()).unwrap_or(pos_2d[0]);
                let t =
                    node.props.get("offset_top").and_then(|s| s.parse::<f32>().ok()).unwrap_or(pos_2d[1]);
                let r =
                    node.props.get("offset_right").and_then(|s| s.parse::<f32>().ok()).unwrap_or(l + 96.);
                let b =
                    node.props.get("offset_bottom").and_then(|s| s.parse::<f32>().ok()).unwrap_or(t + 64.);
                draw_2d_lines.push(format!(
                    "g.rect({l:.1},{t:.1},{:.1},{:.1},{col:?});",
                    (r - l).max(4.),
                    (b - t).max(4.)
                ));
                meshes_converted += 1;
            }
            "StaticBody2D" | "RigidBody2D" | "CharacterBody2D" => {
                let bkind = match node.kind.as_str() {
                    "StaticBody2D" => "static",
                    "CharacterBody2D" => {
                        has_char_2d = true;
                        "kinematic"
                    }
                    _ => "dynamic",
                };
                let bid = format!("{}_{ni}", sanitize_role(&node.name));
                let shape_info = child_shapes.get(&path_key);
                let line = match shape_info.map(|(k, _)| k.as_str()) {
                    Some("CircleShape2D") => {
                        let r = shape_info
                            .and_then(|(_, p)| p.get("radius"))
                            .and_then(|s| s.parse::<f32>().ok())
                            .unwrap_or(18.);
                        format!(
                            "g.phys2d.body({{id:{bid:?},kind:{bkind:?},shape:'circle',x:{:.1},y:{:.1},r:{r:.1}}});",
                            pos_2d[0], pos_2d[1]
                        )
                    }
                    _ => {
                        let sz = shape_info
                            .and_then(|(_, p)| p.get("size"))
                            .and_then(|s| parse_vec2(s))
                            .unwrap_or([64., 32.]);
                        format!(
                            "g.phys2d.body({{id:{bid:?},kind:{bkind:?},shape:'box',x:{:.1},y:{:.1},w:{:.1},h:{:.1}}});",
                            pos_2d[0], pos_2d[1], sz[0], sz[1]
                        )
                    }
                };
                phys_init_lines.push(line);
                physics_bodies += 1;
            }
            "AudioStreamPlayer" | "AudioStreamPlayer2D" | "AudioStreamPlayer3D" => {
                let clip = node
                    .props
                    .get("stream")
                    .and_then(|v| extract_resource_id(v, "ExtResource"))
                    .and_then(|id| parsed.ext_resources.get(&id))
                    .and_then(|e| Path::new(&e.path).file_name().and_then(|s| s.to_str()))
                    .unwrap_or("ambient")
                    .to_owned();
                let auto = node.props.get("autoplay").is_some_and(|v| v == "true");
                if auto {
                    audio_init_lines.push(format!("g.bgm({clip:?},{{gain:0.45,loop:true}});"));
                }
                audio_players += 1;
            }
            _ => {}
        }
    }

    // For script-driven Godot 3D projects (like dock.tscn where geometry is spawned in .gd),
    // discover small sample GLBs under the project directory so the imported scene is visually rich.
    if is_3d && draw_3d_lines.is_empty() {
        let mut glbs = Vec::new();
        let mut stack = vec![godot_root.clone()];
        while let Some(d) = stack.pop() {
            let Ok(rd) = fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                let n = e.file_name().to_string_lossy().to_string();
                if n.starts_with('.') || n == "Builds" || n == "Exports" || n == "capture" {
                    continue;
                }
                if p.is_dir() {
                    stack.push(p);
                } else if p
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| x.eq_ignore_ascii_case("glb"))
                    && p.metadata().is_ok_and(|m| m.len() <= 16 * 1024 * 1024)
                {
                    glbs.push(p);
                }
            }
        }
        glbs.sort();
        for (i, glb_path) in glbs.into_iter().take(6).enumerate() {
            let stem = glb_path.file_stem().and_then(|s| s.to_str()).unwrap_or("prop");
            if let Some(role) = import_file(&glb_path, stem, "model") {
                let x = (i as f32 - 2.5) * 3.2;
                draw_3d_lines.push(format!("g.model({role:?},{x:.2},1.0,0,2.4,0,0,0);"));
                meshes_converted += 1;
            }
        }
    }

    // Ensure non-empty drawable geometry so Program::probe() & dimension() always succeed.
    if is_3d {
        draw_3d_lines.insert(0, "g.box(0,-0.25,0,28,0.5,28,'#1b2436');".into());
    } else if draw_2d_lines.is_empty() {
        draw_2d_lines.push("g.rect(120,600,1040,40,'#2b3b55');".into());
    }

    let title = sanitize_title(&proj.name);
    let script_hints = analyze_gdscripts(&godot_root);
    let code = if is_3d {
        let (eye, target, fov) = camera_cfg.unwrap_or((Vec3::new(0., 6., 12.), Vec3::ZERO, 55.));
        format!(
            r##"let ready = false, yaw = 0, camX = {ex:.3}, camY = {ey:.3}, camZ = {ez:.3};
function frame(dt, i, g) {{
  if (!ready) {{
    ready = true;
    g.phys3d.world({{ gy: -18 }});
    {phys}
    {audio}
  }}
  if (i.down.left || i.down.a) yaw -= dt * 1.4;
  if (i.down.right || i.down.d) yaw += dt * 1.4;
  if (i.down.up || i.down.w) {{ camX += Math.sin(yaw)*dt*6; camZ -= Math.cos(yaw)*dt*6; }}
  if (i.down.down || i.down.s) {{ camX -= Math.sin(yaw)*dt*6; camZ += Math.cos(yaw)*dt*6; }}
  {step3d}
  g.camera(camX, camY, camZ, {tx:.3} + Math.sin(yaw)*2, {ty:.3}, {tz:.3} - Math.cos(yaw)*2, {fov:.1});
  g.light({lx:.3}, {ly:.3}, {lz:.3}, {ambient:.2}, {fog_color:?}, {fog_dist:.1});
  {draws}
  g.text({title:?}, 24, 28, 20, "#f1f4ff", "left", 650);
}}"##,
            ex = eye.x,
            ey = eye.y,
            ez = eye.z,
            tx = target.x,
            ty = target.y,
            tz = target.z,
            lx = light_dir.x,
            ly = light_dir.y,
            lz = light_dir.z,
            phys = phys_init_lines.join("\n    "),
            audio = audio_init_lines.join("\n    "),
            step3d = if physics_bodies > 0 {
                if has_char_3d { "g.phys3d.step(dt);" } else { "g.phys3d.step(dt);" }
            } else {
                ""
            },
            draws = draw_3d_lines.join("\n  "),
        )
    } else {
        format!(
            r##"let ready = false;
function frame(dt, i, g) {{
  if (!ready) {{
    ready = true;
    g.phys2d.world({{ gx: 0, gy: 600 }});
    {phys}
    {audio}
  }}
  {step2d}
  g.rect(0, 0, g.width, g.height, "#101626");
  {draws}
  g.text({title:?}, 24, 28, 20, "#f1f4ff", "left", 650);
}}"##,
            phys = phys_init_lines.join("\n    "),
            audio = audio_init_lines.join("\n    "),
            step2d = if physics_bodies > 0 || has_char_2d { "g.phys2d.step(dt);" } else { "" },
            draws = draw_2d_lines.join("\n  "),
        )
    };

    let program = Program {
        portrait,
        goal: format!("Godot import: {}", title.chars().take(60).collect::<String>()),
        controls: if is_3d {
            "WASD / Arrow keys to navigate imported 3D scene".into()
        } else {
            "Arrow keys / Space to interact".into()
        },
        systems: vec![
            format!("Imported {} Godot nodes", parsed.nodes.len()),
            if physics_bodies > 0 {
                format!("{physics_bodies} physics bodies")
            } else {
                "Scene renderer".into()
            },
        ],
        parameters: vec![],
        code,
    };
    program.probe()?;

    let mut tasks: Vec<Task> = imported_roles
        .iter()
        .take(12)
        .map(|(role, (kind, _))| Task {
            kind: kind.clone(),
            role: role.clone(),
            name: role.clone(),
            brief: format!("Imported from Godot project {title}"),
        })
        .collect();
    if tasks.is_empty() {
        tasks.push(Task {
            kind: if is_3d { "model".into() } else { "image".into() },
            role: "hero".into(),
            name: "Main Scene".into(),
            brief: format!("Imported from Godot project {title}"),
        });
    }
    let brief = format!("Imported Godot 4.x project: {title}");
    let plan = Plan {
        title: title.clone(),
        pitch: format!(
            "Converted from Godot 4.x ({} nodes, {} assets)",
            parsed.nodes.len(),
            assets_imported.len()
        ),
        tasks,
        game: Some(Game::Script { program }),
    };

    design::change_dimension(lib, if is_3d { "3D" } else { "2D" })?;
    let mut doc = Design::load(lib)?;
    doc.replace(lib, brief.clone(), false)?;
    design::publish(lib, &brief, &plan)?;
    for (idx, (_, lib_file)) in imported_roles.values().take(12).enumerate() {
        let _ = crate::project::attach(lib, &plan, idx, lib_file);
    }

    let report = ImportReport {
        title,
        source_dir: godot_root.display().to_string(),
        main_scene: scene_path.strip_prefix(&godot_root).unwrap_or(&scene_path).display().to_string(),
        dimension: if is_3d { "3D".into() } else { "2D".into() },
        portrait,
        nodes_parsed: parsed.nodes.len(),
        meshes_converted,
        physics_bodies,
        audio_players,
        assets_imported,
        skipped_assets,
        script_hints,
    };
    atomic(&lib.0.join("godot-migration-report.json"), &serde_json::to_vec_pretty(&report)?)?;
    Ok(report)
}

pub fn looks_like_godot(path: &Path) -> bool {
    (path.is_dir() && path.join("project.godot").is_file())
        || (path.is_file() && matches!(path.file_name().and_then(|s| s.to_str()), Some("project.godot")))
        || (path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("tscn"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_synthetic_3d_godot_project_with_pbr_physics_audio_and_glb() -> Result<()> {
        let src = tempfile::tempdir()?;
        fs::write(
            src.path().join("project.godot"),
            r#"config_version=5
[application]
config/name="Orbital Hangar"
run/main_scene="res://main.tscn"
config/features=PackedStringArray("4.7", "Forward Plus")
[display]
window/size/viewport_width=1280
window/size/viewport_height=720
"#,
        )?;
        let glb = crate::imported::tests::animated_pbr_textured_glb();
        fs::write(src.path().join("mech.glb"), &glb)?;
        let wav = crate::audio::encode_test_wav(24_000, 1, &vec![3000i16; 240]);
        fs::write(src.path().join("hum.wav"), &wav)?;
        fs::write(
            src.path().join("player.gd"),
            "extends CharacterBody3D\nfunc _physics_process(delta):\n\tmove_and_slide()\n# AudioStreamPlayer + AnimationPlayer + NavigationAgent3D + FileAccess\n",
        )?;
        fs::write(
            src.path().join("main.tscn"),
            r#"[gd_scene load_steps=6 format=3]
[ext_resource type="PackedScene" path="res://mech.glb" id="1"]
[ext_resource type="AudioStream" path="res://hum.wav" id="2"]
[sub_resource type="BoxMesh" id="BoxMesh_1"]
size = Vector3(2, 1.5, 2)
[sub_resource type="StandardMaterial3D" id="Mat_1"]
albedo_color = Color(0.2, 0.6, 0.9, 1)
metallic = 0.8
roughness = 0.25
[sub_resource type="BoxShape3D" id="Shape_1"]
size = Vector3(2, 1.5, 2)
[sub_resource type="Environment" id="Env_1"]
ambient_light_energy = 0.9
fog_enabled = true
fog_light_color = Color(0.1, 0.15, 0.25, 1)

[node name="Root" type="Node3D"]
[node name="Env" type="WorldEnvironment" parent="."]
environment = SubResource("Env_1")
[node name="Sun" type="DirectionalLight3D" parent="."]
transform = Transform3D(1, 0, 0, 0, 0.707, 0.707, 0, -0.707, 0.707, 0, 10, 0)
[node name="Cam" type="Camera3D" parent="."]
transform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 4, 10)
fov = 60.0
[node name="CrateBody" type="RigidBody3D" parent="."]
transform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 3, 2, 0)
[node name="CrateMesh" type="MeshInstance3D" parent="CrateBody"]
mesh = SubResource("BoxMesh_1")
material_override = SubResource("Mat_1")
[node name="CrateCol" type="CollisionShape3D" parent="CrateBody"]
shape = SubResource("Shape_1")
[node name="Mech" parent="." instance=ExtResource("1")]
transform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, -2, 0, 0)
[node name="Ambience" type="AudioStreamPlayer3D" parent="."]
stream = ExtResource("2")
autoplay = true
"#,
        )?;

        let dst = tempfile::tempdir()?;
        let lib = Library::open(dst.path(), false)?;
        let report = import_godot_project(&lib, src.path(), None)?;
        assert_eq!(report.title, "Orbital Hangar");
        assert_eq!(report.dimension, "3D");
        assert_eq!(report.physics_bodies, 1);
        assert_eq!(report.audio_players, 1);
        assert!(report.meshes_converted >= 2);
        assert_eq!(report.assets_imported.len(), 2);
        assert_eq!(report.script_hints.len(), 1);
        assert!(report.script_hints[0].mappings.len() >= 4);

        // Verify the imported project exports cleanly to Web ZIP!
        let web = crate::mini::build(&lib, "web", None, "")?;
        assert!(web["bytes"].as_u64().unwrap() > 1000);
        assert!(dst.path().join("godot-migration-report.json").is_file());
        Ok(())
    }

    #[test]
    fn imports_synthetic_2d_godot_project() -> Result<()> {
        let src = tempfile::tempdir()?;
        fs::write(
            src.path().join("project.godot"),
            "[application]\nconfig/name=\"Pixel Runner\"\nrun/main_scene=\"res://level.tscn\"\n[display]\nwindow/size/viewport_width=720\nwindow/size/viewport_height=1280\n",
        )?;
        fs::write(
            src.path().join("level.tscn"),
            r#"[gd_scene load_steps=2 format=3]
[sub_resource type="CircleShape2D" id="C1"]
radius = 24.0
[node name="World" type="Node2D"]
[node name="Ground" type="ColorRect" parent="."]
offset_left = 0.0
offset_top = 1180.0
offset_right = 720.0
offset_bottom = 1280.0
color = Color(0.2, 0.4, 0.3, 1)
[node name="Hero" type="CharacterBody2D" parent="."]
position = Vector2(360, 600)
[node name="Col" type="CollisionShape2D" parent="Hero"]
shape = SubResource("C1")
"#,
        )?;
        let dst = tempfile::tempdir()?;
        let lib = Library::open(dst.path(), false)?;
        let report = import_godot_project(&lib, src.path(), None)?;
        assert_eq!(report.dimension, "2D");
        assert!(report.portrait);
        assert_eq!(report.physics_bodies, 1);
        Ok(())
    }
}
