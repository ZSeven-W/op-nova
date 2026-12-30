use crate::{
    api, design,
    library::{Library, stamp},
    play::Game,
    program::{Machine, Program},
    starter,
    studio::Nova,
};
use anyhow::{Result, ensure};
use serde_json::json;
use std::fs;

fn root() -> Result<Library> {
    Library::open(&std::env::temp_dir().join(format!("nova-starter-{}", stamp())), false)
}

#[cfg(target_os = "macos")]
#[test]
fn desktop_package_name_only_changes_the_export() -> Result<()> {
    let parent = root()?;
    let project = starter::create(&parent, 0, "2D")?;
    let saved = fs::read(project.0.join("plan.json"))?;
    let build = |name: &str| api::call(&project, "package", &json!({"target":"macos","name":name}));
    let built = build("Nova Survivor")?;
    let app = std::path::Path::new(built["path"].as_str().unwrap());
    let data: crate::star_pack::Project =
        serde_json::from_slice(&fs::read(app.join("Contents/Resources/project.json"))?)?;
    assert_eq!(data.title, "Nova Survivor");
    assert_eq!(app.file_name().unwrap(), "NovaSurvivor.app");
    let info = fs::read_to_string(app.join("Contents/Info.plist"))?;
    assert!(info.contains("<key>CFBundleName</key><string>NovaSurvivor</string>"));
    assert!(info.contains("<key>CFBundleExecutable</key><string>NovaGame</string>"));
    assert!(build("   ").is_err());
    assert!(build("line\nbreak").is_err());
    assert_eq!(fs::read(project.0.join("plan.json"))?, saved);
    fs::remove_dir_all(parent.0)?;
    Ok(())
}

#[test]
fn bind_valid_project_asset_only() -> Result<()> {
    let parent = root()?;
    let project = starter::create(&parent, 0, "3D")?;
    let art = crate::project::art(&project)?;
    let bind =
        |role: &str, file: &str| api::call(&project, "game", &json!({"op":"bind","role":role,"file":file}));
    assert!(bind("background", &art["hero"]).is_err());
    assert!(bind("hero", &art["background"]).is_err());
    assert!(bind("hero", "../secret.glb").is_err());
    let broken = project.add("broken", "glb", b"invalid mesh")?;
    assert!(bind("hero", &broken).is_err());
    assert!(bind("no-slot", &art["hero"]).is_err());
    assert_eq!(art, crate::project::art(&project)?);
    let alt = project.import(&project.path(&art["hero"])?, Some("alternative"))?;
    assert_eq!(bind("hero", &alt)?["file"], alt);
    assert_eq!(api::call(&project, "game", &json!({}))?["art"]["hero"], alt);
    let mut doc = crate::project::document(&project)?.unwrap();
    let task =
        doc["plan"]["tasks"].as_array_mut().unwrap().iter_mut().find(|t| t["role"] == "enemy").unwrap();
    task["role"] = json!("item");
    crate::library::atomic(&project.0.join("plan.json"), &serde_json::to_vec(&doc)?)?;
    assert_eq!(bind("item", &alt)?["file"], alt);
    fs::remove_dir_all(&parent.0)?;
    Ok(())
}

