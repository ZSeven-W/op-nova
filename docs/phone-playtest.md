# 手机试玩

开发版提供这项功能，v0.3.2 安装包暂未包含。适用于 2D 和 3D 脚本游戏。

![在手机浏览器试玩《深海回声》，左手控制摇杆，右手发射声呐](screenshots/phone-controls.png)

## 让朋友玩刚改过的那一版

1. 打开一款游戏。在设计页点 F5 旁的手机图标可以试玩原版。要试草稿，先点 **试改**，选 **草稿**，再点 **手机试玩**。
2. 手机和电脑连接同一个可信 Wi-Fi。选择这张网卡的局域网地址，点 **开启试玩**。如果只有 **仅本机**，连上 Wi-Fi 后点刷新。
3. 用手机相机扫屏幕上的二维码，或点 **复制链接** 发给同一网络里的朋友。手机加载第一帧后，编辑器会显示 **游戏已打开**。打开的是开启试玩时的版本。
4. 朋友点游戏左侧的对话图标，游戏会暂停。可以只写一句话，也可以选 **附上截图** 或 **录制 6 秒**。准备好后点 **发送给创作者**，再点 **继续试玩**。
5. 在电脑上查看反馈，点 **保存记录** 可以保留当前收到的所有建议和画面。点 **结束并带入试改** 会关闭试玩链接，把选中的建议追加到原有输入末尾。带标记的反馈还会填入游戏坐标和片段时间。核对之后，再决定是否点 **让 AI 修改草稿**。

![Nova 中的手机试玩反馈界面](screenshots/phone-feedback.png)

界面截图来自本机测试与浏览器触控模拟。图中的二维码已失效。要试玩自己的游戏，请使用编辑器刚刚生成的码。

## 把问题指给创作者看

比如在《深海回声》里，松开摇杆后潜艇突然转向。想让创作者看清这次操作，可以这样做。

1. 点 **录制 6 秒**，回到游戏重做一次转向。画面左侧会显示红色倒计时。点它可以提前停止，最长录 6 秒。需要说明一个静止画面时，选 **附上截图**。
2. 在预览中拖到转向的那一帧，点潜艇标出问题位置。再点标记可以取消，点别处可以移动。选 **移除** 可以删掉附件，保留文字。
3. 输入“松开摇杆后转向有点急”，点 **发送给创作者**。发送前，预览只留在试玩者的浏览器中。

![试玩者在第 0.25 秒标出位置](screenshots/playtest-marker.png)

创作者在 Nova 的对应反馈旁点 **回放** 或 **查看截图**。有标记时会直接打开标记帧。可以在时间线上拖动、切换半速或点 **标记位置** 跳回原处。

![在 Nova 里逐帧看试玩者发来的画面](screenshots/playtest-review.png)

| 回放操作 | 快捷键 |
| --- | --- |
| 播放或暂停 | 空格 |
| 上一帧、下一帧 | ←、→ |
| 第一帧、最后一帧 | Home、End |
| 返回反馈列表，保持试玩链接可用 | Esc |

截图按 960 × 540 采集，竖屏宽高互换。回放按 480 × 270 采集，目标每秒 8 帧，保留实际采样时间。只记录游戏画布和画布内的触摸提示，没有声音、其他应用的画面和键盘输入记录。带入试改时，截图和回放不会随请求发给 AI。

## 保存后在哪里找

点 **保存记录** 会在项目的 `Reviews` 文件夹生成独立的 `playtest-*.html`。点 **打开记录** 可以直接看。结束试玩后，也能从 **项目 → 打开试玩记录目录** 找到文件。收到新反馈后再次保存会生成新文件，旧记录保留。

这份文件可以离线打开。里面包含游戏标题、版本类型、文字、主动发送的画面和标记。分享文件前请检查内容。它不包含试玩链接、游戏脚本、创意描述或模型配置。

## 试玩范围

- 点击开启后，Nova 在选中的私有 IPv4 地址上临时运行一个 HTTP 服务。链接包含随机路径。同一子网内持有链接的人可以下载这个版本的游戏脚本和画面资源。不要在公共 Wi-Fi 上分享未公开作品。
- 试玩不上传云端，也不写入项目的 `Builds`。临时服务只提供本次生成的网页文件，项目文件夹、参考视频和模型账户设置都不对外提供。写在脚本里的文字和注释会随游戏交付。
- 链接最长有效 15 分钟。在反馈列表里按 Esc 或离开试玩页会停止服务。已经加载到手机里的内容仍可能继续运行。重新打开会生成新链接。
- 手机会在首帧绘制后通知编辑器。反馈需要手动发送，每次试玩最多保存 10 条，每条最多 180 个字符，部分表情符号会占两个字符的位置。未保存的反馈在退出时清空，退出前可以复制文字或保存整份记录。发送意见不会触发模型调用。
- **仅本机** 使用 `127.0.0.1`，可点 **在浏览器打开**。若手机连不上，请检查两台设备是否在同一子网，是否误选虚拟网卡，或当前网络是否隔离了设备。不需要开启公网端口。
- 关于 Mac 对传入 TCP 连接的处理，参见 Apple 的[本地网络隐私说明](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy)。
- 要让不在同一网络的朋友试玩，可[导出独立的 Web 草稿](try-changes.md)。常规导出和平台包不包含临时反馈工具。

