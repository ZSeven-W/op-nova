//! Project-contained glTF/GLB assets retain their original geometry, textures,
//! PBR materials (metallic, roughness, emission, opacity, normal maps, clearcoat,
//! sheen, anisotropy), skeletons, and named animation clips.
use crate::i18n::tr;
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use jian_ui::scene3d::{
    Finish3d, Mat3, Mat4, Model3d, Object3d, Playback3d, Quat, Reflectance3d, Texture3d, Vec3,
    decode_texture,
};
use serde::Serialize;
use serde_json::Value;
use std::sync::Mutex;

const POSE_CACHE_MAX: usize = 64;

type PoseCacheKey = (bool, bool, usize, u32);

#[derive(Clone)]
struct PoseCacheEntry {
    objects: Vec<Object3d>,
    adjusted_fit: Mat4,
}

#[derive(Default)]
struct PoseCache {
    entries: std::collections::BTreeMap<PoseCacheKey, PoseCacheEntry>,
    order: std::collections::VecDeque<PoseCacheKey>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BoneProp {
    Translation,
    Rotation,
    Scale,
}

struct BoneTrack {
    node: usize,
    prop: BoneProp,
    step: bool,
    times: Vec<f32>,
    values: Vec<[f32; 4]>,
}

struct BoneClip {
    duration: f32,
    tracks: Vec<BoneTrack>,
}

#[derive(Default)]
struct BoneRig {
    names: Vec<String>,
    parents: Vec<Option<usize>>,
    order: Vec<usize>,
    rest: Vec<(Vec3, Quat, Vec3)>,
    clips: Vec<BoneClip>,
}

impl BoneRig {
    fn find_bone(&self, query: &str) -> Option<usize> {
        let q = query.trim();
        if q.is_empty() {
            return None;
        }
        if let Some(i) = self.names.iter().position(|n| n.eq_ignore_ascii_case(q)) {
            return Some(i);
        }
        let lower = q.to_ascii_lowercase();
        self.names.iter().position(|n| n.to_ascii_lowercase().contains(&lower))
    }

    fn eval_node_world(&self, clip_idx: Option<usize>, seconds: f32, looping: bool, node: usize) -> Mat4 {
        let n = self.rest.len();
        if node >= n {
            return Mat4::IDENTITY;
        }
        let mut locals = self.rest.clone();
        if let Some(ci) = clip_idx
            && let Some(clip) = self.clips.get(ci)
        {
            let t = if clip.duration > 1e-4 {
                if looping { seconds.rem_euclid(clip.duration) } else { seconds.clamp(0., clip.duration) }
            } else {
                0.
            };
            for tr in &clip.tracks {
                if tr.node >= n || tr.times.is_empty() || tr.values.is_empty() {
                    continue;
                }
                let v = sample_bone_track(tr, t);
                let slot = &mut locals[tr.node];
                match tr.prop {
                    BoneProp::Translation => slot.0 = Vec3::new(v[0], v[1], v[2]),
                    BoneProp::Scale => slot.2 = Vec3::new(v[0], v[1], v[2]),
                    BoneProp::Rotation => {
                        let q = Quat::from_xyzw(v[0], v[1], v[2], v[3]);
                        if q.length_squared() > 1e-12 {
                            slot.1 = q.normalize();
                        }
                    }
                }
            }
        }
        let mut worlds = vec![Mat4::IDENTITY; n];
        for &i in &self.order {
            let (t, r, s) = locals[i];
            let local = Mat4::from_scale_rotation_translation(s, r, t);
            worlds[i] = self.parents[i].map_or(local, |p| worlds[p] * local);
        }
        worlds[node]
    }
}

fn sample_bone_track(tr: &BoneTrack, t: f32) -> [f32; 4] {
    let next = tr.times.partition_point(|&v| v <= t);
    if next == 0 {
        return tr.values[0];
    }
    let i = next - 1;
    if next >= tr.times.len() || tr.step || next >= tr.values.len() {
        return tr.values[i.min(tr.values.len() - 1)];
    }
    let span = (tr.times[next] - tr.times[i]).max(1e-6);
    let u = ((t - tr.times[i]) / span).clamp(0., 1.);
    let a = tr.values[i];
    let b = tr.values[next];
    if tr.prop == BoneProp::Rotation {
        let qa = Quat::from_xyzw(a[0], a[1], a[2], a[3]).normalize();
        let qb = Quat::from_xyzw(b[0], b[1], b[2], b[3]).normalize();
        qa.slerp(qb, u).to_array()
    } else {
        [
            a[0] + (b[0] - a[0]) * u,
            a[1] + (b[1] - a[1]) * u,
            a[2] + (b[2] - a[2]) * u,
            a[3] + (b[3] - a[3]) * u,
        ]
    }
}

fn read_accessor_floats(
    doc: &Value,
    bin: Option<&[u8]>,
    acc_idx: usize,
    dims: usize,
) -> Option<Vec<[f32; 4]>> {
    let acc = doc.get("accessors")?.as_array()?.get(acc_idx)?;
    let bv_idx = acc.get("bufferView")?.as_u64()? as usize;
    let bv = doc.get("bufferViews")?.as_array()?.get(bv_idx)?;
    let count = acc.get("count")?.as_u64()? as usize;
    let comp = acc.get("componentType")?.as_u64()?;
    let norm = acc.get("normalized").and_then(Value::as_bool).unwrap_or(false);
    let acc_off = acc.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
    let bv_off = bv.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
    let csize = match comp {
        5120 | 5121 => 1usize,
        5122 | 5123 => 2,
        5126 => 4,
        _ => return None,
    };
    let stride = bv.get("byteStride").and_then(Value::as_u64).map(|v| v as usize).unwrap_or(csize * dims);
    let buf_idx = bv.get("buffer").and_then(Value::as_u64).unwrap_or(0) as usize;
    let owned_buf;
    let data: &[u8] = if buf_idx == 0
        && let Some(b) = bin
    {
        b
    } else {
        let uri = doc.get("buffers")?.as_array()?.get(buf_idx)?.get("uri")?.as_str()?;
        let payload = uri.strip_prefix("data:")?.split_once(',')?.1;
        owned_buf = STANDARD.decode(payload).ok()?;
        &owned_buf
    };
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let base = bv_off + acc_off + i * stride;
        let mut row = [0.0f32; 4];
        for (d, slot) in row.iter_mut().take(dims).enumerate() {
            let s = data.get(base + d * csize..base + (d + 1) * csize)?;
            *slot = match comp {
                5126 => f32::from_le_bytes(s.try_into().ok()?),
                5120 => {
                    let v = (s[0] as i8) as f32;
                    if norm { (v / 127.0).max(-1.0) } else { v }
                }
                5121 => {
                    let v = s[0] as f32;
                    if norm { v / 255.0 } else { v }
                }
                5122 => {
                    let v = i16::from_le_bytes(s.try_into().ok()?) as f32;
                    if norm { (v / 32767.0).max(-1.0) } else { v }
                }
                5123 => {
                    let v = u16::from_le_bytes(s.try_into().ok()?) as f32;
                    if norm { v / 65535.0 } else { v }
                }
                _ => 0.0,
            };
        }
        out.push(row);
    }
    Some(out)
}

