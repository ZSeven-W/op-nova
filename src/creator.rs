//! Export public game data only. The creator prompt never includes the original
//! brief, private reference media, project paths or provider configuration.
use crate::{i18n::tr, library::Library, play::Game};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};

pub fn mode(target: &str) -> &'static str {
    match target {
        "youtube" => "playables-sdk",
        "playground" => "prompt-images",
        "unity-spark" => "spark-import",
        "roblox" => "build-studio",
        "meta-horizon" => "horizon-pwa",
        _ => "cli-upload",
    }
}
pub fn creator(target: &str) -> bool {
    mode(target) != "cli-upload"
}

fn prompt(id: &str, title: &str, game: &Game, dimension: &str, portrait: bool) -> String {
    let mut lines = vec![format!(
        "{} · {} · {} · {} · {}",
        title,
        dimension,
        game.label(),
        if portrait { tr("竖屏", "Portrait") } else { tr("横屏", "Landscape") },
        crate::i18n::resolved().label()
    )];
    match game {
        Game::Script { program: p } => {
            lines.push(p.goal.clone());
            lines.push(p.controls.clone());
            for s in &p.systems {
                if !lines.contains(s) {
                    lines.push(s.clone());
                }
            }
            if !p.parameters.is_empty() {
                lines.push(
                    p.parameters
                        .iter()
                        .map(|q| format!("{} = {}", q.label, q.current()))
                        .collect::<Vec<_>>()
                        .join(" · "),
                );
            }
        }
        Game::Battle { rules: r } => {
            lines.push(format!("{} ({} HP) · {} {}", r.hero, r.hp, tr("回合上限", "Turn limit"), r.turns));
            lines.push(r.skills.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(" / "));
            lines.push(
                r.waves.iter().map(|e| format!("{} ({} HP)", e.name, e.hp)).collect::<Vec<_>>().join(" → "),
            );
        }
        Game::World { hero, item, limit, map, .. } => {
            lines.push(format!("{hero} · {item} · {limit}"));
            lines.push(map.join("\n"));
        }
        Game::Story { scenes } => {
            for (i, s) in scenes.iter().enumerate() {
                let choices = s
                    .choices
                    .iter()
                    .map(|c| format!("{} → {}", c.label, c.to + 1))
                    .collect::<Vec<_>>()
                    .join(" / ");
                lines.push(format!(
                    "{}. {} · {} {} {}",
                    i + 1,
                    s.title,
                    s.text,
                    choices,
                    if s.win { "✓" } else { "" }
                ));
            }
        }
    }
    let target = match id {
        "roblox" => "Roblox Build · Luau",
        "meta-horizon" => "Horizon Create / Studio",
        _ => crate::publish::label(id),
    };
    lines.push(tr_format!(
        "请按以上规则在 {0} 制作可玩的游戏。保留主题和操作，适配触屏，让每次操作都有反馈，结算后可以重玩。",
        "Make a playable game in {0} with these rules. Keep the theme and controls, support touch, show feedback and let players restart.",
        target
    ));
    lines.join("\n")
}

fn youtube(root: &Path) -> Result<()> {
    let page = root.join("index.html");
    let html = fs::read_to_string(&page)?
        .replace("script-src 'self';", "script-src 'self' https://www.youtube.com/game_api/v1;")
        .replace(
            "</head>",
            r#"  <script src="https://www.youtube.com/game_api/v1"></script>
    <script src="youtube.js"></script>
  </head>"#,
        );
    fs::write(page, html)?;
    fs::write(root.join("youtube.js"), include_bytes!("../native/mini/youtube.js"))?;
    Ok(())
}

