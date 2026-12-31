# 小游戏发布

在 Nova 打开游戏，按 F5 确认能玩。点击右上角 **打包 → 小游戏发布**，再选择平台。原有五个渠道使用官方工具上传开发版本或创建预览。新增五个入口准备适合各平台的创作材料或运行包。所有入口都先在本地生成文件，不会自动对外发布。

![小游戏发布面板中的项目实拍和创作包](screenshots/game-platforms.png)

## 五个创作平台

这五个创作入口从 v0.3.2 起提供。新入口沿用「打包 → 小游戏发布」，支持 18 种语言。

打开项目，按 F5 确认玩法。选择一个创作平台并点「生成创作包」。预览图来自当前项目的第一帧。点「复制创意」可取出游戏目标、操作、机制和当前调参值。点「素材」可直接打开目录。平台使用自己的生成工具时，玩法和画面可能发生变化。要保留 Nova 的原始玩法，请使用随包导出的网页。

| 目标 | 交给平台的内容 | 在哪里继续 |
| --- | --- | --- |
| YouTube Playables Builder `youtube` | Builder 用创意和预览图。另有面向 Playables 开发者的 HTML5 ZIP，入口为根目录的 `index.html`。 | 在 [Builder](https://www.youtube.com/playablesbuilder/) 中创作。受邀开发者可进入 [Playables 开发者后台](https://developers.google.com/youtube/gaming/playables/developer_portal) 上传 ZIP，配置元数据并测试。两个入口分开。 |
| Google Playground `playground` | `Prompt.txt`、可用的试玩截图和项目已绑定的 PNG、JPG 图片。 | 打开 [Playground](https://playground.google/create)，粘贴创意并按需上传图片。图片用于引导生成，原始视频和模型不会被当成图片发送。参见[创作帮助](https://playground.google/helpcenter)。 |
| Unity Spark `unity-spark` | 已绑定的 GLB、自包含 glTF、PNG、JPG 和创意。原生 .op 模型转换成 GLB。 | 在 [Spark](https://spark.unity.com/) 里导入 Creator/Assets 中的[支持格式](https://docs.unity.com/en-us/unity-spark/create/assets/add-files/supported-file-formats)，再粘贴创意。可在 Spark 内通过[发送到 Playground](https://docs.unity.com/en-us/unity-spark/publish/send-to-playground)完成授权与审核流程。 |
| Roblox Build `roblox` | Build 用文字创意。模型和图片供 Studio 继续制作，附带原游戏的网页预览。 | 在 Roblox 应用的 [Build 页面](https://about.roblox.com/what-is-roblox-build-ai-prompted-game-development)粘贴创意。可在 Studio 中进一步编辑。向现有 Place 保存版本需另外选择工程，见下文。 |
| Meta Horizon `meta-horizon` | 移动端创意和预览图，另有 Quest 窗口版 PWA，含 manifest、图标和离线缓存。 | 在 [Horizon Create 或 Studio](https://developers.meta.com/blog/meta-connect-recap-horizon-create-and-horizon-studio/) 粘贴创意。Quest 网页按下文部署。PWA 在窗口里运行，不提供原生 VR 交互。 |

**创作包的目录**

- 每个构建都有单独的目录。Creator 下的 `Handoff.json` 给出目标、官方入口、创意文件、可选预览和资产列表。相对路径以该文件所在的目录为准。
- Playground、Spark 和 Roblox 创作包在 ZIP 里附带 Creator 目录。在这三个平台使用时，解压后分别使用提示和素材，不能把整个 ZIP 当成原生项目。YouTube SDK 和 Quest 网页包把 Creator 目录放在 ZIP 旁边，避免部署时把说明文档公开。
- 实时脚本游戏在有图形设备时生成 `Preview.png`。地图、剧情和战斗可从 `index.html` 试玩。没有绑定美术时也能导出玩法，没有可用素材的项目不会附带示例图。
- 提示中不附加原始需求文件、模型提供方设置或本机路径。输出包含游戏代码和已绑定的美术，上传前请检查文字、资产元数据和授权。

**YouTube 和 Quest 网页**

YouTube 包在运行代码前加载[官方 SDK](https://developers.google.com/youtube/gaming/playables/reference/getting_started)，首次画面绘制后依次调用 `firstFrameReady` 和 `gameReady`，处理[暂停、恢复和声音偏好](https://developers.google.com/youtube/gaming/playables/reference/sdk)。当前 Canvas 游戏没有音轨。所有资源在首帧前加载，因此 Nova 对展开后的整个首包执行[小于 30 MiB 的检查](https://developers.google.com/youtube/gaming/playables/certification/requirements_stability)。需在官方测试环境另做认证。

Quest 包在同一个 HTTPS 子目录部署。首次联网打开并等待工作线程安装后，可以离线重新进入游戏。工作线程只缓存本项目清单中的同源文件。要制作商店可用的 Android 包，请按 [Meta 的 PWA 打包文档](https://developers.meta.com/vr/documentation/web/pwa-packaging/) 安装官方 Bubblewrap 工具，在空目录执行下面的命令。替换示例地址，并自行保管签名密钥、配置数字资产链接和提交审核。

```sh
bubblewrap init --manifest=https://example.com/game/manifest.webmanifest --metaquest
bubblewrap build
```

**保存 Roblox Studio 工程**

在 Roblox Build 页面点「选择 Place」，指定已有的 `.rbxl` 或 `.rbxlx` 文件，粘贴目标 Place ID。设置本机环境变量 `OP_NOVA_ROBLOX_API_KEY` 后启动 Nova。密钥只需目标体验的 `universe-places:write` 权限。请勿把密钥放进游戏、命令行参数、截图或版本库。

本地打包只包含选中的 Place。核对文件和 ID，点「仅保存未发布版本」后才会调用 [Open Cloud](https://create.roblox.com/docs/cloud/guides/usage-place-publishing)。Nova 明确发送 `published=false`，等待异步操作完成，检查 Place、版本编号和未发布状态。只有结果可确认时才返回 `saved`。网页预览不能转换成 Place，脚本也不会自动改写成 Luau。

通过 CLI 或 MCP 保存时，先把已有的 Place 放在项目根目录并传入文件名。下面只演示本地打包。使用 `upload` 时必须明确授权这个文件和目标 Place，并使用对应构建编号。

```sh
op-nova --project ./Game publish '{"op":"prepare","target":"roblox","place":"Level.rbxlx","appid":"123456"}'
```


## 五个小游戏渠道

这些渠道从 v0.3.0 起提供。选择平台后点「本地打包」，再点「查看包」检查 ZIP。点「确认上传」才会调用已授权的官方工具。正式发布、填写资料、绑定笔记或视频仍由创作者在平台内完成。

| 目标 | 本地产物 | 上传操作与前提 |
| --- | --- | --- |
| 抖音小站 `douyin` | 可在浏览器预览的 H5 源包 | 使用 [抖音小站 CLI](https://creator.douyin.com/doubridge/portal/guide) 登录并获得资格。上传时从官方模板获取 SDK，适配 Feed 单击、详情拖动、切页和安全区，运行 `check` 后上传为新草稿。CLI 可能自动送检首屏。不要直接把源包当成转换后的作品包。 |
| 小红书小工具 `xiaohongshu` | 根目录含 index.html 的离线 ZIP | 使用支持管理能力的 [redminitool](https://miniapp-sandbox.xiaohongshu.com/minitool/guide/docs/h5-zip) 先预检再上传，成功后返回 fileId。实测公开版 @skillbuilder/minitool-cli 0.2.2 会返回 CAPABILITY_DISABLED，此时打开[创作服务平台](https://creator.xiaohongshu.com/)的小工具页面手动上传。 |
| 微信小游戏 `wxgame` | 含 game.js、game.json 和 project.config.json 的游戏工程 | 在[微信开发者工具](https://developers.weixin.qq.com/miniprogram/dev/devtools/download.html)中登录并启用服务端口。在 Nova 分别粘贴小游戏 AppID 和版本号，例如 1.0.0。上传到开发版本。原有 `wechat` 目标仍生成 WXML 小程序。 |
| B 站 Toy `btoy` | 根目录含 index.html 的 ZIP | 安装[官方 toy CLI](https://github.com/bilibili/toy)，使用 toy login 登录。新建 GAME 类型预览，只返回预览链接。Nova 不传提交审核的 --yes。可在[Toy 发布平台](https://www.bilibili.com/toy/publish)继续操作。 |
| TapTap 小游戏 `taptap` | ZIP 中只有一个 game 目录，入口为 game/index.html | 开通 H5 形态并登录 [taptap-cli](https://developer.taptap.cn/v3/cli/command-reference/)。粘贴数字 AppID 和 Dev ID。预检通过后上传并创建 H5 开发版本，横竖屏从游戏读取。 |

安装 CLI 后重开编辑器。找不到命令时，可设置 `OP_NOVA_<大写目标>_CLI` 指向该工具的绝对路径。微信和 TapTap 的配置按本机项目目录分别保存。也可在首次配置前设置 `OP_NOVA_WXGAME_APPID`、`OP_NOVA_WXGAME_VERSION`、`OP_NOVA_TAPTAP_APPID`、`OP_NOVA_TAPTAP_DEV_ID`。账号凭据由各自 CLI 管理，不要把令牌放进工程。

## 在 CLI 和 MCP 中使用

`publish` 提供三个操作。省略 op 时列出平台，`prepare` 只在本地构建。CLI 和 MCP 使用相同参数。`package` 也支持上表中的目标，用于离线打包。

输出中的 `upload` 说明下一步可以做什么。`manual` 需在平台内继续，命令行会拒绝直传。`developer-cli` 可在授权后调用官方工具。`place-save-only` 只用于用户指定的 Roblox Studio 文件。

```sh
nova=target/debug/op-nova
project="/path/to/project"
"$nova" --project "$project" publish '{"op":"list"}'
"$nova" --project "$project" publish '{"op":"prepare","target":"youtube"}'
"$nova" --project "$project" publish '{"op":"prepare","target":"playground"}'
"$nova" --project "$project" publish '{"op":"prepare","target":"unity-spark"}'
"$nova" --project "$project" publish '{"op":"prepare","target":"roblox"}'
"$nova" --project "$project" publish '{"op":"prepare","target":"meta-horizon"}'
"$nova" --project "$project" publish '{"op":"prepare","target":"btoy"}'
"$nova" --project "$project" publish '{"op":"prepare","target":"wxgame","appid":"wx0123456789abcdef","version":"1.0.0"}'
"$nova" --project "$project" publish '{"op":"prepare","target":"taptap","appid":"123","dev_id":"456"}'
```

检查返回的项目名称、平台、账号配置、包大小、SHA-256 和 build 编号。得到用户对该包的明确上传指令后，再将以下示例中的占位值换成同平台的 build 编号。

```sh
"$nova" --project "$project" publish '{"op":"upload","target":"btoy","build":"<上一步返回的 build>","confirm":true}'
```

- `prepared` 表示本地生成。上传以该 ZIP 为准，单独修改展开目录不会改变待上传内容。需要修改时重新打包。
- `preview` 是 B 站预览。其他目标的 `uploaded` 代表 CLI 回执，均不代表上线或审核通过。超时、回执不完整或上传失败时先核对平台记录。同一 build 只允许一次尝试，避免重复创建版本。
- 构建记录位于项目的 Builds 目录。上传确认记录和暂存副本位于本机 Nova 配置目录的 publishing 子目录，不随作品分发。

## 兼容性和验收

- 支持实时脚本游戏、分支剧情、地图关卡和已应用的回合战斗。独立运行的《星潮突围》示例仍使用桌面打包。素材库本身不能作为小游戏上传。
- 脚本项目沿用游戏代码和绘制指令。网页使用 Canvas 2D 和 WebGL，微信使用 wx 画布和触摸接口。3D 角色使用从桌面骨骼烘焙的姿势。移动端光照、材质和步态与桌面可能有差异。v0.3.2 中依赖键盘的项目需要作者提供触控交互。开发版可为方向和技能键提供[触屏摇杆和按钮](phone-playtest.md)，复杂交互仍需按平台实测。
- 只打包玩法、对应的素材和必要的运行代码。脚本会在目标平台的 JavaScript 环境执行，请在上传前审查代码和素材使用权。原始参考图、视频、私密配置和项目目录不会整体进入 ZIP。
- 图片按预算缩放。微信小游戏采用 4 MiB 本地主包预算。小红书按 10 MiB 压缩、30 MiB 展开、2000 项检查。B 站按 [Toy FAQ](https://www.bilibili.com/opus/1241171666570051585) 检查 50 MB 包体与 1 MB 入口。平台转换后的最终体积和兼容性要以官方工具及真机验证为准。
- 本地回归命令为 `python3 scripts/check-publish.py target/debug/op-nova`。测试使用临时项目和模拟命令，不读取真实账号。Windows 覆盖导出与启动，macOS 和 Linux 还覆盖模拟上传、错误回执、确认与包被修改时的拦截。
- `node scripts/check-creators.cjs target/release/op-nova` 需要 Chrome 和 playwright-core。在本地模拟 YouTube SDK，验证首帧顺序、暂停恢复和声音偏好。在回环地址检查 Quest 网页安装缓存及断网重开。Roblox 回执通过隔离的模拟接口核对。以上测试不登录平台、不写入真实 Place，也不代表通过了平台审核。
