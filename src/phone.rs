//! A playtest is a frozen, short-lived Web export. Feedback goes to a review
//! screen and only becomes editable text after the creator selects a note.
use crate::{
    feedback::{Note, Viewer},
    i18n::{self, tr},
    library::Library,
    phone_http::{self, Files, Network, Server},
    studio::Nova,
    trial::{self, Draft, Snapshot},
};
use anyhow::{Context, Result, bail, ensure};
use qrcode::{EcLevel, QrCode};
use serde_json::json;
use std::{
    fs,
    io::Write,
    net::Ipv4Addr,
    path::Path,
    sync::{Arc, mpsc},
    thread,
    time::Duration,
};

const MAX_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Clone)]
pub struct Source {
    pub title: String,
    pub draft: bool,
    pub portrait: bool,
    revision: String,
}
impl Source {
    pub fn choose(lib: &Library, draft: bool, expected: Option<&str>) -> Result<Self> {
        let _lock = lib.lock()?;
        let (snap, revision) = if draft {
            let (snap, draft) = trial::current_locked(lib, expected)?;
            (snap, draft.revision())
        } else {
            let snap = Snapshot::read(lib)?;
            let id = snap.fingerprint(lib)?;
            (snap, id)
        };
        let portrait = snap.program()?.portrait;
        Ok(Self { title: snap.plan.title, draft, revision, portrait })
    }
    fn read_locked(&self, lib: &Library) -> Result<(Snapshot, Option<Draft>)> {
        if self.draft {
            let (base, d) = trial::current_locked(lib, Some(&self.revision))?;
            Ok((base, Some(d)))
        } else {
            let base = Snapshot::read(lib)?;
            ensure!(base.fingerprint(lib)? == self.revision, trial::changed());
            Ok((base, None))
        }
    }
    pub fn label(&self) -> &'static str {
        if self.draft { tr("草稿", "Draft") } else { tr("原版", "Original") }
    }
    pub fn web(&self, lib: &Library, attachments: bool) -> Result<Files> {
        let tmp = tempfile::tempdir()?;
        {
            let _lock = lib.lock()?;
            let (base, draft) = self.read_locked(lib)?;
            if let Some(d) = &draft {
                d.validate(lib, &base)?;
            }
            crate::mini::playtest_files(lib, base.plan, draft.as_ref(), tmp.path())?;
            self.read_locked(lib)?;
        }
        let mut files = web_files(&tmp.path().join("game"))?;
        let html = std::str::from_utf8(&files["index.html"])?;
        let html = html
            .replace("default-src 'none';", "default-src 'none'; connect-src 'self';")
            .replace("img-src 'self';", "img-src 'self' data:;")
            .replace("</head>", "<link rel=\"stylesheet\" href=\"playtest.css\" /></head>")
            .replace(
                "<script src=\"runtime.js\">",
                "<script src=\"playtest.js\"></script><script src=\"runtime.js\">",
            );
        let labels = json!({
            "edition":self.label(),
            "title":self.title,
            "portrait":self.portrait,
            "attachments":attachments,
            "still":tr("附上截图","Add screenshot"),
            "capture":tr("录制 6 秒","Record 6s"),
            "mark":tr("点画面标记问题位置","Tap the image to mark a spot"),
            "remove":tr("移除","Remove"),
            "stop":tr("停止录制","Stop recording"),
            "recordError":tr("无法获取画面，仍可发送文字。","Cannot capture the game. You can still send text."),
            "consent":tr("只附游戏画面，创作者可以保存。","Only the game is captured. The creator can save it."),
            "position":tr("标记位置","Marked position"),
            "replay":tr("回放","Replay"),
            "pause":tr("暂停","Pause"),
            "rotate":tr("横过手机，画面更大","Turn your phone sideways for a larger view"),
            "full":tr("这次试玩的反馈已满。","The feedback limit has been reached."),
            "feedback":tr("试玩反馈","Feedback"),
            "ask":tr("哪里最想改？","What would you change?"),
            "hint":tr("比如，第一次遇到敌人时，我还没学会转向。","For example, the first enemy arrived before I learned to turn."),
            "submit":tr("发送给创作者","Send to creator"),
            "resume":tr("继续试玩","Resume game"),
            "sent":tr("已发送","Sent"),
            "failed":tr("未能发送，请确认试玩仍在进行。","Could not send. Check that the playtest is still active."),
        });
        let js = format!(
            "(() => {{\nconst labels = {labels};\n{}\n{}\n}})();",
            if attachments { include_str!("../native/mini/capture.js") } else { "" },
            include_str!("../native/mini/playtest.js")
        );
        files.insert("index.html".into(), html.into_bytes());
        files.insert("playtest.js".into(), js.into_bytes());
        files.insert("playtest.css".into(), include_bytes!("../native/mini/playtest.css").to_vec());
        Ok(files)
    }
}

