## OP Nova · 星启 0.3.1

### 3D 脚本和小游戏渲染

现在可以直接在脚本里画塔楼、路锥和带厚度的目标圈，用鼠标或手指指定落点。兼容的 WebGL2 设备还会显示方向光软阴影。感谢 [@xdgf558](https://github.com/xdgf558) 在 [PR #1](https://github.com/ZSeven-W/op-nova/pull/1) 中的贡献。

- **新增 3D 形状**　`g.cylinder`、`g.cone` 和 `g.ring3d` 支持半径、高度和旋转。圆环有独立的内外壁和上下表面，侧面能遮挡背景，中心保持镂空。
- **指针选点**　`g.unprojectY` 可以把指针坐标映射到指定高度的水平面，适合俯视角瞄准和点地移动。没有前向交点时返回 `null`。
- **界面描边**　`g.strokeRect` 可绘制直角或圆角边框，保持中心透明。
- **兼容性**　修正大网格在 WebGL2 下的索引类型检测。宿主无法创建 WebGL2 上下文时尝试 WebGL1，阴影缓冲不可用时保留基础光照。
- **生成与测试**　内置策划提示已加入新接口。新增网格封闭性、面朝向、投影往返和浏览器绘制测试，覆盖 65,537 个顶点的网格与无阴影回退。

[脚本示例](https://github.com/ZSeven-W/op-nova/blob/v0.3.1/docs/geometry.md) · [小游戏接入](https://github.com/ZSeven-W/op-nova/blob/v0.3.1/docs/game-platforms.md) · [18 种语言](https://github.com/ZSeven-W/op-nova/blob/v0.3.1/docs/languages.md)

已有用户可在「项目 → 软件更新」检查稳定版。小游戏宿主的图形支持因设备而异，发布前请用目标设备预览。

### Script primitives and WebGL rendering

Use `g.cylinder`, `g.cone` and `g.ring3d` in 3D scenes, `g.strokeRect` for HUD outlines and `g.unprojectY` for ground-plane picking. WebGL2 adds soft directional shadows with a fallback to basic lighting. Large meshes use core 32-bit indices on WebGL2. The desktop and web renderers now agree on ring walls and face orientation. The new browser checks exercise both WebGL versions and hosts without usable shadow buffers.

### Downloads · 下载

| Platform | Archive | Getting started |
| --- | --- | --- |
| macOS 14+ · Apple silicon | OP-Nova-v0.3.1-macOS-arm64.zip | Move OP Nova.app to Applications. Ad hoc signed, no Apple notarization. 解压后移至「应用程序」，临时签名，未经 Apple 公证。 |
| Windows 10/11 · x64 | OP-Nova-v0.3.1-Windows-x64.zip | Extract the entire ZIP and run OP Nova.exe. Unsigned. 完整解压，保留 Resources 文件夹，运行 OP Nova.exe。程序未签名。 |
| Linux · x86-64 | OP-Nova-v0.3.1-Linux-x64.tar.gz | Run `./op-nova` from the extracted op-nova directory. 在图形桌面解压并运行，构建环境为 Ubuntu 24.04。 |

Linux requires a Vulkan or OpenGL driver. Install CJK fonts for Chinese, zenity for file dialogs, xdg-utils to open files and wl-clipboard or xclip for the clipboard.

Use `SHA256SUMS` to verify the three editors and the source archive. Run `scripts/prepare.sh` before building from source.

可用 `SHA256SUMS` 校验三个编辑器和源码包。从源码构建前先运行 `scripts/prepare.sh`。
