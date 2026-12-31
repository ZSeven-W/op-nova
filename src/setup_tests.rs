use crate::{
    design,
    library::{Library, stamp},
    routing::{Rule, Settings, Target},
    setup,
    studio::Nova,
    tools,
};
use anyhow::Result;
use jian_ui::{ElementId, WgpuWindowHost};
use serde_json::json;
use std::{
    fs,
    process::Command,
    time::{Duration, Instant},
};

// Invoked by the actual CLI adapter inside the test below. No account,
// network or platform service is required.
#[test]
fn local_planner() -> Result<()> {
    if std::env::var_os("OP_NOVA_SETUP_FIXTURE").is_none() {
        return Ok(());
    }
    let request: serde_json::Value = serde_json::from_reader(std::io::stdin())?;
    assert_eq!(request["model"], "demo-local");
    if request["prompt"] == "把小船改成蓝色" {
        assert!(request["brief"].as_str().unwrap().contains("#fda043"));
        assert!(request["reference"].is_null());
        println!("{}", json!({"summary":"船身改成蓝色","edits":[{"before":"#fda043","after":"#4499ff"}]}));
        return Ok(());
    }
    assert_eq!(request["prompt"], "小船穿过灯塔");
    fs::write(tools::support().join("requested"), "1")?;
    println!(
        "{}",
        json!({
            "title":"潮汐","pitch":"沿着光标航行",
            "tasks":[{"name":"海面","role":"background","kind":"image","brief":"远海"}],
            "game":{"kind":"script","goal":"过海","controls":"移动","systems":["船"],"code":"function frame(dt,i,g){g.circle(i.mx,i.my,32,'#fda043')}"}
        })
    );
    Ok(())
}

