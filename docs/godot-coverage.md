# 与 Godot 的能力对照

目标是让创作者能够完成同一项制作任务。这里沿用 [Godot 官方功能列表](https://docs.godotengine.org/en/stable/about/list_of_features.html)的 24 个大类，按 Nova 当前 `main` 源码实际可调用并经过自动化测试的功能整理。各类下仍有细分能力，不能用行数算覆盖率；代码入口说明当前范围，最后一列保留尚待完成或验证的真实边界。

**如果你今天要做第一款游戏**，可以从[四个可编辑示例](first-game.md)开始，或者写下想法，让模型生成带音效、物理、寻路、手柄、UI 与存档的游戏脚本。**如果你已有 Godot 4.x 工程**，可以直接用 [`op-nova import-godot`](godot-import.md) 或 MCP `import` 工具迁移场景、变换、PBR 材质、模型、`ConcavePolygonShape3D` BVH 碰撞体、物理体与音频，并自动将 `.gd` 脚本转译至 `godot-transpiled/*.js`。

| 领域 | Nova 当前入口与范围 | 仍需补齐的代表任务 |
| --- | --- | --- |
| 平台 | [导出](exports.md)支持本机桌面（macOS / Windows / Linux）、离线 Web、Android、iOS 及[小游戏平台](game-platforms.md)（微信 / 抖音 / 小红书 / B 站 / TapTap / YouTube Playables 等） | 同一脚本工程打原生 Android/iOS 包时的真机手柄与后台功耗长测 |
| 编辑器 | [游戏设计](../src/design_ui.rs)、可调参数、[原版与草稿试改](try-changes.md)、[手机试玩和标记回看](phone-playtest.md)、[`F2` 共享可视化 2D/3D 关卡编辑器](../src/level_edit.rs)（`level.json`、64 步 Undo/Redo、网格吸附、点击/拖动/复制 + CLI/MCP 同步）与 [`F3` 实时帧率 Profiler](../src/program_ui.rs) | 跨场景嵌套预制体复用、可视化节点树、脚本断点调试器与远程检查 |
| 渲染 | 桌面用 Jian 与 wgpu（Vulkan / Metal / DX12），Web/小游戏用 [Canvas 与 WebGL2/WebGL1](../native/mini/player.js)；支持 `g.postfx` GPU 图层后处理（`blur` / `backdropBlur` / `glass` 玻璃折射 + `vignette` / `bloom` / `crt` / `chromatic` / `grade` / `shockwave` / `shake`）与单次 FFI 极速批量绘制 `g.rects` / `g.circles` | 同镜头色彩自动回归、可编程多通道自定义渲染管线与 GPU 时间线分析器 |
| 2D 画面 | [精灵、路径、渐变、单次批量圆角矩形/圆形](../src/program_ui.rs)（`g.rects` / `g.circles`）、GPU `g.postfx` 后处理与硬件 GPU `g.shader` 片元着色器 | 2D 动态光影与遮挡器、可视化粒子编辑器、2D 骨骼蒙皮 |
| 2D 工具 | 图片引用与角色绑定、Godot 2D 场景导入、`F2` 可视化关卡编辑器（点选/拖动/复制/吸附/撤销）与脚本物理体 | 可视化瓦片集自动连砖（Auto-Tile）与复杂多边形碰撞轮廓编辑 |
| 2D 物理 | [确定性 2D 刚体世界](physics-and-nav.md#2d-刚体物理-gphys2d)（`g.phys2d`：圆 / OBB / 胶囊 / 多边形、Sequential Impulse + Warm-Starting、距离与旋转关节、CCD 防穿墙、传感器、碰撞层掩码、射线、重叠查询与 `moveAndSlide`，桌面 Rust 与 Web/微信纯 JS 对等） | 复杂凹多边形自动凸分解、可视化物理线框调试叠层 |
| 3D 画面 | [透视与正交相机、光照、雾、方向光阴影、6-平面视锥剔除与距离 LOD (`g.lod`)](../src/space.rs)、`g.material` PBR 光学覆写（metallic / roughness / emission / opacity / clearcoat / sheen / anisotropy / 5 种光学模型）、glTF/GLB 贴图与骨骼蒙皮实时渲染 | 场景级实时全局光照（GI）、体积雾与硬件遮挡查询 |
| 3D 工具 | OP Studio 部件编辑、GLB/glTF 完整导入（贴图 + PBR + 骨骼）、[Godot 4.x 场景与 Trimesh 导入](godot-import.md)、`F2` 3D 水平面拾取/拖拽/撤销关卡编辑器 | 复杂多节点材质球预览器与大世界分块流式场景编辑器 |
| 3D 物理 | [确定性 3D 刚体、BVH Trimesh 与角色控制器](physics-and-nav.md#3d-刚体与角色控制器-gphys3d)（`g.phys3d`：球 / OBB / 胶囊 / 平面 / 高度场 / **BVH 加速任意凹面三角网格 `trimesh`**、开放寻址扁平宽相、扫掠 CCD、距离关节、射线与球扫掠、斜坡角度限制与自动爬台阶 `moveAndSlide`，桌面与 Web/微信对等） | 布娃娃关节约束链与四轮车辆悬架物理模型 |
| 着色器 | Jian 内建管线、[WebGL2/1 着色器](../native/mini/scene.js)、`g.material` PBR 参数覆写与[硬件 GPU 片元着色器](physics-and-nav.md#材质gpu-后处理硬件着色器与极速批量绘制-gmaterial--gpostfx--gshader--grects)（`g.shader.define` 含 `noise`/`fbm`/`sdCircle`/`sdBox` + 多语句 `g.shader.defineCode` 支持变量/分支/有界循环，经 Jian Naga 静态审计直编译到 Vulkan/Metal/DX12 与 WebGL2，微信自动回退零 `eval` 纯 JS） | 自定义顶点着色器/计算着色器（Compute Shader）与可视化节点连线着色器编辑器 |
| 脚本 | [QuickJS](../src/program.rs)（ES2020）与统一零依赖桥接（音频/存档/动画/物理/导航/材质/GPU 后处理/着色器/手柄/UI/关卡/Profiler/回滚网络/XR），支持 [Godot 工程导入与 GDScript → JS 自动转译](godot-import.md) | 交互式脚本断点调试器、原生 C/Rust 动态插件 API 与 C# 脚本自动转译 |
| 音频 | [跨平台 48 kHz 音频引擎](audio-and-save.md#跨平台音频-gsfx--gbgm--gaudio)（`g.sfx` / `g.bgm` / `g.bgmStop` / `g.audio.*`：32 声道混音、16 种程序化音效预设、自定义合成器、程序化 BGM、RIFF WAV 解码、3D 空间衰减与声像、master/sfx/bgm/ui 总线；macOS `AudioToolbox` / Windows `winmm` / Linux `libasound` / Web & 微信 Web Audio API） | Ogg/MP3 流式解码、混响/均衡器实时 DSP 效果链 |
| 导入 | [GLB / glTF 2.0 完整导入](../src/imported.rs)（保留贴图、PBR 参数与骨骼动画，桌面与 Web/微信双端导出）、图片、`.op`、WAV 音频、[Godot 4.x 工程、`.tscn`/`.tres`、`ConcavePolygonShape3D` 与 `.gd` 自动转译](godot-import.md) | 增量热重导入、资源依赖图修复、FBX/USD 格式直接支持 |
| 输入 | 键盘、指针、[手机虚拟摇杆与多指按键](phone-playtest.md)、陀螺仪 `i.pose`、[**零依赖原生手柄与双马达震动**](../src/gamepad.rs)（Windows XInput / Linux `/dev/input/js` / Web Gamepad API，`i.pads`）与**可重映射动作表**（`g.input.{bind,unbind,bindings,rumble}` + `i.action`/`i.actionHit`/`i.axis`） | macOS 原生 IOKit/GCController 手柄直连（Web 端已支持标准 Gamepad API）与手势宏录制 |
| 导航 | [运行时寻路、流场与群体避障](physics-and-nav.md#导航流场与群体避障-gnav)（`g.nav`：2D 加权 A* + 视线平滑、3D 凸多边形 NavMesh A* + Funnel 拉直、Dijkstra 全局流场、空间哈希 ORCA 群体避障，桌面与 Web/微信对等） | 3D 运行时动态重新烘焙 NavMesh、跨层跳跃链接（Off-Mesh Link） |
| 网络 | [多人联机、房间隔离与内置确定性回滚网络](physics-and-nav.md#多人联机房间隔离与内置确定性回滚网络-gnet--gnetrollback)（`g.net`：纯 Rust RFC 6455 WebSocket + `?room=CODE` 房间隔离 + `g.net.ping()` RTT/抖动遥测 + **内置确定性 Rollback Netcode `g.net.rollback`**，桌面/Web/微信三端对等；Godot 4 未内置回滚框架） | 公网中继自动打洞（STUN/TURN）与高丢包大房间压测 |
| 国际化 | [编辑器 18 种语言](languages.md)，新示例与提示跟随语言 | 游戏内多语言文本表、复数规则与 RTL 双向排版 |
| 窗口与系统 | [桌面窗口、剪贴板和快捷键](../src/desktop.rs)（含 `F2` 关卡编辑与 `F3` Profiler 快捷键） | 游戏多窗口、多屏切换、输入法与高分屏缩放回归 |
| 移动端 | 微信/抖音/小红书/TapTap 小游戏、离线 Web、Android/iOS 原生导出、触控手势与 `i.pose` 陀螺仪 | 脚本项目原生移动包打包、真机长时功耗与后台音频恢复测试 |
| XR | [动态 OpenXR 1.0 / WebXR 6DoF 与双目立体视口](physics-and-nav.md#动态-openxr-10--webxr-6dof-与双目立体视口-gxr--ixr--ipose)（`g.xr.{info,enter,exit,stereo,off}` + `i.xr.{head,hands}` + `i.pose`，零编译依赖动态探测 `openxr_loader` / `navigator.xr`，无头显自动降级双目立体） | 头显商店专属原生 APK/OpenXR 立体渲染循环打包 |
| GUI 系统 | Jian UI 编辑器组件 + [**声明式玩家 UI 布局系统 `g.ui`**](../src/game_bridge.js)（`begin`/`row`/`col`/`label`/`bar`/`button`/`slider`/`end`，`dark`/`glass`/`light`/`retro` 四主题、GPU 背景模糊、键盘与手柄焦点导航，桌面/Web/微信三端一致） | 多行富文本输入框、无障碍屏幕阅读器与复杂拖拽列表控件 |
| 动画 | [状态机、缓动、关键帧轨道与骨骼回放](audio-and-save.md#动画状态机缓动与骨骼回放-ganim--gmodel)（`g.anim.machine` 含交叉淡入与事件回调、`g.anim.tween` 14 种缓动、`g.anim.track`、`g.model(..., anim)` 骨骼蒙皮与[内置人形步态](movement.md)） | 可视化时间轴动画编辑器、跨骨架动画重定向（Retargeting） |
| 文件格式 | JSON 计划、独立 `level.json` 关卡数据、[版本化存档槽位](audio-and-save.md#版本化存档-gsave)（`g.save`：16 槽位 × 256 KiB、桌面原子落盘 / Web `localStorage` / 微信 `wx.setStorageSync`）、[草稿备份](try-changes.md) | 加密二进制存档包、自动跨版本迁移脚本 |
| 其他 | [CLI 与 16 个 MCP 工具](../src/api.rs)（含 `op-nova level` 与 `game` `op="level"`）、模型调度、离线回放、[`F3` 实时 Profiler (`g.prof`)](../src/program_ui.rs) 与双平台性能基准 | 第三方原生扩展生命周期与自动化云端回归仪表盘 |

---

## 实测对比：OP Nova vs Godot 4.7.2

所有对照测试均与官方 **Godot `4.7.2.stable.official.ed1daf0bf`** 在同一硬件上交替 3 轮（先预热、轮换先手、取中位数）并核对末帧坐标 / 命中距离校验和：

### 1. 3D 刚体物理与万面 Trimesh BVH（Wave 2 新增实测）

- **500 动态 3D 球体碰撞（180 步 @ 60 Hz）**：OP Nova 使用 `2 substeps × 4 SI iterations` + 扁平开放寻址空间哈希宽相；Godot 使用 `--headless --fixed-fps 60` 并显式启用 `PhysicsServer3D.set_active(true)`。OP Nova 末帧校验和在 ARM64 macOS 与 x86_64 Windows 间**逐位完全一致（`0.44732701778411865`）**。
- **10,082 三角面地形 Trimesh BVH 构建 + 5,000 次垂直射线检测**：双方地形几何与 5,000 条射线完全一致，命中数均为 **5,000 / 5,000**，累计命中距离校验和在 **6 位有效数字内一致（`75021.03`）**。

| 测试项目 | Apple M2 Max (macOS ARM64) | Intel Ultra 9 285K + RTX 5080 (Win11 x64) |
| --- | --- | --- |
| **500 球 3D 物理**（180 步） | OP Nova **0.392 ms/tick** vs Godot 2.260 ms/tick → **5.76× 更快** | OP Nova **0.338 ms/tick** vs Godot 1.754 ms/tick → **5.19× 更快** |
| **10,082 面 Trimesh BVH 构建** | OP Nova **1.798 ms** vs Godot 8.438 ms → **4.69× 更快** | OP Nova **1.192 ms** vs Godot 8.885 ms → **7.46× 更快** |
| **5,000 次 Trimesh BVH 射线** | OP Nova **1.415 ms** (`0.283 µs/条`) vs Godot 7.758 ms → **5.48× 更快** | OP Nova **1.274 ms** (`0.255 µs/条`) vs Godot 7.176 ms → **5.63× 更快** |

复现命令：`cargo test --release --locked -- --ignored --nocapture bench_physics3d_and_trimesh`

### 2. 2D 刚体物理与 1,000 代理群体寻路（180 步 @ 60 Hz）

- OP Nova 2D 物理使用 `2 substeps × 6 SI iterations + Warm-Starting + CCD`；ORCA 包含 32×32 障碍墙流场构建与 1,000 代理空间哈希避障；Godot 分别使用 `PhysicsServer2D` 与空旷 `NavigationServer2D` RVO2。

| 测试项目 | Apple M2 Max (macOS ARM64) | Intel Ultra 9 285K + RTX 5080 (Win11 x64) |
| --- | --- | --- |
| **500 刚体 2D 物理**（180 步） | OP Nova **1.263 ms/tick** vs Godot 1.863 ms/tick → **1.48× 更快** | OP Nova **1.057 ms/tick** vs Godot 1.652 ms/tick → **1.56× 更快** |
| **1,000 代理 ORCA + 流场**（180 步） | OP Nova **0.817 ms/tick** vs Godot 1.579 ms/tick → **1.93× 更快** | OP Nova **0.632 ms/tick** vs Godot 1.259 ms/tick → **1.99× 更快** |

复现命令：`cargo test --release --locked -- --ignored --nocapture bench_physics_and_crowd`

### 3. 脚本绘制准备、2D/3D GPU 渲染吞吐、冷启动与导出体积

| 指标 | OP Nova | Godot 4.7.2 | 相对 Godot |
| --- | ---: | ---: | ---: |
| **1,024 动态矩形脚本绘制准备**（M2 Max，1,200 帧） | **`g.rects` 0.0336 ms/帧**（逐条 `g.rect` 0.168 ms） | `RenderingServer.canvas_item_add_rect` 0.0848 ms/帧 | **2.53× 更快** |
| **2D 1,024 动态矩形离屏读回**（M2 Pro Metal 4× MSAA，14,400 帧，详见 [benchmarks/field](../benchmarks/field/README.md)） | **1,027.4 FPS**（RSS `45.6 MiB`） | 533.5 FPS（RSS `340.6 MiB`） | **1.93× 更快 · RSS 1/7.5** |
| **《第七泊位》3D 异步纯渲染**（RTX 5080 Vulkan 1080p 4× MSAA，224 万面） | **1,318.2 FPS**（4K 4× MSAA `1,533.7 FPS`） | 762.1 FPS | **1.73× 更快** |
| **《第七泊位》3D 1080p 全读回**（RTX 5080 Vulkan 4× MSAA） | **633.0 FPS** | 138.6 FPS | **4.57× 更快** |
| **进程冷启动**（M2 Max，3 轮中位数） | **8.7 ms** | 553.8 ms | **63.6× 更快** |
| **完整 3D 示例离线 Web ZIP**（含 Wave 1+2 全部引擎子系统） | **313.6 KiB**（解压 `668.9 KiB`） | ~7–12 MiB（解压 ~25–40 MiB WASM） | **~25×–40× 更小** |
| **完整 3D 示例微信小游戏主包**（含 Wave 1+2 全部引擎子系统） | **313.0 KiB ZIP**（占 4 MiB 上限 7.6%） | 超过微信 4 MiB 主包上限 | 零裁剪直出 |

游戏脚本、引擎子系统、资源格式和平台适配归 Nova；底层 GPU 绘制与控件归 [Jian UI](https://github.com/ZSeven-W/jian)；模型编辑归 [OP Studio](https://github.com/ZSeven-W/op-studio)。
