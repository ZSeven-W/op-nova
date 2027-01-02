//! Pure-Rust real-time stereo audio mixer, RIFF WAV decoder, procedural synth,
//! 3D spatial attenuation/panning, and zero-dependency OS audio backends.
use anyhow::{Result, ensure};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

pub const SAMPLE_RATE: u32 = 48_000;
pub const MAX_VOICES: usize = 32;
pub const MAX_WAV_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_AUDIO_CLIPS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bus {
    Master = 0,
    Sfx = 1,
    Bgm = 2,
    Ui = 3,
}

impl Bus {
    pub fn parse(name: &str) -> Self {
        match name.to_ascii_lowercase().as_str() {
            "master" => Self::Master,
            "bgm" | "music" => Self::Bgm,
            "ui" => Self::Ui,
            _ => Self::Sfx,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Square,
    Saw,
    Triangle,
    Noise,
}

impl Wave {
    fn parse(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "square" | "pulse" => Self::Square,
            "saw" | "sawtooth" => Self::Saw,
            "triangle" | "tri" => Self::Triangle,
            "noise" | "white" => Self::Noise,
            _ => Self::Sine,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DecodedClip {
    /// Interleaved stereo samples resampled to `SAMPLE_RATE`.
    pub stereo: Arc<[f32]>,
    pub frames: usize,
    #[allow(dead_code)]
    pub duration: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Listener3d {
    pub pos: [f32; 3],
    pub right: [f32; 3],
}

impl Default for Listener3d {
    fn default() -> Self {
        Self { pos: [0., 0., 0.], right: [1., 0., 0.] }
    }
}

#[derive(Clone, Copy, Debug)]
struct SynthParams {
    wave: Wave,
    freq_start: f32,
    freq_end: f32,
    dur: f32,
    gain: f32,
    attack: f32,
    decay: f32,
    noise_mix: f32,
}

#[derive(Clone, Debug)]
enum VoiceSource {
    Clip {
        samples: Arc<[f32]>,
        frames: usize,
        cursor: f64,
        pitch: f64,
    },
    Synth {
        spec: SynthParams,
        phase: f32,
        noise: u32,
        elapsed: f32,
    },
    Melody {
        wave: Wave,
        tempo: f32,
        notes: Vec<f32>,
        step_index: usize,
        step_elapsed: f32,
        phase: f32,
        gain: f32,
    },
}

#[derive(Clone, Debug)]
struct Voice {
    source: VoiceSource,
    bus: Bus,
    gain: f32,
    pan: f32,
    looping: bool,
    is_bgm: bool,
    fade_out_remaining: Option<f32>,
    fade_out_total: f32,
    fade_in_elapsed: f32,
    fade_in_total: f32,
    pos3d: Option<([f32; 3], f32, f32)>,
}

pub struct MixerState {
    voices: Vec<Voice>,
    clips: BTreeMap<String, DecodedClip>,
    bus_gain: [f32; 4],
    bus_muted: [bool; 4],
    paused: bool,
    listener: Listener3d,
    rng: u32,
}

impl Default for MixerState {
    fn default() -> Self {
        Self {
            voices: Vec::with_capacity(MAX_VOICES),
            clips: BTreeMap::new(),
            bus_gain: [1.0, 1.0, 0.72, 1.0],
            bus_muted: [false; 4],
            paused: false,
            listener: Listener3d::default(),
            rng: 0x9E37_79B9,
        }
    }
}

impl MixerState {
    fn next_seed(&mut self) -> u32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        self.rng | 1
    }

    pub fn load_clip(&mut self, name: String, clip: DecodedClip) {
        if self.clips.len() >= MAX_AUDIO_CLIPS && !self.clips.contains_key(&name) {
            return;
        }
        self.clips.insert(name, clip);
    }

    #[allow(dead_code)]
    pub fn clip_names(&self) -> Vec<String> {
        self.clips.keys().cloned().collect()
    }

    #[allow(dead_code)]
    pub fn active_voices(&self) -> usize {
        self.voices.len()
    }

    pub fn set_volume(&mut self, bus: Bus, gain: f32) {
        self.bus_gain[bus as usize] = if gain.is_finite() { gain.clamp(0., 2.) } else { 1. };
    }

    pub fn set_mute(&mut self, bus: Bus, muted: bool) {
        self.bus_muted[bus as usize] = muted;
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub fn set_listener(&mut self, pos: [f32; 3], target: [f32; 3]) {
        let fx = target[0] - pos[0];
        let fy = target[1] - pos[1];
        let fz = target[2] - pos[2];
        let fl = (fx * fx + fy * fy + fz * fz).sqrt();
        if fl < 1e-6 || !fl.is_finite() {
            return;
        }
        let f = [fx / fl, fy / fl, fz / fl];
        let up = if f[1].abs() > 0.999 { [0., 0., -1.] } else { [0., 1., 0.] };
        let rx = f[1] * up[2] - f[2] * up[1];
        let ry = f[2] * up[0] - f[0] * up[2];
        let rz = f[0] * up[1] - f[1] * up[0];
        let rl = (rx * rx + ry * ry + rz * rz).sqrt().max(1e-6);
        self.listener = Listener3d { pos, right: [rx / rl, ry / rl, rz / rl] };
    }

    pub fn stop_bgm(&mut self, fade_secs: f32) {
        let fade = if fade_secs.is_finite() { fade_secs.clamp(0., 8.) } else { 0. };
        if fade <= 0.005 {
            self.voices.retain(|v| !v.is_bgm);
        } else {
            for v in &mut self.voices {
                if v.is_bgm {
                    v.fade_out_remaining = Some(fade);
                    v.fade_out_total = fade;
                }
            }
        }
    }

    pub fn stop_all(&mut self) {
        self.voices.clear();
    }

    fn push_voice(&mut self, voice: Voice) {
        if self.voices.len() >= MAX_VOICES {
            if let Some(idx) = self.voices.iter().position(|v| !v.is_bgm) {
                self.voices.remove(idx);
            } else {
                self.voices.remove(0);
            }
        }
        self.voices.push(voice);
    }

    pub fn play_sfx(&mut self, spec: &Value, opts: &Value) {
        let gain = num_opt(opts, "gain").or_else(|| num_opt(spec, "gain")).unwrap_or(0.65).clamp(0., 2.);
        let pan = num_opt(opts, "pan").or_else(|| num_opt(spec, "pan")).unwrap_or(0.).clamp(-1., 1.);
        let pitch =
            num_opt(opts, "pitch").or_else(|| num_opt(spec, "pitch")).unwrap_or(1.).clamp(0.25, 4.) as f64;
        let bus = str_opt(opts, "bus").or_else(|| str_opt(spec, "bus")).map(Bus::parse).unwrap_or(Bus::Sfx);
        let pos3d = parse_pos3d(opts).or_else(|| parse_pos3d(spec));

        if let Some(name) = spec.as_str() {
            if let Some(clip) = self.find_clip(name) {
                self.push_voice(Voice {
                    source: VoiceSource::Clip {
                        samples: clip.stereo.clone(),
                        frames: clip.frames,
                        cursor: 0.,
                        pitch,
                    },
                    bus,
                    gain,
                    pan,
                    looping: bool_opt(opts, "loop").unwrap_or(false),
                    is_bgm: false,
                    fade_out_remaining: None,
                    fade_out_total: 0.,
                    fade_in_elapsed: 0.,
                    fade_in_total: 0.,
                    pos3d,
                });
                return;
            }
            let mut synth = preset_synth(name);
            synth.freq_start *= pitch as f32;
            synth.freq_end *= pitch as f32;
            let seed = self.next_seed();
            self.push_voice(Voice {
                source: VoiceSource::Synth { spec: synth, phase: 0., noise: seed, elapsed: 0. },
                bus,
                gain: gain * synth.gain,
                pan,
                looping: false,
                is_bgm: false,
                fade_out_remaining: None,
                fade_out_total: 0.,
                fade_in_elapsed: 0.,
                fade_in_total: 0.,
                pos3d,
            });
            return;
        }

        if spec.is_object() {
            let freq = num_opt(spec, "freq").unwrap_or(440.).clamp(20., 12000.);
            let freq_end = num_opt(spec, "freqEnd").unwrap_or(freq).clamp(20., 12000.);
            let dur = num_opt(spec, "dur").unwrap_or(0.18).clamp(0.01, 4.0);
            let attack = num_opt(spec, "attack").unwrap_or(0.006).clamp(0.001, dur);
            let decay = num_opt(spec, "decay").unwrap_or((dur - attack).max(0.01)).clamp(0.005, 4.0);
            let wave = str_opt(spec, "wave").map(Wave::parse).unwrap_or(Wave::Sine);
            let noise_mix = num_opt(spec, "noise").unwrap_or(0.).clamp(0., 1.);
            let synth = SynthParams {
                wave,
                freq_start: freq * pitch as f32,
                freq_end: freq_end * pitch as f32,
                dur,
                gain: 1.,
                attack,
                decay,
                noise_mix,
            };
            let seed = self.next_seed();
            self.push_voice(Voice {
                source: VoiceSource::Synth { spec: synth, phase: 0., noise: seed, elapsed: 0. },
                bus,
                gain,
                pan,
                looping: false,
                is_bgm: false,
                fade_out_remaining: None,
                fade_out_total: 0.,
                fade_in_elapsed: 0.,
                fade_in_total: 0.,
                pos3d,
            });
        }
    }

    pub fn play_bgm(&mut self, spec: &Value, opts: &Value) {
        let fade = num_opt(opts, "fade").or_else(|| num_opt(spec, "fade")).unwrap_or(0.25).clamp(0., 6.);
        let gain = num_opt(opts, "gain").or_else(|| num_opt(spec, "gain")).unwrap_or(0.45).clamp(0., 2.);
        let looping = bool_opt(opts, "loop").or_else(|| bool_opt(spec, "loop")).unwrap_or(true);
        let pitch =
            num_opt(opts, "pitch").or_else(|| num_opt(spec, "pitch")).unwrap_or(1.).clamp(0.25, 4.) as f64;
        self.stop_bgm(fade * 0.5);

        if let Some(name) = spec.as_str() {
            if let Some(clip) = self.find_clip(name) {
                self.push_voice(Voice {
                    source: VoiceSource::Clip {
                        samples: clip.stereo.clone(),
                        frames: clip.frames,
                        cursor: 0.,
                        pitch,
                    },
                    bus: Bus::Bgm,
                    gain,
                    pan: 0.,
                    looping,
                    is_bgm: true,
                    fade_out_remaining: None,
                    fade_out_total: 0.,
                    fade_in_elapsed: 0.,
                    fade_in_total: fade,
                    pos3d: None,
                });
                return;
            }
            let (tempo, wave, notes) = preset_bgm(name);
            self.push_voice(Voice {
                source: VoiceSource::Melody {
                    wave,
                    tempo,
                    notes,
                    step_index: 0,
                    step_elapsed: 0.,
                    phase: 0.,
                    gain: 0.32,
                },
                bus: Bus::Bgm,
                gain,
                pan: 0.,
                looping,
                is_bgm: true,
                fade_out_remaining: None,
                fade_out_total: 0.,
                fade_in_elapsed: 0.,
                fade_in_total: fade,
                pos3d: None,
            });
            return;
        }

        if spec.is_object() {
            let tempo = num_opt(spec, "tempo").unwrap_or(116.).clamp(40., 260.);
            let wave = str_opt(spec, "wave").map(Wave::parse).unwrap_or(Wave::Triangle);
            let notes = spec
                .get("notes")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .take(64)
                        .map(|v| {
                            if let Some(hz) = v.as_f64() {
                                hz.clamp(0., 8000.) as f32
                            } else if let Some(note) = v.as_str() {
                                note_to_hz(note)
                            } else {
                                0.
                            }
                        })
                        .collect::<Vec<_>>()
                })
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| vec![261.63, 329.63, 392.0, 523.25]);
            self.push_voice(Voice {
                source: VoiceSource::Melody {
                    wave,
                    tempo,
                    notes,
                    step_index: 0,
                    step_elapsed: 0.,
                    phase: 0.,
                    gain: 0.32,
                },
                bus: Bus::Bgm,
                gain,
                pan: 0.,
                looping,
                is_bgm: true,
                fade_out_remaining: None,
                fade_out_total: 0.,
                fade_in_elapsed: 0.,
                fade_in_total: fade,
                pos3d: None,
            });
        }
    }

    fn find_clip(&self, query: &str) -> Option<&DecodedClip> {
        if let Some(c) = self.clips.get(query) {
            return Some(c);
        }
        let lower = query.to_ascii_lowercase();
        let stem = lower.strip_suffix(".wav").unwrap_or(&lower);
        self.clips.iter().find_map(|(k, v)| {
            let kl = k.to_ascii_lowercase();
            let ks = kl.strip_suffix(".wav").unwrap_or(&kl);
            (kl == lower || ks == stem).then_some(v)
        })
    }

    /// Mix `frames` stereo frames into `out` (length >= frames * 2, interleaved L/R).
    pub fn render_f32(&mut self, out: &mut [f32]) {
        out.fill(0.);
        let frames = out.len() / 2;
        if frames == 0 || self.paused || self.bus_muted[Bus::Master as usize] {
            return;
        }
        let master = self.bus_gain[Bus::Master as usize];
        if master <= 0.0001 {
            return;
        }
        let dt = 1.0 / SAMPLE_RATE as f32;
        let listener = self.listener;

        let mut i = 0;
        while i < self.voices.len() {
            let bus_idx = self.voices[i].bus as usize;
            let bus_vol = if self.bus_muted[bus_idx] { 0. } else { self.bus_gain[bus_idx] };
            let (spatial_gain, pan) = if let Some((pos, ref_dist, max_dist)) = self.voices[i].pos3d {
                spatial_pan_gain(listener, pos, ref_dist, max_dist)
            } else {
                (1.0, self.voices[i].pan)
            };
            let angle = (pan.clamp(-1., 1.) + 1.) * 0.25 * std::f32::consts::PI;
            let (pan_l, pan_r) = (angle.cos(), angle.sin());
            let base_gain = self.voices[i].gain * bus_vol * spatial_gain * master;
            let mut finished = false;
            let v = &mut self.voices[i];

            for f in 0..frames {
                let mut env_scale = 1.0_f32;
                if v.fade_in_total > 0.001 && v.fade_in_elapsed < v.fade_in_total {
                    v.fade_in_elapsed += dt;
                    env_scale *= (v.fade_in_elapsed / v.fade_in_total).clamp(0., 1.);
                }
                if let Some(rem) = v.fade_out_remaining.as_mut() {
                    *rem -= dt;
                    if *rem <= 0. {
                        finished = true;
                        break;
                    }
                    env_scale *= (*rem / v.fade_out_total.max(0.001)).clamp(0., 1.);
                }

                let (sl, sr) = match &mut v.source {
                    VoiceSource::Clip { samples, frames: clip_frames, cursor, pitch } => {
                        if *clip_frames == 0 {
                            finished = true;
                            break;
                        }
                        let idx = *cursor as usize;
                        if idx >= *clip_frames {
                            if v.looping {
                                *cursor = cursor.rem_euclid(*clip_frames as f64);
                            } else {
                                finished = true;
                                break;
                            }
                        }
                        let i0 = (*cursor as usize).min(*clip_frames - 1);
                        let i1 = if i0 + 1 < *clip_frames {
                            i0 + 1
                        } else if v.looping {
                            0
                        } else {
                            i0
                        };
                        let frac = (*cursor - i0 as f64) as f32;
                        let l = samples[i0 * 2] * (1. - frac) + samples[i1 * 2] * frac;
                        let r = samples[i0 * 2 + 1] * (1. - frac) + samples[i1 * 2 + 1] * frac;
                        *cursor += *pitch;
                        if *cursor >= *clip_frames as f64 {
                            if v.looping {
                                *cursor = cursor.rem_euclid(*clip_frames as f64);
                            } else {
                                finished = true;
                            }
                        }
                        (l, r)
                    }
                    VoiceSource::Synth { spec, phase, noise, elapsed } => {
                        if *elapsed >= spec.dur {
                            finished = true;
                            break;
                        }
                        let t = (*elapsed / spec.dur).clamp(0., 1.);
                        let freq = spec.freq_start + (spec.freq_end - spec.freq_start) * t;
                        *phase = (*phase + freq * dt).fract();
                        let osc = sample_wave(spec.wave, *phase, noise);
                        let sig = if spec.noise_mix > 0. {
                            let n = sample_wave(Wave::Noise, *phase, noise);
                            osc * (1. - spec.noise_mix) + n * spec.noise_mix
                        } else {
                            osc
                        };
                        let amp = if *elapsed < spec.attack {
                            *elapsed / spec.attack.max(0.001)
                        } else {
                            let d = (*elapsed - spec.attack) / spec.decay.max(0.001);
                            (1. - d).max(0.).powf(1.4)
                        };
                        *elapsed += dt;
                        let m = sig * amp;
                        (m, m)
                    }
                    VoiceSource::Melody { wave, tempo, notes, step_index, step_elapsed, phase, gain } => {
                        if notes.is_empty() {
                            finished = true;
                            break;
                        }
                        let step_dur = 30.0 / (*tempo).max(40.);
                        *step_elapsed += dt;
                        while *step_elapsed >= step_dur {
                            *step_elapsed -= step_dur;
                            *step_index += 1;
                            if *step_index >= notes.len() {
                                if v.looping {
                                    *step_index = 0;
                                } else {
                                    finished = true;
                                    break;
                                }
                            }
                        }
                        if finished {
                            break;
                        }
                        let hz = notes[*step_index];
                        if hz <= 1. {
                            (0., 0.)
                        } else {
                            *phase = (*phase + hz * dt).fract();
                            let mut dummy = 1u32;
                            let osc = sample_wave(*wave, *phase, &mut dummy);
                            let u = (*step_elapsed / step_dur).clamp(0., 1.);
                            let env = if u < 0.08 { u / 0.08 } else { (1. - (u - 0.08) / 0.92).max(0.) };
                            let m = osc * env * *gain;
                            (m, m)
                        }
                    }
                };

                let g = base_gain * env_scale;
                out[f * 2] += sl * pan_l * g;
                out[f * 2 + 1] += sr * pan_r * g;
                if finished {
                    break;
                }
            }
            if finished {
                self.voices.swap_remove(i);
            } else {
                i += 1;
            }
        }

        // Soft limiter to prevent harsh digital clipping when many voices stack.
        for sample in out.iter_mut() {
            if sample.abs() > 0.85 {
                *sample = sample.tanh();
            }
        }
    }

    pub fn render_i16(&mut self, out: &mut [i16]) {
        let mut scratch = vec![0.0_f32; out.len()];
        self.render_f32(&mut scratch);
        for (dst, src) in out.iter_mut().zip(scratch) {
            *dst = (src.clamp(-1., 1.) * 32767.0) as i16;
        }
    }
}

fn spatial_pan_gain(listener: Listener3d, pos: [f32; 3], ref_dist: f32, max_dist: f32) -> (f32, f32) {
    let dx = pos[0] - listener.pos[0];
    let dy = pos[1] - listener.pos[1];
    let dz = pos[2] - listener.pos[2];
    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
    if !dist.is_finite() || dist >= max_dist {
        return (0., 0.);
    }
    let atten = if dist <= ref_dist {
        1.
    } else {
        let span = (max_dist - ref_dist).max(0.01);
        let t = ((dist - ref_dist) / span).clamp(0., 1.);
        (1. - t) * (1. - t)
    };
    let pan = if dist > 1e-4 {
        ((dx * listener.right[0] + dy * listener.right[1] + dz * listener.right[2]) / dist).clamp(-1., 1.)
    } else {
        0.
    };
    (atten, pan)
}

fn sample_wave(wave: Wave, phase: f32, noise: &mut u32) -> f32 {
    match wave {
        Wave::Sine => (phase * std::f32::consts::TAU).sin(),
        Wave::Square => {
            if phase < 0.5 {
                0.75
            } else {
                -0.75
            }
        }
        Wave::Saw => phase * 2. - 1.,
        Wave::Triangle => 1. - 4. * (phase - 0.5).abs(),
        Wave::Noise => {
            let mut x = *noise;
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            *noise = x;
            ((x as f32) / (u32::MAX as f32)) * 2. - 1.
        }
    }
}

fn preset_synth(name: &str) -> SynthParams {
    match name.to_ascii_lowercase().as_str() {
        "laser" | "shoot" | "pew" => SynthParams {
            wave: Wave::Saw,
            freq_start: 1120.,
            freq_end: 210.,
            dur: 0.14,
            gain: 0.55,
            attack: 0.003,
            decay: 0.135,
            noise_mix: 0.08,
        },
        "hit" | "impact" | "thud" => SynthParams {
            wave: Wave::Triangle,
            freq_start: 190.,
            freq_end: 58.,
            dur: 0.12,
            gain: 0.85,
            attack: 0.002,
            decay: 0.115,
            noise_mix: 0.45,
        },
        "explosion" | "boom" => SynthParams {
            wave: Wave::Saw,
            freq_start: 120.,
            freq_end: 32.,
            dur: 0.46,
            gain: 0.9,
            attack: 0.005,
            decay: 0.45,
            noise_mix: 0.78,
        },
        "jump" | "hop" => SynthParams {
            wave: Wave::Square,
            freq_start: 220.,
            freq_end: 620.,
            dur: 0.16,
            gain: 0.45,
            attack: 0.004,
            decay: 0.15,
            noise_mix: 0.,
        },
        "coin" | "gem" => SynthParams {
            wave: Wave::Sine,
            freq_start: 987.77,
            freq_end: 1318.51,
            dur: 0.19,
            gain: 0.55,
            attack: 0.003,
            decay: 0.185,
            noise_mix: 0.,
        },
        "pickup" | "item" => SynthParams {
            wave: Wave::Triangle,
            freq_start: 523.25,
            freq_end: 1046.5,
            dur: 0.22,
            gain: 0.6,
            attack: 0.004,
            decay: 0.21,
            noise_mix: 0.,
        },
        "shield" | "guard" => SynthParams {
            wave: Wave::Triangle,
            freq_start: 330.,
            freq_end: 560.,
            dur: 0.26,
            gain: 0.55,
            attack: 0.02,
            decay: 0.24,
            noise_mix: 0.05,
        },
        "powerup" | "upgrade" => SynthParams {
            wave: Wave::Saw,
            freq_start: 330.,
            freq_end: 1320.,
            dur: 0.34,
            gain: 0.5,
            attack: 0.01,
            decay: 0.33,
            noise_mix: 0.,
        },
        "step" | "footstep" => SynthParams {
            wave: Wave::Noise,
            freq_start: 140.,
            freq_end: 90.,
            dur: 0.06,
            gain: 0.35,
            attack: 0.002,
            decay: 0.058,
            noise_mix: 0.85,
        },
        "click" | "ui" | "tap" => SynthParams {
            wave: Wave::Sine,
            freq_start: 880.,
            freq_end: 660.,
            dur: 0.045,
            gain: 0.45,
            attack: 0.001,
            decay: 0.042,
            noise_mix: 0.,
        },
        "sonar" | "ping" => SynthParams {
            wave: Wave::Sine,
            freq_start: 1240.,
            freq_end: 1200.,
            dur: 0.42,
            gain: 0.5,
            attack: 0.006,
            decay: 0.41,
            noise_mix: 0.,
        },
        "alarm" | "alert" => SynthParams {
            wave: Wave::Square,
            freq_start: 840.,
            freq_end: 620.,
            dur: 0.28,
            gain: 0.48,
            attack: 0.005,
            decay: 0.27,
            noise_mix: 0.,
        },
        "hurt" | "damage" => SynthParams {
            wave: Wave::Saw,
            freq_start: 280.,
            freq_end: 110.,
            dur: 0.22,
            gain: 0.65,
            attack: 0.003,
            decay: 0.215,
            noise_mix: 0.3,
        },
        "win" | "victory" => SynthParams {
            wave: Wave::Triangle,
            freq_start: 523.25,
            freq_end: 1046.5,
            dur: 0.45,
            gain: 0.65,
            attack: 0.01,
            decay: 0.44,
            noise_mix: 0.,
        },
        "lose" | "fail" => SynthParams {
            wave: Wave::Saw,
            freq_start: 340.,
            freq_end: 130.,
            dur: 0.48,
            gain: 0.6,
            attack: 0.01,
            decay: 0.47,
            noise_mix: 0.1,
        },
        "whoosh" | "dash" => SynthParams {
            wave: Wave::Noise,
            freq_start: 420.,
            freq_end: 160.,
            dur: 0.2,
            gain: 0.48,
            attack: 0.03,
            decay: 0.17,
            noise_mix: 0.9,
        },
        _ => SynthParams {
            wave: Wave::Sine,
            freq_start: 520.,
            freq_end: 360.,
            dur: 0.12,
            gain: 0.5,
            attack: 0.004,
            decay: 0.11,
            noise_mix: 0.,
        },
    }
}

fn preset_bgm(name: &str) -> (f32, Wave, Vec<f32>) {
    match name.to_ascii_lowercase().as_str() {
        "action" | "battle" | "combat" => {
            (138., Wave::Saw, vec![146.83, 146.83, 220., 174.61, 164.81, 146.83, 130.81, 146.83])
        }
        "ambient" | "space" | "calm" => {
            (72., Wave::Sine, vec![220., 0., 261.63, 329.63, 0., 293.66, 261.63, 0.])
        }
        "arcade" | "retro" => {
            (148., Wave::Square, vec![261.63, 329.63, 392., 523.25, 392., 329.63, 293.66, 392.])
        }
        _ => (112., Wave::Triangle, vec![220., 261.63, 329.63, 293.66, 261.63, 196., 220., 0.]),
    }
}

fn note_to_hz(s: &str) -> f32 {
    let bytes = s.trim().as_bytes();
    if bytes.len() < 2 {
        return 0.;
    }
    let base = match bytes[0].to_ascii_uppercase() {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return 0.,
    };
    let (acc, rest) = match bytes[1] {
        b'#' => (1, &bytes[2..]),
        b'b' => (-1, &bytes[2..]),
        _ => (0, &bytes[1..]),
    };
    let octave = std::str::from_utf8(rest).ok().and_then(|v| v.parse::<i32>().ok()).unwrap_or(4);
    let midi = (octave + 1) * 12 + base + acc;
    440.0 * 2.0_f32.powf((midi - 69) as f32 / 12.0)
}

fn num_opt(v: &Value, key: &str) -> Option<f32> {
    v.get(key).and_then(Value::as_f64).map(|x| x as f32).filter(|x| x.is_finite())
}
fn bool_opt(v: &Value, key: &str) -> Option<bool> {
    v.get(key).and_then(Value::as_bool)
}
fn str_opt<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}
fn parse_pos3d(v: &Value) -> Option<([f32; 3], f32, f32)> {
    let pos = if let Some(arr) = v.get("pos").and_then(Value::as_array) {
        if arr.len() >= 3 {
            [arr[0].as_f64()? as f32, arr[1].as_f64()? as f32, arr[2].as_f64()? as f32]
        } else {
            return None;
        }
    } else if let (Some(x), Some(y), Some(z)) = (num_opt(v, "x"), num_opt(v, "y"), num_opt(v, "z")) {
        [x, y, z]
    } else {
        return None;
    };
    if !pos.iter().all(|x| x.is_finite()) {
        return None;
    }
    let ref_dist = num_opt(v, "refDist").unwrap_or(2.0).clamp(0.1, 200.);
    let max_dist = num_opt(v, "maxDist").unwrap_or(40.0).clamp(ref_dist + 0.1, 2000.);
    Some((pos, ref_dist, max_dist))
}

/// Pure-Rust RIFF/WAVE decoder supporting PCM 8/16/24-bit integer and 32-bit float,
/// mono or stereo, resampled cleanly to 48 kHz interleaved stereo.
pub fn decode_wav(bytes: &[u8]) -> Result<DecodedClip> {
    ensure!(bytes.len() >= 44 && bytes.len() <= MAX_WAV_BYTES, "Invalid WAV size");
    ensure!(&bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE", "Expected RIFF WAVE audio");

    let mut pos = 12usize;
    let mut format_tag = 0u16;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits_per_sample = 0u16;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        pos += 8;
        ensure!(pos + size <= bytes.len(), "Truncated WAV chunk");
        let chunk = &bytes[pos..pos + size];
        match id {
            b"fmt " => {
                ensure!(size >= 16, "Invalid WAV fmt chunk");
                format_tag = u16::from_le_bytes([chunk[0], chunk[1]]);
                channels = u16::from_le_bytes([chunk[2], chunk[3]]);
                sample_rate = u32::from_le_bytes(chunk[4..8].try_into().unwrap());
                bits_per_sample = u16::from_le_bytes([chunk[14], chunk[15]]);
            }
            b"data" => {
                data_slice = Some(chunk);
            }
            _ => {}
        }
        pos += size + (size & 1);
    }

    let raw = data_slice.ok_or_else(|| anyhow::anyhow!("WAV missing data chunk"))?;
    ensure!(matches!(format_tag, 1 | 3), "Unsupported WAV encoding (use PCM or IEEE float)");
    ensure!(matches!(channels, 1 | 2), "WAV must be mono or stereo");
    ensure!((8_000..=192_000).contains(&sample_rate), "Unsupported WAV sample rate");
    let bytes_per_sample = (bits_per_sample / 8) as usize;
    ensure!(
        (format_tag == 1 && matches!(bits_per_sample, 8 | 16 | 24))
            || (format_tag == 3 && bits_per_sample == 32),
        "Unsupported WAV bit depth"
    );

    let frame_bytes = bytes_per_sample * channels as usize;
    let src_frames = raw.len() / frame_bytes;
    ensure!(src_frames > 0 && src_frames <= 48_000 * 600, "WAV duration out of range");

    let read_sample = |offset: usize| -> f32 {
        match (format_tag, bits_per_sample) {
            (1, 8) => (raw[offset] as f32 - 128.0) / 128.0,
            (1, 16) => i16::from_le_bytes([raw[offset], raw[offset + 1]]) as f32 / 32768.0,
            (1, 24) => {
                let b0 = raw[offset] as i32;
                let b1 = raw[offset + 1] as i32;
                let b2 = (raw[offset + 2] as i8) as i32;
                ((b2 << 16) | (b1 << 8) | b0) as f32 / 8_388_608.0
            }
            (3, 32) => f32::from_le_bytes(raw[offset..offset + 4].try_into().unwrap()).clamp(-1., 1.),
            _ => 0.,
        }
    };

    let mut src_stereo = Vec::with_capacity(src_frames * 2);
    for f in 0..src_frames {
        let base = f * frame_bytes;
        let l = read_sample(base);
        let r = if channels == 2 { read_sample(base + bytes_per_sample) } else { l };
        src_stereo.push(l);
        src_stereo.push(r);
    }

    let (stereo, frames) = if sample_rate == SAMPLE_RATE {
        (src_stereo, src_frames)
    } else {
        let ratio = sample_rate as f64 / SAMPLE_RATE as f64;
        let out_frames = ((src_frames as f64) / ratio).round().max(1.) as usize;
        let mut out = Vec::with_capacity(out_frames * 2);
        for f in 0..out_frames {
            let p = f as f64 * ratio;
            let i0 = (p as usize).min(src_frames - 1);
            let i1 = (i0 + 1).min(src_frames - 1);
            let frac = (p - i0 as f64) as f32;
            out.push(src_stereo[i0 * 2] * (1. - frac) + src_stereo[i1 * 2] * frac);
            out.push(src_stereo[i0 * 2 + 1] * (1. - frac) + src_stereo[i1 * 2 + 1] * frac);
        }
        (out, out_frames)
    };

    Ok(DecodedClip { duration: frames as f32 / SAMPLE_RATE as f32, frames, stereo: Arc::from(stereo) })
}

pub fn is_audio_file(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".wav")
}

