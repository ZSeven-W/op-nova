## OP Nova · 星启

星启是一款面向 2D 和 3D 游戏的 AI 原生游戏引擎。本版聚焦单人回合制战斗。你和 AI 可以在同一项目里修改设定、素材与战斗脚本，所有生成结果都可以在应用前试玩。

### 选择编辑器

| 电脑 | 下载 | 启动方式 |
| --- | --- | --- |
| Apple 芯片 Mac，macOS 14+ | macOS-arm64.zip | 解压，把 OP Nova.app 拖到「应用程序」。使用临时签名，未经 Apple 公证 |
| Windows 10/11 x64 | Windows-x64.zip | 完整解压，保留 Resources 文件夹，双击 OP Nova.exe。程序未签名 |
| Linux x86-64，Ubuntu 24.04 | Linux-x64.tar.gz | 解压后在 op-nova 目录执行 ./op-nova。需要图形桌面、Vulkan 或 OpenGL 驱动及中文字体 |

Linux 上的文件对话框需要 zenity，打开文件依赖 xdg-utils。Wayland 剪贴板使用 wl-clipboard，X11 使用 xclip。

### 从玩法到关卡

1. 先写游戏的目标、操作和胜负条件。按 2D 或 3D 选择表现方式，再拆分成制作任务。
2. 在「模型调度」里按策划、生图、建模和战斗脚本分别设置模型。可以只用本机已启用的工具，也能通过 ACP、CLI 或 MCP 接入其他服务。外部模型可能需要账号并消耗额度。
3. 拖入精灵、背景、GLB、自包含 glTF 或 OP Studio 3D 图层。编辑技能伤害、能量消耗、敌人波次和攻击顺序。
4. 进入战斗后按 1、2、3 使用技能，Tab 切换沉浸试玩，Esc 返回。运行「通关测试与画面验收」检查战斗回放和关键画面。
5. 确认效果后点「应用脚本」，再点「打包应用」。未应用战斗脚本时，导出的是素材浏览器。

### 从编辑器导出游戏

三端编辑器支持导出 Windows x64 EXE、Linux x64 ZIP、Android 调试 APK、离线 Web 和微信小程序工程。Mac 版另外支持 macOS 应用、iOS 模拟器应用和未签名的 iOS 真机 IPA。Apple 目标需要 Xcode。Android 需要 SDK 36、Build Tools 36.1.0 和 JDK 17 或以上版本。

Web 解压后可直接打开 index.html。Linux 游戏需要 GTK 3。微信小程序仅验证了离线编译和页面逻辑，导入微信开发者工具时请自行填写 AppID。没有向微信或应用商店提交任何内容。

### 升级与校验

从 OP Forge 升级时，Mac 版会在新目录尚未创建的情况下沿用旧项目和模型配置。若 MCP 客户端引用了旧应用路径，请从「开发者工具」复制新配置。下载后可使用 SHA256SUMS 校验编辑器和源码归档。

### English

OP Nova is an AI-native game engine for single-player turn-based combat. Download the editor for Apple silicon macOS, Windows x64 or Linux x64. Extract the entire archive and keep the Resources directory. Play locally without an AI account, or route planning, art, modeling and battle scripting to separate tools. All three editors export games for Windows, Linux, Android, the web and WeChat Mini Programs. Apple game targets require the Mac editor and Xcode. Android packages are debug-signed. WeChat projects were tested offline only.
