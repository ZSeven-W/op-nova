<p align="center"><img src="assets/nova.png" alt="OP Nova" width="104"></p>
<h1 align="center">OP Nova · 星启</h1>
<p align="center">面向 2D 和 3D 游戏的 AI 原生游戏引擎。和 AI 在同一个项目里设计玩法、制作素材、试玩和打包。</p>

<p align="center">
  <a href="https://github.com/ZSeven-W/op-nova/releases/tag/v0.3.2">下载 v0.3.2</a> ·
  <a href="README.en.md">English</a> ·
  <a href="examples/orbital-defense">示例工程</a> ·
  <a href="docs/scheduling.md">模型调度</a> ·
  <a href="ROADMAP.md">路线图</a> ·
  <a href="LICENSE">MIT</a>
</p>

<p align="center">
  <a href="https://github.com/ZSeven-W/op-nova/actions/workflows/ci.yml"><img alt="Build and test" src="https://github.com/ZSeven-W/op-nova/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/ZSeven-W/op-nova/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/ZSeven-W/op-nova?color=8054ed"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-29aa92"></a>
</p>

![在引擎内试玩《星潮突围》](docs/screenshots/survival.jpg)

**v0.3.2 支持从设计到小游戏发布。** 写下玩家要做的事、世界规则与胜负条件，Nova 会设计操作、交互和关卡逻辑。你可以直接按 F5 试玩，再让 AI 补齐场景和角色。现有回合制项目和内置示例仍可打开。

可视化编辑器、CLI 和 16 个 MCP 工具读写同一项目。可以为策划、生图、建模和战斗脚本[分别指定模型](docs/scheduling.md)。

