//! Single-file Win32 player. All appended resources are data, never executable code.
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

fn player(dir: &Path) -> Result<Vec<u8>> {
    if let Some(exe) = std::env::current_exe()?.parent().map(|p| p.join("../Resources/NovaPlayer.exe"))
        && exe.is_file()
    {
        return Ok(fs::read(exe)?);
    }
    let compiler = std::env::var_os("OP_NOVA_ZIG")
        .or_else(|| std::env::var_os("FORGE_ZIG"))
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::tools::find_bin("zig"));
    fs::write(dir.join("windows.c"), include_str!("../native/windows.c"))?;
    fs::write(dir.join("windows.sh"), include_str!("../native/windows.sh"))?;
    let result = Command::new("/bin/bash")
        .current_dir(dir)
        .arg("windows.sh")
        .arg(&compiler)
        .arg("windows.c")
        .arg("base.exe")
        .output()?;
    fs::write(dir.join("build.log"), result.stderr)?;
    ensure!(
        result.status.success(),
        "Windows 导出需要 Zig 0.15.2，查看 {}",
        dir.join("build.log").display()
    );
    Ok(fs::read(dir.join("base.exe"))?)
}
pub fn build(scene: &Scene, dir: &Path) -> Result<PathBuf> {
    let player = player(dir)?;
    ensure!(player.starts_with(b"MZ"), "无效的 Win32 播放器");
    let dest = dir.join("Game.exe");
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
                let image = image::load_from_memory(bytes).context("解码 Windows 图片")?.into_rgba8();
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
    out.write_all(&(player.len() as u64).to_le_bytes())?;
    out.write_all(b"OPFORGE1")?;
    out.flush()?;
    drop(out);
    fs::rename(tmp.join("Game.exe"), &dest)?;
    Ok(dest)
}