fn web_files(dir: &Path) -> Result<Files> {
    let mut total = 0u64;
    let mut files = Files::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let asset = name
            .strip_prefix("asset")
            .or_else(|| name.strip_prefix("tex"))
            .and_then(|s| s.split_once('.'))
            .is_some_and(|(n, ext)| {
                n.parse::<u16>().is_ok() && matches!(ext, "jpg" | "jpeg" | "png" | "webp")
            });
        if !asset && !matches!(name.as_str(), "index.html" | "game.css" | "game.js" | "runtime.js") {
            continue;
        }
        ensure!(entry.file_type()?.is_file(), tr("无效的导出文件", "Invalid export file"));
        total = total.saturating_add(entry.metadata()?.len());
        ensure!(
            total <= MAX_BYTES,
            tr_format!(
                "{0} 压缩包超过 {1} 字节，请精简资源",
                "{0} package exceeds {1} bytes. Reduce assets.",
                "Web",
                MAX_BYTES
            )
        );
        files.insert(name, fs::read(entry.path())?);
    }
    for file in ["index.html", "game.js", "runtime.js", "game.css"] {
        ensure!(files.contains_key(file), tr("无效的导出文件", "Invalid export file"));
    }
    Ok(files)
}

pub struct Matrix {
    pub pixels: Arc<Vec<u8>>,
    pub side: f32,
    pub key: u64,
}
fn qr(url: &str) -> Result<Matrix> {
    use image::{GrayImage, Luma};
    use std::hash::{DefaultHasher, Hash, Hasher};
    let code = QrCode::with_error_correction_level(url, EcLevel::M)?;
    let cells = code.width() + 8;
    // Exact modules at both standard and HiDPI sizes with a white quiet zone.
    let scale = 2 * (240 / cells);
    let size = (cells * scale) as u32;
    let raw = GrayImage::from_fn(size, size, |x, y| {
        let (i, j) = ((x as usize) / scale, (y as usize) / scale);
        let black = i >= 4
            && i < cells - 4
            && j >= 4
            && j < cells - 4
            && code[(i - 4, j - 4)] == qrcode::Color::Dark;
        Luma([if black { 0 } else { 255 }])
    });
    let mut pixels = vec![];
    raw.write_to(&mut std::io::Cursor::new(&mut pixels), image::ImageFormat::Png)?;
    let mut hash = DefaultHasher::new();
    url.hash(&mut hash);
    Ok(Matrix { pixels: Arc::new(pixels), side: size as f32 / 2., key: hash.finish() })
}

pub struct Running {
    pub server: Server,
    pub matrix: Matrix,
    pub seconds: u64,
    pub opened: bool,
    pub notes: Vec<Note>,
    pub viewer: Option<Viewer>,
    pub saved: Option<(usize, std::path::PathBuf)>,
    pub selected: usize,
}
impl Running {
    fn poll(&mut self) -> bool {
        let now = self.server.remaining();
        let notes = self.server.notes();
        let opened = self.server.opened();
        let redraw = self.viewer.as_mut().is_some_and(Viewer::tick);
        if now == self.seconds && self.notes.len() == notes.len() && self.opened == opened {
            return redraw;
        }
        // Keep the note being read in place when another player writes in.
        self.selected = self.selected.min(notes.len().saturating_sub(1));
        self.seconds = now;
        self.opened = opened;
        self.notes = notes;
        true
    }
}

