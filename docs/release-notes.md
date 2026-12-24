## OP Nova · 星启 0.1.2

### English and Simplified Chinese

OP Nova now opens in English or Simplified Chinese on macOS, Windows and Linux. Choose **Language** on the start screen or **Language / 语言** in the project menu. The change takes effect immediately and the editor remembers it next time. **System default** uses Simplified Chinese on Chinese systems and English elsewhere.

- Start in English with a game brief, model routing, the task queue, 2D and 3D editing, playtesting, review reports and build dialogs. Built-in AI instructions follow the editor language. A task already in progress keeps its original instructions.
- Play **Star Surge** from the start screen, or select **Open Orbital Defense** in the project menu to create an editable example. Press **F8** to watch a live demo. Both work without an AI account.
- Switching languages preserves existing project text, asset names and files. The CLI demo keeps its original project name for compatibility. Exported games retain their own text.
- This release also corrects lighting on mirrored meshes and skinned models. Builds now use the rendering code pinned by OP Studio and Jian UI directly.

### 简体中文和英文随时切换

macOS、Windows 和 Linux 编辑器现已支持双语。启动页点击「语言」，或在项目菜单选择「Language / 语言」，切换后立即生效，下次启动保留选择。默认跟随系统，中文系统显示简体中文，其他系统显示英文。

- 游戏设计、模型调度、制作队列、2D 和 3D 编辑、试玩、验收报告和打包界面均支持英文。内置 AI 指令跟随所选语言，进行中的任务沿用提交时的指令。
- 从首页试玩《星潮突围》，或在项目菜单打开独立、可编辑的《轨道防线》示例。按 **F8** 即可观看实时演示，两款示例都可以离线体验。
- 切换语言会保留现有项目的文字、素材名称和文件。命令行示例沿用原项目名，方便已有脚本继续运行。导出的游戏保留各自的文本。
- 修复镜像网格和骨骼蒙皮模型的法线方向问题。构建直接使用 OP Studio 和 Jian UI 锁定版本的渲染实现。

### Downloads · 下载

| Platform | Archive | Getting started |
| --- | --- | --- |
| macOS 14+ · Apple silicon | OP-Nova-v0.1.2-macOS-arm64.zip | Move OP Nova.app to Applications. Ad hoc signed, no Apple notarization. 解压后移至「应用程序」，临时签名，未经 Apple 公证。 |
| Windows 10/11 · x64 | OP-Nova-v0.1.2-Windows-x64.zip | Extract the entire ZIP and run OP Nova.exe. Unsigned. 完整解压，保留 Resources 文件夹，运行 OP Nova.exe。程序未签名。 |
| Linux · x86-64 | OP-Nova-v0.1.2-Linux-x64.tar.gz | Run `./op-nova` from the extracted op-nova directory. 在图形桌面解压并运行，构建环境为 Ubuntu 24.04。 |

Linux requires a Vulkan or OpenGL driver. Install CJK fonts for Chinese, zenity for file dialogs, xdg-utils to open files and wl-clipboard or xclip for the clipboard.

Use `SHA256SUMS` to verify the three editors and the source archive. Run `scripts/prepare.sh` before building from source.

可用 `SHA256SUMS` 校验三个编辑器和源码包。从源码构建前先运行 `scripts/prepare.sh`。
