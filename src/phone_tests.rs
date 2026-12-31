use crate::{
    api,
    i18n::{self, Language},
    library::Library,
    phone::Source,
    phone_http::{Files, Network, Server},
    starter,
    studio::Nova,
    trial,
};
use anyhow::{Result, ensure};
use serde_json::json;
use std::{
    fs,
    io::{Read, Write},
    net::TcpStream,
    time::{Duration, Instant},
};

fn endpoint(url: &str) -> (&str, String) {
    let (host, key) = url.strip_prefix("http://").unwrap().split_once('/').unwrap();
    (host, format!("/{key}"))
}
fn request(url: &str, path: &str, body: Option<&str>, same: bool) -> Result<String> {
    let (host, prefix) = endpoint(url);
    let mut socket = TcpStream::connect(host)?;
    socket.set_read_timeout(Some(Duration::from_secs(4)))?;
    let method = if body.is_some() { "POST" } else { "GET" };
    let origin = if same { host } else { "invalid.example" };
    let data = body.unwrap_or("");
    let route = if path.starts_with('/') { path.to_owned() } else { prefix + path };
    write!(
        socket,
        "{method} {route} HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{origin}\r\nX-Nova-Playtest: 1\r\nContent-Length: {}\r\n\r\n{data}",
        data.len()
    )?;
    let mut result = String::new();
    socket.read_to_string(&mut result)?;
    Ok(result)
}
fn test_files() -> Files {
    [("index.html".into(), b"only the game".to_vec())].into()
}

