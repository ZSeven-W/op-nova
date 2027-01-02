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

#[derive(Clone, Copy, Debug, Default)]
struct BiquadStereo {
    enabled: bool,
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: [f32; 2],
    z2: [f32; 2],
}

impl BiquadStereo {
    fn set_lowpass(&mut self, hz: f32, q: f32) {
        if !(hz > 20. && hz < SAMPLE_RATE as f32 * 0.45) {
            self.enabled = false;
            return;
        }
        let w0 = std::f32::consts::TAU * hz / SAMPLE_RATE as f32;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q.clamp(0.3, 12.0));
        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 - cos_w) * 0.5) / a0;
        self.b1 = (1.0 - cos_w) / a0;
        self.b2 = ((1.0 - cos_w) * 0.5) / a0;
        self.a1 = (-2.0 * cos_w) / a0;
        self.a2 = (1.0 - alpha) / a0;
        self.enabled = true;
    }

    fn set_highpass(&mut self, hz: f32, q: f32) {
        if !(hz > 15. && hz < SAMPLE_RATE as f32 * 0.45) {
            self.enabled = false;
            return;
        }
        let w0 = std::f32::consts::TAU * hz / SAMPLE_RATE as f32;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q.clamp(0.3, 12.0));
        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 + cos_w) * 0.5) / a0;
        self.b1 = -(1.0 + cos_w) / a0;
        self.b2 = ((1.0 + cos_w) * 0.5) / a0;
        self.a1 = (-2.0 * cos_w) / a0;
        self.a2 = (1.0 - alpha) / a0;
        self.enabled = true;
    }

    #[inline]
    fn process(&mut self, ch: usize, x: f32) -> f32 {
        let y = self.b0 * x + self.z1[ch];
        self.z1[ch] = self.b1 * x - self.a1 * y + self.z2[ch];
        self.z2[ch] = self.b2 * x - self.a2 * y;
        if y.abs() < 1e-24 { 0. } else { y }
    }
}

#[derive(Clone, Debug, Default)]
struct CombLine {
    buf: Vec<f32>,
    idx: usize,
    damp_store: f32,
}

impl CombLine {
    fn new(len: usize) -> Self {
        Self { buf: vec![0.; len.max(16)], idx: 0, damp_store: 0. }
    }
    #[inline]
    fn process(&mut self, input: f32, feedback: f32, damp: f32) -> f32 {
        let out = self.buf[self.idx];
        self.damp_store = out * (1. - damp) + self.damp_store * damp;
        self.buf[self.idx] = input + self.damp_store * feedback;
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }
}

#[derive(Clone, Debug, Default)]
struct AllpassLine {
    buf: Vec<f32>,
    idx: usize,
}

impl AllpassLine {
    fn new(len: usize) -> Self {
        Self { buf: vec![0.; len.max(16)], idx: 0 }
    }
    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let buf_out = self.buf[self.idx];
        let out = -input + buf_out;
        self.buf[self.idx] = input + buf_out * 0.5;
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }
}

#[derive(Clone, Debug)]
struct SchroederReverb {
    combs_l: [CombLine; 4],
    combs_r: [CombLine; 4],
    ap_l: [AllpassLine; 2],
    ap_r: [AllpassLine; 2],
}

impl SchroederReverb {
    fn new() -> Self {
        // Freeverb-scaled prime delay lengths for 48 kHz stereo width.
        Self {
            combs_l: [CombLine::new(1687), CombLine::new(1601), CombLine::new(2053), CombLine::new(2251)],
            combs_r: [CombLine::new(1709), CombLine::new(1627), CombLine::new(2081), CombLine::new(2273)],
            ap_l: [AllpassLine::new(347), AllpassLine::new(113)],
            ap_r: [AllpassLine::new(373), AllpassLine::new(131)],
        }
    }

