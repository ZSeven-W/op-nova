//! Design references are separate from game assets. Only bounded, re-encoded
//! stills are passed to a visual planning provider, never the source movie.
use crate::{
    i18n::tr,
    library::{Library, atomic, stamp},
    studio::Nova,
    tools,
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub frames: u8,
    pub video: bool,
}
#[derive(Clone)]
pub struct Preview {
    pub item: Item,
    pub bytes: Arc<Vec<u8>>,
    pub key: u64,
    pub ratio: f32,
}
const MAX: usize = 4;
fn root(lib: &Library) -> PathBuf {
    lib.0.join(".forge/references")
}
pub fn list(lib: &Library) -> Result<Vec<Item>> {
    let path = root(lib).join("list.json");
    if !path.exists() {
        return Ok(vec![]);
    }
    ensure!(
        !path.is_symlink() && path.metadata()?.len() < 32768,
        crate::i18n::tr("参考资料清单无效", "Invalid reference list")
    );
    let items: Vec<Item> = serde_json::from_slice(&fs::read(path)?)?;
    ensure!(
        items.len() <= MAX
            && items.iter().all(|a| !a.id.is_empty()
                && a.id.len() < 80
                && a.id.bytes().all(|b| b.is_ascii_digit() || b == b'-')
                && (1..=4).contains(&a.frames)),
        crate::i18n::tr("参考资料清单无效", "Invalid reference list")
    );
    Ok(items)
}
fn frame(lib: &Library, item: &Item, i: u8) -> Result<PathBuf> {
    let path = root(lib).join(&item.id).join(format!("{i}.jpg"));
    for d in [lib.0.join(".forge"), root(lib), root(lib).join(&item.id), path.clone()] {
        ensure!(!d.is_symlink(), "Reference cannot be a link");
    }
    ensure!(path.is_file() && path.metadata()?.len() <= 12 * 1024 * 1024, "Missing reference frame");
    Ok(path)
}
pub fn previews(lib: &Library) -> Result<Vec<Preview>> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    list(lib)?
        .into_iter()
        .map(|item| {
            let bytes = Arc::new(fs::read(frame(lib, &item, 0)?)?);
            toolsafe(&bytes)?;
            let (w, h) = image::ImageReader::new(std::io::Cursor::new(bytes.as_slice()))
                .with_guessed_format()?
                .into_dimensions()?;
            let mut hasher = DefaultHasher::new();
            bytes.hash(&mut hasher);
            Ok(Preview { item, bytes, key: hasher.finish(), ratio: w as f32 / h as f32 })
        })
        .collect()
}
fn toolsafe(bytes: &[u8]) -> Result<()> {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    let (w, h) = reader.into_dimensions()?;
    ensure!(w > 0 && h > 0 && u64::from(w) * u64::from(h) <= 48_000_000, "Image resolution too high");
    Ok(())
}
pub fn paths(lib: &Library) -> Result<Vec<PathBuf>> {
    let mut images = vec![];
    for item in list(lib)? {
        for i in 0..item.frames {
            images.push(frame(lib, &item, i)?);
        }
    }
    Ok(images)
}
#[cfg(target_os = "macos")]
fn native_movie(path: &Path, folder: &Path) -> Result<u8> {
    use std::ffi::{CString, c_char};
    unsafe extern "C" {
        fn nova_extract_frames(source: *const c_char, directory: *const c_char) -> i32;
    }
    let movie = CString::new(path.as_os_str().as_encoded_bytes())?;
    let dest = CString::new(folder.as_os_str().as_encoded_bytes())?;
    // SAFETY: Both NUL-terminated paths live until this synchronous native call returns.
    Ok(unsafe { nova_extract_frames(movie.as_ptr(), dest.as_ptr()) }.clamp(0, 4) as u8)
}
fn movie(path: &Path, folder: &Path) -> Result<u8> {
    #[cfg(target_os = "macos")]
    {
        let n = native_movie(path, folder)?;
        if n > 0 {
            return Ok(n);
        }
    }
    let command = |tool: &str| {
        let mut cmd = Command::new(tools::find_bin(tool));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        cmd.args(["-v", "error", "-protocol_whitelist", "file"]);
        cmd
    };
    let meta = command("ffprobe")
        .args(["-show_entries", "format=duration", "-of", "default=noprint_wrappers=1:nokey=1"])
        .arg(path)
        .output()
        .context(tr("请安装 FFmpeg 以读取视频", "Install FFmpeg for movie references"))?;
    let duration = String::from_utf8(meta.stdout)?.trim().parse::<f64>()?;
    ensure!(duration.is_finite() && duration > 0., "Invalid video duration");
    let mut count = 0;
    for t in [0.06, 0.35, 0.64, 0.93] {
        let jpg = folder.join(format!("{count}.jpg"));
        let ok = command("ffmpeg")
            .args(["-nostdin", "-y", "-ss", &format!("{:.4}", duration * t), "-i"])
            .arg(path)
            .args([
                "-map",
                "0:v:0",
                "-an",
                "-frames:v",
                "1",
                "-vf",
                "scale=1024:1024:force_original_aspect_ratio=decrease",
                "-q:v",
                "3",
            ])
            .arg(&jpg)
            .status()?
            .success();
        if ok && jpg.is_file() {
            count += 1
        }
    }
    ensure!(count > 0, "{}", tr("未解码出视频画面", "Could not decode a video frame"));
    Ok(count)
}
pub enum Source {
    File(PathBuf),
    Pixels(u32, u32, Vec<u8>),
}
pub fn accepted(p: &Path) -> bool {
    matches!(
        p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "mov" | "mp4" | "m4v" | "webm" | "mkv" | "avi"
    )
}
fn prepare(dir: &Path, src: Source) -> Result<Item> {
    let id = stamp();
    let folder = dir.join(&id);
    fs::create_dir(&folder)?;
    let mut item = Item { id, name: "Clipboard".into(), frames: 1, video: false };
    let bitmap = match src {
        Source::File(path) => {
            ensure!(accepted(&path) && !path.is_symlink() && path.is_file(), "Unsupported media");
            let ext = path.extension().unwrap().to_string_lossy().to_ascii_lowercase();
            item.name = path.file_name().unwrap().to_string_lossy().to_string();
            item.video = !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp");
            ensure!(
                path.metadata()?.len() <= if item.video { 1024 * 1024 * 1024 } else { 64 * 1024 * 1024 },
                "{}",
                tr("图片上限 64 MiB，视频上限 1 GiB", "Images up to 64 MiB, movies up to 1 GiB")
            );
            let original = folder.join(format!("original.{ext}"));
            fs::copy(&path, &original)?;
            if item.video {
                item.frames = movie(&original, &folder)?;
                return Ok(item);
            }
            let data = fs::read(original)?;
            toolsafe(&data)?;
            image::load_from_memory(&data)?
        }
        Source::Pixels(w, h, data) => {
            ensure!(u64::from(w) * u64::from(h) <= 48_000_000, "Clipboard image too large");
            let img = image::DynamicImage::ImageRgba8(
                image::RgbaImage::from_raw(w, h, data)
                    .context(crate::i18n::tr("剪贴板图片无效", "Invalid clipboard image"))?,
            );
            img.save(folder.join("original.png"))?;
            img
        }
    };
    let image =
        if bitmap.width().max(bitmap.height()) > 1440 { bitmap.thumbnail(1440, 1440) } else { bitmap };
    image.to_rgb8().save(folder.join("0.jpg"))?;
    Ok(item)
}
pub fn add(lib: &Library, sources: Vec<Source>) -> Result<()> {
    let dir = root(lib);
    ensure!(!lib.0.join(".forge").is_symlink() && !dir.is_symlink(), "Unsafe reference directory");
    fs::create_dir_all(&dir)?;
    ensure!(
        list(lib)?.len() + sources.len() <= MAX,
        "{}",
        tr("最多添加 4 个参考素材", "Up to four references")
    );
    let staging = dir.join(format!(".pending-{}", stamp()));
    fs::create_dir(&staging)?;
    let result = (|| {
        let added = sources.into_iter().map(|s| prepare(&staging, s)).collect::<Result<Vec<_>>>()?;
        let _lock = lib.lock()?;
        let mut items = list(lib)?;
        ensure!(items.len() + added.len() <= MAX, "Too many references");
        for item in added {
            fs::rename(staging.join(&item.id), dir.join(&item.id))?;
            items.push(item);
        }
        atomic(&dir.join("list.json"), &serde_json::to_vec(&items)?)
    })();
    let _ = fs::remove_dir_all(&staging);
    result
}
impl Nova {
    pub fn add_refs(&mut self, items: Vec<Source>) -> Result<()> {
        ensure!(self.busy.is_none(), "{}", tr("请等待当前任务结束", "Wait for the current task to finish"));
        let lib = self.lib.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.busy = Some((rx, std::time::Instant::now()));
        std::thread::spawn(crate::i18n::inherit(move || {
            let _ = tx.send(add(&lib, items).map(|_| serde_json::json!({"references":true})));
        }));
        Ok(())
    }
    pub fn remove_ref(&mut self, id: &str) -> Result<()> {
        ensure!(self.busy.is_none(), "Busy");
        {
            let _lock = self.lib.lock()?;
            let mut items = list(&self.lib)?;
            let n = items.len();
            items.retain(|f| f.id != id);
            ensure!(items.len() != n, "No reference");
            atomic(&root(&self.lib).join("list.json"), &serde_json::to_vec(&items)?)?;
            // Delete only the managed copy; never touch the original source file.
            let removed = root(&self.lib).join(id);
            if !removed.is_symlink() {
                let _ = fs::remove_dir_all(removed);
            }
        }
        self.refresh_refs()
    }
    pub fn refresh_refs(&mut self) -> Result<()> {
        self.design.refs = previews(&self.lib)?;
        self.design.preview_ref = self.design.refs.len().saturating_sub(1);
        self.design.plan = crate::design::read_plan(&self.lib, &self.design.text);
        self.design.editing = true;
        self.typing = true;
        Ok(())
    }
    pub fn paste_brief(&mut self) -> Result<()> {
        if let Ok(mut board) = arboard::Clipboard::new() {
            if let Ok(files) = board.get().file_list() {
                let files = files.into_iter().filter(|p| accepted(p)).map(Source::File).collect::<Vec<_>>();
                if !files.is_empty() {
                    return self.add_refs(files);
                }
            }
            if let Ok(bitmap) = board.get_image() {
                return self.add_refs(vec![Source::Pixels(
                    bitmap.width as u32,
                    bitmap.height as u32,
                    bitmap.bytes.into_owned(),
                )]);
            }
        }
        let text = crate::platform::paste()?;
        if text.trim().is_empty() {
            bail!("{}", tr("请复制图片、视频文件或文字", "Copy an image, video file, or text"))
        }
        self.typing = true;
        self.type_str(&text);
        Ok(())
    }
}
