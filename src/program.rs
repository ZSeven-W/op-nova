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
            !self.code.is_empty() && self.code.len() <= 256 * 1024,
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
                        | "modelFloor"
                        | "terrain"
                        | "grass"
                        | "water"
                        | "slash"
                        | "ribbon"
                        | "decal"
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
    pub rmb: bool,
    pub wheel: f32,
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
    raw_ptr: usize,
    #[cfg(target_pointer_width = "64")]
    raw_js_str: Option<(*mut rquickjs::qjs::JSContext, rquickjs::qjs::JSValue)>,
    #[allow(dead_code)]
    js_color: Option<Persistent<rquickjs::String<'static>>>,
}

#[cfg(target_pointer_width = "64")]
thread_local! {
    static ACTIVE_FAST_SINK: Cell<*const RefCell<NativeSink>> = const { Cell::new(std::ptr::null()) };
}

#[cfg(target_pointer_width = "64")]
struct FastSinkGuard {
    prev: *const RefCell<NativeSink>,
    sink: *const RefCell<NativeSink>,
}

#[cfg(target_pointer_width = "64")]
impl FastSinkGuard {
    fn enter(sink: &Rc<RefCell<NativeSink>>) -> Self {
        let ptr = Rc::as_ptr(sink);
        let prev = ACTIVE_FAST_SINK.with(|c| c.replace(ptr));
        Self { prev, sink: ptr }
    }
}

#[cfg(target_pointer_width = "64")]
impl Drop for FastSinkGuard {
    fn drop(&mut self) {
        if !self.sink.is_null() {
            // SAFETY: Guard lives strictly inside `ctx.with(...)` where `sink` is alive and single-threaded.
            unsafe { (*self.sink).borrow_mut().flush_run() };
        }
        ACTIVE_FAST_SINK.with(|c| c.set(self.prev));
    }
}

#[cfg(target_pointer_width = "64")]
#[inline(always)]
unsafe fn qjs_raw_f32(v: rquickjs::qjs::JSValue) -> f32 {
    use rquickjs::qjs;
    match v.tag as i32 {
        qjs::JS_TAG_INT => unsafe { v.u.short_big_int as f32 },
        qjs::JS_TAG_FLOAT64 => unsafe { v.u.float64 as f32 },
        qjs::JS_TAG_NULL => 0.,
        qjs::JS_TAG_BOOL => unsafe { if v.u.short_big_int != 0 { 1. } else { 0. } },
        _ => f32::NAN,
    }
}

#[cfg(target_pointer_width = "64")]
#[inline(always)]
fn qjs_undefined() -> rquickjs::qjs::JSValue {
    use rquickjs::qjs;
    qjs::JSValue { u: qjs::JSValueUnion { uint64: 0 }, tag: qjs::JS_TAG_UNDEFINED as i64 }
}

#[cfg(target_pointer_width = "64")]
unsafe extern "C" fn fast_rect_cfunc(
    ctx: *mut rquickjs::qjs::JSContext,
    _this: rquickjs::qjs::JSValue,
    argc: std::ffi::c_int,
    argv: *mut rquickjs::qjs::JSValue,
) -> rquickjs::qjs::JSValue {
    use rquickjs::qjs;
    let sink_ptr = ACTIVE_FAST_SINK.with(Cell::get);
    if sink_ptr.is_null() {
        return qjs_undefined();
    }
    let mut s = unsafe { (*sink_ptr).borrow_mut() };
    s.calls += 1;
    if s.calls > 4096 {
        let msg = b"Frame command budget exceeded\0";
        return unsafe { qjs::JS_ThrowRangeError(ctx, msg.as_ptr() as *const std::ffi::c_char) };
    }
    if argc < 5 || argv.is_null() {
        return qjs_undefined();
    }
    let args = unsafe { std::slice::from_raw_parts(argv, argc as usize) };
    let xv = unsafe { qjs_raw_f32(args[0]) };
    let yv = unsafe { qjs_raw_f32(args[1]) };
    let wv = unsafe { qjs_raw_f32(args[2]) };
    let hv = unsafe { qjs_raw_f32(args[3]) };
    let rv = if argc >= 6 && args[5].tag as i32 != qjs::JS_TAG_UNDEFINED {
        unsafe { qjs_raw_f32(args[5]) }
    } else {
        0.
    };
    if !(xv.is_finite() && yv.is_finite() && wv.is_finite() && hv.is_finite() && rv.is_finite()) {
        let msg = b"Non-finite rect coordinates\0";
        return unsafe { qjs::JS_ThrowRangeError(ctx, msg.as_ptr() as *const std::ffi::c_char) };
    }
    let col = args[4];
    let is_str = col.tag as i32 == qjs::JS_TAG_STRING;
    let col_ptr = if is_str { unsafe { col.u.ptr as usize } } else { 0 };
    let same_color = s.active_run.as_ref().is_some_and(|run| col_ptr != 0 && run.raw_ptr == col_ptr);
    if !same_color {
        s.flush_run();
        let (color_str, raw_js_str, raw_ptr) = if is_str {
            let mut len: qjs::size_t = 0;
            let cstr = unsafe { qjs::JS_ToCStringLen2(ctx, &mut len, col, false) };
            let text = if !cstr.is_null() {
                let bytes = unsafe { std::slice::from_raw_parts(cstr as *const u8, len as usize) };
                let st = String::from_utf8_lossy(bytes).into_owned();
                unsafe { qjs::JS_FreeCString(ctx, cstr) };
                st
            } else {
                String::new()
            };
            let dup = unsafe { qjs::JS_DupValue(ctx, col) };
            (text, Some((ctx, dup)), col_ptr)
        } else {
            (String::new(), None, 0)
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
        s.active_run = Some(ActiveRun { cmd_index, end: start, raw_ptr, raw_js_str, js_color: None });
    }
    s.packed.extend_from_slice(&[xv, yv, wv, hv, rv]);
    if let Some(run) = s.active_run.as_mut() {
        run.end += 5;
    }
    qjs_undefined()
}

struct NativeSink {
    commands: Vec<Value>,
    packed: Vec<f32>,
    active_run: Option<ActiveRun>,
    done: Option<(bool, String)>,
    calls: usize,
    bytes: usize,
}

impl Default for NativeSink {
    fn default() -> Self {
        Self {
            commands: Vec::with_capacity(256),
            packed: Vec::with_capacity(8192),
            active_run: None,
            done: None,
            calls: 0,
            bytes: 0,
        }
    }
}

impl NativeSink {
    fn reset(&mut self) {
        self.flush_run();
        self.commands.clear();
        self.packed.clear();
        self.done = None;
        self.calls = 0;
        self.bytes = 0;
    }

    fn flush_run(&mut self) {
        if let Some(run) = self.active_run.take() {
            #[cfg(target_pointer_width = "64")]
            if let Some((ctx, val)) = run.raw_js_str {
                // SAFETY: `val` was obtained via `JS_DupValue(ctx, ...)` during the live `ctx.with` call.
                unsafe { rquickjs::qjs::JS_FreeValue(ctx, val) };
            }
            if let Some(Value::Array(arr)) = self.commands.get_mut(run.cmd_index) {
                arr[2] = Value::from(run.end);
            }
        }
    }
}

#[inline(always)]
fn js_to_f32(v: &JsValue<'_>) -> f32 {
    if let Some(i) = v.as_int() {
        return i as f32;
    }
    if let Some(f) = v.as_float() {
        return f as f32;
    }
    if v.is_null() {
        return 0.;
    }
    if let Some(b) = v.as_bool() {
        return if b { 1. } else { 0. };
    }
    f32::NAN
}

#[inline(always)]
fn js_string_ptr(v: &JsValue<'_>) -> usize {
    #[cfg(target_pointer_width = "64")]
    {
        if v.is_string() {
            // SAFETY: QuickJS represents strings as pointer-tagged values on 64-bit targets.
            // Callers retain a `Persistent<JsString>` for the lifetime of `ActiveRun` so the
            // address cannot be recycled by GC while compared.
            return unsafe { v.as_raw().u.ptr as usize };
        }
    }
    0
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
        Type::Object => {
            let obj = v.as_object().unwrap();
            let mut map = serde_json::Map::new();
            *bytes += 2;
            for pair in obj.props::<String, JsValue<'_>>() {
                let Ok((k, val)) = pair else { continue };
                if matches!(val.type_of(), Type::Undefined | Type::Function | Type::Symbol) {
                    continue;
                }
                *bytes += k.len() + 4;
                map.insert(k, js_to_json(&val, depth + 1, bytes)?);
                if *bytes > 450_000 || map.len() >= 256 {
                    break;
                }
            }
            Value::Object(map)
        }
        _ => {
            *bytes += 5;
            Value::Null
        }
    })
}

