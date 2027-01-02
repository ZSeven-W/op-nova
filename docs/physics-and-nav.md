# 物理、导航、材质着色器、多人与 XR · Physics, Navigation, Shaders, Net & XR

本页汇总开发版 `main` 新增的确定性 2D/3D 刚体物理、运行时寻路与 ORCA 群体避障、3D PBR 材质覆写、后处理、安全便携用户着色器、局域网多人同步与立体 XR 接口。全部接口在桌面端、离线 Web 与微信小游戏保持同一套调用语义。

---

## 2D 刚体物理 (`g.phys2d`)

桌面端为纯 Rust 确定性求解器（Sequential Impulse + Baumgarte 位置修正 + Warm-Starting + CCD 连续防穿墙），Web 与微信小游戏提供零 `eval`/零 WASM 的纯 JS 对等实现。

| 方法 | 说明 |
| --- | --- |
| `g.phys2d.world({ gx, gy, iterations, substeps })` | 配置重力、约束迭代与子步数 |
| `g.phys2d.body({ id, kind, shape, x, y, w, h, r, verts, vx, vy, mass, friction, restitution, sensor, ccd, layer, mask })` | 添加 `dynamic` / `static` / `kinematic` 刚体；形状支持 `circle`、`box`（支持旋转 OBB）、`capsule`、`poly` |
| `g.phys2d.joint({ id, kind, a, b, length, stiffness, ax, ay, bx, by })` | 添加 `distance` 或 `revolute` 约束关节 |
| `g.phys2d.step(dt)` / `get(id)` / `list()` / `remove(id)` / `clear()` | 步进并查询刚体位置、速度与角度 |
| `g.phys2d.setPos` / `setVel` / `applyImpulse` / `applyForce` | 直接设置姿态或施加冲量/力 |
| `g.phys2d.moveAndSlide(id, vx, vy, dt)` | 角色滑行移动并返回碰撞法线与着地状态 |
| `g.phys2d.raycast(x, y, dx, dy, maxDist, mask)` / `overlapCircle` / `contacts(id)` | 射线检测、圆形重叠与接触事件查询 |

---

## 3D 刚体与角色控制器 (`g.phys3d`)

支持 `sphere`、`box`（OBB）、`capsule`、`plane`、地形 `heightfield`（高度场网格）以及 **BVH 加速的任意凹面三角网格 `trimesh`**（`shape: "trimesh"`，中位数划分 AABB BVH + 精确最近点 + Möller–Trumbore 射线/球扫掠 + 扁平开放寻址宽相），内置扫掠 CCD 与 Godot 风格的斜坡限制及自动爬台阶 `moveAndSlide`。

```js
g.phys3d.world({ gx: 0, gy: -18, gz: 0, iterations: 6, substeps: 2 });
g.phys3d.body({ id: "ground", kind: "static", shape: "plane", y: 0 });
g.phys3d.body({ id: "ramp", kind: "static", shape: "trimesh", verts, indices });
g.phys3d.body({ id: "stair1", kind: "static", shape: "box", x: 0, y: 0.15, z: -4, w: 3, h: 0.3, d: 1 });
g.phys3d.body({ id: "player", kind: "kinematic", shape: "capsule", x: 0, y: 1, z: 0, r: 0.35, h: 1.8, maxSlopeDeg: 45, stepHeight: 0.4 });

// 每帧驱动角色（自动沿斜坡/trimesh 滑行并在 stepHeight 内平滑上台阶）
const res = g.phys3d.moveAndSlide("player", vx, vy, vz, dt);
// res: { x, y, z, vx, vy, vz, onFloor, onWall, onCeiling }
const hit = g.phys3d.raycast(camX, camY, camZ, dirX, dirY, dirZ, 120);
// 距离 LOD 辅助（配合 3D 6-平面视锥剔除）
const lodIdx = g.lod(x, y, z, [15, 40, 80]);
```

---

## 导航、流场与群体避障 (`g.nav`)

| 功能 | API |
| --- | --- |
| **2D 网格加权 A\* + 视线平滑** | `g.nav.grid(id, cols, rows, cell, ox, oy)`、`setBlocked`、`setCost`、`findPath(id, sx, sy, gx, gy, smooth=true)` |
| **Dijkstra 全局流场** | `g.nav.flowField(gridId, fieldId, gx, gy)`、`sampleFlow(fieldId, x, y)` |
| **3D 凸多边形 NavMesh + Funnel 拉直** | `g.nav.mesh(id, verts, polys)`、`findPath3d(id, sx, sy, sz, gx, gy, gz)` |
| **ORCA 空间哈希群体避障** | `g.nav.crowdCreate(id, { cell })`、`crowdAdd(id, agentId, x, y, r, maxSpeed)`、`crowdGoal` / `crowdBindFlow`、`crowdStep(id, dt)`、`crowdAgents(id)` |

---

## 材质、GPU 后处理、硬件着色器与极速批量绘制 (`g.material` / `g.postfx` / `g.shader` / `g.rects`)

