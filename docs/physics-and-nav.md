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

支持 `sphere`、`box`（OBB）、`capsule`、`plane` 与地形 `heightfield`（高度场网格），内置扫掠 CCD 与 Godot 风格的斜坡限制及自动爬台阶 `moveAndSlide`。

```js
g.phys3d.world({ gx: 0, gy: -18, gz: 0, iterations: 6, substeps: 2 });
g.phys3d.body({ id: "ground", kind: "static", shape: "plane", y: 0 });
g.phys3d.body({ id: "stair1", kind: "static", shape: "box", x: 0, y: 0.15, z: -4, w: 3, h: 0.3, d: 1 });
g.phys3d.body({ id: "player", kind: "kinematic", shape: "capsule", x: 0, y: 1, z: 0, r: 0.35, h: 1.8, maxSlopeDeg: 45, stepHeight: 0.4 });

// 每帧驱动角色（自动沿斜坡滑行并在 stepHeight 内平滑上台阶）
const res = g.phys3d.moveAndSlide("player", vx, vy, vz, dt);
// res: { x, y, z, vx, vy, vz, onFloor, onWall, onCeiling }
const hit = g.phys3d.raycast(camX, camY, camZ, dirX, dirY, dirZ, 120);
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

## 材质、后处理与用户着色器 (`g.material` / `g.postfx` / `g.shader`)

```js
// 3D PBR 材质覆写（作用于后续 3D 绘制，传 null 复位）
g.material({ metallic: 0.85, roughness: 0.22, emission: "#1a6cff", clearcoat: 0.6, optics: "patent" });
g.sphere(0, 1.2, 0, 0.9, "#a8c7ff");
g.material(null);

// 2D/3D 画面后处理（vignette / bloom / crt / chromatic / grade / shockwave / shake）
g.postfx("bloom", { intensity: 0.35 });
g.postfx("vignette", { intensity: 0.4 });

// 安全便携用户着色器（有界 128 节点表达式，零循环、零 eval，桌面与 Web/微信通用）
g.shader.define("plasma", "vec4(0.5+0.5*sin(uv.x*8.0+t), 0.5+0.5*cos(uv.y*8.0-t), 0.85, 0.9)");
g.shader.draw("plasma", 40, 40, 240, 160, { t: clock });
```

---

## 局域网多人同步 (`g.net`)

桌面端内置零依赖纯 Rust WebSocket 服务器与客户端（RFC 6455，仅绑定私网/回环地址），同时兼容浏览器与微信客户端接入：

```js
// 房主建房
const room = g.net.host({ port: 0, maxPeers: 8 }); // 返回 { url, id, port }
g.net.sync({ players, score });                     // 权威状态快照同步
g.net.broadcast({ type: "wave", n: 2 });            // 广播事件

// 客户端入房并轮询消息
g.net.connect(roomUrl, { name: "P2" });
for (const msg of g.net.poll()) { /* { kind: "join"|"leave"|"sync"|"msg", from, data } */ }
const latest = g.net.state();
```

---

## XR 立体视口与陀螺仪 (`g.xr` / `i.pose`)

```js
// 开启左右双目立体 3D 视口（ipd 单位为米，默认 0.064）；g.xr.off() 关闭
g.xr.stereo(0.064);

// 移动端或支持 DeviceOrientationEvent 的浏览器实时读取陀螺仪姿态
if (i.pose && i.pose.available) {
  lookYaw = i.pose.yaw;
  lookPitch = i.pose.pitch;
}
```

> 注：`g.xr` 当前面向双目立体渲染与浏览器/移动端陀螺仪。原生 OpenXR C 运行时头显与 6DoF 手柄追踪仍需独立原生集成。
