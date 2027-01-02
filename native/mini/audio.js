// Cross-platform Web & WeChat Mini Game audio runtime mirroring Rust src/audio.rs.
// Zero eval, zero network fetches (WAV assets are decoded from bundled base64).
function novaAudio(host, data, decode) {
  let ac = null;
  const decoded = new Map();
  const loading = new Map();
  const busGain = { master: 1, sfx: 1, bgm: 0.72, ui: 1 };
  const busMuted = { master: false, sfx: false, bgm: false, ui: false };
  const busEffects = { master: null, sfx: null, bgm: null, ui: null };
  const listener = { pos: [0, 0, 0], right: [1, 0, 0] };
  let bgmTimer = null;
  let bgmSource = null;
  let bgmGainNode = null;
  let paused = false;

  function ensureContext() {
    if (ac) {
      if (ac.state === "suspended" && ac.resume) {
        try { ac.resume(); } catch {}
      }
      return ac;
    }
    try {
      if (host && host.createWebAudioContext) ac = host.createWebAudioContext();
      else if (typeof AudioContext === "function") ac = new AudioContext();
      else if (typeof webkitAudioContext === "function") ac = new webkitAudioContext();
    } catch {
      ac = null;
    }
    if (ac && data && data.audio) {
      for (const [name, b64] of Object.entries(data.audio)) preloadClip(name, b64);
    }
    return ac;
  }

  function preloadClip(name, b64) {
    if (!ac || !ac.decodeAudioData || decoded.has(name) || loading.has(name)) return;
    loading.set(name, true);
    try {
      const buf = decode(b64);
      const p = ac.decodeAudioData(buf.slice ? buf.slice(0) : buf, (ab) => {
        decoded.set(name, ab);
        loading.delete(name);
      }, () => loading.delete(name));
      if (p && p.then) p.then((ab) => { if (ab) decoded.set(name, ab); loading.delete(name); }).catch(() => loading.delete(name));
    } catch {
      loading.delete(name);
    }
  }

  function findClip(name) {
    if (decoded.has(name)) return decoded.get(name);
    const strip = (s) => String(s).toLowerCase().replace(/\.(wav|mp3|ogg|m4a|aac|flac)$/, "");
    const low = strip(name);
    for (const [k, v] of decoded.entries()) {
      if (strip(k) === low) return v;
    }
    return null;
  }

  function busName(s) {
    const k = String(s || "sfx").toLowerCase();
    if (k === "master" || k === "bgm" || k === "ui") return k;
    return k === "music" ? "bgm" : "sfx";
  }

  function effectiveGain(bus) {
    if (paused || busMuted.master || busMuted[bus]) return 0;
    return Math.max(0, Math.min(2, busGain.master)) * Math.max(0, Math.min(2, busGain[bus] ?? 1));
  }

  function setListener(pos, target) {
    const fx = target[0] - pos[0], fy = target[1] - pos[1], fz = target[2] - pos[2];
    const fl = Math.hypot(fx, fy, fz);
    if (!(fl > 1e-6)) return;
    const f = [fx / fl, fy / fl, fz / fl];
    const up = Math.abs(f[1]) > 0.999 ? [0, 0, -1] : [0, 1, 0];
    const rx = f[1] * up[2] - f[2] * up[1], ry = f[2] * up[0] - f[0] * up[2], rz = f[0] * up[1] - f[1] * up[0];
    const rl = Math.hypot(rx, ry, rz) || 1;
    listener.pos = pos;
    listener.right = [rx / rl, ry / rl, rz / rl];
  }

  function spatialize(opts) {
    let pos = null;
    if (opts && Array.isArray(opts.pos) && opts.pos.length >= 3) pos = opts.pos;
    else if (opts && Number.isFinite(opts.x) && Number.isFinite(opts.y) && Number.isFinite(opts.z)) pos = [opts.x, opts.y, opts.z];
    if (!pos) return { gain: 1, pan: Math.max(-1, Math.min(1, Number(opts && opts.pan) || 0)) };
    const dx = pos[0] - listener.pos[0], dy = pos[1] - listener.pos[1], dz = pos[2] - listener.pos[2];
    const dist = Math.hypot(dx, dy, dz);
    const refDist = Math.max(0.1, Number(opts.refDist) || 2);
    const maxDist = Math.max(refDist + 0.1, Number(opts.maxDist) || 40);
    if (dist >= maxDist) return { gain: 0, pan: 0 };
    const atten = dist <= refDist ? 1 : Math.pow(1 - (dist - refDist) / (maxDist - refDist), 2);
    const pan = dist > 1e-4 ? Math.max(-1, Math.min(1, (dx * listener.right[0] + dy * listener.right[1] + dz * listener.right[2]) / dist)) : 0;
    return { gain: atten, pan };
  }

  function connectPan(ctx, node, pan, bus = "sfx") {
    let tail = node;
    const fx = busEffects[bus] || busEffects.master;
    if (fx && ctx.createBiquadFilter) {
      if (fx.highpass > 15) {
        const hp = ctx.createBiquadFilter();
        hp.type = "highpass";
        hp.frequency.value = Math.min(8000, fx.highpass);
        tail.connect(hp);
        tail = hp;
      }
      if (fx.lowpass > 20) {
        const lp = ctx.createBiquadFilter();
        lp.type = "lowpass";
        lp.frequency.value = Math.min(18000, fx.lowpass);
        tail.connect(lp);
        tail = lp;
      }
    }
    let outNode = ctx.destination;
    if (ctx.createStereoPanner) {
      const p = ctx.createStereoPanner();
      p.pan.value = Math.max(-1, Math.min(1, pan));
      tail.connect(p);
      p.connect(outNode);
      tail = p;
    } else {
      tail.connect(outNode);
    }
    if (fx && (fx.delay > 0.01 || fx.reverb > 0.01) && ctx.createDelay) {
      const d = ctx.createDelay(1.0);
      d.delayTime.value = Math.max(0.02, Math.min(0.75, fx.delayTime || (fx.reverb > 0.01 ? 0.065 : 0.24)));
      const wet = ctx.createGain();
      wet.gain.value = Math.min(0.7, (fx.delay || 0) + (fx.reverb || 0) * 0.45);
      const fb = ctx.createGain();
      fb.gain.value = Math.min(0.78, fx.delayFeedback || (fx.reverb > 0.01 ? 0.55 : 0.4));
      tail.connect(d);
      d.connect(fb);
      fb.connect(d);
      d.connect(wet);
      wet.connect(outNode);
    }
  }

  const PRESETS = {
    laser: { wave: "sawtooth", freq: 1120, freqEnd: 210, dur: 0.14, gain: 0.55 },
    shoot: { wave: "sawtooth", freq: 1120, freqEnd: 210, dur: 0.14, gain: 0.55 },
    hit: { wave: "triangle", freq: 190, freqEnd: 58, dur: 0.12, gain: 0.85, noise: 0.45 },
    impact: { wave: "triangle", freq: 190, freqEnd: 58, dur: 0.12, gain: 0.85, noise: 0.45 },
    explosion: { wave: "sawtooth", freq: 120, freqEnd: 32, dur: 0.46, gain: 0.9, noise: 0.78 },
    boom: { wave: "sawtooth", freq: 120, freqEnd: 32, dur: 0.46, gain: 0.9, noise: 0.78 },
    jump: { wave: "square", freq: 220, freqEnd: 620, dur: 0.16, gain: 0.45 },
    coin: { wave: "sine", freq: 987.77, freqEnd: 1318.51, dur: 0.19, gain: 0.55 },
    pickup: { wave: "triangle", freq: 523.25, freqEnd: 1046.5, dur: 0.22, gain: 0.6 },
    shield: { wave: "triangle", freq: 330, freqEnd: 560, dur: 0.26, gain: 0.55 },
    powerup: { wave: "sawtooth", freq: 330, freqEnd: 1320, dur: 0.34, gain: 0.5 },
    step: { wave: "noise", freq: 140, freqEnd: 90, dur: 0.06, gain: 0.35, noise: 0.85 },
    click: { wave: "sine", freq: 880, freqEnd: 660, dur: 0.045, gain: 0.45 },
    sonar: { wave: "sine", freq: 1240, freqEnd: 1200, dur: 0.42, gain: 0.5 },
    alarm: { wave: "square", freq: 840, freqEnd: 620, dur: 0.28, gain: 0.48 },
    hurt: { wave: "sawtooth", freq: 280, freqEnd: 110, dur: 0.22, gain: 0.65, noise: 0.3 },
    win: { wave: "triangle", freq: 523.25, freqEnd: 1046.5, dur: 0.45, gain: 0.65 },
    lose: { wave: "sawtooth", freq: 340, freqEnd: 130, dur: 0.48, gain: 0.6 },
    whoosh: { wave: "noise", freq: 420, freqEnd: 160, dur: 0.2, gain: 0.48, noise: 0.9 },
  };

  function playSynth(spec, gainTotal, pan, bus = "sfx") {
    const ctx = ensureContext();
    if (!ctx || gainTotal <= 0.001) return;
    const now = ctx.currentTime;
    const dur = Math.max(0.01, Math.min(4, Number(spec.dur) || 0.16));
    const attack = Math.max(0.002, Math.min(dur * 0.5, Number(spec.attack) || 0.005));
    const wave = String(spec.wave || "sine").toLowerCase();
    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, now);
    g.gain.linearRampToValueAtTime(gainTotal, now + attack);
    g.gain.exponentialRampToValueAtTime(0.0001, now + dur);
    connectPan(ctx, g, pan, bus);
    if (wave === "noise" || (spec.noise && spec.noise > 0.65)) {
      const len = Math.max(64, Math.floor(ctx.sampleRate * dur));
      const buf = ctx.createBuffer(1, len, ctx.sampleRate);
      const ch = buf.getChannelData(0);
      for (let i = 0; i < len; i++) ch[i] = Math.random() * 2 - 1;
      const src = ctx.createBufferSource();
      src.buffer = buf;
      src.connect(g);
      src.start(now);
      src.stop(now + dur);
    } else {
      const osc = ctx.createOscillator();
      osc.type = wave === "saw" ? "sawtooth" : wave === "tri" ? "triangle" : wave;
      const f0 = Math.max(20, Math.min(12000, Number(spec.freq) || 440));
      const f1 = Math.max(20, Math.min(12000, Number(spec.freqEnd) || f0));
      osc.frequency.setValueAtTime(f0, now);
      if (f1 !== f0) osc.frequency.exponentialRampToValueAtTime(f1, now + dur);
      osc.connect(g);
      osc.start(now);
      osc.stop(now + dur + 0.01);
    }
  }

  function stopBgm(fade = 0.2) {
    if (bgmTimer) {
      clearInterval(bgmTimer);
      bgmTimer = null;
    }
    if (bgmSource) {
      try {
        if (ac && bgmGainNode && fade > 0.01) {
          bgmGainNode.gain.linearRampToValueAtTime(0.0001, ac.currentTime + fade);
          bgmSource.stop(ac.currentTime + fade + 0.02);
        } else {
          bgmSource.stop();
        }
      } catch {}
      bgmSource = null;
      bgmGainNode = null;
    }
  }

  function dispatch(op, a, b) {
    const opts = b && typeof b === "object" ? b : {};
    if (op === "volume") {
      busGain[busName(a)] = Math.max(0, Math.min(2, Number(b) || 0));
      if (bgmGainNode && ac) bgmGainNode.gain.value = effectiveGain("bgm") * 0.45;
    } else if (op === "mute") {
      busMuted[busName(a)] = !!b;
      if (bgmGainNode && ac) bgmGainNode.gain.value = effectiveGain("bgm") * 0.45;
    } else if (op === "effect") {
      busEffects[busName(a)] = b && typeof b === "object" ? { ...b } : null;
    } else if (op === "stopAll") {
      stopBgm(0);
    } else if (op === "bgmStop") {
      stopBgm(Number(a) || 0.25);
    } else if (op === "sfx") {
      const ctx = ensureContext();
      if (!ctx) return;
      const bus = busName(opts.bus || (a && a.bus));
      const sp = spatialize(opts.pos || opts.x != null ? opts : a);
      const pitch = Math.max(0.25, Math.min(4, Number(opts.pitch || (a && a.pitch)) || 1));
      const baseGain = Number(opts.gain ?? (a && a.gain) ?? 0.65);
      const total = effectiveGain(bus) * sp.gain * baseGain;
      if (typeof a === "string") {
        const clip = findClip(a);
        if (clip) {
          const src = ctx.createBufferSource();
          src.buffer = clip;
          src.playbackRate.value = pitch;
          src.loop = !!opts.loop;
          const g = ctx.createGain();
          g.gain.value = total;
          src.connect(g);
          connectPan(ctx, g, sp.pan, bus);
          src.start();
          return;
        }
        const p = PRESETS[a.toLowerCase()] || { wave: "sine", freq: 520, freqEnd: 360, dur: 0.12, gain: 0.5 };
        playSynth({ ...p, freq: p.freq * pitch, freqEnd: p.freqEnd * pitch }, total * p.gain, sp.pan, bus);
      } else if (a && typeof a === "object") {
        playSynth({ ...a, freq: (a.freq || 440) * pitch, freqEnd: (a.freqEnd || a.freq || 440) * pitch }, total, sp.pan, bus);
      }
    } else if (op === "bgm") {
      const ctx = ensureContext();
      if (!ctx) return;
      stopBgm(0.1);
      const gain = Number(opts.gain ?? (a && a.gain) ?? 0.45);
      const loop = (opts.loop ?? (a && a.loop)) !== false;
      if (typeof a === "string" && findClip(a)) {
        const src = ctx.createBufferSource();
        src.buffer = findClip(a);
        src.loop = loop;
        const g = ctx.createGain();
        g.gain.value = effectiveGain("bgm") * gain;
        src.connect(g);
        g.connect(ctx.destination);
        src.start();
        bgmSource = src;
        bgmGainNode = g;
        return;
      }
      const key = typeof a === "string" ? a.toLowerCase() : "";
      const notes = (a && Array.isArray(a.notes) && a.notes.length)
        ? a.notes
        : key === "action" || key === "battle"
          ? [146.83, 146.83, 220, 174.61, 164.81, 146.83, 130.81, 146.83]
          : key === "arcade" || key === "retro"
            ? [261.63, 329.63, 392, 523.25, 392, 329.63, 293.66, 392]
            : [220, 261.63, 329.63, 293.66, 261.63, 196, 220, 0];
      const tempo = (a && Number(a.tempo)) || (key === "action" ? 138 : key === "arcade" ? 148 : 112);
      const wave = (a && a.wave) || (key === "action" ? "sawtooth" : key === "arcade" ? "square" : "triangle");
      let idx = 0;
      const ms = Math.max(80, Math.round((30000) / Math.max(40, tempo)));
      const stepNote = () => {
        if (paused) return;
        const hz = Number(notes[idx]) || 0;
        idx++;
        if (idx >= notes.length) {
          if (loop) idx = 0;
          else { stopBgm(0); return; }
        }
        if (hz > 1) playSynth({ wave, freq: hz, freqEnd: hz, dur: ms / 1000 * 0.85, attack: 0.01 }, effectiveGain("bgm") * gain * 0.3, 0);
      };
      stepNote();
      bgmTimer = setInterval(stepNote, ms);
    }
  }

  return {
    unlock: ensureContext,
    setListener,
    setPaused(v) {
      paused = !!v;
      if (ac) {
        try {
          if (paused && ac.suspend) ac.suspend();
          else if (!paused && ac.resume) ac.resume();
        } catch {}
      }
    },
    dispatch,
    stopAll: () => stopBgm(0),
  };
}