#[test]
fn guided_setup_checks_routes_without_submitting() -> Result<()> {
    let exe = std::env::current_exe()?;
    if std::env::var_os("OP_NOVA_SETUP_FIXTURE").is_none() {
        let root = std::env::temp_dir().join(format!("nova-setup-{}", stamp()));
        fs::create_dir_all(&root)?;
        let result = Command::new(exe)
            .args(["--exact", "setup_tests::guided_setup_checks_routes_without_submitting", "--nocapture"])
            .env("HOME", &root)
            .env("USERPROFILE", &root)
            .env("OP_NOVA_HOME", &root)
            .env("OP_NOVA_SETUP_FIXTURE", &root)
            .output()?;
        fs::remove_dir_all(&root)?;
        assert!(
            result.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        return Ok(());
    }
    let root = tools::support();
    assert_eq!(root, std::path::PathBuf::from(std::env::var_os("OP_NOVA_SETUP_FIXTURE").unwrap()));
    let lib = Library::open(&root.join("Studio"), false)?;
    let mut settings = Settings::default();
    // Make discovery deterministic even on a development machine with tools.
    settings.disabled.insert("Claude Code".into());
    settings.workers = 4;
    settings.retry = false;
    settings.rules[4] = Rule { auto: false, priority: vec![Target::new("Local AI", "demo-local")] };
    settings.save()?;
    let mut host = WgpuWindowHost::new_offscreen(1100, 704, 1.)?;
    let mut app = Nova::new(lib.clone())?;
    app.title_inset = 78.;
    let view = host.new_entity(|_| app);
    host.mount_root_view(&view);
    let snap = |h: &mut WgpuWindowHost, name: &str| -> Result<()> {
        let (_, img) = h.render_offscreen_rgba8()?;
        if let Ok(dir) = std::env::var("OP_NOVA_QA") {
            fs::create_dir_all(&dir)?;
            image::save_buffer(
                format!("{dir}/setup-{name}.png"),
                &img,
                1100,
                704,
                image::ColorType::Rgba8,
            )?;
        }
        Ok(())
    };
    let click = |h: &mut WgpuWindowHost, id: ElementId| -> Result<()> {
        let _ = h.render_offscreen_rgba8()?;
        let bounds = h.window().element_bounds(&id).unwrap_or_else(|| panic!("missing {id}"));
        assert!(h.click(bounds.origin + bounds.size * 0.5), "{id}");
        Ok(())
    };
    click(&mut host, "routing".into())?;
    snap(&mut host, "empty")?;
    assert!(host.window().element_bounds(&("setup-docs", 0).into()).is_some());
    assert!(host.window().element_bounds(&"setup-next".into()).is_none());
    assert!(host.update_entity(&view, |s, _| s.finish_setup()).is_err());
    click(&mut host, "setup-later".into())?;
    assert!(!root.join("ai-setup-v1.done").exists());
    click(&mut host, "brief".into())?;
    host.update_entity(&view, |s, cx| {
        s.type_str("小船穿过灯塔");
        cx.notify()
    });
    click(&mut host, "split".into())?;
    assert!(host.read_entity(&view, |s| s.panel.guide.is_some() && s.busy.is_none()));
    assert_eq!(design::brief(&lib)?, "小船穿过灯塔");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::create_dir_all(root.join("bin"))?;
        let codex = root.join("bin/codex");
        fs::write(
            &codex,
            r#"#!/bin/sh
test "$1 $2" = "login status" || { echo unexpected > "$OP_NOVA_HOME/unexpected"; exit 2; }
test -e "$OP_NOVA_HOME/test-signed-in" && exit 0
echo 'Not logged in' >&2
exit 1
"#,
        )?;
        fs::set_permissions(&codex, fs::Permissions::from_mode(0o700))?;
        let scan = |host: &mut WgpuWindowHost| -> Result<()> {
            click(host, "setup-rescan".into())?;
            let start = Instant::now();
            while host.read_entity(&view, |s| s.discovery.scanning()) {
                assert!(start.elapsed() < Duration::from_secs(10));
                std::thread::sleep(Duration::from_millis(12));
                host.update_entity(&view, |s, _| s.tick())?;
            }
            Ok(())
        };
        scan(&mut host)?;
        snap(&mut host, "sign-in")?;
        assert!(host.window().element_bounds(&("setup-login", 0).into()).is_some());
        assert!(!crate::routing::inspect("Codex", 4).usable);
        fs::write(root.join("test-signed-in"), "1")?;
        scan(&mut host)?;
        assert!(crate::routing::inspect("Codex", 4).signed_in);
        assert!(!root.join("unexpected").exists());
        // Preserve a deliberate custom-only rule even after a new sign-in.
        assert!(host.read_entity(&view, |s| s.panel.routes[4].candidates.is_empty()));
        fs::write(&codex, "#!/bin/sh\nexit 2\n")?;
        scan(&mut host)?;
        assert!(!crate::routing::inspect("Codex", 4).signed_in);
        fs::remove_file(codex)?;
        fs::write(root.join("Codex.login"), "yes")?;
        assert!(!crate::routing::inspect("Codex", 4).signed_in);
    }
    let spec = json!([{"name":"Local AI","kind":"text","command":exe,"args":["--exact","setup_tests::local_planner","--nocapture"],"models":["demo-local"]}]);
    fs::write(tools::tools_path(), serde_json::to_vec(&spec)?)?;
    click(&mut host, "setup-rescan".into())?;
    snap(&mut host, "found")?;
    click(&mut host, "setup-next".into())?;
    snap(&mut host, "assignments")?;
    // Exercise both steps at the smallest desktop size. This subprocess has
    // a separate home so changing its language cannot edit user preferences.
    for &lang in crate::i18n::Language::OPTIONS.iter().skip(1) {
        crate::i18n::select(lang)?;
        for review in [false, true] {
            host.update_entity(&view, |s, cx| -> Result<()> {
                s.setup_review(review)?;
                cx.notify();
                Ok(())
            })?;
            let page = if review { "assignments" } else { "tools" };
            snap(&mut host, &format!("{page}-{}", lang.code()))?;
            let area = |id: ElementId| {
                host.window().element_bounds(&id).unwrap_or_else(|| panic!("missing {id} in {lang:?}"))
            };
            let sheet = area("setup-view".into());
            let button = area(if review { "setup-done" } else { "setup-next" }.into());
            assert!(sheet.contains(button.origin));
            assert!((28.0..=32.0).contains(&button.size.y));
            assert!(button.origin.x + button.size.x <= sheet.origin.x + sheet.size.x + 1.);
            assert!(
                sheet.origin.y + sheet.size.y + 1. >= button.origin.y + button.size.y,
                "{lang:?} {button:?}"
            );
            if review {
                let b = area(("setup-task", 3).into());
                assert!(b.origin.y + b.size.y + 20. < button.origin.y);
            }
        }
    }
    crate::i18n::select(crate::i18n::Language::Chinese)?;
    click(&mut host, ("setup-task", 4).into())?;
    assert_eq!(host.read_entity(&view, |s| s.panel.edit), Some(4));
    click(&mut host, "rules-back".into())?;
    click(&mut host, "setup-back".into())?;
    click(&mut host, "setup-next".into())?;
    click(&mut host, "setup-done".into())?;
    assert!(!host.read_entity(&view, |s| s.panel.open));
    assert!(root.join("ai-setup-v1.done").is_file());
    assert_eq!(Settings::load()?, settings);
    assert!(!root.join("requested").exists());
    assert!(!root.join("Runs").exists());
    assert!(crate::dispatch::history(&lib).is_empty());
    click(&mut host, "split".into())?;
    let begin = Instant::now();
    while host.read_entity(&view, |s| s.busy.is_some()) {
        assert!(begin.elapsed() < Duration::from_secs(15));
        std::thread::sleep(Duration::from_millis(20));
        host.update_entity(&view, |s, _| s.tick())?;
    }
    assert!(root.join("requested").exists());
    assert_eq!(crate::dispatch::history(&lib).len(), 1);
    assert_eq!(design::Design::load(&lib)?.plan.unwrap().title, "潮汐");
    click(&mut host, "run-plan".into())?;
    assert!(host.read_entity(&view, |s| s.session.is_some()));
    click(&mut host, "play-stop".into())?;

    // A project may have come from another creator and need its first local
    // planner setup. The guide must keep the typed request and not auto-send.
    fs::remove_file(root.join("ai-setup-v1.done"))?;
    let saved = fs::read(lib.path("plan.json")?)?;
    click(&mut host, "open-trial".into())?;
    click(&mut host, "draft-prompt".into())?;
    host.update_entity(&view, |s, cx| {
        s.type_str("把小船改成蓝色");
        cx.notify();
    });
    click(&mut host, "draft-request".into())?;
    assert!(host.read_entity(&view, |s| s.panel.guide.is_some() && s.busy.is_none()));
    click(&mut host, "setup-next".into())?;
    click(&mut host, "setup-done".into())?;
    assert!(host.read_entity(&view, |s| !s.panel.open
        && s.busy.is_none()
        && s.trial.as_ref().unwrap().prompt.value() == "把小船改成蓝色"));
    assert_eq!(crate::dispatch::history(&lib).len(), 1);
    click(&mut host, "draft-request".into())?;
    let begin = Instant::now();
    while host.read_entity(&view, |s| s.busy.is_some()) {
        assert!(begin.elapsed() < Duration::from_secs(15));
        std::thread::sleep(Duration::from_millis(20));
        host.update_entity(&view, |s, _| s.tick())?;
    }
    assert_eq!(fs::read(lib.path("plan.json")?)?, saved);
    assert_eq!(crate::dispatch::history(&lib).len(), 2);
    snap(&mut host, "revision")?;
    assert!(host.read_entity(&view, |s| {
        let p = s.trial.as_ref().unwrap();
        p.prompt.value().is_empty() && p.draft.program.code.contains("#4499ff") && p.modified()
    }));
    click(&mut host, "trial-accept".into())?;
    assert!(fs::read_to_string(lib.path("plan.json")?)?.contains("#4499ff"));
    assert!(!crate::trial::pending(&lib));

    click(&mut host, "queue".into())?;
    click(&mut host, "start-batch".into())?;
    assert!(host.read_entity(&view, |s| s.panel.guide.is_some() && s.busy.is_none()));
    click(&mut host, "routing-close".into())?;
    assert!(host.read_entity(&view, |s| s.panel.open && s.panel.tab == 3 && s.queue_ids() == vec![0]));
    fs::write(tools::tools_path(), b"[]")?;
    let mut reopened = Nova::new(lib)?;
    assert!(reopened.needs_setup(setup::Guide::single(4, false))?);
    assert_eq!(reopened.design.text, "小船穿过灯塔");
    assert_eq!(setup::sign_in("Codex"), Some("codex login"));
    assert_eq!(setup::sign_in("Claude Code"), Some("claude auth login"));
    assert_eq!(setup::sign_in("Antigravity"), Some("agy login"));
    assert_eq!(setup::sign_in("Grok Build"), Some("grok login"));
    assert_eq!(setup::sign_in("OpenCode"), Some("opencode auth login"));
    assert!(setup::docs("DSH").is_some());
    assert!(setup::sign_in("Local AI").is_none() && setup::docs("file:///tmp").is_none());
    // No auto-enrolment and no fallback to a text-only tool for screenshots.
    assert!(!crate::routing::accepts_images("Claude Code"));
    assert!(!crate::routing::accepts_images("DSH"));
    assert!(crate::routing::accepts_images("Codex"));
    crate::references::add(&reopened.lib, vec![crate::references::Source::Pixels(2, 3, vec![150; 24])])?;
    reopened.refresh_refs()?;
    reopened.close_dispatch();
    reopened.run(4)?;
    let guide = reopened.panel.guide.as_ref().unwrap();
    assert_eq!(guide.image, Some(4));
    assert!(guide.devices.iter().all(|d| d.name != "Claude Code"));
    assert!(reopened.busy.is_none());
    assert_eq!(crate::dispatch::history(&reopened.lib).len(), 2);
    // Agents should see the same reference-aware availability as the guide.
    let preview = crate::dispatch::api(
        &reopened.lib,
        settings.clone(),
        &json!({"op":"preview","reference_image":true}),
    )?;
    assert_eq!(preview["routes"]["plan"]["candidates"], json!([]));
    assert_eq!(reopened.design.refs.len(), 1);
    Ok(())
}
