# 导出游戏与自动发布

OP Nova 编辑器运行在 Apple 芯片 Mac 上。点击「应用脚本」确认当前战斗，再从窗口右上角选择「打包应用」。未应用脚本的项目会打包成素材浏览器。每次构建写入新的 Builds 子目录，并生成 build.json。Web 与微信会同时保留可编辑的文件夹及 ZIP。

## 命令行

```sh
nova="$PWD/out/OP Nova.app/Contents/MacOS/op-nova"
project="$(mktemp -d)/Orbital Defense"
cp -R examples/orbital-defense "$project"
"$nova" --project "$project" package '{"target":"windows"}'
"$nova" --project "$project" package '{"target":"web"}'
"$nova" --project "$project" package '{"target":"wechat"}'
```

MCP 的 `package` 接收相同参数。桌面、CLI、MCP 使用同一份已应用脚本。三个新增目标只打包关卡实际引用的飞行器、背景和规则。没有战斗时包含项目里的素材。请确认你有权分发使用的内容。

### Windows

Windows 10/11 x64 可直接运行 Game.exe，素材已嵌入文件。程序使用 Win32 和软件光栅化，支持按键 1、2、3、鼠标点击、R 重开以及拖拽查看模型。EXE 未进行 Authenticode 签名。

发布的 Mac 编辑器内含跨平台播放器。源码开发者可以设置 OP_NOVA_ZIG，或将 Zig 0.15.2 放进 PATH。运行 `scripts/bundle.sh` 会一并编译播放器，未内置时在导出步骤调用 Zig。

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

[CI](../.github/workflows/ci.yml) 在 main 推送、PR、版本标签和手动运行时检查代码和模板，用 Mac 构建编辑器、两种战斗关卡和素材浏览器。在 Windows 上启动各个 EXE 执行内置回放，在 Linux 上使用 Chrome 离线试玩并检查微信工程结构及页面逻辑。虚拟 Mac 缺少图形适配器时不运行依赖 Metal 的三项截图测试，请在本机运行完整的 `cargo test --release --locked`。

[发布工作流](../.github/workflows/release.yml) 只接收同一仓库已通过 CI 的构建。发布新版本时更新 Cargo.toml 和锁文件，在对应提交创建 vX.Y.Z 标签。需要重新打包已发布版本时，从 main 手动运行 Publish tested release，输入当前 main 的成功 CI 运行编号和版本标签。发布工作流会核对提交、包版本及 SHA-256，只上传编辑器、2D 和 3D 游戏样例、匹配构建的源码和校验文件。它不修改 Git 标签，不上传微信后台或应用商店。

若 GitHub 托管 Mac 长时间排队，维护者可从干净的 main 检出运行 `scripts/ci-macos.sh`，然后运行 `scripts/stage-tested-builds.sh`。脚本把测试包暂存为未发布的 GitHub 草稿，再启动校验流程。该流程比对提交和 SHA-256，使用 Linux 复核归档、场景及回放，在 Windows 启动全部 EXE，在 Chrome 测试 Web 版。只有这些步骤全部通过，才可在当前 main 选择对应运行编号重新打包。完成后可删除临时的 CI 输入草稿。