#[test]
fn starters_are_separate_projects_and_tuning_preserves_assets() -> Result<()> {
    let lib = root()?;
    fs::write(lib.0.join("game.md"), "Do not overwrite")?;
    for id in 0..4 {
        for dim in ["2D", "3D"] {
            let game = starter::create(&lib, id, dim)?;
            let before = design::Design::load(&game)?.plan.unwrap();
            let Game::Script { program } = before.game.as_ref().unwrap() else { unreachable!() };
            assert_eq!(program.dimension()?, dim);
            let art = crate::project::art(&game)?;
            let mut m = Machine::new(program, &art)?;
            m.input.fire = true;
            for i in 0..90 {
                m.input.mx = (i * 11) as f32;
                m.input.my = 350.;
                m.step(1. / 60.)?;
                assert!(!m.commands.is_empty());
                assert!(m.end.is_none());
            }
            let args = json!({"op":"tune","values":{"speed":9,"goal":4}});
            let result = api::call(&game, "game", &args)?;
            assert_eq!(result["plan"]["game"]["parameters"][0]["value"], 9);
            assert_eq!(crate::project::art(&game)?, art);
            let after = design::Design::load(&game)?.plan.unwrap();
            let bytes = fs::read(game.path("plan.json")?)?;
            for invalid in [
                json!({"speed":30}),
                json!({"speed":5.5}),
                json!({"speed":"hi"}),
                json!({"other":4}),
                json!({"lives":0,"speed":5}),
            ] {
                assert!(crate::tuning::tune(&game, &after, &invalid).is_err());
            }
            assert!(crate::tuning::tune(&game, &before, &json!({"speed":4})).is_err());
            assert_eq!(bytes, fs::read(game.path("plan.json")?)?);
            let restored = crate::tuning::tune(&game, &after, &json!({"speed":null,"goal":null}))?;
            assert_eq!(before, restored);
        }
    }
    assert_eq!(design::brief(&lib)?, "Do not overwrite");
    fs::remove_dir_all(lib.0)?;
    Ok(())
}
fn spec(code: &str) -> Program {
    Program {
        portrait: false,
        systems: vec!["test".into()],
        code: code.into(),
        parameters: vec![],
        goal: "test".into(),
        controls: "tap".into(),
    }
}

#[test]
fn rect_batches_preserve_order_and_limits() -> Result<()> {
    let p = spec(
        r##"let x=0;function frame(dt,i,g){
        g.rect(x++,0,6,8,"#ff8833");g.rect(5,6,7,8,"#ff8833",4);
        g.circle(10,10,2,"#ffffff");g.rect(1,2,3,4,"#ff8833");
        g.rect(1,1,4,4,"#0088ff");g.text("ok",1,2);
    }"##,
    );
    let mut machine = Machine::new(&p, &Default::default())?;
    assert_eq!(machine.commands[0], json!(["rects", 0, 10, "#ff8833"]));
    assert_eq!(machine.commands[1][0], "circle");
    assert_eq!(machine.commands[2], json!(["rects", 10, 15, "#ff8833"]));
    assert_eq!(machine.commands[3], json!(["rects", 15, 20, "#0088ff"]));
    let old = machine.packed.clone();
    machine.step(1. / 60.)?;
    assert_eq!(old[0], 0.);
    assert_eq!(machine.packed[0], 1.);
    assert_eq!(old[9], 4.);
    let bad = spec(
        "let n=0;function frame(t,i,g){if(++n==1){g.rect(9,2,3,4,'#ffffff');g.rect(1,2,3,4,'#ffffff')}else g.rect(NaN,0,1,2,'#ffffff')}",
    );
    let mut m = Machine::new(&bad, &Default::default())?;
    assert!(m.step(1. / 60.).is_err());
    assert_eq!(m.packed.len(), 10);
    assert_eq!(m.packed[0], 9.);
    assert_eq!(m.commands[0][2], 10);
    for code in [
        "function frame(t,i,g){for(let j=0;j<4097;j++)g.rect(1,2,3,4,'#ffffff')}",
        "function frame(t,i,g){g.rect(NaN,2,3,4,'#ffffff')}",
    ] {
        assert!(Machine::new(&spec(code), &Default::default()).is_err());
    }
    Ok(())
}

#[test]
fn stationary_contacts_sweeps_and_orthographic_roundtrips() -> Result<()> {
    for portrait in [false, true] {
        let mut p = spec(
            r##"function frame(t,i,g){
            g.ortho(4,7,10,0,1,0,14);
            const a=g.project(1,0,0),b=g.project(-3,0,5),pt=g.unprojectY(b.x,b.y,0);
            if (!pt||Math.abs(pt.x+3)>1e-6||Math.abs(pt.z-5)>1e-6||a.scale!==b.scale)throw Error("ortho");
            if (g.sweepCircle(0,0,10,0,1,5,0,1)!==.3 ||
                g.sweepCircle(0,0,10,0,1,5,2,1)!==.5 ||
                g.sweepCircle(0,0,0,0,1,0,0,1)!==0 ||
                g.sweepCircle(0,0,-10,0,1,5,0,1)!==null ||
                g.sweepCircle(0,0,1,0,1,5,0,1)!==null)throw Error("contact");
            g.sphere(0,0,0,1,"#ffffff");
        }"##,
        );
        p.portrait = portrait;
        let m = Machine::new(&p, &Default::default())?;
        let sc = crate::space::build(&m.commands, &Default::default(), m.size.0 / m.size.1, &[])?;
        assert_eq!(sc.camera.orthographic_height, Some(14.));
    }
    Ok(())
}

