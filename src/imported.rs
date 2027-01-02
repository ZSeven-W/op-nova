//! Project-contained glTF/GLB assets retain their original geometry, textures,
//! PBR materials (metallic, roughness, emission, opacity, normal maps, clearcoat,
//! sheen, anisotropy), skeletons, and named animation clips.
use crate::i18n::tr;
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use jian_ui::scene3d::{
    Finish3d, Mat4, Model3d, Object3d, Playback3d, Reflectance3d, Texture3d, Vec3, decode_texture,
};
use serde::Serialize;
use serde_json::Value;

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
    pub pieces: Vec<Object3d>,
    pub names: Vec<String>,
    pub triangles: usize,
    pub clips: usize,
    pub clip_metas: Vec<ClipMeta>,
    pub joints: usize,
    pub textured_parts: usize,
    pub pbr_parts: usize,
    pub normal_mapped_parts: usize,
    materials: Vec<PartMaterial>,
    pub swimming: std::sync::OnceLock<Vec<Object3d>>,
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

fn decode_gltf_image(doc: &Value, bin: Option<&[u8]>, image_idx: usize) -> Option<Texture3d> {
    let img = doc.get("images")?.as_array()?.get(image_idx)?;
    let raw: Vec<u8> = if let Some(view_idx) = img.get("bufferView").and_then(Value::as_u64) {
        let view = doc.get("bufferViews")?.as_array()?.get(view_idx as usize)?;
        let offset = view.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let len = view.get("byteLength")?.as_u64()? as usize;
        let buf_idx = view.get("buffer").and_then(Value::as_u64).unwrap_or(0) as usize;
        if buf_idx == 0
            && let Some(b) = bin
        {
            b.get(offset..offset.checked_add(len)?)?.to_vec()
        } else {
            let uri = doc.get("buffers")?.as_array()?.get(buf_idx)?.get("uri")?.as_str()?;
            let data = uri.strip_prefix("data:")?.split_once(',')?.1;
            let decoded = STANDARD.decode(data).ok()?;
            decoded.get(offset..offset.checked_add(len)?)?.to_vec()
        }
    } else if let Some(uri) = img.get("uri").and_then(Value::as_str) {
        let (prefix, content) = uri.strip_prefix("data:")?.split_once(',')?;
        if !prefix.ends_with(";base64") {
            return None;
        }
        STANDARD.decode(content).ok()?
    } else {
        return None;
    };
    Texture3d::streamed(raw, decode_texture).ok()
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
                let metallic = pbr
                    .and_then(|p| p.get("metallicFactor"))
                    .and_then(Value::as_f64)
                    .map(|v| v as f32)
                    .unwrap_or(if pbr.is_some() { 0.0 } else { 0.0 })
                    .clamp(0., 1.);
                let roughness = pbr
                    .and_then(|p| p.get("roughnessFactor"))
                    .and_then(Value::as_f64)
                    .map(|v| v as f32)
                    .unwrap_or(0.75)
                    .clamp(0., 1.);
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
        let Some(idx) = self.resolve_clip(clip_name, clip_index) else {
            return Ok(self.pieces.clone());
        };
        let playback = if looping { Playback3d::Loop } else { Playback3d::Once };
        let t = if seconds.is_finite() { seconds } else { 0. };
        let mut posed = self.model.pose(0, self.fit, Some(idx), t, playback).map_err(anyhow::Error::msg)?;
        for ((o, name), mat) in posed.iter_mut().zip(&self.names).zip(&self.materials) {
            apply_material(o, name, mat)?;
        }
        Ok(posed)
    }
}

pub fn load(bytes: &[u8]) -> Result<Imported> {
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
    let fit = Mat4::from_scale(Vec3::splat(258. / size)) * Mat4::from_translation(-(low + high) * 0.5);
    let names: Vec<String> = model.part_names().map(str::to_owned).collect();
    let materials = extract_materials(bytes, pieces.len());
    for ((o, name), mat) in pieces.iter_mut().zip(&names).zip(&materials) {
        o.transform = fit * o.transform;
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
        pieces,
        swimming: Default::default(),
        triangles,
        names,
        materials,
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
            while b.len() % 4 != 0 {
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
        while json_bytes.len() % 4 != 0 {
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
        Ok(())
    }
}
