//! Cross-platform zero-dependency gamepad polling, dual-motor rumble, and
//! rolling 120-frame live profiler (`g.input`, `i.pads`, `g.prof`, `F3`).
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    time::{Duration, Instant},
};

pub const MAX_PADS: usize = 4;

pub const PAD_BUTTONS: [&str; 14] =
    ["a", "b", "x", "y", "lb", "rb", "back", "start", "l3", "r3", "up", "down", "left", "right"];

#[derive(Clone, Debug, Default)]
pub struct PadState {
    pub id: String,
    pub connected: bool,
    /// `[lx, ly, rx, ry, lt, rt]` normalized (`-1..1` for sticks, `0..1` for triggers).
    pub axes: [f32; 6],
    pub buttons: [bool; 14],
    pub prev_buttons: [bool; 14],
    pub rumble_until: Option<Instant>,
}

impl PadState {
    pub fn to_json(&self) -> Value {
        let mut down = serde_json::Map::new();
        let mut hit = serde_json::Map::new();
        for (i, &name) in PAD_BUTTONS.iter().enumerate() {
            if self.buttons[i] {
                down.insert(name.into(), Value::Bool(true));
                if !self.prev_buttons[i] {
                    hit.insert(name.into(), Value::Bool(true));
                }
            }
        }
        json!({
            "id": self.id,
            "connected": self.connected,
            "axes": self.axes,
            "down": down,
            "hit": hit,
        })
    }
}

#[allow(dead_code)]
fn apply_deadzone(v: f32, dz: f32) -> f32 {
    if v.abs() <= dz { 0. } else { ((v.abs() - dz) / (1. - dz)).clamp(0., 1.).copysign(v) }
}

#[cfg(target_os = "windows")]
mod backend {
    use super::{MAX_PADS, PadState, apply_deadzone};
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct XInputGamepad {
        buttons: u16,
        left_trigger: u8,
        right_trigger: u8,
        thumb_lx: i16,
        thumb_ly: i16,
        thumb_rx: i16,
        thumb_ry: i16,
    }
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct XInputState {
        packet_number: u32,
        gamepad: XInputGamepad,
    }
    #[repr(C)]
    struct XInputVibration {
        left_motor_speed: u16,
        right_motor_speed: u16,
    }

    type GetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;
    type SetStateFn = unsafe extern "system" fn(u32, *mut XInputVibration) -> u32;

    unsafe extern "system" {
        fn LoadLibraryA(name: *const u8) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    }

    pub struct NativePads {
        get_state: Option<GetStateFn>,
        set_state: Option<SetStateFn>,
    }

    impl NativePads {
        pub fn new() -> Self {
            unsafe {
                let mut lib = LoadLibraryA(b"xinput1_4.dll\0".as_ptr());
                if lib.is_null() {
                    lib = LoadLibraryA(b"xinput9_1_0.dll\0".as_ptr());
                }
                if lib.is_null() {
                    return Self { get_state: None, set_state: None };
                }
                let g = GetProcAddress(lib, b"XInputGetState\0".as_ptr());
                let s = GetProcAddress(lib, b"XInputSetState\0".as_ptr());
                Self {
                    get_state: if g.is_null() { None } else { Some(std::mem::transmute(g)) },
                    set_state: if s.is_null() { None } else { Some(std::mem::transmute(s)) },
                }
            }
        }

        pub fn poll(&mut self, pads: &mut [PadState; MAX_PADS]) {
            let Some(get_state) = self.get_state else { return };
            for (idx, pad) in pads.iter_mut().enumerate() {
                let mut st = XInputState::default();
                let rc = unsafe { get_state(idx as u32, &mut st) };
                if rc != 0 {
                    pad.connected = false;
                    pad.axes = [0.; 6];
                    pad.buttons = [false; 14];
                    continue;
                }
                pad.connected = true;
                if pad.id.is_empty() {
                    pad.id = format!("XInput Controller {}", idx + 1);
                }
                let gp = st.gamepad;
                pad.axes = [
                    apply_deadzone(gp.thumb_lx as f32 / 32767., 0.16),
                    apply_deadzone(-gp.thumb_ly as f32 / 32767., 0.16),
                    apply_deadzone(gp.thumb_rx as f32 / 32767., 0.16),
                    apply_deadzone(-gp.thumb_ry as f32 / 32767., 0.16),
                    gp.left_trigger as f32 / 255.,
                    gp.right_trigger as f32 / 255.,
                ];
                let b = gp.buttons;
                pad.buttons = [
                    (b & 0x1000) != 0, // a
                    (b & 0x2000) != 0, // b
                    (b & 0x4000) != 0, // x
                    (b & 0x8000) != 0, // y
                    (b & 0x0100) != 0, // lb
                    (b & 0x0200) != 0, // rb
                    (b & 0x0020) != 0, // back
                    (b & 0x0010) != 0, // start
                    (b & 0x0040) != 0, // l3
                    (b & 0x0080) != 0, // r3
                    (b & 0x0001) != 0, // up
                    (b & 0x0002) != 0, // down
                    (b & 0x0004) != 0, // left
                    (b & 0x0008) != 0, // right
                ];
            }
        }