fn quest(root: &Path, title: &str, portrait: bool, icon: Option<&Path>) -> Result<()> {
    let page = root.join("index.html");
    let html = fs::read_to_string(&page)?
        .replace(
            "default-src 'none';",
            "default-src 'none'; manifest-src 'self'; worker-src 'self'; connect-src 'self';",
        )
        .replace(
            "</head>",
            r##"  <link rel="manifest" href="./manifest.webmanifest" />
    <meta name="theme-color" content="#0c1020" />
    <script src="quest.js" defer></script>
  </head>"##,
        );
    fs::write(page, html)?;
    fs::write(root.join("quest.js"), include_bytes!("../native/mini/quest.js"))?;
    let mut icons = vec![];
    let source = if let Some(path) = icon {
        image::open(path)?
    } else {
        image::load_from_memory(include_bytes!("../assets/nova-mark.png"))?
    };
    for px in [192, 512] {
        let name = format!("icon-{px}.png");
        let mut icon = image::RgbaImage::from_pixel(px, px, image::Rgba([12, 16, 32, 255]));
        let n = px * 9 / 10;
        let mark = source.resize(n, n, image::imageops::FilterType::Lanczos3).to_rgba8();
        image::imageops::overlay(
            &mut icon,
            &mark,
            ((px - mark.width()) / 2).into(),
            ((px - mark.height()) / 2).into(),
        );
        icon.save(root.join(&name))?;
        icons.push(json!({"src":name,"sizes":format!("{px}x{px}"),"type":"image/png"}));
    }
    let manifest = json!({"id":"./","name":title,"short_name":title.chars().take(12).collect::<String>(),
        "scope":"./","start_url":"./index.html","display":"standalone","theme_color":"#0c1020",
        "background_color":"#0c1020","orientation":if portrait{"portrait"}else{"landscape"},"icons":icons});
    fs::write(root.join("manifest.webmanifest"), serde_json::to_vec_pretty(&manifest)?)?;
    let mut files = vec![];
    for entry in fs::read_dir(root)? {
        let e = entry?;
        ensure!(e.file_type()?.is_file(), tr("无效的导出文件", "Invalid export file"));
        files.push(e.file_name().to_string_lossy().into_owned());
    }
    files.sort();
    let mut hash = Sha256::new();
    for name in &files {
        hash.update(name);
        hash.update(Sha256::digest(fs::read(root.join(name))?));
    }
    let offline = include_str!("../native/mini/offline.js")
        .replace("__NOVA_FILES__", &serde_json::to_string(&files)?)
        .replace("__NOVA_VERSION__", &format!("{:x}", hash.finalize()));
    fs::write(root.join("sw.js"), offline)?;
    Ok(())
}

// Bind only authored game roles. An unrelated library image, model or a
// reference uploaded for planning is not permission to put it in a bundle.
fn sources(
    lib: &Library,
    game: &Game,
    roles: &BTreeMap<String, usize>,
) -> Result<BTreeMap<String, String>> {
    if let Game::Battle { rules: r } = game {
        let flat = crate::design::flat(lib);
        let mut out = BTreeMap::new();
        out.insert("background".into(), r.background.clone());
        out.insert("hero".into(), if flat { r.sprite.clone() } else { r.model.clone() });
        for (i, w) in r.waves.iter().enumerate() {
            out.insert(format!("enemy{}", i + 1), if flat { w.sprite.clone() } else { w.model.clone() });
        }
        out.retain(|_, v| !v.is_empty());
        Ok(out)
    } else {
        let mut out = crate::project::art(lib)?;
        out.retain(|key, _| roles.contains_key(key));
        Ok(out)
    }
}

fn assets(dest: &Path, lib: &Library, art: &BTreeMap<String, String>, models: bool) -> Result<Vec<String>> {
    let mut out = vec![];
    for (i, (role, file)) in art.iter().enumerate() {
        let lower = file.to_ascii_lowercase();
        let (ext, bytes) = if crate::imported::external(file) {
            if !models {
                continue;
            }
            let data = fs::read(lib.path(file)?)?;
            crate::imported::load(&data)?;
            (if lower.ends_with(".glb") { "glb" } else { "gltf" }.to_string(), data)
        } else if lower.ends_with(".op") {
            if !models {
                continue;
            }
            ("glb".into(), op_editor_ui::glb_export::encode(&lib.model(file)?).map_err(anyhow::Error::msg)?)
        } else {
            let raw = fs::read(lib.path(file)?)?;
            crate::library::validate_image(&raw)?;
            crate::portable::photo(&raw, true, false, 2048)?
        };
        let key: String =
            role.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(32).collect();
        let name = format!("{:02}-{key}.{ext}", i + 1);
        fs::create_dir_all(dest)?;
        fs::write(dest.join(&name), bytes)?;
        out.push(name);
    }
    Ok(out)
}

