use crate::{
    api,
    library::{Library, doc, read_op, stamp},
    samples,
    studio::{Menu, Nova},
};
use anyhow::Result;
use jian_ui::{ElementId, WgpuWindowHost};
use serde_json::json;
use std::fs;
fn fresh() -> Library {
    Library::open(&std::env::temp_dir().join(format!("opnova-test-{}", stamp())), true).unwrap()
}
#[test]
fn model_round_trip_and_glb() -> Result<()> {
    let lib = fresh();
    for e in lib.list()?.iter().filter(|e| !e.image) {
        let model = lib.model(&e.file)?;
        assert_eq!(model, read_op(&doc(&model, &e.name)?)?);
        let bytes = fs::read(lib.export(&e.file)?)?;
        let glb = jian_ui::scene3d::Model3d::from_bytes(&bytes).map_err(anyhow::Error::msg)?;
        assert_eq!(glb.primitive_count(), model.parts.len());
    }
    fs::remove_dir_all(lib.0)?;
    Ok(())
}
#[test]
fn compare_before_write() -> Result<()> {
    let lib = fresh();
    let file = lib.list()?[0].file.clone();
    let old = lib.model(&file)?;
    let edit = json!({"file":file,"part":"琥珀装甲","patch":{"color":"#96ffce"}});
    api::call(&lib, "patch", &edit)?;
    assert!(lib.replace(&file, &old, &samples::camera()).is_err());
    assert!(
        api::call(&lib, "patch", &json!({"file":file,"part":"琥珀装甲","patch":{"size":[0,-1,0]}}))
            .is_err()
    );
    assert_eq!(lib.model(&file)?.parts[0].color, "#96ffce");
    assert!(lib.model("../extra.op").is_err());
    fs::remove_dir_all(lib.0)?;
    Ok(())
}
#[test]
fn interactive_workspace() -> Result<()> {
    let test_dir = std::env::temp_dir().join(format!("opnova-test-{}", stamp()));
    let lib = Library::open(&test_dir.join("轨道防线"), true)?;
    let mut state = Nova::new(lib.clone())?;
    state.mode(2)?;
    let mut host = WgpuWindowHost::new_offscreen(1320, 816, 1.)?;
    let view = host.new_entity(|_| state);
    host.mount_root_view(&view);
    let snap = |h: &mut WgpuWindowHost, label: &str| -> Result<()> {
        let (_, rgba) = h.render_offscreen_rgba8()?;
        if let Ok(dir) = std::env::var("OP_NOVA_QA") {
            fs::create_dir_all(&dir)?;
            image::save_buffer(format!("{dir}/{label}.png"), &rgba, 1320, 816, image::ColorType::Rgba8)?;
        }
        Ok(())
    };
    let click = |h: &mut WgpuWindowHost, id: ElementId| -> Result<()> {
        let _ = h.render_offscreen_rgba8()?;
        let b = h.window().element_bounds(&id).unwrap_or_else(|| panic!("missing {id:?}"));
        assert!(h.click(b.origin + b.size * 0.5), "{id:?}");
        Ok(())
    };
    snap(&mut host, "home")?;
    click(&mut host, ("swatch", 3).into())?;
    assert_eq!(lib.model(&lib.list()?[0].file)?.parts[0].color, "#a690ff");
    click(&mut host, "undo".into())?;
    assert_eq!(lib.model(&lib.list()?[0].file)?.parts[0].color, "#ff8c09");
    click(&mut host, "redo".into())?;
    click(&mut host, ("plus", 0).into())?;
    assert_eq!(lib.model(&lib.list()?[0].file)?.parts[0].at[0], 2.);
    click(&mut host, "developer".into())?;
    snap(&mut host, "developer")?;
    click(&mut host, ("option", 1).into())?;
    assert!(host.read_entity(&view, |s| s.menu == Some(Menu::Mcp)));
    click(&mut host, "close".into())?;
    fs::write(lib.0.join(crate::battle::LIVE), include_bytes!("../examples/orbital-defense/battle.json"))?;
    click(&mut host, ("mode", 3).into())?;
    assert!(host.read_entity(&view, |s| s.mode == 3 && s.lab.script.title == "轨道防线"));
    // A status notice must leave the skill text and prompt accessible.
    host.update_entity(&view, |s, cx| {
        s.note("Battle UI test");
        cx.notify();
    });
    let _ = host.render_offscreen_rgba8()?;
    let bounds = |id: ElementId| host.window().element_bounds(&id).unwrap();
    let notice = bounds("workspace-status".into());
    let skill = bounds(("attack", 1usize).into());
    let composer = bounds("composer".into());
    assert!(skill.origin.y + skill.size.y < notice.origin.y);
    assert!(notice.origin.y + notice.size.y < composer.origin.y);
    host.update_entity(&view, |s, cx| {
        s.status.clear();
        cx.notify();
    });
    snap(&mut host, "battle")?;
    click(&mut host, "package".into())?;
    snap(&mut host, "package")?;
    assert!(host.read_entity(&view, |s| s.menu == Some(Menu::Package)));
    click(&mut host, "publish-center".into())?;
    snap(&mut host, "publish")?;
    assert!(host.read_entity(&view, |s| s.menu == Some(Menu::Publish)));
    for i in 0..crate::publish::CHANNELS.len() {
        click(&mut host, ("publish-channel", i).into())?;
        assert_eq!(host.read_entity(&view, |s| s.publishing.selected), i);
    }
    snap(&mut host, "publish-horizon")?;
    click(&mut host, ("publish-channel", 4usize).into())?;
    snap(&mut host, "publish-tap")?;
    click(&mut host, "channel-build".into())?;
    for _ in 0..600 {
        if !host.read_entity(&view, |s| s.publishing.pending) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
        host.update_entity(&view, |s, _| s.tick()).unwrap();
    }
    host.read_entity(&view, |s| {
        assert_eq!(s.publishing.info["state"], "prepared", "{}", s.publishing.message);
        assert_eq!(s.publishing.info["target"], "taptap");
        assert!(s.publishing.info.get("receipt").is_none());
    });
    snap(&mut host, "publish-package")?;
    click(&mut host, "publish-back".into())?;
    click(&mut host, "close".into())?;
    click(&mut host, ("mode", 2).into())?;
    click(&mut host, "routing".into())?;
    click(&mut host, ("rule", 2).into())?;
    click(&mut host, "choice-tool".into())?;
    snap(&mut host, "providers")?;
    assert!(host.click(jian_ui::Point2D::new(420., 190.)));
    assert!(host.read_entity(&view, |s| s.menu.is_none()));
    click(&mut host, "routing-close".into())?;
    click(&mut host, ("mode", 1).into())?;
    snap(&mut host, "photo")?;
    assert!(host.read_entity(&view, |s| s.spec().is_none() && s.mode == 1));
    click(&mut host, "refer".into())?;
    assert!(host.read_entity(&view, |s| s.mode == 2 && s.reference));
    click(&mut host, ("tile", 0).into())?;
    let file = lib.list()?[0].file.clone();
    api::call(&lib, "patch", &json!({"file":file,"part":"琥珀装甲","patch":{"color":"#118833"}}))?;
    host.update_entity(&view, |s, _| {
        s.scan().unwrap();
        assert_eq!(s.spec().unwrap().parts[0].color, "#118833");
        assert!(s.history.is_empty())
    });
    fs::remove_dir_all(test_dir)?;
    Ok(())
}

