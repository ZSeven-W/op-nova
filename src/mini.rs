//! Build self-contained canvas games. Assets are addressed by role, never by an
//! author-supplied destination path. Do not copy the workspace into the ZIP.
use crate::{
    battle, design,
    library::{Library, stamp},
    play::Game,
    portable::{self, Content},
};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{fs, path::Path};

enum MiniAsset {
    Picture(Vec<u8>),
    Model(Vec<jian_ui::scene3d::Object3d>),
    Imported(std::sync::Arc<crate::imported::Imported>),
}

struct Assets {
    files: Vec<MiniAsset>,
    roles: std::collections::BTreeMap<String, usize>,
    refs: Vec<usize>,
    imported: std::collections::BTreeSet<usize>,
}

fn assets(
    lib: &Library,
    game: &Game,
    plan: Option<&design::Plan>,
    draft: Option<&crate::trial::Draft>,
) -> Result<Assets> {
    if let Game::Battle { rules } = game {
        let scene = portable::Scene::load(lib, &rules.title, Some(rules))?;
        return Ok(Assets {
            files: scene
                .files
                .into_iter()
                .map(|(_, v)| match v {
                    Content::Picture(b) => MiniAsset::Picture(b),
                    Content::Model(m) => MiniAsset::Model(m),
                })
                .collect(),
            roles: Default::default(),
            refs: scene.refs,
            imported: Default::default(),
        });
    }
    let mut out =
        Assets { files: vec![], roles: Default::default(), refs: vec![], imported: Default::default() };
    let entries = lib.list()?;
    let mut seen = std::collections::BTreeMap::new();
    let art = match draft {
        Some(d) => d.art.clone(),
        None => crate::project::art(lib)?,
    };
    for (role, file) in art {
        if role.is_empty() || !plan.is_some_and(|p| p.tasks.iter().any(|t| crate::project::role(t) == role))
        {
            continue;
        }
        let entry = entries
            .iter()
            .find(|e| e.file == file)
            .context(crate::i18n::tr("项目引用的素材缺失", "A project asset is missing"))?;
        let id = if let Some(id) = seen.get(&file) {
            *id
        } else {
            let bytes = fs::read(lib.path(&file)?)?;
            let asset = if entry.image {
                MiniAsset::Picture(bytes)
            } else if crate::imported::external(&file) {
                MiniAsset::Imported(std::sync::Arc::new(crate::imported::load(&bytes)?))
            } else {
                MiniAsset::Model(
                    crate::art::scene(&lib.model(&file)?, Default::default(), 1.).objects.clone(),
                )
            };
            let id = out.files.len();
            out.files.push(asset);
            seen.insert(file, id);
            id
        };
        if crate::imported::external(&entry.file) {
            out.imported.insert(id);
        }
        out.roles.insert(role, id);
    }
    Ok(out)
}