    fn process(&mut self, l: f32, r: f32, mix: f32, decay: f32) -> (f32, f32) {
        let mono = (l + r) * 0.35;
        let fb = decay.clamp(0.2, 0.92);
        let damp = 0.28;
        let mut wl = 0.;
        let mut wr = 0.;
        for i in 0..4 {
            wl += self.combs_l[i].process(mono, fb, damp);
            wr += self.combs_r[i].process(mono, fb, damp);
        }
        wl *= 0.25;
        wr *= 0.25;
        for i in 0..2 {
            wl = self.ap_l[i].process(wl);
            wr = self.ap_r[i].process(wr);
        }
        let dry = 1. - mix * 0.45;
        (l * dry + wl * mix, r * dry + wr * mix)
    }
}

#[derive(Clone, Debug, Default)]
struct BusDsp {
    active: bool,
    lp: BiquadStereo,
    hp: BiquadStereo,
    drive: f32,
    delay_mix: f32,
    delay_feedback: f32,
    delay_samples: usize,
    delay_buf: Vec<f32>,
    delay_idx: usize,
    reverb_mix: f32,
    reverb_decay: f32,
    reverb: Option<SchroederReverb>,
}

impl BusDsp {
    fn configure(&mut self, cfg: &Value) {
        if !cfg.is_object() {
            *self = Self::default();
            return;
        }
        let q = num_opt(cfg, "q").unwrap_or(0.707);
        self.lp.set_lowpass(num_opt(cfg, "lowpass").unwrap_or(0.), q);
        self.hp.set_highpass(num_opt(cfg, "highpass").unwrap_or(0.), q);
        self.drive = num_opt(cfg, "drive").unwrap_or(0.).clamp(0., 1.);
        self.delay_mix = num_opt(cfg, "delay").unwrap_or(0.).clamp(0., 1.);
        self.delay_feedback = num_opt(cfg, "delayFeedback").unwrap_or(0.42).clamp(0., 0.85);
        let delay_sec = num_opt(cfg, "delayTime").unwrap_or(0.24).clamp(0.02, 0.75);
        self.delay_samples =
            ((delay_sec * SAMPLE_RATE as f32).round() as usize).clamp(64, SAMPLE_RATE as usize);
        if self.delay_mix > 0.001 {
            let need = self.delay_samples * 2;
            if self.delay_buf.len() != need {
                self.delay_buf = vec![0.; need];
                self.delay_idx = 0;
            }
        } else {
            self.delay_buf.clear();
            self.delay_idx = 0;
        }
        self.reverb_mix = num_opt(cfg, "reverb").unwrap_or(0.).clamp(0., 1.);
        self.reverb_decay = num_opt(cfg, "reverbDecay").unwrap_or(0.74).clamp(0.2, 0.92);
        if self.reverb_mix > 0.001 {
            if self.reverb.is_none() {
                self.reverb = Some(SchroederReverb::new());
            }
        } else {
            self.reverb = None;
        }
        self.active = self.lp.enabled
            || self.hp.enabled
            || self.drive > 0.001
            || self.delay_mix > 0.001
            || self.reverb_mix > 0.001;
    }

    fn process_stereo(&mut self, buf: &mut [f32]) {
        if !self.active {
            return;
        }
        let frames = buf.len() / 2;
        let drive_gain = 1. + self.drive * 6.0;
        let drive_norm = if self.drive > 0.001 { 1.0 / drive_gain.tanh() } else { 1.0 };
        for f in 0..frames {
            let mut l = buf[f * 2];
            let mut r = buf[f * 2 + 1];
            if self.hp.enabled {
                l = self.hp.process(0, l);
                r = self.hp.process(1, r);
            }
            if self.lp.enabled {
                l = self.lp.process(0, l);
                r = self.lp.process(1, r);
            }
            if self.drive > 0.001 {
                l = (l * drive_gain).tanh() * drive_norm;
                r = (r * drive_gain).tanh() * drive_norm;
            }
            if self.delay_mix > 0.001 && !self.delay_buf.is_empty() {
                let di = self.delay_idx * 2;
                let dl = self.delay_buf[di];
                let dr = self.delay_buf[di + 1];
                // Subtle cross-channel ping-pong feedback.
                self.delay_buf[di] = (l + dr * self.delay_feedback).clamp(-4., 4.);
                self.delay_buf[di + 1] = (r + dl * self.delay_feedback).clamp(-4., 4.);
                self.delay_idx = (self.delay_idx + 1) % self.delay_samples;
                l += dl * self.delay_mix;
                r += dr * self.delay_mix;
            }
            if self.reverb_mix > 0.001
                && let Some(rv) = self.reverb.as_mut()
            {
                let (rl, rr) = rv.process(l, r, self.reverb_mix, self.reverb_decay);
                l = rl;
                r = rr;
            }
            buf[f * 2] = l;
            buf[f * 2 + 1] = r;
        }
    }
}