#[test]
fn parallel_runs_have_distinct_paths() {
    let mut seen = std::collections::HashSet::new();
    for _ in 0..2048 {
        assert!(seen.insert(stamp()));
    }
}

#[test]
fn focus_and_project_menu() -> Result<()> {
    use jian_ui::{Modifiers, MouseButton, Point2D};
    use winit::keyboard::{Key, ModifiersState, NamedKey};
    let lib = fresh();
    let mut f = Nova::new(lib.clone())?;
    let mut host = WgpuWindowHost::new_offscreen(2200, 1408, 2.)?;
    f.mode(2)?;
    f.camera.yaw = 37.;
    f.title_inset = 78.;
    f.prompt = "保留这条未提交的提示词".into();
    let v = host.new_entity(|_| f);
    host.mount_root_view(&v);
    let frame = |host: &mut WgpuWindowHost, label: &str| -> Result<()> {
        let (_, bytes) = host.render_offscreen_rgba8()?;
        if let Ok(dir) = std::env::var("OP_NOVA_QA") {
            fs::create_dir_all(&dir)?;
            image::save_buffer(format!("{dir}/{label}.png"), &bytes, 2200, 1408, image::ColorType::Rgba8)?;
        }
        Ok(())
    };
    let key = |h: &mut WgpuWindowHost, k| {
        h.update_entity(&v, |s, cx| {
            crate::desktop::key(s, &Key::Named(k), None, ModifiersState::empty()).unwrap();
            cx.notify()
        })
    };
    let center = |h: &WgpuWindowHost, id: &'static str| {
        let b = h.window().element_bounds(&id.into()).unwrap();
        b.origin + b.size * 0.5
    };
    frame(&mut host, "normal")?;
    let project = host.window().element_bounds(&"project".into()).unwrap();
    assert!(project.origin.x > 180. && project.origin.x + project.size.x < 464.);
    let at = center(&host, "project");
    host.mouse_move(at, Modifiers::empty());
    host.mouse_down(at, MouseButton::Left, Modifiers::empty(), 1);
    frame(&mut host, "pressed")?;
    host.mouse_up(at, MouseButton::Left, Modifiers::empty());
    frame(&mut host, "project")?;
    let pop = host.window().element_bounds(&"dropdown".into()).unwrap();
    assert!(
        (pop.origin.x - project.origin.x).abs() < 1. && pop.origin.y >= project.origin.y + project.size.y
    );
    key(&mut host, NamedKey::Escape);
    frame(&mut host, "closed")?;
    let focus = center(&host, "focus");
    assert!(host.click(focus));
    frame(&mut host, "focus")?;
    assert_eq!(host.window().element_bounds(&"stage".into()).unwrap().size, Point2D::new(1100., 704.));
    assert!(host.window().element_bounds(&"project".into()).is_none());
    host.update_entity(&v, |s, cx| {
        s.last_input -= std::time::Duration::from_secs(3);
        assert!(s.tick().unwrap());
        cx.notify();
    });
    frame(&mut host, "clean")?;
    assert!(host.window().element_bounds(&"exit-focus".into()).is_none());
    key(&mut host, NamedKey::Escape);
    host.read_entity(&v, |s| {
        assert!(!s.immersive);
        assert_eq!(s.camera.yaw, 37.);
        assert_eq!(s.prompt, "保留这条未提交的提示词");
    });
    key(&mut host, NamedKey::Tab);
    key(&mut host, NamedKey::ArrowRight);
    frame(&mut host, "photo-focus")?;
    assert!(host.read_entity(&v, |s| s.immersive && s.spec().is_none()));
    assert!(host.click(center(&host, "exit-focus")));
    assert!(!host.read_entity(&v, |s| s.immersive));
    host.update_entity(&v, |s, _| s.typing = true);
    key(&mut host, NamedKey::Tab);
    assert!(!host.read_entity(&v, |s| s.immersive));
    fs::remove_dir_all(lib.0)?;
    Ok(())
}