// Bake the native skeleton into reusable local poses. A browser only advances
// phase and transforms each rig, rather than shipping a duplicate IK solver.
fn rig(armed: bool) -> Result<Value> {
    let mut motion = crate::motion::Motion::default();
    let mut cmd =
        json!(["actor", "a", 0, 0, 0, 0, 1.82, 0, if armed { "rifle" } else { "none" }, false, "#00ff00"]);
    let mut poses = vec![];
    let mut parts = vec![];
    for frame in 0..=16 {
        if frame == 1 {
            cmd[7] = json!(6.);
            for _ in 0..60 {
                motion.advance(std::slice::from_ref(&cmd), 1. / 60.)?;
            }
        }
        motion.advance(std::slice::from_ref(&cmd), 1. / (2.28 * 16.))?;
        let mut pose = vec![];
        for o in motion.objects.iter() {
            if frame == 0 {
                let color = o.color;
                parts.push(json!([o.mesh.positions().len() > 100, [color.r, color.g, color.b]]));
            }
            let m = o.transform.to_cols_array();
            pose.push(
                m.iter()
                    .enumerate()
                    .filter(|(i, _)| i % 4 != 3)
                    .map(|(_, v)| (v * 10000.).round() as i32)
                    .collect::<Vec<_>>(),
            );
        }
        poses.push(pose);
    }
    Ok(json!({"parts":parts,"poses":poses}))
}
fn write_files(lib: &Library, dir: &Path, data: &mut Value, assets: &Assets, limit: u64) -> Result<()> {
    let mut pools = portable::RichPools::new();
    let mut files = vec![];
    for (i, asset) in assets.files.iter().enumerate() {
        files.push(match asset {
            MiniAsset::Model(parts) => {
                let scale = if assets.imported.contains(&i) { 258 } else { 200 };
                json!({"mesh":portable::compact_rich(parts, &mut pools)?,"scale":scale})
            }
            MiniAsset::Imported(imp) => {
                let mut entry =
                    json!({"mesh":portable::compact_rich(&imp.pieces, &mut pools)?,"scale":258});
                let anims = portable::bake_anims(imp, &mut pools)?;
                if !anims.is_null() {
                    entry["anims"] = anims;
                }
                entry
            }
            MiniAsset::Picture(_) => json!({}),
        });
    }
    data["files"] = json!(files);
    data["shapes"] = json!(pools.shapes.into_iter().map(|s| STANDARD.encode(s)).collect::<Vec<_>>());
    if !pools.uvs.is_empty() {
        data["uvs"] = json!(pools.uvs.into_iter().map(|s| STANDARD.encode(s)).collect::<Vec<_>>());
    }
    // Bundle project audio clips (WAV / MP3 / OGG / M4A / AAC / FLAC) as base64 inside data.audio so strict CSP and offline file:// work.
    if let Ok(clips) = lib.list_audio()
        && !clips.is_empty()
    {
        let mut audio_map = serde_json::Map::new();
        let mut audio_budget = (limit / 3).min(6 * 1024 * 1024) as usize;
        for clip in clips {
            let ext = clip.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            if let Ok(path) = lib.path(&clip)
                && let Ok(bytes) = fs::read(path)
                && bytes.len() <= audio_budget
                && ((ext == "wav" && crate::audio::decode_wav(&bytes).is_ok())
                    || (ext != "wav" && crate::audio::validate_compressed_audio(&ext, &bytes).is_ok()))
            {
                audio_budget -= bytes.len();
                audio_map.insert(clip, json!(STANDARD.encode(bytes)));
            }
        }
        if !audio_map.is_empty() {
            data["audio"] = Value::Object(audio_map);
        }
    }
    let tex_count = pools.textures.len();
    if tex_count > 0 {
        data["textures"] = json!(vec![""; tex_count]);
    }
    for max_edge in [1536, 1080, 832, 624, 480, 320] {
        let mut size = 0;
        for (i, asset) in assets.files.iter().enumerate() {
            let MiniAsset::Picture(bytes) = asset else { continue };
            let (ext, pixels) = portable::photo(bytes, true, false, max_edge)?;
            let name = format!("asset{i}.{ext}");
            if let Some(old) = data["files"][i]["url"].as_str()
                && old != name
                && dir.join(old).exists()
            {
                fs::remove_file(dir.join(old))?
            }
            size += pixels.len() as u64;
            fs::write(dir.join(&name), pixels)?;
            data["files"][i]["url"] = json!(name);
        }
        for (ti, (_, png)) in pools.textures.iter().enumerate() {
            let (ext, pixels) = portable::photo(png, true, false, max_edge.min(1024))?;
            let name = format!("tex{ti}.{ext}");
            if let Some(old) = data["textures"][ti].as_str()
                && !old.is_empty()
                && old != name
                && dir.join(old).exists()
            {
                fs::remove_file(dir.join(old))?
            }
            size += pixels.len() as u64;
            fs::write(dir.join(&name), pixels)?;
            data["textures"][ti] = json!(name);
        }
        if size + serde_json::to_vec(data)?.len() as u64 + 150000 < limit {
            break;
        }
    }
    Ok(())
}

pub fn build(lib: &Library, target: &str, name: Option<&str>, appid: &str) -> Result<Value> {
    let doc = design::Design::load(lib)?;
    ensure!(
        !lib.0.join("plan.json").exists() || doc.plan.is_some(),
        crate::i18n::tr("设计已更改，请先重新生成游戏", "The brief changed. Generate again.")
    );
    build_game(lib, target, name, appid, doc.plan.as_ref(), None, None)
}

// Drafts use the normal Web runtime but never a platform adapter or upload.
pub(crate) fn draft_web(
    lib: &Library,
    mut plan: design::Plan,
    draft: &crate::trial::Draft,
) -> Result<Value> {
    plan.game = Some(Game::Script { program: draft.program.clone() });
    build_game(lib, "web", None, "", Some(&plan), Some(draft), None)
}