fn extract_bone_rig(bytes: &[u8]) -> BoneRig {
    let Some((doc, bin)) = split_gltf(bytes) else {
        return BoneRig::default();
    };
    let Some(nodes) = doc.get("nodes").and_then(Value::as_array) else {
        return BoneRig::default();
    };
    let n = nodes.len();
    let mut names = Vec::with_capacity(n);
    let mut parents = vec![None; n];
    let mut rest = Vec::with_capacity(n);
    for (i, node) in nodes.iter().enumerate() {
        names.push(node.get("name").and_then(Value::as_str).unwrap_or("").to_owned());
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            for ch in children {
                if let Some(ci) = ch.as_u64().map(|v| v as usize)
                    && ci < n
                {
                    parents[ci] = Some(i);
                }
            }
        }
        let trs = if let Some(mat) = node.get("matrix").and_then(Value::as_array)
            && mat.len() == 16
        {
            let mut cols = [0.0f32; 16];
            for (k, v) in mat.iter().enumerate() {
                cols[k] = v.as_f64().unwrap_or(0.0) as f32;
            }
            let (s, r, t) = Mat4::from_cols_array(&cols).to_scale_rotation_translation();
            (t, r, s)
        } else {
            let t = node
                .get("translation")
                .and_then(Value::as_array)
                .filter(|a| a.len() == 3)
                .map(|a| {
                    Vec3::new(
                        a[0].as_f64().unwrap_or(0.) as f32,
                        a[1].as_f64().unwrap_or(0.) as f32,
                        a[2].as_f64().unwrap_or(0.) as f32,
                    )
                })
                .unwrap_or(Vec3::ZERO);
            let r = node
                .get("rotation")
                .and_then(Value::as_array)
                .filter(|a| a.len() == 4)
                .map(|a| {
                    Quat::from_xyzw(
                        a[0].as_f64().unwrap_or(0.) as f32,
                        a[1].as_f64().unwrap_or(0.) as f32,
                        a[2].as_f64().unwrap_or(0.) as f32,
                        a[3].as_f64().unwrap_or(1.) as f32,
                    )
                    .normalize()
                })
                .unwrap_or(Quat::IDENTITY);
            let s = node
                .get("scale")
                .and_then(Value::as_array)
                .filter(|a| a.len() == 3)
                .map(|a| {
                    Vec3::new(
                        a[0].as_f64().unwrap_or(1.) as f32,
                        a[1].as_f64().unwrap_or(1.) as f32,
                        a[2].as_f64().unwrap_or(1.) as f32,
                    )
                })
                .unwrap_or(Vec3::ONE);
            (t, r, s)
        };
        rest.push(trs);
    }
    let mut visited = vec![false; n];
    let mut order = Vec::with_capacity(n);
    fn visit(i: usize, parents: &[Option<usize>], visited: &mut [bool], order: &mut Vec<usize>) {
        if visited[i] {
            return;
        }
        visited[i] = true;
        if let Some(p) = parents[i] {
            visit(p, parents, visited, order);
        }
        order.push(i);
    }
    for i in 0..n {
        visit(i, &parents, &mut visited, &mut order);
    }
    let mut clips = Vec::new();
    if let Some(anims) = doc.get("animations").and_then(Value::as_array) {
        for anim in anims {
            let samplers = anim.get("samplers").and_then(Value::as_array);
            let channels = anim.get("channels").and_then(Value::as_array);
            let mut tracks = Vec::new();
            let mut duration = 0.0f32;
            if let (Some(samplers), Some(channels)) = (samplers, channels) {
                for ch in channels {
                    let Some(target) = ch.get("target") else { continue };
                    let Some(node) = target.get("node").and_then(Value::as_u64).map(|v| v as usize) else {
                        continue;
                    };
                    let (prop, dims) = match target.get("path").and_then(Value::as_str) {
                        Some("translation") => (BoneProp::Translation, 3),
                        Some("rotation") => (BoneProp::Rotation, 4),
                        Some("scale") => (BoneProp::Scale, 3),
                        _ => continue,
                    };
                    let Some(sp_idx) = ch.get("sampler").and_then(Value::as_u64).map(|v| v as usize) else {
                        continue;
                    };
                    let Some(sp) = samplers.get(sp_idx) else { continue };
                    let interp = sp.get("interpolation").and_then(Value::as_str).unwrap_or("LINEAR");
                    let Some(in_idx) = sp.get("input").and_then(Value::as_u64).map(|v| v as usize) else {
                        continue;
                    };
                    let Some(out_idx) = sp.get("output").and_then(Value::as_u64).map(|v| v as usize) else {
                        continue;
                    };
                    let Some(raw_times) = read_accessor_floats(&doc, bin, in_idx, 1) else {
                        continue;
                    };
                    let Some(raw_vals) = read_accessor_floats(&doc, bin, out_idx, dims) else {
                        continue;
                    };
                    let times: Vec<f32> = raw_times.into_iter().map(|r| r[0]).collect();
                    let values: Vec<[f32; 4]> = if interp == "CUBICSPLINE" {
                        raw_vals.chunks(3).filter_map(|c| c.get(1).copied()).collect()
                    } else {
                        raw_vals
                    };
                    if let Some(&last) = times.last() {
                        duration = duration.max(last);
                    }
                    tracks.push(BoneTrack { node, prop, step: interp == "STEP", times, values });
                }
            }
            clips.push(BoneClip { duration, tracks });
        }
    }
    BoneRig { names, parents, order, rest, clips }
}

/// Smoothly blend two transform matrices (`0.0 = a`, `1.0 = b`).
pub fn blend_mat4(a: Mat4, b: Mat4, alpha: f32) -> Mat4 {
    let t = alpha.clamp(0.0, 1.0);
    if t >= 0.999 {
        return b;
    }
    if t <= 0.001 {
        return a;
    }
    let (sa, ra, ta) = a.to_scale_rotation_translation();
    let (sb, rb, tb) = b.to_scale_rotation_translation();
    Mat4::from_scale_rotation_translation(sa.lerp(sb, t), ra.slerp(rb, t), ta.lerp(tb, t))
}

