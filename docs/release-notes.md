## OP Nova · 星启 0.1.1

### 渲染、录制与内存优化

- **录制更省内存带宽。** 《轨道防线》和《星潮突围》复用 GPU 读回缓冲区。行对齐时，录制程序可以直接读取映射帧。尚未使用完的帧不会被后续画面覆盖。
- **降低模型贴图的常驻开销。** 导入 glTF 时保留压缩源数据，按需解码并上传贴图，释放临时 RGBA 数据。仍被关卡引用的材质可以在切换镜头后继续使用。原有贴图尺寸和导入预算保持不变。
- **减少重复绘制。** 3D 视口分别检查相机和光源的可见范围，保留来自画面外的阴影。全不透明场景可以提前剔除被遮挡的片元。阴影滤波合并相邻采样，保留原有覆盖范围。
- **为原生项目提供 GPU 蒙皮和独立视口读回。** 支持计算着色器的设备可通过新接口更新骨骼矩阵，阴影和颜色绘制共用变形后的顶点。保留 CPU 蒙皮路径和带界面的录制方式。
- **新增性能分析 Skill。** 从源码目录使用 `$nova-performance`，可对齐测试场景，核对原始帧序和 GPU 报错，汇总多轮平均帧率、1% Low、P95 帧耗时、CPU 与内存数据。
- **构建和测试。** macOS 默认使用 GitHub 托管的 macOS 26 Apple 芯片运行器。新增贴图重新上传、骨骼姿态更新、非对齐帧宽和读回缓冲区复用的回归测试。

升级已有源码工作区后，先运行 `scripts/prepare.sh`。它会把渲染补丁应用到锁定版本的 Jian UI。桌面版用户可直接下载对应系统的编辑器。

### 本版包含的示例

星启是一款面向 2D 和 3D 游戏的 AI 原生游戏引擎。本版包含俯视角实时生存游戏《星潮突围》和可编辑的 2D / 3D 回合制关卡《轨道防线》。你和 AI 可以在同一项目里修改设定、素材与战斗脚本，所有生成结果都可以在应用前试玩。

### 选择编辑器

| 电脑 | 下载 | 启动方式 |
| --- | --- | --- |
| Apple 芯片 Mac，macOS 14+ | macOS-arm64.zip | 解压，把 OP Nova.app 拖到「应用程序」。使用临时签名，未经 Apple 公证 |
| Windows 10/11 x64 | Windows-x64.zip | 完整解压，保留 Resources 文件夹，双击 OP Nova.exe。程序未签名 |
| Linux x86-64，Ubuntu 24.04 | Linux-x64.tar.gz | 解压后在 op-nova 目录执行 ./op-nova。需要图形桌面、Vulkan 或 OpenGL 驱动及中文字体 |

Linux 上的文件对话框需要 zenity，打开文件依赖 xdg-utils。Wayland 剪贴板使用 wl-clipboard，X11 使用 xclip。

### 先玩一局《星潮突围》

点击首页「星潮突围」。使用 WASD、方向键或拖动鼠标走位，武器自动锁定目标。空格冲刺可以撞击敌人并清掉周围的弹幕。拾取绿色晶体，升级时从三张技能卡里选择一张，试试用扇形弹幕、连锁电弧和轨道刃组成不同的攻击组合。

按 F8 看实时演示，移动即可接管。P 暂停，R 重开，Esc 返回编辑器。按 Tab 调整飞行速度、敌群密度和首领出现时间。保存后设置写入当前项目的 survival.json。「打包本机游戏」可以将这款实时示例导出为当前电脑系统的独立游戏。

### 用半分钟体验《轨道防线》

选择 2D 或 3D，从左上角项目菜单打开「打开示例 · 轨道防线」。星启会创建一份可以修改的独立副本。无需登录 AI 服务。

- 按 **F8**，引擎会寻找一条通关路线，切到沉浸模式，自动回放三波战斗。原关卡在第 11 回合获胜，剩余 33 点生命。
- 按 **1、2、3** 随时接管，用脉冲射击积攒能量，在重击回合展开折光护盾，再用星核过载击破母舰。
- 按 **Esc** 回到编辑器。换一张背景，或调整赤曜母舰的炮口和反应堆，再按 F8 看新效果。修改过的规则会重新计算通关路线。
- 需要录视频时可直接录制窗口，也可使用仓库的 scripts/record-demo.py 输出 1080p、30 fps 的 MP4。默认录制《星潮突围》，加上 --demo orbital 可录制《轨道防线》。画面由星启编辑器渲染。

### 从玩法到关卡

1. 先写游戏的目标、操作和胜负条件。按 2D 或 3D 选择表现方式，再拆分成制作任务。
2. 在「模型调度」里按策划、生图、建模和战斗脚本分别设置模型。可以只用本机已启用的工具，也能通过 ACP、CLI 或 MCP 接入其他服务。外部模型可能需要账号并消耗额度。
3. 拖入精灵、背景、GLB、自包含 glTF 或 OP Studio 3D 图层。编辑技能伤害、能量消耗、敌人波次和攻击顺序。
4. 进入战斗后按 1、2、3 使用技能，Tab 切换沉浸试玩，Esc 返回。运行「通关测试与画面验收」检查战斗回放和关键画面。
5. 确认效果后点「应用脚本」，再点「打包应用」。未应用战斗脚本时，导出的是素材浏览器。

### 回合制关卡与素材浏览器的导出目标

三端编辑器支持导出 Windows x64 EXE、Linux x64 ZIP、Android 调试 APK、离线 Web 和微信小程序工程。Mac 版另外支持 macOS 应用、iOS 模拟器应用和未签名的 iOS 真机 IPA。Apple 目标需要 Xcode。Android 需要 SDK 36、Build Tools 36.1.0 和 JDK 17 或以上版本。

Web 解压后可直接打开 index.html。Linux 游戏需要 GTK 3。微信小程序仅验证了离线编译和页面逻辑，导入微信开发者工具时请自行填写 AppID。没有向微信或应用商店提交任何内容。

### 升级与校验

从 OP Forge 升级时，Mac 版会在新目录尚未创建的情况下沿用旧项目和模型配置。若 MCP 客户端引用了旧应用路径，请从「开发者工具」复制新配置。下载后可使用 SHA256SUMS 校验编辑器和源码归档。

### English

Version 0.1.1 reduces redundant GPU readbacks and texture memory use. Both built-in recorders can consume mapped, row-aligned frames directly. Imported glTF textures keep compressed source data for re-upload. The renderer adds separate camera and shadow culling, an opaque rendering path and opt-in GPU skinning for native projects. The repository includes the `$nova-performance` skill for repeatable comparisons and frame-time analysis. Run `scripts/prepare.sh` before rebuilding an existing source checkout.

OP Nova includes a real-time top-down survival game and an editor for single-player turn-based combat. Play Star Surge from the home screen or open Orbital Defense from the project menu. Star Surge can be exported for the current desktop host. Download the editor for Apple silicon macOS, Windows x64 or Linux x64. Extract the entire archive and keep the Resources directory. Play locally without an AI account, or route planning, art, modeling and battle scripting to separate tools. All three editors export turn-based games for Windows, Linux, Android, the web and WeChat Mini Programs. Apple game targets require the Mac editor and Xcode. Android packages are debug-signed. WeChat projects were tested offline only.
