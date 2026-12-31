# 第一款游戏

「试玩并修改」从 v0.3.2 起提供。使用旧版的创作者可以在项目菜单中检查软件更新。

1. 打开一个空项目。先留空输入框，右侧是游戏实景。点「试玩并修改」或按 F5，立即进入《轨道守卫》。想换个玩法就先点「换个灵感」。
2. 按左右键移动，松开空格时战机会自动开火。按住空格或在画面上拖动，护盾能撞毁敌舰。别让敌舰穿过底线。
3. 按 Esc 回到设计页，在「调玩法」里把目标数量从 12 减到 3。小窗口的「调玩法」在标题旁边。按 F5 再玩，计分从 0 / 3 开始。
4. 改动会自动写入当前游戏。点「恢复默认」能把玩法参数调回初始值。要带走作品，用「打包」导出 Web 或本机桌面版。发布到小游戏平台请参阅[平台指南](game-platforms.md)。

每次试玩新灵感都会在当前文件夹的 `Games` 下创建一个独立项目，例如 `Nova-Orbit-01`。再次打开时请选择这个目录。试玩、调参和恢复默认都能离线完成，不消耗生成额度。

| 灵感 | 自动视角 | 先试什么 |
| --- | --- | --- |
| 轨道守卫 | 2D | 左右移动，切换开火和护盾 |
| 云端邮局 | 3D | 用方向键或拖动，在倒计时内飞到金环 |
| 深海回声 | 2D | 发射声呐，靠近失联船只，绕开巨兽 |
| 森林夜班车 | 2D | 换轨接动物，避开红色路障 |

四个示例都能在试玩前切换 2D 或 3D。按 Tab 选中模式栏，左右键切换，Home 和 End 跳到两端，再按 Tab 进入输入框。点击「使用示例」只会把灵感放进输入框。输入自己的描述或粘贴截图、视频后，点「AI 生成游戏」。首次使用会打开[两步 AI 配置向导](scheduling.md)。完成配置后再次点生成，Nova 会按当前分工生成新玩法，可能消耗模型额度。示例只实现灵感中的核心操作，生成自己的项目时可以补充故事和机制。

![深海回声在 Nova 引擎中的 3D 试玩画面](screenshots/deep-echoes.jpg)

### 想保留原版再试一局

从 `main` 构建的开发版提供[试改](try-changes.md)。打开脚本游戏后，点标题旁的「试改」，可以在草稿里改数值、换角色，或用一句话调整规则。切换原版和草稿，按 F5 对比。普通打包始终使用已保存的原版。v0.3.2 安装包中「调玩法」仍直接保存到当前游戏。

在开发版的设计页或试改页点 **手机试玩**，就能让同一网络的朋友[扫码试玩并发送修改建议](phone-playtest.md)。

### 带入自己的 3D 模型

打开「深海回声」并选择 3D。游戏中的潜艇、小鱼、巨兽和救援浮标是独立模型。2D 版本使用同一造型渲染的透明精灵。四个示例分别用战机瞄准标记、邮戳、声呐和车票表达进度。

自定义脚本可用 `g.loft` 连接多个截面生成机翼、鱼身或叶片。鱼类 GLB 的头部应朝局部 +X，尾部朝 −X。`g.swim` 会让身体从头到尾依次弯曲，改变 phase 就能控制摆尾速度。旧项目可继续使用 `g.model`。

如果你已有 Tripo 等工具导出的自包含 GLB，在 CLI 或 MCP 中先用 `game get` 查看任务的 role，再导入并绑定模型。把示例文件名换成导入结果的 file。绑定后按 F5 检查。文件损坏、素材种类不符或任务已失效时会拒绝绑定。

```sh
op-nova --project ./Game game '{"op":"get"}'
op-nova --project ./Game import '{"path":"/path/to/Koi.glb"}'
op-nova --project ./Game game '{"op":"bind","role":"hero","file":"Koi.glb"}'
```


## 给自己的脚本加可调参数

在 `plan.json` 的 `plan.game` 里为脚本声明 `parameters`。下例设置初始速度 6，每次增减 1。

```json
[{"id":"speed","label":"移动速度","min":3,"max":10,"step":1,"default":6}]
```

在每帧逻辑里用 `const speed = g.param("speed", 6) * 75` 获取速度，按 `speed * dt` 移动。没有声明参数的旧脚本仍能运行。编辑器只显示脚本声明的参数。

一个脚本最多 4 项。ID 要唯一，以小写英文字母开头，只包含小写字母、数字和下划线，最多 28 字节。标签最多 24 字符。值为正负一百万以内的整数，最小值小于最大值，步长为正整数。最大值、默认值和当前值都要落在从最小值开始的步长上。

## 命令行与 MCP

```sh
op-nova --project ./Studio game '{"op":"starter","idea":0,"dimension":"auto"}'
# 把 PROJECT 换成上一行返回的 project 路径
op-nova --project "$PROJECT" game '{"op":"get"}'
op-nova --project "$PROJECT" game '{"op":"tune","values":{"speed":8,"goal":3}}'
op-nova --project "$PROJECT" game '{"op":"tune","values":{"speed":null}}'
op-nova --project "$PROJECT" play
```

MCP 的 `game` 工具使用相同的 JSON。序号 0 到 3 依次对应表中的四个示例。创建后请在返回的目录操作。改动会整批校验，任何一项无效则不写入。设为 `null` 只重置这一项，绑定的图片和模型会保留。

## First game

In v0.3.2 or later, leave the brief empty and choose **Play & edit**. Use the arrow keys and hold Space to shield. Press Esc, open **Tune game**, lower the target to three and press F5. The game saves to its own numbered folder under `Games`. Select **Reset values** to restore the original settings. Typed briefs and pasted references use the configured planner and may incur provider charges.