#[derive(Clone, Debug, Serialize)]
pub struct ClipMeta {
    pub index: usize,
    pub name: String,
    pub duration: f32,
}

#[derive(Clone)]
struct PartMaterial {
    finish: Option<Finish3d>,
    reflectance: Option<Reflectance3d>,
    unlit: bool,
}

pub struct Imported {
    pub model: Model3d,
    pub fit: Mat4,
    pub floor_fit: Mat4,
    pub pieces: Vec<Object3d>,
    pub floor_pieces: Vec<Object3d>,
    pub names: Vec<String>,
    pub triangles: usize,
    pub clips: usize,
    pub clip_metas: Vec<ClipMeta>,
    pub joints: usize,
    pub textured_parts: usize,
    pub pbr_parts: usize,
    pub normal_mapped_parts: usize,
    materials: Vec<PartMaterial>,
    bone_rig: BoneRig,
    rest_core_xz: [f32; 2],
    rest_min_y: f32,
    rest_height_span: f32,
    pub swimming: std::sync::OnceLock<Vec<Object3d>>,
    pose_cache: Mutex<PoseCache>,
}

/// Measure horizontal torso/pelvis core centroid (`30%..68%` height band) and
/// lowest floor `y` in raw model space so root-motion horizontal drift can be
/// neutralized cleanly in any bone coordinate system (Tripo, Mixamo, Blender).
fn measure_core_and_floor(pieces: &[Object3d]) -> ([f32; 2], f32, f32) {
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut min_z = f32::INFINITY;
    let mut max_z = f32::NEG_INFINITY;
    for o in pieces {
        for p in o.mesh.positions() {
            let pt = o.transform.transform_point3((*p).into());
            if pt.is_finite() {
                min_x = min_x.min(pt.x);
                max_x = max_x.max(pt.x);
                min_y = min_y.min(pt.y);
                max_y = max_y.max(pt.y);
                min_z = min_z.min(pt.z);
                max_z = max_z.max(pt.z);
            }
        }
    }
    if !min_y.is_finite() || !max_y.is_finite() {
        return ([0., 0.], 0., 1.);
    }
    let span = (max_y - min_y).max(1e-4);
    let band_lo = min_y + span * 0.30;
    let band_hi = min_y + span * 0.68;
    let mut sx = 0.0_f64;
    let mut sz = 0.0_f64;
    let mut count = 0usize;
    for o in pieces {
        for p in o.mesh.positions() {
            let pt = o.transform.transform_point3((*p).into());
            if pt.is_finite() && pt.y >= band_lo && pt.y <= band_hi {
                sx += pt.x as f64;
                sz += pt.z as f64;
                count += 1;
            }
        }
    }
    let cx = if count > 0 { (sx / count as f64) as f32 } else { (min_x + max_x) * 0.5 };
    let cz = if count > 0 { (sz / count as f64) as f32 } else { (min_z + max_z) * 0.5 };
    ([cx, cz], min_y, span)
}

/// Smoothly blend two already-posed, fit-space object slices (`0.0 = from`, `1.0 = to`).
pub fn blend_poses(from: &[Object3d], to: &[Object3d], alpha: f32) -> Result<Vec<Object3d>> {
    let a = alpha.clamp(0.0, 1.0);
    if a >= 0.999 || from.len() != to.len() {
        return Ok(to.to_vec());
    }
    if a <= 0.001 {
        return Ok(from.to_vec());
    }
    let mut out = Vec::with_capacity(to.len());
    for (pf, pt) in from.iter().zip(to.iter()) {
        let p0s = pf.mesh.positions();
        let p1s = pt.mesh.positions();
        if p0s.len() != p1s.len() {
            out.push(pt.clone());
            continue;
        }
        let mut positions = Vec::with_capacity(p1s.len());
        for (p0, p1) in p0s.iter().zip(p1s.iter()) {
            let v0 = pf.transform.transform_point3((*p0).into());
            let v1 = pt.transform.transform_point3((*p1).into());
            positions.push(v0.lerp(v1, a).to_array());
        }
        let mut mesh = pt.mesh.clone().with_positions(positions).map_err(anyhow::Error::msg)?;
        if let (Some(n0s), Some(n1s)) = (pf.mesh.normals(), pt.mesh.normals())
            && n0s.len() == n1s.len()
        {
            let m0 = Mat3::from_mat4(pf.transform);
            let m1 = Mat3::from_mat4(pt.transform);
            let nm0 = if m0.determinant().abs() > 1e-10 { m0.inverse().transpose() } else { m0 };
            let nm1 = if m1.determinant().abs() > 1e-10 { m1.inverse().transpose() } else { m1 };
            let mut normals = Vec::with_capacity(n1s.len());
            for (n0, n1) in n0s.iter().zip(n1s.iter()) {
                let v0 = (nm0 * Vec3::from(*n0)).normalize_or_zero();
                let v1 = (nm1 * Vec3::from(*n1)).normalize_or_zero();
                normals.push(v0.lerp(v1, a).normalize_or_zero().to_array());
            }
            mesh = mesh.with_normals(normals).map_err(anyhow::Error::msg)?;
        }
        out.push(Object3d::new(pt.id, mesh, Mat4::IDENTITY, pt.color));
    }
    Ok(out)
}

pub fn external(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".glb") || lower.ends_with(".gltf")
}

/// Extract the glTF JSON document and optional GLB binary chunk without extra deps.
fn split_gltf(bytes: &[u8]) -> Option<(Value, Option<&[u8]>)> {
    if bytes.len() >= 20 && &bytes[0..4] == b"glTF" {
        let mut pos = 12usize;
        let mut json_val = None;
        let mut bin_slice = None;
        while pos + 8 <= bytes.len() {
            let chunk_len = u32::from_le_bytes(bytes[pos..pos + 4].try_into().ok()?) as usize;
            let chunk_type = &bytes[pos + 4..pos + 8];
            pos += 8;
            if pos + chunk_len > bytes.len() {
                break;
            }
            let chunk = &bytes[pos..pos + chunk_len];
            if chunk_type == b"JSON" {
                json_val = serde_json::from_slice::<Value>(chunk).ok();
            } else if chunk_type == b"BIN\0" {
                bin_slice = Some(chunk);
            }
            pos += chunk_len;
        }
        return json_val.map(|j| (j, bin_slice));
    }
    serde_json::from_slice::<Value>(bytes).ok().map(|j| (j, None))
}

