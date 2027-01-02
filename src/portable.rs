//! Resolve only the assets a game actually uses, retaining shared geometry for portable targets.
use crate::i18n::tr;
use crate::{
    battle::{self, Rules},
    library::Library,
    package,
};
use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use jian_ui::scene3d::{Object3d, Vec3};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub enum Content {
    Picture(Vec<u8>),
    Model(Vec<Object3d>),
}
pub struct Scene<'a> {
    pub title: &'a str,
    pub script: Option<&'a Rules>,
    pub rows: Vec<[i32; 10]>,
    pub solution: Vec<usize>,
    pub files: Vec<(String, Content)>,
    pub refs: Vec<usize>,
    pub flat: bool,
}
impl<'a> Scene<'a> {
    pub(crate) fn load(lib: &Library, title: &'a str, script: Option<&'a Rules>) -> Result<Self> {
        let flat = crate::design::flat(lib);
        let mut scene =
            Self { title, script, files: vec![], refs: vec![], flat, rows: vec![], solution: vec![] };
        let mut keys = vec![];
        let mut append =
            |name: &str, file: &str, image: bool, enemy: bool, background: bool| -> Result<()> {
                let key = (file.to_owned(), file.is_empty() && enemy, background);
                if let Some(n) = keys.iter().position(|k| *k == key) {
                    scene.refs.push(n);
                    return Ok(());
                }
                let asset = if image {
                    let bytes = if !file.is_empty() {
                        fs::read(lib.path(file)?)?
                    } else if background {
                        include_bytes!("../assets/arena.png").to_vec()
                    } else {
                        battle::sprite(enemy).to_vec()
                    };
                    jian_ui::scene3d::decode_texture(&bytes).map_err(anyhow::Error::msg)?;
                    Content::Picture(bytes)
                } else {
                    let objects = if crate::imported::external(file) {
                        crate::imported::load(&fs::read(lib.path(file)?)?)?.pieces
                    } else {
                        op_editor_ui::widgets::model3d::scene(&battle::actor(lib, file, enemy)?, 1., 0.)
                            .objects
                    };
                    ensure!(
                        !objects.is_empty(),
                        tr_format!("模型 {0} 没有可见部件", "Model {0} has no visible parts", name)
                    );
                    Content::Model(objects)
                };
                scene.refs.push(keys.len());
                keys.push(key);
                scene.files.push((name.to_owned(), asset));
                Ok(())
            };
        if let Some(r) = script {
            let graph = r.compile()?;
            ensure!(!graph.path.is_empty(), tr("当前关卡无法通关", "This battle has no winning path"));
            scene.solution = graph.path;
            scene.rows = graph.rows;
            append(tr("背景", "Background"), &r.background, true, false, true)?;
            append(&r.hero, if flat { &r.sprite } else { &r.model }, flat, false, false)?;
            for e in &r.waves {
                append(&e.name, if flat { &e.sprite } else { &e.model }, flat, true, false)?;
            }
        } else {
            for item in lib.list()? {
                append(&item.name, &item.file, item.image, false, false)?
            }
        }
        Ok(scene)
    }
}
pub fn build(
    lib: &Library,
    dir: &Path,
    target: &str,
    title: &str,
    bundle: &str,
    script: Option<&Rules>,
    appid: Option<&str>,
) -> Result<Value> {
    let scene = Scene::load(lib, title, script)?;
    let (result, folder) = match target {
        "windows" | "linux" => (crate::native_export::build(&scene, dir, target == "linux")?, None),
        "wechat" | "web" => {
            let (path, folder) = javascript(&scene, dir, target == "wechat", appid)?;
            (path, Some(folder))
        }
        _ => anyhow::bail!(tr("未知平台", "Unknown platform")),
    };
    let info = json!({"path":result,"folder":folder,"name":title,"target":target,"bundle":bundle,"assets":scene.files.len(),
        "battle":script.is_some(),"dimension":if scene.flat{"2D"}else{"3D"},"signing":if target=="windows"{"unsigned"}else{"none"},
        "bytes":result.metadata()?.len()});
    fs::write(dir.join("build.json"), serde_json::to_vec_pretty(&info)?)?;
    Ok(info)
}

