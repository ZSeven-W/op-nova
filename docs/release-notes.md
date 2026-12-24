## OP Nova · 星启 0.2.1

### 一句话和一张截图就能开始

- **图片和视频参考。** 粘贴剪贴板图片、复制的视频文件或拖入素材。生成时，支持视觉输入的策划工具接收处理后的图片和每段视频最多四张关键帧。原视频和音频不发送给模型。macOS 优先使用系统解码，其他桌面平台需安装 FFmpeg 和 ffprobe。
- **内置三维人形动作。** 角色可在横移和变向时交替落脚、抬膝并转移重心。持枪、瞄准和后坐可以独立于腿部动作。旧项目中的静态人物图片可通过 `g.actor` 迁移。
- **自动选择 2D 或 3D。** 支持横屏与 9:16 竖屏。原生 3D 视口使用透视相机、几何体、导入模型、光照、雾和阴影，二维标记可与三维坐标对齐。
- **兼容性修复。** 老版本回合制项目可在 2D 与 3D 之间切换后继续导出。脚本执行预算同时考虑实际运行量和耗时，避免桌面被挂起时误判超时。

### 从游戏描述到可玩的项目

写下玩家在世界里做什么，点击「AI 生成游戏」，然后按 **F5**。Nova 会把交互、规则、目标与美术任务拆开设计。比如护送商队需要拦截虫群、走位和成长，空间站撤离需要第一人称视野和资源管理，双路推塔需要双方兵线、技能和建筑。这些是实际测试过的创意示例，生成结果取决于描述和所配置的模型。

- **运行当前项目。** 顶部播放键、F5 和 `op-nova --project DIR play` 指向同一项目。脚本游戏可按 P 暂停，F5 重开，Esc 返回编辑器。旧项目缺少可运行内容时会提示继续制作。
- **画面与操作。** 试玩界面减少常驻控件，将操作提示收进暂停面板。脚本支持渐变、光晕、半透明面板、精灵和模型。图片生成前可先用简化图形测试玩法。
- **美术可独立制作。** 「生成美术」列出角色和场景，按用途绑定成品。默认 2 路并行，可在队列调整到 1–5 路。同一工具支持同时制作多个独立任务。脚本依赖素材时会等待素材阶段结束。使用外部工具可能产生费用。
- **独立应用。** 新脚本、地图与剧情项目支持当前桌面平台打包。已应用的回合制关卡保留原有跨平台导出流程。独立游戏无需模型账号，导出内容不包含任务提示词与调度记录。
- **编辑器升级。** 完整安装的编辑器默认检查 GitHub 正式版。通过项目菜单下载、校验后重启，或选择退出时自动安装。校验使用 CI 发布的 SHA-256 清单，升级时保留旧应用备份。0.1.x 需手动升级一次。

新脚本通过 QuickJS 执行，仅提供游戏输入和绘图等接口。请只打开可信项目。旧回合制草稿与示例工程保留原文件。自定义策划工具如只返回任务清单，仍需补充玩法才能运行。

### Visual references and 3D

Paste images and video files into the brief. Vision-capable planners receive still images and up to four ordered frames per clip. macOS uses native decoding, with FFmpeg and ffprobe needed for other platforms or unsupported codecs. Auto chooses 2D or depth-tested 3D, with portrait and landscape support. This release also restores dimension switching for older battle exports and adjusts script execution budgets for suspended desktops.

The new `g.actor` API drives a native 3D humanoid with independent gait, aim and recoil. Use a stable actor ID and specify ground speed on scrolling tracks. Existing static sprites retain their original behavior.

### From a brief to a playable game

Describe the player’s actions and goals. Nova designs the mechanics, controls, win conditions and art tasks. The team tested different briefs for convoy defense, a first-person extraction mission and a two-lane siege. Results depend on the configured model.

- Play the open project with **F5** or `op-nova --project DIR play`. Pause a scripted game with **P** and return with **Esc**.
- Generate art from the design screen or battle editor. Check providers before starting. Independent jobs share 1–5 execution slots, including jobs on a single provider.
- Build scripted games for the current desktop OS. The existing cross-platform exporter remains available for applied turn-based battles and galleries.
- Use **Project → Software update** to check stable releases, download and verify an update, or opt into installation on quit. A system curl and a writable installation folder are required. Users on 0.1.x should install this release manually.
- The embedded QuickJS runtime executes project code with bounded memory and frame time. Only run projects from trusted sources.

### Downloads · 下载

| Platform | Archive | Getting started |
| --- | --- | --- |
| macOS 14+ · Apple silicon | OP-Nova-v0.2.1-macOS-arm64.zip | Move OP Nova.app to Applications. Ad hoc signed, no Apple notarization. 解压后移至「应用程序」，临时签名，未经 Apple 公证。 |
| Windows 10/11 · x64 | OP-Nova-v0.2.1-Windows-x64.zip | Extract the entire ZIP and run OP Nova.exe. Unsigned. 完整解压，保留 Resources 文件夹，运行 OP Nova.exe。程序未签名。 |
| Linux · x86-64 | OP-Nova-v0.2.1-Linux-x64.tar.gz | Run `./op-nova` from the extracted op-nova directory. 在图形桌面解压并运行，构建环境为 Ubuntu 24.04。 |

Linux requires a Vulkan or OpenGL driver. Install CJK fonts for Chinese, zenity for file dialogs, xdg-utils to open files and wl-clipboard or xclip for the clipboard.

Use `SHA256SUMS` to verify the three editors and the source archive. Run `scripts/prepare.sh` before building from source.

可用 `SHA256SUMS` 校验三个编辑器和源码包。从源码构建前先运行 `scripts/prepare.sh`。
