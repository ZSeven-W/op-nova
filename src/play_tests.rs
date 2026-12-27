use crate::{
    battle,
    design::{self, Plan, Task},
    library::{Library, stamp},
    play::{Board, Game, Mode},
    project,
    studio::Nova,
};
use anyhow::Result;
use std::fs;
use winit::keyboard::{Key, ModifiersState, NamedKey};
fn folder() -> Library {
    Library::open(&std::env::temp_dir().join(format!("nova-play-{}", stamp())), false).unwrap()
}
fn map(mode: Mode, rows: &[&str], limit: usize) -> Game {
    Game::World {
        mode,
        hero: "旅人".into(),
        item: "包裹".into(),
        map: rows.iter().map(|s| s.to_string()).collect(),
        limit,
    }
}
#[test]
fn levels_have_distinct_rules_and_reject_unsolvable_inputs() -> Result<()> {
    let lib = folder();
    let rows = ["@**E", "....", "...."];
    let mut collect = Board::new(&map(Mode::Collect, &rows, 3))?;
    let mut courier = Board::new(&map(Mode::Deliver, &rows, 3))?;
    for _ in 0..3 {
        collect.step(1);
        courier.step(1);
    }
    assert_eq!(collect.outcome(), 1);
    assert_eq!(courier.outcome(), -1);
    assert_eq!(courier.progress(), 1);
    courier.undo();
    assert!(courier.carrying());
    assert_eq!(courier.outcome(), 0);
    courier.reset();
    courier.step(3);
    assert_eq!(courier.steps, 0);
    let puzzle = map(Mode::Push, &["@*+.", "....", "...."], 10);
    puzzle.validate(&lib)?;
    let mut b = Board::new(&puzzle)?;
    b.step(1);
    assert_eq!(b.outcome(), 1);
    assert!(map(Mode::Deliver, &rows, 3).validate(&lib).is_err());
    assert!(map(Mode::Push, &["*@+.", "....", "...."], 8).validate(&lib).is_err());
    assert!(map(Mode::Collect, &["@..*", "####", ".E.."], 12).validate(&lib).is_err());
    assert!(map(Mode::Deliver, &["@..*", "...E", ".."], 12).validate(&lib).is_err());
    fs::remove_dir_all(lib.0)?;
    Ok(())
}
#[test]
fn story_controls_and_invalid_branches() -> Result<()> {
    let lib = folder();
    let game: Game = serde_json::from_value(serde_json::json!({"kind":"story","scenes":[
        {"title":"站台","text":"电车已经到了。","choices":[{"label":"上车","to":1},{"label":"留下","to":2}]},
        {"title":"到站","text":"安全抵达。","choices":[],"win":true},
        {"title":"错过","text":"电车开走了。","choices":[]}
    ]}))?;
    let mut state = Nova::initialize(lib.clone(), true)?;
    state.start_session("夜班车".into(), game.clone(), Default::default())?;
    let press = |app: &mut Nova, k: Key| crate::desktop::key(app, &k, None, ModifiersState::empty());
    press(&mut state, Key::Character("2".into()))?;
    assert_eq!(state.session.as_ref().unwrap().scene, 2);
    press(&mut state, Key::Named(NamedKey::F5))?;
    press(&mut state, Key::Character("1".into()))?;
    assert_eq!(state.session.as_ref().unwrap().scene, 1);
    press(&mut state, Key::Named(NamedKey::Escape))?;
    assert!(state.session.is_none());
    let mut invalid = game;
    if let Game::Story { scenes } = &mut invalid {
        scenes[0].choices[0].to = 8;
    }
    assert!(invalid.validate(&lib).is_err());
    fs::remove_dir_all(lib.0)?;
    Ok(())
}
#[test]
fn new_design_cannot_run_last_project_or_sample_and_old_draft_survives() -> Result<()> {
    let lib = folder();
    let mut app = Nova::new(lib.clone())?;
    app.design.replace(&lib, "云端投递".into(), true)?;
    assert!(app.start_game().is_err());
    assert!(app.session.is_none() && !app.immersive);
    for n in [0, 1, 2] {
        app.local_plan(n)?;
        app.start_game()?;
        assert_eq!(app.session.as_ref().unwrap().game.label(), project::local_modes()[n]);
        app.stop_game()?;
    }
    let mut old = project::duel("旧关卡");
    old.hp = 50;
    battle::save(&lib, battle::DRAFT, &old, None)?;
    let before = fs::read(lib.path(battle::DRAFT)?)?;
    app.design.replace(&lib, "沙海守卫".into(), true)?;
    app.local_plan(3)?;
    app.start_game()?;
    assert_eq!(app.lab.script.title, "沙海守卫");
    assert_eq!(app.lab.script.hp, 80);
    app.lab.strike(0)?;
    assert_eq!(app.lab.state.turn, 2);
    app.stop_game()?;
    assert_eq!(app.mode, 0);
    assert_eq!(fs::read(lib.path(battle::DRAFT)?)?, before);
    let mut reopened = Nova::new(lib.clone())?;
    reopened.start_game()?;
    assert_eq!(reopened.lab.state.turn, 1);
    reopened.stop_game()?;
    reopened.design.replace(&lib, "全新剧情".into(), true)?;
    assert!(reopened.start_game().is_err());
    assert!(!reopened.immersive);
    fs::remove_dir_all(lib.0)?;
    Ok(())
}
#[test]
fn task_outputs_feed_current_plan_and_survive_reopen() -> Result<()> {
    let lib = folder();
    design::change_dimension(&lib, "2D")?;
    let mut app = Nova::new(lib.clone())?;
    app.design.replace(&lib, "守卫市集".into(), true)?;
    let roles = ["hero", "background", "enemy1"];
    let plan = Plan {
        title: "市集".into(),
        pitch: "守住市集".into(),
        game: Some(Game::Battle { rules: Box::new(project::duel("市集")) }),
        tasks: roles
            .iter()
            .map(|&role| Task {
                role: role.into(),
                name: role.into(),
                brief: "制作".into(),
                kind: "image".into(),
            })
            .collect(),
    };
    design::publish(&lib, &app.design.text, &plan)?;
    let mut files = vec![];
    for (index, role) in roles.iter().enumerate() {
        let file = lib.add(role, "png", include_bytes!("../assets/nova-mark-64.png"))?;
        project::attach(&lib, &plan, index, &file)?;
        files.push(file);
    }
    let mut reopened = Nova::new(lib.clone())?;
    crate::desktop::key(&mut reopened, &Key::Named(NamedKey::F5), None, ModifiersState::empty())?;
    assert!(reopened.immersive);
    let r = &reopened.lab.script;
    assert_eq!(r.sprite, files[0]);
    assert_eq!(r.background, files[1]);
    assert_eq!(r.waves[0].sprite, files[2]);
    assert!(files.iter().all(|f| reopened.cache.contains_key(f)));
    assert!(crate::package::build(&lib, "web", None).is_err());
    battle::save(&lib, battle::LIVE, r, Some(r))?;
    assert!(crate::package::build(&lib, "web", None).is_ok());
    app.design.replace(&lib, "别的项目".into(), true)?;
    app.local_plan(2)?;
    project::attach(&lib, &plan, 0, &files[0])?;
    assert!(project::art(&lib)?.is_empty());
    fs::remove_dir_all(lib.0)?;
    Ok(())
}