        pub fn rumble(&self, idx: usize, low: f32, high: f32) -> bool {
            let Some(set_state) = self.set_state else { return false };
            if idx >= MAX_PADS {
                return false;
            }
            let mut vib = XInputVibration {
                left_motor_speed: (low.clamp(0., 1.) * 65535.) as u16,
                right_motor_speed: (high.clamp(0., 1.) * 65535.) as u16,
            };
            unsafe { set_state(idx as u32, &mut vib) == 0 }
        }
    }
}

#[cfg(target_os = "linux")]
mod backend {
    use super::{MAX_PADS, PadState, apply_deadzone};
    use std::{fs::File, io::Read, os::unix::fs::OpenOptionsExt};

    pub struct NativePads {
        files: [Option<File>; MAX_PADS],
        scan_tick: u32,
    }

    impl NativePads {
        pub fn new() -> Self {
            Self { files: [const { None }; MAX_PADS], scan_tick: 0 }
        }

        pub fn poll(&mut self, pads: &mut [PadState; MAX_PADS]) {
            self.scan_tick = self.scan_tick.wrapping_add(1);
            for (idx, pad) in pads.iter_mut().enumerate() {
                if self.files[idx].is_none() && (self.scan_tick == 1 || self.scan_tick % 90 == 0) {
                    let path = format!("/dev/input/js{idx}");
                    if let Ok(f) = std::fs::OpenOptions::new().read(true).custom_flags(0o4000).open(&path) {
                        self.files[idx] = Some(f);
                        pad.connected = true;
                        pad.id = format!("Linux Gamepad {}", idx + 1);
                    }
                }
                let Some(f) = self.files[idx].as_mut() else { continue };
                let mut buf = [0u8; 8];
                loop {
                    match f.read(&mut buf) {
                        Ok(8) => {
                            let val = i16::from_le_bytes([buf[4], buf[5]]);
                            let kind = buf[6] & 0x7F;
                            let num = buf[7] as usize;
                            if kind == 1 && num < 10 {
                                pad.buttons[num] = val != 0;
                            } else if kind == 2 {
                                let fval = val as f32 / 32767.;
                                match num {
                                    0 => pad.axes[0] = apply_deadzone(fval, 0.16),
                                    1 => pad.axes[1] = apply_deadzone(fval, 0.16),
                                    2 => pad.axes[4] = (fval * 0.5 + 0.5).clamp(0., 1.),
                                    3 => pad.axes[2] = apply_deadzone(fval, 0.16),
                                    4 => pad.axes[3] = apply_deadzone(fval, 0.16),
                                    5 => pad.axes[5] = (fval * 0.5 + 0.5).clamp(0., 1.),
                                    6 => {
                                        pad.buttons[12] = val < -16000;
                                        pad.buttons[13] = val > 16000;
                                    }
                                    7 => {
                                        pad.buttons[10] = val < -16000;
                                        pad.buttons[11] = val > 16000;
                                    }
                                    _ => {}
                                }
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                        _ => {
                            self.files[idx] = None;
                            pad.connected = false;
                            pad.axes = [0.; 6];
                            pad.buttons = [false; 14];
                            break;
                        }
                    }
                }
            }
        }

        pub fn rumble(&self, _idx: usize, _low: f32, _high: f32) -> bool {
            false
        }
    }
}

#[cfg(target_os = "macos")]
mod backend {
    use super::{MAX_PADS, PadState, apply_deadzone};
    use std::ffi::{CStr, c_char, c_void};

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct NovaPadSlotC {
        connected: u8,
        name: [c_char; 64],
        axes: [f32; 6],
        buttons: [u8; 14],
    }

    impl Default for NovaPadSlotC {
        fn default() -> Self {
            Self { connected: 0, name: [0; 64], axes: [0.; 6], buttons: [0; 14] }
        }
    }

    unsafe extern "C" {
        fn nova_gamepad_mac_init() -> *mut c_void;
        fn nova_gamepad_mac_poll(handle: *mut c_void, out_slots: *mut NovaPadSlotC, max_slots: u32);
        fn nova_gamepad_mac_destroy(handle: *mut c_void);
    }