pub(crate) struct RichPools {
    pub shapes: Vec<Vec<u8>>,
    pub uvs: Vec<Vec<u8>>,
    pub textures: Vec<(usize, Vec<u8>)>,
}

impl RichPools {
    pub(crate) fn new() -> Self {
        Self { shapes: vec![], uvs: vec![], textures: vec![] }
    }
}

fn encode_texture_png(tex: &jian_ui::scene3d::Texture3d) -> Result<Vec<u8>> {
    let [w, h] = tex.size();
    let img = image::RgbaImage::from_raw(w, h, tex.pixels().to_vec())
        .ok_or_else(|| anyhow::anyhow!("Invalid texture dimensions"))?;
    let mut buf = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)?;
    Ok(buf)
}

fn pack_shape_bytes(
    mesh: &jian_ui::scene3d::Mesh3d,
    transform: jian_ui::scene3d::Mat4,
    bake_texture_into_vc: bool,
    min: &mut Vec3,
    max: &mut Vec3,
) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let count = mesh.positions().len();
    bytes.extend((count as u32).to_le_bytes());
    for (i, xyz) in mesh.positions().iter().enumerate() {
        let p = transform.transform_point3((*xyz).into());
        *min = min.min(p);
        *max = max.max(p);
        for x in xyz {
            bytes.extend(x.to_le_bytes());
        }
        let normal = mesh.normals().map_or([0., 1., 0.], |norm| norm[i]);
        for v in normal {
            bytes.push((v.clamp(-1., 1.) * 127.).round() as i8 as u8);
        }
        let color = if bake_texture_into_vc {
            package::vertex_color(mesh, i)
        } else if let Some(c) = mesh.colors().and_then(|a| a.get(i)) {
            Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32) / 255.
        } else {
            Vec3::ONE
        };
        for v in color.to_array() {
            bytes.push((v.clamp(0., 1.) * 255.).round() as u8);
        }
        bytes.extend([0u8; 2]);
    }
    for &i in mesh.indices() {
        if count > 65535 {
            bytes.extend(i.to_le_bytes());
        } else {
            bytes.extend((i as u16).to_le_bytes());
        }
    }
    Ok(bytes)
}

fn intern_bytes(pool: &mut Vec<Vec<u8>>, bytes: Vec<u8>) -> usize {
    match pool.iter().position(|b| *b == bytes) {
        Some(i) => i,
        None => {
            pool.push(bytes);
            pool.len() - 1
        }
    }
}

