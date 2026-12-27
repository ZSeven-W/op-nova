//! Each playable project owns an isolated JavaScript context. Only an input
//! snapshot and a bounded drawing command list cross the runtime boundary.
use anyhow::{Context as _, Result, bail, ensure};
use rquickjs::{CatchResultExt, Context, Function, Runtime};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    cell::Cell,
    collections::BTreeMap,
    rc::Rc,
    time::{Duration, Instant},
};

pub const W: f32 = 1280.;
pub const H: f32 = 720.;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Program {
    #[serde(default)]
    pub portrait: bool,
    pub goal: String,
    pub controls: String,
    pub systems: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<crate::tuning::Parameter>,
    pub code: String,
}
impl Program {
    pub fn size(&self) -> (f32, f32) {
        if self.portrait { (H, W) } else { (W, H) }
    }
    pub fn source(&self, art: &BTreeMap<String, String>, native: bool) -> Result<String> {
        Ok(include_str!("game_bridge.js")
            .replace("__NOVA_NATIVE__", if native { "true" } else { "false" })
            .replace("__NOVA_W__", &self.size().0.to_string())
            .replace("__NOVA_H__", &self.size().1.to_string())
            .replace("__NOVA_ASSETS__", &serde_json::to_string(&art.keys().collect::<Vec<_>>())?)
            .replace(
                "__NOVA_PARAMETERS__",
                &serde_json::to_string(&crate::tuning::values(&self.parameters))?,
            )
            .replace("__NOVA_PROGRAM__", &self.code))
    }
    pub fn check(&self) -> Result<()> {
        use crate::play::valid;
        crate::tuning::check(&self.parameters)?;
        ensure!(
            valid(&self.controls, 120)
                && valid(&self.goal, 90)
                && (1..=8).contains(&self.systems.len())
                && self.systems.iter().all(|s| valid(s, 100)),
            crate::i18n::tr(
                "请简化操作说明、目标与系统描述",
                "Shorten controls, goals and system descriptions"
            )
        );
        ensure!(
            !self.code.is_empty() && self.code.len() <= 96 * 1024,
            crate::i18n::tr("脚本为空或过长", "Script is empty or too long")
        );
        Ok(())
    }
    pub fn dimension(&self) -> Result<&'static str> {
        let run = Machine::new(self, &Default::default())?;
        let camera = run.commands.iter().any(|c| c[0] == "camera");
        if camera {
            crate::space::build(
                &run.commands,
                &BTreeMap::new(),
                run.size.0 / run.size.1,
                &run.motion.objects,
            )?;
        }
        let objects = run.commands.iter().any(|c| {
            matches!(
                c[0].as_str(),
                Some(
                    "box"
                        | "sphere"
                        | "loft"
                        | "ellipsoid"
                        | "swim"
                        | "cylinder"
                        | "cone"
                        | "ring3d"
                        | "model"
                        | "actor"
                )
            )
        });
        ensure!(
            camera == objects,
            crate::i18n::tr(
                "3D 场景的首帧需要同时设置相机和几何体",
                "First 3D frame needs a camera and geometry"
            )
        );
        Ok(if camera { "3D" } else { "2D" })
    }
    pub fn probe(&self) -> Result<()> {
        let mut run = Machine::new(self, &Default::default())?;
        ensure!(
            !run.commands.is_empty(),
            crate::i18n::tr("脚本未绘制初始画面", "Script did not draw the first frame")
        );
        run.input.down.insert("w".into(), true);
        run.input.click = true;
        run.input.fire = true;
        for _ in 0..4 {
            run.step(1. / 60.)?;
        }
        Ok(())
    }
}
#[derive(Serialize, Default)]
pub struct Input {
    pub down: BTreeMap<String, bool>,
    pub hit: BTreeMap<String, bool>,
    pub mx: f32,
    pub my: f32,
    pub dx: f32,
    pub dy: f32,
    pub fire: bool,
    pub click: bool,
}
impl Input {
    pub fn key(&mut self, key: &str, pressed: bool) {
        if pressed {
            if !self.down.contains_key(key) {
                self.hit.insert(key.to_owned(), true);
            }
            self.down.insert(key.to_owned(), true);
        } else {
            self.down.remove(key);
        }
    }
}
pub struct Machine {
    ctx: Context,
    deadline: Rc<Cell<Instant>>,
    interrupts: Rc<Cell<usize>>,
    pub commands: Rc<Vec<Value>>,
    pub packed: Rc<Vec<f32>>,
    pending: Vec<f32>,
    pub motion: crate::motion::Motion,
    pub end: Option<(bool, String)>,
    pub size: (f32, f32),
    pub input: Input,
    pub paused: bool,
    previous: Instant,
}
fn js_err(err: rquickjs::CaughtError<'_>) -> anyhow::Error {
    anyhow::anyhow!(tr_format!(
        "玩法脚本错误 · {0}",
        "Game script error · {0}",
        err.to_string().chars().take(160).collect::<String>()
    ))
}
impl Machine {
    pub fn new(spec: &Program, art: &BTreeMap<String, String>) -> Result<Self> {
        spec.check()?;
        let runtime = Runtime::new().map_err(|e| anyhow::anyhow!("{e}"))?;
        runtime.set_memory_limit(24 * 1024 * 1024);
        runtime.set_max_stack_size(384 * 1024);
        let deadline = Rc::new(Cell::new(Instant::now() + Duration::from_millis(350)));
        let limit = deadline.clone();
        let interrupts = Rc::new(Cell::new(0usize));
        let count = interrupts.clone();
        // Require both VM activity and elapsed time. A suspended desktop may
        // spend seconds descheduled between two otherwise cheap operations.
        runtime.set_interrupt_handler(Some(Box::new(move || {
            let n = count.get() + 1;
            count.set(n);
            n > 4096 || (n > 128 && Instant::now() >= limit.get())
        })));
        let ctx = Context::full(&runtime).map_err(|e| anyhow::anyhow!("{e}"))?;
        let source = spec.source(art, true)?;
        ctx.with(|cx| -> Result<()> {
            let function: Function = cx.eval(source).catch(&cx).map_err(js_err)?;
            cx.globals().set("__step", function).catch(&cx).map_err(js_err)?;
            Ok(())
        })?;
        let mut m = Self {
            size: spec.size(),
            ctx,
            deadline,
            interrupts,
            commands: Rc::new(vec![]),
            packed: Default::default(),
            pending: Vec::new(),
            motion: Default::default(),
            end: None,
            input: Input { mx: spec.size().0 * 0.5, my: spec.size().1 * 0.5, ..Default::default() },
            paused: false,
            previous: Instant::now(),
        };
        m.step(1. / 60.)?;
        Ok(m)
    }
    pub fn step(&mut self, dt: f32) -> Result<()> {
        if self.end.is_some() || self.paused {
            return Ok(());
        }
        let keys = serde_json::to_string(&self.input)?;
        self.interrupts.set(0);
        self.deadline.set(Instant::now() + Duration::from_millis(100));
        let output = self.ctx.with(|cx| -> Result<String> {
            let f: Function = cx.globals().get("__step").catch(&cx).map_err(js_err)?;
            let reply: rquickjs::Array = f.call((dt, keys)).catch(&cx).map_err(js_err)?;
            let json: String = reply.get(0).catch(&cx).map_err(js_err)?;
            let rects: Option<rquickjs::TypedArray<f32>> = reply.get(1).catch(&cx).map_err(js_err)?;
            // A failed frame must leave the previous draw list and its
            // coordinates intact for the last frame and error overlay.
            let packed = &mut self.pending;
            packed.clear();
            if let Some(rects) = rects {
                // SAFETY: the VM is single-threaded. No JS calls are made until
                // after this view has been copied to Rust-owned frame storage.
                let bytes = unsafe { rects.as_bytes() }
                    .context(crate::i18n::tr("游戏帧格式无效", "Invalid game frame"))?;
                ensure!(
                    bytes.len() <= 4096 * 20,
                    crate::i18n::tr("帧数据超过上限", "Frame data too large")
                );
                packed.extend(bytes.as_chunks::<4>().0.iter().copied().map(f32::from_ne_bytes));
            }
            Ok(json)
        })?;
        ensure!(
            output.len() + self.pending.len() * 4 < 450000,
            crate::i18n::tr("帧数据超过上限", "Frame data too large")
        );
        let (commands, end): (Vec<Value>, Option<(bool, String)>) = serde_json::from_str(&output)
            .context(crate::i18n::tr("游戏帧格式无效", "Invalid game frame"))?;
        ensure!(commands.len() <= 4096, crate::i18n::tr("绘制指令过多", "Too many draw commands"));
        let mut next = 0;
        let mut draws = commands.len();
        ensure!(
            self.pending.iter().all(|n| n.is_finite()),
            crate::i18n::tr("未知绘制指令或非有限坐标", "Unknown command or invalid coordinates")
        );
        for c in &commands {
            let Some(kind) = c.get(0).and_then(Value::as_str) else {
                bail!(crate::i18n::tr("绘制指令无效", "Invalid draw command"))
            };
            let valid = match kind {
                "rects" => {
                    let start = next;
                    next = c[2].as_u64().unwrap_or_default() as usize;
                    if c[1].as_u64() == Some(start as u64)
                        && next > start
                        && next <= self.pending.len()
                        && (next - start) % 5 == 0
                    {
                        draws += (next - start) / 5 - 1;
                        draws <= 4096
                    } else {
                        false
                    }
                }
                "camera" | "box" | "sphere" | "loft" | "ellipsoid" | "swim" | "cylinder" | "cone"
                | "ring3d" | "model" | "light" | "actor" => true,
                "rect" | "strokeRect" | "line" | "sprite" => {
                    c[1].is_number() || kind == "sprite" && c[1].is_string()
                }
                "circle" | "ring" | "arc" | "poly" | "text" | "gradient" | "glow" => true,
                _ => false,
            };
            ensure!(
                valid,
                crate::i18n::tr("未知绘制指令或非有限坐标", "Unknown command or invalid coordinates")
            );
        }
        ensure!(next == self.pending.len(), crate::i18n::tr("游戏帧格式无效", "Invalid game frame"));
        self.motion.advance(&commands, dt)?;
        if !self.pending.is_empty() || !self.packed.is_empty() {
            let frame = Rc::new(std::mem::take(&mut self.pending));
            self.pending = Rc::try_unwrap(std::mem::replace(&mut self.packed, frame)).unwrap_or_default();
        }
        self.commands = Rc::new(commands);
        self.end = end;
        self.input.hit.clear();
        self.input.click = false;
        self.input.dx = 0.;
        self.input.dy = 0.;
        Ok(())
    }
    pub fn tick(&mut self) -> bool {
        let now = Instant::now();
        let dt = (now - self.previous).as_secs_f32().min(0.05);
        self.previous = now;
        if self.paused || self.end.is_some() {
            return false;
        }
        if let Err(e) = self.step(dt) {
            self.end = Some((false, e.to_string()));
        }
        true
    }
    pub fn pause(&mut self, pause: bool) {
        self.paused = pause;
        self.previous = Instant::now();
        self.input = Input { mx: self.input.mx, my: self.input.my, ..Default::default() };
    }
}
impl crate::studio::Nova {
    pub fn machine_mut(&mut self) -> Option<&mut Machine> {
        self.session.as_mut()?.machine.as_mut()
    }
    pub fn restart_program(&mut self) -> Result<()> {
        if let Some(s) = &mut self.session
            && let crate::play::Game::Script { program } = &s.game
        {
            s.machine = Some(Machine::new(program, &s.art)?);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_state_input_and_end_event() -> Result<()> {
        let spec = Program {
            parameters: vec![],
            portrait: false,
            goal: "Test".into(),
            controls: "Space".into(),
            systems: vec!["Collect".into()],
            code: r##"
            let x=0;
            function frame(dt,i,g){
                if(i.down.right)x+=1;
                g.rect(0,0,1280,720,"#111111");g.circle(x,4,10,"#77aeff");
                if(i.hit.space&&x===2)g.finish(true,"done");
            }"##
            .into(),
        };
        spec.probe()?;
        let mut machine = Machine::new(&spec, &Default::default())?;
        machine.input.key("right", true);
        machine.step(0.01)?;
        assert_eq!(machine.commands[1][1], 1);
        machine.input.key("space", true);
        machine.step(0.01)?;
        assert_eq!(machine.end, Some((true, "done".into())));
        Ok(())
    }
    #[test]
    fn extended_3d_primitives_stroke_rect_and_unproject() -> Result<()> {
        let spec = Program {
            parameters: vec![],
            portrait: false,
            goal: "3D primitives".into(),
            controls: "Mouse".into(),
            systems: vec!["3D diorama".into()],
            code: r##"
            function frame(dt,i,g){
                g.camera(0,12,12,0,0,0,48);
                g.light(-0.5,0.9,0.4,0.45,"#182032",60);
                g.cylinder(0,0.5,0,1.2,1.0,"#3ad480",0,0,0);
                g.cone(2,0.8,0,0.7,1.4,"#28804a",0,0,0);
                g.ring3d(-2,0.1,0,1.5,0.08,"#ffd026",0,0,0);
                const hit = g.unprojectY(640,360,0);
                g.strokeRect(10,10,120,40,"#00c6ff",8,2);
                g.text(hit.x.toFixed(1)+","+hit.z.toFixed(1),20,30,16,"#ffffff","left");
            }"##
            .into(),
        };
        assert_eq!(spec.dimension()?, "3D");
        spec.probe()?;
        let machine = Machine::new(&spec, &Default::default())?;
        let scene = crate::space::build(&machine.commands, &BTreeMap::new(), 16. / 9., &[])?;
        assert_eq!(scene.objects.len(), 3);
        assert_eq!(machine.commands.last().unwrap()[0], "text");
        assert_eq!(machine.commands.last().unwrap()[1], "0.0,0.0");
        Ok(())
    }
    #[test]
    fn ground_pick_round_trip_and_misses() -> Result<()> {
        for portrait in [true, false] {
            let spec = Program {
                parameters: vec![],
                portrait,
                goal: "Pick".into(),
                controls: "Pointer".into(),
                systems: vec!["3D".into()],
                code: r##"
                function frame(dt,i,g){
                    if(g.unprojectY(50,60)!==null)throw Error("no camera");
                    g.camera(4,7,10,0,1,0,60);
                    const p=g.project(-1,2,3),hit=g.unprojectY(p.x,p.y,2);
                    if(!hit || Math.abs(hit.x+1)>1e-6 || Math.abs(hit.z-3)>1e-6)throw Error("bad hit");
                    if(g.unprojectY(p.x,p.y,10)!==null)throw Error("behind camera");
                    g.camera(0,1,1,0,1,0);
                    if(g.unprojectY(g.width/2,g.height/2)!==null)throw Error("parallel");
                    g.strokeRect(0,0,24,16,"#ffffff");
                }"##
                .into(),
            };
            let run = Machine::new(&spec, &Default::default())?;
            assert_eq!(
                run.commands.last().unwrap(),
                &serde_json::json!(["strokeRect", 0, 0, 24, 16, "#ffffff", 0, 2])
            );
        }
        Ok(())
    }

    #[test]
    fn script_budget_and_host_boundary() {
        for src in [
            "function frame(){for(;;){}}",
            "function frame(){require('fs')}",
            "function frame(){process.exit()}",
            "function frame(){}",
        ] {
            let p = Program {
                parameters: vec![],
                portrait: false,
                goal: "Test".into(),
                controls: "A".into(),
                systems: vec!["Idle".into()],
                code: src.into(),
            };
            assert!(p.probe().is_err());
        }
    }
}
