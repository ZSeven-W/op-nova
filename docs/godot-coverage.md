# 与 Godot 的能力对照

目标是让创作者能够完成同一项制作任务。这里沿用 [Godot 官方功能列表](https://docs.godotengine.org/en/stable/about/list_of_features.html)的 24 个大类，按 Nova 当前 `main` 源码实际可调用并经过自动化测试的功能整理。各类下仍有细分能力，不能用行数算覆盖率；代码入口说明当前范围，最后一列保留尚待完成或验证的真实边界。

**如果你今天要做第一款游戏**，可以从[四个可编辑示例](first-game.md)开始，或者写下想法，让模型生成带音效、物理、寻路和存档的游戏脚本。**如果你已有 Godot 4.x 工程**，可以直接用 [`op-nova import-godot`](godot-import.md) 或 MCP `import` 工具迁移场景、变换、PBR 材质、模型、物理体与音频，并查看自动生成的迁移报告。

| 领域 | Nova 当前入口与范围 | 仍需补齐的代表任务 |
| --- | --- | --- |
| 平台 | [导出](exports.md)支持本机桌面（macOS / Windows / Linux）、离线 Web、Android、iOS 及[小游戏平台](game-platforms.md)（微信 / 抖音 / 小红书 / B 站 / TapTap / YouTube Playables 等） | 同一脚本工程打原生 Android/iOS 包时的真机手柄与后台功耗长测 |
| 编辑器 | [游戏设计](../src/design_ui.rs)、可调参数、[原版与草稿试改](try-changes.md)、[手机试玩和标记回看](phone-playtest.md) | 跨场景复用、可视化节点树、实例覆盖、脚本断点和远程检查 |
| 渲染 | 桌面用 Jian 与 wgpu（Vulkan / Metal / DX12），Web/小游戏用 [Canvas 与 WebGL2/WebGL1](../native/mini/player.js)；支持 `g.postfx` 后处理（vignette / bloom / crt / chromatic / grade / shockwave / shake） | 同镜头色彩自动回归、可编程多通道管线与 GPU 时间线分析器 |
| 2D 画面 | [精灵、路径、渐变、批量圆角矩形](../src/program_ui.rs)、`g.postfx` 后处理与 `g.shader` 安全像素着色器 | 2D 动态光影与遮挡器、可视化粒子编辑器、2D 骨骼蒙皮 |
| 2D 工具 | 图片引用与角色绑定、Godot 2D 场景导入、脚本直接控制精灵与物理体 | 可视化瓦片集、地形自动连接、吸附与碰撞轮廓编辑器 |
| 2D 物理 | [确定性 2D 刚体世界](physics-and-nav.md#2d-刚体物理-gphys2d)（`g.phys2d`：圆 / OBB / 胶囊 / 多边形、Sequential Impulse + Warm-Starting、距离与旋转关节、CCD 防穿墙、传感器、碰撞层掩码、射线、重叠查询与 `moveAndSlide`，桌面 Rust 与 Web/微信纯 JS 对等） | 复杂多边形自动凸分解、可视化物理调试叠层 |
| 3D 画面 | [透视与正交相机、光照、雾、方向光阴影](../src/space.rs)、`g.material` PBR 光学覆写（metallic / roughness / emission / opacity / clearcoat / sheen / anisotropy / 5 种光学模型）、glTF/GLB 贴图与骨骼蒙皮实时渲染 | 场景级实时全局光照（GI）、体积雾、硬件遮挡剔除与自动 LOD |
| 3D 工具 | OP Studio 部件编辑、GLB/glTF 完整导入（贴图 + PBR + 骨骼）、[Godot 4.x 场景导入](godot-import.md)、屏幕水平面拾取 | 交互式 3D 关卡编辑器、材质球预览与网格自动碰撞体烘焙 |
| 3D 物理 | [确定性 3D 刚体与角色控制器](physics-and-nav.md#3d-刚体与角色控制器-gphys3d)（`g.phys3d`：球 / OBB / 胶囊 / 平面 / 高度场、扫掠 CCD、距离关节、射线与球扫掠、斜坡角度限制与自动爬台阶 `moveAndSlide`，桌面与 Web/微信对等） | 任意三角网格碰撞器（Trimesh）、布娃娃系统与车辆悬架约束 |
| 着色器 | Jian 内建管线、[WebGL2/1 着色器](../native/mini/scene.js)、`g.material` PBR 参数覆写与[安全便携用户着色器](physics-and-nav.md#材质后处理与用户着色器)（`g.shader.define` / `g.shader.draw`，有界 128 节点 AST、零循环/零 `eval`，支持桌面 GPU 与 Web/微信运行） | 自由编写完整顶点/片元 WGSL/GLSL、可视化节点着色器编辑器 |
| 脚本 | [QuickJS](../src/program.rs)（ES2020）与统一桥接（音频/存档/动画/物理/导航/材质/后处理/着色器/网络/XR），支持 [Godot 工程导入与迁移提示](godot-import.md) | 断点调试器、原生扩展插件机制、复杂 GDScript / C# 自动转译 |
| 音频 | [跨平台 48 kHz 音频引擎](audio-and-save.md#跨平台音频-gsfx--gbgm--gaudio)（`g.sfx` / `g.bgm` / `g.bgmStop` / `g.audio.*`：32 声道混音、16 种程序化音效预设、自定义合成器、程序化 BGM、RIFF WAV 解码、3D 空间衰减与声像、master/sfx/bgm/ui 总线；macOS `AudioToolbox` / Windows `winmm` / Linux `libasound` / Web & 微信 Web Audio API） | Ogg/MP3 流式解码、混响/均衡器实时效果链 |
| 导入 | [GLB / glTF 2.0 完整导入](../src/imported.rs)（保留贴图、PBR 参数与骨骼动画，桌面与 Web/微信双端导出）、图片、`.op`、WAV 音频、[Godot 4.x 工程与 `.tscn`/`.tres`](godot-import.md) | 增量重导入、资源依赖图修复、FBX/USD 格式直接支持 |
| 输入 | 键盘、指针、[手机虚拟摇杆与多指按键](phone-playtest.md)、移动端陀螺仪姿态 `i.pose` | 可重映射动作表、标准游戏手柄与震动反馈 |
| 导航 | [运行时寻路、流场与群体避障](physics-and-nav.md#导航流场与群体避障-gnav)（`g.nav`：2D 加权 A* + 视线平滑、3D 凸多边形 NavMesh A* + Funnel 拉直、Dijkstra 流场、空间哈希 ORCA 群体避障，桌面与 Web/微信对等） | 3D 运行时动态重新烘焙 NavMesh、跨层跳跃链接（Off-Mesh Link） |
| 网络 | [局域网多人同步](physics-and-nav.md#局域网多人同步-gnet)（`g.net`：纯 Rust RFC 6455 WebSocket 房主/客户端 + 局域网 HTTP 兜底，支持权威状态快照同步、加入/离开事件、广播/单播与重连） | 公网中继与 NAT 穿透、客户端预测/回滚框架、高丢包压测 |
| 国际化 | [编辑器 18 种语言](languages.md)，新示例与提示跟随语言 | 游戏内多语言文本表、复数规则与 RTL 双向排版 |
| 窗口与系统 | [桌面窗口、剪贴板和快捷键](../src/desktop.rs) | 游戏多窗口、多屏切换、输入法与高分屏缩放回归 |
| 移动端 | 微信/抖音/小红书/TapTap 小游戏、离线 Web、Android/iOS 原生导出、触控手势与 `i.pose` 陀螺仪 | 脚本项目原生移动包打包、真机长时功耗与后台音频恢复测试 |
| XR | [立体双目视口与陀螺仪](physics-and-nav.md#xr-立体视口与陀螺仪-gxr--ipose)（`g.xr.stereo(ipd)` 左右双目 3D 渲染 + `i.pose` 姿态输入，支持桌面与 WebGL2） | 原生 OpenXR C 运行时头显会话、6DoF 双手手柄跟踪与原生 VR 商店包 |
| GUI 系统 | Jian UI 提供编辑器组件，脚本可绘制自适应 HUD 与后处理 | 面向玩家的可视化 UI 布局树、键盘/手柄焦点导航与无障碍 |
| 动画 | [状态机、缓动、关键帧轨道与骨骼回放](audio-and-save.md#动画状态机缓动与骨骼回放-ganim--gmodel)（`g.anim.machine` 含交叉淡入与事件回调、`g.anim.tween` 14 种缓动、`g.anim.track`、`g.model(..., anim)` 骨骼蒙皮与[内置人形步态](movement.md)） | 可视化时间轴编辑器、跨骨架动画重定向（Retargeting） |
| 文件格式 | JSON 计划、[版本化存档槽位](audio-and-save.md#版本化存档-gsave)（`g.save`：16 槽位 × 256 KiB、桌面原子落盘 / Web `localStorage` / 微信 `wx.setStorageSync`）、[草稿备份](try-changes.md) | 加密二进制存档包、自动跨版本迁移脚本 |
| 其他 | [CLI 与 16 个 MCP 工具](../src/api.rs)、模型调度、离线回放与双平台性能基准 | 第三方扩展生命周期、可视化帧级 Profiler |

---

## 实测对比：OP Nova vs Godot 4.7.2

所有对照测试均与官方 **Godot `4.7.2.stable.official.ed1daf0bf`** 在同一硬件上交替 3 轮（先预热、轮换先手、取中位数）并核对末帧坐标/像素校验和：

### 1. 物理引擎（500 动态刚体碰撞堆叠，180 步 @ 60 Hz）

- OP Nova 使用 `2 substeps × 6 SI iterations + Warm-Starting + CCD`；Godot 使用 `--headless --fixed-fps 60` 并显式启用 `PhysicsServer2D.set_active(true)`（1:1 物理与主循环步进，无真实时钟休眠）。

| 主机 | OP Nova 中位数 | Godot 4.7.2 中位数 | 相对 Godot | 复现命令 |
| --- | ---: | ---: | ---: | --- |
| Apple M2 Max (macOS ARM64) | **1.263 ms/tick** (`791.6 ticks/s`) | 1.863 ms/tick (`536.6 ticks/s`) | **1.48× 更快** | `cargo test --release --locked -- --ignored --nocapture bench_physics_and_crowd` |
| Intel Ultra 9 285K + RTX 5080 (Win11 x64) | **1.057 ms/tick** (`946.5 ticks/s`) | 1.652 ms/tick (`605.2 ticks/s`) | **1.56× 更快** | 同算法独立 release 构建 |

### 2. 群体寻路与避障（1,000 代理 ORCA / RVO2，180 步 @ 60 Hz）

- OP Nova 包含 32×32 障碍墙流场构建与 1,000 代理空间哈希 ORCA 步进；Godot 使用 `NavigationServer2D` RVO2 1,000 代理无障碍空旷场景。

| 主机 | OP Nova 中位数 | Godot 4.7.2 中位数 | 相对 Godot |
| --- | ---: | ---: | ---: |
| Apple M2 Max (macOS ARM64) | **0.817 ms/tick** (`1,223.8 ticks/s`) | 1.579 ms/tick (`633.5 ticks/s`) | **1.93× 更快** |
| Intel Ultra 9 285K + RTX 5080 (Win11 x64) | **0.632 ms/tick** (`1,583.2 ticks/s`) | 1.259 ms/tick (`794.3 ticks/s`) | **1.99× 更快** |

### 3. 2D 离屏吞吐、冷启动与 3D 导出体积

| 指标 | OP Nova | Godot 4.7.2 | 相对 Godot |
| --- | ---: | ---: | ---: |
| **2D 1,024 动态矩形离屏读回**（M2 Pro Metal 4× MSAA，14,400 帧，详见 [benchmarks/field](../benchmarks/field/README.md)） | **1,027.4 FPS**（RSS `45.6 MiB`） | 533.5 FPS（RSS `340.6 MiB`） | **1.93× 更快 · RSS 1/7.5** |
| **进程冷启动**（M2 Max，3 轮中位数） | **8.7 ms** | 553.8 ms | **63.6× 更快** |
| **完整 3D 示例离线 Web ZIP**（含音频/物理/导航/WebGL2 阴影） | **308 KiB**（解压 `639 KiB`） | ~7–12 MiB（解压 ~25–40 MiB WASM） | **~25×–40× 更小** |
| **完整 3D 示例微信小游戏主包** | **307 KiB ZIP**（占 4 MiB 上限 7.5%） | 超过微信 4 MiB 主包上限 | 零裁剪直出 |

> 另见上游 [Jian UI](https://github.com/ZSeven-W/jian) 的《第七泊位》224 万面 3D 同轨迹实测（RTX 5080 Vulkan 1080p 4× MSAA）：优化后异步纯渲染 **`1,318.2 FPS`** vs Godot `762.1 FPS`（**`1.73×`**），全读回 **`633.0 FPS`** vs Godot `138.6 FPS`（**`4.57×`**），且与优化前逐像素 `max_diff = 0`。

游戏脚本、引擎子系统、资源格式和平台适配归 Nova；底层 GPU 绘制与控件归 [Jian UI](https://github.com/ZSeven-W/jian)；模型编辑归 [OP Studio](https://github.com/ZSeven-W/op-studio)。