fn decode_gltf_image_raw(doc: &Value, bin: Option<&[u8]>, image_idx: usize) -> Option<Vec<u8>> {
    let img = doc.get("images")?.as_array()?.get(image_idx)?;
    if let Some(view_idx) = img.get("bufferView").and_then(Value::as_u64) {
        let view = doc.get("bufferViews")?.as_array()?.get(view_idx as usize)?;
        let offset = view.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let len = view.get("byteLength")?.as_u64()? as usize;
        let buf_idx = view.get("buffer").and_then(Value::as_u64).unwrap_or(0) as usize;
        if buf_idx == 0
            && let Some(b) = bin
        {
            Some(b.get(offset..offset.checked_add(len)?)?.to_vec())
        } else {
            let uri = doc.get("buffers")?.as_array()?.get(buf_idx)?.get("uri")?.as_str()?;
            let data = uri.strip_prefix("data:")?.split_once(',')?.1;
            let decoded = STANDARD.decode(data).ok()?;
            Some(decoded.get(offset..offset.checked_add(len)?)?.to_vec())
        }
    } else if let Some(uri) = img.get("uri").and_then(Value::as_str) {
        let (prefix, content) = uri.strip_prefix("data:")?.split_once(',')?;
        if !prefix.ends_with(";base64") {
            return None;
        }
        STANDARD.decode(content).ok()
    } else {
        None
    }
}

fn decode_gltf_image(doc: &Value, bin: Option<&[u8]>, image_idx: usize) -> Option<Texture3d> {
    let raw = decode_gltf_image_raw(doc, bin, image_idx)?;
    Texture3d::streamed(raw, decode_texture).ok()
}

/// Sample average `(roughness, metallic)` from a glTF 2.0 `metallicRoughnessTexture`
/// (green channel = roughness, blue channel = metallic).
fn sample_metallic_roughness(doc: &Value, bin: Option<&[u8]>, image_idx: usize) -> Option<(f32, f32)> {
    let raw = decode_gltf_image_raw(doc, bin, image_idx)?;
    let img = image::load_from_memory(&raw).ok()?.to_rgba8();
    let pixels = img.as_raw();
    let total = pixels.len() / 4;
    if total == 0 {
        return None;
    }
    let step = (total / 4096).max(1);
    let mut g_sum = 0u64;
    let mut b_sum = 0u64;
    let mut count = 0u64;
    for i in (0..total).step_by(step) {
        g_sum += pixels[i * 4 + 1] as u64;
        b_sum += pixels[i * 4 + 2] as u64;
        count += 1;
    }
    if count == 0 {
        return None;
    }
    let denom = (count * 255) as f32;
    Some(((g_sum as f32 / denom).clamp(0.08, 1.0), (b_sum as f32 / denom).clamp(0.0, 1.0)))
}