#[test]
fn limited_site_rejects_unknown_paths_and_keeps_feedback_in_memory() -> Result<()> {
    let server = Server::start(Network::local(), test_files(), Duration::from_secs(10), None)?;
    let url = &server.url;
    let home = request(url, "", None, true)?;
    assert!(home.contains("Cache-Control: no-store") && home.ends_with("only the game"));
    for missing in ["/", "/index.html", "plan.json", ".forge/game-draft.json", "assets/", "game.md"] {
        assert!(request(url, missing, None, true)?.starts_with("HTTP/1.1 404"));
    }
    assert!(request(url, "ready", Some(""), false)?.contains("403 Forbidden"));
    assert!(!server.opened());
    assert!(request(url, "note", Some("wrong origin"), false)?.contains("403 Forbidden"));
    for bad in ["   ", "one\0two", "\u{202e}skip", &"长".repeat(181)] {
        assert!(request(url, "note", Some(bad), true)?.contains("400 Bad Request"));
    }
    assert!(request(url, "clip", Some("{}"), true)?.contains("405 Method Not Allowed"));
    assert!(server.notes().is_empty());
    for _ in 0..2 {
        let resp = request(url, "note", Some("  慢一点\n  🐠  "), true)?;
        assert!(resp.starts_with("HTTP/1.1 204"));
    }
    assert_eq!(server.notes()[0].text, "慢一点 🐠");
    assert_eq!(server.notes().len(), 1);
    for i in 1..10 {
        assert!(request(url, "note", Some(&i.to_string()), true)?.contains("204 No Content"));
    }
    assert!(request(url, "note", Some("overflow"), true)?.contains("429 Too Many Requests"));
    assert_eq!(server.notes().len(), 10);
    let url = url.clone();
    let mut active = TcpStream::connect(endpoint(&url).0)?;
    active.set_read_timeout(Some(Duration::from_secs(2)))?;
    active.write_all(b"GET ")?;
    drop(server);
    assert!(TcpStream::connect(endpoint(&url).0).is_err());
    assert!(!matches!(active.read(&mut [0;10]),Ok(n) if n>0));
    Ok(())
}
#[test]
fn automatic_expiry_retires_the_url() -> Result<()> {
    let old = Server::start(Network::local(), test_files(), Duration::from_millis(100), None)?;
    let new = Server::start(Network::local(), test_files(), Duration::from_secs(10), None)?;
    assert_ne!(endpoint(&old.url).1, endpoint(&new.url).1);
    std::thread::sleep(Duration::from_millis(260));
    assert_eq!(old.remaining(), 0);
    assert!(TcpStream::connect(endpoint(&old.url).0).is_err());
    assert!(request(&new.url, "", None, true)?.contains("200 OK"));
    Ok(())
}
#[test]
fn playtest_snapshot_is_private_and_rejects_stale_edits() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = Library::open(dir.path(), false)?;
    for dim in ["2D", "3D"] {
        let lib = starter::create(&root, 2, dim)?;
        let main = Source::choose(&lib, false, None)?;
        assert!(Source::choose(&lib, true, None).is_err());
        let before = fs::read(lib.path("plan.json")?)?;
        let (base, draft) = trial::open(&lib)?;
        let old = Source::choose(&lib, true, None)?;
        let changed = trial::edit(&lib, &draft.revision(), None, Some(&json!({"goal":4})), None, None)?;
        assert!(old.web(&lib, true).is_err());
        assert!(Source::choose(&lib, true, Some(&draft.revision())).is_err());
        let next = Source::choose(&lib, true, Some(&changed.revision()))?;
        let original = main.web(&lib, true)?;
        let sample = next.web(&lib, true)?;
        for (files, goal) in [(&original, 7), (&sample, 4)] {
            // 2D sprites are standalone PNGs. Meshes are embedded in game.js.
            let images = base
                .art
                .values()
                .filter(|name| name.ends_with(".png"))
                .collect::<std::collections::BTreeSet<_>>();
            assert_eq!(files.len(), 6 + images.len());
            assert_eq!(files.keys().filter(|n| n.starts_with("asset")).count(), images.len());
            assert!(!files.contains_key("plan.json") && !files.contains_key("game-draft.json"));
            assert!(std::str::from_utf8(&files["game.js"])?.contains(&format!(r#""goal":{goal}"#)));
            assert!(std::str::from_utf8(&files["index.html"])?.contains("playtest.js"));
        }
        assert!(!lib.0.join("Builds").exists());
        assert_eq!(before, fs::read(lib.path("plan.json")?)?);
        assert_eq!(base.plan.title, main.title);
        api::call(&lib, "game", &json!({"op":"tune","values":{"speed":7}}))?;
        assert!(main.web(&lib, true).is_err() && next.web(&lib, true).is_err());
        assert_eq!(trial::state(&lib)?["conflict"], true);
    }
    Ok(())
}
fn frame_data(width: u32, height: u32, value: u8) -> String {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let bitmap = image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([value, (x % 256) as u8, (y % 256) as u8])
    });
    let mut bytes = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 78).encode_image(&bitmap).unwrap();
    STANDARD.encode(bytes)
}

fn sample_clip() -> serde_json::Value {
    let frames = (0..6).map(|i| json!([i * 125, frame_data(480, 270, i as u8 * 30)])).collect::<Vec<_>>();
    json!({"text":"浮标附近转向轻一点。","frames":frames,"mark":{"frame":2,"x":400,"y":600}})
}

