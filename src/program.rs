//! Each playable project owns an isolated JavaScript context. Only an input
//! snapshot and a bounded drawing command list cross the runtime boundary.
use anyhow::{Result, bail, ensure};
use rquickjs::{
    CatchResultExt, Context, Ctx, Exception, Function, Object, Persistent, Runtime, Type, Value as JsValue,
    function::{Args, Opt, Rest},
};
use serde::{Deserialize, Serialize};
use serde_json::{Number, Value};
use std::{
    cell::{Cell, RefCell},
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
struct ActiveRun {
    cmd_index: usize,
    end: usize,
    js_color: Option<Persistent<rquickjs::String<'static>>>,
}

#[derive(Default)]
struct NativeSink {
    commands: Vec<Value>,
    packed: Vec<f32>,
    active_run: Option<ActiveRun>,
    done: Option<(bool, String)>,
    calls: usize,
    bytes: usize,
}

impl NativeSink {
    fn reset(&mut self) {
        self.commands.clear();
        self.packed.clear();
        self.active_run = None;
        self.done = None;
        self.calls = 0;
        self.bytes = 0;
    }

    fn flush_run(&mut self) {
        if let Some(run) = self.active_run.take()
            && let Some(Value::Array(arr)) = self.commands.get_mut(run.cmd_index)
        {
            arr[2] = Value::from(run.end);
        }
    }
}

fn js_to_f32(v: &JsValue<'_>) -> f32 {
    match v.type_of() {
        Type::Int => v.as_int().unwrap_or_default() as f32,
        Type::Float => v.as_float().unwrap_or(f64::NAN) as f32,
        Type::Null => 0.,
        Type::Bool => {
            if v.as_bool().unwrap_or(false) {
                1.
            } else {
                0.
            }
        }
        _ => f32::NAN,
    }
}

fn js_to_json(v: &JsValue<'_>, depth: u8, bytes: &mut usize) -> rquickjs::Result<Value> {
    if depth > 4 || *bytes > 450_000 {
        return Ok(Value::Null);
    }
    Ok(match v.type_of() {
        Type::Null | Type::Undefined => {
            *bytes += 5;
            Value::Null
        }
        Type::Bool => {
            *bytes += 6;
            Value::Bool(v.as_bool().unwrap_or(false))
        }
        Type::Int => {
            *bytes += 8;
            Value::from(v.as_int().unwrap_or_default())
        }
        Type::Float => {
            *bytes += 12;
            let f = v.as_float().unwrap_or(f64::NAN);
            if !f.is_finite() {
                Value::Null
            } else if f.fract() == 0.0 && f.abs() <= 9_007_199_254_740_991.0 {
                Value::from(f as i64)
            } else {
                Number::from_f64(f).map_or(Value::Null, Value::Number)
            }
        }
        Type::String => {
            let s = v.as_string().unwrap().to_string()?;
            *bytes += s.len() + 3;
            Value::String(s)
        }
        Type::Array => {
            let arr = v.as_array().unwrap();
            let len = arr.len();
            let mut out = Vec::with_capacity(len.min(256));
            *bytes += 2;
            for i in 0..len {
                let item: JsValue<'_> = arr.get(i)?;
                out.push(js_to_json(&item, depth + 1, bytes)?);
                if *bytes > 450_000 {
                    break;
                }
            }
            Value::Array(out)
        }
        _ => {
            *bytes += 5;
            Value::Null
        }
    })
}

pub struct Machine {
    // Drop `sink` (and any `Persistent<String>` inside `ActiveRun`) before
    // `ctx` so QuickJS never frees the `Runtime` while persistent handles live.
    sink: Rc<RefCell<NativeSink>>,
    ctx: Context,
    deadline: Rc<Cell<Instant>>,
    interrupts: Rc<Cell<usize>>,
    pub commands: Rc<Vec<Value>>,
    pub packed: Rc<Vec<f32>>,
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
            n > 4096 || (n > 128 && (n & 15) == 0 && Instant::now() >= limit.get())
        })));
        let ctx = Context::full(&runtime).map_err(|e| anyhow::anyhow!("{e}"))?;
        let sink = Rc::new(RefCell::new(NativeSink::default()));
        let source = spec.source(art, true)?;
        ctx.with(|cx| -> Result<()> {
            let host = Object::new(cx.clone()).catch(&cx).map_err(js_err)?;
            let rect_sink = sink.clone();
            let rect_fn = Function::new(
                cx.clone(),
                move |cx: Ctx<'_>,
                      x: JsValue<'_>,
                      y: JsValue<'_>,
                      w: JsValue<'_>,
                      h: JsValue<'_>,
                      color: JsValue<'_>,
                      r: Opt<JsValue<'_>>|
                      -> rquickjs::Result<()> {
                    let mut s = rect_sink.borrow_mut();
                    s.calls += 1;
                    if s.calls > 4096 {
                        return Err(Exception::throw_range(&cx, "Frame command budget exceeded"));
                    }
                    let xv = js_to_f32(&x);
                    let yv = js_to_f32(&y);
                    let wv = js_to_f32(&w);
                    let hv = js_to_f32(&h);
                    let rv = match r.0 {
                        None => 0.,
                        Some(ref v) if v.is_undefined() => 0.,
                        Some(ref v) => js_to_f32(v),
                    };
                    if !(xv.is_finite()
                        && yv.is_finite()
                        && wv.is_finite()
                        && hv.is_finite()
                        && rv.is_finite())
                    {
                        s.flush_run();
                        let mut added = 10usize;
                        let r_val = match r.0 {
                            None => Value::from(0),
                            Some(ref v) if v.is_undefined() => Value::from(0),
                            Some(ref v) => js_to_json(v, 0, &mut added)?,
                        };
                        let parts = vec![
                            Value::String("rect".into()),
                            js_to_json(&x, 0, &mut added)?,
                            js_to_json(&y, 0, &mut added)?,
                            js_to_json(&w, 0, &mut added)?,
                            js_to_json(&h, 0, &mut added)?,
                            js_to_json(&color, 0, &mut added)?,
                            r_val,
                        ];
                        s.bytes += added;
                        s.commands.push(Value::Array(parts));
                        return Ok(());
                    }
                    let same_color = if let Some(run) = s.active_run.as_ref()
                        && let Some(saved) = run.js_color.as_ref()
                        && color.is_string()
                    {
                        saved
                            .clone()
                            .restore(color.ctx())
                            .is_ok_and(|prev| prev.as_value().strict_eq(&color))
                    } else {
                        false
                    };
                    if !same_color {
                        s.flush_run();
                        let (color_str, js_color) = if let Some(js_str) = color.as_string() {
                            (js_str.to_string()?, Some(Persistent::save(color.ctx(), js_str.clone())))
                        } else {
                            (String::new(), None)
                        };
                        let start = s.packed.len();
                        let cmd_index = s.commands.len();
                        s.bytes += 24 + color_str.len();
                        s.commands.push(Value::Array(vec![
                            Value::String("rects".into()),
                            Value::from(start),
                            Value::from(start + 5),
                            Value::String(color_str),
                        ]));
                        s.active_run = Some(ActiveRun { cmd_index, end: start, js_color });
                    }
                    s.packed.extend_from_slice(&[xv, yv, wv, hv, rv]);
                    if let Some(run) = s.active_run.as_mut() {
                        run.end += 5;
                    }
                    Ok(())
                },
            )
            .catch(&cx)
            .map_err(js_err)?;

            let emit_sink = sink.clone();
            let emit_fn = Function::new(
                cx.clone(),
                move |cx: Ctx<'_>, args: Rest<JsValue<'_>>| -> rquickjs::Result<()> {
                    let mut s = emit_sink.borrow_mut();
                    s.flush_run();
                    s.calls += 1;
                    if s.calls > 4096 {
                        return Err(Exception::throw_range(&cx, "Frame command budget exceeded"));
                    }
                    let mut parts = Vec::with_capacity(args.0.len());
                    let mut added = 2usize;
                    for arg in &args.0 {
                        parts.push(js_to_json(arg, 0, &mut added)?);
                    }
                    s.bytes += added;
                    s.commands.push(Value::Array(parts));
                    Ok(())
                },
            )
            .catch(&cx)
            .map_err(js_err)?;

            let finish_sink = sink.clone();
            let finish_fn = Function::new(cx.clone(), move |won: bool, msg: String| {
                let mut s = finish_sink.borrow_mut();
                if s.done.is_none() {
                    s.done = Some((won, msg));
                }
            })
            .catch(&cx)
            .map_err(js_err)?;

            host.set("rect", rect_fn).catch(&cx).map_err(js_err)?;
            host.set("emit", emit_fn).catch(&cx).map_err(js_err)?;
            host.set("finish", finish_fn).catch(&cx).map_err(js_err)?;
            cx.globals().set("__nova_host", host).catch(&cx).map_err(js_err)?;
            let eval_res = cx.eval::<Function, _>(source);
            sink.borrow_mut().flush_run();
            let function = eval_res.catch(&cx).map_err(js_err)?;
            cx.globals().set("__step", function).catch(&cx).map_err(js_err)?;
            Ok(())
        })?;
        let mut m = Self {
            size: spec.size(),
            ctx,
            deadline,
            interrupts,
            sink,
            commands: Rc::new(vec![]),
            packed: Default::default(),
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
        self.sink.borrow_mut().reset();
        self.interrupts.set(0);
        self.deadline.set(Instant::now() + Duration::from_millis(100));
        self.ctx.with(|cx| -> Result<()> {
            let f: Function = cx.globals().get("__step").catch(&cx).map_err(js_err)?;
            let down: JsValue<'_> = if self.input.down.is_empty() {
                JsValue::new_null(cx.clone())
            } else {
                let obj = Object::new(cx.clone()).catch(&cx).map_err(js_err)?;
                for (k, &v) in &self.input.down {
                    obj.set(k.as_str(), v).catch(&cx).map_err(js_err)?;
                }
                obj.into_value()
            };
            let hit: JsValue<'_> = if self.input.hit.is_empty() {
                JsValue::new_null(cx.clone())
            } else {
                let obj = Object::new(cx.clone()).catch(&cx).map_err(js_err)?;
                for (k, &v) in &self.input.hit {
                    obj.set(k.as_str(), v).catch(&cx).map_err(js_err)?;
                }
                obj.into_value()
            };
            let mut args = Args::new(cx.clone(), 9);
            args.push_args([dt, self.input.mx, self.input.my, self.input.dx, self.input.dy])
                .catch(&cx)
                .map_err(js_err)?;
            args.push_arg(self.input.fire).catch(&cx).map_err(js_err)?;
            args.push_arg(self.input.click).catch(&cx).map_err(js_err)?;
            args.push_arg(down).catch(&cx).map_err(js_err)?;
            args.push_arg(hit).catch(&cx).map_err(js_err)?;
            let call_res = f.call_arg::<()>(args);
            self.sink.borrow_mut().flush_run();
            call_res.catch(&cx).map_err(js_err)?;
            Ok(())
        })?;
        let (commands, packed, end, bytes) = {
            let mut s = self.sink.borrow_mut();
            s.flush_run();
            let commands = std::mem::take(&mut s.commands);
            let packed = std::mem::take(&mut s.packed);
            let end = s.done.take();
            (commands, packed, end, s.bytes)
        };
        let restore_buffers = |sink: &Rc<RefCell<NativeSink>>, mut cmds: Vec<Value>, mut pkd: Vec<f32>| {
            cmds.clear();
            pkd.clear();
            let mut s = sink.borrow_mut();
            s.commands = cmds;
            s.packed = pkd;
        };
        if bytes + packed.len() * 4 >= 450_000 {
            restore_buffers(&self.sink, commands, packed);
            bail!(crate::i18n::tr("帧数据超过上限", "Frame data too large"));
        }
        if commands.len() > 4096 {
            restore_buffers(&self.sink, commands, packed);
            bail!(crate::i18n::tr("绘制指令过多", "Too many draw commands"));
        }
        let mut next = 0;
        let mut draws = commands.len();
        for c in &commands {
            let Some(kind) = c.get(0).and_then(Value::as_str) else {
                restore_buffers(&self.sink, commands, packed);
                bail!(crate::i18n::tr("绘制指令无效", "Invalid draw command"));
            };
            let valid = match kind {
                "rects" => {
                    let start = next;
                    next = c[2].as_u64().unwrap_or_default() as usize;
                    if c[1].as_u64() == Some(start as u64)
                        && next > start
                        && next <= packed.len()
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
            if !valid {
                restore_buffers(&self.sink, commands, packed);
                bail!(crate::i18n::tr(
                    "未知绘制指令或非有限坐标",
                    "Unknown command or invalid coordinates"
                ));
            }
        }
        if next != packed.len() {
            restore_buffers(&self.sink, commands, packed);
            bail!(crate::i18n::tr("游戏帧格式无效", "Invalid game frame"));
        }
        if let Err(err) = self.motion.advance(&commands, dt) {
            restore_buffers(&self.sink, commands, packed);
            return Err(err);
        }
        let mut s = self.sink.borrow_mut();
        if !packed.is_empty() || !self.packed.is_empty() {
            let frame = Rc::new(packed);
            s.packed = Rc::try_unwrap(std::mem::replace(&mut self.packed, frame)).unwrap_or_default();
        } else {
            s.packed = packed;
        }
        let frame_cmds = Rc::new(commands);
        s.commands = Rc::try_unwrap(std::mem::replace(&mut self.commands, frame_cmds)).unwrap_or_default();
        drop(s);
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
