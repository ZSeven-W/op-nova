use crate::{
    api, design,
    library::{Library, stamp},
    play::Game,
    project, starter,
    studio::Nova,
    trial,
};
use anyhow::Result;
use serde_json::{Value, json};
use std::fs;

struct Temp(Library);
impl Temp {
    fn new() -> Result<Self> {
        Ok(Self(Library::open(&std::env::temp_dir().join(format!("nova-trials-{}", stamp())), false)?))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0.0);
    }
}
fn call(lib: &Library, mut args: Value) -> Result<Value> {
    args["op"] = json!("draft");
    api::call(lib, "game", &args)
}
fn file(lib: &Library) -> Result<Vec<u8>> {
    Ok(fs::read(lib.path("plan.json")?)?)
}

#[test]
fn one_draft_keeps_the_original_playable_until_acceptance() -> Result<()> {
    let root = Temp::new()?;
    for dim in ["2D", "3D"] {
        let project = starter::create(&root.0, 0, dim)?;
        let saved = file(&project)?;
        let bindings = project::art(&project)?;
        let alternate = project.import(&project.path(&bindings["hero"])?, Some("Alternative"))?;
        assert_eq!(call(&project, json!({}))?["state"], "none");
        let first = call(&project, json!({"action":"start"}))?;
        assert_eq!(call(&project, json!({"action":"start"}))?, first);
        let second = call(
            &project,
            json!({"action":"edit","revision":first["revision"],"values":{"goal":3},"bindings":{"hero":alternate}}),
        )?;
        assert_eq!(second["art"]["hero"], alternate);
        assert_eq!(second["program"]["parameters"][1]["value"], 3);
        assert_ne!(first["revision"], second["revision"]);
        assert!(call(&project, json!({"action":"accept","revision":first["revision"]})).is_err());
        assert_eq!(second, call(&project, json!({"action":"status"}))?);
        let reopened = Library::open(&project.0, false)?;
        assert_eq!(call(&reopened, json!({"action":"start"}))?, second);
        assert_eq!(file(&project)?, saved);
        assert_eq!(project::art(&project)?, bindings);
        let mut app = Nova::new(reopened)?;
        app.preview_saved_draft()?;
        assert_eq!(app.session.as_ref().unwrap().art["hero"], alternate);
        let goal = |app: &Nova, val: &str| {
            app.session
                .as_ref()
                .unwrap()
                .machine
                .as_ref()
                .unwrap()
                .commands
                .iter()
                .any(|v| v[0] == "text" && v[1] == val)
        };
        assert!(goal(&app, "0 / 3"));
        app.stop_game()?;
        app.start_game()?;
        assert!(goal(&app, "0 / 12"));
        app.stop_game()?;
        assert_eq!(
            call(&project, json!({"action":"accept","revision":second["revision"]}))?["state"],
            "accepted"
        );
        assert!(!trial::pending(&project));
        let current: Value = serde_json::from_slice(&file(&project)?)?;
        let old: Value = serde_json::from_slice(&saved)?;
        assert_eq!(current["art"]["hero"], alternate);
        assert_eq!(current["plan"]["game"]["parameters"][1]["value"], 3);
        for k in ["source", "dimension", "prior", "references"] {
            assert_eq!(current[k], old[k]);
        }
        assert_eq!(old["plan"]["tasks"], current["plan"]["tasks"]);
        assert_eq!(old["plan"]["game"]["code"], current["plan"]["game"]["code"]);
        assert_eq!(current["art"]["background"], old["art"]["background"]);
        app.start_game()?;
        assert!(goal(&app, "0 / 3"));
        let next = call(&project, json!({"action":"start"}))?;
        let next = call(
            &project,
            json!({"action":"edit","revision":next["revision"],"bindings":{"hero":bindings["hero"]},"values":{"goal":null}}),
        )?;
        assert_eq!(
            call(&project, json!({"action":"discard","revision":next["revision"]}))?["state"],
            "discarded"
        );
        assert_eq!(current, serde_json::from_slice::<Value>(&file(&project)?)?);
    }
    Ok(())
}