pub(crate) fn json_to_js<'js>(cx: &Ctx<'js>, v: &Value) -> rquickjs::Result<JsValue<'js>> {
    match v {
        Value::Null => Ok(JsValue::new_null(cx.clone())),
        Value::Bool(b) => Ok(JsValue::new_bool(cx.clone(), *b)),
        Value::Number(n) => {
            if let Some(i) = n.as_i64().filter(|&i| i >= i32::MIN as i64 && i <= i32::MAX as i64) {
                Ok(JsValue::new_int(cx.clone(), i as i32))
            } else {
                Ok(JsValue::new_float(cx.clone(), n.as_f64().unwrap_or(0.)))
            }
        }
        Value::String(s) => Ok(rquickjs::String::from_str(cx.clone(), s)?.into_value()),
        Value::Array(arr) => {
            let out = rquickjs::Array::new(cx.clone())?;
            for (i, item) in arr.iter().enumerate() {
                out.set(i, json_to_js(cx, item)?)?;
            }
            Ok(out.into_value())
        }
        Value::Object(map) => {
            let obj = Object::new(cx.clone())?;
            for (k, val) in map {
                obj.set(k.as_str(), json_to_js(cx, val)?)?;
            }
            Ok(obj.into_value())
        }
    }
}

fn bind_save<'js>(
    cx: &Ctx<'js>,
    save_ref: Rc<RefCell<crate::save::SaveStore>>,
) -> rquickjs::Result<Function<'js>> {
    Function::new(
        cx.clone(),
        move |cx: Ctx<'js>,
              op: String,
              slot: String,
              data: JsValue<'js>,
              version: i32|
              -> rquickjs::Result<JsValue<'js>> {
            let out = match op.as_str() {
                "set" => {
                    let mut bytes = 0usize;
                    let val = js_to_json(&data, 0, &mut bytes)?;
                    let ok = save_ref.borrow_mut().set(&slot, val, version.max(1) as u32).unwrap_or(false);
                    Value::Bool(ok)
                }
                "get" => save_ref.borrow().get(&slot).unwrap_or(Value::Null),
                "meta" => save_ref
                    .borrow()
                    .meta(&slot)
                    .map(|m| {
                        serde_json::json!({
                            "version": m.version,
                            "updatedAt": m.updated_at,
                            "bytes": m.bytes
                        })
                    })
                    .unwrap_or(Value::Null),
                "del" => Value::Bool(save_ref.borrow_mut().del(&slot)),
                "keys" => Value::Array(save_ref.borrow().keys().into_iter().map(Value::String).collect()),
                "clear" => {
                    save_ref.borrow_mut().clear();
                    Value::Bool(true)
                }
                _ => Value::Null,
            };
            json_to_js(&cx, &out)
        },
    )
}

fn bind_json_engine<'js, T: 'static>(
    cx: &Ctx<'js>,
    engine: Rc<RefCell<T>>,
    call: fn(&mut T, &str, &Value) -> Value,
) -> rquickjs::Result<Function<'js>> {
    Function::new(
        cx.clone(),
        move |cx: Ctx<'js>, op: String, args: JsValue<'js>| -> rquickjs::Result<JsValue<'js>> {
            let mut bytes = 0usize;
            let val = js_to_json(&args, 0, &mut bytes)?;
            let out = call(&mut engine.borrow_mut(), &op, &val);
            json_to_js(&cx, &out)
        },
    )
}