    pub struct NativePads {
        handle: *mut c_void,
    }

    impl NativePads {
        pub fn new() -> Self {
            let handle = unsafe { nova_gamepad_mac_init() };
            Self { handle }
        }

        pub fn poll(&mut self, pads: &mut [PadState; MAX_PADS]) {
            if self.handle.is_null() {
                return;
            }
            let mut raw = [NovaPadSlotC::default(); MAX_PADS];
            unsafe { nova_gamepad_mac_poll(self.handle, raw.as_mut_ptr(), MAX_PADS as u32) };
            for (idx, pad) in pads.iter_mut().enumerate() {
                let s = &raw[idx];
                pad.connected = s.connected != 0;
                if !pad.connected {
                    pad.axes = [0.; 6];
                    pad.buttons = [false; 14];
                    continue;
                }
                let name = unsafe { CStr::from_ptr(s.name.as_ptr()) }.to_string_lossy().into_owned();
                if !name.is_empty() {
                    pad.id = name;
                } else if pad.id.is_empty() {
                    pad.id = format!("macOS Gamepad {}", idx + 1);
                }
                pad.axes = [
                    apply_deadzone(s.axes[0], 0.14),
                    apply_deadzone(s.axes[1], 0.14),
                    apply_deadzone(s.axes[2], 0.14),
                    apply_deadzone(s.axes[3], 0.14),
                    s.axes[4].clamp(0., 1.),
                    s.axes[5].clamp(0., 1.),
                ];
                for b in 0..14 {
                    pad.buttons[b] = s.buttons[b] != 0;
                }
            }
        }

        pub fn rumble(&self, _idx: usize, _low: f32, _high: f32) -> bool {
            false
        }
    }

    impl Drop for NativePads {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe { nova_gamepad_mac_destroy(self.handle) };
                self.handle = std::ptr::null_mut();
            }
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
mod backend {
    use super::{MAX_PADS, PadState};

    pub struct NativePads;
    impl NativePads {
        pub fn new() -> Self {
            Self
        }
        pub fn poll(&mut self, _pads: &mut [PadState; MAX_PADS]) {}
        pub fn rumble(&self, _idx: usize, _low: f32, _high: f32) -> bool {
            false
        }
    }
}

pub struct GamepadHub {
    pub pads: [PadState; MAX_PADS],
    native: backend::NativePads,
    virtual_override: bool,
}

impl Default for GamepadHub {
    fn default() -> Self {
        Self::new()
    }
}

impl GamepadHub {
    pub fn new() -> Self {
        Self {
            pads: std::array::from_fn(|_| PadState::default()),
            native: backend::NativePads::new(),
            virtual_override: false,
        }
    }

    pub fn poll(&mut self) {
        let now = Instant::now();
        for (i, pad) in self.pads.iter_mut().enumerate() {
            if let Some(until) = pad.rumble_until
                && now >= until
            {
                pad.rumble_until = None;
                self.native.rumble(i, 0., 0.);
            }
        }
        if !self.virtual_override {
            for pad in &mut self.pads {
                pad.prev_buttons = pad.buttons;
            }
            self.native.poll(&mut self.pads);
        }
    }

    pub fn rumble(&mut self, idx: usize, low: f32, high: f32, duration_ms: u32) -> bool {
        if idx >= MAX_PADS {
            return false;
        }
        let dur = duration_ms.clamp(10, 5000);
        self.pads[idx].rumble_until = Some(Instant::now() + Duration::from_millis(dur as u64));
        self.native.rumble(idx, low, high)
    }

    #[cfg(test)]
    pub fn inject_virtual(&mut self, idx: usize, axes: [f32; 6], buttons: [bool; 14]) {
        self.virtual_override = true;
        if let Some(p) = self.pads.get_mut(idx) {
            p.connected = true;
            p.id = format!("Virtual Pad {}", idx + 1);
            p.prev_buttons = p.buttons;
            p.axes = [
                apply_deadzone(axes[0], 0.12),
                apply_deadzone(axes[1], 0.12),
                apply_deadzone(axes[2], 0.12),
                apply_deadzone(axes[3], 0.12),
                axes[4].clamp(0., 1.),
                axes[5].clamp(0., 1.),
            ];
            p.buttons = buttons;
        }
    }

    pub fn any_connected(&self) -> bool {
        self.pads.iter().any(|p| p.connected)
    }