#[test]
fn validate_canvas_attachments_and_report_scope() -> Result<()> {
    use crate::feedback::Note;
    let good = sample_clip();
    let parse = |data: &serde_json::Value| Note::with_clip(data.to_string().as_bytes(), false);
    let note = parse(&good)?;
    assert!(note.request().contains("(512, 432)"));
    let c = note.clip.as_ref().unwrap();
    assert_eq!((c.frames.len(), c.featured(), c.duration()), (6, 2, 625));
    assert!(c.frames[0].key != c.frames[1].key);
    for (path, value) in [
        ("/text", json!(" ")),
        ("/frames", json!([])),
        ("/frames", json!(vec![good["frames"][0].clone(); 51])),
        ("/frames/0/1", json!("data:image/jpeg;base64,xxx")),
        ("/frames/0/1", json!("not base64")),
        ("/frames/0/1", json!("QUJD")),
        ("/frames/0/1", json!(frame_data(27, 48, 37))),
        ("/frames/0/0", json!(20)),
        ("/frames/2/0", json!(125)),
        ("/frames/4/0", json!(5)),
        ("/frames/5/0", json!(6001)),
        ("/mark/frame", json!(6)),
        ("/mark/x", json!(1001)),
        ("/mark/y", json!(-1)),
    ] {
        let mut test = good.clone();
        *test.pointer_mut(path).unwrap() = value;
        assert!(parse(&test).is_err(), "accepted {path}");
    }
    let mut extra = good.clone();
    extra["url"] = json!("http://invalid.example");
    assert!(parse(&extra).is_err());
    let still =
        json!({"text":"竖屏","frames":[[0,frame_data(270,480,25)]],"mark":{"frame":0,"x":500,"y":250}});
    assert!(parse(&still).is_err());
    let note = Note::with_clip(still.to_string().as_bytes(), true)?;
    assert!(note.request().contains("(360, 320)"));
    let dir = tempfile::tempdir()?;
    let project = starter::create(&Library::open(dir.path(), false)?, 2, "2D")?;
    let src = Source::choose(&project, false, None)?;
    let server = Server::start(Network::local(), test_files(), Duration::from_secs(10), Some(false))?;
    assert!(request(&server.url, "clip", Some("{}"), true)?.contains("400 Bad Request"));
    // A bad origin must be rejected from the headers alone, before upload.
    // Writing a large body after the server has closed can reset the client.
    let (host, prefix) = endpoint(&server.url);
    let mut denied = TcpStream::connect(host)?;
    denied.set_read_timeout(Some(Duration::from_secs(4)))?;
    write!(
        denied,
        "POST {prefix}clip HTTP/1.1\r\nHost: {host}\r\nOrigin: http://invalid.example\r\nX-Nova-Playtest: 1\r\nContent-Length: {}\r\n\r\n",
        good.to_string().len()
    )?;
    let mut response = String::new();
    denied.read_to_string(&mut response)?;
    assert!(response.starts_with("HTTP/1.1 403 Forbidden"));
    assert!(server.notes().is_empty());
    for _ in 0..2 {
        assert!(request(&server.url, "clip", Some(&good.to_string()), true)?.contains("204 No Content"));
    }
    assert_eq!(server.notes().len(), 1);
    let mut different = good;
    different["mark"]["x"] = json!(77);
    assert!(request(&server.url, "clip", Some(&different.to_string()), true)?.contains("204 No Content"));
    let text = "</script><script>window.bogus=1</script>";
    request(&server.url, "note", Some(text), true)?;
    let address = server.url.clone();
    let notes = server.finish();
    assert_eq!(notes.len(), 3);
    assert!(!project.0.join("Reviews").exists());
    let saved = crate::feedback_report::save(&project, &src, &notes)?;
    assert!(saved.starts_with(project.0.join("Reviews")));
    let html = fs::read_to_string(saved)?;
    assert!(!html.contains(text) && html.contains("window.bogus"));
    assert!(!html.contains(&address) && !html.contains("game.js") && !html.contains("plan.json"));
    assert!(!trial::pending(&project));
    assert!(crate::dispatch::history(&project).is_empty());
    Ok(())
}