pub struct MixerState {
    voices: Vec<Voice>,
    clips: BTreeMap<String, DecodedClip>,
    bus_gain: [f32; 4],
    bus_muted: [bool; 4],
    bus_dsp: [BusDsp; 4],
    bus_scratch: [Vec<f32>; 4],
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
            bus_dsp: std::array::from_fn(|_| BusDsp::default()),
            bus_scratch: std::array::from_fn(|_| Vec::new()),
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

    pub fn set_effect(&mut self, bus: Bus, cfg: &Value) {
        self.bus_dsp[bus as usize].configure(cfg);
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
        fn strip_ext(s: &str) -> &str {
            for ext in [".wav", ".mp3", ".ogg", ".m4a", ".aac", ".flac"] {
                if let Some(st) = s.strip_suffix(ext) {
                    return st;
                }
            }
            s
        }
        let stem = strip_ext(&lower);
        self.clips.iter().find_map(|(k, v)| {
            let kl = k.to_ascii_lowercase();
            let ks = strip_ext(&kl);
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
        let sub_dsp_active = self.bus_dsp[Bus::Sfx as usize].active
            || self.bus_dsp[Bus::Bgm as usize].active
            || self.bus_dsp[Bus::Ui as usize].active;
        let master_dsp_active = self.bus_dsp[Bus::Master as usize].active;
        if sub_dsp_active {
            let n = frames * 2;
            for b in 0..4 {
                self.bus_scratch[b].resize(n, 0.);
                self.bus_scratch[b].fill(0.);
            }
        }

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
            let base_gain =
                self.voices[i].gain * bus_vol * spatial_gain * if sub_dsp_active { 1.0 } else { master };
            let mut finished = false;
            let dst: &mut [f32] = if sub_dsp_active { &mut self.bus_scratch[bus_idx] } else { out };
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
                dst[f * 2] += sl * pan_l * g;
                dst[f * 2 + 1] += sr * pan_r * g;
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

        if sub_dsp_active {
            for b in 0..4 {
                if self.bus_dsp[b].active && b != Bus::Master as usize {
                    self.bus_dsp[b].process_stereo(&mut self.bus_scratch[b]);
                }
                let src = &self.bus_scratch[b];
                for (o, s) in out.iter_mut().zip(src.iter()) {
                    *o += *s * master;
                }
            }
        }
        if master_dsp_active {
            self.bus_dsp[Bus::Master as usize].process_stereo(out);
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

const IMA_INDEX_TABLE: [i32; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];
const IMA_STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80,
    88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598,
    658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327,
    3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289,
    16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

#[inline]
fn ima_step(nibble: u8, pred: &mut i32, idx: &mut i32) -> f32 {
    let step = IMA_STEP_TABLE[*idx as usize];
    let mut diff = step >> 3;
    if (nibble & 1) != 0 {
        diff += step >> 2;
    }
    if (nibble & 2) != 0 {
        diff += step >> 1;
    }
    if (nibble & 4) != 0 {
        diff += step;
    }
    if (nibble & 8) != 0 {
        *pred -= diff;
    } else {
        *pred += diff;
    }
    *pred = (*pred).clamp(-32768, 32767);
    *idx = (*idx + IMA_INDEX_TABLE[(nibble & 0x0F) as usize]).clamp(0, 88);
    *pred as f32 / 32768.0
}

fn decode_ima_adpcm(raw: &[u8], channels: u16, block_align: usize) -> Result<Vec<f32>> {
    let ch = channels as usize;
    ensure!(
        block_align >= ch * 4 && (block_align - ch * 4).is_multiple_of(ch * 4),
        "Invalid IMA-ADPCM block align"
    );
    let blocks = raw.len() / block_align;
    ensure!(blocks > 0, "Empty IMA-ADPCM audio");
    let samples_per_block = 1 + ((block_align - ch * 4) * 2) / ch;
    let mut out = Vec::with_capacity(blocks * samples_per_block * 2);
    for blk in raw.chunks_exact(block_align) {
        let mut pred = [0i32; 2];
        let mut idx = [0i32; 2];
        for c in 0..ch {
            let off = c * 4;
            pred[c] = i16::from_le_bytes([blk[off], blk[off + 1]]) as i32;
            idx[c] = (blk[off + 2] as i32).clamp(0, 88);
        }
        let l0 = pred[0] as f32 / 32768.0;
        let r0 = if ch == 2 { pred[1] as f32 / 32768.0 } else { l0 };
        out.push(l0);
        out.push(r0);
        let body = &blk[ch * 4..];
        if ch == 1 {
            for &b in body {
                let s0 = ima_step(b & 0x0F, &mut pred[0], &mut idx[0]);
                out.push(s0);
                out.push(s0);
                let s1 = ima_step((b >> 4) & 0x0F, &mut pred[0], &mut idx[0]);
                out.push(s1);
                out.push(s1);
            }
        } else {
            for pair in body.chunks_exact(8) {
                let mut ls = [0.0_f32; 8];
                let mut rs = [0.0_f32; 8];
                for k in 0..4 {
                    let lb = pair[k];
                    ls[k * 2] = ima_step(lb & 0x0F, &mut pred[0], &mut idx[0]);
                    ls[k * 2 + 1] = ima_step((lb >> 4) & 0x0F, &mut pred[0], &mut idx[0]);
                    let rb = pair[4 + k];
                    rs[k * 2] = ima_step(rb & 0x0F, &mut pred[1], &mut idx[1]);
                    rs[k * 2 + 1] = ima_step((rb >> 4) & 0x0F, &mut pred[1], &mut idx[1]);
                }
                for k in 0..8 {
                    out.push(ls[k]);
                    out.push(rs[k]);
                }
            }
        }
    }
    Ok(out)
}

/// Pure-Rust RIFF/WAVE decoder supporting PCM 8/16/24-bit integer, 32-bit float,
/// and 4-bit IMA-ADPCM (`0x0011`, 4:1 compression), mono or stereo,
/// resampled cleanly to 48 kHz interleaved stereo.
pub fn decode_wav(bytes: &[u8]) -> Result<DecodedClip> {
    ensure!(bytes.len() >= 44 && bytes.len() <= MAX_WAV_BYTES, "Invalid WAV size");
    ensure!(&bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE", "Expected RIFF WAVE audio");

    let mut pos = 12usize;
    let mut format_tag = 0u16;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut block_align = 0u16;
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
                block_align = u16::from_le_bytes([chunk[12], chunk[13]]);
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
    ensure!(
        matches!(format_tag, 1 | 3 | 0x0011),
        "Unsupported WAV encoding (use PCM, IEEE float, or IMA-ADPCM)"
    );
    ensure!(matches!(channels, 1 | 2), "WAV must be mono or stereo");
    ensure!((8_000..=192_000).contains(&sample_rate), "Unsupported WAV sample rate");

    let (src_stereo, src_frames) = if format_tag == 0x0011 {
        ensure!(bits_per_sample == 4, "IMA-ADPCM WAV must be 4-bit");
        let s = decode_ima_adpcm(raw, channels, block_align as usize)?;
        let f = s.len() / 2;
        ensure!(f > 0 && f <= 48_000 * 600, "WAV duration out of range");
        (s, f)
    } else {
        let bytes_per_sample = (bits_per_sample / 8) as usize;
        ensure!(
            (format_tag == 1 && matches!(bits_per_sample, 8 | 16 | 24))
                || (format_tag == 3 && bits_per_sample == 32),
            "Unsupported WAV bit depth"
        );
        let frame_bytes = bytes_per_sample * channels as usize;
        let sf = raw.len() / frame_bytes;
        ensure!(sf > 0 && sf <= 48_000 * 600, "WAV duration out of range");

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

        let mut s = Vec::with_capacity(sf * 2);
        for f in 0..sf {
            let base = f * frame_bytes;
            let l = read_sample(base);
            let r = if channels == 2 { read_sample(base + bytes_per_sample) } else { l };
            s.push(l);
            s.push(r);
        }
        (s, sf)
    };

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
    let low = name.to_ascii_lowercase();
    [".wav", ".mp3", ".ogg", ".m4a", ".aac", ".flac"].iter().any(|ext| low.ends_with(ext))
}

/// Lightweight container magic check for compressed audio formats (MP3/OGG/M4A/AAC/FLAC)
/// used when importing or bundling audio for Web/WeChat `decodeAudioData` and OS decoders.
pub fn validate_compressed_audio(ext: &str, bytes: &[u8]) -> Result<()> {
    ensure!(bytes.len() >= 16 && bytes.len() <= MAX_WAV_BYTES, "Invalid audio file size");
    match ext {
        "mp3" => {
            let ok = &bytes[0..3] == b"ID3" || (bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0);
            ensure!(ok, "Invalid MP3 header");
        }
        "ogg" => ensure!(&bytes[0..4] == b"OggS", "Invalid OGG container"),
        "flac" => ensure!(&bytes[0..4] == b"fLaC", "Invalid FLAC header"),
        "m4a" | "aac" => {
            let ok = (bytes.len() >= 12 && &bytes[4..8] == b"ftyp")
                || (bytes[0] == 0xFF && (bytes[1] & 0xF0) == 0xF0);
            ensure!(ok, "Invalid AAC/M4A container");
        }
        _ => anyhow::bail!("Unsupported compressed audio format: {ext}"),
    }
    Ok(())
}

/// Decode an audio asset file on disk into 48 kHz interleaved stereo f32 PCM.
/// - `.wav`: pure-Rust PCM / IEEE-float / 4-bit IMA-ADPCM on all platforms.
/// - `.mp3` / `.m4a` / `.aac` / `.flac`: native OS `ExtAudioFile` decoder on macOS.
pub fn decode_audio_file(path: &std::path::Path) -> Result<DecodedClip> {
    let ext = path.extension().and_then(|v| v.to_str()).unwrap_or("").to_ascii_lowercase();
    if ext == "wav" {
        let bytes = std::fs::read(path)?;
        return decode_wav(&bytes);
    }
    #[cfg(target_os = "macos")]
    {
        if matches!(ext.as_str(), "mp3" | "m4a" | "aac" | "flac" | "aiff" | "aif" | "caf")
            && let Ok(cpath) = std::ffi::CString::new(path.to_string_lossy().as_bytes())
        {
            let mut ptr: *mut f32 = std::ptr::null_mut();
            let mut frames: u64 = 0;
            let rc =
                unsafe { nova_audio_mac_decode_file(cpath.as_ptr(), SAMPLE_RATE, &mut ptr, &mut frames) };
            if rc == 0 && !ptr.is_null() && frames > 0 {
                let slice = unsafe { std::slice::from_raw_parts(ptr, frames as usize * 2) };
                let stereo: Arc<[f32]> = Arc::from(slice);
                unsafe { nova_audio_mac_free(ptr) };
                return Ok(DecodedClip {
                    duration: frames as f32 / SAMPLE_RATE as f32,
                    frames: frames as usize,
                    stereo,
                });
            }
        }
    }
    anyhow::bail!("Unsupported native desktop audio format: .{ext}")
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
            "effect" => {
                if let Ok(mut s) = self.state.lock() {
                    s.set_effect(Bus::parse(a.as_str().unwrap_or("master")), b);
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
    fn nova_audio_mac_decode_file(
        path: *const std::ffi::c_char,
        sample_rate: u32,
        out_samples: *mut *mut f32,
        out_frames: *mut u64,
    ) -> std::ffi::c_int;
    fn nova_audio_mac_free(samples: *mut f32);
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

    #[test]
    fn bus_dsp_lowpass_reverb_delay_and_ima_adpcm_work() -> Result<()> {
        // 1) Lowpass filter cuts a 6 kHz tone significantly vs dry signal.
        let mut dry = MixerState::default();
        dry.play_sfx(
            &json!({"wave": "sine", "freq": 6000, "freqEnd": 6000, "dur": 0.2, "gain": 0.8}),
            &json!({}),
        );
        let mut dry_buf = vec![0.0_f32; 4096 * 2];
        dry.render_f32(&mut dry_buf);
        let dry_rms: f32 = (dry_buf.iter().map(|v| v * v).sum::<f32>() / dry_buf.len() as f32).sqrt();

        let mut wet = MixerState::default();
        wet.set_effect(Bus::Sfx, &json!({"lowpass": 400}));
        wet.play_sfx(
            &json!({"wave": "sine", "freq": 6000, "freqEnd": 6000, "dur": 0.2, "gain": 0.8}),
            &json!({}),
        );
        let mut wet_buf = vec![0.0_f32; 4096 * 2];
        wet.render_f32(&mut wet_buf);
        let wet_rms: f32 = (wet_buf.iter().map(|v| v * v).sum::<f32>() / wet_buf.len() as f32).sqrt();
        assert!(wet_rms < dry_rms * 0.15, "lowpass should strongly cut 6kHz: dry={dry_rms} wet={wet_rms}");

        // 2) Reverb + delay rings out an audible tail after a short click ends.
        let mut rv = MixerState::default();
        rv.set_effect(
            Bus::Master,
            &json!({"reverb": 0.65, "reverbDecay": 0.82, "delay": 0.35, "delayTime": 0.08}),
        );
        rv.play_sfx(&json!({"wave": "square", "freq": 440, "dur": 0.02, "gain": 0.9}), &json!({}));
        let mut first = vec![0.0_f32; 2400 * 2];
        rv.render_f32(&mut first);
        assert_eq!(rv.active_voices(), 0, "short click voice should finish within 50ms");
        let mut tail = vec![0.0_f32; 4800 * 2];
        rv.render_f32(&mut tail);
        let tail_peak = tail.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        assert!(tail_peak > 0.02, "reverb+delay must produce audible tail after voice ends: {tail_peak}");

        // 3) Pure-Rust 4-bit IMA-ADPCM WAV (format_tag 0x0011) decodes cleanly.
        let block_align: u16 = 36; // 4-byte header + 32 bytes (64 nibbles) = 65 mono samples per block
        let mut adpcm_data = Vec::new();
        for blk_i in 0..8usize {
            let init_pred: i16 = if blk_i % 2 == 0 { 0 } else { 8000 };
            adpcm_data.extend_from_slice(&init_pred.to_le_bytes());
            adpcm_data.push(20u8); // step index
            adpcm_data.push(0u8); // reserved
            for k in 0..32u8 {
                // Alternating positive/negative step nibbles produce a wave
                let nib0 = if (k & 2) == 0 { 0x05 } else { 0x0D };
                let nib1 = if (k & 2) == 0 { 0x04 } else { 0x0C };
                adpcm_data.push((nib1 << 4) | nib0);
            }
        }
        let data_bytes = adpcm_data.len() as u32;
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&0x0011u16.to_le_bytes()); // IMA-ADPCM
        wav.extend_from_slice(&1u16.to_le_bytes()); // mono
        wav.extend_from_slice(&24_000u32.to_le_bytes());
        wav.extend_from_slice(&(12_000u32).to_le_bytes());
        wav.extend_from_slice(&block_align.to_le_bytes());
        wav.extend_from_slice(&4u16.to_le_bytes()); // 4-bit
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_bytes.to_le_bytes());
        wav.extend_from_slice(&adpcm_data);

        let clip = decode_wav(&wav)?;
        assert!(clip.frames > 900, "expected resampled IMA-ADPCM frames, got {}", clip.frames);
        let peak = clip.stereo.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        assert!(peak > 0.1, "decoded IMA-ADPCM peak too low: {peak}");
        Ok(())
    }
}