// Use the same Web renderer and role bindings without producing a persistent
// archive, creating a build receipt, or going through any platform adapter.
pub(crate) fn playtest_files(
    lib: &Library,
    mut plan: design::Plan,
    draft: Option<&crate::trial::Draft>,
    dir: &Path,
) -> Result<()> {
    if let Some(d) = draft {
        plan.game = Some(Game::Script { program: d.program.clone() });
    }
    build_game(lib, "web", None, "", Some(&plan), draft, Some(dir))?;
    Ok(())
}
fn build_game(
    lib: &Library,
    target: &str,
    name: Option<&str>,
    appid: &str,
    plan: Option<&design::Plan>,
    draft: Option<&crate::trial::Draft>,
    temporary: Option<&Path>,
) -> Result<Value> {
    let wx = target == "wxgame";
    let label = if draft.is_some() { "web-draft" } else { target };
    let game = match plan.and_then(|p| p.game.as_ref()) {
        Some(g) if !matches!(g, Game::Battle { .. }) => {
            g.validate(lib)?;
            g.clone()
        }
        _ => {
            let live = battle::read(lib, battle::LIVE)?.context(crate::i18n::tr(
                "请先生成游戏或应用战斗脚本",
                "Create a game or apply the battle script first",
            ))?;
            ensure!(
                crate::project::authored(lib)?.as_ref() == Some(&live),
                crate::i18n::tr("请先应用当前战斗脚本", "Apply the current battle script first")
            );
            Game::Battle { rules: Box::new(live) }
        }
    };
    let title = name.or_else(|| plan.map(|p| p.title.as_str())).unwrap_or_else(|| match &game {
        Game::Battle { rules } => &rules.title,
        _ => "OP Nova",
    });
    ensure!(crate::play::valid(title, 120), crate::i18n::tr("游戏名称无效", "Invalid game name"));
    let dir = temporary
        .map(Path::to_path_buf)
        .unwrap_or_else(|| lib.0.join("Builds").join(format!("{label}-{}", stamp())));
    let folder = dir.join("game");
    fs::create_dir_all(&folder)?;
    let assets = assets(lib, &game, plan, draft)?;
    let mut data = json!({"title":title,"roles":assets.roles,"refs":assets.refs});
    let mut program = String::from("null");
    let (portrait, dimension) = match &game {
        Game::Script { program: p } => {
            let art = assets.roles.keys().map(|k| (k.clone(), String::new())).collect();
            program = p.source(&art, false)?;
            let dim = p.dimension()?;
            if dim == "3D" {
                data["rigs"] = json!([rig(false)?, rig(true)?]);
            }
            data["controls"] = json!(p.controls);
            (p.portrait, dim)
        }
        Game::Battle { rules } => {
            // Package uses numeric asset indices, never the author's local filenames.
            let mut rules = rules.clone();
            rules.model.clear();
            rules.background.clear();
            rules.sprite.clear();
            for wave in &mut rules.waves {
                wave.model.clear();
                wave.sprite.clear();
            }
            data["rules"] = json!(rules);
            (true, design::dimension(lib))
        }
        _ => {
            data["board"] = json!(game);
            (true, "2D")
        }
    };
    data["portrait"] = json!(portrait);
    let level_doc = crate::level_edit::LevelStore::load(&lib.0).level;
    if !level_doc.entities.is_empty() {
        data["level"] = serde_json::to_value(&level_doc)?;
    }
    let mib = 1024 * 1024;
    let limit = match target {
        "wxgame" => 4 * mib,
        "youtube" => 30 * mib - 1,
        "unity-spark" => 250_000_000,
        "douyin" => 50 * mib - 1,
        "xiaohongshu" => 10 * mib,
        "btoy" => 50_000_000,
        _ => 128 * mib,
    };
    write_files(lib, &folder, &mut data, &assets, limit)?;
    let env = if wx {
        ensure!(
            appid.is_empty()
                || appid.len() == 18
                    && appid.starts_with("wx")
                    && appid[2..].bytes().all(|b| b.is_ascii_hexdigit()),
            crate::i18n::tr("微信小游戏 AppID 无效", "Invalid WeChat Games AppID")
        );
        fs::write(
            folder.join("game.json"),
            serde_json::to_vec(&json!({"deviceOrientation":if portrait{"portrait"}else{"landscape"}}))?,
        )?;
        fs::write(
            folder.join("project.config.json"),
            serde_json::to_vec_pretty(
                &json!({"compileType":"game","appid":appid,"projectname":"OP-Nova","setting":{"es6":true,"minified":true,"urlCheck":true}}),
            )?,
        )?;
        "wx,require('./runtime.js')"
    } else {
        fs::write(
            folder.join("index.html"),
            crate::export_i18n::template(include_str!("../native/mini/index.html")),
        )?;
        fs::write(folder.join("game.css"), include_bytes!("../native/mini/game.css"))?;
        "null,window.NovaRuntime"
    };
    fs::write(
        folder.join("runtime.js"),
        crate::export_i18n::template(include_str!("../native/runtime.js")),
    )?;
    let payload =
        serde_json::to_string(&data)?.replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
    let js = format!(
        "(function(host, runtime, data, create){{\n'use strict';\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n}})({env},{payload},function(__nova_web_host){{return ({program});}});",
        crate::export_i18n::template(include_str!("../native/mini/scene.js")),
        crate::export_i18n::template(include_str!("../native/mini/levels.js")),
        include_str!("../native/mini/audio.js"),
        include_str!("../native/mini/physics.js"),
        include_str!("../native/mini/nav.js"),
        include_str!("../native/mini/shader.js"),
        include_str!("../native/mini/net.js"),
        if matches!(game, Game::Script { .. }) { include_str!("../native/mini/touch.js") } else { "" },
        crate::export_i18n::template(include_str!("../native/mini/player.js"))
    );
    fs::write(folder.join("game.js"), js)?;
    if temporary.is_some() {
        return Ok(Value::Null);
    }
    let handoff = if crate::creator::creator(target) {
        Some(
            crate::creator::Build {
                lib,
                root: &folder,
                title,
                game: &game,
                roles: &assets.roles,
                dimension,
                portrait,
            }
            .adapt(target)?,
        )
    } else {
        None
    };
    let sizes = crate::creator::sizes(&folder)?;
    let raw = sizes.iter().sum::<u64>();
    if matches!(target, "youtube" | "unity-spark") {
        // All media in this runtime is preloaded. Count every byte, before compression.
        ensure!(
            raw <= limit && (target != "unity-spark" || sizes.len() <= 50),
            tr_format!(
                "{0} 压缩包超过 {1} 字节，请精简资源",
                "{0} package exceeds {1} bytes. Reduce assets.",
                target,
                limit
            )
        );
    }
    if wx && raw > limit {
        bail!(crate::i18n::tr(
            "微信小游戏主包超出 4 MiB，请精简资源或网格",
            "WeChat Games package exceeds 4 MiB. Reduce assets or meshes."
        ))
    }
    if target == "xiaohongshu" {
        ensure!(
            raw <= 30 * mib && sizes.len() <= 2000,
            crate::i18n::tr("小红书离线包展开后超过预算", "RedNote package exceeds the unpacked limit")
        )
    }
    if target == "btoy" {
        ensure!(
            folder.join("index.html").metadata()?.len() <= 1_000_000,
            crate::i18n::tr("Toy 入口超过 1 MB", "Toy entry exceeds 1 MB")
        )
    }
    let path = dir.join(format!("{label}.zip"));
    crate::platform::zip_contents(&folder, &path, target == "taptap")?;
    let bytes = path.metadata()?.len();
    ensure!(
        bytes <= limit,
        tr_format!(
            "{0} 压缩包超过 {1} 字节，请精简资源",
            "{0} package exceeds {1} bytes. Reduce assets.",
            target,
            limit
        )
    );
    let mut info = json!({
        "target":target,"name":title,"path":path,"folder":folder,
        "bytes":bytes,"unpacked_bytes":raw,"entries":sizes.len(),"assets":assets.files.len(),
        "dimension":dimension,"portrait":portrait,"battle":matches!(game,Game::Battle{..})
    });
    if let Some(d) = draft {
        info["edition"] = json!("draft");
        info["revision"] = json!(d.revision());
    } else if crate::trial::pending(lib) {
        info["edition"] = json!("original");
        info["draft_pending"] = json!(true);
    }
    if let Some(extra) = handoff {
        for key in ["prompt", "kit", "handoff"] {
            info[key] = extra[key].clone();
        }
    }
    fs::write(dir.join("build.json"), serde_json::to_vec_pretty(&info)?)?;
    Ok(info)
}