pub struct Sheet {
    pub source: Source,
    pub preview: crate::program::Machine,
    pub art: std::collections::BTreeMap<String, String>,
    pub networks: Vec<Network>,
    pub index: usize,
    pub pending: Option<mpsc::Receiver<Result<Files>>>,
    pub running: Option<Running>,
    pub error: String,
    pub copied: bool,
    pub copied_notes: usize,
}
impl Sheet {
    pub fn tick(&mut self) -> bool {
        if let Some(r) = &mut self.running {
            return r.poll();
        }
        let Some(rx) = &self.pending else { return false };
        let output = match rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err(anyhow::anyhow!(tr("任务进程已退出", "The task process exited")))
            }
        };
        self.pending = None;
        let start = || -> Result<Running> {
            let server = Server::start(
                self.networks[self.index],
                output?,
                phone_http::TIMEOUT,
                Some(self.source.portrait),
            )?;
            let matrix = qr(&server.url)?;
            let seconds = server.remaining();
            Ok(Running {
                server,
                matrix,
                seconds,
                opened: false,
                notes: vec![],
                selected: 0,
                viewer: None,
                saved: None,
            })
        };
        match start() {
            Ok(r) => self.running = Some(r),
            Err(e) => self.error = format!("{e:#}"),
        }
        true
    }
    pub fn current_note(&self) -> Option<&str> {
        let r = self.running.as_ref()?;
        r.notes.get(r.selected).map(|n| n.text.as_str())
    }
}

impl Nova {
    pub fn phone_open(&mut self) -> Result<()> {
        self.trial_idle()?;
        self.scan()?;
        ensure!(self.composing.is_empty(), tr("请先确认正在输入的文字", "Finish typing first"));
        let draft = self.trial.as_ref().filter(|p| !p.original).map(|p| p.draft.revision());
        let source = Source::choose(&self.lib, draft.is_some(), draft.as_deref())?;
        let (preview, art) = if let Some(panel) = &self.trial {
            let (program, art) = panel.visible_game().context(trial::changed())?;
            if panel.original {
                let snap = Snapshot::read(&self.lib)?;
                ensure!(panel.base.as_ref().is_some_and(|b| b.revision == snap.revision), trial::changed());
            }
            (crate::program::Machine::new(program, art)?, art.clone())
        } else {
            let snap = Snapshot::read(&self.lib)?;
            ensure!(Some(&snap.plan) == self.design.plan.as_ref(), trial::changed());
            (crate::program::Machine::new(snap.program()?, &snap.art)?, snap.art)
        };
        for file in art.values() {
            self.ensure_loaded(file)?;
        }
        self.menu = None;
        self.typing = false;
        self.drag = None;
        self.phone = Some(Sheet {
            source,
            preview,
            art,
            networks: phone_http::networks(),
            index: 0,
            pending: None,
            running: None,
            error: String::new(),
            copied: false,
            copied_notes: 0,
        });
        Ok(())
    }
    pub fn phone_start(&mut self) -> Result<()> {
        let sheet = self.phone.as_mut().context(trial::stale())?;
        if sheet.pending.is_some() || sheet.running.is_some() {
            return Ok(());
        }
        sheet.error.clear();
        let (tx, rx) = mpsc::channel();
        sheet.pending = Some(rx);
        let src = sheet.source.clone();
        let lib = self.lib.clone();
        thread::spawn(i18n::inherit(move || {
            // Only tick() on the still-open sheet may start a listener.
            let _ = tx.send(src.web(&lib, true));
        }));
        Ok(())
    }
    pub fn phone_player(&self) -> Option<&Viewer> {
        self.phone.as_ref()?.running.as_ref()?.viewer.as_ref()
    }
    pub fn phone_player_mut(&mut self) -> Option<&mut Viewer> {
        self.phone.as_mut()?.running.as_mut()?.viewer.as_mut()
    }
    pub fn phone_view(&mut self) -> Result<()> {
        let s = self.phone.as_mut().context(trial::stale())?;
        let r = s.running.as_mut().context(trial::stale())?;
        let clip = r.notes.get(r.selected).and_then(|n| n.clip.clone()).context(trial::stale())?;
        r.viewer = Some(Viewer::new(clip));
        s.error.clear();
        Ok(())
    }
    pub fn phone_save(&mut self) -> Result<()> {
        let s = self.phone.as_mut().context(trial::stale())?;
        let r = s.running.as_mut().context(trial::stale())?;
        s.error.clear();
        if let Some((count, path)) = &r.saved
            && *count == r.notes.len()
            && path.is_file()
            && !path.is_symlink()
        {
            if let Err(e) = crate::platform::open(path) {
                s.error = e.to_string();
            }
        } else {
            match crate::feedback_report::save(&self.lib, &s.source, &r.notes) {
                Ok(path) => r.saved = Some((r.notes.len(), path)),
                Err(e) => s.error = e.to_string(),
            }
        }
        Ok(())
    }
    pub fn phone_key(&mut self, key: &winit::keyboard::Key) -> Result<()> {
        use winit::keyboard::{Key, NamedKey::*};
        if *key == Key::Named(Escape) {
            return self.phone_close();
        }
        if let Some(v) = self.phone_player_mut() {
            match key {
                Key::Named(Space) => v.toggle(),
                Key::Named(ArrowLeft) => v.select(v.index.saturating_sub(1)),
                Key::Named(ArrowRight) => v.select(v.index + 1),
                Key::Named(Home) => v.select(0),
                Key::Named(End) => v.select(v.clip.frames.len() - 1),
                _ => (),
            }
        }
        Ok(())
    }
    pub fn phone_close(&mut self) -> Result<()> {
        if let Some(r) = self.phone.as_mut().and_then(|s| s.running.as_mut())
            && r.viewer.take().is_some()
        {
            return Ok(());
        }
        self.phone = None;
        Ok(())
    }
    pub fn phone_feedback(&mut self) -> Result<()> {
        let sheet = self.phone.as_ref().context(trial::stale())?;
        let r = sheet.running.as_ref().context(trial::stale())?;
        let note = r.notes.get(r.selected).context(trial::stale())?.request();
        let source = sheet.source.clone();
        let result = (|| -> Result<()> {
            {
                let _lock = self.lib.lock()?;
                source.read_locked(&self.lib)?;
            }
            if let Some(p) = self.trial.as_ref() {
                trial::current(&self.lib, Some(&p.draft.revision()))?;
                ensure!(
                    p.prompt.value().chars().count() + note.chars().count() < 1200,
                    tr("请先缩短草稿里的修改要求。", "Shorten the draft request first.")
                );
                self.trial_compare(false)?;
            } else {
                if trial::pending(&self.lib) {
                    trial::current(&self.lib, None)?;
                }
                self.open_trial()?;
            }
            let p = self.trial.as_mut().context(trial::stale())?;
            ensure!(p.base.is_some(), trial::changed());
            p.section = 2;
            let end = p.prompt.value().encode_utf16().count() as u32;
            p.prompt.set_selection_utf16(end, end);
            if end > 0 {
                p.insert("\n");
            }
            p.insert(&note);
            self.typing = true;
            Ok(())
        })();
        if let Err(e) = result {
            if let Some(sheet) = self.phone.as_mut() {
                sheet.error = format!("{e:#}");
            }
        } else {
            self.phone = None;
        }
        Ok(())
    }
}