```js
// 3D PBR 材质覆写（作用于后续 3D 绘制，传 null 复位）
g.material({ metallic: 0.85, roughness: 0.22, emission: "#1a6cff", clearcoat: 0.6, optics: "patent" });
g.sphere(0, 1.2, 0, 0.9, "#a8c7ff");
g.material(null);

// 2D/3D 画面与 GPU 图层后处理（vignette / bloom / crt / chromatic / grade / shockwave / shake / blur / backdropBlur / glass）
g.postfx("bloom", { intensity: 0.35 });
g.postfx("glass", { x: 40, y: 40, w: 320, h: 180, radius: 16, blur: 14, tint: "#ffffff20" });

// 硬件 GPU 片元着色器：表达式版（支持 noise/fbm/mod/sdCircle/sdBox）与完整多语句版（变量/分支/有界 for<=64）
// 桌面端经 Jian Naga 静态审计直编译至 Vulkan/Metal/DX12 GPU 管线，Web 走 WebGL2 GLSL ES 3.00，微信自动回退零 eval 纯 JS
g.shader.define("plasma", "vec4(0.5+0.5*sin(uv.x*8.0+t), 0.5+0.5*cos(uv.y*8.0-t), 0.85, 0.9)");
g.shader.defineCode("rings", `
  vec2 p = uv - vec2(0.5);
  float d = length(p);
  float glow = 0.0;
  for (int k = 0; k < 4; k++) { glow += smoothstep(0.04, 0.0, abs(d - 0.12 * float(k + 1) + 0.02 * sin(t))); }
  return vec4(0.2, 0.7 * glow, 1.0 * glow, 1.0);
`);
g.shader.draw("rings", 40, 40, 240, 160, { t: clock });

// 极速单次 FFI 批量绘制（单次传入 Float32Array 直入 GPU 批量圆角矩形缓冲区）
g.rects(rectBufFloat32, "#4aa8ff");    // 每 5 个 float 为 [x, y, w, h, r]
g.circles(circleBufFloat32, "#ff8844"); // 每 3 个 float 为 [x, y, r]
```

---

## 手柄、可重映射输入、声明式 UI、关卡编辑器与实时 Profiler (`g.input` / `g.ui` / `g.level` / `g.prof`)

- **原生手柄、震动与可重映射动作**：桌面端内置零依赖 Windows XInput（`xinput1_4.dll` / `xinput9_1_0.dll` + 双马达震动）与 Linux `/dev/input/js0..3`，Web 端接入标准 Gamepad API；脚本通过 `i.pads`、`g.input.{bind,unbind,bindings,rumble}` 与 `i.action` / `i.actionHit` / `i.actionValue` / `i.axis` 统一读取键鼠与手柄。
- **声明式玩家 UI 布局 (`g.ui`)**：`g.ui.{begin,row,col,label,bar,button,slider,end}`，内置 `dark` / `glass`（GPU 背景模糊）/ `light` / `retro` 主题与键盘（`Tab`/方向键/`Enter`）+ 手柄（十字键/`A`）焦点导航，桌面/Web/微信三端一致。
- **共享可视化 2D/3D 关卡编辑器 (`F2` / `g.level` / CLI / MCP)**：游戏运行时按 `F2` 开关场景点选、拖动、复制、网格吸附与 64 步 Undo/Redo，统一落盘 `level.json` 并自动随 Web / 微信小游戏导出；亦支持 `op-nova level` 与 MCP `game` (`op: "level"`)。
- **内置实时帧率 Profiler (`F3` / `g.prof`)**：按 `F3` 开关实时折线 HUD（FPS、ms、P95、1% Low、Draw Calls、脚本耗时），脚本可用 `g.prof.begin(tag)` / `g.prof.end(tag)` / `g.prof.stats()` 统计自定义区段。

---

## 多人联机、房间隔离与内置确定性回滚网络 (`g.net` / `g.net.rollback`)

桌面端内置零依赖纯 Rust WebSocket 服务器与客户端（RFC 6455，支持 `?room=CODE` 房间隔离与 `g.net.ping()` RTT/抖动统计），同时内建**确定性回滚网络（Rollback Netcode）**，开箱即支持动作/格斗/联机快节奏玩法：

```js
// 房主建房（支持 room 参数隔离不同对局）与 RTT 检测
const room = g.net.host({ port: 0, maxPeers: 8, room: "ALPHA" });
g.net.sync({ players, score });
g.net.ping(); // status() 返回 rttMs / jitterMs / txCount / rxCount

// 内置确定性回滚网络（桌面 / Web / 微信三端对等）
g.net.rollback.init({ maxRollback: 12, inputDelay: 1, localSlot: 0, players: 2 });
g.net.rollback.feedRemote(1, remoteTick, remoteInput);
const rb = g.net.rollback.step(localInput, { save, load, advance });
```

---

## 动态 OpenXR 1.0 / WebXR 6DoF 与双目立体视口 (`g.xr` / `i.xr` / `i.pose`)

```js
// 查询本机 OpenXR 运行时或浏览器 WebXR 可用状态
const info = g.xr.info(); // { openxrAvailable, webxrAvailable, runtime, active, mode, ipd }
// 一键进入 XR（OpenXR / WebXR 自动接管 6DoF，无头显环境自动平滑降级到左右双目立体视口）
g.xr.enter(0.064);
// 读取 6DoF 头显与双手追踪姿态，或移动端陀螺仪姿态
if (i.xr && i.xr.active) { const { head, hands } = i.xr; }
if (i.pose && i.pose.available) { lookYaw = i.pose.yaw; lookPitch = i.pose.pitch; }
```

> 注：桌面端采用零编译期依赖的动态库探测（`dlopen` / `LoadLibraryA` 探测 `openxr_loader` 与 `xrGetInstanceProcAddr`），Web 端桥接 `navigator.xr`；针对头显商店的专属原生打包（如 Quest 原生 APK 渲染循环）仍需对应平台 SDK。