/// Rich v2-compatible mesh packing: keeps v1 20-byte vertex/index buffers untouched
/// while optionally attaching UV buffers, deduplicated albedo textures, and PBR finish.
pub(crate) fn compact_rich(objects: &[Object3d], pools: &mut RichPools) -> Result<Value> {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = -min;
    let mut pieces = vec![];
    let mut n = 0usize;
    let round6 = |v: &[f32]| v.iter().map(|x| (*x as f64 * 1e6).round() / 1e6).collect::<Vec<_>>();
    for obj in objects {
        let mesh = &obj.mesh;
        n += mesh.positions().len();
        ensure!(n < 4_000_000, tr("场景过大", "Scene too large"));
        let has_uv_tex = mesh.texture().is_some() && mesh.uvs().is_some();
        let bytes = pack_shape_bytes(mesh, obj.transform, !has_uv_tex, &mut min, &mut max)?;
        let id = intern_bytes(&mut pools.shapes, bytes);
        let norm = obj.transform.inverse().transpose();
        ensure!(norm.is_finite(), tr("模型变换无效", "Invalid model transform"));

        let mut extra = serde_json::Map::new();
        if has_uv_tex && let (Some(tex), Some(uvs)) = (mesh.texture(), mesh.uvs()) {
            let alloc_id = tex.allocation_id();
            let tex_id = match pools.textures.iter().position(|(a, _)| *a == alloc_id) {
                Some(idx) => idx,
                None => {
                    let png = encode_texture_png(tex)?;
                    pools.textures.push((alloc_id, png));
                    pools.textures.len() - 1
                }
            };
            let mut uv_bytes = Vec::with_capacity(uvs.len() * 8);
            for uv in uvs {
                uv_bytes.extend_from_slice(&uv[0].to_le_bytes());
                uv_bytes.extend_from_slice(&uv[1].to_le_bytes());
            }
            let uv_id = intern_bytes(&mut pools.uvs, uv_bytes);
            extra.insert("tex".into(), json!(tex_id));
            extra.insert("uv".into(), json!(uv_id));
        }
        if let Some(f) = mesh.finish() {
            extra.insert("pbr".into(), json!(round6(&[f.metallic, f.roughness, f.emission, f.opacity])));
        }
        if extra.is_empty() {
            pieces.push(json!([
                id,
                round6(&obj.transform.to_cols_array()),
                round6(&norm.to_cols_array()),
                round6(&[obj.color.r, obj.color.g, obj.color.b])
            ]));
        } else {
            pieces.push(json!([
                id,
                round6(&obj.transform.to_cols_array()),
                round6(&norm.to_cols_array()),
                round6(&[obj.color.r, obj.color.g, obj.color.b]),
                Value::Object(extra)
            ]));
        }
    }
    Ok(json!({
        "center": ((min + max) * 0.5).to_array(),
        "radius": (max - min).max_element().max(0.01) * 0.5,
        "parts": pieces
    }))
}

/// Bake imported GLB animation clips for portable Web/WeChat playback without
/// shipping a full glTF parser or skinning engine in JS.
pub(crate) fn bake_anims(imp: &crate::imported::Imported, pools: &mut RichPools) -> Result<Value> {
    if imp.clip_metas.is_empty() {
        return Ok(Value::Null);
    }
    let total_verts: usize = imp.pieces.iter().map(|p| p.mesh.positions().len()).sum();
    let bake_skin = imp.joints > 0 && total_verts <= 4096;
    let round4 = |v: &[f32]| v.iter().map(|x| (*x as f64 * 1e4).round() / 1e4).collect::<Vec<_>>();
    let mut anims = Vec::new();
    for clip in imp.clip_metas.iter().take(8) {
        let samples = if clip.duration <= 0.001 { 1usize } else { 12usize };
        let mut frames = Vec::with_capacity(samples);
        let mut shape_frames: Vec<Vec<usize>> = Vec::new();
        for s in 0..samples {
            let t = if samples == 1 { 0. } else { clip.duration * (s as f32 / (samples - 1) as f32) };
            let posed = imp.pose_clip(None, Some(clip.index), t, false)?;
            let mats: Vec<_> = posed.iter().map(|o| round4(&o.transform.to_cols_array())).collect();
            frames.push(mats);
            if bake_skin {
                let pool_bytes: usize = pools.shapes.iter().map(Vec::len).sum();
                if pool_bytes < 1_200_000 {
                    let mut ids = Vec::with_capacity(posed.len());
                    let mut min = Vec3::splat(f32::INFINITY);
                    let mut max = -min;
                    for o in &posed {
                        let has_uv_tex = o.mesh.texture().is_some() && o.mesh.uvs().is_some();
                        let b = pack_shape_bytes(&o.mesh, o.transform, !has_uv_tex, &mut min, &mut max)?;
                        ids.push(intern_bytes(&mut pools.shapes, b));
                    }
                    shape_frames.push(ids);
                }
            }
        }
        let mut entry = json!({
            "name": clip.name,
            "duration": (clip.duration as f64 * 1e4).round() / 1e4,
            "frames": frames
        });
        if shape_frames.len() == samples {
            entry["shapes"] = json!(shape_frames);
        }
        anims.push(entry);
    }
    Ok(json!(anims))
}