## 触控怎么用

横屏和竖屏游戏都可以用。已经支持拖动、点按的游戏会保留原操作。手机右上角的手柄图标可切换虚拟按键。按住左侧摇杆移动，另一根手指可以独立按右侧技能键。切到后台、旋转屏幕或取消触摸会释放按键。

引擎会观察脚本访问的方向键、WASD、空格、Shift、字母和数字键。复杂组合或按条件才出现的技能，可以在游戏脚本的 `frame` 函数外明确写出按键。这样开局就能看到对应控件。

```js
frame.touch = {
  stick: "wasd",
  buttons: ["space", "shift", "e", "1"],
  labels: { space: "跳跃", shift: "冲刺", e: "开门", "1": "药水" }
}
```

- `stick` 可选 `"wasd"`、`"arrows"` 或 `false`。动作按钮最多四个，对应脚本读取的键名。
- `labels` 可给按钮标注简短的动作名。缺少标签时显示键名。
- `i.touch` 为真时可显示触控提示。把生命值或得分放到顶部，留出手指操作区域。
- `i.down.space` 表示持续按住，`i.hit.space` 只在按下的那一帧触发。
- 如果已有完整的触控界面，可在脚本中设置 `frame.touch = false` 隐藏手柄。
- 触控适配随重新导出的 Web 和微信小游戏等脚本包生效。抖音的详情页支持多指操作，信息流仍把滑动交给宿主。

## 命令行

```sh
# 默认仅供当前电脑访问
op-nova --project ./Game playtest

# 使用本机实际的局域网地址，试玩已存在的草稿
op-nova --project ./Game playtest --draft --bind 192.168.1.20

# 允许接收截图和片段，结束时将本次反馈保存到 Reviews
op-nova --project ./Game playtest --draft --save-feedback
```

命令输出逐行 JSON。首行的 `url` 是本次链接，`edition` 是 `original` 或 `draft`，`expires_in` 的单位是秒。收到首帧通知后输出 `ready`，收到建议后输出 `feedback` 和 `text`。按回车或关闭标准输入停止服务。自动化工具应将反馈当作待审核的文本。

CLI 默认只提供文字反馈。加上 `--save-feedback` 后，试玩者可以附图或片段。带附件的 `feedback` 事件只在 `clip` 中描述帧数、时长和标记，不向终端输出图片字节。按回车正常结束且有反馈时会先收到 `report` 事件，可从 `path` 读取离线文件。强制终止进程不会触发保存。

## Phone playtests

This feature is in development after v0.3.2. Open a playable script game and select the phone icon next to F5. In **Try changes**, choose **Original** or **Draft** first. Connect both devices to the same trusted Wi-Fi, select the private IPv4 address and choose **Start playtest**. Scan with the phone camera. **This computer** uses loopback for a browser preview.

Tap the speech bubble to pause and send a note. Choose **Add screenshot** or **Record 6s** to attach a view of the game. Recording starts on request. Tap the red countdown to stop early. Scrub to a frame and tap to mark a spot. The player can remove the attachment before sending.

In Nova, **Replay** opens the marked frame. Use Space to pause, the arrow keys to step through the clip and Esc to return to the list. **Save report** writes a standalone HTML file under `Reviews`. Find it later under **Project → Show reports folder**. For the CLI, opt in with `playtest --save-feedback` and press Enter to save when done.

**End and edit draft** closes the session and appends the selected note and any marked coordinates and timestamp to the draft editor. You decide what to send to AI. Attached images and clips stay out of the request.

The session uses local HTTP. Anyone on the same subnet with the link can download the playable script and assets. Access ends after 15 minutes or when you close the view. Previously downloaded copies remain available. Ordinary exports contain no playtest feedback service.

Use the gamepad icon to show or hide virtual controls. Script authors can set `frame.touch` as shown above to expose a joystick and up to four named actions, or set it to `false` for a custom touch interface. Check `i.touch` to display touch-specific hints and position the HUD above the controls.
