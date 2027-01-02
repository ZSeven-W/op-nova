# 音频、存档、动画状态机与 3D 骨骼 · Audio, Save & Animation

本页覆盖开发版 `main` 新增的跨平台音频、版本化存档、动画状态机/缓动/关键帧轨道，以及完整保留贴图、PBR 与骨骼动画的 glTF/GLB 渲染接口。所有接口在桌面端（Rust + QuickJS）、离线 Web 与微信小游戏中使用同一份脚本。

---

## 跨平台音频 (`g.sfx` / `g.bgm` / `g.audio`)

桌面端内置 48 kHz 纯 Rust 立体声混音器（32 并发声道、软限幅与 3D 空间衰减，macOS 走 `AudioToolbox`、Windows 走 `winmm`、Linux 运行时按需加载 `libasound`）；Web 与微信小游戏使用对等的 Web Audio API 与 WAV 解码器（兼容严格 CSP）。

```js
// 1. 播放内置程序化音效预设（16 种：jump/coin/hit/laser/boom/powerup/click/hurt/step/splash/dash/shield/win/lose/alert/pickup）
g.sfx("laser", { vol: 0.7, pitch: 1.08 });

// 2. 3D 空间音效（自动依据当前 g.camera 位置与朝向计算立体声像与距离衰减）
g.sfx("boom", { vol: 0.9, x: enemy.x, y: enemy.y, z: enemy.z, radius: 30 });

// 3. 自定义波形合成器（sine / square / saw / triangle / noise）或项目内 WAV 音频角色
g.sfx({ wave: "triangle", freq: 520, freqEnd: 180, dur: 0.22, vol: 0.5, bus: "sfx" });

// 4. 程序化背景音乐循环（calm / action / boss / mystery / retro）与淡出停止
g.bgm("action", { vol: 0.35, tempo: 128 });
g.bgmStop(0.5);

// 5. 分总线音量与静音（master / sfx / bgm / ui）
g.audio.volume("bgm", 0.4);
g.audio.mute("sfx", false);
g.audio.stopAll();
```

---

## 版本化存档 (`g.save`)

每个项目最多 16 个命名槽位（名称匹配 `/^[A-Za-z0-9_-]{1,32}$/`），单槽上限 256 KiB。桌面端原子落盘至项目 `.forge/saves/`；Web 写入 `localStorage`；微信小游戏写入 `wx.setStorageSync`。

```js
// 写入槽位并附带结构版本号
g.save.set("slot1", { stage: 3, hp: 80, score: 1420 }, 2);

// 读取槽位（不存在或损坏时返回 fallback）
const state = g.save.get("slot1", { stage: 1, hp: 100, score: 0 });

// 查询元数据：{ version, updatedAt, bytes } 或 null
const info = g.save.meta("slot1");

// 列举 / 删除 / 清空
const slots = g.save.keys();
g.save.del("slot1");
g.save.clear();
```

---

## 动画状态机、缓动与骨骼回放 (`g.anim` / `g.model`)

`g.anim` 提供纯脚本层状态机、14 种缓动曲线（`linear`, `inQuad`, `outQuad`, `inOutQuad`, `inCubic`, `outCubic`, `inOutCubic`, `inQuart`, `outQuart`, `inOutQuart`, `smoothstep`, `outBack`, `outBounce`, `outElastic`）与关键帧轨道采样；`g.model` 可直接接收状态机输出的 `.pose()` 驱动导入 GLB/glTF 模型的骨骼动画。

```js
const fsm = g.anim.machine({
  initial: "idle",
  params: { speed: 0 },
  states: {
    idle: { clip: "Idle", duration: 1.2, loop: true },
    run:  { clip: "Run",  duration: 0.7, loop: true, events: [{ at: 0.2, name: "step" }, { at: 0.55, name: "step" }] },
    dash: { clip: "Dash", duration: 0.3, loop: false, next: "idle", nextBlend: 0.1 },
  },
  transitions: [
    { from: "idle", to: "run",  when: (p) => p.speed > 0.2, blend: 0.15 },
    { from: "run",  to: "idle", when: (p) => p.speed <= 0.2, blend: 0.15 },
    { from: "*",    to: "dash", trigger: "dash", blend: 0.06 },
  ],
});

// 每帧更新并响应动画事件
fsm.set("speed", moveSpeed);
if (i.hit.shift) fsm.trigger("dash");
for (const ev of fsm.update(dt)) {
  if (ev === "step") g.sfx("step", { vol: 0.35 });
}

// 驱动 GLB 骨骼动画（保留贴图、法线、PBR 与骨骼蒙皮）
g.model("hero", x, y, z, 1.8, yaw, 0, 0, fsm.pose());

// 缓动与关键帧轨道
if (i.hit.space) g.anim.tween("pop", 0, 1, 0.25, "outBack");
g.anim.step(dt);
const scale = 1 + g.anim.value("pop", 0) * 0.25;
const pulse = g.anim.track([{ t: 0, v: 0.2 }, { t: 0.5, v: 1.0, ease: "outQuad" }, { t: 1.0, v: 0.2 }], clock, true);
```
