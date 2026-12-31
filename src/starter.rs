//! Offline examples live in their own editable projects. Custom briefs and
//! visual references always go through the user's normal planner.
use crate::{
    design::{self, Plan, Task},
    i18n::tr,
    library::{Library, atomic},
    play::Game,
    program::Program,
    sculpt::Asset,
    studio::Nova,
    tuning::Parameter,
};
use anyhow::{Result, ensure};
use std::{fs, io::ErrorKind};

pub fn plan(index: usize, requested: &str) -> Result<(Plan, bool)> {
    let ideas = ideas();
    ensure!(index < ideas.len(), tr("没有此任务", "Task not found"));
    let (topic, first, second) = ideas[index];
    let is3d = match requested {
        "auto" => index == 1,
        "2D" => false,
        "3D" => true,
        _ => anyhow::bail!(tr("请选择 2D 或 3D", "Choose 2D or 3D")),
    };
    let goal = match index {
        0 => tr("守住灯塔，拦截敌舰", "Defend the beacon and intercept the fleet"),
        1 => tr("飞入金环，投递信件", "Fly through gold rings to deliver letters"),
        2 => tr("跟随声呐救援，躲开红色巨兽", "Follow sonar to rescue ships. Avoid the red beast."),
        _ => tr("变换轨道接动物回家，避开路障", "Switch tracks to collect animals. Avoid barriers."),
    };
    let controls = match index {
        0 => tr(
            "左右移动，自动开火。按住空格或拖动开启护盾",
            "Move left or right. Auto-fire. Hold Space or drag to shield.",
        ),
        1 => tr("方向键或拖动飞行", "Use arrows or drag to fly"),
        2 => tr(
            "方向键或拖动移动，空格或轻点发射声呐",
            "Move with arrows or drag. Press Space or tap for sonar.",
        ),
        _ => tr("左右键或轻点轨道换道", "Use left/right or tap a track"),
    };
    let touch_hint = match index {
        0 => tr("拖动战机，按住护盾格挡", "Drag to steer. Hold Shield to block."),
        1 => tr("拖动飞机，飞进金环", "Drag the plane through the gold rings."),
        2 => tr("拖动潜艇，轻点声呐寻找浮标", "Drag to steer. Tap Sonar to find buoys."),
        _ => tr("轻点另一条轨道换道", "Tap another track to switch lanes."),
    };
    let body = [
        include_str!("../examples/instant/guard.js"),
        include_str!("../examples/instant/mail.js"),
        include_str!("../examples/instant/sonar.js"),
        include_str!("../examples/instant/tram.js"),
    ][index];
    let mut code = format!(
        "const theme={index},is3d={is3d},title={},controls={},touchControls={};\n{}\n{body}",
        serde_json::to_string(topic)?,
        serde_json::to_string(controls)?,
        serde_json::to_string(touch_hint)?,
        include_str!("../examples/instant/play.js")
    );
    // Touch players see the action, not the name of a desktop key.
    let action = match index {
        0 => Some(tr("护盾", "Shield")),
        2 => Some(tr("声呐", "Sonar")),
        _ => None,
    };
    if let Some(label) = action {
        let mapping = serde_json::json!({"stick":"arrows","buttons":["space"],"labels":{"space":label}});
        code.push_str(&format!("\nframe.touch={mapping};"));
    }
    let setting = |id: &str, label: &str, min, max, default| Parameter {
        id: id.into(),
        label: label.into(),
        min,
        max,
        default,
        step: 1,
        value: None,
    };
    let program = Program {
        portrait: false,
        goal: goal.into(),
        controls: controls.into(),
        systems: vec![goal.into(), controls.into()],
        parameters: vec![
            setting("speed", tr("移动速度", "Move speed"), 3, 10, 6),
            setting("goal", tr("目标数量", "Target count"), 3, 20, if index == 0 { 12 } else { 7 }),
            setting("lives", tr("生命值", "Health"), 1, 9, 5),
        ],
        code,
    };
    let scene_name = tr("场景背景", "Background");
    let mut plan = Plan {
        title: topic.into(),
        pitch: goal.into(),
        game: Some(Game::Script { program }),
        tasks: vec![Task {
            kind: "image".into(),
            role: "background".into(),
            name: scene_name.into(),
            brief: format!("{topic} · {first} {second} · {scene_name} 16:9"),
        }],
    };
    for &(role, asset, description) in cast(index) {
        let label = match role {
            "hero" => tr("玩家主角", "Player"),
            "enemy" => tr("敌人", "Enemy"),
            _ => asset.name(),
        };
        let medium = if is3d {
            "3D, coherent silhouette, separate articulated details."
        } else {
            "Single full isolated painted sprite, transparent background."
        };
        plan.tasks.push(Task {
            kind: if is3d { "model" } else { "image" }.into(),
            role: role.into(),
            name: label.into(),
            brief: format!("{topic} · {description} {medium}"),
        });
    }
    plan.validate()?;
    Ok((plan, is3d))
}

