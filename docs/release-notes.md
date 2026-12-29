## OP Nova · 星启 0.3.2

**第一次打开 Nova，先玩一局。** 在空项目里按 F5 就能开火。按 Esc 回到编辑器，把目标数量从 12 调到 3，再按 F5，新一局就会按你的规则计分。这个过程不需要账号，也不会调用模型。

[在线试玩四款游戏](https://zseven-w.github.io/op-nova/) · [玩《莲光锦游》](https://zseven-w.github.io/op-nova/koi/) · [第一次做游戏](https://github.com/ZSeven-W/op-nova/blob/v0.3.2/docs/first-game.md)

### 带着自己的想法开工

- **四个可编辑项目**　《轨道守卫》《云端邮局》《深海回声》和《森林夜班车》都提供 2D 和 3D 版本。点「换个灵感」切换玩法，用「自动 / 2D / 3D」切换画面。每次从新灵感开始都会创建独立项目。
- **调整玩法**　脚本可以公开最多 4 个整数参数。编辑器、CLI 和 MCP 读写同一份设置。恢复默认值会保留绑定的图片和模型。
- **配置 AI**　两步向导帮助你检查本机工具、登录状态和任务分工。完成引导会回到原来的创意或队列，等你主动点击生成。编辑器和新入口支持 18 种界面语言。
- **让角色动起来**　可变截面曲面能表现机翼和鱼身，导入的 glTF 模型保留顶点色。《深海回声》的鱼从头到尾传递摆动。通过 `game bind` 可以将素材库里的文件绑定到现有任务。
- **优化启动**　Jian 的文字测量和渲染复用同一次系统字体扫描。项目首屏和试玩场景分别检查，避免把启动速度当成游戏帧率。

### 将作品带到更多平台

打开「打包 → 小游戏发布」，原有的抖音小站、小红书小工具、微信小游戏、B 站 Toy 和 TapTap 小游戏继续保留。本版增加 5 个创作入口。

| 平台 | Nova 准备的内容 |
| --- | --- |
| YouTube Playables Builder | 创意、预览图和带 Playables SDK 的网页包。上传到开发者后台需要受邀账号。 |
| Google Playground | 玩法描述及可用的 PNG、JPG 图片参考。 |
| Unity Spark | 项目已绑定的兼容模型和图片，可在 Spark 中继续编辑。 |
| Roblox Build | Build 创意和 Studio 素材。已有 Place 可另行确认保存未发布版本。 |
| Meta Horizon | Create / Studio 创意及可部署到 HTTPS 的 Quest 窗口版 PWA。 |

创作包默认在本地生成。登录、导入、审核和上线仍由创作者按平台要求完成。微信小游戏使用离线编译与逻辑回放验证，发布前请用自己的 AppID 完成真机测试。

### 升级和兼容

通过「项目 → 软件更新」检查稳定版，也可以直接下载下方安装包。v0.3.1 的脚本、3D 几何、地面拾取和 WebGL 阴影接口继续保留，旧项目可以直接打开。安装新版后，开发者可以使用 `game starter`、`game tune` 和 `game bind` 自动化以上操作。它们是 `game` 的子操作。

[接入说明](https://github.com/ZSeven-W/op-nova/blob/v0.3.2/docs/game-platforms.md) · [AI 配置](https://github.com/ZSeven-W/op-nova/blob/v0.3.2/docs/scheduling.md) · [脚本接口](https://github.com/ZSeven-W/op-nova/blob/v0.3.2/docs/geometry.md) · [18 种语言](https://github.com/ZSeven-W/op-nova/blob/v0.3.2/docs/languages.md)

### Play, tune and share

Open a blank project and press **F5** to play offline. Press **Esc**, change the target or speed, then replay. Each of the four starter games has a 2D and a 3D edition. They save as independent projects. The AI setup guide checks local tools and lets you review assignments before you send a request.

This release adds sculpted models, animated fish, glTF vertex colors and custom HUDs. Use `starter`, `tune` and `bind` through the same CLI and MCP game interface. Existing v0.3.1 projects retain their geometry, picking and shadow APIs.

Five new creator destinations join the previous five channels. Export a YouTube Playables SDK ZIP, Google Playground references, Unity Spark assets, Roblox Build prompts or a windowed PWA for Meta Quest. Creator kits stay local until you act. Platform access, import and publication are separate steps. Saving an existing Roblox Studio Place requires explicit confirmation and creates an unpublished revision.

### Downloads · 下载

| Platform | Archive | Getting started |
| --- | --- | --- |
| macOS 14+ · Apple silicon | OP-Nova-v0.3.2-macOS-arm64.zip | Move OP Nova.app to Applications. Ad hoc signed, no Apple notarization. 解压后移至「应用程序」，临时签名，未经 Apple 公证。 |
| Windows 10/11 · x64 | OP-Nova-v0.3.2-Windows-x64.zip | Extract the entire ZIP and run OP Nova.exe. Unsigned. 完整解压，保留 Resources 文件夹，运行 OP Nova.exe。程序未签名。 |
| Linux · x86-64 | OP-Nova-v0.3.2-Linux-x64.tar.gz | Run `./op-nova` from the extracted op-nova directory. 在图形桌面解压并运行，构建环境为 Ubuntu 24.04。 |

Linux requires a Vulkan or OpenGL driver. Install CJK fonts for Chinese, zenity for file dialogs, xdg-utils to open files and wl-clipboard or xclip for the clipboard.

Use `SHA256SUMS` to verify the three editors and the source archive. Run `scripts/prepare.sh` before building from source.

可用 `SHA256SUMS` 校验三个编辑器和源码包。从源码构建前先运行 `scripts/prepare.sh`。
