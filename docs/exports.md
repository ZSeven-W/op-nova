# 导出游戏与自动发布

在[小游戏发布](game-platforms.md)里准备 YouTube Playables、Google Playground、Unity Spark、Roblox Build 和 Meta Horizon 的创作包，或为抖音小站、小红书小工具、微信小游戏、B 站 Toy 和 TapTap 小游戏打包。下方的 `wechat` 是微信小程序，小游戏目标为 `wxgame`。

OP Nova 编辑器支持 Apple 芯片 Mac、Windows x64 与 Linux x86-64。点击「应用脚本」确认当前战斗，再从窗口右上角选择「打包应用」。未应用脚本的项目会打包成素材浏览器。每次构建写入新的 Builds 子目录，并生成 build.json。Web 与微信会同时保留可编辑的文件夹及 ZIP。

## 《星潮突围》的独立导出

在星潮突围里按 Tab，点击「打包本机游戏」。Mac 生成临时签名的 .app，Windows 和 Linux 生成 NovaSurvivor.zip。完整解压后运行 NovaSurvivor.exe 或 ./NovaSurvivor。命令行也可使用 `op-nova --project DIR survival-export`。这条路径会使用当前主机运行时，读取项目里保存的 survival.json，缺省时采用默认参数。

## 回合制项目的命令行

```sh
nova="$PWD/out/OP Nova.app/Contents/MacOS/op-nova"
project="$(mktemp -d)/Orbital Defense"
cp -R examples/orbital-defense "$project"
"$nova" --project "$project" package '{"target":"windows"}'
"$nova" --project "$project" package '{"target":"web"}'
"$nova" --project "$project" package '{"target":"wechat"}'
```

MCP 的 `package` 接收相同参数。桌面、CLI、MCP 使用同一份已应用脚本。Windows、Linux、Web 与微信目标只打包关卡实际引用的飞行器、背景和规则。没有战斗时包含项目里的素材。请确认你有权分发使用的内容。

### Windows

Windows 10/11 x64 可直接运行 Game.exe，素材已嵌入文件。程序使用 Win32 和软件光栅化，支持按键 1、2、3、鼠标点击、R 重开以及拖拽查看模型。EXE 未进行 Authenticode 签名。

发布的各桌面编辑器内含跨平台播放器。源码开发者可以设置 OP_NOVA_ZIG，或将 Zig 0.15.2 放进 PATH。运行 `scripts/bundle.sh` 会一并编译播放器，未内置时在导出步骤调用 Zig。

### Linux

解压 Linux.zip，进入解压目录运行 `./Game`。如解压工具丢失权限，执行 `chmod +x Game`。游戏使用 GTK 3、Cairo 和 Pango，图像、模型、回放和规则都内嵌在 ELF 可执行文件中。

### Android

三端共用 Android SDK 36、Build Tools 36.1.0 与 JDK 17+。默认查找 Android Studio 的 SDK 目录及 JBR，也可以设置 `ANDROID_HOME` 和 `OP_NOVA_JAVA_HOME`。Windows 常见路径为 `%LOCALAPPDATA%\Android\Sdk` 与 `C:\Program Files\Android\Android Studio\jbr`。编辑器直接执行 SDK 工具，生成 APK 后自动校验调试签名。

### Web

解压 Web.zip 后双击 index.html，保留旁边的 CSS 与 JavaScript 文件。也可把目录原样部署到静态服务器。素材由本地文件提供，运行时不调用外部服务。3D 需要浏览器 WebGL 支持，单个高精度网格可能需要 32 位索引扩展。

### 微信小程序

解压 WeChat.zip，选择包含 project.config.json 的目录导入微信开发者工具。默认 AppID 留空。可在导入时选择测试号，或由 CLI 的 appid 参数、OP_NOVA_WECHAT_APPID 环境变量指定自己的小程序 AppID。请勿将私有配置写入公开制品。

工程使用原生小程序页面与 WebGL 画布，不依赖 web-view 或远程站点。导出器复用网格与重复角色，按需缩小图片，并给单包内的模型和图片数据预留约 1.85 MB 的预算。超出时请简化模型或减少大图。最终上传大小和设备兼容性由微信开发者工具及真机检验。

可用本机微信开发者工具的 WXML 与 WXSS 编译器离线检查。测试不包含登录、上传、提审和真机预览。

## 测试与发布

```sh
python3 scripts/build-samples.py --gallery --output out/dist
mkdir -p out/expanded
for z in out/dist/*.zip; do unzip -qo "$z" -d "out/expanded/$(basename "$z" .zip)"; done
node scripts/check-portable.cjs out/expanded
node scripts/check-runtime.cjs
python3 scripts/check-wechat.py out/expanded
```

## 从源码开发

准备 Git、Rust stable 和 Python 3.11 或更新版本。先在 Bash 里运行 `scripts/prepare.sh` 拉取项目锁定的依赖，Windows 可用 Git Bash。直接运行 `cargo run --release --locked` 可以开发编辑器。

本地调试完整导出功能时，在 Linux 上安装 GTK 3 开发包、pkg-config 和 x86-64 MinGW GCC，运行 `scripts/build-players.sh`。将生成的 `out/players` 目录放在目标主机的源码目录下。Apple 芯片 Mac 运行 `scripts/bundle.sh`，Windows x64 安装 MSVC 和 Windows SDK 后运行 `python scripts/bundle-windows.py`，Linux 运行 `scripts/bundle-linux.sh`。

## 发布流程

[CI](../.github/workflows/ci.yml) 在 GitHub 托管机上构建原生播放器和三个编辑器。Mac 构建校验硬件和 Rust 主机都是 Apple 芯片。Windows 和 Linux 会启动打包后的编辑器，检查 GUI 首帧、CLI、MCP、回放和独立游戏。浏览器测试通过 Chrome 验证离线玩法，并检查微信工程和页面逻辑。

[发布工作流](../.github/workflows/release.yml) 只接收同一仓库同一次成功 CI 的编辑器和源码。新版本更新 Cargo.toml、Cargo.lock 与 [版本说明](release-notes.md) 后推送对应 vX.Y.Z 标签。重打包时从 main 手动启动 Publish tested release，输入当前 main 的成功 CI 编号和版本标签。原标签不变。托管 Mac 排队时等待或重跑 Build and test，可选择 macos-15 或 macos-26 的 Apple 芯片运行器。

本地开发产物不进入发布流程。游戏样例只用于验收，Release 发布三端编辑器、匹配源码和 SHA256SUMS。工作流不上传微信后台或应用商店。
