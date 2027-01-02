//! Package the real-time runtime on its host desktop, with no project or account data.
use crate::i18n::tr;
use crate::{
    library::{Library, stamp},
    survival::Config,
};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn game_resources(exe: &Path) -> Option<PathBuf> {
    if !matches!(exe.file_stem()?.to_str()?, "NovaSurvivor" | "NovaGame") {
        return None;
    }
    Some(exe.parent()?.join(if cfg!(target_os = "macos") { "../Resources" } else { "Resources" }))
}
pub fn pack(lib: &Library, config: &Config) -> Result<PathBuf> {
    bundle(lib, "NovaSurvivor", tr("星潮突围", "Star Surge"), |resources| {
        fs::write(resources.join("survival.json"), serde_json::to_vec_pretty(config)?)?;
        Ok(())
    })
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Project {
    pub title: String,
    pub game: crate::play::Game,
    pub art: std::collections::BTreeMap<String, String>,
}
pub fn prototype(lib: &Library, plan: crate::design::Plan, name: Option<&str>) -> Result<PathBuf> {
    let game = plan.game.context(crate::i18n::tr("请先生成游戏", "Generate a game first"))?;
    game.validate(lib)?;
    let title = if let Some(name) = name {
        ensure!(crate::play::valid(name, 120), tr("游戏名称无效", "Invalid game name"));
        name.to_owned()
    } else {
        plan.title
    };
    let filename = title.chars().filter(|c| c.is_alphanumeric() || *c == '-').take(32).collect::<String>();
    let app_name = if filename.is_empty() { "Nova Game" } else { &filename };
    let mut data = Project { title, game, art: crate::project::art(lib)? };
    // Only ship artwork referenced by the runtime. Never copy prompts or the workspace.
    let entries = lib.list()?;
    data.art.retain(|k, _| {
        !k.is_empty()
            && k.len() <= 32
            && k.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
            && (matches!(data.game, crate::play::Game::Script { .. })
                || plan.tasks.iter().any(|t| crate::project::role(t) == k))
    });
    bundle(lib, "NovaGame", app_name, |resources| {
        for (k, v) in &mut data.art {
            ensure!(
                entries.iter().any(|e| e.file == *v),
                tr_format!("缺少素材 {0}", "Missing asset {0}", v)
            );
            let src = lib.path(v)?;
            let ext = src
                .extension()
                .and_then(|s| s.to_str())
                .context(crate::i18n::tr("无效素材", "Invalid asset"))?;
            *v = format!("art-{k}.{ext}");
            fs::copy(src, resources.join(v))?;
        }
        for wav in lib.list_audio()? {
            fs::copy(lib.path(&wav)?, resources.join(&wav))?;
        }
        fs::write(resources.join("project.json"), serde_json::to_vec(&data)?)?;
        Ok(())
    })
}

fn bundle(
    lib: &Library,
    stem: &str,
    title: &str,
    write: impl FnOnce(&Path) -> Result<()>,
) -> Result<PathBuf> {
    let dir = lib.0.join("Builds").join(format!("{stem}-{}", stamp()));
    let exe = std::env::current_exe()?;
    let app = dir.join(format!("{title}.app"));
    let game = if cfg!(target_os = "macos") {
        app.join("Contents/MacOS").join(stem)
    } else {
        dir.join(format!("{stem}{}", std::env::consts::EXE_SUFFIX))
    };
    fs::create_dir_all(game.parent().unwrap())?;
    let resources = game_resources(&game).unwrap();
    fs::create_dir_all(&resources)?;
    write(&resources)?;
    fs::write(resources.join("LICENSE"), include_bytes!("../LICENSE"))?;
    fs::write(resources.join("THIRD_PARTY_NOTICES.txt"), include_bytes!("../THIRD_PARTY_NOTICES.txt"))?;
    for name in ["LICENSE-Jian", "LICENSE-OP", "Nova.icns"] {
        let file = exe
            .parent()
            .unwrap()
            .join(if cfg!(target_os = "macos") { "../Resources" } else { "Resources" })
            .join(name);
        if file.is_file() {
            fs::copy(file, resources.join(name))?;
        }
    }
    fs::copy(&exe, &game)?;
    if cfg!(target_os = "macos") {
        let id = if stem == "NovaGame" { "studio.opnova.project" } else { "studio.opnova.starsurge" };
        fs::write(
            app.join("Contents/Info.plist"),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{id}</string>
<key>CFBundleExecutable</key><string>{stem}</string>
<key>CFBundleIconFile</key><string>Nova.icns</string>
<key>CFBundleName</key><string>{title}</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
<key>LSMinimumSystemVersion</key><string>14.0</string>
</dict></plist>"#
            ),
        )?;
        let result = std::process::Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .arg(&app)
            .status()?;
        ensure!(result.success(), tr("游戏临时签名失败", "Ad hoc signing failed"));
        return Ok(app);
    }
    let archive = dir.join(format!("{stem}.zip"));
    let mut zip = zip::ZipWriter::new(fs::File::create_new(&archive)?);
    for file in std::iter::once(game.clone()).chain(
        fs::read_dir(&resources)?
            .map(|entry| entry.map(|e| e.path()))
            .collect::<std::io::Result<Vec<_>>>()?,
    ) {
        let name = file
            .strip_prefix(&dir)?
            .to_str()
            .context(tr("无效文件名", "Invalid filename"))?
            .replace('\\', "/");
        zip.start_file(
            name,
            zip::write::SimpleFileOptions::default().unix_permissions(if file == game {
                0o755
            } else {
                0o644
            }),
        )?;
        std::io::copy(&mut fs::File::open(file)?, &mut zip)?;
    }
    zip.finish()?;
    Ok(archive)
}