#[test]
fn starter_editor_flow() -> Result<()> {
    use jian_ui::{ElementId, WgpuWindowHost};
    let root = root()?;
    let mut host = WgpuWindowHost::new_offscreen(1320, 816, 1.)?;
    let app = Nova::new(root.clone())?;
    let v = host.new_entity(|_| app);
    host.mount_root_view(&v);
    let snap = |h: &mut WgpuWindowHost, name: &str| -> Result<()> {
        let (_, img) = h.render_offscreen_rgba8()?;
        if let Ok(dir) = std::env::var("OP_NOVA_QA") {
            fs::create_dir_all(&dir)?;
            image::save_buffer(
                format!("{dir}/starter-{name}.png"),
                &img,
                1320,
                816,
                image::ColorType::Rgba8,
            )?;
        }
        Ok(())
    };
    let click = |h: &mut WgpuWindowHost, name: &'static str| -> Result<()> {
        let _ = h.render_offscreen_rgba8()?;
        let b =
            h.window().element_bounds(&ElementId::from(name)).unwrap_or_else(|| panic!("missing {name}"));
        ensure!(h.click(b.origin + b.size * 0.5), "no click on {name}");
        Ok(())
    };
    snap(&mut host, "home")?;
    click(&mut host, "play-idea")?;
    assert!(host.read_entity(&v, |s| s.session.is_some() && s.lib.0 != root.0));
    snap(&mut host, "action")?;
    click(&mut host, "play-stop")?;
    snap(&mut host, "panel")?;
    click(&mut host, "tune-speed:inc")?;
    let speed = |h: &WgpuWindowHost| {
        h.read_entity(&v, |s| {
            let Some(Game::Script { program }) = s.design.plan.as_ref().and_then(|p| p.game.as_ref())
            else {
                panic!()
            };
            program.parameters[0].current()
        })
    };
    assert_eq!(speed(&host), 7);
    click(&mut host, "run-plan")?;
    assert!(host.read_entity(&v, |s| s.session.is_some()));
    click(&mut host, "play-stop")?;
    click(&mut host, "tune-reset")?;
    assert_eq!(speed(&host), 6);
    fs::remove_dir_all(root.0)?;
    Ok(())
}

// Drive only normal player input using the target markers that are also
// visible to a player. A fixture that merely paints the HUD will time out.
#[test]
fn all_edited_starters_can_be_won() -> Result<()> {
    for id in 0..4 {
        for dimension in ["2D", "3D"] {
            let (plan, _) = starter::plan(id, dimension)?;
            let Some(Game::Script { mut program }) = plan.game else { unreachable!() };
            for (p, n) in program.parameters.iter_mut().zip([8, 3, 9]) {
                p.value = Some(n);
            }
            let mut game = Machine::new(&program, &Default::default())?;
            for _ in 0..750 {
                let marker = game.commands.iter().find(|c| match id {
                    0 => c[0] == "glow" && c[3] == 78,
                    1 => c[0] == "ring" && c[4] == "#fff776",
                    2 => c[0] == "glow" && c[3] == 77,
                    _ => c[0] == "glow" && c[4] == "#ffb8455d",
                });
                if let Some(c) = marker {
                    game.input.mx = c[1].as_f64().unwrap() as f32;
                    game.input.my = c[2].as_f64().unwrap() as f32;
                    game.input.fire = true;
                }
                game.step(1. / 30.)?;
                if game.end.is_some() {
                    break;
                }
            }
            assert!(matches!(game.end, Some((true, _))), "idea {id} {dimension} {:?}", game.end);
        }
    }
    Ok(())
}