    pub fn snapshot_json(&self) -> Value {
        Value::Array(self.pads.iter().filter(|p| p.connected).map(PadState::to_json).collect())
    }
}

/// Rolling 120-frame live profiler (`g.prof` + `F3` HUD overlay).
pub struct FrameProfiler {
    pub overlay: bool,
    frame_ms: VecDeque<f32>,
    last_script_ms: f32,
    last_draw_calls: usize,
    active_scopes: BTreeMap<String, Instant>,
    scope_ms: BTreeMap<String, f32>,
}

impl Default for FrameProfiler {
    fn default() -> Self {
        Self {
            overlay: false,
            frame_ms: VecDeque::with_capacity(120),
            last_script_ms: 0.,
            last_draw_calls: 0,
            active_scopes: BTreeMap::new(),
            scope_ms: BTreeMap::new(),
        }
    }
}

impl FrameProfiler {
    pub fn begin_frame(&mut self) {
        self.active_scopes.clear();
        self.scope_ms.clear();
    }

    pub fn begin_scope(&mut self, name: &str) {
        if self.active_scopes.len() < 32 {
            self.active_scopes.insert(name.chars().take(24).collect(), Instant::now());
        }
    }

    pub fn end_scope(&mut self, name: &str) {
        if let Some(start) = self.active_scopes.remove(name) {
            let ms = start.elapsed().as_secs_f32() * 1000.;
            *self.scope_ms.entry(name.to_owned()).or_insert(0.) += ms;
        }
    }

    pub fn record_frame(&mut self, dt_s: f32, script_ms: f32, draw_calls: usize) {
        let ms = (dt_s * 1000.).clamp(0.1, 250.);
        if self.frame_ms.len() >= 120 {
            self.frame_ms.pop_front();
        }
        self.frame_ms.push_back(ms);
        self.last_script_ms = script_ms;
        self.last_draw_calls = draw_calls;
    }

    pub fn summary(&self) -> (f32, f32, f32, f32, usize, f32) {
        if self.frame_ms.is_empty() {
            return (60., 16.67, 16.67, 60., self.last_draw_calls, self.last_script_ms);
        }
        let mut sorted: Vec<f32> = self.frame_ms.iter().copied().collect();
        let avg = sorted.iter().sum::<f32>() / sorted.len() as f32;
        sorted.sort_by(|a, b| a.total_cmp(b));
        let p95 = sorted[((sorted.len() as f32 * 0.95) as usize).min(sorted.len() - 1)];
        let tail_n = (sorted.len() / 100).max(1);
        let tail_avg = sorted[sorted.len() - tail_n..].iter().sum::<f32>() / tail_n as f32;
        let fps = 1000. / avg.max(0.05);
        let low1 = 1000. / tail_avg.max(0.05);
        (fps, avg, p95, low1, self.last_draw_calls, self.last_script_ms)
    }

    pub fn history(&self) -> &VecDeque<f32> {
        &self.frame_ms
    }

    pub fn scopes(&self) -> &BTreeMap<String, f32> {
        &self.scope_ms
    }

    pub fn stats_json(&self) -> Value {
        let (fps, ms, p95, low1, draws, script_ms) = self.summary();
        json!({
            "fps": fps,
            "ms": ms,
            "p95": p95,
            "low1": low1,
            "drawCalls": draws,
            "scriptMs": script_ms,
            "overlay": self.overlay,
            "scopes": self.scope_ms,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gamepad_deadzone_edge_hit_and_profiler_metrics_work() {
        let mut hub = GamepadHub::new();
        let mut btns = [false; 14];
        btns[0] = true; // A pressed
        hub.inject_virtual(0, [0.05, 0.8, 0., 0., 0.5, 0.9], btns);
        let snap1 = hub.snapshot_json();
        assert_eq!(snap1[0]["axes"][0].as_f64().unwrap(), 0.0); // deadzoned
        assert!(snap1[0]["axes"][1].as_f64().unwrap() > 0.7);
        assert_eq!(snap1[0]["down"]["a"], true);
        assert_eq!(snap1[0]["hit"]["a"], true);

        // Next frame still held -> down true, hit absent
        hub.inject_virtual(0, [0.0, 0.8, 0., 0., 0.5, 0.9], btns);
        let snap2 = hub.snapshot_json();
        assert_eq!(snap2[0]["down"]["a"], true);
        assert!(snap2[0]["hit"].get("a").is_none());

        let mut prof = FrameProfiler::default();
        prof.begin_frame();
        prof.begin_scope("ai");
        prof.end_scope("ai");
        for i in 0..40 {
            prof.record_frame(if i == 39 { 0.032 } else { 1. / 60. }, 0.4, 128);
        }
        let st = prof.stats_json();
        assert!(st["fps"].as_f64().unwrap() > 50.);
        assert!(st["p95"].as_f64().unwrap() >= 16.0);
        assert_eq!(st["drawCalls"], 128);
        assert!(st["scopes"].get("ai").is_some());
    }
}
