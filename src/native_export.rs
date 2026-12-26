//! Native Win32 and Linux offline players. All appended resources are data, never executable code.
use crate::i18n::tr;
use crate::portable::{Content, Scene};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};
fn put(out: &mut impl Write, n: i32) -> Result<()> {
    out.write_all(&n.to_le_bytes())?;
    Ok(())
}
fn string(out: &mut impl Write, s: &str) -> Result<()> {
    put(out, s.len() as i32)?;
    out.write_all(s.as_bytes())?;
    Ok(())
}

fn resources() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    Ok(exe
        .parent()
        .context(tr("缺少播放器目录", "Player directory missing"))?
        .join(if cfg!(target_os = "macos") { "../Resources" } else { "Resources" }))
}
fn player(dir: &Path) -> Result<Vec<u8>> {
    let exe = resources()?.join("NovaPlayer.exe");
    if exe.is_file() {
        return Ok(fs::read(exe)?);
    }
    fs::write(dir.join("player.h"), include_str!("../native/player.h"))?;
    let compiler = std::env::var_os("OP_NOVA_ZIG")
        .or_else(|| std::env::var_os("FORGE_ZIG"))
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::tools::find_bin("zig"));
    fs::write(dir.join("windows.c"), include_str!("../native/windows.c"))?;
    let result = Command::new(compiler)
        .current_dir(dir)
        .args([
            "cc",
            "-target",
            "x86_64-windows-gnu",
            "-Os",
            "-s",
            "-municode",
            "-Wl,--subsystem,windows",
            "windows.c",
            "-o",
            "base.exe",
            "-lgdi32",
            "-luser32",
            "-lmsimg32",
        ])
        .output()
        .context(tr(
            "请使用含播放器的完整安装包，或安装 Zig 0.15.2",
            "Use the full bundle with players or install Zig 0.15.2",
        ))?;
    fs::write(dir.join("build.log"), result.stderr)?;
    ensure!(
        result.status.success(),
        tr_format!(
            "Windows 导出需要 Zig 0.15.2，查看 {0}",
            "Windows export needs Zig 0.15.2. See {0}",
            dir.join("build.log").display()
        )
    );
    Ok(fs::read(dir.join("base.exe"))?)
}
pub fn build(scene: &Scene, dir: &Path, linux: bool) -> Result<PathBuf> {
    let player = if linux {
        let base = resources()?.join("NovaPlayer-linux-x64");
        let bytes = fs::read(&base).context(tr(
            "缺少 Linux 播放器，请使用包含 Resources 的完整编辑器包",
            "Linux player missing. Use the full bundle with Resources.",
        ))?;
        ensure!(
            bytes.starts_with(b"\x7fELF") && bytes.get(4) == Some(&2) && bytes.get(18) == Some(&62),
            tr("无效的 Linux x64 播放器", "Invalid Linux x64 player")
        );
        bytes
    } else {
        let bytes = player(dir)?;
        ensure!(bytes.starts_with(b"MZ"), tr("无效的 Win32 播放器", "Invalid Win32 player"));
        bytes
    };
    let dest = dir.join(if linux { "Linux.zip" } else { "Game.exe" });
    let tmp = dir.join("work");
    fs::create_dir_all(&tmp)?;
    let mut out = std::io::BufWriter::new(fs::File::create_new(tmp.join("Game.exe"))?);
    out.write_all(&player)?;
    string(&mut out, scene.title)?;
    put(&mut out, i32::from(scene.script.is_some()))?;
    if let Some(r) = scene.script {
        string(&mut out, &r.hero)?;
        put(&mut out, r.hp)?;
        put(&mut out, r.turns)?;
        put(&mut out, r.waves.len() as i32)?;
        for wave in &r.waves {
            string(&mut out, &wave.name)?;
            put(&mut out, wave.hp)?;
        }
        for skill in &r.skills {
            string(&mut out, &skill.name)?;
            for v in [skill.damage, skill.guard, skill.heal, skill.energy] {
                put(&mut out, v)?;
            }
        }
        put(&mut out, scene.rows.len() as i32)?;
        for row in &scene.rows {
            for v in row {
                put(&mut out, *v)?;
            }
        }
        put(&mut out, scene.solution.len() as i32)?;
        for id in &scene.solution {
            put(&mut out, *id as i32)?;
        }
    }
    put(&mut out, scene.refs.len() as i32)?;
    for v in &scene.refs {
        put(&mut out, *v as i32)?;
    }
    put(&mut out, scene.files.len() as i32)?;
    for (name, item) in &scene.files {
        string(&mut out, name)?;
        match item {
            Content::Picture(bytes) => {
                put(&mut out, 0)?;
                let image = image::load_from_memory(bytes)
                    .context(tr("解码 Windows 图片", "Decoding image for Windows"))?
                    .into_rgba8();
                put(&mut out, image.width() as i32)?;
                put(&mut out, image.height() as i32)?;
                let mut pixels = image.into_raw();
                for p in pixels.chunks_exact_mut(4) {
                    p.swap(0, 2);
                    let alpha = p[3] as u16;
                    for channel in &mut p[..3] {
                        *channel = (((*channel as u16) * alpha + 127) / 255) as u8;
                    }
                }
                out.write_all(&pixels)?;
            }
            Content::Model(parts) => {
                put(&mut out, 1)?;
                out.write_all(&crate::package::pack_geometry(parts.clone())?)?;
            }
        }
    }
    if crate::i18n::resolved() != crate::i18n::Language::Chinese {
        let labels = crate::export_i18n::desktop_labels();
        put(&mut out, labels.len() as i32)?;
        for text in labels {
            string(&mut out, text)?
        }
    }
    out.write_all(&(player.len() as u64).to_le_bytes())?;
    out.write_all(b"OPFORGE1")?;
    out.flush()?;
    drop(out);
    if linux {
        let mut file = fs::File::open(tmp.join("Game.exe"))?;
        let mut zip = zip::ZipWriter::new(fs::File::create_new(&dest)?);
        zip.start_file("Game", zip::write::SimpleFileOptions::default().unix_permissions(0o755))?;
        std::io::copy(&mut file, &mut zip)?;
        zip.finish()?;
    } else {
        fs::rename(tmp.join("Game.exe"), &dest)?;
    }
    Ok(dest)
}