/// Thread-safe handle owned by a running `Machine`.
/// In headless mode (`probe`, tests, `capture`), no OS audio stream is opened.
pub struct AudioEngine {
    state: Arc<Mutex<MixerState>>,
    live_requested: bool,
    backend: Option<OsAudioStream>,
}

impl AudioEngine {
    pub fn headless() -> Self {
        Self { state: Arc::new(Mutex::new(MixerState::default())), live_requested: false, backend: None }
    }

    pub fn live() -> Self {
        let mut engine = Self::headless();
        engine.live_requested = true;
        engine
    }

    #[allow(dead_code)]
    pub fn state(&self) -> &Arc<Mutex<MixerState>> {
        &self.state
    }

    pub fn load_clip(&self, name: String, clip: DecodedClip) {
        if let Ok(mut s) = self.state.lock() {
            s.load_clip(name, clip);
        }
    }

    pub fn set_paused(&self, paused: bool) {
        if let Ok(mut s) = self.state.lock() {
            s.set_paused(paused);
        }
    }

    pub fn set_listener(&self, pos: [f32; 3], target: [f32; 3]) {
        if let Ok(mut s) = self.state.lock() {
            s.set_listener(pos, target);
        }
    }

    pub fn ensure_started(&mut self) {
        if self.live_requested && self.backend.is_none() {
            self.backend = OsAudioStream::start(self.state.clone());
        }
    }