fn cast(index: usize) -> &'static [(&'static str, Asset, &'static str)] {
    use Asset::*;
    match index {
        0 => &[
            (
                "hero",
                Dart,
                "White interceptor with swept cobalt wings, amber stripes, cyan canopy and two luminous engines. Nose along -Z, up in 2D.",
            ),
            (
                "enemy",
                Hunter,
                "Crimson raider with curved twin blades, dark armor and bright ion vents. Nose along -Z, up in 2D.",
            ),
        ],
        1 => &[
            ("hero", Courier, "Golden-winged red postal plane, nose along -Z, up in 2D."),
            ("island", Island, "Floating grass island with a red-roofed post office, flag and trees."),
        ],
        2 => &[
            (
                "hero",
                Diver,
                "A yellow deep sea submersible, blue round glass dome and periscope. Faces +X.",
            ),
            (
                "enemy",
                Lionfish,
                "A large vermilion lionfish with ivory bands, gold fin rays, cheek spots and a forked tail. Head at +X, tail at -X.",
            ),
            ("shoal", Shoal, "Small streamlined blue reef fish with a forked golden tail. Faces +X."),
            (
                "rescue",
                Capsule,
                "An ivory rescue capsule with a turquoise glass porthole and blinking top light.",
            ),
        ],
        _ => &[
            (
                "hero",
                Tram,
                "Emerald vintage forest tram with red roof, brass lights, warm windows. Front faces +Z.",
            ),
            ("passenger", Rabbit, "A little cream rabbit wearing a scarlet scarf. Faces +Z."),
            ("barrier", Barricade, "A red and white wooden crossing barrier and amber signal lamps."),
        ],
    }
}
fn background(index: usize) -> &'static [u8] {
    match index {
        0 => include_bytes!("../assets/nebula.png"),
        1 => include_bytes!("../assets/clouds.png"),
        2 => include_bytes!("../assets/twilight-reef.png"),
        _ => include_bytes!("../assets/lantern-woods.png"),
    }
}

pub fn create(parent: &Library, index: usize, requested: &str) -> Result<Library> {
    let (plan, is3d) = plan(index, requested)?;
    let (_, first, second) = ideas()[index];
    let root = parent.0.join("Games");
    ensure!(!root.is_symlink(), tr("无效工作区", "Invalid workspace"));
    fs::create_dir_all(&root)?;
    let mut number = 1;
    let folder = loop {
        let dir = root.join(format!("Nova-{}-{number:02}", ["Orbit", "Mail", "Sonar", "Tram"][index]));
        match fs::create_dir(&dir) {
            Ok(()) => break dir,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => number += 1,
            Err(e) => return Err(e.into()),
        }
    };
    let lib = Library::open(&folder, false)?;
    let brief = format!("{first}\n{second}");
    atomic(&folder.join(design::BRIEF), brief.as_bytes())?;
    design::change_dimension(&lib, if is3d { "3D" } else { "2D" })?;
    design::publish(&lib, &brief, &plan)?;
    let file = lib.add("background", "png", background(index))?;
    crate::project::attach(&lib, &plan, 0, &file)?;
    for (slot, &(_, asset, _)) in cast(index).iter().enumerate() {
        let file = if is3d {
            lib.add(asset.name(), "glb", &asset.glb())?
        } else {
            lib.add(asset.name(), "png", asset.sprite())?
        };
        crate::project::attach(&lib, &plan, slot + 1, &file)?;
    }
    Ok(lib)
}

