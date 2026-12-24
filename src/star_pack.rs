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
    if exe.file_stem()?.to_str()? != "NovaSurvivor" {
        return None;
    }
    Some(exe.parent()?.join(if cfg!(target_os = "macos") { "../Resources" } else { "Resources" }))
}
pub fn pack(lib: &Library, config: &Config) -> Result<PathBuf> {
    let dir = lib.0.join("Builds").join(format!("survival-{}", stamp()));
    let exe = std::env::current_exe()?;
    let app = dir.join(tr("星潮突围.app", "Star Surge.app"));
    let game = if cfg!(target_os = "macos") {
        app.join("Contents/MacOS/NovaSurvivor")
    } else {
        dir.join(format!("NovaSurvivor{}", std::env::consts::EXE_SUFFIX))
    };
    fs::create_dir_all(game.parent().unwrap())?;
    let resources = game_resources(&game).unwrap();
    fs::create_dir_all(&resources)?;
    fs::write(resources.join("survival.json"), serde_json::to_vec_pretty(config)?)?;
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
        fs::write(
            app.join("Contents/Info.plist"),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>studio.opnova.starsurge</string>
<key>CFBundleExecutable</key><string>NovaSurvivor</string>
<key>CFBundleIconFile</key><string>Nova.icns</string>
<key>CFBundleName</key><string>{}</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
<key>LSMinimumSystemVersion</key><string>14.0</string>
</dict></plist>"#,
                tr("星潮突围", "Star Surge")
            ),
        )?;
        let result = std::process::Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .arg(&app)
            .status()?;
        ensure!(result.success(), tr("游戏临时签名失败", "Ad hoc signing failed"));
        return Ok(app);
    }
    let archive = dir.join("NovaSurvivor.zip");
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