#[test]
fn invalid_edits_do_not_damage_a_good_draft_or_its_source() -> Result<()> {
    let parent = Temp::new()?;
    let lib = starter::create(&parent.0, 0, "3D")?;
    let original = file(&lib)?;
    let draft = call(&lib, json!({"action":"start"}))?;
    let rev = &draft["revision"];
    let fail = |mut v: Value| -> Result<()> {
        v["action"] = json!("edit");
        v["revision"] = rev.clone();
        assert!(call(&lib, v.clone()).is_err(), "{v}");
        assert_eq!(draft, call(&lib, json!({}))?);
        assert_eq!(original, file(&lib)?);
        Ok(())
    };
    fail(json!({"values":{"speed":100}}))?;
    fail(json!({"bindings":{"hero":"../model.glb"}}))?;
    fail(json!({"bindings":{"bad":null},"values":{"speed":4}}))?;
    fail(json!({"bindings":{"hero":draft["art"]["background"]}}))?;
    fail(json!({"patch":{"edits":[{"before":"g.","after":"broken."}]}}))?;
    fail(json!({"patch":{"edits":[{"before":"unknown_unique_marker","after":"foo"}]}}))?;
    fail(json!({"patch":{"edits":[{"before":"const theme=","after":"["}]}}))?;
    fail(
        json!({"patch":{"edits":[{"before":"const theme=","after":"let theme="},{"before":"theme=0","after":"theme=4"}]}}),
    )?;
    fail(json!({"patch":{"code":"replacement script"}}))?;
    fail(json!({"patch":{"values":{"other":17},"controls":"turn"}}))?;
    fail(json!({"patch":{"summary":"only a message"}}))?;
    assert!(call(&lib, json!({"action":"discard"})).is_err());
    let changed = call(
        &lib,
        json!({"action":"edit","revision":rev,"patch":{"edits":[{"before":"const theme=0","after":"const theme=0 /*保留*/"}],"summary":"只加一行说明"},"values":{"goal":4}}),
    )?;
    assert!(changed["program"]["code"].as_str().unwrap().contains("/*保留*/"));
    assert_eq!(changed["art"], draft["art"]);
    assert_eq!(changed["program"]["parameters"][1]["value"], 4);
    assert_eq!(original, file(&lib)?);
    let reopen = trial::current(&lib, None)?.1;
    let request = reopen.request("请调整开火节奏")?;
    assert!(request.contains("请调整开火节奏") && request.contains("bound_roles"));
    assert!(!request.contains(draft["art"]["hero"].as_str().unwrap()));
    assert!(!request.contains(&lib.0.display().to_string()));
    assert!(!request.contains(&design::brief(&lib)?));
    Ok(())
}