#[test]
fn compact_starter_tunes_and_replays() -> Result<()> {
    use jian_ui::{ElementId, WgpuWindowHost};
    let lib = root()?;
    let mut host = WgpuWindowHost::new_offscreen(960, 704, 1.)?;
    let mut app = Nova::new(lib.clone())?;
    app.design.idea = 1;
    let v = host.new_entity(|_| app);
    host.mount_root_view(&v);
    for id in ["split", "play-stop", "open-tuning", "tune-goal:dec", "run-plan"] {
        host.render_offscreen_rgba8()?;
        let b = host.window().element_bounds(&ElementId::from(id)).unwrap_or_else(|| panic!("no {id}"));
        assert!(host.click(b.origin + b.size * 0.5), "{id}");
    }
    host.read_entity(&v, |s| {
        assert!(s.session.is_some());
        let Some(Game::Script { program }) = s.design.plan.as_ref().and_then(|p| p.game.as_ref()) else {
            unreachable!()
        };
        assert_eq!(program.parameters[1].current(), 6);
    });
    fs::remove_dir_all(lib.0)?;
    Ok(())
}

#[test]
fn dimension_tabs_follow_focus_clicks_and_external_edits() -> Result<()> {
    use jian_ui::{ElementId, WgpuWindowHost};
    use winit::keyboard::{Key, ModifiersState, NamedKey};
    let lib = root()?;
    let mut host = WgpuWindowHost::new_offscreen(1320, 816, 1.)?;
    let app = Nova::new(lib.clone())?;
    let view = host.new_entity(|_| app);
    host.mount_root_view(&view);
    let key = |h: &mut WgpuWindowHost, k| {
        crate::desktop::dimension_key(h, &view, &Key::Named(k), ModifiersState::empty(), false)
    };
    let bounds = |h: &WgpuWindowHost, id: &'static str| {
        h.window().element_bounds(&ElementId::from(id)).unwrap_or_else(|| panic!("missing {id}"))
    };
    let snap = |h: &mut WgpuWindowHost, mode: &str| -> Result<_> {
        let (_, img) = h.render_offscreen_rgba8()?;
        let tabs = ["dimension:auto", "dimension:2D", "dimension:3D"].map(|id| bounds(h, id));
        let track = bounds(h, "dimension");
        for tab in tabs {
            assert!(tab.size.x >= 73. && tab.size.y >= 32.);
            assert!(track.contains(tab.origin) && track.contains(tab.origin + tab.size));
        }
        for pair in tabs.windows(2) {
            let gap = pair[1].origin.x - pair[0].origin.x - pair[0].size.x;
            assert!((3.0..=5.0).contains(&gap), "gap={gap}");
        }
        assert_eq!(crate::design::preference(&lib), mode);
        h.read_entity(&view, |s| {
            assert_eq!(s.design.requested, mode);
            assert_eq!(s.starter.as_ref().unwrap().is3d, mode == "3D");
        });
        if let Ok(dir) = std::env::var("OP_NOVA_QA") {
            fs::create_dir_all(&dir)?;
            image::save_buffer(
                format!("{dir}/dimension-{mode}.png"),
                &img,
                1320,
                816,
                image::ColorType::Rgba8,
            )?;
        }
        Ok(tabs)
    };
    let positions = snap(&mut host, "auto")?;
    if let Ok(dir) = std::env::var("OP_NOVA_QA") {
        host.resize(2640, 1632, 2.)?;
        let (_, pixels) = host.render_offscreen_rgba8()?;
        let track = bounds(&host, "dimension");
        assert_eq!(positions[0], bounds(&host, "dimension:auto"));
        let (x, y) = (track.origin.x as u32 * 2 - 32, track.origin.y as u32 * 2 - 32);
        let (w, h) = (track.size.x as u32 * 2 + 64, track.size.y as u32 * 2 + 64);
        let pixels = image::RgbaImage::from_raw(2640, 1632, pixels).unwrap();
        image::imageops::crop_imm(&pixels, x, y, w, h)
            .to_image()
            .save(format!("{dir}/dimension-control.png"))?;
        host.resize(1320, 816, 1.)?;
        host.render_offscreen_rgba8()?;
    }
    assert!(!key(&mut host, NamedKey::ArrowRight));
    assert!(key(&mut host, NamedKey::Tab));
    assert!(key(&mut host, NamedKey::ArrowRight));
    assert_eq!(snap(&mut host, "2D")?, positions);
    let b = positions[2];
    assert!(host.click(b.origin + b.size * 0.5));
    assert_eq!(snap(&mut host, "3D")?, positions);
    // Switching from 3D to auto may leave the effective dimension unchanged.
    // The actual selection and the built-in preview must still update.
    crate::design::change_dimension(&lib, "auto")?;
    host.update_entity(&view, |s, cx| -> Result<()> {
        s.last_scan = std::time::Instant::now() - std::time::Duration::from_secs(2);
        assert!(s.tick()?);
        cx.notify();
        Ok(())
    })?;
    assert_eq!(snap(&mut host, "auto")?, positions);
    assert!(key(&mut host, NamedKey::Tab));
    assert!(host.read_entity(&view, |s| s.typing));
    assert!(!key(&mut host, NamedKey::ArrowRight));
    host.update_entity(&view, |s, cx| {
        s.type_str("追光");
        cx.notify();
    });
    host.render_offscreen_rgba8()?;
    let b = bounds(&host, "dimension:2D");
    assert!(host.click(b.origin + b.size * 0.5));
    assert_eq!(design::brief(&lib)?, "追光");
    assert_eq!(design::Design::load(&lib)?.requested, "2D");
    fs::remove_dir_all(lib.0)?;
    Ok(())
}

