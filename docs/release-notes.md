## OP Nova · 星启 0.3.0

### 把试玩过的游戏打包到五个平台

打开项目，按 **F5** 试玩，再点 **打包 → 小游戏发布**。选择平台并点「本地打包」，就能看到产物大小、屏幕方向和 ZIP 文件。检查内容后，可选择「确认上传」。编辑器会调用本机已授权的官方工具，正式发布仍由创作者在平台完成。

[五个平台接入文档](https://github.com/ZSeven-W/op-nova/blob/v0.3.0/docs/game-platforms.md) · [查看发布面板](https://github.com/ZSeven-W/op-nova/blob/v0.3.0/docs/screenshots/game-platforms.png)

| 平台 | 这个版本能做什么 |
| --- | --- |
| 抖音小站 | 生成 H5 源包。授权后用官方模板接入 SDK，适配信息流点按和详情页拖动，通过转换检查后上传新草稿。平台工具可能触发首屏校验。 |
| 小红书小工具 | 生成根目录带 index.html 的离线 ZIP。支持管理能力的 CLI 可预检并上传，返回文件 ID。公开版 CLI 0.2.2 在测试中未开放此能力，请在创作服务平台手动上传。 |
| 微信小游戏 | 生成独立的 game.js 工程。配置小游戏 AppID 和版本号后，通过微信开发者工具上传开发版。原有微信小程序目标继续保留。 |
| B 站 Toy | 上传并生成仅凭链接访问的预览，供创作者确认内容。 |
| TapTap 小游戏 | 按 H5 包结构导出，保留横竖屏设置。使用 AppID 和 Dev ID 预检并创建开发版本。 |

### 18 种界面语言

从启动页或项目菜单点「语言」，可以在同一个面板里选择简体中文、繁体中文、英语、日语、韩语、法语、西班牙语、德语、葡萄牙语、俄语、印地语、土耳其语、泰语、越南语、印度尼西亚语、意大利语、荷兰语和波兰语。也可跟随系统，未支持的系统语言回退到英语。

- 切换时保留正在编辑的游戏、脚本和素材文件名。新建示例、生成时的输出语言要求和导出游戏的内置界面随语言设置变化。
- CLI 和 MCP 可用环境变量 `OP_NOVA_LANG` 指定本次运行的语言，方便不同语言的团队共用一个项目。
- [语言设置与语言代码](https://github.com/ZSeven-W/op-nova/blob/v0.3.0/docs/languages.md) · [语言菜单预览](https://github.com/ZSeven-W/op-nova/blob/v0.3.0/docs/screenshots/languages.png)

### 运行时和创作工具

- 实时脚本游戏新增离线 Web 导出。Canvas 2D 和 WebGL 共用逻辑坐标，支持触控、鼠标和键盘输入。键盘专用玩法仍需作者设计触控操作。
- 3D 角色按移动速度迈步，支持侧移、瞄准与开火。移动端使用从桌面骨骼烘焙的姿势，光照和动作细节可能因设备而异。
- 编辑器、CLI 和 MCP 共用发布流程。新增 `publish` 工具，可列出平台、生成本地包和确认上传。上传前核对平台、构建编号和 SHA-256，单个构建只允许尝试一次。遇到超时请先检查平台记录。
- 作品包包含运行代码和玩法素材。只运行、上传可信项目。检查平台资格、素材授权和真机交互后再发布。

### 验证范围与升级

《云桥火线》在浏览器和微信小游戏接口模拟环境中都跑到了终点。TapTap 官方 CLI 对样包的离线预检通过。CI 使用模拟上传工具，不使用创作者账号。平台账号实传、真机验收和审核结果仍需在对应平台确认。

可从「项目 → 软件更新」检查稳定版。使用 0.1.x 的用户请手动下载下方安装包。建议先备份项目。

### What's new

Use **Build → Game platforms** to prepare local packages for Douyin, RedNote MiniTool, WeChat Games, Bilibili Toy and TapTap H5. Inspect the ZIP before confirming an upload with the platform CLI. Toy returns a preview. WeChat and TapTap create development builds. Douyin requires SDK conversion and may start first-screen checks. Use Creator Center when the installed RedNote CLI lacks upload access.

The new language picker supports 18 locales plus the system default. Set `OP_NOVA_LANG` to override the saved language for one run. Existing game content is preserved.

Scripted games now export to offline Web with touch input, Canvas 2D, WebGL and baked character poses. The new `publish` CLI and MCP tool binds an upload to a verified build. CI exercises the upload flow with local stand-ins. No live account uploads or physical-device approvals are implied.

### Downloads · 下载

| Platform | Archive | Getting started |
| --- | --- | --- |
| macOS 14+ · Apple silicon | OP-Nova-v0.3.0-macOS-arm64.zip | Move OP Nova.app to Applications. Ad hoc signed, no Apple notarization. 解压后移至「应用程序」，临时签名，未经 Apple 公证。 |
| Windows 10/11 · x64 | OP-Nova-v0.3.0-Windows-x64.zip | Extract the entire ZIP and run OP Nova.exe. Unsigned. 完整解压，保留 Resources 文件夹，运行 OP Nova.exe。程序未签名。 |
| Linux · x86-64 | OP-Nova-v0.3.0-Linux-x64.tar.gz | Run `./op-nova` from the extracted op-nova directory. 在图形桌面解压并运行，构建环境为 Ubuntu 24.04。 |

Linux requires a Vulkan or OpenGL driver. Install CJK fonts for Chinese, zenity for file dialogs, xdg-utils to open files and wl-clipboard or xclip for the clipboard.

Use `SHA256SUMS` to verify the three editors and the source archive. Run `scripts/prepare.sh` before building from source.

可用 `SHA256SUMS` 校验三个编辑器和源码包。从源码构建前先运行 `scripts/prepare.sh`。