#[test]
fn concurrent_changes_keep_both_versions_and_block_overwrite() -> Result<()> {
    let parent = Temp::new()?;
    for kind in ["plan", "brief", "binding", "media", "dimension", "reference"] {
        let lib = starter::create(&parent.0, 0, "3D")?;
        let first = call(&lib, json!({"action":"start"}))?;
        let edit = call(&lib, json!({"action":"edit","revision":first["revision"],"values":{"goal":6}}))?;
        let rev = &edit["revision"];
        match kind {
            "plan" => {
                api::call(&lib, "game", &json!({"op":"tune","values":{"lives":8}}))?;
            }
            "brief" => fs::write(lib.path("game.md")?, "A completely new brief")?,
            "binding" => {
                api::call(&lib, "game", &json!({"op":"bind","role":"hero","file":first["art"]["enemy"]}))?;
            }
            "media" => fs::write(lib.path(first["art"]["hero"].as_str().unwrap())?, b"unexpected change")?,
            "dimension" => design::change_dimension(&lib, "auto")?,
            _ => {
                let dir = lib.0.join(".forge/references/42");
                fs::create_dir_all(&dir)?;
                fs::write(dir.join("0.jpg"), include_bytes!("../assets/nova-mark-64.png"))?;
                fs::write(
                    lib.0.join(".forge/references/list.json"),
                    r#"[{"id":"42","name":"photo","frames":1,"video":false}]"#,
                )?;
            }
        }
        let changed = file(&lib)?;
        assert_eq!(call(&lib, json!({}))?["conflict"], true, "{kind}");
        assert!(call(&lib, json!({"action":"accept","revision":rev})).is_err(), "{kind}");
        assert!(call(&lib, json!({"action":"edit","revision":rev,"values":{"goal":5}})).is_err());
        assert!(trial::pending(&lib));
        call(&lib, json!({"action":"discard","revision":rev}))?;
        assert!(!trial::pending(&lib));
        assert_eq!(changed, file(&lib)?);
    }
    Ok(())
}
#[test]
fn web_export_uses_only_the_chosen_edition_and_bindings() -> Result<()> {
    let root = Temp::new()?;
    for dim in ["2D", "3D"] {
        let project = starter::create(&root.0, 2, dim)?;
        let saved = file(&project)?;
        let original = api::call(&project, "package", &json!({"target":"web"}))?;
        let read = |info: &Value| -> Result<Vec<u8>> {
            Ok(fs::read(std::path::Path::new(info["folder"].as_str().unwrap()).join("game.js"))?)
        };
        let before = read(&original)?;
        let first = call(&project, json!({"action":"start"}))?;
        let art = project::art(&project)?;
        let next =
            art.values().find(|f| f.as_str() != art["hero"] && f.as_str() != art["background"]).unwrap();
        let d = call(
            &project,
            json!({"action":"edit","revision":first["revision"],
                                  "bindings":{"hero":next},"values":{"goal":3}}),
        )?;
        assert!(call(&project, json!({"action":"export","revision":first["revision"]})).is_err());
        let build = call(&project, json!({"action":"export","revision":d["revision"]}))?;
        assert_eq!(build["target"], "web");
        assert_eq!(build["edition"], "draft");
        assert_eq!(build["revision"], d["revision"]);
        assert!(build["path"].as_str().unwrap().ends_with("web-draft.zip"));
        assert_eq!(build["assets"].as_u64().unwrap() + 1, original["assets"]);
        assert!(build.get("handoff").is_none());
        let diff = read(&build)?;
        assert_ne!(before, diff);
        let source = std::str::from_utf8(&diff)?;
        assert!(source.contains(r#""goal":3"#));
        assert!(!source.contains("game-draft.json"));
        assert!(!source.contains(next));
        assert_eq!(d, call(&project, json!({"action":"status"}))?);
        assert_eq!(saved, file(&project)?);
        let normal = api::call(&project, "package", &json!({"target":"web"}))?;
        assert_eq!(normal["edition"], "original");
        assert_eq!(normal["draft_pending"], true);
        assert_eq!(before, read(&normal)?);
        call(&project, json!({"action":"accept","revision":d["revision"]}))?;
        let accepted = api::call(&project, "package", &json!({"target":"web"}))?;
        assert!(accepted.get("draft_pending").is_none());
        assert_eq!(diff, read(&accepted)?);
    }
    Ok(())
}

#[test]
fn older_script_without_tuning_can_still_be_revised() -> Result<()> {
    let temp = Temp::new()?;
    let lib = &temp.0;
    let code =
        include_str!("../docs/geometry.md").split_once("```js").unwrap().1.split_once("```").unwrap().0;
    let doc = json!({"source":"v0.3.1","dimension":"3D","plan":{"title":"Geometry","pitch":"Old project","game":{
        "kind":"script","controls":"Aim","goal":"Look","systems":["picking"],"code":code
    },"tasks":[{"name":"sky","kind":"image","role":"background","brief":"dusk"}]}});
    fs::write(lib.0.join("game.md"), "v0.3.1")?;
    fs::write(lib.0.join("plan.json"), serde_json::to_vec(&doc)?)?;
    let s = call(lib, json!({"action":"start"}))?;
    let edit = call(
        lib,
        json!({"action":"edit","revision":s["revision"],"patch":{"edits":[{"before":"#30eacc","after":"#4488ff"}]}}),
    )?;
    call(lib, json!({"action":"accept","revision":edit["revision"]}))?;
    let plan = design::Design::load(lib)?.plan.unwrap();
    let Some(Game::Script { program }) = plan.game else { panic!("script lost") };
    assert_eq!(program.code, code.replace("#30eacc", "#4488ff"));
    assert!(program.parameters.is_empty());
    assert_eq!(program.dimension()?, "3D");
    Ok(())
}

#[test]
fn cached_draft_edits_are_identical_and_detect_file_changes() -> Result<()> {
    let root = Temp::new()?;
    for dim in ["2D", "3D"] {
        let project = starter::create(&root.0, 2, dim)?;
        let saved = file(&project)?;
        let mut app = Nova::new(project.clone())?;
        app.open_trial()?;
        let mut times = [Vec::new(), Vec::new()];
        for (i, duration) in times.iter_mut().enumerate() {
            for speed in [7, 6, 8, 7, 3, 6] {
                let values = json!({"speed":speed});
                let rev = app.trial.as_ref().unwrap().draft.revision();
                let start = std::time::Instant::now();
                let updated =
                    trial::edit(&project, &rev, None, Some(&values), None, (i == 1).then_some(&app.cache))?;
                duration.push(start.elapsed().as_micros());
                assert_eq!(updated.program.parameters[0].current(), speed);
                app.trial.as_mut().unwrap().draft = updated;
            }
            duration.sort_unstable();
            assert!(!app.trial.as_ref().unwrap().modified());
        }
        eprintln!("{dim} draft step median (us), reload {} / cached {}", times[0][3], times[1][3]);
        let media = project::art(&project)?;
        assert!(app.cache.contains_key(&media["hero"]));
        fs::write(project.path(&media["hero"])?, b"changed externally")?;
        assert!(app.trial_edit(Some(&json!({"speed":7})), None).is_err());
        assert_eq!(saved, file(&project)?);
        assert!(trial::pending(&project));
    }
    Ok(())
}

#[test]
fn interactive_workspace_script_draft() -> Result<()> {
    use jian_ui::{ElementId, WgpuWindowHost};
    use winit::keyboard::{Key, ModifiersState, NamedKey};
    let temp = Temp::new()?;
    for (w, h, idea, dim) in [(1100, 704, 2, "3D"), (1440, 900, 0, "2D")] {
        let project = starter::create(&temp.0, idea, dim)?;
        let original = file(&project)?;
        let mut host = WgpuWindowHost::new_offscreen(w, h, 1.)?;
        let mut nova = Nova::new(project.clone())?;
        nova.title_inset = 76.;
        let v = host.new_entity(|_| nova);
        host.mount_root_view(&v);
        let snap = |host: &mut WgpuWindowHost, label: &str| -> Result<()> {
            let (_, pixels) = host.render_offscreen_rgba8()?;
            if let Ok(dir) = std::env::var("OP_NOVA_QA") {
                fs::create_dir_all(&dir)?;
                image::save_buffer(
                    format!("{dir}/trial-{dim}-{label}.png"),
                    &pixels,
                    w,
                    h,
                    image::ColorType::Rgba8,
                )?;
            }
            Ok(())
        };
        let click = |host: &mut WgpuWindowHost, id: ElementId| -> Result<()> {
            let _ = host.render_offscreen_rgba8()?;
            let r = host.window().element_bounds(&id).unwrap_or_else(|| {
                panic!("missing {id:?}: {}", host.read_entity(&v, |s| s.status.clone()))
            });
            assert!(
                r.origin.x >= 0.
                    && r.origin.y >= 0.
                    && r.origin.x + r.size.x <= w as f32
                    && r.origin.y + r.size.y <= h as f32,
                "{id:?} {r:?}"
            );
            assert!(host.click(r.origin + r.size * 0.5), "{id:?}");
            Ok(())
        };
        let press = |host: &mut WgpuWindowHost, k: NamedKey| -> Result<()> {
            host.update_entity(&v, |s, cx| {
                let result = crate::desktop::key(s, &Key::Named(k), None, ModifiersState::empty());
                cx.notify();
                result
            })
        };
        snap(&mut host, "design")?;
        let list = host.window().element_bounds(&"task-list".into()).unwrap();
        let last = if dim == "3D" { 4usize } else { 2usize };
        let row = host.window().element_bounds(&("task", last).into()).unwrap();
        assert!(row.origin.y + row.size.y + 18. <= list.origin.y + list.size.y);
        assert!(host.window().element_bounds(&"task-next".into()).is_none());
        click(&mut host, "open-trial".into())?;
        snap(&mut host, "start")?;
        click(&mut host, "draft-goal:dec".into())?;
        click(&mut host, "draft-speed:inc".into())?;
        snap(&mut host, "edited")?;
        let area = |id: &'static str| host.window().element_bounds(&id.into()).unwrap();
        let viewport = area("trial-viewport");
        let strip = area("trial-art-strip");
        let status = area("trial-summary");
        let export = area("draft-export");
        assert!(viewport.origin.y + viewport.size.y + 8. <= strip.origin.y);
        assert!(strip.origin.y + strip.size.y + 8. <= status.origin.y);
        assert!(status.origin.y + status.size.y >= h as f32 - 24.);
        assert!(status.contains(export.origin) && status.size.y <= 76.);
        let rev = trial::state(&project)?["revision"].clone();
        for index in [1usize, 0] {
            click(&mut host, ("trial-bound", index).into())?;
            assert!(host.read_entity(&v, |s| {
                s.trial.as_ref().is_some_and(|p| p.section == 1 && p.role == index && p.page == 0)
            }));
        }
        click(&mut host, "revise:values".into())?;
        assert_eq!(trial::state(&project)?["revision"], rev);
        assert_eq!(file(&project)?, original);
        assert_eq!(
            host.read_entity(&v, |s| s.trial.as_ref().unwrap().draft.program.parameters[0].current()),
            7
        );
        click(&mut host, "version:base".into())?;
        assert!(host.read_entity(&v, |s| s.trial.as_ref().unwrap().original));
        snap(&mut host, "compare")?;
        assert!(host.window().element_bounds(&("trial-bound", 1usize).into()).is_none());
        assert!(host.window().element_bounds(&"draft-speed:inc".into()).is_none());
        assert!(host.window().element_bounds(&"draft-export".into()).is_none());
        press(&mut host, NamedKey::F5)?;
        let speed = |host: &WgpuWindowHost| {
            host.read_entity(&v, |s| {
                let Game::Script { program } = &s.session.as_ref().unwrap().game else { panic!() };
                program.parameters[0].current()
            })
        };
        assert_eq!(speed(&host), 6);
        press(&mut host, NamedKey::Escape)?;
        click(&mut host, "version:draft".into())?;
        click(&mut host, "draft-play".into())?;
        assert_eq!(speed(&host), 7);
        snap(&mut host, "play")?;
        click(&mut host, "play-stop".into())?;
        click(&mut host, "revise:media".into())?;
        snap(&mut host, "media")?;
        click(&mut host, "role-next".into())?;
        snap(&mut host, "choices")?;
        let hero = |host: &WgpuWindowHost| {
            host.read_entity(&v, |s| s.trial.as_ref().unwrap().draft.art["hero"].clone())
        };
        let before = hero(&host);
        click(&mut host, ("draft-asset", 1usize).into())?;
        if hero(&host) == before {
            click(&mut host, ("draft-asset", 0usize).into())?;
        }
        assert_ne!(before, hero(&host));
        snap(&mut host, "swapped")?;
        click(&mut host, "asset-reset".into())?;
        assert_eq!(before, hero(&host));
        assert_eq!(original, file(&project)?);
        click(&mut host, "revise:ai".into())?;
        click(&mut host, "draft-prompt".into())?;
        host.update_entity(&v, |s, cx| {
            s.type_str("我想让主角受击后无敌两秒，其他规则不变。");
            cx.notify();
        });
        press(&mut host, NamedKey::ArrowLeft)?;
        press(&mut host, NamedKey::Backspace)?;
        assert!(host.read_entity(&v, |s| s.trial.as_ref().unwrap().prompt.value().ends_with("不。")));
        host.update_entity(&v, |s, cx| {
            s.type_str("变");
            cx.notify()
        });
        snap(&mut host, "ai")?;
        assert_eq!(design::brief(&project)?, serde_json::from_slice::<Value>(&original)?["source"]);
        click(&mut host, "trial-back".into())?;
        snap(&mut host, "closed")?;
        assert!(host.window().element_bounds(&"tune-speed:inc".into()).is_none());
        assert!(host.read_entity(&v, |s| s.trial.is_none() && s.draft_pending));
        click(&mut host, "open-trial".into())?;
        assert_eq!(
            host.read_entity(&v, |s| s.trial.as_ref().unwrap().draft.program.parameters[0].current()),
            7
        );
        click(&mut host, "trial-discard".into())?;
        snap(&mut host, "confirm")?;
        assert!(host.window().element_bounds(&("trial-bound", 1usize).into()).is_none());
        click(&mut host, "trial-cancel".into())?;
        assert!(trial::pending(&project));
        click(&mut host, "trial-accept".into())?;
        assert!(!trial::pending(&project));
        press(&mut host, NamedKey::F5)?;
        assert_eq!(speed(&host), 7);
        press(&mut host, NamedKey::Escape)?;
        let accepted = file(&project)?;
        click(&mut host, "open-trial".into())?;
        click(&mut host, "draft-speed:dec".into())?;
        click(&mut host, "trial-discard".into())?;
        click(&mut host, "trial-discard".into())?;
        assert_eq!(accepted, file(&project)?);
        assert!(!trial::pending(&project));
    }
    Ok(())
}

#[test]
fn interactive_workspace_trial_locales() -> Result<()> {
    use crate::i18n::{self, Language};
    use jian_ui::WgpuWindowHost;
    let temp = Temp::new()?;
    let project = starter::create(&temp.0, 2, "3D")?;
    let mut app = Nova::new(project.clone())?;
    assert!(app.show_saved_trial().is_err() && !trial::pending(&project));
    app.title_inset = 76.;
    app.open_trial()?;
    app.trial_edit(Some(&json!({"goal":4})), None)?;
    let saved = trial::state(&project)?;
    let mut host = WgpuWindowHost::new_offscreen(1100, 704, 1.)?;
    let v = host.new_entity(|_| app);
    host.mount_root_view(&v);
    let old = i18n::current();
    for &language in &Language::OPTIONS[1..] {
        i18n::test_language(language);
        host.update_entity(&v, |s, cx| {
            let p = s.trial.as_mut().unwrap();
            p.section = 2;
            p.prompt.set_value("…");
            cx.notify();
        });
        let (_, pixels) = host.render_offscreen_rgba8()?;
        let bounds = |id: &'static str| {
            host.window().element_bounds(&id.into()).unwrap_or_else(|| panic!("{language:?} {id}"))
        };
        let end = |id: &'static str| {
            let b = bounds(id);
            b.origin.x + b.size.x
        };
        for (one, two) in [
            ("version:base", "version:draft"),
            ("version:draft", "phone-test"),
            ("phone-test", "draft-play"),
            ("trial-discard", "trial-accept"),
            ("revise:values", "revise:media"),
            ("revise:media", "revise:ai"),
        ] {
            assert!(end(one) + 2. <= bounds(two).origin.x, "{language:?} {one} overlaps {two}");
        }
        assert!(
            end("revise:ai") <= 1060. && end("trial-accept") <= 1080.,
            "{language:?} tabs or header clipped"
        );
        for id in ["trial-discard", "trial-accept", "draft-play", "phone-test", "draft-request"] {
            let r = bounds(id);
            assert!((28.0..=32.0).contains(&r.size.y), "{language:?} {id} {r:?}");
        }
        // The play label, keycap and padding all need space in the same row.
        let play_label = jian_ui::prelude::text(crate::i18n::tr("试玩草稿", "Play draft"))
            .size(12.5)
            .weight(580)
            .measured()
            .natural_width(host.window());
        assert!(bounds("draft-play").size.x >= play_label + 42., "{language:?} draft play clipped");
        let apply = bounds("trial-accept");
        assert!(apply.origin.y + apply.size.y <= 44.);
        if language.code() == "zh-CN" {
            assert!(apply.size.x <= 88., "{apply:?}");
            assert!(bounds("draft-play").size.x <= 134.);
        }
        let prompt = bounds("draft-prompt");
        let ask = bounds("draft-request");
        assert!(prompt.origin.y + prompt.size.y < ask.origin.y && ask.origin.y + ask.size.y <= 680.);
        if let Ok(dir) = std::env::var("OP_NOVA_QA") {
            fs::create_dir_all(&dir)?;
            image::save_buffer(
                format!("{dir}/trial-lang-{}.png", language.code()),
                &pixels,
                1100,
                704,
                image::ColorType::Rgba8,
            )?;
        }
    }
    i18n::test_language(old);
    assert_eq!(trial::state(&project)?, saved);
    Ok(())
}