// Tooling can run the same read-only playtest. Default to loopback. A LAN
// session requires a specific, locally assigned private IPv4 address.
pub fn cli(lib: &Library, args: &[String]) -> Result<()> {
    let mut draft = false;
    let mut save = false;
    let mut ip = Ipv4Addr::LOCALHOST;
    let mut args = args.iter();
    while let Some(option) = args.next() {
        match option.as_str() {
            "--draft" => draft = true,
            "--save-feedback" => save = true,
            "--bind" => ip = args.next().context("Expected --bind IPv4")?.parse()?,
            _ => bail!("playtest [--draft] [--bind IP] [--save-feedback]"),
        }
    }
    let network = phone_http::networks()
        .into_iter()
        .find(|n| n.ip == ip)
        .context("Choose a private IPv4 address assigned to this computer")?;
    let src = Source::choose(lib, draft, None)?;
    let server =
        Server::start(network, src.web(lib, save)?, phone_http::TIMEOUT, save.then_some(src.portrait))?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
        let _ = tx.send(());
    });
    println!(
        "{}",
        json!({"event":"started","url":server.url,"edition":if draft{"draft"}else{"original"},"expires_in":server.remaining()})
    );
    let mut seen = 0;
    let mut ready = false;
    while server.remaining() > 0 {
        if !ready && server.opened() {
            println!("{}", json!({"event":"ready"}));
            ready = true;
        }
        for note in server.notes().into_iter().skip(seen) {
            let mut msg = json!({"event":"feedback","text":note.text});
            if let Some(c) = &note.clip {
                msg["clip"] = json!({"frames":c.frames.len(),"duration_ms":c.duration(),"mark":c.mark});
            }
            println!("{}", msg);
            seen += 1;
        }
        std::io::stdout().flush()?;
        if rx.recv_timeout(Duration::from_millis(120)).is_ok() {
            break;
        }
    }
    let notes = server.finish();
    if save && !notes.is_empty() {
        let path = crate::feedback_report::save(lib, &src, &notes)?;
        println!("{}", json!({"event":"report","path":path,"count":notes.len()}));
    }
    println!("{}", json!({"event":"stopped"}));
    Ok(())
}
