# 小游戏发布

在编辑器里打开游戏，按 F5 确认能玩。点击右上角 **打包 → 小游戏发布**，选择平台并点 **本地打包**。打开「查看包」可检查 ZIP，只有点击「确认上传」后，Nova 才调用当前账号的官方工具。正式发布、填写资料、绑定笔记或视频仍由创作者在平台完成。

此入口从 v0.3.0 开始提供，面板和游戏内置提示支持[18 种界面语言](languages.md)。旧版编辑器可从「项目 → 软件更新」检查升级。

![小游戏发布面板中的平台列表和本地包信息](screenshots/game-platforms.png)

## 五个平台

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

```sh
nova=target/debug/op-nova
project="/path/to/project"
"$nova" --project "$project" publish '{"op":"list"}'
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
- 脚本项目沿用游戏代码和绘制指令。网页使用 Canvas 2D 和 WebGL，微信使用 wx 画布和触摸接口。3D 角色使用从桌面骨骼烘焙的姿势。移动端光照、材质和步态与桌面可能有差异。依赖键盘的项目需要作者提供触控交互。
- 只打包玩法、对应的素材和必要的运行代码。脚本会在目标平台的 JavaScript 环境执行，请在上传前审查代码和素材使用权。原始参考图、视频、私密配置和项目目录不会整体进入 ZIP。
- 图片按预算缩放。微信小游戏采用 4 MiB 本地主包预算。小红书按 10 MiB 压缩、30 MiB 展开、2000 项检查。B 站按 [Toy FAQ](https://www.bilibili.com/opus/1241171666570051585) 检查 50 MB 包体与 1 MB 入口。平台转换后的最终体积和兼容性要以官方工具及真机验证为准。
- 本地回归命令为 `python3 scripts/check-publish.py target/debug/op-nova`。测试使用临时项目和模拟命令，不读取真实账号。Windows 覆盖导出与启动，macOS 和 Linux 还覆盖模拟上传、错误回执、确认与包被修改时的拦截。