    pub fn dispatch(&mut self, op: &str, a: &Value, b: &Value) {
        match op {
            "sfx" => {
                self.ensure_started();
                if let Ok(mut s) = self.state.lock() {
                    s.play_sfx(a, b);
                }
            }
            "bgm" => {
                self.ensure_started();
                if let Ok(mut s) = self.state.lock() {
                    s.play_bgm(a, b);
                }
            }
            "bgmStop" => {
                if let Ok(mut s) = self.state.lock() {
                    s.stop_bgm(a.as_f64().unwrap_or(0.25) as f32);
                }
            }
            "volume" => {
                if let Ok(mut s) = self.state.lock() {
                    s.set_volume(
                        Bus::parse(a.as_str().unwrap_or("master")),
                        b.as_f64().unwrap_or(1.) as f32,
                    );
                }
            }
            "mute" => {
                if let Ok(mut s) = self.state.lock() {
                    s.set_mute(Bus::parse(a.as_str().unwrap_or("master")), b.as_bool().unwrap_or(false));
                }
            }
            "stopAll" => {
                if let Ok(mut s) = self.state.lock() {
                    s.stop_all();
                }
            }
            _ => {}
        }
    }
}

// ---------- Platform-specific zero-crate OS audio output ----------

#[cfg(target_os = "macos")]
struct OsAudioStream {
    handle: *mut std::ffi::c_void,
    raw_state: *const Mutex<MixerState>,
}