#[test]
fn starter_playback_has_bound_art_and_real_geometry() -> Result<()> {
    use jian_ui::WgpuWindowHost;
    let temp = root()?;
    let mut host = WgpuWindowHost::new_offscreen(1280, 768, 1.)?;
    for id in 0..4 {
        for dim in ["2D", "3D"] {
            let project = starter::create(&temp, id, dim)?;
            let mut nova = Nova::new(project.clone())?;
            nova.start_game()?;
            let mapping = crate::project::art(&project)?;
            assert!(mapping.contains_key("hero"));
            assert_eq!(mapping.len(), nova.design.plan.as_ref().unwrap().tasks.len());
            assert_eq!(mapping["hero"].ends_with(".glb"), dim == "3D");
            let view = host.new_entity(|_| nova);
            host.mount_root_view(&view);
            for n in 0..=210 {
                host.update_entity(&view, |s, cx| -> Result<()> {
                    let m = s.machine_mut().unwrap();
                    m.input.mx = 640. + 510. * (n as f32 * 0.032).sin();
                    m.input.my = 330. + 195. * (n as f32 * 0.042).cos();
                    m.input.fire = n % 120 < 74;
                    m.input.click = n % 120 == 0;
                    m.input.key("left", (74..96).contains(&(n % 120)));
                    m.input.key("right", n % 120 >= 96);
                    m.input.key("space", n % 173 == 10);
                    m.step(1. / 60.)?;
                    assert!(m.end.is_none());
                    if n == 0 {
                        assert_eq!(
                            m.commands.iter().any(|c| c[0] == "model" || c[0] == "swim"),
                            dim == "3D"
                        );
                    }
                    cx.notify();
                    Ok(())
                })?;
                if matches!(n, 0 | 45 | 130 | 210) {
                    let (_, bytes) = host.render_offscreen_rgba8()?;
                    if let Ok(dir) = std::env::var("OP_NOVA_QA") {
                        fs::create_dir_all(&dir)?;
                        let name = ["guard", "mail", "sonar", "tram"][id];
                        image::save_buffer(
                            format!("{dir}/{name}-{dim}-{n}.png"),
                            &bytes,
                            1280,
                            768,
                            image::ColorType::Rgba8,
                        )?;
                    }
                }
            }
        }
    }
    fs::remove_dir_all(&temp.0)?;
    Ok(())
}
