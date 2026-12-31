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
    let server = Server::start(Network::local(), test_files(), Duration::from_secs(10))?;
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
    assert!(server.notes().is_empty());
    for _ in 0..2 {
        let resp = request(url, "note", Some("  慢一点\n  🐠  "), true)?;
        assert!(resp.starts_with("HTTP/1.1 204"));
    }
    assert_eq!(server.notes(), ["慢一点 🐠"]);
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
    let old = Server::start(Network::local(), test_files(), Duration::from_millis(100))?;
    let new = Server::start(Network::local(), test_files(), Duration::from_secs(10))?;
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
        assert!(old.web(&lib).is_err());
        assert!(Source::choose(&lib, true, Some(&draft.revision())).is_err());
        let next = Source::choose(&lib, true, Some(&changed.revision()))?;
        let original = main.web(&lib)?;
        let sample = next.web(&lib)?;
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
        assert!(main.web(&lib).is_err() && next.web(&lib).is_err());
        assert_eq!(trial::state(&lib)?["conflict"], true);
    }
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
    click(&mut host, "draft-goal:dec")?;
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
    assert!(request(&url, "game.js", None, true)?.contains(r#""goal":6"#));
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
    request(&url, "note", Some("浮标附近转向轻一点。"), true)?;
    host.update_entity(&v, |n, cx| -> Result<()> {
        n.tick()?;
        cx.notify();
        Ok(())
    })?;
    click(&mut host, "note-next")?;
    assert!(
        host.read_entity(&v, |n| n.phone.as_ref().unwrap().current_note() == Some("浮标附近转向轻一点。"))
    );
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
    }
    i18n::test_language(old);
    click(&mut host, "phone-use-note")?;
    assert!(host.read_entity(&v, |n| n.phone.is_none()
        && n.busy.is_none()
        && n.trial.as_ref().is_some_and(|p| p.section == 2 && p.prompt.value() == first)));
    assert!(TcpStream::connect(endpoint(&url).0).is_err());
    assert_eq!(trial::state(&project)?["revision"], revision);
    assert_eq!(fs::read(project.path("plan.json")?)?, before);
    assert!(crate::dispatch::history(&project).is_empty());
    snap(&mut host, "edit")?;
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