#[cfg(target_os = "macos")]
unsafe impl Send for OsAudioStream {}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn nova_audio_mac_start(
        sample_rate: u32,
        callback: extern "C" fn(*mut std::ffi::c_void, *mut i16, u32),
        user_data: *mut std::ffi::c_void,
    ) -> *mut std::ffi::c_void;
    fn nova_audio_mac_stop(handle: *mut std::ffi::c_void);
}

#[cfg(target_os = "macos")]
extern "C" fn mac_audio_callback(user_data: *mut std::ffi::c_void, out: *mut i16, frames: u32) {
    if user_data.is_null() || out.is_null() || frames == 0 {
        return;
    }
    let state = unsafe { &*(user_data as *const Mutex<MixerState>) };
    let slice = unsafe { std::slice::from_raw_parts_mut(out, frames as usize * 2) };
    if let Ok(mut mixer) = state.try_lock() {
        mixer.render_i16(slice);
    } else {
        slice.fill(0);
    }
}

#[cfg(target_os = "macos")]
impl OsAudioStream {
    fn start(state: Arc<Mutex<MixerState>>) -> Option<Self> {
        let raw = Arc::into_raw(state);
        let handle = unsafe { nova_audio_mac_start(SAMPLE_RATE, mac_audio_callback, raw as *mut _) };
        if handle.is_null() {
            unsafe {
                drop(Arc::from_raw(raw));
            }
            return None;
        }
        Some(Self { handle, raw_state: raw })
    }
}

