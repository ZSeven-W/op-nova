//! The demo is a real, editable project. Live replay and video use the same solver and renderer.
use crate::i18n::tr;
use crate::{
    battle::{self, Rules},
    design,
    library::{self, Library},
    samples,
    studio::Nova,
};
use anyhow::{Result, ensure};
use std::{fs, path::Path, time::Instant};

pub fn create(parent: &Path, flat: bool) -> Result<Library> {
    fs::create_dir_all(parent)?;
    let mut index = 1;
    let dir = loop {
        let dir = parent.join(if index == 1 {
            tr("轨道防线", "Orbital Defense").to_owned()
        } else {
            tr_format!("轨道防线 {0}", "Orbital Defense {0}", index)
        });
        match fs::create_dir(&dir) {
            Ok(()) => break dir,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => index += 1,
            Err(e) => return Err(e.into()),
        }
    };
    let lib = Library::open(&dir, false)?;
    let mut data: serde_json::Value =
        serde_json::from_str(if crate::i18n::resolved() == crate::i18n::Language::Chinese {
            include_str!("../examples/orbital-defense/plan.json")
        } else {
            include_str!("../examples/orbital-defense/plan.en.json")
        })?;
    // Translate only the bundled seed before it becomes editable user data.
    if !matches!(crate::i18n::resolved(), crate::i18n::Language::Chinese | crate::i18n::Language::English) {
        let localize = |field: &mut serde_json::Value| {
            if let Some(s) = field.as_str() {
                *field = serde_json::Value::String(crate::i18n::example(s.trim()).to_string());
            }
        };
        localize(&mut data["source"]);
        localize(&mut data["plan"]["title"]);
        localize(&mut data["plan"]["pitch"]);
        for task in data["plan"]["tasks"].as_array_mut().unwrap() {
            localize(&mut task["name"]);
            localize(&mut task["brief"]);
        }
    }
    let brief = data["source"].as_str().expect("bundled example brief");
    library::atomic(&dir.join("game.md"), brief.as_bytes())?;
    design::change_dimension(&lib, if flat { "2D" } else { "3D" })?;
    design::publish(&lib, brief, &serde_json::from_value(data["plan"].clone())?)?;
    let mut script: Rules = serde_json::from_str(include_str!("../examples/orbital-defense/battle.json"))?;
    if crate::i18n::resolved() != crate::i18n::Language::Chinese {
        // Preserve the example’s balance and move order across languages.
        let names = Rules::default();
        script.title = names.title;
        script.hero = names.hero;
        for (skill, source) in script.skills.iter_mut().zip(names.skills) {
            skill.name = source.name;
        }
        for (wave, name) in script.waves.iter_mut().zip([
            tr("巡弋哨兵", "Sentinel"),
            tr("干扰者", "Jammer"),
            tr("赤曜旗舰", "Crimson Flagship"),
        ]) {
            wave.name = name.into();
        }
    }
    script.model = lib.add_model(tr("01-探索者", "01-Explorer"), &samples::probe())?;
    script.sprite = lib.add(tr("02-橘翼", "02-Amber Wing"), "png", battle::sprite(false))?;
    script.background =
        lib.add(tr("03-日蚀轨道", "03-Eclipse Orbit"), "png", include_bytes!("../assets/orbit.png"))?;
    let sprites: [&[u8]; 3] = [
        battle::sprite(true),
        include_bytes!("../assets/interceptor.png"),
        include_bytes!("../assets/dreadnought.png"),
    ];
    let models = [battle::actor(&lib, "", true)?, samples::interceptor(), samples::dreadnought()];
    for (i, wave) in script.waves.iter_mut().enumerate() {
        let name = format!("0{}-{}", i + 4, wave.name);
        wave.model = lib.add_model(&name, &models[i])?;
        wave.sprite = lib.add(&name, "png", sprites[i])?;
    }
    battle::save(&lib, battle::LIVE, &script, None)?;
    Ok(lib)
}
pub const BEAT: f32 = 1.65;
pub const LEAD: f32 = 1.5;
pub struct Replay {
    pub start: Instant,
    pub seconds: f32,
    moves: Vec<usize>,
    next: usize,
}
impl Replay {
    pub fn elapsed_since_action(&self) -> f32 {
        self.seconds - LEAD - self.next.saturating_sub(1) as f32 * BEAT
    }
}
impl Nova {
    pub fn open_demo(&mut self) -> Result<()> {
        ensure!(self.busy.is_none(), tr("请等待当前任务结束", "Wait for the current task to finish"));
        let parent = library::default_dir().parent().unwrap().join(tr("示例", "Examples"));
        let lib = create(&parent, self.design.flat)?;
        self.switch_project(lib)?;
        self.mode(3)?;
        self.note(tr(
            "已打开独立示例  ·  按 F8 播放，或用 1、2、3 亲自试玩",
            "Example opened  ·  F8 for a demo or 1–3 to play",
        ));
        Ok(())
    }
    pub fn play_solution(&mut self) -> Result<()> {
        if self.replay.take().is_some() {
            return Ok(());
        }
        let moves = self.lab.script.compile()?.path;
        ensure!(
            !moves.is_empty(),
            tr("当前关卡没有通关路线，请调整脚本", "No winning path. Adjust the script.")
        );
        self.lab.reset();
        if !self.immersive {
            self.toggle_focus();
        }
        self.replay = Some(Replay { start: Instant::now(), seconds: 0., moves, next: 0 });
        Ok(())
    }
    pub fn advance_replay(&mut self, seconds: f32) -> Result<()> {
        let Some(replay) = &mut self.replay else { return Ok(()) };
        replay.seconds = seconds;
        while replay.next < replay.moves.len() && seconds >= LEAD + replay.next as f32 * BEAT {
            let skill = replay.moves[replay.next] - 1;
            if let Err(e) = self.lab.strike(skill) {
                self.replay = None;
                return Err(e);
            }
            replay.next += 1;
        }
        if seconds >= LEAD + replay.moves.len() as f32 * BEAT + 1. {
            self.replay = None;
            self.lab.attack = None;
        }
        Ok(())
    }
}

