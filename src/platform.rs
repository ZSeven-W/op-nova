//! Desktop services shared by the editor. Pass paths as OS arguments, never shell text.
use crate::i18n::tr;
use anyhow::{Result, ensure};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

#[cfg(windows)]
pub fn choose(folder: bool) -> Result<Option<PathBuf>> {
    let dialog = rfd::FileDialog::new();
    Ok(if folder {
        dialog
            .set_title(tr("新建或选择 OP Nova 项目文件夹", "Create or choose an OP Nova project folder"))
            .pick_folder()
    } else {
        dialog
            .set_title(tr("导入模型或图片", "Import model or image"))
            .add_filter(
                tr("模型与图片", "Models and images"),
                &["op", "glb", "gltf", "png", "jpg", "jpeg", "webp"],
            )
            .pick_file()
    })
}
#[cfg(target_os = "macos")]
pub fn choose(folder: bool) -> Result<Option<PathBuf>> {
    let script = if folder {
        tr(
            r#"POSIX path of (choose folder with prompt "新建或选择 OP Nova 项目文件夹")"#,
            r#"POSIX path of (choose folder with prompt "Create or choose an OP Nova project folder")"#,
        )
    } else {
        tr(
            r#"POSIX path of (choose file with prompt "导入 .op、GLB、内嵌 glTF、PNG、JPEG 或 WebP")"#,
            r#"POSIX path of (choose file with prompt "Import .op, GLB, embedded glTF, PNG, JPEG or WebP")"#,
        )
    };
    let out = Command::new("osascript").args(["-e", script]).output()?;
    Ok(out.status.success().then(|| PathBuf::from(String::from_utf8_lossy(&out.stdout).trim())))
}