#[test]
fn legacy_battle_switches_dimension_without_changing_the_brief() -> Result<()> {
    let root = folder();
    let game = crate::demo::create(&root.0, false)?;
    let saved = design::brief(&game)?;
    for mode in ["2D", "3D"] {
        fs::write(game.0.join("dimension.txt"), format!("{mode}\n"))?;
        assert!(design::read_plan(&game, &saved).is_some());
        assert!(project::authored(&game)?.is_some());
        let built = crate::package::build(&game, "web", None)?;
        assert_eq!(built["dimension"], mode);
        assert_eq!(built["battle"], true);
    }
    fs::write(game.0.join("game.md"), "changed story")?;
    assert!(crate::package::build(&game, "web", None).is_err());
    fs::remove_dir_all(root.0)?;
    Ok(())
}

#[test]
fn real_camera_and_portrait_projection_drive_auto_dimension() -> Result<()> {
    let lib = folder();
    let mut spec = crate::program::Program {
        parameters: vec![],
        portrait: true,
        goal: "Fly".into(),
        controls: "W".into(),
        systems: vec!["Steer".into()],
        code: r##"function frame(dt,i,g){
            g.camera(0,1,5,0,1,0,55);
            g.box(0,1,0,1,1,1,"#4466ff");
            g.sphere(1,1,0,0.3,"#11ffaa");
            let p=g.project(0,1,0);
            g.circle(p.x,p.y,2,"#ffffff");
        }"##
        .into(),
    };
    let m = crate::program::Machine::new(&spec, &Default::default())?;
    let world = crate::space::build(&m.commands, &Default::default(), 9. / 16., &m.motion.objects)?;
    assert_eq!(world.objects.len(), 2);
    assert_eq!(m.commands[3][1], 360);
    assert_eq!(m.commands[3][2], 640);
    let mut plan = Plan {
        title: "Flight".into(),
        pitch: "Test".into(),
        game: Some(Game::Script { program: spec.clone() }),
        tasks: vec![Task {
            kind: "model".into(),
            name: "Plane".into(),
            brief: "Plane".into(),
            role: "hero".into(),
        }],
    };
    assert_eq!(design::preference(&lib), "auto");
    design::publish(&lib, "", &plan)?;
    assert_eq!(design::dimension(&lib), "3D");
    spec.code = "function frame(dt,i,g){g.circle(10,10,4,'#bbbbbb')}".into();
    plan.game = Some(Game::Script { program: spec });
    design::change_dimension(&lib, "3D")?;
    assert!(design::publish(&lib, "", &plan).is_err());
    design::change_dimension(&lib, "auto")?;
    design::publish(&lib, "", &plan)?;
    assert_eq!(design::dimension(&lib), "2D");
    assert!(design::read_plan(&lib, "").is_some());
    fs::remove_dir_all(lib.0)?;
    Ok(())
}