引擎用 Rust 编写。[Jian UI](https://github.com/ZSeven-W/jian) 提供编辑器界面和 3D 视口，[OP Studio](https://github.com/ZSeven-W/op-studio) 提供模型编辑与导出能力。

**先玩再改**　打开空项目，点「试玩并修改」。不用登录或配置模型。按 Esc 退出，调速度、目标数量和生命值，再按 F5 试一局。写入自己的创意或粘贴参考后，按钮会切回「AI 生成游戏」。[第一款游戏](docs/first-game.md) · [性能实测](benchmarks/field/README.md) · [与 Godot 的能力差距](docs/godot-coverage.md)

**切换语言**　在启动页或项目菜单中打开「语言」。从 v0.3.0 开始，编辑器提供 18 种界面语言和「跟随系统」。切换会保存到本机，新建示例、内置 AI 输出指令和导出界面跟随所选语言。已有项目的文字、脚本和文件名保持原样。

[查看语言列表与命令行用法](docs/languages.md) · [小游戏平台接入指南](docs/game-platforms.md)

**在线试玩**　[莲光锦游](https://zseven-w.github.io/op-nova/koi/) · [四款游戏的 2D 与 3D 版本](https://zseven-w.github.io/op-nova/) · [桌面帧耗时实测](https://zseven-w.github.io/op-nova/#metrics)

## 下载 OP Nova 0.3.2

| 电脑 | 编辑器本体 | 怎么启动 |
| --- | --- | --- |
| macOS 14+ · Apple 芯片 | [Mac ZIP](https://github.com/ZSeven-W/op-nova/releases/download/v0.3.2/OP-Nova-v0.3.2-macOS-arm64.zip) | 解压，把 OP Nova.app 拖到「应用程序」 |
| Windows 10/11 · x64 | [Windows ZIP](https://github.com/ZSeven-W/op-nova/releases/download/v0.3.2/OP-Nova-v0.3.2-Windows-x64.zip) | 完整解压，保留 Resources 文件夹，双击 OP Nova.exe |
| Linux · x86-64 | [Linux tar.gz](https://github.com/ZSeven-W/op-nova/releases/download/v0.3.2/OP-Nova-v0.3.2-Linux-x64.tar.gz) | 在图形桌面解压，进入 op-nova 文件夹运行 ./op-nova |

[版本说明](docs/release-notes.md) · [构建源码](https://github.com/ZSeven-W/op-nova/releases/download/v0.3.2/OP-Nova-v0.3.2-source.tar.gz) · [SHA-256 校验文件](https://github.com/ZSeven-W/op-nova/releases/download/v0.3.2/SHA256SUMS)

Mac 版采用临时签名，未经 Apple 公证。Windows 版未签名。Linux 版以 Ubuntu 24.04 为构建环境，需要 Vulkan 或 OpenGL 驱动和中文字体。文件对话框使用 zenity，打开文件依赖 xdg-utils，剪贴板使用 wl-clipboard 或 xclip。

## 在引擎里试玩《星潮突围》

点首页的「星潮突围」，或在项目菜单里选「试玩 · 星潮突围」。驾驶战机冲出包围，收集绿色晶体升级。武器会自动瞄准附近敌人，机头跟随移动方向。

| 操作 | 按键 |
| --- | --- |
| 移动 | WASD、方向键或按住鼠标左键拖动 |
| 相位冲刺 | 空格，可撞击敌人并清除附近弹幕 |
| 升级 | 按 1、2、3 或点击技能卡，选择时战斗暂停 |
| 暂停、重开、退出 | P、R、Esc |
| 演示与接管 | F8 开始自动演示，按方向键或点击「手动接管」接手 |
| 编辑本局 | Tab 或右上角齿轮，调节飞行速度、敌群密度和首领出现时间 |

![实时升级三选一](docs/screenshots/upgrades.jpg)

点击「保存并重新开始」把参数保存在当前项目的 `survival.json`。点「打包本机游戏」即可生成当前桌面系统的独立游戏。实时示例使用独立运行时，下方跨平台导出表适用于回合制项目和素材浏览器。

## 在引擎里试玩《轨道防线》

![轨道防线的 3D 战斗编辑器](docs/screenshots/battle.png)


1. 首页选 **2D** 或 **3D**，打开左上角项目菜单，选「打开示例 · 轨道防线」。每次创建独立副本，原项目保持不变。无需模型账号。
2. 按 **F8** 或点击「演示」进入沉浸回放。引擎实时计算通关路线，依次迎战巡弋哨兵、干扰者和赤曜母舰。原始关卡在第 11 回合获胜，还剩 33 点生命。
3. 用 **1、2、3** 接管战斗，选择脉冲射击、折光护盾或星核过载。按 **Esc** 回编辑器，**Tab** 切换沉浸试玩。修改技能后再次演示，回放会使用新的战斗规则。
4. 在「3D」里调整母舰的装甲和炮口，或在「战斗」里替换背景。点「通关测试与画面验收」导出关键画面。确认后点「应用脚本」和「打包应用」。

![引擎内的赤曜母舰战斗](docs/screenshots/replay.jpg)

想录一段演示视频，可以直接录制 F8 回放，也可以用 [录制脚本](scripts/record-demo.py) 从引擎导出 1080p、30 fps 的 MP4。默认录制《星潮突围》。指定 `--demo orbital` 则展示制作清单、可编辑的 3D 飞行器、2D 与 3D 战场和完整通关过程。脚本需要 Python 3 和 FFmpeg。

```sh
python3 scripts/record-demo.py --binary "out/OP Nova.app/Contents/MacOS/op-nova" --output star.mp4
```

[游戏设定](examples/orbital-defense/game.md) · [战斗脚本](examples/orbital-defense/battle.json) · [通关记录](examples/orbital-defense/solution.json)。测试和验收流程参考了 [Ember Forge](https://github.com/Kayshen-X/ember-forge-codex)。

### 从 OP Forge 升级

安装 **OP Nova.app** 后直接打开即可。若尚未创建同名的新项目目录或配置目录，星启会分别沿用旧项目和模型设置，原文件保留在原位。自选项目仍可从项目菜单打开。已接入外部 MCP 客户端的用户，请在「开发者工具」重新复制配置，更新应用路径。

## 从游戏设定开始

![游戏设计首页](docs/screenshots/design.png)

1. 保持默认的 **自动**，写下一句话或粘贴参考图、视频，再点 **AI 生成游戏**。例如“护送商队穿越虫潮，每次过关都能改变路线和能力”。策划工具负责设计玩法、操作、胜负条件及美术任务。界面无需选择玩法类别。
2. 点击顶部 **▷ F5** 或按 **F5** 试玩当前项目。**P** 暂停，**Esc** 返回。命令行可运行 `op-nova --project 项目目录 play`。
3. 点 **生成美术** 预览任务和工具。确认开始后按角色绑定生成结果。独立任务支持 1–5 路并行，同一个工具也可以同时生成多项。每次调用可能使用服务额度。
4. 脚本项目支持本机桌面和离线 Web 打包，也能从「打包 → 小游戏发布」生成平台包。原有回合关卡请先在战斗页点击「应用脚本」，再使用下方跨端导出功能。

项目的 `plan.json` 保存玩法和制作清单。脚本在 QuickJS 中运行，使用引擎提供的输入、绘图和结算接口。仅运行可信项目。设计变更后，旧脚本和示例关卡不会自动代替缺失的玩法。

### 试改已有游戏

**开发版 `main`，v0.3.2 安装包尚未包含。** 打开《深海回声》，点「试改」，告诉 AI “每个浮标多给我两秒，通关救到 4 个就够了”。切换原版和草稿，按 F5 各玩一局。满意后点「采纳修改」，也可以先[导出草稿给朋友试玩](docs/try-changes.md)。

### 在手机上试一局

**开发版功能。** 点 F5 旁的手机图标，同一 Wi-Fi 下扫码即可试玩。朋友可以发截图或 6 秒游戏回放，直接标出问题。你可以在 Nova 里逐帧看、保存离线记录，再把文字和坐标带入试改。画面不会发给 AI。[手机试玩与触控设置](docs/phone-playtest.md)

### 开发版核心引擎能力（v0.3.2 之后的 `main`）

除上述试改与手机试玩外，`main` 分支已补齐以下跨平台（桌面 Rust + 离线 Web + 微信小游戏）引擎子系统，零新增外部 Cargo 依赖：

- **音频 DSP、压缩音频、存档、动画与完整 3D 模型**：内置 48 kHz 立体声混音器、3D 空间音效与每总线实时 DSP 效果链（`g.audio.effect` 低通/高通/过载/乒乓延迟/Schroeder 混响）、纯 Rust PCM/Float/4-bit IMA-ADPCM WAV + macOS `ExtAudioFile` MP3/M4A/AAC/FLAC 与 Web/微信 MP3/OGG/AAC 解码、16 槽位版本化存档（`g.save`）、动画状态机/缓动/关键帧轨道（`g.anim`），以及完整保留贴图、PBR 与骨骼蒙皮动画的 GLB/glTF 渲染。见[音频、存档与动画指南](docs/audio-and-save.md)。
- **2D/3D 刚体物理（角动力学/休眠岛/多关节）、粒子、TileMap 与运行时导航**：确定性 2D/3D 刚体物理（`g.phys2d` / `g.phys3d`，含完整 3D 转动惯量/力矩、休眠岛、Ball/Hinge/Spring/Distance 关节、CCD、高度场、BVH 加速任意三角网格 `trimesh` 碰撞器与自动爬台阶）、原生 2D/3D 粒子引擎（`g.particles`，16,384 活粒子零 JS 分配直出 GPU 批量）、内置 2D 瓦片地图（`g.tilemap` 含 `bakePhysics` 自动合并静态碰撞盒），以及 2D A*、3D NavMesh、流场与 ORCA 群体避障（`g.nav`）。
- **3D 多光源/天空盒 IBL/ACES、表面特效、GPU 着色器与极速绘制**：升级至 Jian 融合单通多光源渲染器，支持最多 8 盏 `g.pointLight` / `g.spotLight`、程序化天空盒 + PBR IBL（`g.sky`）、ACES Filmic HDR（`g.tonemap`）、`g.material` 3D 表面动态预设（`water`/`foliage`/`dissolve`/`toon`/`hologram`）、`g.postfx` GPU 模糊/玻璃折射后处理、`g.shader.define` / `g.shader.defineCode` 硬件 GPU 片元着色器、直通 QuickJS C 回调极速 `g.rect` 及批量绘制 `g.rects` / `g.circles` / `g.sprites` / `g.boxes` / `g.spheres`。
- **全平台原生手柄、声明式 UI、F2 操纵杆关卡编辑器、Profiler、回滚联机与 OpenXR/WebXR**：零依赖 macOS `IOKit` HID / Windows XInput + 震动 / Linux `/dev/input/js` / Web 手柄与可重映射动作（`g.input` / `i.pads`）、声明式玩家 UI（`g.ui`）、`F2` 共享可视化关卡编辑器（`W`/`E`/`R` 操纵杆、属性检视器、父子层级、预制体与 64 步 Undo/Redo）、`F3` 实时 Profiler（`g.prof`）、带房间隔离和**内置确定性回滚网络**的多人同步（`g.net` / `g.net.rollback`），以及动态 OpenXR 1.0 / WebXR 6DoF 与双目立体（`g.xr` / `i.xr` / `i.pose`）。见[物理、导航与扩展能力指南](docs/physics-and-nav.md)。
- **Godot 4.x 工程导入与 GDScript 自动转译**：支持通过 `op-nova import-godot <目录>` 或 MCP `import` 自动迁移 Godot 4.x 场景树、PBR 材质、模型、`ConcavePolygonShape3D` BVH 碰撞体、物理体与音频，自动将 `.gd` 脚本转译为 OP Nova ES2020 JS（`godot-transpiled/*.js`）并输出迁移报告。见[Godot 工程导入指南](docs/godot-import.md)与[能力对照与双平台实测](docs/godot-coverage.md)。

### 用参考画面开始

在创意框中用 **Cmd+V** 或 **Ctrl+V** 粘贴图片、复制的视频文件，也可以直接拖入。支持 PNG、JPEG、WebP、MP4、MOV、M4V、WebM、MKV 和 AVI。最多添加 4 项，单张图片最多 64 MiB，单个视频最多 1 GiB。点击缩略图可预览，点 × 仅移除项目里的参考副本。

参考资料保存在项目的 `.forge/references`。点击生成后，支持图片输入的策划工具会收到处理过的图片，每段视频最多提供四个按时间排序的画面。原始视频、音频和参考目录不随游戏打包。macOS 优先使用系统视频解码，其他平台和系统解码不支持的格式需要安装 FFmpeg 与 ffprobe。

默认由 Nova 依据创意选择 2D 或 3D，支持横屏和竖屏。3D 项目可使用相机、灯光、雾、深度测试和同场模型。手动切换只在需要限制维度时使用。参考图中看不到的规则需要推断，请在试玩时验证。

### 角色运动

让角色边走边射，Nova 可用[内置人形动作](docs/movement.md)分别驱动脚步、转身、瞄准和后坐。脚本通过 `g.actor` 提供角色位置和地面相对速度。

从 v0.3.1 开始，脚本可以直接绘制圆柱、圆锥、立体圆环和空心 HUD 边框。用 [g.unprojectY](docs/geometry.md) 把触摸或鼠标位置映射到世界中的水平面。支持 WebGL2 和深度缓冲的导出游戏会自动显示方向光软阴影。

### 软件更新

在项目菜单选择 **软件更新**。完整安装的桌面编辑器默认在启动时检查 GitHub 正式版，可选择下载并重启，也可开启 **退出时自动升级**。安装前校验 SHA-256 和候选版本。需系统 curl、网络和安装目录的写权限。0.1.x 用户需先手动安装本版。

| 工作区 | 可以做什么 |
| --- | --- |
| [制作队列](docs/screenshots/queue.png) | 预览模型分工，勾选需要的任务，并行生成素材，再合并战斗要求 |
| [2D 战斗](docs/screenshots/sprites.png) | 给玩家和各波敌人绑定精灵图，替换战场背景 |
| [3D 素材](docs/screenshots/model.png) | 点选 OP 部件，修改位置、旋转、尺寸和颜色，导出 GLB |
| 战斗脚本 | 配置三项技能、1 到 5 波敌人和最多 40 回合，直接试玩或编辑 JSON |
| 画面验收 | 在 1100 × 704 和 1600 × 900 两种窗口取帧，导出评审意见及回放记录 |

引擎会校验 AI 生成的战斗脚本。只有你点击「应用脚本」，草稿才会写入正式关卡 `battle.json`。

### 导入模型

拖入 PNG、JPEG、WebP、带有原生 3D 图层的 .op、GLB 或自包含 glTF 2.0。单个文件最多 64 MiB，外部模型最多 150 万个三角面。使用 Tripo 等工具时，先把结果保存到本地，再拖入工坊或通过 MCP 的 `import` 工具导入。

工坊从 .op 提取第一个 3D 图层。外部 GLB/glTF 2.0 模型保留原文件，在桌面端与 Web/微信导出中完整保留 UV、贴图、PBR 材质参数与骨骼蒙皮动画（通过 `g.model(..., anim)` 播放剪辑），暂不转换为可编辑 OP 部件。请使用内嵌资源和未压缩网格。

### 选择模型与工具

**配置 AI**　在空白项目点「配置 AI」，跟随[两步引导](docs/scheduling.md)检查本机工具并确认分工。完成后回到原草稿，再点生成才会提交任务。

在已有项目点「模型调度」，或按 **Cmd / Ctrl + 逗号**。工坊可以识别本机的 Codex、Claude Code、Antigravity、DSH、OpenCode、Grok Build 和已启用的 ACP 工具。外部 CLI、登录状态和平台 SDK 需自行准备。Google Flow 使用网页生成，再手动导入。

自动补位可能把游戏设定、任务和参考素材交给不同服务并使用其额度。可以停用服务，或关闭某类任务的自动补位，仅使用指定清单。详见[调度规则与接入方式](docs/scheduling.md)。

## 导出回合关卡与素材作品集

选「应用脚本」，再点击右上角「打包应用」。三端编辑器都能打包 Windows、Linux、Android、Web 和微信小程序。Mac 版另有三种 Apple 目标。窗口中显示目标平台、运行要求和文件格式。每次构建生成独立的 `Builds/<目标>-<编号>/` 目录，包含产物和 `build.json`。

<p align="center">
  <img src="docs/screenshots/export-menu.png" width="69%" alt="Mac 编辑器的八个打包选项">
  <img src="docs/screenshots/web-mobile.png" width="20%" alt="2D Web 手机布局">
</p>

- **Windows** 使用内置 Win32 播放器，素材和关卡数据在同一个 x64 EXE 内。
- **Linux** 生成包含原生 x86-64 程序的 Linux.zip，解压后执行 `./Game`，需要 GTK 3。
- **Web** 生成离线文件夹和 ZIP。把文件夹上传到静态服务器即可部署。3D 模型使用 WebGL 渲染。
- **微信小程序** 生成原生 WXML、WXSS、JavaScript 和 WebGL 画布工程。工坊复用网格，压缩图片，并检查单包数据预算。导入、测试和提交由开发者完成。

### 小游戏发布

**v0.3.2 新增 5 个创作入口。** 用当前项目生成 YouTube Playables Builder、Google Playground、Unity Spark、Roblox Build 和 Meta Horizon 所需的创意、试玩图和素材。YouTube 另有带 SDK 的网页包，Quest 支持窗口版 PWA。在 Roblox Studio 中已有 Place 的开发者可单独保存未发布版本。导出后需在相应平台完成导入和审核。

![Nova 从深海回声导出 YouTube 创作包](docs/screenshots/game-platforms.png)

在「打包 → 小游戏发布」选择抖音小站、小红书小工具、微信小游戏、B 站 Toy 或 TapTap 小游戏。先在本地生成 ZIP，再用已授权的官方 CLI 确认上传。微信小游戏和原来的微信小程序分别打包。小红书 CLI 未开放管理权限时，可用创作后台上传离线包。

[查看平台接入、账号要求和验收范围](docs/game-platforms.md) · [查看导出指南](docs/exports.md) · [打包目标与依赖](#打包目标)

## 从源码构建

需要 Git、Rust stable、Xcode 和 Python 3。要把 Windows 播放器内置到工坊中，还需 Zig 0.15.2。首次构建会下载固定提交的公开依赖，放在 `.deps`。无需预先安装 OP Studio 或克隆相邻仓库。

```sh
git clone https://github.com/ZSeven-W/op-nova.git
cd op-nova
scripts/bundle.sh
open "out/OP Nova.app"
```

Windows 和 Linux 的源码构建步骤见[导出指南](docs/exports.md)。只编译或测试 Rust 代码时，先执行 `scripts/prepare.sh`。已有上游仓库时可设置 `OP_REPO` 和 `JIAN_REPO` 指向本地 Git 仓库。外部精修可通过 `OP_STUDIO_BIN` 指定 OP Studio 可执行文件。

```sh
cargo test --release --locked
python3 scripts/integration.py target/release/op-nova
python3 scripts/check-dispatch.py target/release/op-nova
```

### 性能分析

在 Codex 中使用 [`$nova-performance`](.agents/skills/nova-performance/SKILL.md) 定位帧率、内存和录制瓶颈。对比两次构建时，固定游戏轨迹和画质设置，分别记录绘制、像素读回和编码时间。可用[逐帧统计脚本](.agents/skills/nova-performance/scripts/compare.py) 检查帧序与汇总结果。

`scripts/prepare.sh` 分别锁定 [OP Studio](https://github.com/ZSeven-W/op-studio/commit/c0f8433121b75c0845e28c46d870f8fe5f5beb6e) 和 [Jian UI 0.5.0](https://github.com/ZSeven-W/jian/tree/v0.5.0)。Studio 的清单仍要求 Jian 0.2.x，准备脚本只在 `.deps/op` 的构建副本中对齐版本。两个项目共用同一套 Jian 源码。任一提交变化都会刷新缓存，本地上游工作区不受影响。

### CLI 与 MCP

新用户的默认项目位于 `~/Documents/OP Nova/设计实验室`。下列命令在示例的副本上运行，不需要模型账号。

```sh
nova="$PWD/out/OP Nova.app/Contents/MacOS/op-nova"
projects="$(mktemp -d)"
"$nova" --project "$projects" demo 3D
project="$projects/轨道防线"
"$nova" --project "$project" schedule '{"op":"queue"}'
"$nova" --project "$project" battle '{"op":"simulate","actions":[1,2,1,1,3,1,1,3,2,2,3]}'
"$nova" --project "$project" package '{"target":"windows"}'
"$nova" --project "$project" package '{"target":"web"}'
"$nova" --project "$project" package '{"target":"wechat"}'
"$nova" --project "$project" gui
```

`publish` 提供平台列表、打包和确认上传。运行 `"$nova" --help` 查看命令和 16 个 MCP 工具的参数。使用 `"$nova" --project "$project" mcp` 启动 stdio 服务，或在「开发者工具」里复制客户端配置。只向可信客户端开放项目，客户端能够写入项目和发起模型调用。

### 打包目标

| 目标 | 产物 | 构建条件 |
| --- | --- | --- |
| macos | Apple 芯片 .app | Xcode 与 macOS SDK，临时签名 |
| android | 调试签名 APK | Android SDK 36、Build Tools 36.1.0 和 JDK 17+ |
| ios-sim | Apple 芯片模拟器 .app | Xcode 与 iOS Simulator SDK |
| ios | 未签名 IPA | Xcode 与 iPhoneOS SDK，安装前需签名和描述文件 |
| windows | Windows x64 单文件 .exe | 三端发行包均内置播放器 |
| linux | 包含 x86-64 程序的 Linux.zip | 已内置 Linux 播放器，运行游戏需要 GTK 3 |
| web | 离线目录与 Web.zip | 浏览器使用 WebGL 显示 3D 模型 |
| wechat | 小程序工程目录与 WeChat.zip | 微信开发者工具，AppID 可在导入时选择 |

Apple 端使用 Swift 和 SceneKit，Android 端使用 Java 和 OpenGL ES。Android SDK 与 Java 路径可通过 `ANDROID_HOME` 和 `OP_NOVA_JAVA_HOME` 配置。构建产物在项目的 `Builds` 下，导出的素材在 `Exports`，验收报告在 `Reviews`。

## 自动构建与发布

[构建和测试](.github/workflows/ci.yml) 在 GitHub 托管的 Apple 芯片 Mac、Windows 和 Linux 上从源码构建编辑器。测试会启动原生播放器、在 Chrome 回放离线战斗，并检查微信页面逻辑。

[发布工作流](.github/workflows/release.yml) 要求同一提交的托管构建和跨平台测试全部通过。Release 只提供三端编辑器、对应源码和校验文件。示例可从引擎内直接打开。重打包保留原 Git 标签，获取本次构建的源码请使用独立的源码压缩包。

[CI 运行记录](https://github.com/ZSeven-W/op-nova/actions/workflows/ci.yml) · [发布记录](https://github.com/ZSeven-W/op-nova/actions/workflows/release.yml)

## 许可与素材

OP Nova 采用 [MIT 许可](LICENSE)。查看 [第三方声明](THIRD_PARTY_NOTICES.txt) 和 [内置图像生成记录](docs/prompts.md)。外部工具、模型服务和自行导入的素材各自适用其许可。
