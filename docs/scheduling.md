# OP Nova 模型调度

点击顶栏「模型调度」或按 Cmd + 逗号。窄窗口中入口显示为交叉箭头。调度设置由所有项目共用，执行记录按项目保存。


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