// Shapes are shared across all actors. Store each local vertex buffer once, then
// instance it using the original transform, inverse transpose and material per part.
pub(crate) fn compact(objects: &[Object3d], pool: &mut Vec<Vec<u8>>) -> Result<Value> {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = -min;
    let mut pieces = vec![];
    let mut n = 0;
    for obj in objects {
        let mesh = &obj.mesh;
        let mut bytes = Vec::new();
        let count = mesh.positions().len();
        n += count;
        ensure!(n < 4_000_000, tr("场景过大", "Scene too large"));
        bytes.extend((count as u32).to_le_bytes());
        for (i, xyz) in mesh.positions().iter().enumerate() {
            let p = obj.transform.transform_point3((*xyz).into());
            min = min.min(p);
            max = max.max(p);
            for x in xyz {
                bytes.extend(x.to_le_bytes())
            }
            let normal = mesh.normals().map_or([0., 1., 0.], |norm| norm[i]);
            for v in normal {
                bytes.push((v.clamp(-1., 1.) * 127.).round() as i8 as u8)
            }
            let color = package::vertex_color(mesh, i);
            for v in color.to_array() {
                bytes.push((v.clamp(0., 1.) * 255.).round() as u8)
            }
            bytes.extend([0u8; 2]);
        }
        for &i in mesh.indices() {
            if count > 65535 {
                bytes.extend(i.to_le_bytes())
            } else {
                bytes.extend((i as u16).to_le_bytes())
            }
        }
        let id = match pool.iter().position(|b| *b == bytes) {
            Some(i) => i,
            None => {
                pool.push(bytes);
                pool.len() - 1
            }
        };
        let norm = obj.transform.inverse().transpose();
        ensure!(norm.is_finite(), tr("模型变换无效", "Invalid model transform"));
        let values = |v: &[f32]| v.iter().map(|x| (*x as f64 * 1e6).round() / 1e6).collect::<Vec<_>>();
        pieces.push(json!([
            id,
            values(&obj.transform.to_cols_array()),
            values(&norm.to_cols_array()),
            values(&[obj.color.r, obj.color.g, obj.color.b])
        ]));
    }
    Ok(
        json!({"center":((min+max)*0.5).to_array(),"radius":(max-min).max_element().max(0.01)*0.5,"parts":pieces}),
    )
}
pub(crate) fn photo(src: &[u8], mini: bool, background: bool, dim: u32) -> Result<(String, Vec<u8>)> {
    if !mini {
        return Ok((
            match image::guess_format(src)? {
                image::ImageFormat::Png => "png",
                image::ImageFormat::Jpeg => "jpeg",
                image::ImageFormat::WebP => "webp",
                _ => anyhow::bail!(tr("图片格式不支持", "Unsupported image format")),
            }
            .into(),
            src.to_vec(),
        ));
    }
    let raw = image::load_from_memory(src)?;
    let transparent = raw.color().has_alpha() && raw.to_rgba8().pixels().any(|p| p[3] != 255);
    let size = if background { dim * 2 } else { dim };
    let bitmap = if raw.width().max(raw.height()) > size { raw.thumbnail(size, size) } else { raw };
    let mut buf = vec![];
    if transparent {
        bitmap.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)?;
        Ok(("png".into(), buf))
    } else {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 85).encode_image(&bitmap.to_rgb8())?;
        Ok(("jpg".into(), buf))
    }
}
fn javascript(scene: &Scene, dir: &Path, mini: bool, appid: Option<&str>) -> Result<(PathBuf, PathBuf)> {
    let base = if mini { "WeChat" } else { "Web" };
    let folder = dir.join(base);
    fs::create_dir_all(&folder)?;
    let mut pool = vec![];
    let mut files = vec![];
    for (name, asset) in &scene.files {
        let data = match asset {
            Content::Model(m) => compact(m, &mut pool)?,
            _ => json!({}),
        };
        files.push(json!({"name":name,"mesh":data}));
    }
    let shapes: Vec<_> = pool.iter().map(|b| STANDARD.encode(b)).collect();
    let mut data =
        json!({"title":scene.title,"rules":scene.script,"refs":scene.refs,"files":files,"shapes":shapes});
    fs::write(
        folder.join("runtime.js"),
        crate::export_i18n::template(include_str!("../native/runtime.js")),
    )?;
    if mini {
        let appid = appid
            .map(String::from)
            .or_else(|| std::env::var("OP_NOVA_WECHAT_APPID").ok())
            .or_else(|| std::env::var("FORGE_WECHAT_APPID").ok())
            .unwrap_or_default();
        ensure!(
            appid.is_empty()
                || (appid.starts_with("wx")
                    && appid.len() == 18
                    && appid[2..].chars().all(|c| c.is_ascii_hexdigit())),
            tr("微信 AppID 格式无效", "Invalid WeChat AppID")
        );
        fs::write(
            folder.join("project.config.json"),
            serde_json::to_vec_pretty(&json!({
                "appid":appid,"projectname":"OP-Nova","compileType":"miniprogram","miniprogramRoot":"./",
                "setting":{"es6":true,"minified":true,"urlCheck":true,"postcss":true,"enhance":true}
            }))?,
        )?;
        fs::write(folder.join("app.js"), "App({})\n")?;
        fs::write(
            folder.join("app.json"),
            serde_json::to_vec_pretty(&json!({"pages":["pages/play/play"],
                "window":{"navigationBarTitleText":scene.title,"navigationBarTextStyle":"white","navigationBarBackgroundColor":"#0b0e1d","backgroundColor":"#0b0e1d"},"style":"v2"
            }))?,
        )?;
        let page = folder.join("pages/play");
        fs::create_dir_all(&page)?;
        fs::write(
            page.join("play.js"),
            crate::export_i18n::template(include_str!("../native/wechat/play.js")),
        )?;
        fs::write(page.join("play.json"), r#"{"disableScroll":true}"#)?;
        fs::write(
            page.join("play.wxml"),
            crate::export_i18n::template(include_str!("../native/wechat/play.wxml")),
        )?;
        fs::write(page.join("play.wxss"), include_str!("../native/wechat/play.wxss"))?;
    } else {
        fs::write(
            folder.join("index.html"),
            crate::export_i18n::template(include_str!("../native/browser/index.html")),
        )?;
        fs::write(folder.join("screen.css"), include_str!("../native/browser/screen.css"))?;
        fs::write(
            folder.join("play.js"),
            crate::export_i18n::template(include_str!("../native/browser/play.js")),
        )?;
    }
    let mut size = 0;
    for dim in [624, 480, 344, 256] {
        size = 0;
        for (i, (_, asset)) in scene.files.iter().enumerate() {
            if let Content::Picture(bytes) = asset {
                let (ext, pixels) = photo(bytes, mini, i == 0 && scene.script.is_some(), dim)?;
                let url = if mini {
                    let name = format!("img{i}.{ext}");
                    fs::write(folder.join(&name), &pixels)?;
                    size += pixels.len();
                    format!("/{name}")
                } else {
                    format!("data:image/{ext};base64,{}", STANDARD.encode(pixels))
                };
                data["files"][i]["url"] = json!(url);
            }
        }
        let prefix = if mini { "module.exports=" } else { "window.OP_PROJECT=" };
        let script = format!(
            "{prefix}{};\n",
            serde_json::to_string(&data)?.replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029")
        );
        size += script.len();
        fs::write(folder.join("project.js"), script)?;
        if !mini || size < 1_850_000 {
            break;
        }
    }
    ensure!(
        !mini || size < 1_850_000,
        tr_format!(
            "小程序数据约 {0} MiB，超过工坊的单包预算。请精简网格或减少大图。",
            "Mini Program exceeds the package budget at {0} MiB. Simplify meshes or reduce image sizes.",
            format_args!("{:.2}", size as f64 / 1048576.)
        )
    );
    let zip = dir.join(format!("{base}.zip"));
    crate::platform::zip_tree(&folder, &zip)?;
    Ok((zip, folder))
}
