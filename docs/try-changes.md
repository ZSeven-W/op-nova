# 试改已有游戏

**适用于 v0.3.2 发布后的 `main` 源码。** v0.3.2 的安装包提供「试玩并修改」和「调玩法」。本页介绍的「试改」从下一次构建开始提供。

想把《深海回声》改得轻松一点？可以先做一份草稿，玩过再决定。

1. 选择《深海回声》，点「试玩并修改」。按 Esc 回到设计页，在游戏标题旁点 **试改**。
2. 打开 **AI**，输入“每个浮标多给我两秒，通关救到 4 个就够了，别的都不变”。点 **让 AI 修改草稿**。首次配置完成后需要再点一次才会发送。也可以在 **参数** 页把目标数量改成 4，这一步完全离线。
3. 切换到 **原版**，按 **F5**，看左上角的救援目标和浮标倒计时。按 **Esc** 返回，再切换到 **草稿** 试玩。下图这次试改中，目标从 7 个降到 4 个，每个浮标的时间从 6 秒延长到 8 秒。
4. 可以继续调整。在 **素材** 页切换到「玩家主角」，点缩略图或拖入自己的文件。2D 可换精灵，3D 可换 GLB 等模型。点 **恢复原版** 只还原当前用途的绑定。
5. 满意时点 **采纳修改**。想留到下次再玩，直接返回，之后从项目菜单选 **继续试改**。选 **放弃草稿** 并确认会删除这份草稿。新导入的文件会留在素材库。

预览下方有足够空间时，会显示当前版本已绑定的素材。看草稿时，点潜艇或浮标的缩略图，右侧就会打开对应的素材列表。点缩略图只定位用途，选中替换文件后才会修改草稿。原版里的缩略图只供查看。窗口较矮或游戏为竖屏时，仍可从 **素材** 页切换用途。

![《深海回声》的草稿，预览下方是可点选的素材，底栏显示已保存的改动和导出入口](screenshots/try-changes.png)

## 怎样把草稿发给朋友

在同一个 Wi-Fi 下，选中草稿后点 **手机试玩**。朋友扫码就能玩，还能在截图或 6 秒回放中标记问题。点「结束并带入试改」时只填入文字、标记位置和片段时间。[手机试玩指南](phone-playtest.md)

在有改动的草稿预览下方点 **导出草稿 · Web**。Nova 生成本地 `Builds/web-draft-…/web-draft.zip`。解压整个包，打开 `index.html` 即可试玩。常规「打包」和平台发布使用已采纳的游戏。导出草稿不会上传，也不会替换原版。

## 哪些内容会保存或发送

- 每个 2D 或 3D 脚本项目保留一份草稿。旧脚本没有可调参数时，可以在 AI 页描述规则。回合战斗使用原有的战斗草稿。
- 参数、素材绑定和脚本改动保存在项目的 `.forge/game-draft.json`。采纳时会先在 `.forge` 备份原版的 `plan.json`，再写入新玩法和绑定。未发送的输入文字不会写入草稿。
- 原版、参考清单或绑定文件发生变化时，Nova 会阻止采纳并保留草稿。如果其他窗口保存过更新的草稿，请重新打开后查看。若要重做，先确认原版内容再放弃旧草稿。
- AI 使用[游戏策划的调度配置](scheduling.md)，可能消耗额度。请求包含修改要求、当前脚本及参数、已绑定的角色标识和输出语言。原始创意、参考图片、视频帧和素材文件不会额外附上。脚本本身的注释与文字会随脚本一起发送。仅向可信工具发送项目内容。

## Try changes

**Available on `main` after v0.3.2.** Open a playable 2D or 3D script project. Choose **Try changes** to work on one local draft. Adjust **Values**, choose **Assets**, or ask the configured game planner for a rule change. For Deep Echoes, try “Give me two extra seconds at each buoy and let me win after four rescues.” Completing AI setup keeps your request in the field. Submit it explicitly to use the provider.

Select **Original** or **Draft**, then press **F5**. Press **Esc** to return. **Export draft · Web** creates an offline ZIP. Normal packaging and platform publishing use the saved game. **Apply changes** backs up the saved plan and replaces its script and bindings. **Discard draft** leaves imported files in the library. You can close the view and **Resume draft** from the project menu.

When there is room below the preview, the editor shows the artwork bound to the displayed version. In **Draft**, select a thumbnail to open the corresponding slot in **Assets**. This leaves the draft unchanged until you pick a replacement. **Original** is read-only. In short windows and portrait games, open **Assets** directly.

The planner receives your request, the script including any comments and parameters, the bound role IDs and the output language. Nova does not attach source images, video frames or asset files to revisions. A provider may charge for a request. Manual edits and Web export work offline.

## CLI 与 MCP

以下示例使用开发版 `op-nova` 和 Python 3，在新的示例目录试改目标数量。不会调用在线模型，也不会采纳改动。

```sh
root="$(mktemp -d)"
field() {
  python3 -c 'import json,sys; print(json.load(sys.stdin)[sys.argv[1]])' "$1"
}
project="$(op-nova --project "$root" game '{"op":"starter","idea":2,"dimension":"3D"}' | field project)"
game() {
  op-nova --project "$project" game "$1"
}
revision="$(game '{"op":"draft","action":"start"}' | field revision)"
revision="$(game '{"op":"draft","action":"edit","values":{"goal":4},"revision":"'"$revision"'"}' | field revision)"
game '{"op":"draft","action":"export","revision":"'"$revision"'"}' | field path
op-nova --project "$project" capture "$project/draft.png" --draft
op-nova --project "$project" play --draft
```

MCP 工具 `game` 与 CLI 接受相同的 JSON。所有草稿操作均使用 `"op":"draft"`。从最近一次响应中取 `revision`，遇到版本冲突时用 `status` 重读，确认后再编辑。

| action | 作用 |
| --- | --- |
| `start` / `status` | 创建或继续草稿 / 只读查询。查询返回 `state`，已有草稿时包含 `revision` 和 `conflict` |
| `edit` | 提交 `revision` 和 `values`、`bindings` 或 `patch`。如 `"bindings":{"hero":"Koi.glb"}`。值为 `null` 时，参数恢复声明的默认值，绑定恢复原版 |
| `revise` | 提交 `revision` 和 `prompt` 调用策划工具。仅接受当前脚本上的局部替换、已有参数和规则说明 |
| `export` | 按 `revision` 导出独立 Web ZIP，返回 `path` 和 `edition` |
| `accept` / `discard` | 按 `revision` 采纳或丢弃草稿。原版变化时禁止采纳 |

脚本替换使用 `"patch":{"edits":[{"before":"timer = 6,","after":"timer = 8,"}]}`。每个 `before` 必须在同一个旧脚本中唯一，最多 16 处，范围不能重叠。Nova 会检查参数范围、维度、素材与脚本能否运行。仍需试玩确认关卡体验。

`play` 默认运行原版，`play --draft` 运行草稿。`capture FILE --draft` 截取试改界面，`capture FILE 8 --draft` 截取草稿的游戏首帧。没有有效草稿时，这些命令会返回错误。