// Convert the verified H5 staging copy. The Douyin SDK comes from the
// installed CLI on the creator's machine and is never bundled with Nova.
pub(crate) fn douyin_source(stage: &Path, portrait: bool) -> Result<()> {
    let dir = stage.join("game");
    let sample = stage.join("template");
    fs::copy(sample.join("douyin-interact-bridge-sdk.js"), dir.join("douyin-interact-bridge-sdk.js"))?;
    let orientation = if portrait { "portrait" } else { "landscape" };
    let entry = format!(
        r#"<!doctype html><html lang="zh-CN"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="openplay-orientation" content="{orientation}">
<title>OP Nova</title><link rel="stylesheet" href="game.css">
<script src="douyin-interact-bridge-sdk.js"></script></head><body>
<main><canvas id="play"></canvas></main><script type="module" src="main.js"></script></body></html>"#
    );
    fs::write(dir.join("index.html"), entry)?;
    fs::write(
        dir.join("openplay.json"),
        serde_json::to_vec(&json!({
            "detailEntry":"scenes/detail.js","orientation":orientation,"feedOrientation":"portrait",
            "customDetailEntryButton":false
        }))?,
    )?;
    fs::create_dir(dir.join("scenes"))?;
    fs::write(dir.join("scenes/feed.js"), include_bytes!("../native/mini/feed.mjs"))?;
    fs::write(dir.join("scenes/detail.js"), include_bytes!("../native/mini/detail.mjs"))?;
    fs::write(dir.join("main.js"), include_bytes!("../native/mini/douyin.mjs"))?;
    let js = fs::read_to_string(dir.join("game.js"))?;
    let core = js.replacen("})(null,window.NovaRuntime,", "})(host,runtime,", 1);
    ensure!(core != js, crate::i18n::tr("抖音入口不匹配", "Douyin entry mismatch"));
    fs::write(dir.join("core.js"), format!("export default function play(host,runtime){{\n{core}\n}}"))?;
    fs::remove_file(dir.join("game.js"))?;
    let runtime = crate::export_i18n::template(include_str!("../native/runtime.js"));
    fs::write(
        dir.join("runtime.js"),
        format!("const module={{exports:{{}}}};\n{runtime}\nexport default module.exports;"),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_textured_pbr_animated_glb_and_wav_to_web_and_wxgame() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let lib = Library::open(tmp.path(), false)?;
        let glb = crate::imported::tests::animated_pbr_textured_glb();
        let glb_file = lib.add("hero", "glb", &glb)?;
        let wav = crate::audio::encode_test_wav(24_000, 1, &vec![4000i16; 480]);
        let _wav_file = lib.add("ping", "wav", &wav)?;

        let program = crate::program::Program {
            portrait: false,
            goal: "Animated GLB + Audio + Save".into(),
            controls: "Space".into(),
            systems: vec!["3D Audio Save".into()],
            parameters: vec![],
            code: r##"
            let t = 0;
            function frame(dt, i, g) {
                t += dt;
                if (i.hit.space) { g.sfx("ping"); g.save.set("s1", { t }, 1); }
                g.camera(0, 2, 5, 0, 0, 0, 50);
                g.light(0.5, 1, 0.5, 0.4, "#102030", 50);
                g.box(0, -0.6, 0, 6, 0.2, 6, "#223344");
                g.model("hero", 0, 0, 0, 2, 0, 0, 0, { clip: "Wave", time: t, loop: true });
                g.text("ok", 16, 16, 16, "#ffffff");
            }"##
            .into(),
        };
        let plan = crate::design::Plan {
            title: "GLB Audio Export".into(),
            pitch: "Verify v2 GLB + WAV + Save export".into(),
            tasks: vec![crate::design::Task {
                kind: "model".into(),
                role: "hero".into(),
                name: "Hero".into(),
                brief: "Animated hero".into(),
            }],
            game: Some(Game::Script { program }),
        };
        crate::design::Design::load(&lib)?.replace(&lib, "GLB test".into(), false)?;
        crate::design::publish(&lib, "GLB test", &plan)?;
        crate::project::attach(&lib, &plan, 0, &glb_file)?;

        for target in ["web", "wxgame"] {
            let info = build(&lib, target, None, "")?;
            let folder = std::path::PathBuf::from(info["folder"].as_str().unwrap());
            let game_js = fs::read_to_string(folder.join("game.js"))?;
            assert!(game_js.contains("\"uvs\""), "{target} missing UVs");
            assert!(game_js.contains("\"textures\""), "{target} missing textures");
            assert!(game_js.contains("\"anims\""), "{target} missing baked animations");
            assert!(game_js.contains("\"pbr\""), "{target} missing PBR finish");
            assert!(game_js.contains("\"audio\""), "{target} missing bundled WAV audio");
            assert!(game_js.contains("novaAudio"), "{target} missing audio runtime");
            assert!(folder.join("tex0.jpg").exists() || folder.join("tex0.png").exists());
            if target == "wxgame" {
                assert!(info["bytes"].as_u64().unwrap() < 4 * 1024 * 1024);
            }
        }
        Ok(())
    }
}
