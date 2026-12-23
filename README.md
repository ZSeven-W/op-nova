<p align="center"><img src="assets/forge.png" alt="" width="84"></p>
<h1 align="center">OP Forge · 游戏创作工坊</h1>
<p align="center">在 Mac 上设计、试玩 2D 与 3D 回合制战斗，导出到桌面、手机、浏览器和微信。</p>

<p align="center">
  <a href="https://github.com/ZSeven-W/op-forge/releases/tag/v0.1.0">下载 v0.1.0</a> ·
  <a href="README.en.md">English</a> ·
  <a href="examples/orbital-defense">示例工程</a> ·
  <a href="docs/scheduling.md">模型调度</a> ·
  <a href="LICENSE">MIT</a>
</p>

<p align="center">
  <a href="https://github.com/ZSeven-W/op-forge/actions/workflows/ci.yml"><img alt="Build and test" src="https://github.com/ZSeven-W/op-forge/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/ZSeven-W/op-forge/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/ZSeven-W/op-forge?color=8054ed"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-29aa92"></a>
</p>

![轨道防线的 3D 战斗编辑器](docs/screenshots/battle.png)

OP Forge 使用 Rust、[Jian UI](https://github.com/ZSeven-W/jian) 和 [OP Studio](https://github.com/ZSeven-W/op-studio) 的模型编辑与导出模块。桌面界面、CLI 和 MCP 读写同一个项目文件夹。你可以手动搭建关卡，也可以把游戏设定拆成任务，交给不同的模型完成。

## 下载编辑器与游戏

**制作游戏**　[下载 OP Forge 0.1.0 · Apple 芯片 Mac](https://github.com/ZSeven-W/op-forge/releases/download/v0.1.0/OP-Forge-v0.1.0-macOS-arm64.zip) · [本次构建源码](https://github.com/ZSeven-W/op-forge/releases/download/v0.1.0/OP-Forge-v0.1.0-source.tar.gz) · [SHA-256 校验文件](https://github.com/ZSeven-W/op-forge/releases/download/v0.1.0/SHA256SUMS)

**直接试玩**　《轨道防线》有精灵和立体模型两个版本。两者共用三波敌人、三项技能和同一条通关路线。运行样例不需要安装编辑器或登录 AI 服务。

| 版本 | Windows x64 | Web 离线版 | 微信小程序工程 |
| --- | --- | --- | --- |
| 2D | [2D EXE](https://github.com/ZSeven-W/op-forge/releases/download/v0.1.0/Orbital-Defense-2D-Windows-x64.exe) | [2D Web ZIP](https://github.com/ZSeven-W/op-forge/releases/download/v0.1.0/Orbital-Defense-2D-Web.zip) | [2D WeChat ZIP](https://github.com/ZSeven-W/op-forge/releases/download/v0.1.0/Orbital-Defense-2D-WeChat.zip) |
| 3D | [3D EXE](https://github.com/ZSeven-W/op-forge/releases/download/v0.1.0/Orbital-Defense-3D-Windows-x64.exe) | [3D Web ZIP](https://github.com/ZSeven-W/op-forge/releases/download/v0.1.0/Orbital-Defense-3D-Web.zip) | [3D WeChat ZIP](https://github.com/ZSeven-W/op-forge/releases/download/v0.1.0/Orbital-Defense-3D-WeChat.zip) |

Windows 10/11 下载并运行 EXE，文件未做代码签名。Web 版解压后双击 `index.html`，支持鼠标、触控和键盘。微信版解压后导入微信开发者工具，自行选择测试号或填写有权限的 AppID。公开包不含 AppID，微信端只做离线编译和逻辑验证。

![《轨道防线》3D Web 版实机画面](docs/screenshots/web-desktop.png)

## 先玩一局

编辑器面向装有 macOS 14 或更新版本的 Apple 芯片 Mac。下载 [Mac ZIP](https://github.com/ZSeven-W/op-forge/releases/download/v0.1.0/OP-Forge-v0.1.0-macOS-arm64.zip)，解压后将 OP Forge.app 拖到「应用程序」。当前构建使用本地临时签名，未经 Apple 公证。也可[从源码构建](#从源码构建)。

1. 选择「打开现有工作台」→「战斗」。内置飞行器和测试关卡可以离线使用。
2. 用 **1、2、3** 选择射击、格挡或强攻。击破敌机会取消它本回合的反击。按 **Tab** 隐藏编辑面板，按 **Esc** 返回。
3. 修改技能数值或敌方攻击序列，再点「通关测试与画面验收」。工坊会寻找通关路径，重放技能序列，保存开局、换波和胜利画面。
4. 点「应用脚本」保存正式关卡，再点「打包应用」。项目没有正式战斗脚本时，打包结果是可浏览素材的独立应用。

[《轨道防线》示例](examples/orbital-defense)带有一份可复现的 11 回合通关记录。验收流程参考了 [Ember Forge](https://github.com/Kayshen-X/ember-forge-codex)。示例使用 OP Forge 自己的场景、素材和战斗规则。

## 从游戏设定开始

![游戏设计首页](docs/screenshots/design.png)

选择 **2D** 或 **3D**，写下玩家的目标、每局的操作和胜负条件。「手动拆分」会生成本地任务模板，「AI 拆分制作任务」会使用已配置的策划工具。每项任务都会带上项目的整体设定。

| 工作区 | 可以做什么 |
| --- | --- |
| [制作队列](docs/screenshots/queue.png) | 预览模型分工，勾选需要的任务，并行生成素材，再合并战斗要求 |
| [2D 战斗](docs/screenshots/sprites.png) | 给玩家和各波敌人绑定精灵图，替换战场背景 |
| [3D 素材](docs/screenshots/model.png) | 点选 OP 部件，修改位置、旋转、尺寸和颜色，导出 GLB |
| 战斗脚本 | 配置三项技能、1 到 5 波敌人和最多 40 回合，直接试玩或编辑 JSON |
| 画面验收 | 在 1100 × 704 和 1600 × 900 两种窗口取帧，导出评审意见及回放记录 |

**当前运行时支持单人回合制战斗。** 其他类型游戏需要另行实现对应的运行时。AI 输出须通过结构校验，草稿要经用户应用后才会进入正式关卡。

### 导入模型

拖入 PNG、JPEG、WebP、带有原生 3D 图层的 .op、GLB 或自包含 glTF 2.0。单个文件最多 64 MiB，外部模型最多 150 万个三角面。使用 Tripo 等工具时，先把结果保存到本地，再拖入工坊或通过 MCP 的 `import` 工具导入。

工坊从 .op 提取第一个 3D 图层。外部模型保留原文件，按静态姿态预览，暂不转换为可编辑 OP 部件。请使用内嵌资源和未压缩网格。原生包使用网格、法线和顶点色，贴图细节、PBR 和骨骼动画不会完整保留。

### 选择模型与工具

点击「模型调度」或按 **Cmd + 逗号**。工坊可以识别本机的 Codex、Claude Code、Antigravity、DSH、OpenCode、Grok Build 和已启用的 ACP 工具。外部 CLI、登录状态和平台 SDK 需自行准备。Google Flow 使用网页生成，再手动导入。

自动补位可能把游戏设定、任务和参考素材交给不同服务并使用其额度。可以停用服务，或关闭某类任务的自动补位，仅使用指定清单。详见[调度规则与接入方式](docs/scheduling.md)。

## 从同一关卡打包七种目标

选「应用脚本」，再点击右上角「打包应用」。窗口中显示目标平台、运行要求和文件格式。每次构建生成独立的 `Builds/<目标>-<编号>/` 目录，包含产物和 `build.json`。

<p align="center">
  <img src="docs/screenshots/export-menu.png" width="69%" alt="七个打包选项">
  <img src="docs/screenshots/web-mobile.png" width="20%" alt="2D Web 手机布局">
</p>

- **Windows** 使用内置 Win32 播放器，素材和关卡数据在同一个 x64 EXE 内。
- **Web** 生成离线文件夹和 ZIP。把文件夹上传到静态服务器即可部署。3D 模型使用 WebGL 渲染。
- **微信小程序** 生成原生 WXML、WXSS、JavaScript 和 WebGL 画布工程。工坊复用网格，压缩图片，并检查单包数据预算。导入、测试和提交由开发者完成。

[查看导出指南](docs/exports.md) · [打包目标与依赖](#打包目标)

## 从源码构建

需要 Git、Rust stable、Xcode 和 Python 3。要把 Windows 播放器内置到工坊中，还需 Zig 0.15.2。首次构建会下载固定提交的公开依赖，放在 `.deps`。无需预先安装 OP Studio 或克隆相邻仓库。

```sh
git clone https://github.com/ZSeven-W/op-forge.git
cd op-forge
scripts/bundle.sh
open "out/OP Forge.app"
```

只编译或测试 Rust 代码时，先执行 `scripts/prepare.sh`。已有上游仓库时可设置 `OP_REPO` 和 `JIAN_REPO` 指向本地 Git 仓库。外部精修可通过 `OP_STUDIO_BIN` 指定 OP Studio 可执行文件。

```sh
cargo test --release --locked
python3 scripts/integration.py target/release/op-forge
python3 scripts/check-dispatch.py target/release/op-forge
```

### CLI 与 MCP

默认项目位于 `~/Documents/OP Forge/设计实验室`。下列命令在示例的副本上运行，不需要模型账号。

```sh
forge="$PWD/out/OP Forge.app/Contents/MacOS/op-forge"
project="$(mktemp -d)/Orbital Defense"
cp -R examples/orbital-defense "$project"
"$forge" --project "$project" schedule '{"op":"queue"}'
"$forge" --project "$project" battle '{"op":"simulate","actions":[1,2,1,1,3,1,1,3,2,2,3]}'
"$forge" --project "$project" package '{"target":"windows"}'
"$forge" --project "$project" package '{"target":"web"}'
"$forge" --project "$project" package '{"target":"wechat"}'
"$forge" --project "$project" gui
```

运行 `"$forge" --help` 查看命令和 15 个 MCP 工具的参数。使用 `"$forge" --project "$project" mcp` 启动 stdio 服务，或在「开发者工具」里复制客户端配置。只向可信客户端开放项目，客户端能够写入项目和发起模型调用。

### 打包目标

| 目标 | 产物 | 构建条件 |
| --- | --- | --- |
| macos | Apple 芯片 .app | Xcode 与 macOS SDK，临时签名 |
| android | 调试签名 APK | Android SDK 36、Build Tools 36.1.0 和 Android Studio JBR |
| ios-sim | Apple 芯片模拟器 .app | Xcode 与 iOS Simulator SDK |
| ios | 未签名 IPA | Xcode 与 iPhoneOS SDK，安装前需签名和描述文件 |
| windows | Windows x64 单文件 .exe | 已内置播放器的 Mac 包，或本机 Zig 0.15.2 |
| web | 离线目录与 Web.zip | 浏览器使用 WebGL 显示 3D 模型 |
| wechat | 小程序工程目录与 WeChat.zip | 微信开发者工具，AppID 可在导入时选择 |

Apple 端使用 Swift 和 SceneKit，Android 端使用 Java 和 OpenGL ES。Android SDK 与 Java 路径可通过 `ANDROID_HOME` 和 `FORGE_JAVA_HOME` 配置。构建产物在项目的 `Builds` 下，导出的素材在 `Exports`，验收报告在 `Reviews`。

## 自动构建与发布

[构建和测试](.github/workflows/ci.yml) 在主分支推送、PR 和版本标签上运行。流程检查 Rust、CLI、MCP 与调度器，构建 Mac 编辑器和样例，在 Windows runner 启动 EXE，在 Chrome 验证离线战斗与素材浏览，并运行微信页面逻辑测试。

[发布工作流](.github/workflows/release.yml) 只接收通过检查的同仓库构建。新版本用对应的 Git 标签发布。重新打包时保留原标签，下载上方单独提供的源码压缩包即可获得与构建匹配的完整代码。流程不进行微信提审或应用商店发布。

[CI 运行记录](https://github.com/ZSeven-W/op-forge/actions/workflows/ci.yml) · [发布记录](https://github.com/ZSeven-W/op-forge/actions/workflows/release.yml)

## 许可与素材

OP Forge 采用 [MIT 许可](LICENSE)。查看 [第三方声明](THIRD_PARTY_NOTICES.txt) 和 [内置图像生成记录](docs/prompts.md)。外部工具、模型服务和自行导入的素材各自适用其许可。