/// Walk the glTF active scene in the exact same order as `jian_ui::scene3d::Model3d`
/// so every primitive maps 1:1 to its authored PBR parameters and optional normal map.
fn extract_materials(bytes: &[u8], part_count: usize) -> Vec<PartMaterial> {
    let empty = || PartMaterial { finish: None, reflectance: None, unlit: false };
    let Some((doc, bin)) = split_gltf(bytes) else {
        return vec![empty(); part_count];
    };
    let Some(nodes) = doc.get("nodes").and_then(Value::as_array) else {
        return vec![empty(); part_count];
    };
    let Some(meshes) = doc.get("meshes").and_then(Value::as_array) else {
        return vec![empty(); part_count];
    };
    let materials = doc.get("materials").and_then(Value::as_array);
    let textures = doc.get("textures").and_then(Value::as_array);

    // Compute active node set identically to jian-ui's importer.
    let mut children = vec![Vec::<usize>::new(); nodes.len()];
    let mut has_parent = vec![false; nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        if let Some(ch) = n.get("children").and_then(Value::as_array) {
            for c in ch {
                if let Some(ci) = c.as_u64().map(|v| v as usize)
                    && ci < nodes.len()
                {
                    children[i].push(ci);
                    has_parent[ci] = true;
                }
            }
        }
    }
    let mut active = vec![false; nodes.len()];
    if let Some(scenes) = doc.get("scenes").and_then(Value::as_array) {
        let def = doc.get("scene").and_then(Value::as_u64).unwrap_or(0) as usize;
        if let Some(scene) = scenes.get(def).or_else(|| scenes.first()) {
            if let Some(roots) = scene.get("nodes").and_then(Value::as_array) {
                for r in roots {
                    if let Some(ri) = r.as_u64().map(|v| v as usize)
                        && ri < nodes.len()
                    {
                        active[ri] = true;
                    }
                }
            }
        } else {
            active.fill(true);
        }
    } else {
        active.fill(true);
    }
    let mut order: Vec<usize> = (0..nodes.len()).filter(|&i| !has_parent[i]).collect();
    let mut idx = 0;
    while idx < order.len() {
        let p = order[idx];
        for &c in &children[p] {
            active[c] |= active[p];
            order.push(c);
        }
        idx += 1;
    }

    let mut normal_cache = std::collections::BTreeMap::<usize, Option<Texture3d>>::new();
    let mut rm_cache = std::collections::BTreeMap::<usize, Option<(f32, f32)>>::new();
    let mut out = Vec::with_capacity(part_count);

    for (ni, node) in nodes.iter().enumerate() {
        if !active[ni] {
            continue;
        }
        let Some(mesh_idx) = node.get("mesh").and_then(Value::as_u64).map(|v| v as usize) else {
            continue;
        };
        let Some(prims) = meshes.get(mesh_idx).and_then(|m| m.get("primitives")).and_then(Value::as_array)
        else {
            continue;
        };
        for prim in prims {
            let mat = prim.get("material").and_then(Value::as_u64).and_then(|m| materials?.get(m as usize));
            if let Some(m) = mat {
                let alpha_mode = m.get("alphaMode").and_then(Value::as_str).unwrap_or("OPAQUE");
                let cutoff = m.get("alphaCutoff").and_then(Value::as_f64).unwrap_or(0.5) as f32;
                let alpha = m
                    .get("pbrMetallicRoughness")
                    .and_then(|p| p.get("baseColorFactor"))
                    .and_then(Value::as_array)
                    .and_then(|a| a.get(3))
                    .and_then(Value::as_f64)
                    .unwrap_or(1.0) as f32;
                if alpha_mode == "MASK" && alpha < cutoff {
                    continue;
                }
                let pbr = m.get("pbrMetallicRoughness");
                let has_metallic = pbr.and_then(|p| p.get("metallicFactor")).is_some();
                let has_roughness = pbr.and_then(|p| p.get("roughnessFactor")).is_some();
                let rm_sample = pbr
                    .and_then(|p| p.get("metallicRoughnessTexture"))
                    .and_then(|t| t.get("index"))
                    .and_then(Value::as_u64)
                    .and_then(|ti| textures?.get(ti as usize))
                    .and_then(|t| t.get("source"))
                    .and_then(Value::as_u64)
                    .and_then(|si| {
                        *rm_cache
                            .entry(si as usize)
                            .or_insert_with(|| sample_metallic_roughness(&doc, bin, si as usize))
                    });
                let default_m = if rm_sample.is_some() { 1.0 } else { 0.0 };
                let default_r = if rm_sample.is_some() { 1.0 } else { 0.75 };
                let mut metallic = pbr
                    .and_then(|p| p.get("metallicFactor"))
                    .and_then(Value::as_f64)
                    .map(|v| v as f32)
                    .unwrap_or(default_m)
                    .clamp(0., 1.);
                let mut roughness = pbr
                    .and_then(|p| p.get("roughnessFactor"))
                    .and_then(Value::as_f64)
                    .map(|v| v as f32)
                    .unwrap_or(default_r)
                    .clamp(0., 1.);
                if let Some((tex_r, tex_m)) = rm_sample {
                    roughness = (roughness * tex_r).clamp(0.08, 1.0);
                    metallic = (metallic * tex_m).clamp(0.0, 1.0);
                }
                let emission = m
                    .get("emissiveFactor")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        let r = arr.first().and_then(Value::as_f64).unwrap_or(0.) as f32;
                        let g = arr.get(1).and_then(Value::as_f64).unwrap_or(0.) as f32;
                        let b = arr.get(2).and_then(Value::as_f64).unwrap_or(0.) as f32;
                        r.max(g).max(b).clamp(0., 1.)
                    })
                    .unwrap_or(0.);
                let opacity = if alpha_mode == "BLEND" { alpha.clamp(0., 1.) } else { 1.0 };
                let (normal_map, normal_scale) = if let Some(nt) = m.get("normalTexture") {
                    let scale = nt.get("scale").and_then(Value::as_f64).unwrap_or(1.0).clamp(0., 4.) as f32;
                    let tex = nt
                        .get("index")
                        .and_then(Value::as_u64)
                        .and_then(|ti| textures?.get(ti as usize))
                        .and_then(|t| t.get("source"))
                        .and_then(Value::as_u64)
                        .and_then(|si| {
                            normal_cache
                                .entry(si as usize)
                                .or_insert_with(|| decode_gltf_image(&doc, bin, si as usize))
                                .clone()
                        });
                    (tex, scale)
                } else {
                    (None, 1.0)
                };
                let ext = m.get("extensions");
                let unlit = ext.and_then(|e| e.get("KHR_materials_unlit")).is_some();
                let mut refl = Reflectance3d::default();
                let mut has_refl = false;
                if let Some(cc) = ext.and_then(|e| e.get("KHR_materials_clearcoat")) {
                    if let Some(v) = cc.get("clearcoatFactor").and_then(Value::as_f64) {
                        refl.clearcoat = (v as f32).clamp(0., 1.);
                        has_refl = true;
                    }
                    if let Some(v) = cc.get("clearcoatRoughnessFactor").and_then(Value::as_f64) {
                        refl.coat_roughness = (v as f32).clamp(0., 1.);
                        has_refl = true;
                    }
                }
                if let Some(sh) = ext.and_then(|e| e.get("KHR_materials_sheen")) {
                    if let Some(arr) = sh.get("sheenColorFactor").and_then(Value::as_array) {
                        let s = arr.iter().filter_map(Value::as_f64).fold(0.0_f64, f64::max) as f32;
                        refl.sheen = s.clamp(0., 1.);
                        has_refl = true;
                    }
                    if let Some(v) = sh.get("sheenRoughnessFactor").and_then(Value::as_f64) {
                        refl.sheen_roughness = (v as f32).clamp(0., 1.);
                        has_refl = true;
                    }
                }
                if let Some(an) = ext.and_then(|e| e.get("KHR_materials_anisotropy"))
                    && let Some(v) = an.get("anisotropyStrength").and_then(Value::as_f64)
                {
                    refl.anisotropy = (v as f32).clamp(0., 1.);
                    has_refl = true;
                }

                let has_any_pbr = has_metallic
                    || has_roughness
                    || rm_sample.is_some()
                    || emission > 0.
                    || opacity < 0.999
                    || normal_map.is_some()
                    || has_refl;
                let finish = has_any_pbr.then_some(Finish3d {
                    opacity,
                    metallic,
                    roughness,
                    emission,
                    normal_scale,
                    normal_map,
                });
                out.push(PartMaterial { finish, reflectance: has_refl.then_some(refl), unlit });
            } else {
                out.push(empty());
            }
        }
    }
    if out.len() != part_count {
        out.resize_with(part_count, empty);
    }
    out
}

fn apply_material(object: &mut Object3d, name: &str, mat: &PartMaterial) -> Result<()> {
    // Nova-generated models use a named set of finishes when no explicit glTF PBR overrides them.
    let named_finish = match name {
        "Nova Ceramic" => Some((0.18, 0.39, 0.)),
        "Nova Alloy" => Some((0.46, 0.41, 0.)),
        "Nova Crystal" => Some((0.41, 0.23, 0.14)),
        "Nova Lights" => Some((0., 0.57, 0.88)),
        "Nova Matte" => Some((0., 0.74, 0.)),
        _ => None,
    };
    if let Some((metallic, roughness, emission)) = named_finish {
        object.mesh = object
            .mesh
            .clone()
            .with_finish(Finish3d {
                metallic,
                roughness,
                emission,
                opacity: 1.,
                normal_scale: 1.,
                normal_map: None,
            })
            .map_err(anyhow::Error::msg)?;
    } else if let Some(mut finish) = mat.finish.clone() {
        if finish.normal_map.is_some() && object.mesh.uvs().is_none() {
            finish.normal_map = None;
        }
        object.mesh = object.mesh.clone().with_finish(finish).map_err(anyhow::Error::msg)?;
    }
    if let Some(refl) = mat.reflectance {
        object.mesh = object.mesh.clone().with_reflectance(refl).map_err(anyhow::Error::msg)?;
    }
    if mat.unlit
        && let Some(mut tex) = object.mesh.texture().cloned()
    {
        tex.unlit = true;
        object.mesh = object.mesh.clone().with_texture(tex).map_err(anyhow::Error::msg)?;
    }
    Ok(())
}