impl Nova {
    pub fn try_idea(&mut self) -> Result<()> {
        ensure!(
            self.busy.is_none() && self.session.is_none(),
            tr("请等待当前任务结束", "Wait for the current task to finish")
        );
        ensure!(
            self.design.text.is_empty() && self.design.refs.is_empty() && self.composing.is_empty(),
            tr("项目已变更，请刷新后运行", "Project changed. Refresh before playing.")
        );
        let lib = create(&self.lib, self.design.idea, design::preference(&self.lib))?;
        let mut playable = Self::new(lib)?;
        playable.start_game()?;
        playable.title_inset = self.title_inset;
        playable.updater = std::mem::take(&mut self.updater);
        *self = playable;
        Ok(())
    }
}

pub fn ideas() -> [(&'static str, &'static str, &'static str); 4] {
    [
        (
            tr("轨道守卫", "Orbital Guard"),
            tr(
                "我想驾驶一架小飞船，守住星球上空的最后一座灯塔。",
                "I pilot a small ship guarding the last beacon above the planet.",
            ),
            tr(
                "敌舰轮番逼近，我要在开火、蓄能和撑起护盾之间做选择。",
                "As each fleet closes in, I can fire, charge up or raise my shields.",
            ),
        ),
        (
            tr("云端邮局", "Sky Mail"),
            tr(
                "做一款慢节奏的飞行游戏，玩家给漂浮的小岛送信。",
                "A slow-paced flying game about delivering mail to floating islands.",
            ),
            tr(
                "每封回信都会改变航线，最后能拼出一张会唱歌的地图。",
                "Each reply changes my route until the paths form a singing map.",
            ),
        ),
        (
            tr("深海回声", "Deep Echoes"),
            tr(
                "我想让玩家驾驶潜水艇，在黑暗的海沟里寻找失联的船队。",
                "Pilot a submarine into a dark trench to find a missing fleet.",
            ),
            tr(
                "声呐能照亮残骸，也会惊醒藏在礁石后的巨兽。",
                "Sonar reveals wrecks, but it also wakes the beasts behind the reef.",
            ),
        ),
        (
            tr("森林夜班车", "Midnight Tram"),
            tr(
                "玩家开着末班电车穿过森林，乘客都是迷路的小动物。",
                "Drive the last tram through a forest full of lost animals.",
            ),
            tr(
                "听它们讲故事，猜出正确的车站，天亮前把大家送回家。",
                "Listen to their stories to find each stop and get them home by dawn.",
            ),
        ),
    ]
}

/// First-screen preview of a built-in game. This never runs user code or
/// creates a project. A still snapshot avoids animating an idle editor.
pub struct Preview {
    pub key: (usize, &'static str, crate::i18n::Language),
    pub game: crate::program::Machine,
    pub media: std::collections::BTreeMap<String, crate::art::Media>,
    pub title: String,
    pub goal: String,
    pub is3d: bool,
}

impl Preview {
    pub fn new(key: (usize, &'static str, crate::i18n::Language)) -> Result<Self> {
        let (plan, is3d) = plan(key.0, key.1)?;
        let Some(Game::Script { program }) = plan.game else { unreachable!() };
        use crate::art::Media;
        use std::sync::Arc;
        let photo = |image: &[u8]| {
            use std::hash::{DefaultHasher, Hasher};
            let mut hash = DefaultHasher::new();
            hash.write(image);
            Media::Photo(Arc::new(image.to_vec()), hash.finish(), 1.)
        };
        let mut media = std::collections::BTreeMap::new();
        media.insert("background".to_owned(), photo(background(key.0)));
        for &(role, asset, _) in cast(key.0) {
            let source = if is3d {
                Media::Imported(Arc::new(crate::imported::load(&asset.glb())?))
            } else {
                photo(asset.sprite())
            };
            media.insert(role.into(), source);
        }
        let art = media.keys().map(|role| (role.clone(), String::new())).collect();
        let mut game = crate::program::Machine::new(&program, &art)?;
        for _ in 0..5 {
            game.step(1. / 30.)?;
        }
        Ok(Self { key, game, media, title: plan.title, goal: program.goal, is3d })
    }
}