#[test]
fn pasted_pixels_are_private_and_can_be_removed() -> Result<()> {
    let lib = folder();
    let mut nova = Nova::new(lib.clone())?;
    crate::references::add(&lib, vec![crate::references::Source::Pixels(2, 3, vec![150; 24])])?;
    nova.refresh_refs()?;
    let paths = crate::references::paths(&lib)?;
    assert_eq!(paths.len(), 1);
    assert_eq!(image::image_dimensions(&paths[0])?, (2, 3));
    assert!(lib.list()?.is_empty());
    let id = nova.design.refs[0].item.id.clone();
    nova.remove_ref(&id)?;
    assert!(crate::references::list(&lib)?.is_empty() && !paths[0].exists());
    fs::remove_dir_all(lib.0)?;
    Ok(())
}

#[test]
#[ignore = "Set NOVA_VIDEO_FIXTURE to a local clip"]
fn movie_reference_extracts_frames() -> Result<()> {
    let source = std::path::PathBuf::from(std::env::var("NOVA_VIDEO_FIXTURE")?);
    let lib = folder();
    crate::references::add(&lib, vec![crate::references::Source::File(source.clone())])?;
    let paths = crate::references::paths(&lib)?;
    assert_eq!(paths.len(), 4);
    assert!(paths.iter().all(|p| p.extension().unwrap() == "jpg"));
    assert!(fs::read(&paths[0])? != fs::read(&paths[3])?);
    assert!(lib.list()?.is_empty());
    fs::remove_dir_all(lib.0)?;
    assert!(source.is_file());
    Ok(())
}