fn frame(
    lib: &Library,
    game: &Game,
    title: &str,
    art: &BTreeMap<String, String>,
    path: &Path,
) -> Result<bool> {
    let Game::Script { program } = game else { return Ok(false) };
    let (w, h) = if program.portrait { (720, 1280) } else { (1280, 720) };
    // CI or a remote CLI may have no GPU. In that case the original images and
    // H5 preview remain useful. Never substitute unrelated art for a frame.
    let Ok(mut host) = jian_ui::WgpuWindowHost::new_offscreen(w, h + 46, 1.) else { return Ok(false) };
    let mut app = crate::studio::Nova::initialize(lib.clone(), true)?;
    app.entries = lib.list()?;
    app.start_session(title.into(), game.clone(), art.clone())?;
    let view = host.new_entity(|_| app);
    host.mount_root_view(&view);
    let (_, pixels) = host.render_offscreen_rgba8()?;
    let start = 46 * w as usize * 4;
    image::save_buffer(path, &pixels[start..], w, h, image::ColorType::Rgba8)?;
    Ok(true)
}

pub struct Build<'a> {
    pub lib: &'a Library,
    pub root: &'a Path,
    pub title: &'a str,
    pub game: &'a Game,
    pub roles: &'a BTreeMap<String, usize>,
    pub dimension: &'a str,
    pub portrait: bool,
}
impl Build<'_> {
    pub fn adapt(&self, target: &str) -> Result<Value> {
        let kit = matches!(target, "playground" | "unity-spark" | "roblox");
        // Hosted games must have a clean web root. Keep the builder handoff
        // outside YouTube and Quest bundles, beside the ZIP.
        let dir = if kit { self.root } else { self.root.parent().unwrap() }.join("Creator");
        fs::create_dir(&dir)?;
        let mut brief = prompt(target, self.title, self.game, self.dimension, self.portrait);

        let art = sources(self.lib, self.game, self.roles)?;
        let mut imported = vec![];
        if kit {
            imported = assets(&dir.join("Assets"), self.lib, &art, target != "playground")?;
        }

        let screenshot = frame(self.lib, self.game, self.title, &art, &dir.join("Preview.png"))?;
        if screenshot {
            brief.push_str("\nPreview.png");
        }
        if !imported.is_empty() {
            brief.push('\n');
            brief.push_str(&imported.join(" · "));
        }
        fs::write(dir.join("Prompt.txt"), &brief)?;
        if target == "youtube" {
            youtube(self.root)?;
        }
        if target == "meta-horizon" {
            let hero = art
                .get("hero")
                .filter(|f| !crate::imported::external(f) && !f.to_lowercase().ends_with(".op"))
                .map(|f| self.lib.path(f))
                .transpose()?;
            quest(self.root, self.title, self.portrait, hero.as_deref())?;
        }
        // File references resolve from the directory containing Handoff.json.
        let package = json!({
            "target":target,"mode":mode(target),
            "portal":crate::publish::portal(target),"guide":crate::publish::guide(target),
            "console":crate::publish::console(target),
            "entry":if kit{"../index.html"}else{"../game/index.html"},
            "prompt":"Prompt.txt","assets":imported,
            "asset_dir":(!imported.is_empty()).then_some("Assets"),
            "preview":screenshot.then_some("Preview.png")
        });
        fs::write(dir.join("Handoff.json"), serde_json::to_vec_pretty(&package)?)?;
        Ok(json!({"kit":dir,"prompt":brief,"handoff":package}))
    }
}

pub fn sizes(dir: &Path) -> Result<Vec<u64>> {
    let mut out = vec![];
    for e in fs::read_dir(dir)? {
        let entry = e?;
        if entry.file_type()?.is_dir() {
            out.extend(sizes(&entry.path())?)
        } else {
            ensure!(entry.file_type()?.is_file(), tr("无效的导出文件", "Invalid export file"));
            out.push(entry.metadata()?.len());
        }
    }
    Ok(out)
}