/// Emit the actual editor's 16:9 RGBA frames, without modifying the open project.
pub fn frames(lib: Library) -> Result<()> {
    use jian_ui::WgpuWindowHost;
    use std::io::Write;
    let mut s = Nova::new(lib)?;
    s.mode(3)?;
    let n = s.lab.script.compile()?.path.len();
    ensure!(n > 0, tr("关卡没有通关路线", "No winning path"));
    let flat = s.design.flat;
    let mut host = WgpuWindowHost::new_offscreen(1920, 1080, 1.3333334)?;
    let view = host.new_entity(|_| s);
    host.mount_root_view(&view);
    let mut stream = std::io::stdout().lock();
    for frame in 0..((8. + LEAD + n as f32 * BEAT + 2.) * 30.) as usize {
        let t = frame as f32 / 30.;
        host.update_entity(&view, |s, cx| -> Result<()> {
            match frame {
                0 => s.mode(0)?,
                60 => {
                    s.mode(2)?;
                    if !s.lab.script.model.is_empty() {
                        s.select(s.lab.script.model.clone())?;
                    }
                }
                138 => {
                    s.mode(3)?;
                    s.design.flat = !flat;
                }
                189 => s.design.flat = flat,
                240 => s.play_solution()?,
                _ => (),
            }
            if (60..138).contains(&frame) {
                s.camera.yaw = 26. + 100. * ((t - 2.) / 2.6);
            }
            if frame >= 240 {
                s.advance_replay(t - 8.)?;
            }
            cx.notify();
            Ok(())
        })?;
        let (_, rgba) = host.render_offscreen_frame()?;
        stream.write_all(&rgba)?;
    }
    Ok(())
}
