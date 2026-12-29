# OP Nova 模型调度

## 第一次使用 AI

从 v0.3.2 起，编辑器提供「配置 AI」向导。打开空项目，点顶栏的「配置 AI」。在已有项目中，打开「模型调度」后点「AI 配置向导」。macOS 可用 Cmd + 逗号，Windows 和 Linux 可用 Ctrl + 逗号打开模型调度。也可以运行 `op-nova gui --setup-ai` 直接启动向导。

**不需要登录也能试玩。** 点「稍后再说」或右上角关闭按钮，保留草稿。空白项目可以先试[离线示例](first-game.md)。

### 1. 检查工具

Nova 检查本机程序、已有模型列表和可获取的登录状态。检测不会把游戏描述、图片或视频交给模型，也不会运行生成任务。模型列表和登录检查可能由工具本身联网完成。使用已有账号，无需在向导里粘贴密钥。

| 看到的状态 | 接下来怎么做 |
| --- | --- |
| 未安装 | 选一种支持当前任务的工具，打开官方指南安装，再回到 Nova 点「重新检测」 |
| 未登录 | 如果有「复制登录命令」，在终端粘贴运行，完成授权后重新检测 |
| 登录未确认 | 工具已安装，但未确认账号状态。请在工具里确认登录和可用模型 |
| 已停用 | 只在希望使用该工具时点「启用」。重新检测不会替你启用 |
| 不支持图片参考 | 选支持读图的工具，或回到创意页移除参考素材 |
| 已登录或已检测到 | 可以检查任务分配。模型目录和登录状态都不能保证剩余额度 |

安装文档可从 [Codex CLI](https://developers.openai.com/codex/cli/)、[Claude Code](https://code.claude.com/docs/en/quickstart) 或 [OpenCode](https://opencode.ai/docs/) 查看。已安装的其他工具、已启用的 ACP 和自定义 CLI/MCP 也会按任务能力参与匹配。对于 [Antigravity](https://antigravity.google/docs/install/?tab=cli)，向导使用 `agy login --status` 查询本机状态。[DSH 的配置说明](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/user/guide/index.md)可从工具行打开。

![未安装工具时的 AI 配置向导](screenshots/ai-setup.png)

### 2. 确认分工

「当前」标记此次请求涉及的任务。只生成玩法时先接好游戏策划即可，生图或建模可稍后再配。使用图片或视频时，策划任务会过滤不接收图片的适配器。视频使用抽取的静态帧。自定义工具是否能理解图片，取决于实际实现。

直接接受现有规则，或点任务调整工具、模型和优先顺序。规则编辑会自动保存，向导不会替换你的优先级、停用列表或并行数。点击「完成配置」只返回原页面。回到创意页再次点「AI 生成游戏」，或回到队列重新确认开始制作，才会调用服务并可能消耗额度。

桌面端首次请求生成、或者找不到符合条件的工具时会打开向导。完成记录保存在本机配置目录的 `ai-setup-v1.done`，不包含凭据，也不会打包进游戏。CLI 和 MCP 不需要经过向导。

## 分配规则

游戏策划、提示词润色、图像生成、3D 建模、战斗脚本各有自己的优先顺序。选择工具和模型，点击「加入顺序」。同一工具可以添加多个不同模型。上下箭头调整顺序，叉号移除一项。每类最多 8 个优先项。

开启「自动补位」后，优先项用完时会考虑其他已启用且输入匹配的工具。关闭后只尝试指定清单。空清单且关闭自动补位会停止该类生成。点击「恢复自动」可以清空该类优先项并重新开启补位。

「调用失败后尝试下一个模型」默认开启。失败退出、结果格式错误或模型校验失败时，按顺序尝试后续候选。关闭后仍跳过未安装、已停用、已知未登录或输入不兼容的项，但只调用第一个符合条件的模型。超时、项目冲突和保存失败会停止当前任务。

## 本机工具

登录状态变化后点「重新检测」。发现命令和模型目录不代表账号有剩余配额。网页模式 Google Flow 只用于明确指定的首选，工坊不会在后台向网页提交。生成完成后需手动导回图片。

默认配置目录为 `~/Library/Application Support/OP Nova`。升级时若新目录不存在，沿用原来的 `~/Library/Application Support/OP Forge`。可通过 `OP_NOVA_HOME` 指定目录，也兼容 `FORGE_HOME`。调度设置保存在目录内的 `dispatch.json`。首次使用会读取旧版 settings.json，沿用明确偏好，将没有指定模型的旧版默认 Codex 作为自动选择。

一个任务可能使用多个服务的账号额度。对敏感项目，先停用不需要的服务，或在对应规则中关闭自动补位，只添加允许接收内容的模型。

## 制作队列

在制作清单点「调度制作」，勾选本次要生成的任务。预览不会生成内容。点击「开始制作」后，独立素材可由同一个工具并行生成。队列支持 1–5 路并发，默认 2 路，每完成一项立即补入下一项。不同任务使用独立的输出目录。素材阶段结束后，选中的战斗要求合并成一份草稿。已完成项在本轮中自动取消勾选，失败项可单独重试。工坊不会自动应用脚本或打包。

![队列预览](screenshots/queue.png)

「执行记录」列出项目最近 60 次调度的任务名、候选、结果和耗时。记录保存在项目的 `.forge/dispatch`。各工具原始运行日志在用户配置目录的 `Runs` 下，可能包含提示词和创作内容。

## CLI 与 MCP

通过 `schedule` 的 `configure` 操作可以写入优先顺序。任务名是 `plan`、`text`、`image`、`model` 和 `battle`。自定义策划工具复用声明为 text 的接入。原来的 `select` 会将指定模型移到该类首位。以下示例将战斗脚本限制在两个工具内。

```json
{"op":"configure","kind":"battle","rule":{"auto":false,"priority":[{"provider":"Codex","model":""},{"provider":"OpenCode","model":""}]},"workers":2,"retry":true}
```

`{"op":"queue","indices":[0,2]}` 预览第一项和第三项。改用 `batch` 才实际执行。省略 indices 表示整个清单。单项 `generate` 和 `game` 的 `plan` 都遵循同一套规则。

## 接入外部工具

「开发者工具 → 自动发现 ACP」会列出本机程序。选择可信程序后，工坊使用 [ACP 会话协议](https://agentclientprotocol.com/protocol/v1/session-setup) 握手并读取模型。登录需先在对应 CLI 完成。自定义启动项位于用户配置目录的 `acp.json`，名称需以「 · ACP」结尾。工坊接收文字回复，不批准 ACP 发起的文件或终端权限请求。

可在 `tools.json` 中声明 CLI 或 MCP 程序。请只配置可信命令，程序会以当前用户身份运行。示例中的路径需要按实际安装位置修改。

```json
[
  {"name":"本地绘图","kind":"image","command":"/path/to/render","args":["--json"],"models":["studio"]},
  {"name":"建模服务","kind":"model","command":"/path/to/server","args":["--stdio"],"tool":"make_model"}
]
```

`kind` 可取 text、image、model 或 battle。有 tool 字段时调用 stdio MCP 工具，否则向 CLI 的标准输入发送一个 JSON 对象。两者均收到 kind、model、prompt、brief、reference、output_dir。返回值可用 MCP structuredContent 或首个文本块。图片和外部模型可返回任务目录内的 file，策划和战斗返回相应 JSON。