#[test]
fn interactive_workspace_phone_test() -> Result<()> {
    use jian_ui::{ElementId, WgpuWindowHost};
    use winit::keyboard::{Key, ModifiersState, NamedKey};
    let dir = tempfile::tempdir()?;
    let root = Library::open(dir.path(), false)?;
    let project = starter::create(&root, 2, "3D")?;
    let before = fs::read(project.path("plan.json")?)?;
    let mut app = Nova::new(project.clone())?;
    app.title_inset = 78.;
    let mut host = WgpuWindowHost::new_offscreen(1100, 704, 1.)?;
    let v = host.new_entity(|_| app);
    host.mount_root_view(&v);
    let snap = |h: &mut WgpuWindowHost, name: &str| -> Result<()> {
        let (_, pixels) = h.render_offscreen_rgba8()?;
        if let Ok(dir) = std::env::var("OP_NOVA_QA") {
            fs::create_dir_all(&dir)?;
            image::save_buffer(
                format!("{dir}/phone-{name}.png"),
                &pixels,
                1100,
                704,
                image::ColorType::Rgba8,
            )?;
        }
        Ok(())
    };
    let click = |h: &mut WgpuWindowHost, id: &'static str| -> Result<()> {
        let _ = h.render_offscreen_rgba8()?;
        let r = h
            .window()
            .element_bounds(&ElementId::from(id))
            .unwrap_or_else(|| panic!("missing {id}: {}", h.read_entity(&v, |s| s.status.clone())));
        assert!(
            r.origin.x >= 0.
                && r.origin.y >= 0.
                && r.origin.x + r.size.x <= 1100.
                && r.origin.y + r.size.y <= 704.
        );
        assert!(h.click(r.origin + r.size * 0.5), "{id}");
        Ok(())
    };
    let key = |h: &mut WgpuWindowHost, key| {
        h.update_entity(&v, |s, cx| {
            let result = crate::desktop::key(s, &Key::Named(key), None, ModifiersState::empty());
            cx.notify();
            result
        })
    };
    snap(&mut host, "design")?;
    click(&mut host, "phone-test")?;
    key(&mut host, NamedKey::F5)?;
    assert!(host.read_entity(&v, |n| n.session.is_none() && n.phone.as_ref().unwrap().running.is_none()));
    key(&mut host, NamedKey::Escape)?;
    assert!(!trial::pending(&project));
    click(&mut host, "open-trial")?;
    for _ in 0..3 {
        click(&mut host, "draft-goal:dec")?;
    }
    snap(&mut host, "draft")?;
    click(&mut host, "phone-test")?;
    host.update_entity(&v, |n, cx| {
        let sheet = n.phone.as_mut().unwrap();
        assert!(sheet.source.draft);
        sheet.networks = vec![Network::local()];
        sheet.index = 0;
        cx.notify();
    });
    snap(&mut host, "setup")?;
    // Exercise the longer setup copy and adapter selector in all languages
    // without starting a server on any physical interface.
    let lang = i18n::current();
    host.update_entity(&v, |n, cx| {
        let s = n.phone.as_mut().unwrap();
        let mut sample = Network::local();
        sample.ip = std::net::Ipv4Addr::new(192, 168, 1, 2);
        s.networks.insert(0, sample);
        cx.notify();
    });
    for &choice in &Language::OPTIONS[1..] {
        i18n::test_language(choice);
        host.update_entity(&v, |_, cx| cx.notify());
        snap(&mut host, &format!("address-{}", choice.code()))?;
        let button = host.window().element_bounds(&"phone-start".into()).unwrap();
        assert!(button.origin.y + button.size.y < 704.);
        assert!(button.size.x < 300. && (28.0..=32.0).contains(&button.size.y), "{choice:?} {button:?}");
    }
    i18n::test_language(lang);
    click(&mut host, "address-next")?;
    assert!(host.read_entity(&v, |n| {
        let s = n.phone.as_ref().unwrap();
        s.networks[s.index] == Network::local()
    }));
    let revision = trial::state(&project)?["revision"].clone();
    click(&mut host, "phone-start")?;
    let begin = Instant::now();
    let url = loop {
        ensure!(begin.elapsed() < Duration::from_secs(25), "session did not start");
        host.update_entity(&v, |n, cx| -> Result<()> {
            n.tick()?;
            let sheet = n.phone.as_ref().unwrap();
            ensure!(sheet.error.is_empty(), "{}", sheet.error);
            cx.notify();
            Ok(())
        })?;
        if let Some(url) = host
            .read_entity(&v, |n| n.phone.as_ref().unwrap().running.as_ref().map(|r| r.server.url.clone()))
        {
            break url;
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    assert!(url.starts_with("http://127.0.0.1:"));
    assert!(request(&url, "game.js", None, true)?.contains(r#""goal":4"#));
    snap(&mut host, "live")?;
    // Render the QR layout using the actual loopback URL so this test can
    // never expose a game to the LAN, even on a networked CI runner.
    host.update_entity(&v, |n, cx| {
        let s = n.phone.as_mut().unwrap();
        s.index = 0;
        cx.notify();
    });
    snap(&mut host, "qr")?;
    if let Ok(dir) = std::env::var("OP_NOVA_QA") {
        fs::write(std::path::Path::new(&dir).join("session-url.txt"), &url)?;
    }
    request(&url, "ready", Some(""), true)?;
    let first = "受击以后多给我一秒保护。";
    request(&url, "note", Some(first), true)?;
    let evidence = if let Some(path) = std::env::var_os("OP_NOVA_CLIP_FIXTURE") {
        serde_json::from_slice(&fs::read(path)?)?
    } else {
        sample_clip()
    };
    let feedback = evidence["text"].as_str().unwrap();
    ensure!(request(&url, "clip", Some(&evidence.to_string()), true)?.contains("204 No Content"));

    host.update_entity(&v, |n, cx| -> Result<()> {
        n.tick()?;
        cx.notify();
        Ok(())
    })?;
    click(&mut host, "note-next")?;
    assert!(host.read_entity(&v, |n| n.phone.as_ref().unwrap().current_note() == Some(feedback)));
    snap(&mut host, "clip-inbox")?;
    click(&mut host, "phone-view")?;
    snap(&mut host, "clip-open")?;
    let previous = i18n::current();
    for &lang in &Language::OPTIONS[1..] {
        i18n::test_language(lang);
        host.update_entity(&v, |_, cx| cx.notify());
        snap(&mut host, &format!("review-{}", lang.code()))?;
        let area = |id: &'static str| host.window().element_bounds(&id.into()).unwrap();
        let mark = area("clip-mark");
        let apply = area("clip-use");
        assert!(mark.origin.y + mark.size.y < apply.origin.y && apply.origin.y + apply.size.y < 704.);
        assert!(apply.size.y <= 32. && mark.size.y <= 32.);
        assert!(mark.origin.x + mark.size.x < 1078.);
        if lang == Language::Chinese {
            assert!(apply.size.x < 158. && mark.size.x < 156.);
        }
        let save = area("phone-save");
        assert!(save.origin.x + save.size.x < area("phone-close").origin.x);
    }
    i18n::test_language(previous);
    let current = |h: &WgpuWindowHost| h.read_entity(&v, |n| n.phone_player().unwrap().index);
    assert_eq!(current(&host), 2);
    click(&mut host, "clip-prev")?;
    assert_eq!(current(&host), 1);
    click(&mut host, "clip-next")?;
    assert_eq!(current(&host), 2);
    click(&mut host, "clip-speed")?;
    key(&mut host, NamedKey::Space)?;
    assert!(host.read_entity(&v, |n| n.phone_player().is_some_and(|v| v.slow && v.playing())));
    key(&mut host, NamedKey::Home)?;
    assert_eq!(current(&host), 0);
    click(&mut host, "clip-track")?;
    assert!(current(&host) > 0);
    key(&mut host, NamedKey::ArrowLeft)?;
    click(&mut host, "clip-mark")?;
    assert_eq!(current(&host), 2);
    assert!(!project.0.join("Reviews").exists());
    click(&mut host, "phone-save")?;
    let path = host.read_entity(&v, |n| {
        n.phone.as_ref().unwrap().running.as_ref().unwrap().saved.as_ref().unwrap().1.clone()
    });
    let html = fs::read_to_string(&path)?;
    assert!(html.contains(feedback) && !html.contains(&url));
    if let Some(base) = std::env::var_os("OP_NOVA_QA") {
        fs::copy(&path, std::path::Path::new(&base).join("local-report.html"))?;
    }
    key(&mut host, NamedKey::Escape)?;
    assert!(host.read_entity(&v, |n| n.phone_player().is_none() && n.phone.is_some()));
    assert!(request(&url, "", None, true)?.contains("200 OK"));
    click(&mut host, "note-prev")?;
    snap(&mut host, "feedback")?;
    assert!(host.read_entity(&v, |n| n.phone.as_ref().unwrap().current_note() == Some(first)));
    let old = i18n::current();
    for &lang in &Language::OPTIONS[1..] {
        i18n::test_language(lang);
        host.update_entity(&v, |_, cx| cx.notify());
        snap(&mut host, &format!("note-{}", lang.code()))?;
        let left = host.window().element_bounds(&"phone-link".into()).unwrap();
        let right = host.window().element_bounds(&"phone-browser".into()).unwrap();
        assert!(left.origin.x + left.size.x + 2. <= right.origin.x);
        let copy = host.window().element_bounds(&"copy-notes".into()).unwrap();
        let apply = host.window().element_bounds(&"phone-use-note".into()).unwrap();
        assert!(copy.origin.x + copy.size.x + 4. <= apply.origin.x, "{lang:?}");
        assert!(left.size.y >= 28. && apply.size.y <= 32.);
    }
    i18n::test_language(old);
    click(&mut host, "note-next")?;
    click(&mut host, "phone-view")?;
    host.update_entity(&v, |n, cx| {
        n.trial.as_mut().unwrap().insert("保留当前的计分规则。");
        cx.notify();
    });
    click(&mut host, "clip-use")?;
    assert!(host.read_entity(&v, |n| n.phone.is_none()
        && n.busy.is_none()
        && n.trial.as_ref().is_some_and(|p| p.section == 2
            && p.prompt.value().starts_with(&format!("保留当前的计分规则。\n{feedback}\n标记位置"))
            && p.prompt.value().contains("1280×720")
            && p.prompt.value().contains("0.25 s")
            && !p.prompt.value().contains("base64"))));
    assert!(TcpStream::connect(endpoint(&url).0).is_err());
    assert_eq!(trial::state(&project)?["revision"], revision);
    assert_eq!(fs::read(project.path("plan.json")?)?, before);
    assert!(crate::dispatch::history(&project).is_empty());
    snap(&mut host, "edit")?;
    // A saved report and a pending draft add separate actions. Exercise
    // the real dropdown and return to the exact same, still-pending draft.
    click(&mut host, "trial-back")?;
    click(&mut host, "project")?;
    snap(&mut host, "reports-menu")?;
    let option = |id: usize| host.window().element_bounds(&("option", id).into()).unwrap();
    assert!(option(8).origin.y > option(7).origin.y);
    let resume = option(7);
    assert!(host.click(resume.origin + resume.size * 0.5));
    assert!(host.read_entity(&v, |n| n.trial.is_some()));
    assert_eq!(trial::state(&project)?["revision"], revision);
    // Closing on the preparing screen must never create a detached listener.
    click(&mut host, "phone-test")?;
    host.update_entity(&v, |n, cx| {
        let sheet = n.phone.as_mut().unwrap();
        sheet.networks = vec![Network::local()];
        sheet.index = 0;
        n.phone_start().unwrap();
        n.phone_close().unwrap();
        cx.notify();
    });
    assert!(host.read_entity(&v, |n| n.phone.is_none()));
    // Wait on a fresh source read for the temporary export to finish, if it
    // had already acquired the project lock.
    assert!(Source::choose(&project, true, None).is_ok());
    Ok(())
}
