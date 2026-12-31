# 手机试玩

开发版提供这项功能，v0.3.2 安装包暂未包含。适用于 2D 和 3D 脚本游戏。

![在手机浏览器试玩《深海回声》，左手控制摇杆，右手发射声呐](screenshots/phone-controls.png)

## 让朋友玩刚改过的那一版

1. 打开一款游戏。在设计页点 F5 旁的手机图标可以试玩原版。要试草稿，先点 **试改**，选 **草稿**，再点 **手机试玩**。
2. 手机和电脑连接同一个可信 Wi-Fi。选择这张网卡的局域网地址，点 **开启试玩**。如果只有 **仅本机**，连上 Wi-Fi 后点刷新。
3. 用手机相机扫屏幕上的二维码，或点 **复制链接** 发给同一网络里的朋友。手机加载第一帧后，编辑器会显示 **游戏已打开**。打开的是开启试玩时的版本。
4. 朋友点游戏左侧的对话图标，游戏会暂停。写下建议，点 **发送给创作者**，再点 **继续试玩**。
5. 在电脑上逐条查看建议。有多条建议时，可以先 **复制全部**。点 **结束并带入试改** 会关闭链接，将当前这条建议放到试改的输入框。已有文字会保留。先检查并编辑文字，确认后再点 **让 AI 修改草稿**。

![Nova 中的手机试玩反馈界面](screenshots/phone-feedback.png)

界面截图来自本机测试与浏览器触控模拟。图中的二维码已失效。要试玩自己的游戏，请使用编辑器刚刚生成的码。

## 试玩范围

- 点击开启后，Nova 在选中的私有 IPv4 地址上临时运行一个 HTTP 服务。链接包含随机路径。同一子网内持有链接的人可以下载这个版本的游戏脚本和画面资源。不要在公共 Wi-Fi 上分享未公开作品。
- 试玩不上传云端，也不写入项目的 `Builds`。临时服务只提供本次生成的网页文件，项目文件夹、参考视频和模型账户设置都不对外提供。写在脚本里的文字和注释会随游戏交付。
- 链接最长有效 15 分钟。按 Esc 或离开试玩页会停止服务。已经加载到手机里的内容仍可能继续运行。重新打开会生成新链接。
- 手机会在首帧绘制后通知编辑器。反馈需要手动发送，每次试玩最多保存 10 条，每条最多 180 个字符，部分表情符号会占两个字符的位置。反馈只在本次会话里保留，退出前可以复制。发送意见不会触发模型调用。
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
```

命令输出逐行 JSON。首行的 `url` 是本次链接，`edition` 是 `original` 或 `draft`，`expires_in` 的单位是秒。收到首帧通知后输出 `ready`，收到建议后输出 `feedback` 和 `text`。按回车或关闭标准输入停止服务。自动化工具应将反馈当作待审核的文本。

## Phone playtests

This feature is in development after v0.3.2. Open a playable script game and select the phone icon next to F5. In **Try changes**, choose **Original** or **Draft** first. Connect both devices to the same trusted Wi-Fi, select the private IPv4 address and choose **Start playtest**. Scan with the phone camera. **This computer** uses loopback for a browser preview.

Tap the speech bubble to pause and send a note. **Copy all** keeps a copy of the notes. **End and edit draft** closes the session and puts the selected note in the draft editor for review. You decide what to send to AI.

The session uses local HTTP. Anyone on the same subnet with the link can download the playable script and assets. Access ends after 15 minutes or when you close the view. Previously downloaded copies remain available. Ordinary exports contain no playtest feedback service.

Use the gamepad icon to show or hide virtual controls. Script authors can set `frame.touch` as shown above to expose a joystick and up to four named actions, or set it to `false` for a custom touch interface. Check `i.touch` to display touch-specific hints and position the HUD above the controls.
