//! Dynamic zero-compile-dependency OpenXR 1.0 loader bridge and 6DoF XR pose state.
//! Probes the host OS OpenXR loader at runtime (`openxr_loader.dll` / `libopenxr_loader.so.1`
//! / `libopenxr_loader.dylib`) without requiring an OpenXR SDK at build time, gracefully
//! falling back to stereo side-by-side rendering when no OpenXR runtime is installed.
use serde_json::{Value, json};
use std::ffi::c_void;

#[derive(Clone, Debug)]
pub struct XrPose6Dof {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
}

impl Default for XrPose6Dof {
    fn default() -> Self {
        Self { x: 0., y: 1.65, z: 0., yaw: 0., pitch: 0., roll: 0. }
    }
}

#[derive(Clone, Debug, Default)]
pub struct XrHandState {
    pub id: String,
    pub pose: XrPose6Dof,
    pub trigger: f32,
    pub grip: f32,
    pub stick: [f32; 2],
}

pub struct XrRuntime {
    pub openxr_available: bool,
    pub runtime_name: String,
    pub active: bool,
    pub ipd: f32,
    pub head: XrPose6Dof,
    pub hands: Vec<XrHandState>,
    #[allow(dead_code)]
    loader_handle: Option<usize>,
}

impl Default for XrRuntime {
    fn default() -> Self {
        Self::probe()
    }
}

#[cfg(unix)]
unsafe extern "C" {
    fn dlopen(filename: *const i8, flag: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const i8) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> i32;
}

#[cfg(windows)]
unsafe extern "system" {
    fn LoadLibraryA(name: *const u8) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    fn FreeLibrary(module: *mut c_void) -> i32;
}

fn probe_openxr_loader() -> Option<(usize, &'static str)> {
    #[cfg(target_os = "macos")]
    let candidates: &[(&[u8], &str)] = &[
        (b"libopenxr_loader.dylib\0", "OpenXR (macOS)"),
        (b"/usr/local/lib/libopenxr_loader.dylib\0", "OpenXR (macOS)"),
        (b"/opt/homebrew/lib/libopenxr_loader.dylib\0", "OpenXR (macOS)"),
    ];
    #[cfg(target_os = "linux")]
    let candidates: &[(&[u8], &str)] =
        &[(b"libopenxr_loader.so.1\0", "OpenXR (Linux)"), (b"libopenxr_loader.so\0", "OpenXR (Linux)")];
    #[cfg(target_os = "windows")]
    let candidates: &[(&[u8], &str)] = &[(b"openxr_loader.dll\0", "OpenXR (Windows)")];
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    let candidates: &[(&[u8], &str)] = &[];

    for &(lib_name, label) in candidates {
        #[cfg(unix)]
        unsafe {
            const RTLD_LAZY: i32 = 1;
            let h = dlopen(lib_name.as_ptr() as *const i8, RTLD_LAZY);
            if !h.is_null() {
                let sym = dlsym(h, b"xrGetInstanceProcAddr\0".as_ptr() as *const i8);
                if !sym.is_null() {
                    return Some((h as usize, label));
                }
                dlclose(h);
            }
        }
        #[cfg(windows)]
        unsafe {
            let h = LoadLibraryA(lib_name.as_ptr());
            if !h.is_null() {
                let sym = GetProcAddress(h, b"xrGetInstanceProcAddr\0".as_ptr());
                if !sym.is_null() {
                    return Some((h as usize, label));
                }
                FreeLibrary(h);
            }
        }
    }
    None
}

impl XrRuntime {
    pub fn probe() -> Self {
        let found = probe_openxr_loader();
        Self {
            openxr_available: found.is_some(),
            runtime_name: found.map_or_else(|| "stereo-fallback".into(), |(_, n)| n.into()),
            active: false,
            ipd: 0.064,
            head: XrPose6Dof::default(),
            hands: vec![
                XrHandState {
                    id: "left".into(),
                    pose: XrPose6Dof { x: -0.25, y: 1.2, z: -0.35, yaw: 0., pitch: 0., roll: 0. },
                    ..Default::default()
                },
                XrHandState {
                    id: "right".into(),
                    pose: XrPose6Dof { x: 0.25, y: 1.2, z: -0.35, yaw: 0., pitch: 0., roll: 0. },
                    ..Default::default()
                },
            ],
            loader_handle: found.map(|(h, _)| h),
        }
    }

    pub fn dispatch(&mut self, op: &str, args: &Value) -> Value {
        match op {
            "info" => self.info_json(),
            "enter" => {
                if let Some(ipd) = args.get("ipd").and_then(Value::as_f64) {
                    self.ipd = (ipd as f32).clamp(0.01, 0.3);
                }
                self.active = true;
                self.info_json()
            }
            "exit" => {
                self.active = false;
                self.info_json()
            }
            "pose" => self.pose_json(),
            _ => Value::Null,
        }
    }

    pub fn info_json(&self) -> Value {
        json!({
            "openxrAvailable": self.openxr_available,
            "webxrAvailable": false,
            "runtime": self.runtime_name,
            "active": self.active,
            "mode": if !self.active { "off" } else if self.openxr_available { "openxr" } else { "stereo" },
            "ipd": self.ipd,
        })
    }

    pub fn pose_json(&self) -> Value {
        json!({
            "active": self.active,
            "mode": if !self.active { "off" } else if self.openxr_available { "openxr" } else { "stereo" },
            "head": {
                "x": self.head.x, "y": self.head.y, "z": self.head.z,
                "yaw": self.head.yaw, "pitch": self.head.pitch, "roll": self.head.roll
            },
            "hands": self.hands.iter().map(|h| json!({
                "id": h.id,
                "x": h.pose.x, "y": h.pose.y, "z": h.pose.z,
                "yaw": h.pose.yaw, "pitch": h.pose.pitch, "roll": h.pose.roll,
                "trigger": h.trigger, "grip": h.grip, "stick": h.stick
            })).collect::<Vec<_>>()
        })
    }
}

impl Drop for XrRuntime {
    fn drop(&mut self) {
        if let Some(h) = self.loader_handle.take() {
            #[cfg(unix)]
            unsafe {
                dlclose(h as *mut c_void);
            }
            #[cfg(windows)]
            unsafe {
                FreeLibrary(h as *mut c_void);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xr_runtime_probes_safely_and_transitions_session_state() {
        let mut xr = XrRuntime::probe();
        assert_eq!(xr.info_json()["active"], false);
        let entered = xr.dispatch("enter", &json!({"ipd": 0.068}));
        assert_eq!(entered["active"], true);
        assert!((entered["ipd"].as_f64().unwrap() - 0.068).abs() < 1e-4);
        assert_eq!(xr.pose_json()["hands"].as_array().unwrap().len(), 2);
        let exited = xr.dispatch("exit", &json!({}));
        assert_eq!(exited["active"], false);
    }
}
