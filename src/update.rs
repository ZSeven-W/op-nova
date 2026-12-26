//! Stable desktop updates use the release workflow's SHA256SUMS.
//! Stage beside the installation. Never change the editor while a project is open.
use crate::{
    i18n::tr,
    library::{atomic, stamp},
    tools::support,
};
use anyhow::{Context, Result, bail, ensure};
use semver::Version;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc,
    time::Duration,
};

const RELEASES: &str = "https://github.com/ZSeven-W/op-nova/releases";
const MAX_BYTES: u64 = 300 * 1024 * 1024;
#[derive(Debug, Clone)]
pub struct Release {
    pub version: Version,
    asset: String,
    digest: String,
}
fn layout() -> Result<(&'static str, &'static str, &'static str)> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok(("macOS-arm64.zip", "OP Nova.app", "Contents/MacOS/op-nova")),
        ("windows", "x86_64") => Ok(("Windows-x64.zip", "OP Nova", "OP Nova.exe")),
        ("linux", "x86_64") => Ok(("Linux-x64.tar.gz", "op-nova", "op-nova")),
        _ => bail!("{}", tr("此平台没有自动升级包", "Updates unavailable for this platform")),
    }
}
fn parse(text: &str, suffix: &str) -> Result<Release> {
    let mut found = None;
    for line in text.lines() {
        let Some((digest, asset)) = line.split_once("  ") else { continue };
        let Some(tag) = asset
            .strip_prefix("OP-Nova-v")
            .and_then(|s| s.strip_suffix(suffix))
            .and_then(|s| s.strip_suffix('-'))
        else {
            continue;
        };
        let version = Version::parse(tag)?;
        ensure!(
            version.pre.is_empty()
                && version.build.is_empty()
                && found.is_none()
                && digest.len() == 64
                && digest.bytes().all(|b| b.is_ascii_hexdigit()),
            crate::i18n::tr("版本清单无效", "Invalid release manifest")
        );
        found = Some(Release { version, asset: asset.into(), digest: digest.to_ascii_lowercase() });
    }
    found.context(tr("未找到当前平台的正式版", "No stable release for this platform"))
}
fn fetch(url: &str, file: Option<&Path>) -> Result<Vec<u8>> {
    #[cfg(target_os = "windows")]
    let curl = PathBuf::from(
        std::env::var_os("SystemRoot").context(crate::i18n::tr("缺少 SystemRoot", "Missing SystemRoot"))?,
    )
    .join("System32/curl.exe");
    #[cfg(not(target_os = "windows"))]
    let curl = if Path::new("/usr/bin/curl").exists() { "/usr/bin/curl" } else { "/bin/curl" };
    let mut cmd = Command::new(curl);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.args([
        "-q",
        "-fsSL",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--connect-timeout",
        "12",
        "--retry",
        "1",
        "--max-time",
        if file.is_some() { "600" } else { "25" },
        "--max-filesize",
        if file.is_some() { "314572800" } else { "65536" },
        "-A",
        concat!("OP-Nova/", env!("CARGO_PKG_VERSION")),
    ]);
    if let Some(path) = file {
        cmd.arg("-o").arg(path);
    }
    let out =
        cmd.arg(url).output().context(tr("需要系统 curl 下载更新", "System curl required for updates"))?;
    ensure!(
        out.status.success(),
        "{}",
        tr("下载更新失败，请检查网络后重试", "Download failed. Check your connection and retry.")
    );
    Ok(out.stdout)
}
pub fn latest() -> Result<Release> {
    let data = fetch(&format!("{RELEASES}/latest/download/SHA256SUMS"), None)?;
    parse(std::str::from_utf8(&data)?, layout()?.0)
}
fn verify(path: &Path, expected: &str) -> Result<()> {
    let mut hash = Sha256::new();
    ensure!(path.metadata()?.len() <= MAX_BYTES, crate::i18n::tr("更新包过大", "Update too large"));
    io::copy(&mut File::open(path)?, &mut hash)?;
    ensure!(
        format!("{:x}", hash.finalize()) == expected,
        "{}",
        tr("更新包校验失败，已停止安装", "Checksum mismatch. Installation stopped.")
    );
    Ok(())
}
fn installed() -> Result<PathBuf> {
    let (_, name, bin) = layout()?;
    let exe = std::env::current_exe()?.canonicalize()?;
    let root = exe
        .ancestors()
        .nth(Path::new(bin).components().count())
        .context(crate::i18n::tr("缺少应用目录", "Missing app folder"))?;
    ensure!(
        root.ends_with(name)
            && root.join(bin) == exe
            && root
                .join(if cfg!(target_os = "macos") { "Contents/Resources" } else { "Resources" })
                .join("LICENSE-Jian")
                .is_file(),
        "{}",
        tr("请从完整的 OP Nova 应用目录升级", "Run the installed OP Nova app to upgrade")
    );
    Ok(root.into())
}
fn unpack(path: &Path, dest: &Path) -> Result<PathBuf> {
    let (_, root, bin) = layout()?;
    let mut size = 0u64;
    if cfg!(target_os = "linux") {
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(File::open(path)?));
        for f in archive.entries()? {
            let mut f = f?;
            ensure!(
                f.path()?.starts_with(root)
                    && (f.header().entry_type().is_dir() || f.header().entry_type().is_file()),
                crate::i18n::tr("不支持的归档条目", "Unexpected tar entry")
            );
            size = size.saturating_add(f.size());
            ensure!(
                size <= MAX_BYTES && f.unpack_in(dest)?,
                crate::i18n::tr("归档条目不安全", "Unsafe archive entry")
            );
        }
    } else {
        let mut archive = zip::ZipArchive::new(File::open(path)?)?;
        ensure!(archive.len() < 4096, crate::i18n::tr("归档条目过多", "Too many archive entries"));
        for i in 0..archive.len() {
            let mut f = archive.by_index(i)?;
            let relative =
                f.enclosed_name().context(crate::i18n::tr("更新路径不安全", "Unsafe update path"))?;
            if relative.starts_with("__MACOSX") {
                continue;
            }
            ensure!(relative.starts_with(root), crate::i18n::tr("更新路径异常", "Unexpected update path"));
            size = size.saturating_add(f.size());
            ensure!(size <= MAX_BYTES, crate::i18n::tr("更新解压后过大", "Expanded update too large"));
            let output = dest.join(&relative);
            if f.is_dir() {
                fs::create_dir_all(&output)?;
                continue;
            }
            fs::create_dir_all(
                output.parent().context(crate::i18n::tr("归档路径无效", "Invalid archive path"))?,
            )?;
            if f.is_symlink() {
                #[cfg(target_os = "macos")]
                if relative == Path::new("OP Nova.app/Contents/MacOS/op-forge") {
                    std::os::unix::fs::symlink("op-nova", output)?;
                    continue;
                }
                bail!(crate::i18n::tr("归档含有符号链接", "Unexpected symbolic link"))
            }
            let mut out = File::create_new(&output)?;
            io::copy(&mut f, &mut out)?;
            #[cfg(unix)]
            if f.unix_mode().unwrap_or(0) & 0o111 != 0 {
                use std::os::unix::fs::PermissionsExt;
                out.set_permissions(fs::Permissions::from_mode(0o755))?;
            }
        }
    }
    let new = dest.join(root);
    ensure!(new.join(bin).is_file(), crate::i18n::tr("缺少编辑器程序", "Missing editor executable"));
    #[cfg(target_os = "macos")]
    ensure!(
        Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(&new)
            .status()?
            .success(),
        crate::i18n::tr("应用签名无效", "Invalid app signature")
    );
    Ok(new)
}
#[derive(Debug)]
struct Staged {
    directory: PathBuf,
    release: Release,
}
impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}
fn stage(release: Release) -> Result<Staged> {
    ensure!(
        release.version > Version::parse(env!("CARGO_PKG_VERSION"))?,
        crate::i18n::tr("已是最新版本", "Already current")
    );
    let app = installed()?;
    let directory = app
        .parent()
        .context(crate::i18n::tr("缺少上级目录", "Missing parent"))?
        .join(format!(".nova-update-{}", stamp()));
    fs::create_dir(&directory)
        .context(tr("应用目录不可写，请手动下载更新", "App folder is read-only. Download manually."))?;
    let staged = Staged { directory, release };
    let zip = staged.directory.join("archive");
    fetch(
        &format!("{RELEASES}/download/v{}/{}", staged.release.version, staged.release.asset),
        Some(&zip),
    )?;
    verify(&zip, &staged.release.digest)?;
    let new = unpack(&zip, &staged.directory)?;
    fs::remove_file(zip)?;
    let probe = Command::new(new.join(layout()?.2)).arg("--nova-version").output()?;
    ensure!(
        probe.status.success()
            && String::from_utf8_lossy(&probe.stdout).trim() == staged.release.version.to_string(),
        crate::i18n::tr("编辑器版本不匹配", "Editor version mismatch")
    );
    Ok(staged)
}
fn replace(target: &Path, new: &Path, backup: &Path, restart: impl FnOnce() -> Result<()>) -> Result<()> {
    ensure!(
        !backup.exists() && new.is_dir() && target.is_dir(),
        crate::i18n::tr("升级目录无效", "Invalid upgrade folders")
    );
    fs::rename(target, backup)?;
    if let Err(e) = fs::rename(new, target) {
        fs::rename(backup, target).context(crate::i18n::tr("恢复原应用", "Restore previous app"))?;
        return Err(e.into());
    }
    if let Err(e) = restart() {
        fs::rename(target, new)?;
        fs::rename(backup, target)?;
        return Err(e);
    }
    Ok(())
}
// Windows holds the executable open until the editor exits. A temporary
// copy of the installed editor waits outside the app folder before swapping.
pub fn helper(args: &[String]) -> Result<()> {
    let exe = std::env::current_exe()?.canonicalize()?;
    let stage = exe.parent().context(crate::i18n::tr("找不到更新目录", "No update directory"))?;
    ensure!(
        exe.file_stem().is_some_and(|n| n == "nova-updater")
            && stage.file_name().is_some_and(|n| n.to_string_lossy().starts_with(".nova-update-")),
        crate::i18n::tr("更新助手异常", "Unexpected update helper")
    );
    let parent = stage.parent().context(crate::i18n::tr("缺少应用上级目录", "No app parent"))?;
    let (_, dir, bin) = layout()?;
    let target = parent.join(dir);
    let new = stage.join(dir);
    let backup = parent.join(format!(".nova-backup-{}", stamp()));
    ensure!(
        new.join(bin).is_file() && target.join(bin).is_file(),
        crate::i18n::tr("缺少编辑器", "Missing editor")
    );
    std::env::set_current_dir(parent)?;
    for i in 0..60 {
        std::thread::sleep(Duration::from_millis(250));
        if cfg!(windows)
            && target.join(bin).try_exists()?
            && fs::OpenOptions::new().write(true).open(target.join(bin)).is_err()
            && i < 59
        {
            continue;
        }
        break;
    }
    let result = replace(&target, &new, &backup, || {
        if let Some(project) = args.first() {
            Command::new(target.join(bin)).arg("--project").arg(project).arg("gui").spawn()?;
        }
        Ok(())
    });
    if let Err(e) = result {
        atomic(&support().join("update-error.txt"), format!("{e:#}").as_bytes())?;
        if let Some(project) = args.first() {
            Command::new(target.join(bin)).arg("--project").arg(project).arg("gui").spawn()?;
        }
        return Err(e);
    }
    #[cfg(not(windows))]
    {
        let _ = fs::remove_file(exe.clone());
        let _ = fs::remove_dir(stage);
    }
    Ok(())
}
enum Event {
    Checked(Release),
    Ready(Staged),
}
#[derive(Default)]
pub struct Updater {
    pub enabled: bool,
    pub automatic: bool,
    pub available: Option<Release>,
    staged: Option<Staged>,
    receiver: Option<mpsc::Receiver<Result<Event>>>,
    pub message: String,
    pub restart: bool,
}
impl Updater {
    pub fn init(&mut self, auto: bool) {
        self.enabled = !support().join("updates-off").exists();
        self.automatic = support().join("auto-install").exists();
        if let Ok(msg) = fs::read_to_string(support().join("update-error.txt")) {
            self.message = msg;
            let _ = fs::remove_file(support().join("update-error.txt"));
        }
        if auto && self.enabled && installed().is_ok() {
            self.check();
        }
    }
    pub fn busy(&self) -> bool {
        self.receiver.is_some()
    }
    pub fn ready(&self) -> bool {
        self.staged.is_some()
    }
    fn spawn(&mut self, f: impl FnOnce() -> Result<Event> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);
        std::thread::spawn(crate::i18n::inherit(move || {
            let _ = tx.send(f());
        }));
    }
    pub fn check(&mut self) {
        if self.busy() || self.ready() {
            return;
        }
        self.message = tr("正在检查更新…", "Checking for updates…").into();
        self.spawn(|| latest().map(Event::Checked))
    }
    fn download(&mut self) {
        if self.busy() || self.ready() {
            return;
        }
        if let Some(r) = self.available.clone() {
            self.message = tr("正在下载并校验…", "Downloading and verifying…").into();
            self.spawn(|| stage(r).map(Event::Ready))
        }
    }
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.receiver else { return false };
        let result = match rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(_) => Err(anyhow::anyhow!(crate::i18n::tr("更新进程已停止", "Update worker stopped"))),
        };
        self.receiver = None;
        match result {
            Ok(Event::Checked(release)) => {
                self.available = None;
                if release.version > Version::parse(env!("CARGO_PKG_VERSION")).unwrap() {
                    self.message = format!("{} v{}", tr("可升级至", "Update to"), release.version);
                    self.available = Some(release);
                    if self.enabled && self.automatic {
                        self.download();
                    }
                } else {
                    self.message = tr("已是最新版本", "Up to date").into()
                }
            }
            Ok(Event::Ready(next)) => {
                self.staged = Some(next);
                self.message = tr("已校验，重启升级", "Verified. Restart to update").into();
            }
            Err(e) => self.message = format!("{e:#}"),
        }
        true
    }
    pub fn handoff(&mut self, project: &Path) -> Result<()> {
        let Some(staged) = self.staged.take() else { return Ok(()) };
        let path = staged.directory.join(format!("nova-updater{}", std::env::consts::EXE_SUFFIX));
        fs::copy(std::env::current_exe()?, &path)?;
        let mut cmd = Command::new(path);
        cmd.arg("--nova-install").current_dir(&staged.directory);
        if self.restart {
            cmd.arg(project);
        }
        cmd.spawn()?;
        std::mem::forget(staged);
        Ok(())
    }
    pub fn action(&mut self, index: usize) -> Result<()> {
        let preference = |file: &str, on: bool| -> Result<()> {
            let path = support().join(file);
            fs::create_dir_all(support())?;
            if on {
                atomic(&path, b"1")?
            } else if path.exists() {
                fs::remove_file(path)?;
            }
            Ok(())
        };
        match index {
            0 if self.ready() => self.restart = true,
            0 if self.available.is_some() => self.download(),
            0 => self.check(),
            1 => {
                preference("updates-off", self.enabled)?;
                self.enabled = !self.enabled;
                if !self.enabled {
                    preference("auto-install", false)?;
                    self.automatic = false;
                }
            }
            2 => {
                if !self.automatic {
                    preference("updates-off", false)?;
                    self.enabled = true;
                }
                preference("auto-install", !self.automatic)?;
                self.automatic = !self.automatic;
                if self.automatic {
                    if self.available.is_some() { self.download() } else { self.check() }
                }
            }
            3 => crate::platform::open(RELEASES)?,
            _ => (),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_versions_only_and_tamper_detection() -> Result<()> {
        let sum = "a".repeat(64);
        let format = |tag: &str| {
            format!("{sum}  OP-Nova-{tag}-Windows-x64.zip\n{sum}  OP-Nova-{tag}-macOS-arm64.zip\n")
        };
        assert_eq!(parse(&format("v0.10.0"), "Windows-x64.zip")?.version, Version::new(0, 10, 0));
        for tag in ["v0.2.1-beta", "v2.1.0+dev", "v../0.2.0", "v2"] {
            assert!(parse(&format(tag), "macOS-arm64.zip").is_err());
        }
        assert!(parse(&format("v0.2.0"), "Linux-x64.tar.gz").is_err());
        assert!(parse(&format("v0.2.0").repeat(2), "Windows-x64.zip").is_err());
        let path = std::env::temp_dir().join(format!("nova-upgrade-{}", stamp()));
        fs::write(&path, b"original")?;
        let expected = format!("{:x}", Sha256::digest(b"original"));
        verify(&path, &expected)?;
        fs::write(&path, b"changed")?;
        assert!(verify(&path, &expected).is_err());
        fs::remove_file(path)?;
        Ok(())
    }

    #[test]
    fn failed_restart_rolls_back_and_success_preserves_backup() -> Result<()> {
        let temp = std::env::temp_dir().join(format!("nova-upgrade-{}", stamp()));
        let (app, new, old) = (temp.join("app"), temp.join("staged"), temp.join("backup"));
        fs::create_dir_all(&app)?;
        fs::create_dir(&new)?;
        fs::write(app.join("version"), b"old")?;
        fs::write(new.join("version"), b"new")?;
        assert!(replace(&app, &new, &old, || bail!("cannot restart")).is_err());
        assert_eq!(fs::read(app.join("version"))?, b"old");
        replace(&app, &new, &old, || Ok(()))?;
        assert_eq!(fs::read(app.join("version"))?, b"new");
        assert_eq!(fs::read(old.join("version"))?, b"old");
        fs::remove_dir_all(temp)?;
        Ok(())
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "Set OP_NOVA_UPDATE_FIXTURE to a verified release archive directory"]
    fn published_bundle() -> Result<()> {
        let qa = PathBuf::from(std::env::var_os("OP_NOVA_UPDATE_FIXTURE").unwrap());
        let release = parse(&fs::read_to_string(qa.join("SHA256SUMS"))?, layout()?.0)?;
        let archive = qa.join("verified-mac.zip");
        verify(&archive, &release.digest)?;
        let temp = qa.join(format!("unpack-{}", stamp()));
        let app = unpack(&archive, &temp)?;
        let out = Command::new("/usr/bin/plutil")
            .args(["-extract", "CFBundleShortVersionString", "raw"])
            .arg(app.join("Contents/Info.plist"))
            .output()?;
        assert_eq!(String::from_utf8(out.stdout)?.trim(), release.version.to_string());
        fs::remove_dir_all(temp)?;
        Ok(())
    }
}