#[test]
fn interactive_workspace_compact_controls_at_scale() -> Result<()> {
    use jian_ui::WgpuWindowHost;
    let temp = Temp::new()?;
    let project = starter::create(&temp.0, 2, "3D")?;
    let mut nova = Nova::new(project)?;
    nova.title_inset = 78.;
    let original = nova.design.plan.clone();
    let plan = nova.design.plan.as_mut().unwrap();
    plan.pitch = "长项目说明，换行之后仍要给任务清单和分页按钮留出空间。".repeat(3);
    plan.tasks.resize(11, plan.tasks[0].clone());
    let mut host = WgpuWindowHost::new_offscreen(2200, 1408, 2.)?;
    let v = host.new_entity(|_| nova);
    host.mount_root_view(&v);
    for page in 0..3 {
        host.render_offscreen_rgba8()?;
        let list = host.window().element_bounds(&"task-list".into()).unwrap();
        let last = host.window().element_bounds(&("task", (page * 5 + 4).min(10usize)).into()).unwrap();
        assert!(last.origin.y + last.size.y + 16. <= list.origin.y + list.size.y);
        if page < 2 {
            let next = host.window().element_bounds(&"task-next".into()).unwrap();
            assert!(host.click(next.origin + next.size * 0.5));
        }
    }
    // A taller window fits six rows and only two pages. The last task must still be reachable.
    host.resize(1440, 900, 1.)?;
    host.render_offscreen_rgba8()?;
    assert!(host.window().element_bounds(&("task", 10usize).into()).is_some());
    let prev = host.window().element_bounds(&"task-prev".into()).unwrap();
    assert!(host.click(prev.origin + prev.size * 0.5));
    host.render_offscreen_rgba8()?;
    assert!(host.window().element_bounds(&("task", 0usize).into()).is_some());
    host.update_entity(&v, |s, cx| -> Result<()> {
        s.design.plan = original;
        s.open_trial()?;
        s.trial_edit(Some(&json!({"goal":4})), None)?;
        cx.notify();
        Ok(())
    })?;
    // On a shallow display the quick strip must yield to the game.
    host.resize(1600, 704, 1.)?;
    host.render_offscreen_rgba8()?;
    assert!(host.window().element_bounds(&"trial-art-strip".into()).is_none());
    let game = host.window().element_bounds(&"trial-viewport".into()).unwrap();
    let footer = host.window().element_bounds(&"trial-summary".into()).unwrap();
    assert!(game.origin.y + game.size.y + 8. <= footer.origin.y);
    host.resize(2200, 1408, 2.)?;
    let (_, pixels) = host.render_offscreen_rgba8()?;
    if let Ok(dir) = std::env::var("OP_NOVA_QA") {
        fs::create_dir_all(&dir)?;
        image::save_buffer(
            format!("{dir}/trial-retina.png"),
            &pixels,
            2200,
            1408,
            image::ColorType::Rgba8,
        )?;
    }
    let apply = host.window().element_bounds(&"trial-accept".into()).unwrap();
    assert!(apply.size.y >= 30. && apply.origin.y + apply.size.y <= 44.);
    // The thin strip above the painted button is part of the hit target.
    assert!(host.click(jian_ui::Point2D::new(apply.origin.x + apply.size.x / 2., apply.origin.y + 1.)));
    assert!(host.read_entity(&v, |s| s.trial.is_none() && !s.draft_pending));
    Ok(())
}