#[cfg(target_os = "linux")]
pub fn choose(folder: bool) -> Result<Option<PathBuf>> {
    let mut cmd = Command::new("zenity");
    cmd.arg("--file-selection").arg("--title").arg(if folder {
        tr("新建或选择 OP Nova 项目文件夹", "Create or choose an OP Nova project folder")
    } else {
        tr("导入模型或图片", "Import model or image")
    });
    if folder {
        cmd.arg("--directory");
    }
    let out = cmd.output().map_err(|e| {
        anyhow::anyhow!(tr_format!(
            "打开文件选择器需要 zenity · {0}",
            "Install zenity for the file picker · {0}",
            e
        ))
    })?;
    Ok(out.status.success().then(|| PathBuf::from(String::from_utf8_lossy(&out.stdout).trim_end())))
}
pub fn choose_place() -> Result<Option<PathBuf>> {
    #[cfg(windows)]
    {
        Ok(rfd::FileDialog::new()
            .set_title("Roblox Studio")
            .add_filter("Place", &["rbxl", "rbxlx"])
            .pick_file())
    }
    #[cfg(not(windows))]
    {
        #[cfg(target_os = "macos")]
        let out = Command::new("osascript")
            .args(["-e", r#"POSIX path of (choose file with prompt "Roblox Studio • .rbxl / .rbxlx")"#])
            .output()?;
        #[cfg(target_os = "linux")]
        let out = Command::new("zenity")
            .args(["--file-selection", "--title=Roblox Studio", "--file-filter=Place | *.rbxl *.rbxlx"])
            .output()?;
        Ok(out.status.success().then(|| PathBuf::from(String::from_utf8_lossy(&out.stdout).trim_end())))
    }
}
pub fn model_id() -> Result<Option<String>> {
    let prompt = tr("输入工具支持的模型 ID", "Enter a model ID supported by this tool");
    #[cfg(windows)]
    let out = {
        use std::os::windows::process::CommandExt;
        Command::new("powershell.exe")
            .creation_flags(0x08000000)
            .args(["-NoProfile","-STA","-Command",&format!(r#"$ErrorActionPreference='Stop'; Add-Type -AssemblyName Microsoft.VisualBasic; [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); [Microsoft.VisualBasic.Interaction]::InputBox('{prompt}','OP Nova')"#)])
            .output()?
    };
    #[cfg(target_os = "macos")]
    let out = Command::new("osascript")
        .args(["-e", &format!(r#"text returned of (display dialog "{prompt}" default answer "")"#)])
        .output()?;
    #[cfg(target_os = "linux")]
    let out = Command::new("zenity")
        .args(["--entry", "--title=OP Nova", &format!("--text={prompt}")])
        .output()?;
    let text = String::from_utf8(out.stdout)?.trim().to_owned();
    Ok((out.status.success() && !text.is_empty()).then_some(text))
}

pub fn open(path: impl AsRef<std::ffi::OsStr>) -> Result<()> {
    Command::new(if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "linux") {
        "xdg-open"
    } else {
        "open"
    })
    .arg(path)
    .spawn()?;
    Ok(())
}
pub fn edit(path: impl AsRef<Path>) -> Result<()> {
    #[cfg(target_os = "linux")]
    open(path.as_ref())?;
    #[cfg(windows)]
    Command::new("notepad.exe").arg(path.as_ref()).spawn()?;
    #[cfg(target_os = "macos")]
    Command::new("open").arg("-t").arg(path.as_ref()).spawn()?;
    Ok(())
}
pub fn reveal(path: impl AsRef<Path>) -> Result<()> {
    #[cfg(target_os = "linux")]
    open(path.as_ref().parent().unwrap_or(path.as_ref()))?;
    #[cfg(windows)]
    Command::new("explorer.exe").arg("/select,").arg(path.as_ref()).spawn()?;
    #[cfg(target_os = "macos")]
    Command::new("open").arg("-R").arg(path.as_ref()).spawn()?;
    Ok(())
}
pub fn paste() -> Result<String> {
    #[cfg(target_os = "linux")]
    {
        let out = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            Command::new("wl-paste").arg("--no-newline").output()
        } else {
            Command::new("xclip").args(["-selection", "clipboard", "-o"]).output()
        }?;
        ensure!(out.status.success(), tr("无法粘贴剪贴板文本", "Cannot paste clipboard text"));
        Ok(String::from_utf8(out.stdout)?)
    }
    #[cfg(windows)]
    {
        Ok(arboard::Clipboard::new()?.get_text()?)
    }
    #[cfg(target_os = "macos")]
    {
        Ok(String::from_utf8(Command::new("pbpaste").output()?.stdout)?)
    }
}
pub fn command(exe: &Path, project: &Path) -> String {
    #[cfg(windows)]
    let quote = |p: &Path| format!("'{}'", p.to_string_lossy().replace('\'', "''"));
    #[cfg(not(windows))]
    let quote = |p: &Path| format!("'{}'", p.to_string_lossy().replace('\'', "'\"'\"'"));
    let prefix = if cfg!(windows) { "& " } else { "" };
    format!("{prefix}{} --project {}", quote(exe), quote(project))
}

// Generated Web and Mini Program folders contain only regular files and directories.
pub fn zip_tree(root: &Path, target: &Path) -> Result<()> {
    zip_contents(root, target, false)
}
pub fn zip_contents(root: &Path, target: &Path, wrap: bool) -> Result<()> {
    use anyhow::Context as _;
    use std::{fs, io};
    use zip::{ZipWriter, write::SimpleFileOptions};
    fn append(zip: &mut ZipWriter<fs::File>, root: &Path, dir: &Path) -> Result<()> {
        let mut entries = fs::read_dir(dir)?.collect::<io::Result<Vec<_>>>()?;
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            if e.file_type()?.is_dir() {
                append(zip, root, &p)?;
                continue;
            }
            ensure!(e.file_type()?.is_file(), tr("无效的导出文件", "Invalid export file"));
            let name = p.strip_prefix(root)?.to_string_lossy().replace('\\', "/");
            zip.start_file(
                name,
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
            )?;
            io::copy(&mut fs::File::open(p)?, zip)?;
        }
        Ok(())
    }
    let mut zip = ZipWriter::new(fs::File::create_new(target)?);
    append(
        &mut zip,
        if wrap {
            root.parent().context(crate::i18n::tr("缺少归档根目录", "Missing archive root"))?
        } else {
            root
        },
        root,
    )?;
    zip.finish()?;
    Ok(())
}