fn bind_prof<'js>(
    cx: &Ctx<'js>,
    prof_ref: Rc<RefCell<crate::gamepad::FrameProfiler>>,
) -> rquickjs::Result<Function<'js>> {
    Function::new(
        cx.clone(),
        move |cx: Ctx<'js>, op: String, arg: Opt<JsValue<'js>>| -> rquickjs::Result<JsValue<'js>> {
            let mut p = prof_ref.borrow_mut();
            match op.as_str() {
                "begin" => {
                    if let Some(s) = arg.0.and_then(|v| v.as_string().and_then(|s| s.to_string().ok())) {
                        p.begin_scope(&s);
                    }
                    Ok(JsValue::new_bool(cx, true))
                }
                "end" => {
                    if let Some(s) = arg.0.and_then(|v| v.as_string().and_then(|s| s.to_string().ok())) {
                        p.end_scope(&s);
                    }
                    Ok(JsValue::new_bool(cx, true))
                }
                "overlay" => {
                    if let Some(b) = arg.0.and_then(|v| v.as_bool()) {
                        p.overlay = b;
                    } else {
                        p.overlay = !p.overlay;
                    }
                    Ok(JsValue::new_bool(cx, p.overlay))
                }
                "stats" => json_to_js(&cx, &p.stats_json()),
                _ => Ok(JsValue::new_null(cx)),
            }
        },
    )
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
    pub audio: Rc<RefCell<crate::audio::AudioEngine>>,
    #[allow(dead_code)]
    pub save: Rc<RefCell<crate::save::SaveStore>>,
    #[allow(dead_code)]
    pub phys2d: Rc<RefCell<crate::physics2d::World2d>>,
    #[allow(dead_code)]
    pub phys3d: Rc<RefCell<crate::physics3d::World3d>>,
    #[allow(dead_code)]
    pub nav: Rc<RefCell<crate::nav::NavEngine>>,
    pub shaders: Rc<RefCell<crate::shader_dsl::ShaderLibrary>>,
    #[allow(dead_code)]
    pub net: Rc<RefCell<crate::multiplayer::NetSession>>,
    pub gamepad: Rc<RefCell<crate::gamepad::GamepadHub>>,
    pub profiler: Rc<RefCell<crate::gamepad::FrameProfiler>>,
    #[allow(dead_code)]
    pub xr: Rc<RefCell<crate::xr::XrRuntime>>,
    pub level: Rc<RefCell<crate::level_edit::LevelStore>>,
    #[allow(dead_code)]
    pub particles: Rc<RefCell<crate::particles::ParticleHub>>,
    pub end: Option<(bool, String)>,
    pub size: (f32, f32),
    pub input: Input,
    pub paused: bool,
    previous: Instant,
    stepped: bool,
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
        Self::create(
            spec,
            art,
            crate::audio::AudioEngine::headless(),
            crate::save::SaveStore::memory(),
            crate::level_edit::LevelStore::memory(),
        )
    }
    pub fn new_interactive(
        spec: &Program,
        art: &BTreeMap<String, String>,
        lib: &crate::library::Library,
        standalone: bool,
        title: &str,
    ) -> Result<Self> {
        let audio = crate::audio::AudioEngine::live();
        if let Ok(files) = lib.list_audio() {
            for file in files {
                if let Ok(path) = lib.path(&file)
                    && let Ok(clip) = crate::audio::decode_audio_file(&path)
                {
                    audio.load_clip(file, clip);
                }
            }
        }
        let save = crate::save::SaveStore::for_project(&lib.0, standalone, title);
        let level = crate::level_edit::LevelStore::load(&lib.0);
        Self::create(spec, art, audio, save, level)
    }
    fn create(
        spec: &Program,
        art: &BTreeMap<String, String>,
        audio_engine: crate::audio::AudioEngine,
        save_store: crate::save::SaveStore,
        level_store: crate::level_edit::LevelStore,
    ) -> Result<Self> {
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
        let audio = Rc::new(RefCell::new(audio_engine));
        let save = Rc::new(RefCell::new(save_store));
        let phys2d = Rc::new(RefCell::new(crate::physics2d::World2d::default()));
        let phys3d = Rc::new(RefCell::new(crate::physics3d::World3d::default()));
        let nav = Rc::new(RefCell::new(crate::nav::NavEngine::default()));
        let shaders = Rc::new(RefCell::new(crate::shader_dsl::ShaderLibrary::default()));
        let net = Rc::new(RefCell::new(crate::multiplayer::NetSession::default()));
        let gamepad = Rc::new(RefCell::new(crate::gamepad::GamepadHub::new()));
        let profiler = Rc::new(RefCell::new(crate::gamepad::FrameProfiler::default()));
        let xr = Rc::new(RefCell::new(crate::xr::XrRuntime::probe()));
        let level = Rc::new(RefCell::new(level_store));
        let particles = Rc::new(RefCell::new(crate::particles::ParticleHub::default()));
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
                    let col_ptr = js_string_ptr(&color);
                    let same_color = if let Some(run) = s.active_run.as_ref() {
                        if col_ptr != 0 && run.raw_ptr == col_ptr {
                            true
                        } else if let Some(saved) = run.js_color.as_ref()
                            && color.is_string()
                        {
                            saved
                                .clone()
                                .restore(color.ctx())
                                .is_ok_and(|prev| prev.as_value().strict_eq(&color))
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    if !same_color {
                        s.flush_run();
                        let (color_str, js_color, raw_ptr) = if let Some(js_str) = color.as_string() {
                            (
                                js_str.to_string()?,
                                Some(Persistent::save(color.ctx(), js_str.clone())),
                                col_ptr,
                            )
                        } else {
                            (String::new(), None, 0)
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
                        s.active_run = Some(ActiveRun {
                            cmd_index,
                            end: start,
                            raw_ptr,
                            #[cfg(target_pointer_width = "64")]
                            raw_js_str: None,
                            js_color,
                        });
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

            let circles_sink = sink.clone();
            let circles_fn = Function::new(
                cx.clone(),
                move |cx: Ctx<'_>, coords: JsValue<'_>, color: JsValue<'_>| -> rquickjs::Result<()> {
                    let mut s = circles_sink.borrow_mut();
                    let (start, count) = if let Some(ta) = coords
                        .as_object()
                        .and_then(|o| rquickjs::TypedArray::<f32>::from_object(o.clone()).ok())
                    {
                        // SAFETY: QuickJS is single-threaded and no JS runs while `bytes` is borrowed.
                        let bytes = unsafe { ta.as_bytes() }.unwrap_or(&[]);
                        let n = bytes.len() / 12;
                        if n == 0 {
                            return Ok(());
                        }
                        s.calls += n;
                        if s.calls > 4096 {
                            return Err(Exception::throw_range(&cx, "Frame command budget exceeded"));
                        }
                        s.flush_run();
                        let st = s.packed.len();
                        s.packed.reserve(n * 5);
                        for c in bytes[..n * 12].chunks_exact(12) {
                            let xv = f32::from_ne_bytes([c[0], c[1], c[2], c[3]]);
                            let yv = f32::from_ne_bytes([c[4], c[5], c[6], c[7]]);
                            let rv = f32::from_ne_bytes([c[8], c[9], c[10], c[11]]);
                            if !(xv.is_finite() && yv.is_finite() && rv.is_finite() && rv > 0.) {
                                s.packed.truncate(st);
                                return Err(Exception::throw_range(&cx, "Invalid circle coordinates"));
                            }
                            let d = rv * 2.;
                            s.packed.extend_from_slice(&[xv - rv, yv - rv, d, d, rv]);
                        }
                        (st, n)
                    } else if let Some(arr) = coords.as_array() {
                        let n = arr.len() / 3;
                        if n == 0 {
                            return Ok(());
                        }
                        s.calls += n;
                        if s.calls > 4096 {
                            return Err(Exception::throw_range(&cx, "Frame command budget exceeded"));
                        }
                        s.flush_run();
                        let st = s.packed.len();
                        s.packed.reserve(n * 5);
                        for idx in 0..n {
                            let xv = js_to_f32(&arr.get::<JsValue<'_>>(idx * 3)?);
                            let yv = js_to_f32(&arr.get::<JsValue<'_>>(idx * 3 + 1)?);
                            let rv = js_to_f32(&arr.get::<JsValue<'_>>(idx * 3 + 2)?);
                            if !(xv.is_finite() && yv.is_finite() && rv.is_finite() && rv > 0.) {
                                s.packed.truncate(st);
                                return Err(Exception::throw_range(&cx, "Invalid circle coordinates"));
                            }
                            let d = rv * 2.;
                            s.packed.extend_from_slice(&[xv - rv, yv - rv, d, d, rv]);
                        }
                        (st, n)
                    } else {
                        return Ok(());
                    };
                    let color_str = if let Some(js_str) = color.as_string() {
                        js_str.to_string()?
                    } else {
                        String::new()
                    };
                    s.bytes += 24 + color_str.len();
                    s.commands.push(Value::Array(vec![
                        Value::String("rects".into()),
                        Value::from(start),
                        Value::from(start + count * 5),
                        Value::String(color_str),
                    ]));
                    Ok(())
                },
            )
            .catch(&cx)
            .map_err(js_err)?;

            let rects_sink = sink.clone();
            let rects_fn = Function::new(
                cx.clone(),
                move |cx: Ctx<'_>, coords: JsValue<'_>, color: JsValue<'_>| -> rquickjs::Result<()> {
                    let mut s = rects_sink.borrow_mut();
                    let (start, count) = if let Some(ta) = coords
                        .as_object()
                        .and_then(|o| rquickjs::TypedArray::<f32>::from_object(o.clone()).ok())
                    {
                        // SAFETY: QuickJS is single-threaded and no JS runs while `bytes` is borrowed.
                        let bytes = unsafe { ta.as_bytes() }.unwrap_or(&[]);
                        let n = bytes.len() / 20;
                        if n == 0 {
                            return Ok(());
                        }
                        s.calls += n;
                        if s.calls > 4096 {
                            return Err(Exception::throw_range(&cx, "Frame command budget exceeded"));
                        }
                        s.flush_run();
                        let st = s.packed.len();
                        s.packed.reserve(n * 5);
                        for b in bytes[..n * 20].chunks_exact(4) {
                            let f = f32::from_ne_bytes([b[0], b[1], b[2], b[3]]);
                            if !f.is_finite() {
                                s.packed.truncate(st);
                                return Err(Exception::throw_range(&cx, "Non-finite rect coordinates"));
                            }
                            s.packed.push(f);
                        }
                        (st, n)
                    } else if let Some(arr) = coords.as_array() {
                        let n = arr.len() / 5;
                        if n == 0 {
                            return Ok(());
                        }
                        s.calls += n;
                        if s.calls > 4096 {
                            return Err(Exception::throw_range(&cx, "Frame command budget exceeded"));
                        }
                        s.flush_run();
                        let st = s.packed.len();
                        s.packed.reserve(n * 5);
                        for idx in 0..n * 5 {
                            let v: JsValue<'_> = arr.get(idx)?;
                            let f = js_to_f32(&v);
                            if !f.is_finite() {
                                s.packed.truncate(st);
                                return Err(Exception::throw_range(&cx, "Non-finite rect coordinates"));
                            }
                            s.packed.push(f);
                        }
                        (st, n)
                    } else {
                        return Ok(());
                    };
                    let color_str = if let Some(js_str) = color.as_string() {
                        js_str.to_string()?
                    } else {
                        String::new()
                    };
                    s.bytes += 24 + color_str.len();
                    s.commands.push(Value::Array(vec![
                        Value::String("rects".into()),
                        Value::from(start),
                        Value::from(start + count * 5),
                        Value::String(color_str),
                    ]));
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

            let audio_ref = audio.clone();
            let audio_fn = Function::new(
                cx.clone(),
                move |op: String, a: JsValue<'_>, b: JsValue<'_>| -> rquickjs::Result<()> {
                    let mut bytes = 0usize;
                    let va = js_to_json(&a, 0, &mut bytes)?;
                    let vb = js_to_json(&b, 0, &mut bytes)?;
                    audio_ref.borrow_mut().dispatch(&op, &va, &vb);
                    Ok(())
                },
            )
            .catch(&cx)
            .map_err(js_err)?;

            let save_fn = bind_save(&cx, save.clone()).catch(&cx).map_err(js_err)?;
            let phys2d_fn = bind_json_engine(&cx, phys2d.clone(), crate::physics2d::World2d::dispatch)
                .catch(&cx)
                .map_err(js_err)?;
            let phys3d_fn = bind_json_engine(&cx, phys3d.clone(), crate::physics3d::World3d::dispatch)
                .catch(&cx)
                .map_err(js_err)?;
            let nav_fn = bind_json_engine(&cx, nav.clone(), crate::nav::NavEngine::dispatch)
                .catch(&cx)
                .map_err(js_err)?;
            let net_fn = bind_json_engine(&cx, net.clone(), crate::multiplayer::NetSession::dispatch)
                .catch(&cx)
                .map_err(js_err)?;
            let shader_ref = shaders.clone();
            let shader_fn = Function::new(cx.clone(), move |name: String, expr: String| -> bool {
                shader_ref.borrow_mut().define(&name, &expr).is_ok()
            })
            .catch(&cx)
            .map_err(js_err)?;
            let shader_code_ref = shaders.clone();
            let shader_code_fn = Function::new(cx.clone(), move |name: String, code: String| -> bool {
                shader_code_ref.borrow_mut().define_code(&name, &code).is_ok()
            })
            .catch(&cx)
            .map_err(js_err)?;
            let pad_ref = gamepad.clone();
            let rumble_fn =
                Function::new(cx.clone(), move |idx: usize, low: f32, high: f32, dur_ms: u32| -> bool {
                    pad_ref.borrow_mut().rumble(idx, low, high, dur_ms)
                })
                .catch(&cx)
                .map_err(js_err)?;
            let prof_fn = bind_prof(&cx, profiler.clone()).catch(&cx).map_err(js_err)?;
            let xr_fn = bind_json_engine(&cx, xr.clone(), |x, op, a| x.dispatch(op, a))
                .catch(&cx)
                .map_err(js_err)?;
            let level_fn = bind_json_engine(&cx, level.clone(), |l, op, a| l.dispatch(op, a))
                .catch(&cx)
                .map_err(js_err)?;
            let particles_fn = bind_json_engine(&cx, particles.clone(), |p, op, a| p.dispatch(op, a))
                .catch(&cx)
                .map_err(js_err)?;
            let pdraw_hub = particles.clone();
            let pdraw_sink = sink.clone();
            let particles_draw_fn = Function::new(cx.clone(), move |id: String| -> usize {
                let mut s = pdraw_sink.borrow_mut();
                let budget_3d = 4096usize.saturating_sub(s.calls);
                if budget_3d == 0 {
                    return 0;
                }
                s.flush_run();
                let hub = pdraw_hub.borrow();
                let s = &mut *s;
                let cmds_before = s.commands.len();
                let d2 = hub.pack_2d_draw(
                    &id,
                    crate::particles::MAX_PARTICLES_TOTAL,
                    &mut s.packed,
                    &mut s.commands,
                    &mut s.bytes,
                );
                if d2 > 0 {
                    s.calls += (s.commands.len() - cmds_before).max(1);
                    return d2;
                }
                let d3 = hub.pack_3d_draw(&id, budget_3d, &mut s.commands, &mut s.bytes);
                s.calls += d3;
                d3
            })
            .catch(&cx)
            .map_err(js_err)?;

            let sprites_sink = sink.clone();
            let sprites_fn = Function::new(
                cx.clone(),
                move |cx: Ctx<'_>, role: String, coords: JsValue<'_>| -> rquickjs::Result<()> {
                    let mut s = sprites_sink.borrow_mut();
                    let role_clean: String = role.chars().take(40).collect();
                    let emit_one = |s: &mut NativeSink, x: f32, y: f32, w: f32, h: f32, ang: f32| {
                        s.bytes += 36 + role_clean.len();
                        s.commands.push(Value::Array(vec![
                            Value::String("sprite".into()),
                            Value::String(role_clean.clone()),
                            Value::from(x),
                            Value::from(y),
                            Value::from(w),
                            Value::from(h),
                            Value::from(ang),
                            Value::Bool(false),
                        ]));
                    };
                    if let Some(ta) = coords
                        .as_object()
                        .and_then(|o| rquickjs::TypedArray::<f32>::from_object(o.clone()).ok())
                    {
                        let bytes = unsafe { ta.as_bytes() }.unwrap_or(&[]);
                        let n = bytes.len() / 20;
                        if n == 0 {
                            return Ok(());
                        }
                        s.calls += n;
                        if s.calls > 4096 {
                            return Err(Exception::throw_range(&cx, "Frame command budget exceeded"));
                        }
                        s.flush_run();
                        s.commands.reserve(n);
                        for c in bytes[..n * 20].chunks_exact(20) {
                            let x = f32::from_ne_bytes([c[0], c[1], c[2], c[3]]);
                            let y = f32::from_ne_bytes([c[4], c[5], c[6], c[7]]);
                            let w = f32::from_ne_bytes([c[8], c[9], c[10], c[11]]);
                            let h = f32::from_ne_bytes([c[12], c[13], c[14], c[15]]);
                            let a = f32::from_ne_bytes([c[16], c[17], c[18], c[19]]);
                            if x.is_finite()
                                && y.is_finite()
                                && w.is_finite()
                                && h.is_finite()
                                && a.is_finite()
                            {
                                emit_one(&mut s, x, y, w, h, a);
                            }
                        }
                    } else if let Some(arr) = coords.as_array() {
                        let n = arr.len() / 5;
                        if n == 0 {
                            return Ok(());
                        }
                        s.calls += n;
                        if s.calls > 4096 {
                            return Err(Exception::throw_range(&cx, "Frame command budget exceeded"));
                        }
                        s.flush_run();
                        s.commands.reserve(n);
                        for idx in 0..n {
                            let x = js_to_f32(&arr.get::<JsValue<'_>>(idx * 5)?);
                            let y = js_to_f32(&arr.get::<JsValue<'_>>(idx * 5 + 1)?);
                            let w = js_to_f32(&arr.get::<JsValue<'_>>(idx * 5 + 2)?);
                            let h = js_to_f32(&arr.get::<JsValue<'_>>(idx * 5 + 3)?);
                            let a = js_to_f32(&arr.get::<JsValue<'_>>(idx * 5 + 4)?);
                            if x.is_finite()
                                && y.is_finite()
                                && w.is_finite()
                                && h.is_finite()
                                && a.is_finite()
                            {
                                emit_one(&mut s, x, y, w, h, a);
                            }
                        }
                    }
                    Ok(())
                },
            )
            .catch(&cx)
            .map_err(js_err)?;

            let boxes_sink = sink.clone();
            let boxes_fn = Function::new(
                cx.clone(),
                move |cx: Ctx<'_>, coords: JsValue<'_>, color: JsValue<'_>| -> rquickjs::Result<()> {
                    let mut s = boxes_sink.borrow_mut();
                    let col = if let Some(js_str) = color.as_string() {
                        js_str.to_string()?
                    } else {
                        "#cbd5e1".into()
                    };
                    let emit_box = |s: &mut NativeSink, x: f32, y: f32, z: f32, w: f32, h: f32, d: f32| {
                        s.bytes += 44 + col.len();
                        s.commands.push(Value::Array(vec![
                            Value::String("box".into()),
                            Value::from(x),
                            Value::from(y),
                            Value::from(z),
                            Value::from(w),
                            Value::from(h),
                            Value::from(d),
                            Value::String(col.clone()),
                            Value::from(0),
                            Value::from(0),
                            Value::from(0),
                        ]));
                    };
                    if let Some(ta) = coords
                        .as_object()
                        .and_then(|o| rquickjs::TypedArray::<f32>::from_object(o.clone()).ok())
                    {
                        let bytes = unsafe { ta.as_bytes() }.unwrap_or(&[]);
                        let n = bytes.len() / 24;
                        if n == 0 {
                            return Ok(());
                        }
                        s.calls += n;
                        if s.calls > 4096 {
                            return Err(Exception::throw_range(&cx, "Frame command budget exceeded"));
                        }
                        s.flush_run();
                        s.commands.reserve(n);
                        for c in bytes[..n * 24].chunks_exact(24) {
                            let vals = [
                                f32::from_ne_bytes([c[0], c[1], c[2], c[3]]),
                                f32::from_ne_bytes([c[4], c[5], c[6], c[7]]),
                                f32::from_ne_bytes([c[8], c[9], c[10], c[11]]),
                                f32::from_ne_bytes([c[12], c[13], c[14], c[15]]),
                                f32::from_ne_bytes([c[16], c[17], c[18], c[19]]),
                                f32::from_ne_bytes([c[20], c[21], c[22], c[23]]),
                            ];
                            if vals.iter().all(|v| v.is_finite()) {
                                emit_box(&mut s, vals[0], vals[1], vals[2], vals[3], vals[4], vals[5]);
                            }
                        }
                    } else if let Some(arr) = coords.as_array() {
                        let n = arr.len() / 6;
                        if n == 0 {
                            return Ok(());
                        }
                        s.calls += n;
                        if s.calls > 4096 {
                            return Err(Exception::throw_range(&cx, "Frame command budget exceeded"));
                        }
                        s.flush_run();
                        s.commands.reserve(n);
                        for idx in 0..n {
                            let x = js_to_f32(&arr.get::<JsValue<'_>>(idx * 6)?);
                            let y = js_to_f32(&arr.get::<JsValue<'_>>(idx * 6 + 1)?);
                            let z = js_to_f32(&arr.get::<JsValue<'_>>(idx * 6 + 2)?);
                            let w = js_to_f32(&arr.get::<JsValue<'_>>(idx * 6 + 3)?);
                            let h = js_to_f32(&arr.get::<JsValue<'_>>(idx * 6 + 4)?);
                            let d = js_to_f32(&arr.get::<JsValue<'_>>(idx * 6 + 5)?);
                            if x.is_finite()
                                && y.is_finite()
                                && z.is_finite()
                                && w.is_finite()
                                && h.is_finite()
                                && d.is_finite()
                            {
                                emit_box(&mut s, x, y, z, w, h, d);
                            }
                        }
                    }
                    Ok(())
                },
            )
            .catch(&cx)
            .map_err(js_err)?;

            let spheres_sink = sink.clone();
            let spheres_fn = Function::new(
                cx.clone(),
                move |cx: Ctx<'_>, coords: JsValue<'_>, color: JsValue<'_>| -> rquickjs::Result<()> {
                    let mut s = spheres_sink.borrow_mut();
                    let col = if let Some(js_str) = color.as_string() {
                        js_str.to_string()?
                    } else {
                        "#cbd5e1".into()
                    };
                    let emit_sph = |s: &mut NativeSink, x: f32, y: f32, z: f32, r: f32| {
                        s.bytes += 36 + col.len();
                        s.commands.push(Value::Array(vec![
                            Value::String("sphere".into()),
                            Value::from(x),
                            Value::from(y),
                            Value::from(z),
                            Value::from(r),
                            Value::String(col.clone()),
                        ]));
                    };
                    if let Some(ta) = coords
                        .as_object()
                        .and_then(|o| rquickjs::TypedArray::<f32>::from_object(o.clone()).ok())
                    {
                        let bytes = unsafe { ta.as_bytes() }.unwrap_or(&[]);
                        let n = bytes.len() / 16;
                        if n == 0 {
                            return Ok(());
                        }
                        s.calls += n;
                        if s.calls > 4096 {
                            return Err(Exception::throw_range(&cx, "Frame command budget exceeded"));
                        }
                        s.flush_run();
                        s.commands.reserve(n);
                        for c in bytes[..n * 16].chunks_exact(16) {
                            let x = f32::from_ne_bytes([c[0], c[1], c[2], c[3]]);
                            let y = f32::from_ne_bytes([c[4], c[5], c[6], c[7]]);
                            let z = f32::from_ne_bytes([c[8], c[9], c[10], c[11]]);
                            let r = f32::from_ne_bytes([c[12], c[13], c[14], c[15]]);
                            if x.is_finite() && y.is_finite() && z.is_finite() && r.is_finite() && r > 0. {
                                emit_sph(&mut s, x, y, z, r);
                            }
                        }
                    } else if let Some(arr) = coords.as_array() {
                        let n = arr.len() / 4;
                        if n == 0 {
                            return Ok(());
                        }
                        s.calls += n;
                        if s.calls > 4096 {
                            return Err(Exception::throw_range(&cx, "Frame command budget exceeded"));
                        }
                        s.flush_run();
                        s.commands.reserve(n);
                        for idx in 0..n {
                            let x = js_to_f32(&arr.get::<JsValue<'_>>(idx * 4)?);
                            let y = js_to_f32(&arr.get::<JsValue<'_>>(idx * 4 + 1)?);
                            let z = js_to_f32(&arr.get::<JsValue<'_>>(idx * 4 + 2)?);
                            let r = js_to_f32(&arr.get::<JsValue<'_>>(idx * 4 + 3)?);
                            if x.is_finite() && y.is_finite() && z.is_finite() && r.is_finite() && r > 0. {
                                emit_sph(&mut s, x, y, z, r);
                            }
                        }
                    }
                    Ok(())
                },
            )
            .catch(&cx)
            .map_err(js_err)?;

            #[cfg(target_pointer_width = "64")]
            {
                let _ = rect_fn;
                let name = b"rect\0";
                let raw_fn = unsafe {
                    rquickjs::qjs::JS_NewCFunction2(
                        cx.as_raw().as_ptr(),
                        Some(fast_rect_cfunc),
                        name.as_ptr() as *const std::ffi::c_char,
                        6,
                        rquickjs::qjs::JSCFunctionEnum_JS_CFUNC_generic,
                        0,
                    )
                };
                let js_rect = unsafe { JsValue::from_raw(cx.clone(), raw_fn) };
                host.set("rect", js_rect).catch(&cx).map_err(js_err)?;
            }
            let terrain_fn = Function::new(
                cx.clone(),
                move |_cx: Ctx<'_>, args: Rest<JsValue<'_>>| -> rquickjs::Result<bool> {
                    if args.0.len() < 7 {
                        return Ok(false);
                    }
                    let id = args.0[0].as_string().and_then(|s| s.to_string().ok()).unwrap_or_default();
                    let cols = js_to_f32(&args.0[1]) as i32;
                    let rows = js_to_f32(&args.0[2]) as i32;
                    let cell = js_to_f32(&args.0[3]);
                    let ox = js_to_f32(&args.0[4]);
                    let oz = js_to_f32(&args.0[5]);
                    if cols < 2 || rows < 2 {
                        return Ok(false);
                    }
                    let heights_val = &args.0[6];
                    let heights: Vec<f32> = if let Some(ta) = heights_val
                        .as_object()
                        .and_then(|o| rquickjs::TypedArray::<f32>::from_object(o.clone()).ok())
                    {
                        let bytes = unsafe { ta.as_bytes() }.unwrap_or(&[]);
                        bytes
                            .chunks_exact(4)
                            .map(|c| f32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
                            .collect()
                    } else if let Some(arr) = heights_val.as_array() {
                        let mut v = Vec::with_capacity(arr.len());
                        for i in 0..arr.len() {
                            v.push(js_to_f32(&arr.get::<JsValue<'_>>(i)?));
                        }
                        v
                    } else {
                        return Ok(false);
                    };
                    let colors: Option<Vec<[u8; 4]>> = args.0.get(7).and_then(|cv| {
                        let ta = cv
                            .as_object()
                            .and_then(|o| rquickjs::TypedArray::<u8>::from_object(o.clone()).ok())?;
                        let bytes = unsafe { ta.as_bytes() }.unwrap_or(&[]);
                        Some(bytes.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect())
                    });
                    let water_y = args.0.get(8).map(js_to_f32).unwrap_or(0.);
                    let ok = crate::space::register_terrain(
                        &id,
                        cols as usize,
                        rows as usize,
                        cell,
                        ox,
                        oz,
                        &heights,
                        colors.as_deref(),
                        water_y,
                    )
                    .is_ok();
                    Ok(ok)
                },
            )
            .catch(&cx)
            .map_err(js_err)?;
            let grass_fn = Function::new(
                cx.clone(),
                move |_cx: Ctx<'_>, args: Rest<JsValue<'_>>| -> rquickjs::Result<bool> {
                    if args.0.len() < 2 {
                        return Ok(false);
                    }
                    let id = args.0[0].as_string().and_then(|s| s.to_string().ok()).unwrap_or_default();
                    let tid = args.0[1].as_string().and_then(|s| s.to_string().ok()).unwrap_or_default();
                    let seed = args.0.get(2).map(js_to_f32).unwrap_or(7.) as u32;
                    let density = args.0.get(3).map(js_to_f32).unwrap_or(14.);
                    let min_h = args.0.get(4).map(js_to_f32).unwrap_or(0.26);
                    let max_h = args.0.get(5).map(js_to_f32).unwrap_or(0.52);
                    let blade_w = args.0.get(6).map(js_to_f32).unwrap_or(0.055);
                    let radius = args.0.get(7).map(js_to_f32).unwrap_or(68.);
                    Ok(crate::space::register_grass(
                        &id, &tid, seed, density, min_h, max_h, blade_w, radius,
                    )
                    .is_ok())
                },
            )
            .catch(&cx)
            .map_err(js_err)?;
            #[cfg(not(target_pointer_width = "64"))]
            host.set("rect", rect_fn).catch(&cx).map_err(js_err)?;
            host.set("rects", rects_fn).catch(&cx).map_err(js_err)?;
            host.set("circles", circles_fn).catch(&cx).map_err(js_err)?;
            host.set("sprites", sprites_fn).catch(&cx).map_err(js_err)?;
            host.set("boxes", boxes_fn).catch(&cx).map_err(js_err)?;
            host.set("spheres", spheres_fn).catch(&cx).map_err(js_err)?;
            host.set("emit", emit_fn).catch(&cx).map_err(js_err)?;
            host.set("finish", finish_fn).catch(&cx).map_err(js_err)?;
            host.set("audio", audio_fn).catch(&cx).map_err(js_err)?;
            host.set("save", save_fn).catch(&cx).map_err(js_err)?;
            host.set("phys2d", phys2d_fn).catch(&cx).map_err(js_err)?;
            host.set("phys3d", phys3d_fn).catch(&cx).map_err(js_err)?;
            host.set("nav", nav_fn).catch(&cx).map_err(js_err)?;
            host.set("net", net_fn).catch(&cx).map_err(js_err)?;
            host.set("shader", shader_fn).catch(&cx).map_err(js_err)?;
            host.set("shaderCode", shader_code_fn).catch(&cx).map_err(js_err)?;
            host.set("rumble", rumble_fn).catch(&cx).map_err(js_err)?;
            host.set("prof", prof_fn).catch(&cx).map_err(js_err)?;
            host.set("xr", xr_fn).catch(&cx).map_err(js_err)?;
            host.set("level", level_fn).catch(&cx).map_err(js_err)?;
            host.set("particles", particles_fn).catch(&cx).map_err(js_err)?;
            host.set("particlesDraw", particles_draw_fn).catch(&cx).map_err(js_err)?;
            host.set("terrain", terrain_fn).catch(&cx).map_err(js_err)?;
            host.set("grass", grass_fn).catch(&cx).map_err(js_err)?;
            cx.globals().set("__nova_host", host).catch(&cx).map_err(js_err)?;
            #[cfg(target_pointer_width = "64")]
            let _guard = FastSinkGuard::enter(&sink);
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
            audio,
            save,
            phys2d,
            phys3d,
            nav,
            shaders,
            net,
            gamepad,
            profiler,
            xr,
            level,
            particles,
            end: None,
            input: Input { mx: spec.size().0 * 0.5, my: spec.size().1 * 0.5, ..Default::default() },
            paused: false,
            previous: Instant::now(),
            stepped: false,
        };
        m.step(1. / 60.)?;
        Ok(m)
    }
    pub fn step(&mut self, dt: f32) -> Result<()> {
        if self.end.is_some() || self.paused {
            return Ok(());
        }
        self.sink.borrow_mut().reset();
        self.gamepad.borrow_mut().poll();
        let pads_snap = if self.gamepad.borrow().any_connected() {
            Some(self.gamepad.borrow().snapshot_json())
        } else {
            None
        };
        self.profiler.borrow_mut().begin_frame();
        let step_t0 = Instant::now();
        self.interrupts.set(0);
        let budget_ms = if self.stepped { 100 } else { 250 };
        self.stepped = true;
        self.deadline.set(Instant::now() + Duration::from_millis(budget_ms));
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
            let pads_js: JsValue<'_> = match &pads_snap {
                Some(snap) => json_to_js(&cx, snap).catch(&cx).map_err(js_err)?,
                None => JsValue::new_null(cx.clone()),
            };
            let mut args = Args::new(cx.clone(), 12);
            args.push_args([dt, self.input.mx, self.input.my, self.input.dx, self.input.dy])
                .catch(&cx)
                .map_err(js_err)?;
            args.push_arg(self.input.fire).catch(&cx).map_err(js_err)?;
            args.push_arg(self.input.click).catch(&cx).map_err(js_err)?;
            args.push_arg(down).catch(&cx).map_err(js_err)?;
            args.push_arg(hit).catch(&cx).map_err(js_err)?;
            args.push_arg(pads_js).catch(&cx).map_err(js_err)?;
            args.push_arg(self.input.rmb).catch(&cx).map_err(js_err)?;
            args.push_arg(self.input.wheel).catch(&cx).map_err(js_err)?;
            #[cfg(target_pointer_width = "64")]
            let _guard = FastSinkGuard::enter(&self.sink);
            let call_res = f.call_arg::<()>(args);
            self.sink.borrow_mut().flush_run();
            call_res.catch(&cx).map_err(js_err)?;
            Ok(())
        })?;
        let script_ms = step_t0.elapsed().as_secs_f32() * 1000.;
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
                | "ring3d" | "model" | "modelFloor" | "terrain" | "grass" | "water" | "slash"
                | "ribbon" | "decal" | "light" | "pointLight" | "spotLight" | "sky" | "tonemap"
                | "actor" | "material" | "xr" => true,
                "rect" | "strokeRect" | "line" | "sprite" => {
                    c[1].is_number() || kind == "sprite" && c[1].is_string()
                }
                "circle" | "ring" | "arc" | "poly" | "text" | "gradient" | "glow" | "postfx" | "shader"
                | "path" | "shadow" | "circleFill" => true,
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
        self.profiler.borrow_mut().record_frame(dt, script_ms, draws);
        if let Some(cam) = commands.iter().find(|c| c[0] == "camera") {
            let f = |i: usize| cam.get(i).and_then(Value::as_f64).unwrap_or(0.) as f32;
            self.audio.borrow().set_listener([f(1), f(2), f(3)], [f(4), f(5), f(6)]);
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
        self.input.wheel = 0.;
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
        self.audio.borrow().set_paused(pause);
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
            s.machine =
                Some(Machine::new_interactive(program, &s.art, &self.lib, self.player_only, &s.title)?);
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
    fn audio_save_anim_machine_and_animated_glb_bridge() -> Result<()> {
        let spec = Program {
            parameters: vec![],
            portrait: false,
            goal: "Engine systems".into(),
            controls: "Space".into(),
            systems: vec!["Audio Save Anim".into()],
            code: r##"
            let sm = null;
            let fired = "";
            let stepCount = 0;
            function frame(dt, i, g) {
                if (!sm) {
                    sm = g.anim.machine({
                        initial: "idle",
                        states: {
                            idle: { clip: "Wave", duration: 1.0, loop: true },
                            attack: { clip: "Wave", duration: 0.4, loop: false, next: "idle", events: [{ at: 0.2, name: "strike" }] }
                        },
                        transitions: [
                            { from: "idle", to: "attack", trigger: "swing", blend: 0.1 }
                        ]
                    });
                }
                if (stepCount === 0) {
                    g.sfx("laser", { gain: 0.8 });
                    g.bgm("arcade", { gain: 0.4 });
                    g.save.set("hero", { hp: 95, bag: ["blade"] }, 2);
                    g.anim.tween("fade", 0, 100, 0.2, "linear");
                    sm.trigger("swing");
                }
                const evs = sm.update(0.25);
                if (evs.length) fired = evs.join(",");
                const loaded = g.save.get("hero");
                const meta = g.save.meta("hero");
                const trVal = g.anim.track([{ t: 0, v: 10 }, { t: 1, v: 30 }], 0.5);
                g.camera(0, 3, 6, 0, 0, 0, 50);
                g.model("rig", 0, 0, 0, 2, 0, 0, 0, sm.pose());
                g.text(loaded.hp + ":" + meta.version + ":" + sm.state + ":" + fired + ":" + Math.round(trVal), 20, 20, 16, "#ffffff");
                stepCount++;
            }"##
            .into(),
        };
        let mut art = BTreeMap::new();
        art.insert("rig".into(), "rig.glb".into());
        let mut machine = Machine::new(&spec, &art)?;
        assert!(machine.audio.borrow().state().lock().unwrap().active_voices() >= 2);
        let mut pcm = vec![0.0_f32; 512 * 2];
        machine.audio.borrow().state().lock().unwrap().render_f32(&mut pcm);
        assert!(pcm.iter().any(|v| v.abs() > 0.05));
        assert_eq!(machine.save.borrow().keys(), vec!["hero"]);
        assert_eq!(machine.commands.last().unwrap()[1], "95:2:attack::20");
        machine.step(0.1)?;
        assert_eq!(machine.commands.last().unwrap()[1], "95:2:attack:strike:20");

        let glb = crate::imported::tests::animated_pbr_textured_glb();
        let imp = std::sync::Arc::new(crate::imported::load(&glb)?);
        let mut media = BTreeMap::new();
        media.insert("rig".into(), crate::art::Media::Imported(imp));
        let scene = crate::space::build(&machine.commands, &media, 16. / 9., &[])?;
        assert_eq!(scene.objects.len(), 1);
        assert!(scene.objects[0].mesh.texture().is_some());
        assert!(scene.objects[0].mesh.finish().is_some());
        Ok(())
    }

    #[test]
    fn physics_2d_3d_and_nav_bridge_end_to_end() -> Result<()> {
        let spec = Program {
            parameters: vec![],
            portrait: false,
            goal: "Physics & Nav".into(),
            controls: "WASD".into(),
            systems: vec!["Physics2D Physics3D Nav".into()],
            code: r##"
            let init = false;
            function frame(dt, i, g) {
                if (!init) {
                    init = true;
                    g.phys2d.world({ gx: 0, gy: 500 });
                    g.phys2d.body({ id: "floor", kind: "static", shape: "box", x: 100, y: 200, w: 200, h: 20 });
                    g.phys2d.body({ id: "ball", kind: "dynamic", shape: "circle", x: 100, y: 100, r: 12 });
                    g.phys3d.world({ gy: -18 });
                    g.phys3d.body({ id: "gnd", kind: "static", shape: "plane", ny: 1, d: 0 });
                    g.phys3d.body({ id: "hero", kind: "kinematic", shape: "capsule", x: 0, y: 0.9, z: 0, r: 0.35, h: 1.8 });
                    g.nav.grid("m", 8, 8, 10, 0, 0);
                    g.nav.setBlocked("m", 3, 2, true);
                    g.nav.setBlocked("m", 3, 3, true);
                    g.nav.flowField("m", "ff", 75, 35);
                    g.nav.crowdCreate("c", { cell: 16, flowField: "ff", grid: "m" });
                    g.nav.crowdAdd("c", "u1", 15, 35, 3, 80);
                }
                g.phys2d.step(dt);
                const m3 = g.phys3d.moveAndSlide("hero", 0, -4, 2, dt);
                g.nav.crowdStep("c", dt);
                const b = g.phys2d.get("ball");
                const path = g.nav.findPath("m", 15, 35, 75, 35, true);
                const agents = g.nav.crowdAgents("c");
                g.rect(0, 0, 1280, 720, "#111111");
                g.text(Math.round(b.y) + ":" + (m3.onFloor ? 1 : 0) + ":" + path.length + ":" + Math.round(agents[0].x), 20, 20, 16, "#ffffff");
            }"##
            .into(),
        };
        let mut machine = Machine::new(&spec, &Default::default())?;
        for _ in 0..30 {
            machine.step(1. / 60.)?;
        }
        let label = machine.commands.last().unwrap()[1].as_str().unwrap();
        let parts: Vec<i32> = label.split(':').map(|s| s.parse().unwrap()).collect();
        assert!(parts[0] > 120 && parts[0] <= 185, "ball should fall toward floor: {label}");
        assert_eq!(parts[1], 1, "3D hero should be on floor: {label}");
        assert!(parts[2] >= 2, "A* path should exist: {label}");
        assert!(parts[3] > 20, "crowd agent should move along flow field: {label}");
        Ok(())
    }

    #[test]
    fn pbr_materials_shaders_postfx_stereo_xr_and_multiplayer_bridge() -> Result<()> {
        let spec = Program {
            parameters: vec![],
            portrait: false,
            goal: "Materials Shaders XR Net".into(),
            controls: "Space".into(),
            systems: vec!["PBR Shaders PostFX XR Net".into()],
            code: r##"
            let ready = false;
            let shOk = false, badSh = true, hostOk = false;
            function frame(dt, i, g) {
                if (!ready) {
                    ready = true;
                    shOk = g.shader.define("plasma", "hsv(0.5 + 0.25*sin(u*8 + t), 0.85, 0.9)");
                    badSh = g.shader.define("evil", "eval(1)");
                    const h = g.net.host({ localOnly: true });
                    hostOk = !!h.ok;
                    if (hostOk) g.net.sync({ turn: 1 });
                }
                g.camera(0, 3, 6, 0, 0, 0, 50);
                g.xr.stereo(0.064);
                g.light(0.5, 1, 0.5, 0.4, "#102030", 50);
                g.material({ metallic: 0.9, roughness: 0.2, clearcoat: 0.8, optics: "patent" });
                g.sphere(0, 1, 0, 0.8, "#d4e8ff");
                g.material(null);
                g.box(0, -0.5, 0, 6, 0.2, 6, "#223344");
                g.shader.draw("plasma", 10, 10, 120, 120, { t: 1.0, res: 32 });
                g.postfx("vignette", { strength: 0.4 });
                g.postfx("bloom", { intensity: 0.35 });
                g.text((shOk ? "1" : "0") + (badSh ? "1" : "0") + (hostOk ? "1" : "0") + ":" + (i.pose ? "pose" : "none"), 20, 20, 16, "#ffffff");
            }"##
            .into(),
        };
        let m = Machine::new(&spec, &Default::default())?;
        assert_eq!(m.commands.last().unwrap()[1], "101:pose");
        let left = crate::space::build_eye(&m.commands, &BTreeMap::new(), 8. / 9., &[], -0.032)?;
        let right = crate::space::build_eye(&m.commands, &BTreeMap::new(), 8. / 9., &[], 0.032)?;
        assert!((right.camera.eye.x - left.camera.eye.x - 0.064).abs() < 1e-4);
        assert_eq!(left.objects.len(), 2);
        let sphere_finish = left.objects[0].mesh.finish().expect("PBR override applied");
        assert!((sphere_finish.metallic - 0.9).abs() < 1e-4);
        assert!((left.objects[0].mesh.reflectance().clearcoat - 0.8).abs() < 1e-4);
        assert_eq!(left.objects[0].mesh.optics(), jian_ui::scene3d::SurfaceOptics::Patent);
        assert!(left.objects[1].mesh.finish().is_none(), "material(null) reset override");
        Ok(())
    }

    #[test]
    fn gamepad_actions_ui_layout_and_profiler_bridge() -> Result<()> {
        let p = Program {
            parameters: vec![],
            portrait: false,
            goal: "Test".into(),
            controls: "A".into(),
            systems: vec!["Gamepad".into()],
            code: r##"
                let bound = false, clicked = false, vol = 50;
                function frame(dt, i, g) {
                    g.prof.begin("logic");
                    if (!bound) {
                        g.input.bind("boost", ["shift", "pad:a"]);
                        bound = true;
                    }
                    const boosted = i.action("boost");
                    const hit = i.actionHit("boost");
                    const moveX = i.axis("left", "right");
                    g.ui.begin({ x: 20, y: 20, w: 300, h: 200, theme: "glass" });
                    g.ui.label("HUD");
                    g.ui.bar(vol, 100, { label: "HP" });
                    if (g.ui.button("go", "Start")) clicked = true;
                    vol = g.ui.slider("vol", "Volume", vol, 0, 100, 10);
                    g.ui.end();
                    g.prof.end("logic");
                    const st = g.prof.stats();
                    g.text(`g:${boosted}:${hit}:${moveX.toFixed(1)}:${clicked}:${vol}:${st.fps > 0}`, 20, 300, 16, "#fff");
                }
            "##
            .into(),
        };
        let mut m = Machine::new(&p, &BTreeMap::new())?;
        let mut btns = [false; 14];
        btns[0] = true; // A -> triggers "boost" AND "confirm" on focused UI button "go"
        m.gamepad.borrow_mut().inject_virtual(0, [0.85, 0., 0., 0., 0., 0.], btns);
        m.step(1. / 60.)?;
        assert!(
            m.commands.iter().any(|c| c[0] == "text"
                && c[1]
                    .as_str()
                    .is_some_and(|s| s.starts_with("g:true:true:") && s.contains(":true:50:true"))),
            "unexpected bridge output: {:?}",
            m.commands.iter().filter(|c| c[0] == "text").collect::<Vec<_>>()
        );
        Ok(())
    }

    #[test]
    fn rollback_netcode_misprediction_recovery_and_xr_bridge() -> Result<()> {
        let p = Program {
            parameters: vec![],
            portrait: false,
            goal: "Test".into(),
            controls: "A".into(),
            systems: vec!["Rollback".into()],
            code: r##"
                let init = false, x0 = 0, x1 = 0, ticks = 0;
                const cbs = {
                    save: () => ({ x0, x1 }),
                    load: (s) => { x0 = s.x0; x1 = s.x1; },
                    advance: (inps) => {
                        x0 += (inps[0] && inps[0].dx) || 0;
                        x1 += (inps[1] && inps[1].dx) || 0;
                    },
                };
                function frame(dt, i, g) {
                    if (!init) {
                        g.net.rollback.init({ maxRollback: 8, inputDelay: 0, localSlot: 0, players: 2 });
                        g.xr.enter(0.066);
                        init = true;
                    }
                    if (ticks === 3) {
                        g.net.rollback.feedRemote(1, 1, { dx: 5 });
                        g.net.rollback.feedRemote(1, 2, { dx: 5 });
                    }
                    const st = g.net.rollback.step({ dx: 2 }, cbs);
                    ticks++;
                    const xrInfo = g.xr.info();
                    g.text(`rb:${x0}:${x1}:${st.rollbacks}:${xrInfo.active}:${i.xr.hands.length}`, 20, 40, 16, "#fff");
                }
            "##
            .into(),
        };
        let mut m = Machine::new(&p, &BTreeMap::new())?;
        for _ in 0..4 {
            m.step(1. / 60.)?;
        }
        assert!(
            m.commands.iter().any(|c| c[0] == "text"
                && c[1].as_str().is_some_and(|s| s.starts_with("rb:10:20:") && s.ends_with(":true:2"))),
            "unexpected rollback/xr output: {:?}",
            m.commands.iter().filter(|c| c[0] == "text").collect::<Vec<_>>()
        );
        Ok(())
    }

    #[test]
    fn batched_rects_and_circles_fast_path() -> Result<()> {
        let p = Program {
            parameters: vec![],
            portrait: false,
            goal: "Batch".into(),
            controls: "A".into(),
            systems: vec!["Batch".into()],
            code: r##"
                const rb = new Float32Array([10, 20, 30, 40, 4, 60, 70, 80, 90, 0]);
                const cb = new Float32Array([100, 120, 15, 200, 220, 25]);
                function frame(dt, i, g) {
                    g.rects(rb, "#ff5533");
                    g.circles(cb, "#33aaff");
                }
            "##
            .into(),
        };
        let m = Machine::new(&p, &BTreeMap::new())?;
        assert_eq!(m.commands.len(), 2);
        assert_eq!(m.commands[0], serde_json::json!(["rects", 0, 10, "#ff5533"]));
        assert_eq!(m.commands[1], serde_json::json!(["rects", 10, 20, "#33aaff"]));
        assert_eq!(m.packed.len(), 20);
        assert_eq!(&m.packed[0..5], &[10., 20., 30., 40., 4.]);
        assert_eq!(&m.packed[10..15], &[85., 105., 30., 30., 15.]);
        assert_eq!(&m.packed[15..20], &[175., 195., 50., 50., 25.]);
        Ok(())
    }

    #[test]
    #[ignore = "explicit release QuickJS 1,024-rect draw-prep benchmark"]
    fn bench_script_draw_1024() -> Result<()> {
        let frames = 1200usize;
        let p_loop = Program {
            parameters: vec![],
            portrait: false,
            goal: "BenchLoop".into(),
            controls: "A".into(),
            systems: vec!["Bench".into()],
            code: r##"
                let t = 0;
                function frame(dt, i, g) {
                    t += dt;
                    const dx = Math.sin(t) * 4;
                    for (let k = 0; k < 1024; k++) {
                        g.rect((k & 31) * 38 + dx, (k >> 5) * 20, 30, 14, "#4aa8ff", 3);
                    }
                }
            "##
            .into(),
        };
        let p_batch = Program {
            parameters: vec![],
            portrait: false,
            goal: "BenchBatch".into(),
            controls: "A".into(),
            systems: vec!["Bench".into()],
            code: r##"
                let t = 0;
                const buf = new Float32Array(1024 * 5);
                for (let k = 0; k < 1024; k++) {
                    const o = k * 5;
                    buf[o] = (k & 31) * 38;
                    buf[o + 1] = (k >> 5) * 20;
                    buf[o + 2] = 30;
                    buf[o + 3] = 14;
                    buf[o + 4] = 3;
                }
                function frame(dt, i, g) {
                    t += dt;
                    const dx = Math.sin(t) * 4;
                    for (let k = 0; k < 1024; k++) {
                        buf[k * 5] = (k & 31) * 38 + dx;
                    }
                    g.rects(buf, "#4aa8ff");
                }
            "##
            .into(),
        };
        let mut ml = Machine::new(&p_loop, &BTreeMap::new())?;
        let mut mb = Machine::new(&p_batch, &BTreeMap::new())?;
        for _ in 0..30 {
            ml.step(1. / 60.)?;
            mb.step(1. / 60.)?;
        }
        let t0 = Instant::now();
        for _ in 0..frames {
            ml.step(1. / 60.)?;
        }
        let loop_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let t1 = Instant::now();
        for _ in 0..frames {
            mb.step(1. / 60.)?;
        }
        let batch_ms = t1.elapsed().as_secs_f64() * 1000.0;
        println!(
            "BENCH_DRAW_JSON {}",
            serde_json::json!({
                "frames": frames,
                "rects_per_frame": 1024,
                "loop_total_ms": loop_ms,
                "loop_ms_per_frame": loop_ms / frames as f64,
                "batch_total_ms": batch_ms,
                "batch_ms_per_frame": batch_ms / frames as f64,
                "packed_len": mb.packed.len()
            })
        );
        Ok(())
    }

    #[test]
    fn angular_3d_physics_and_particles_bridge_end_to_end() -> Result<()> {
        let p = Program {
            parameters: vec![],
            portrait: false,
            goal: "Particles & 3D Angular".into(),
            controls: "A".into(),
            systems: vec!["Particles".into()],
            code: r##"
                let init = false;
                function frame(dt, i, g) {
                    if (!init) {
                        init = true;
                        g.phys3d.world({ gy: -18, sleep: true });
                        g.phys3d.body({ id: "gnd", kind: "static", shape: "plane", ny: 1, d: 0 });
                        g.phys3d.body({ id: "box", kind: "dynamic", shape: "box", x: 0, y: 2, z: 0, w: 1, h: 1, d: 1, pitch: 0.4 });
                        g.phys3d.applyTorque("box", 0, 12, 0);
                        g.particles.create("fx", { mode: "2d", x: 640, y: 360, speed: 120, life: 1.0, burst: 40, color: "#ffcc44" });
                    }
                    g.phys3d.step(dt);
                    g.particles.step(dt);
                    const drawn = g.particles.draw("fx");
                    const b = g.phys3d.get("box");
                    const st = g.particles.stats("fx");
                    const sl = g.phys3d.sleepStats();
                    g.text(`p:${drawn}:${st.alive}:${Math.abs(b.ay) > 0.01 || Math.abs(b.yaw) > 0.001}:${sl.total}`, 20, 40, 16, "#fff");
                }
            "##
            .into(),
        };
        let mut m = Machine::new(&p, &BTreeMap::new())?;
        for _ in 0..5 {
            m.step(1. / 60.)?;
        }
        assert!(
            m.commands.iter().any(|c| c[0] == "rects"),
            "2D particles should pack into GPU rects batches"
        );
        assert!(
            m.commands
                .iter()
                .any(|c| c[0] == "text" && c[1].as_str().is_some_and(|s| s.starts_with("p:40:40:true:1"))),
            "unexpected particle/angular output: {:?}",
            m.commands.iter().filter(|c| c[0] == "text").collect::<Vec<_>>()
        );
        Ok(())
    }

    #[test]
    fn audio_dsp_and_bulk_2d_3d_batching_bridge() -> Result<()> {
        let p = Program {
            parameters: vec![],
            portrait: false,
            goal: "DSP + bulk draw".into(),
            controls: "Auto".into(),
            systems: vec!["Audio DSP".into(), "Bulk Draw".into()],
            code: r##"
                const sp = new Float32Array([10, 20, 32, 32, 0.2, 60, 40, 24, 24, 0]);
                const bx = new Float32Array([0, 0.5, 0, 1, 1, 1, 2, 0.5, 0, 1, 1, 1]);
                const sh = new Float32Array([0, 2, 0, 0.5, 3, 2, 0, 0.6]);
                function frame(dt, i, g) {
                    g.audio.effect("sfx", { lowpass: 1200, reverb: 0.4, delay: 0.2 });
                    g.sfx("laser");
                    g.camera(0, 6, 12, 0, 0, 0, 55);
                    g.boxes(bx, "#38bdf8");
                    g.spheres(sh, "#f59e0b");
                    g.sprites("hero", sp);
                    for (let k = 0; k < 8; k++) g.rect(k * 10, 10, 8, 8, "#22c55e", 0);
                }
            "##
            .into(),
        };
        let m = Machine::new(&p, &Default::default())?;
        assert_eq!(m.commands.iter().filter(|c| c[0] == "box").count(), 2);
        assert_eq!(m.commands.iter().filter(|c| c[0] == "sphere").count(), 2);
        assert_eq!(m.commands.iter().filter(|c| c[0] == "sprite").count(), 2);
        assert!(m.commands.iter().any(|c| c[0] == "rects" && c[1] == 0 && c[2] == 40));
        Ok(())
    }

    #[test]
    fn tilemap_bake_physics_and_3d_lighting_sky_bridge() -> Result<()> {
        let p = Program {
            parameters: vec![],
            portrait: false,
            goal: "Tilemap + 3D sky & lights".into(),
            controls: "Auto".into(),
            systems: vec!["TileMap".into(), "3D Lights".into()],
            code: r##"
                let baked = [];
                function frame(dt, i, g) {
                    if (!baked.length) {
                        g.phys2d.world({ gy: 0 });
                        g.tilemap.create("lvl", 6, 3, 32, 32, { 1: "#334155", 2: "#22c55e" });
                        g.tilemap.load("lvl", '######\n#....#\n#GGG.#');
                        baked = g.tilemap.bakePhysics("lvl", [1, 2]);
                    }
                    g.camera(0, 4, 10, 0, 1, 0, 60);
                    g.sky({ top: "#102050", horizon: "#77aacc", iblIntensity: 0.85, tonemap: "aces", exposure: 1.1 });
                    g.pointLight(2, 2, 1, "#ff9944", 3.0, 14);
                    g.spotLight(-2, 4, 2, 1, -1, 0, "#44ddff", 4.0, 18, 30, 16);
                    g.material({ effect: "water", time: 1.2 });
                    g.box(0, 0, 0, 8, 0.2, 8, "#2277aa");
                    const drawn = g.tilemap.draw("lvl");
                    g.text(`tm:${drawn}:baked:${baked.length}`, 10, 20, 14, "#ffffff");
                }
            "##
            .into(),
        };
        let m = Machine::new(&p, &Default::default())?;
        assert!(m.commands.iter().any(|c| c[0] == "sky"));
        assert!(m.commands.iter().any(|c| c[0] == "pointLight"));
        assert!(m.commands.iter().any(|c| c[0] == "spotLight"));
        // Row 0 = 6 solid tiles (1 run), Row 1 = 2 separate runs, Row 2 = `#GGG` + `#` (2 runs) -> 13 tiles, 5 baked static bodies!
        assert!(
            m.commands.iter().any(|c| c[0] == "text" && c[1].as_str() == Some("tm:13:baked:5")),
            "unexpected tilemap summary: {:?}",
            m.commands.iter().filter(|c| c[0] == "text").collect::<Vec<_>>()
        );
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