impl Imported {
    /// Resolve a clip by name (exact or case-insensitive) or numeric index.
    pub fn resolve_clip(&self, name: Option<&str>, index: Option<usize>) -> Option<usize> {
        if self.clip_metas.is_empty() {
            return None;
        }
        if let Some(q) = name {
            if let Some(c) = self.clip_metas.iter().find(|c| c.name == q) {
                return Some(c.index);
            }
            let lower = q.to_ascii_lowercase();
            if let Some(c) = self.clip_metas.iter().find(|c| c.name.to_ascii_lowercase() == lower) {
                return Some(c.index);
            }
        }
        index.filter(|&i| i < self.clip_metas.len()).or(Some(0))
    }

    /// Evaluate an animated skeletal or node-TRS pose at `seconds`, retaining full
    /// UVs, textures, PBR finishes, and reflectance properties.
    pub fn pose_clip(
        &self,
        clip_name: Option<&str>,
        clip_index: Option<usize>,
        seconds: f32,
        looping: bool,
    ) -> Result<Vec<Object3d>> {
        Ok(self.pose_clip_with_fit(self.fit, clip_name, clip_index, seconds, looping, false)?.0)
    }

    /// Evaluate an animated pose AND return the exact `adjusted_fit` matrix (including root-motion
    /// neutralization & foot grounding) so bone sockets match the rendered mesh 1:1.
    pub fn pose_clip_and_fit(
        &self,
        floor_mode: bool,
        clip_name: Option<&str>,
        clip_index: Option<usize>,
        seconds: f32,
        looping: bool,
        in_place: bool,
    ) -> Result<(Vec<Object3d>, Mat4)> {
        let fit = if floor_mode { self.floor_fit } else { self.fit };
        self.pose_clip_with_fit(fit, clip_name, clip_index, seconds, looping, in_place)
    }

    /// Compute the normalized `258`-unit socket transform of a named skeleton bone (e.g. `R_Hand`,
    /// `Spine02`) at the exact quantized frame of `(clip, seconds)` with `adjusted_fit` applied.
    pub fn bone_socket(
        &self,
        clip_name: Option<&str>,
        clip_index: Option<usize>,
        seconds: f32,
        looping: bool,
        adjusted_fit: Mat4,
        bone: &str,
    ) -> Option<Mat4> {
        let node = self.bone_rig.find_bone(bone)?;
        let ci = self.resolve_clip(clip_name, clip_index);
        let quantized_t = if let Some(idx) = ci {
            let t = if seconds.is_finite() { seconds } else { 0. };
            let dur = self.clip_metas.get(idx).map(|c| c.duration).unwrap_or(0.);
            let wrapped =
                if dur > 1e-4 { if looping { t.rem_euclid(dur) } else { t.clamp(0., dur) } } else { 0. };
            let hz = if dur > 8.0 { 15.0_f32 } else { 30.0_f32 };
            let bucket = (wrapped * hz).round() as u32;
            if dur > 1e-4 { (bucket as f32 / hz).min(dur) } else { 0. }
        } else {
            0.
        };
        let world = self.bone_rig.eval_node_world(ci, quantized_t, looping, node);
        Some(adjusted_fit * world)
    }

    fn pose_clip_with_fit(
        &self,
        fit: Mat4,
        clip_name: Option<&str>,
        clip_index: Option<usize>,
        seconds: f32,
        looping: bool,
        in_place: bool,
    ) -> Result<(Vec<Object3d>, Mat4)> {
        let floor_mode = fit == self.floor_fit;
        let Some(idx) = self.resolve_clip(clip_name, clip_index) else {
            return Ok((if floor_mode { self.floor_pieces.clone() } else { self.pieces.clone() }, fit));
        };
        let playback = if looping { Playback3d::Loop } else { Playback3d::Once };
        let t = if seconds.is_finite() { seconds } else { 0. };
        let dur = self.clip_metas.get(idx).map(|c| c.duration).unwrap_or(0.);
        let wrapped =
            if dur > 1e-4 { if looping { t.rem_euclid(dur) } else { t.clamp(0., dur) } } else { 0. };
        let hz = if dur > 8.0 { 15.0_f32 } else { 30.0_f32 };
        let bucket = (wrapped * hz).round() as u32;
        let key = (floor_mode, in_place, idx, bucket);
        if let Ok(cache) = self.pose_cache.lock()
            && let Some(hit) = cache.entries.get(&key)
        {
            return Ok((hit.objects.clone(), hit.adjusted_fit));
        }
        let quantized_t = if dur > 1e-4 { (bucket as f32 / hz).min(dur) } else { 0. };
        let (mut posed, adjusted_fit) = if in_place {
            let mut raw = self
                .model
                .pose(0, Mat4::IDENTITY, Some(idx), quantized_t, playback)
                .map_err(anyhow::Error::msg)?;
            let ([cx, cz], p_min_y, _) = measure_core_and_floor(&raw);
            let dx = self.rest_core_xz[0] - cx;
            let dz = self.rest_core_xz[1] - cz;
            let cname = self.clip_metas.get(idx).map(|c| c.name.to_ascii_lowercase()).unwrap_or_default();
            let airborne = cname.contains("jump")
                || cname.contains("fall")
                || cname.contains("fly")
                || cname.contains("glid")
                || cname.contains("swim")
                || cname.contains("air");
            let dy = if airborne {
                self.rest_min_y - p_min_y
            } else {
                // Keep subtle realistic stride bounce (<= 3.5% height) while preventing
                // feet from sinking into the ground or hovering off excessive root-Y drift.
                let lift = (p_min_y - self.rest_min_y).clamp(0.0, self.rest_height_span * 0.035);
                (self.rest_min_y + lift) - p_min_y
            };
            let adj = fit * Mat4::from_translation(Vec3::new(dx, dy, dz));
            for o in &mut raw {
                o.transform = adj * o.transform;
            }
            (raw, adj)
        } else {
            (self.model.pose(0, fit, Some(idx), quantized_t, playback).map_err(anyhow::Error::msg)?, fit)
        };
        for ((o, name), mat) in posed.iter_mut().zip(&self.names).zip(&self.materials) {
            apply_material(o, name, mat)?;
        }
        if let Ok(mut cache) = self.pose_cache.lock()
            && !cache.entries.contains_key(&key)
        {
            while cache.order.len() >= POSE_CACHE_MAX {
                if let Some(old) = cache.order.pop_front() {
                    cache.entries.remove(&old);
                }
            }
            cache.order.push_back(key);
            cache.entries.insert(key, PoseCacheEntry { objects: posed.clone(), adjusted_fit });
        }
        Ok((posed, adjusted_fit))
    }
}