#[test]
fn design_first_layout_and_harnesses() -> Result<()> {
    use jian_ui::{Point2D, Rect};
    for (w, h, provider) in
        [(1100, 704, "Antigravity"), (1376, 850, "Claude Code"), (1600, 900, "OpenCode")]
    {
        let lib = fresh();
        let mut app = Nova::new(lib.clone())?;
        app.title_inset = 78.;
        app.settings.rules[0].priority = vec![crate::routing::Target::new(provider, "")];
        let mut host = WgpuWindowHost::new_offscreen(w, h, 1.)?;
        let view = host.new_entity(|_| app);
        host.mount_root_view(&view);
        let rect = |host: &WgpuWindowHost, id: ElementId| -> Rect {
            host.window().element_bounds(&id).unwrap_or_else(|| panic!("no control {id}"))
        };
        let click = |host: &mut WgpuWindowHost, id: ElementId| -> Result<()> {
            let _ = host.render_offscreen_rgba8()?;
            let b = rect(host, id);
            assert!(host.click(b.origin + b.size * 0.5));
            Ok(())
        };
        let _ = host.render_offscreen_rgba8()?;
        assert!(host.window().element_bounds(&("mode", 3).into()).is_none());
        let input = rect(&host, "brief".into());
        for id in ["example", "shuffle"] {
            let box_ = rect(&host, id.into());
            assert!(
                input.contains(box_.origin)
                    && input.contains(box_.origin + box_.size + Point2D::new(0., 9.)),
                "{input:?} {box_:?}"
            )
        }
        assert!(rect(&host, "split".into()).origin.y + 40. < h as f32);
        click(&mut host, "shuffle".into())?;
        assert!(crate::design::brief(&lib)?.is_empty());
        click(&mut host, "dimension:2D".into())?;
        click(&mut host, "example".into())?;
        let copy = crate::design::brief(&lib)?;
        assert!(copy.contains("飞行游戏") && crate::design::flat(&lib));
        assert!(host.window().element_bounds(&"manual".into()).is_none());
        host.update_entity(&view, |s, cx| {
            s.local_plan(1).unwrap();
            cx.notify()
        });
        click(&mut host, "run-plan".into())?;
        assert!(
            host.read_entity(&view, |s| s.session.as_ref().is_some_and(|g| g.game.label() == "往返投递"))
        );
        click(&mut host, ("move", 1).into())?;
        assert_eq!(
            host.read_entity(&view, |s| s.session.as_ref().unwrap().board.as_ref().unwrap().at()),
            1
        );
        click(&mut host, "play-stop".into())?;
        host.update_entity(&view, |s, cx| {
            s.local_plan(3).unwrap();
            cx.notify();
        });
        assert!(host.read_entity(&view, |s| {
            s.design.plan.as_ref().is_some_and(|p| !p.tasks.iter().any(|t| t.kind == "model"))
        }));
        click(&mut host, "queue".into())?;
        assert!(host.read_entity(&view, |s| s.panel.tab == 3 && s.panel.assignments.len() == 3));
        click(&mut host, ("queue-item", 1).into())?;
        assert!(host.read_entity(&view, |s| s.panel.assignments.len() == 2 && s.queue_ids() == vec![0, 2]));
        click(&mut host, "routing-close".into())?;
        click(&mut host, ("task", 2).into())?;
        assert!(host.read_entity(&view, |s| s.mode == 3 && !s.prompt.is_empty()));
        let _ = host.render_offscreen_rgba8()?;
        for old in ["battle-harness", "battle-model", "provider", "version"] {
            assert!(host.window().element_bounds(&old.into()).is_none());
        }
        click(&mut host, ("attack", 0).into())?;
        assert!(host.read_entity(&view, |s| s.lab.state.turn == 2));
        click(&mut host, "damage+".into())?;
        assert!(host.read_entity(&view, |s| s.lab.state.turn == 1 && s.lab.script.skills[0].damage == 17));
        click(&mut host, "apply".into())?;
        assert!(lib.0.join(crate::battle::LIVE).is_file());
        click(&mut host, ("mode", 2).into())?;
        let _ = host.render_offscreen_rgba8()?;
        for old in ["text-tool", "text-version", "model-tool", "provider", "version"] {
            assert!(host.window().element_bounds(&old.into()).is_none());
        }
        click(&mut host, "routing".into())?;
        click(&mut host, ("rule", 3).into())?;
        let _ = host.render_offscreen_rgba8()?;
        let tool = rect(&host, "choice-tool".into());
        let model = rect(&host, "choice-model".into());
        assert!(model.origin.x > tool.origin.x + tool.size.x);
        assert!(model.origin.x + model.size.x < rect(&host, "priority-add".into()).origin.x);
        assert_eq!(crate::design::brief(&lib)?, copy);
        fs::remove_dir_all(lib.0)?;
    }
    Ok(())
}
#[test]
fn simulate_and_replay_all_edges() -> Result<()> {
    use crate::battle::Rules;
    let r = Rules::default();
    let g = r.compile()?;
    assert!(!g.path.is_empty());
    let mut state = r.start();
    assert!(r.step(state, 2).is_err());
    for skill in &g.path {
        state = r.step(state, skill - 1)?;
    }
    assert_eq!(r.result(state), 1);
    assert!(r.step(state, 0).is_err());
    for seed in 0u32..300 {
        let mut i = 0;
        let mut s = r.start();
        let mut prng = seed;
        for _ in 0..r.turns {
            let a = g.rows[i];
            assert_eq!((a[1], a[2], a[3], a[5]), (s.enemy, s.energy, s.wave as i32, r.threat(s)));
            prng = prng.wrapping_mul(1664525).wrapping_add(1013904223);
            let mut action = prng as usize % 3;
            while a[7 + action] < 0 {
                action = (action + 1) % 3;
            }
            let old = s;
            s = r.step(s, action)?;
            i = a[7 + action] as usize;
            let new = g.rows[i];
            let card = &r.skills[action];
            let loss = if new[1] == 0 || new[3] != a[3] { 0 } else { (a[5] - card.guard).max(0) };
            let hp = ((old.hp + card.heal).min(r.hp) - loss).max(0);
            assert_eq!(hp, s.hp);
            assert_eq!(if hp == 0 { -1 } else { new[6] }, r.result(s));
            if r.result(s) != 0 {
                break;
            }
        }
    }
    Ok(())
}
#[test]
fn external_asset_import_and_battle_binding() -> Result<()> {
    let lib = fresh();
    let orig = lib.export(&lib.list()?[0].file)?;
    let file = lib.import(&orig, Some("external"))?;
    assert_eq!(fs::read(&orig)?, fs::read(lib.export(&file)?)?);
    let mut s = Nova::new(lib.clone())?;
    s.select(file.clone())?;
    assert!(s.is_model() && s.spec().is_none());
    s.mode(3)?;
    s.lab.edit(&lib, |r| r.model = file.clone())?;
    s.load_actors()?;
    assert_eq!(crate::battle::current(&lib)?.model, file);
    assert!(crate::imported::load(b"invalid data").is_err());
    fs::remove_dir_all(lib.0)?;
    Ok(())
}
#[test]
fn acp_stream_order_and_deny_permission() -> Result<()> {
    let messages=[
        json!({"id":1,"result":{"protocolVersion":1}}),
        json!({"id":2,"result":{"sessionId":"s1","configOptions":[{"id":"model","category":"model","options":[{"value":"a","name":"A"}]}]}}),
        json!({"id":3,"result":{}}),
        json!({"method":"session/request_permission","id":"op1","params":{}}),
        json!({"method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"hey"}}}}),
        json!({"method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"!"}}}}),
        json!({"id":4,"result":{"stopReason":"end_turn"}})
    ].iter().map(|m|m.to_string()).collect::<Vec<_>>().join("\n");
    let mut sent = vec![];
    assert_eq!(
        crate::acp::exchange(
            &mut sent,
            messages.as_bytes(),
            std::path::Path::new("/tmp"),
            "a",
            "example",
            false
        )?,
        "hey!"
    );
    let log = String::from_utf8(sent)?;
    assert!(log.contains("session/set_config_option") && log.contains("cancelled"));
    Ok(())
}

#[test]
fn scheduling_respects_capabilities_and_explicit_limits() -> Result<()> {
    use crate::routing::*;
    let mut cfg = Settings::default();
    let explicit = Target::new("Claude Code", "sonnet");
    cfg.set(3, Rule { priority: vec![explicit.clone()], auto: false })?;
    cfg.disabled.insert("Claude Code".into());
    assert!(resolve(&cfg, 3, false).candidates.is_empty());
    assert!(cfg.set(3, Rule { priority: vec![explicit.clone(), explicit], auto: true }).is_err());
    assert!(cfg.set(1, Rule { priority: vec![Target::new("DSH", "")], auto: false }).is_err());
    assert!(
        resolve(&cfg, 2, true)
            .candidates
            .iter()
            .all(|s| !matches!(s.provider.as_str(), "Antigravity" | "Grok Build" | "DSH" | "Claude Code"))
    );
    assert!(resolve(&cfg, 1, false).candidates.iter().all(|s| s.provider != FLOW));
    assert!(!cfg.rules[3].auto);
    Ok(())
}
#[test]
fn queue_merges_battle_requirements_and_tracks_selected_tasks() -> Result<()> {
    let make = |kind: &str, name: &str| crate::design::Task {
        role: String::new(),
        kind: kind.into(),
        name: name.into(),
        brief: name.into(),
    };
    let plan = crate::design::Plan {
        game: None,
        title: "群星".into(),
        pitch: String::new(),
        tasks: vec![
            make("battle", "第一波"),
            make("model", "主角"),
            make("battle", "第二波"),
            make("image", "背景"),
        ],
    };
    let settings = crate::routing::Settings::default();
    let jobs = crate::dispatch::jobs(&settings, &plan, false, &[])?;
    assert_eq!(jobs.iter().map(|j| j.kind).collect::<Vec<_>>(), vec![2, 1, 3]);
    assert_eq!(jobs[2].ids, vec![0, 2]);
    assert!(jobs[2].prompt.contains("第一波") && jobs[2].prompt.contains("第二波"));
    let chosen = crate::dispatch::jobs(&settings, &plan, true, &[1])?;
    assert_eq!(chosen.len(), 1);
    assert_eq!(chosen[0].kind, 1);
    assert!(crate::dispatch::jobs(&settings, &plan, true, &[999]).is_err());
    Ok(())
}

#[test]
fn portable_targets_package_without_accounts() -> Result<()> {
    let lib = Library::open(&std::env::temp_dir().join(format!("nova-portable-{}", stamp())), false)?;
    let rules = crate::battle::Rules::default();
    crate::battle::save(&lib, crate::battle::LIVE, &rules, None)?;
    let title = "A </script> & 飞船";
    let web = crate::package::build(&lib, "web", Some(title))?;
    let root = std::path::PathBuf::from(web["folder"].as_str().unwrap());
    let player = fs::read_to_string(root.join("index.html"))?;
    assert!(!player.contains(title));
    let script = fs::read_to_string(root.join("project.js"))?;
    let data: serde_json::Value = serde_json::from_str(
        script.strip_prefix("window.OP_PROJECT=").unwrap().trim().trim_end_matches(';'),
    )?;
    assert_eq!(data["title"], title);
    assert_eq!(data["refs"], json!([0, 1, 2, 2, 2]));
    assert_eq!(data["files"].as_array().unwrap().len(), 3);
    assert!(!data["shapes"].as_array().unwrap().is_empty());
    assert!(crate::package::build_with_appid(&lib, "wechat", None, Some("invalid")).is_err());
    crate::design::change_dimension(&lib, "2D")?;
    let mini = crate::package::build_with_appid(&lib, "wechat", None, Some(""))?;
    let root = std::path::PathBuf::from(mini["folder"].as_str().unwrap());
    let config: serde_json::Value = serde_json::from_slice(&fs::read(root.join("project.config.json"))?)?;
    assert_eq!(config["appid"], "");
    assert_eq!(config["compileType"], "miniprogram");
    assert!(root.join("pages/play/play.wxml").is_file());
    assert_eq!(mini["dimension"], "2D");
    fs::write(lib.0.join("dimension.txt"), b"2D\r\n")?;
    assert!(crate::design::flat(&lib));
    let mut archive = zip::ZipArchive::new(fs::File::open(mini["path"].as_str().unwrap())?)?;
    assert!(archive.by_name("pages/play/play.wxml").is_ok());
    assert!(archive.file_names().all(|n| !n.contains('\\') && !n.starts_with('/')));
    drop(archive);
    assert_eq!(mini["assets"], 3);
    assert!(fs::metadata(mini["path"].as_str().unwrap())?.len() < 2 * 1024 * 1024);
    fs::remove_dir_all(lib.0)?;
    Ok(())
}

#[test]
fn existing_projects_and_model_settings_stay_in_place() -> Result<()> {
    use crate::library::data_dir;
    let root = std::env::temp_dir().join(format!("opnova-compat-{}", stamp()));
    for (base, child, file) in
        [("Documents", "设计实验室", "game.md"), ("Library/Application Support", "", "dispatch.json")]
    {
        let parent = root.join(base);
        let new = parent.join("OP Nova").join(child);
        let old = parent.join("OP Forge").join(child);
        assert_eq!(data_dir(&parent, child), new);
        fs::create_dir_all(&old)?;
        fs::write(old.join(file), "existing")?;
        assert_eq!(data_dir(&parent, child), old);
        assert!(!new.exists());
        fs::create_dir_all(&new)?;
        assert_eq!(data_dir(&parent, child), new);
        assert_eq!(fs::read_to_string(old.join(file))?, "existing");
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn demo_is_an_independent_editable_project_with_live_replay() -> Result<()> {
    let root = std::env::temp_dir().join(format!("nova-demo-{}", stamp()));
    for flat in [true, false] {
        let lib = crate::demo::create(&root, flat)?;
        let mut app = Nova::new(lib.clone())?;
        assert_eq!(app.design.flat, flat);
        assert!(app.design.plan.is_some());
        app.mode(3)?;
        assert!(app.lab.applied);
        app.play_solution()?;
        assert!(app.immersive);
        app.advance_replay(2.)?;
        assert_eq!(app.lab.state.turn, 2);
        app.play_solution()?;
        assert!(app.replay.is_none());
        app.play_solution()?;
        app.advance_replay(24.)?;
        assert_eq!(app.lab.script.result(app.lab.state), 1);
        assert_eq!((app.lab.state.hp, app.lab.state.turn), (33, 11));
        let mini = crate::package::build_with_appid(&lib, "wechat", None, Some(""))?;
        assert_eq!(mini["assets"], 5);
        let web = crate::package::build(&lib, "web", None)?;
        assert_eq!(web["assets"], 5);
    }
    assert_eq!(fs::read_dir(&root)?.count(), 2);
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn simultaneous_sprite_and_background_imports_use_distinct_textures() -> Result<()> {
    use crate::art::Media;
    let root = std::env::temp_dir().join(format!("nova-texture-{}", stamp()));
    let lib = crate::demo::create(&root, true)?;
    let script = crate::battle::current(&lib)?;
    let fields = [script.sprite, script.background, script.waves[0].sprite.clone()];
    let when = std::time::SystemTime::now();
    for path in &fields {
        fs::OpenOptions::new().write(true).open(lib.0.join(path))?.set_modified(when)?;
    }
    let images: Vec<_> = lib.list()?.into_iter().filter(|e| fields.contains(&e.file)).collect();
    assert_eq!(images.len(), 3);
    assert!(images.iter().all(|e| e.revision == images[0].revision));
    let mut ids = std::collections::HashSet::new();
    for e in &images {
        let Media::Photo(_, id, _) = Media::load(&lib, e)? else { panic!("missing image") };
        assert!(ids.insert(id), "duplicate image ID for {}", e.file);
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn streamed_texture_reuploads_and_recovers_pixels() {
    use jian_ui::scene3d::{Texture3d, decode_texture};
    let encoded = include_bytes!("../assets/nova-mark-64.png");
    let source = decode_texture(encoded).unwrap();
    let streamed = Texture3d::streamed(encoded.to_vec(), decode_texture).unwrap();
    assert_eq!(streamed.size(), source.size());
    let uploaded = streamed.upload_pixels().unwrap();
    assert_eq!(uploaded.as_ref(), source.pixels());
    let weak = std::sync::Arc::downgrade(&uploaded);
    drop(uploaded);
    assert!(weak.upgrade().is_none(), "staging pixels still retained after upload");
    assert_eq!(streamed.upload_pixels().unwrap().as_ref(), source.pixels());
    assert_eq!(streamed.clone().pixels(), source.pixels());
    assert!(Texture3d::streamed(vec![0; 3], decode_texture).is_err());
}

#[cfg(target_os = "macos")]
#[test]
fn metal_capture_keeps_frames_and_updates_bones() -> Result<()> {
    use jian_ui::scene3d::{Mat4, Object3d, Scene3d, Vec3, VertexWeights};
    let mut scene = Scene3d::default();
    let mut o = Object3d::cuboid(1, Vec3::ZERO, Vec3::ONE, crate::art::c(0xfaa934));
    o.mesh = o
        .mesh
        .clone()
        .bind_skin(vec![VertexWeights::single(0); o.mesh.positions().len()].into(), 1)
        .unwrap();
    scene.objects.push(o);
    for width in [128u32, 129] {
        let mut host = WgpuWindowHost::new_offscreen(width, 96, 1.)?;
        scene.objects[0].mesh.pose_skin(&[Mat4::IDENTITY]).unwrap();
        let first = host.render_viewport_rgba8(&scene)?;
        assert_eq!(first.len(), width as usize * 96 * 4);
        let saved = first.to_vec();
        assert!(saved.chunks_exact(4).any(|p| p[3] > 0 && p[0] > 0));
        scene.objects[0].mesh.pose_skin(&[Mat4::from_translation(Vec3::X)]).unwrap();
        let second = host.render_viewport_rgba8(&scene)?;
        assert_ne!(&*first, &*second, "pose did not change");
        assert_eq!(&*first, saved.as_slice(), "an in-use frame was overwritten");
        drop(first);
        drop(second);
        scene.objects[0].mesh.pose_skin(&[Mat4::IDENTITY]).unwrap();
        let third = host.render_viewport_rgba8(&scene)?;
        assert_eq!(&*third, saved.as_slice());
    }
    Ok(())
}

#[test]
fn mirrored_skin_normals_follow_inverse_transpose() {
    use jian_ui::scene3d::{Mat4, Mesh3d, Vec3, VertexWeights};
    let n = Vec3::new(1., 2., 1.).normalize();
    let mesh = Mesh3d::new(vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]], vec![0, 1, 2])
        .unwrap()
        .with_normals(vec![n.to_array(); 3])
        .unwrap();
    for x in [-2., 2.] {
        let m = Mat4::from_rotation_y(0.3) * Mat4::from_scale(Vec3::new(x, 0.5, 1.5));
        let blended = VertexWeights { ids: [0, 1, 0, 0], weights: [0.4, 0.6, 0., 0.] };
        let deformed =
            mesh.skinned(&[VertexWeights::single(0), blended, VertexWeights::single(1)], &[m, m]).unwrap();
        let expected = m.inverse().transpose().transform_vector3(n).normalize();
        for normal in deformed.normals().unwrap() {
            assert!(Vec3::from(*normal).abs_diff_eq(expected, 1e-5));
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn metal_mirrored_rig_and_instance_match_baked_normals() -> Result<()> {
    use jian_ui::scene3d::{Mat4, Mesh3d, Object3d, Scene3d, Vec3, VertexWeights};
    let mut host = WgpuWindowHost::new_offscreen(128, 128, 1.)?;
    let source = [[-1., -1., 0.], [1., -1., 0.], [0., 1., 0.]];
    let n = Vec3::new(0.6, 0., 0.8);
    let mirror = Mat4::from_scale(Vec3::new(-1., 1., 1.));
    let build = |v: Vec<[f32; 3]>, normal: Vec3| {
        Mesh3d::new(v, vec![0, 1, 2])
            .unwrap()
            .with_normals(vec![normal.to_array(); 3])
            .unwrap()
            .with_colors(vec![[255, 255, 255, 255]; 3])
            .unwrap()
    };
    let mut scene = Scene3d::default();
    scene.light_direction = Vec3::new(-1., 0., 1.).normalize();
    let baked = build(source.map(|p| [-p[0], p[1], p[2]]).to_vec(), Vec3::new(-0.6, 0., 0.8));
    scene.objects.push(Object3d::new(1, baked, Mat4::IDENTITY, crate::art::c(0xffffff)));
    let reference = host.render_viewport_rgba8(&scene)?;
    let middle = (64 * 128 + 64) * 4;
    assert!(reference[middle] > 160);
    let base = build(source.to_vec(), n);
    scene.objects[0].mesh = base.clone();
    scene.objects[0].transform = mirror;
    let instanced = host.render_viewport_rgba8(&scene)?;
    scene.objects[0].transform = Mat4::IDENTITY;
    scene.objects[0].mesh = base.bind_skin(vec![VertexWeights::single(0); 3].into(), 1).unwrap();
    scene.objects[0].mesh.pose_skin(&[mirror]).unwrap();
    let skinned = host.render_viewport_rgba8(&scene)?;
    for frame in [&*instanced, &*skinned] {
        assert!(frame[middle].abs_diff(reference[middle]) <= 1);
    }
    Ok(())
}

#[test]
fn language_picker() -> Result<()> {
    // Exercise the actual click handlers in an isolated process so neither this
    // test nor a concurrent test can write to the user's language preferences.
    use crate::i18n::{self, Language};
    if std::env::var_os("OP_NOVA_TEST_LANGUAGE_HOME").is_none() {
        let root = std::env::temp_dir().join(format!("nova-picker-{}", stamp()));
        fs::create_dir_all(&root)?;
        let result = std::process::Command::new(std::env::current_exe()?)
            .args(["--exact", "checks::language_picker", "--nocapture"])
            .env("OP_NOVA_HOME", &root)
            .env("OP_NOVA_TEST_LANGUAGE_HOME", &root)
            .env("HOME", &root)
            .env("USERPROFILE", &root)
            .output()?;
        fs::remove_dir_all(&root)?;
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        return Ok(());
    }
    assert_eq!(std::env::var_os("OP_NOVA_HOME"), std::env::var_os("OP_NOVA_TEST_LANGUAGE_HOME"));
    i18n::select(Language::English)?;
    let lib = Library::open(&crate::tools::support().join("My project"), true)?;
    let mut app = Nova::new(lib.clone())?;
    assert!(!app.discovery.scanning());
    app.title_inset = 78.;
    let mut host = WgpuWindowHost::new_offscreen(1100, 704, 1.)?;
    let view = host.new_entity(|_| app);
    host.mount_root_view(&view);
    let click = |host: &mut WgpuWindowHost, id: ElementId| -> Result<()> {
        let _ = host.render_offscreen_rgba8()?;
        let r = host.window().element_bounds(&id).unwrap_or_else(|| panic!("missing {id:?}"));
        assert!(host.click(r.origin + r.size * 0.5), "{id:?}");
        Ok(())
    };
    let snap = |host: &mut WgpuWindowHost, name: &str| -> Result<()> {
        if let Ok(dir) = std::env::var("OP_NOVA_QA") {
            fs::create_dir_all(&dir)?;
            let (_, pixels) = host.render_offscreen_rgba8()?;
            image::save_buffer(format!("{dir}/{name}.png"), &pixels, 1100, 704, image::ColorType::Rgba8)?;
        }
        Ok(())
    };
    snap(&mut host, "en-home")?;
    click(&mut host, "open-demo".into())?;
    snap(&mut host, "en-survival")?;
    click(&mut host, "survival-edit".into())?;
    snap(&mut host, "en-survival-settings")?;
    click(&mut host, "survival-apply".into())?;
    click(&mut host, "survival-exit".into())?;
    click(&mut host, "language".into())?;
    snap(&mut host, "en-language")?;
    click(&mut host, ("option", 1).into())?;
    assert_eq!(i18n::current(), Language::Chinese);
    snap(&mut host, "zh-home")?;
    click(&mut host, "example".into())?;
    let original = crate::design::brief(&lib)?;
    assert!(original.contains("飞船"));
    click(&mut host, "project".into())?;
    click(&mut host, ("option", 5).into())?;
    click(&mut host, ("option", 2).into())?;
    assert_eq!(i18n::current(), Language::English);
    assert_eq!(crate::design::brief(&lib)?, original);
    // Generate an offline test fixture without a provider call. The production UI
    // now takes a brief directly and no longer asks the player for a template.
    host.update_entity(&view, |s, cx| {
        s.local_plan(3).unwrap();
        cx.notify();
    });
    assert!(host.read_entity(&view, |s| s.design.plan.is_some()));
    assert_eq!(crate::design::brief(&lib)?, original);
    snap(&mut host, "en-plan")?;
    click(&mut host, "queue".into())?;
    snap(&mut host, "en-queue")?;
    click(&mut host, "routing-close".into())?;
    click(&mut host, ("mode", 3).into())?;
    click(&mut host, "package".into())?;
    snap(&mut host, "en-package")?;
    click(&mut host, "close".into())?;
    click(&mut host, ("attack", 0).into())?;
    click(&mut host, "project".into())?;
    click(&mut host, ("option", 5).into())?;
    click(&mut host, ("option", 0).into())?;
    assert_eq!(i18n::current(), Language::System);
    assert_eq!(host.read_entity(&view, |s| s.lab.state.turn), 2);
    assert_eq!(fs::read_to_string(crate::tools::support().join("language.txt"))?, "system");
    click(&mut host, "project".into())?;
    click(&mut host, ("option", 5).into())?;
    click(&mut host, ("option", 2).into())?;
    click(&mut host, "project".into())?;
    click(&mut host, ("option", 3).into())?;
    assert_eq!(host.read_entity(&view, |s| s.lab.script.title.clone()), "Orbital Defense");
    snap(&mut host, "en-orbital")?;
    click(&mut host, "package".into())?;
    snap(&mut host, "en-game-package")?;
    Ok(())
}
#[test]
fn all_language_surfaces() -> Result<()> {
    use crate::i18n::{self, Language};
    if std::env::var_os("OP_NOVA_LOCALE_TEST").is_none() {
        let root = std::env::temp_dir().join(format!("nova-i18n-{}", stamp()));
        fs::create_dir_all(&root)?;
        let result = std::process::Command::new(std::env::current_exe()?)
            .args(["--exact", "checks::all_language_surfaces", "--nocapture"])
            .env("OP_NOVA_LOCALE_TEST", "1")
            .env("OP_NOVA_HOME", &root)
            .env("HOME", &root)
            .env("USERPROFILE", &root)
            .output()?;
        fs::remove_dir_all(&root)?;
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        return Ok(());
    }
    let root = crate::tools::support();
    let mut host = WgpuWindowHost::new_offscreen(1100, 704, 1.)?;
    let mut app = Nova::new(Library::open(&root.join("Game"), true)?)?;
    assert!(!app.discovery.scanning());
    app.title_inset = 78.;
    let v = host.new_entity(|_| app);
    host.mount_root_view(&v);
    let snap = |h: &mut WgpuWindowHost, tag: &str| -> Result<()> {
        let (_, pixels) = h.render_offscreen_rgba8()?;
        if let Ok(d) = std::env::var("OP_NOVA_QA") {
            fs::create_dir_all(&d)?;
            image::save_buffer(
                format!("{d}/locale-{tag}.png"),
                &pixels,
                1100,
                704,
                image::ColorType::Rgba8,
            )?;
        }
        Ok(())
    };
    for (i, &language) in Language::OPTIONS.iter().enumerate().skip(1) {
        host.update_entity(&v, |s, cx| {
            s.open_menu(Menu::Language);
            cx.notify()
        });
        if i == 2 {
            snap(&mut host, "picker")?;
        } else {
            let _ = host.render_offscreen_rgba8()?;
        }
        let r = host.window().element_bounds(&("option", i).into()).expect("language button");
        assert!(host.click(r.origin + r.size * 0.5));
        assert_eq!(i18n::current(), language);
        snap(&mut host, language.code())?;
        let area = |id: &'static str| {
            host.window()
                .element_bounds(&id.into())
                .unwrap_or_else(|| panic!("missing {id} in {language:?}"))
        };
        let card = area("design-card");
        let tabs = area("dimension");
        let create = area("split");
        let brief = area("brief");
        let example = area("example");
        for id in ["routing", "workspace", "open-demo", "run-game", "example", "split", "paste-visual"] {
            let r = area(id);
            assert!((28.0..=32.0).contains(&r.size.y), "{language:?} {id} {r:?}");
        }
        for pair in
            ["project", "language", "routing", "developer", "open-demo", "workspace", "run-game"].windows(2)
        {
            let a = area(pair[0]);
            assert!(a.origin.x + a.size.x + 3. <= area(pair[1]).origin.x, "{language:?} {pair:?}");
        }
        assert!(area("paste-visual").origin.x + area("paste-visual").size.x + 8. <= create.origin.x);
        if language == Language::Chinese {
            assert!(create.size.x <= 150. && example.size.x <= 106.);
        }
        assert!(tabs.origin.x > card.origin.x + card.size.x * 0.37, "{language:?} {tabs:?}");
        assert!(
            (tabs.origin.x + tabs.size.x - create.origin.x - create.size.x).abs() <= 1.,
            "{language:?}"
        );
        assert!(card.origin.y + card.size.y - create.origin.y - create.size.y >= 20., "{language:?}");
        assert!(brief.origin.y + brief.size.y - example.origin.y - example.size.y >= 10., "{language:?}");
        assert!(
            area("routing").origin.x >= area("project").origin.x + area("project").size.x,
            "{language:?}"
        );
        host.update_entity(&v, |s, cx| {
            s.select_channel(i % crate::publish::CHANNELS.len()).unwrap();
            cx.notify()
        });
        snap(&mut host, &format!("{}-publish", language.code()))?;
        let build = host.window().element_bounds(&"channel-build".into()).unwrap();
        assert!(build.size.y <= 32. && build.origin.x + build.size.x <= 1100.);
    }
    Ok(())
}

#[test]
fn interactive_workspace_creator_handoffs() -> Result<()> {
    let root = fresh();
    let game = crate::starter::create(&root, 2, "3D")?;
    let mut nova = Nova::new(game)?;
    nova.select_channel(0)?;
    let mut host = WgpuWindowHost::new_offscreen(1100, 704, 1.)?;
    let view = host.new_entity(|_| nova);
    host.mount_root_view(&view);
    let click = |h: &mut WgpuWindowHost, id: ElementId| -> Result<()> {
        h.render_offscreen_rgba8()?;
        let r = h.window().element_bounds(&id).unwrap_or_else(|| panic!("missing {id:?}"));
        assert!(h.click(r.origin + r.size * 0.5));
        Ok(())
    };
    for (i, target) in crate::publish::CHANNELS.iter().enumerate().skip(5) {
        click(&mut host, ("publish-channel", i).into())?;
        assert_eq!(host.read_entity(&view, |s| s.publishing.selected), i);
        click(&mut host, "channel-build".into())?;
        for _ in 0..600 {
            if !host.read_entity(&view, |s| s.publishing.pending) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
            host.update_entity(&view, |s, _| s.tick())?;
        }
        host.read_entity(&view, |s| {
            let p = &s.publishing;
            assert_eq!(p.info["state"], "prepared", "{} {}", target, p.message);
            assert_eq!(p.info["channel"], *target);
            assert_eq!(p.info["upload"], "manual");
            assert!(p.info.get("receipt").is_none());
            assert!(p.info["prompt"].as_str().unwrap().contains(&s.design.plan.as_ref().unwrap().title));
            assert!(p.preview.is_some());
        });
        let (_, rgba) = host.render_offscreen_rgba8()?;
        if let Ok(dir) = std::env::var("OP_NOVA_QA") {
            fs::create_dir_all(&dir)?;
            image::save_buffer(
                format!("{dir}/handoff-{target}.png"),
                &rgba,
                1100,
                704,
                image::ColorType::Rgba8,
            )?;
        }
        for id in
            ["channel-site", "channel-guide", "copy-prompt", "show-kit", "show-package", "channel-build"]
        {
            let r =
                host.window().element_bounds(&id.into()).unwrap_or_else(|| panic!("missing {target} {id}"));
            assert!(r.origin.x >= 0. && r.origin.x + r.size.x <= 1100. && r.origin.y + r.size.y <= 704.);
        }
        assert!(host.window().element_bounds(&"channel-upload".into()).is_none());
    }
    fs::remove_dir_all(root.0)?;
    Ok(())
}