#[cfg(target_os = "macos")]
impl Drop for OsAudioStream {
    fn drop(&mut self) {
        unsafe {
            nova_audio_mac_stop(self.handle);
            drop(Arc::from_raw(self.raw_state));
        }
    }
}

#[cfg(windows)]
struct OsAudioStream {
    stop: Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

#[cfg(windows)]
impl OsAudioStream {
    fn start(state: Arc<Mutex<MixerState>>) -> Option<Self> {
        use std::sync::atomic::{AtomicBool, Ordering};
        #[repr(C)]
        struct WaveFormatEx {
            w_format_tag: u16,
            n_channels: u16,
            n_samples_per_sec: u32,
            n_avg_bytes_per_sec: u32,
            n_block_align: u16,
            w_bits_per_sample: u16,
            cb_size: u16,
        }
        #[repr(C)]
        struct WaveHdr {
            lp_data: *mut u8,
            dw_buffer_length: u32,
            dw_bytes_recorded: u32,
            dw_user: usize,
            dw_flags: u32,
            dw_loops: u32,
            lp_next: *mut WaveHdr,
            reserved: usize,
        }
        #[link(name = "winmm")]
        unsafe extern "system" {
            fn waveOutOpen(
                phwo: *mut *mut std::ffi::c_void,
                u_device_id: u32,
                pwfx: *const WaveFormatEx,
                dw_callback: usize,
                dw_instance: usize,
                fdw_open: u32,
            ) -> u32;
            fn waveOutPrepareHeader(hwo: *mut std::ffi::c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
            fn waveOutUnprepareHeader(hwo: *mut std::ffi::c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
            fn waveOutWrite(hwo: *mut std::ffi::c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
            fn waveOutReset(hwo: *mut std::ffi::c_void) -> u32;
            fn waveOutClose(hwo: *mut std::ffi::c_void) -> u32;
        }
        const WAVE_MAPPER: u32 = u32::MAX;
        const WHDR_DONE: u32 = 1;
        const FRAMES: usize = 1024;

        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::Builder::new()
            .name("nova-audio-win".into())
            .spawn(move || {
                let fmt = WaveFormatEx {
                    w_format_tag: 1,
                    n_channels: 2,
                    n_samples_per_sec: SAMPLE_RATE,
                    n_avg_bytes_per_sec: SAMPLE_RATE * 4,
                    n_block_align: 4,
                    w_bits_per_sample: 16,
                    cb_size: 0,
                };
                let mut hwo: *mut std::ffi::c_void = std::ptr::null_mut();
                if unsafe { waveOutOpen(&mut hwo, WAVE_MAPPER, &fmt, 0, 0, 0) } != 0 || hwo.is_null() {
                    return;
                }
                let mut bufs = [vec![0i16; FRAMES * 2], vec![0i16; FRAMES * 2], vec![0i16; FRAMES * 2]];
                let mut hdrs: [WaveHdr; 3] = std::array::from_fn(|i| WaveHdr {
                    lp_data: bufs[i].as_mut_ptr() as *mut u8,
                    dw_buffer_length: (FRAMES * 4) as u32,
                    dw_bytes_recorded: 0,
                    dw_user: 0,
                    dw_flags: 0,
                    dw_loops: 0,
                    lp_next: std::ptr::null_mut(),
                    reserved: 0,
                });
                let hdr_size = std::mem::size_of::<WaveHdr>() as u32;
                for i in 0..3 {
                    unsafe {
                        waveOutPrepareHeader(hwo, &mut hdrs[i], hdr_size);
                        waveOutWrite(hwo, &mut hdrs[i], hdr_size);
                    }
                }
                while !flag.load(Ordering::Relaxed) {
                    let mut submitted = false;
                    for i in 0..3 {
                        if (hdrs[i].dw_flags & WHDR_DONE) != 0 {
                            if let Ok(mut mixer) = state.lock() {
                                mixer.render_i16(&mut bufs[i]);
                            } else {
                                bufs[i].fill(0);
                            }
                            unsafe {
                                waveOutWrite(hwo, &mut hdrs[i], hdr_size);
                            }
                            submitted = true;
                        }
                    }
                    if !submitted {
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                }
                unsafe {
                    waveOutReset(hwo);
                    for h in &mut hdrs {
                        waveOutUnprepareHeader(hwo, h, hdr_size);
                    }
                    waveOutClose(hwo);
                }
            })
            .ok()?;
        Some(Self { stop, thread: Some(thread) })
    }
}

#[cfg(windows)]
impl Drop for OsAudioStream {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(target_os = "linux")]
struct OsAudioStream {
    stop: Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

#[cfg(target_os = "linux")]
impl OsAudioStream {
    fn start(state: Arc<Mutex<MixerState>>) -> Option<Self> {
        use std::ffi::{CStr, c_char, c_int, c_long, c_uint, c_ulong, c_void};
        use std::sync::atomic::{AtomicBool, Ordering};
        unsafe extern "C" {
            fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
            fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
            fn dlclose(handle: *mut c_void) -> c_int;
        }
        type OpenFn = unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int;
        type SetParamsFn =
            unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int;
        type WriteiFn = unsafe extern "C" fn(*mut c_void, *const c_void, c_ulong) -> c_long;
        type RecoverFn = unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int;
        type CloseFn = unsafe extern "C" fn(*mut c_void) -> c_int;

        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::Builder::new()
            .name("nova-audio-linux".into())
            .spawn(move || unsafe {
                const RTLD_LAZY: c_int = 1;
                let lib_name = CStr::from_bytes_with_nul(b"libasound.so.2\0").unwrap();
                let lib = dlopen(lib_name.as_ptr(), RTLD_LAZY);
                if lib.is_null() {
                    return;
                }
                let sym = |name: &[u8]| dlsym(lib, CStr::from_bytes_with_nul(name).unwrap().as_ptr());
                let open_ptr = sym(b"snd_pcm_open\0");
                let set_ptr = sym(b"snd_pcm_set_params\0");
                let write_ptr = sym(b"snd_pcm_writei\0");
                let recover_ptr = sym(b"snd_pcm_recover\0");
                let close_ptr = sym(b"snd_pcm_close\0");
                if open_ptr.is_null()
                    || set_ptr.is_null()
                    || write_ptr.is_null()
                    || recover_ptr.is_null()
                    || close_ptr.is_null()
                {
                    dlclose(lib);
                    return;
                }
                let snd_pcm_open: OpenFn = std::mem::transmute(open_ptr);
                let snd_pcm_set_params: SetParamsFn = std::mem::transmute(set_ptr);
                let snd_pcm_writei: WriteiFn = std::mem::transmute(write_ptr);
                let snd_pcm_recover: RecoverFn = std::mem::transmute(recover_ptr);
                let snd_pcm_close: CloseFn = std::mem::transmute(close_ptr);

                let mut pcm: *mut c_void = std::ptr::null_mut();
                let dev = CStr::from_bytes_with_nul(b"default\0").unwrap();
                if snd_pcm_open(&mut pcm, dev.as_ptr(), 0, 0) < 0 || pcm.is_null() {
                    dlclose(lib);
                    return;
                }
                // SND_PCM_FORMAT_S16_LE = 2, SND_PCM_ACCESS_RW_INTERLEAVED = 3
                if snd_pcm_set_params(pcm, 2, 3, 2, SAMPLE_RATE, 1, 60_000) < 0 {
                    snd_pcm_close(pcm);
                    dlclose(lib);
                    return;
                }
                let mut buf = vec![0i16; 1024 * 2];
                while !flag.load(Ordering::Relaxed) {
                    if let Ok(mut mixer) = state.lock() {
                        mixer.render_i16(&mut buf);
                    } else {
                        buf.fill(0);
                    }
                    let res = snd_pcm_writei(pcm, buf.as_ptr() as *const c_void, 1024);
                    if res < 0 {
                        snd_pcm_recover(pcm, res as c_int, 1);
                    }
                }
                snd_pcm_close(pcm);
                dlclose(lib);
            })
            .ok()?;
        Some(Self { stop, thread: Some(thread) })
    }
}

#[cfg(target_os = "linux")]
impl Drop for OsAudioStream {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
struct OsAudioStream;

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
impl OsAudioStream {
    fn start(_state: Arc<Mutex<MixerState>>) -> Option<Self> {
        None
    }
}

/// Helper for tests and Godot importer: synthesize a valid 16-bit PCM WAV byte vector.
#[cfg(test)]
pub(crate) fn encode_test_wav(sample_rate: u32, channels: u16, pcm: &[i16]) -> Vec<u8> {
    let data_bytes = (pcm.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * channels as u32 * 2).to_le_bytes());
    out.extend_from_slice(&(channels * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in pcm {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn procedural_presets_produce_audible_stereo_energy() {
        for preset in [
            "laser",
            "hit",
            "explosion",
            "jump",
            "coin",
            "pickup",
            "shield",
            "powerup",
            "step",
            "click",
            "sonar",
            "alarm",
            "hurt",
            "win",
            "lose",
            "whoosh",
        ] {
            let mut mixer = MixerState::default();
            mixer.play_sfx(&json!(preset), &json!({}));
            let mut buf = vec![0.0_f32; 2048 * 2];
            mixer.render_f32(&mut buf);
            let peak = buf.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.05, "preset {preset} peak too quiet: {peak}");
        }
    }

    #[test]
    fn spatial_3d_pans_right_and_attenuates_with_distance() {
        let mut mixer = MixerState::default();
        mixer.set_listener([0., 0., 0.], [0., 0., -1.]);
        mixer.play_sfx(&json!("sonar"), &json!({"x": 6.0, "y": 0.0, "z": 0.0, "maxDist": 30.0}));
        let mut near = vec![0.0_f32; 1024 * 2];
        mixer.render_f32(&mut near);
        let l_rms: f32 = near.iter().step_by(2).map(|v| v * v).sum();
        let r_rms: f32 = near.iter().skip(1).step_by(2).map(|v| v * v).sum();
        assert!(r_rms > l_rms * 5.0, "expected strong right pan, got L={l_rms} R={r_rms}");

        let mut far_mixer = MixerState::default();
        far_mixer.set_listener([0., 0., 0.], [0., 0., -1.]);
        far_mixer.play_sfx(&json!("sonar"), &json!({"x": 24.0, "y": 0.0, "z": 0.0, "maxDist": 30.0}));
        let mut far = vec![0.0_f32; 1024 * 2];
        far_mixer.render_f32(&mut far);
        let far_rms: f32 = far.iter().map(|v| v * v).sum();
        assert!(far_rms > 0.0 && far_rms < r_rms * 0.25, "expected distance attenuation");
    }

    #[test]
    fn wav_decode_resamples_24khz_mono_and_plays_in_mixer() -> Result<()> {
        let samples: Vec<i16> = (0..2400)
            .map(|i| ((i as f32 * 440.0 * std::f32::consts::TAU / 24_000.0).sin() * 20000.0) as i16)
            .collect();
        let wav = encode_test_wav(24_000, 1, &samples);
        let clip = decode_wav(&wav)?;
        assert_eq!(clip.frames, 4800);
        assert!((clip.duration - 0.1).abs() < 0.005);

        let mut mixer = MixerState::default();
        mixer.load_clip("beep.wav".into(), clip);
        mixer.play_sfx(&json!("beep"), &json!({"gain": 0.9}));
        let mut buf = vec![0.0_f32; 2048 * 2];
        mixer.render_f32(&mut buf);
        let peak = buf.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        assert!(peak > 0.25, "decoded WAV peak={peak}");
        Ok(())
    }

    #[test]
    fn bgm_loops_and_fades_out_cleanly() {
        let mut mixer = MixerState::default();
        mixer.play_bgm(&json!("arcade"), &json!({"fade": 0.01, "gain": 0.6}));
        assert_eq!(mixer.active_voices(), 1);
        let mut buf = vec![0.0_f32; 4800 * 2];
        mixer.render_f32(&mut buf);
        assert!(buf.iter().any(|v| v.abs() > 0.02));
        mixer.stop_bgm(0.05);
        mixer.render_f32(&mut buf);
        assert_eq!(mixer.active_voices(), 0);
    }

    #[test]
    fn bus_mute_and_pause_silence_output() {
        let mut mixer = MixerState::default();
        mixer.play_sfx(&json!("laser"), &json!({}));
        mixer.set_mute(Bus::Sfx, true);
        let mut buf = vec![0.0_f32; 1024 * 2];
        mixer.render_f32(&mut buf);
        assert!(buf.iter().all(|&v| v == 0.));
        mixer.set_mute(Bus::Sfx, false);
        mixer.set_paused(true);
        mixer.render_f32(&mut buf);
        assert!(buf.iter().all(|&v| v == 0.));
    }
}