pub fn load(bytes: &[u8]) -> Result<Imported> {
    let normalized = crate::gltf_normalize::normalize_glb(bytes).context(tr(
        "请使用自包含、未压缩的 GLB 或 glTF 2.0",
        "Use a self-contained, uncompressed GLB or glTF 2.0 file",
    ))?;
    let bytes = normalized.as_ref();
    let model = Model3d::from_bytes(bytes).map_err(anyhow::Error::msg).context(tr(
        "请使用自包含、未压缩的 GLB 或 glTF 2.0",
        "Use a self-contained, uncompressed GLB or glTF 2.0 file",
    ))?;
    let mut pieces =
        model.pose(0, Mat4::IDENTITY, None, 0., Playback3d::Once).map_err(anyhow::Error::msg)?;
    let mut low = Vec3::splat(f32::INFINITY);
    let mut high = -low;
    let mut triangles = 0;
    for o in &pieces {
        triangles += o.mesh.indices().len() / 3;
        ensure!(
            triangles <= 1_500_000,
            tr("请简化至 150 万个三角面以内", "Reduce the mesh to 1.5 million triangles or fewer")
        );
        for p in o.mesh.positions() {
            let point = o.transform.transform_point3((*p).into());
            ensure!(point.is_finite(), tr("模型包含无效坐标", "Invalid model coordinates"));
            low = low.min(point);
            high = high.max(point);
        }
    }
    let size = (high - low).max_element();
    ensure!(
        triangles > 0 && size.is_finite() && size > 1e-7,
        tr("空模型或尺寸无效", "Empty model or invalid size")
    );
    let (rest_core_xz, rest_min_y, rest_height_span) = measure_core_and_floor(&pieces);
    let fit = Mat4::from_scale(Vec3::splat(258. / size)) * Mat4::from_translation(-(low + high) * 0.5);
    let height_span = (high.y - low.y).max(size * 0.1).max(1e-4);
    let floor_fit = Mat4::from_scale(Vec3::splat(258. / height_span))
        * Mat4::from_translation(Vec3::new(-rest_core_xz[0], -low.y, -rest_core_xz[1]));
    let names: Vec<String> = model.part_names().map(str::to_owned).collect();
    let materials = extract_materials(bytes, pieces.len());
    let bone_rig = extract_bone_rig(bytes);
    let mut floor_pieces = pieces.clone();
    for ((o, name), mat) in pieces.iter_mut().zip(&names).zip(&materials) {
        o.transform = fit * o.transform;
        apply_material(o, name, mat)?;
    }
    for ((o, name), mat) in floor_pieces.iter_mut().zip(&names).zip(&materials) {
        o.transform = floor_fit * o.transform;
        apply_material(o, name, mat)?;
    }
    let clip_metas = model
        .clips()
        .iter()
        .enumerate()
        .map(|(index, c)| ClipMeta {
            index,
            name: if c.name.is_empty() { format!("clip_{index}") } else { c.name.clone() },
            duration: c.duration,
        })
        .collect::<Vec<_>>();
    let joints = model.joint_count();
    let textured_parts = pieces.iter().filter(|p| p.mesh.texture().is_some()).count();
    let pbr_parts = pieces.iter().filter(|p| p.mesh.finish().is_some()).count();
    let normal_mapped_parts =
        pieces.iter().filter(|p| p.mesh.finish().is_some_and(|f| f.normal_map.is_some())).count();
    Ok(Imported {
        clips: clip_metas.len(),
        clip_metas,
        joints,
        textured_parts,
        pbr_parts,
        normal_mapped_parts,
        model,
        fit,
        floor_fit,
        pieces,
        floor_pieces,
        swimming: Default::default(),
        pose_cache: Mutex::new(PoseCache::default()),
        triangles,
        names,
        materials,
        bone_rig,
        rest_core_xz,
        rest_min_y,
        rest_height_span,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Build a minimal self-contained GLB with a 2-joint skeleton, a looping animation
    /// clip ("Wave"), a real PNG albedo texture, UVs, and metallic/roughness PBR.
    pub(crate) fn animated_pbr_textured_glb() -> Vec<u8> {
        let mut png = Vec::new();
        {
            let img = image::RgbaImage::from_fn(4, 4, |x, y| {
                if (x + y) % 2 == 0 {
                    image::Rgba([240, 80, 40, 255])
                } else {
                    image::Rgba([40, 180, 255, 255])
                }
            });
            img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        }
        let mut bin = Vec::new();
        let pad4 = |b: &mut Vec<u8>| {
            while !b.len().is_multiple_of(4) {
                b.push(0);
            }
        };

        // 0: positions (3 vertices)
        let pos_off = bin.len();
        for p in [[-0.5_f32, 0.0, 0.0], [0.5, 0.0, 0.0], [0.0, 1.0, 0.0]] {
            for v in p {
                bin.extend_from_slice(&v.to_le_bytes());
            }
        }
        let pos_len = bin.len() - pos_off;

        // 1: normals
        let norm_off = bin.len();
        for _ in 0..3 {
            for v in [0.0_f32, 0.0, 1.0] {
                bin.extend_from_slice(&v.to_le_bytes());
            }
        }
        let norm_len = bin.len() - norm_off;

        // 2: UVs
        let uv_off = bin.len();
        for uv in [[0.0_f32, 0.0], [1.0, 0.0], [0.5, 1.0]] {
            for v in uv {
                bin.extend_from_slice(&v.to_le_bytes());
            }
        }
        let uv_len = bin.len() - uv_off;

        // 3: JOINTS_0 (u8x4)
        let joints_off = bin.len();
        bin.extend_from_slice(&[0u8, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
        let joints_len = bin.len() - joints_off;

        // 4: WEIGHTS_0 (f32x4)
        let weights_off = bin.len();
        for _ in 0..3 {
            for v in [1.0_f32, 0.0, 0.0, 0.0] {
                bin.extend_from_slice(&v.to_le_bytes());
            }
        }
        let weights_len = bin.len() - weights_off;

        // 5: indices (u16)
        let idx_off = bin.len();
        for i in [0u16, 1, 2] {
            bin.extend_from_slice(&i.to_le_bytes());
        }
        let idx_len = bin.len() - idx_off;
        pad4(&mut bin);

        // 6: inverse bind matrices (2 x Mat4 identity)
        let ibm_off = bin.len();
        for _ in 0..2 {
            for v in Mat4::IDENTITY.to_cols_array() {
                bin.extend_from_slice(&v.to_le_bytes());
            }
        }
        let ibm_len = bin.len() - ibm_off;

        // 7: animation times [0.0, 1.0]
        let t_off = bin.len();
        for v in [0.0_f32, 1.0] {
            bin.extend_from_slice(&v.to_le_bytes());
        }
        let t_len = bin.len() - t_off;

        // 8: animation translations for joint 1 ([0,0,0] -> [0,1,0])
        let tr_off = bin.len();
        for p in [[0.0_f32, 0.0, 0.0], [0.0, 1.0, 0.0]] {
            for v in p {
                bin.extend_from_slice(&v.to_le_bytes());
            }
        }
        let tr_len = bin.len() - tr_off;

        // 9: PNG texture bytes
        let png_off = bin.len();
        bin.extend_from_slice(&png);
        let png_len = png.len();
        pad4(&mut bin);

        let gltf = serde_json::json!({
            "asset": {"version": "2.0"},
            "scene": 0,
            "scenes": [{"nodes": [0, 1]}],
            "nodes": [
                {"name": "MeshNode", "mesh": 0, "skin": 0},
                {"name": "RootJoint", "children": [2]},
                {"name": "TipJoint", "translation": [0.0, 0.0, 0.0]}
            ],
            "skins": [{"joints": [1, 2], "inverseBindMatrices": 6}],
            "animations": [{
                "name": "Wave",
                "channels": [{"sampler": 0, "target": {"node": 2, "path": "translation"}}],
                "samplers": [{"input": 7, "interpolation": "LINEAR", "output": 8}]
            }],
            "images": [{"bufferView": 9, "mimeType": "image/png"}],
            "textures": [{"source": 0}],
            "materials": [{
                "name": "AlloyHull",
                "pbrMetallicRoughness": {
                    "baseColorTexture": {"index": 0},
                    "metallicFactor": 0.85,
                    "roughnessFactor": 0.25
                },
                "emissiveFactor": [0.2, 0.4, 0.6]
            }],
            "meshes": [{
                "primitives": [{
                    "attributes": {
                        "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2, "JOINTS_0": 3, "WEIGHTS_0": 4
                    },
                    "indices": 5,
                    "material": 0
                }]
            }],
            "buffers": [{"byteLength": bin.len()}],
            "bufferViews": [
                {"buffer": 0, "byteOffset": pos_off, "byteLength": pos_len},
                {"buffer": 0, "byteOffset": norm_off, "byteLength": norm_len},
                {"buffer": 0, "byteOffset": uv_off, "byteLength": uv_len},
                {"buffer": 0, "byteOffset": joints_off, "byteLength": joints_len},
                {"buffer": 0, "byteOffset": weights_off, "byteLength": weights_len},
                {"buffer": 0, "byteOffset": idx_off, "byteLength": idx_len},
                {"buffer": 0, "byteOffset": ibm_off, "byteLength": ibm_len},
                {"buffer": 0, "byteOffset": t_off, "byteLength": t_len},
                {"buffer": 0, "byteOffset": tr_off, "byteLength": tr_len},
                {"buffer": 0, "byteOffset": png_off, "byteLength": png_len}
            ],
            "accessors": [
                {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [-0.5, 0.0, 0.0], "max": [0.5, 1.0, 0.0]},
                {"bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3"},
                {"bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC2"},
                {"bufferView": 3, "componentType": 5121, "count": 3, "type": "VEC4"},
                {"bufferView": 4, "componentType": 5126, "count": 3, "type": "VEC4"},
                {"bufferView": 5, "componentType": 5123, "count": 3, "type": "SCALAR"},
                {"bufferView": 6, "componentType": 5126, "count": 2, "type": "MAT4"},
                {"bufferView": 7, "componentType": 5126, "count": 2, "type": "SCALAR", "min": [0.0], "max": [1.0]},
                {"bufferView": 8, "componentType": 5126, "count": 2, "type": "VEC3"}
            ]
        });
        let mut json_bytes = serde_json::to_vec(&gltf).unwrap();
        while !json_bytes.len().is_multiple_of(4) {
            json_bytes.push(b' ');
        }
        let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
        let mut glb = Vec::with_capacity(total_len);
        glb.extend_from_slice(b"glTF");
        glb.extend_from_slice(&2u32.to_le_bytes());
        glb.extend_from_slice(&(total_len as u32).to_le_bytes());
        glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
        glb.extend_from_slice(b"JSON");
        glb.extend_from_slice(&json_bytes);
        glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        glb.extend_from_slice(b"BIN\0");
        glb.extend_from_slice(&bin);
        glb
    }

    #[test]
    fn preserves_textures_pbr_skeleton_and_named_clip_animation() -> Result<()> {
        let glb = animated_pbr_textured_glb();
        let imp = load(&glb)?;
        assert_eq!(imp.clips, 1);
        assert_eq!(imp.clip_metas[0].name, "Wave");
        assert_eq!(imp.joints, 2);
        assert_eq!(imp.textured_parts, 1);
        assert_eq!(imp.pbr_parts, 1);
        let finish = imp.pieces[0].mesh.finish().expect("PBR finish preserved");
        assert!((finish.metallic - 0.85).abs() < 1e-4);
        assert!((finish.roughness - 0.25).abs() < 1e-4);
        assert!((finish.emission - 0.6).abs() < 1e-4);
        assert!(imp.pieces[0].mesh.texture().is_some());

        // Evaluate the "Wave" skeletal animation at t=0.5s: vertex 2 (bound to TipJoint) moves up!
        let rest_top = imp.pieces[0].mesh.positions()[2][1];
        let posed = imp.pose_clip(Some("Wave"), None, 0.5, true)?;
        let anim_top = posed[0].mesh.positions()[2][1];
        assert!((anim_top - rest_top - 0.5).abs() < 1e-3, "rest={rest_top} anim={anim_top}");
        assert!(posed[0].mesh.texture().is_some());
        assert!(posed[0].mesh.finish().is_some());

        // Floor in-place pose grounds the lowest vertex cleanly and supports pose blending.
        let (floor_0, _) = imp.pose_clip_and_fit(true, Some("Wave"), None, 0.0, true, true)?;
        let (floor_5, fit_5) = imp.pose_clip_and_fit(true, Some("Wave"), None, 0.5, true, true)?;
        let blended = blend_poses(&floor_0, &floor_5, 0.5)?;
        assert_eq!(blended.len(), floor_5.len());
        let min_y_5 = floor_5[0]
            .mesh
            .positions()
            .iter()
            .map(|p| floor_5[0].transform.transform_point3((*p).into()).y)
            .fold(f32::INFINITY, f32::min);
        assert!(min_y_5.abs() < 10.0, "floor pose should stay grounded near y=0, got {min_y_5}");
        let sock = imp.bone_socket(Some("Wave"), None, 0.5, true, fit_5, "TipJoint");
        assert!(sock.is_some(), "named bone socket should resolve TipJoint");
        Ok(())
    }
}
