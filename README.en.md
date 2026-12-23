<p align="center"><img src="assets/nova.png" alt="OP Nova" width="104"></p>
<h1 align="center">OP Nova · 星启</h1>
<p align="center">An AI-native game engine for 2D and 3D games, from the first gameplay idea to a playable export.</p>
<p align="center"><a href="https://github.com/ZSeven-W/op-nova/releases/tag/v0.1.0">Download v0.1.0</a> · <a href="README.md">简体中文</a> · <a href="examples/orbital-defense">Example project</a> · <a href="LICENSE">MIT</a></p>

<p align="center">
  <a href="https://github.com/ZSeven-W/op-nova/actions/workflows/ci.yml"><img alt="Build and test" src="https://github.com/ZSeven-W/op-nova/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/ZSeven-W/op-nova/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/ZSeven-W/op-nova?color=8054ed"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-29aa92"></a>
</p>

![The Orbital Defense battle editor](docs/screenshots/battle.png)

**Version 0.1.0 focuses on single-player, turn-based combat.** Build encounters with 2D sprites or 3D models. The engine resolves each turn, searches for a winning sequence and exports games that run offline on desktop, mobile, the web and WeChat.

You and your AI tools work on the same project. For example, arrange three waves of enemies in the editor, have an agent draft skills through the CLI or MCP, then playtest and adjust the damage before applying the draft. You can choose different models for planning, art, modeling and battle scripts, or work entirely by hand.

OP Nova is written in Rust. [Jian UI](https://github.com/ZSeven-W/jian) renders the editor and 3D viewport. [OP Studio](https://github.com/ZSeven-W/op-studio) supplies model editing and GLB export. The editor runs on Apple silicon Macs with macOS 14 or later and currently has a Chinese interface.

## Get the editor or play Orbital Defense

[Mac editor · Apple silicon](https://github.com/ZSeven-W/op-nova/releases/download/v0.1.0/OP-Nova-v0.1.0-macOS-arm64.zip) · [Source for this build](https://github.com/ZSeven-W/op-nova/releases/download/v0.1.0/OP-Nova-v0.1.0-source.tar.gz) · [SHA-256 checksums](https://github.com/ZSeven-W/op-nova/releases/download/v0.1.0/SHA256SUMS)

The game exports use the same battle rules and need no editor, AI account or network connection to play. For Windows 10/11, run the unsigned x64 EXE. For Web, extract the ZIP and open `index.html`. For WeChat, import the extracted project into WeChat DevTools and choose a test account or enter your own AppID.

| Edition | Windows x64 | Offline Web | WeChat Mini Program |
| --- | --- | --- | --- |
| 2D | [2D EXE](https://github.com/ZSeven-W/op-nova/releases/download/v0.1.0/Orbital-Defense-2D-Windows-x64.exe) | [2D Web ZIP](https://github.com/ZSeven-W/op-nova/releases/download/v0.1.0/Orbital-Defense-2D-Web.zip) | [2D WeChat ZIP](https://github.com/ZSeven-W/op-nova/releases/download/v0.1.0/Orbital-Defense-2D-WeChat.zip) |
| 3D | [3D EXE](https://github.com/ZSeven-W/op-nova/releases/download/v0.1.0/Orbital-Defense-3D-Windows-x64.exe) | [3D Web ZIP](https://github.com/ZSeven-W/op-nova/releases/download/v0.1.0/Orbital-Defense-3D-Web.zip) | [3D WeChat ZIP](https://github.com/ZSeven-W/op-nova/releases/download/v0.1.0/Orbital-Defense-3D-WeChat.zip) |

![3D Web player](docs/screenshots/web-desktop.png)

## Try the example

Download the [Mac ZIP](https://github.com/ZSeven-W/op-nova/releases/download/v0.1.0/OP-Nova-v0.1.0-macOS-arm64.zip) or build from source. The macOS build is ad-hoc signed and has not been notarized by Apple.

Select **打开现有工作台** and then **战斗**. Use **1**, **2** and **3** to attack, guard and spend energy. Press **Tab** to hide the editor and **Esc** to return. The built-in encounter works offline without an AI account.

To reproduce Orbital Defense from a source checkout, run these commands on macOS with Git, Xcode and stable Rust installed.

```sh
git clone https://github.com/ZSeven-W/op-nova.git
cd op-nova
scripts/bundle.sh
nova="$PWD/out/OP Nova.app/Contents/MacOS/op-nova"
project="$(mktemp -d)/Orbital Defense"
cp -R examples/orbital-defense "$project"
"$nova" --project "$project" battle '{"op":"simulate","actions":[1,2,1,1,3,1,1,3,2,2,3]}'
"$nova" --project "$project" gui
```

Compare the [game brief](examples/orbital-defense/game.md), [battle rules](examples/orbital-defense/battle.json) and [winning sequence](examples/orbital-defense/solution.json). The sample ends in victory on turn 11 with 33 HP. Try lowering the turn limit from 18 to 10 and run the solver again. Can you still defend the station?

The build script fetches the required source modules at pinned public Git commits. If you already have both Git repositories, set `OP_REPO` and `JIAN_REPO` to use them. Run `scripts/prepare.sh` before invoking Cargo directly.

### Upgrading from OP Forge

Open **OP Nova.app**. The editor uses your previous default project and settings in place when their respective new directories are absent. Custom projects still open from the project menu. If an MCP client points to the old app, copy the updated configuration from **开发者工具** to use the new executable path.

## Workflow

- Write a game brief in `game.md`. Split it into tasks manually or with a model. Review the [queue](docs/screenshots/queue.png) before running a batch.
- Import PNG, JPEG, WebP, an editable OP 3D layer, GLB or self-contained glTF 2.0. Imported models use a static pose. The native builds approximate textures with vertex colors.
- Choose [2D sprites](docs/screenshots/sprites.png) or [3D models](docs/screenshots/model.png). Adjust three skills, one to five waves, attack patterns and the turn limit. Review the draft and apply it to `battle.json`.
- Run `review` to replay a solution and capture frames at two sizes. The current runtime supports single-player turn-based combat. Without an applied battle, the exported app is an asset viewer.
- Export native macOS and iOS simulator apps, an unsigned iOS device IPA or a debug-signed Android APK. Apple targets require Xcode and their SDKs. Android requires SDK 36, Build Tools 36.1.0 and a JDK such as Android Studio's JBR.

## Seven build targets

<p align="center">
  <img src="docs/screenshots/export-menu.png" width="69%" alt="The export menu">
  <img src="docs/screenshots/web-mobile.png" width="20%" alt="The 2D mobile browser layout">
</p>

| CLI target | Output |
| --- | --- |
| `macos` | Apple silicon .app |
| `android` | Debug-signed APK |
| `ios-sim` | Apple silicon simulator .app |
| `ios` | Unsigned device IPA |
| `windows` | Standalone x64 EXE |
| `web` | Static offline folder and ZIP |
| `wechat` | Mini Program source project and ZIP |

```sh
"$nova" --project "$project" package '{"target":"windows"}'
"$nova" --project "$project" package '{"target":"web"}'
"$nova" --project "$project" package '{"target":"wechat"}'
```


The editor runs on macOS. Use **打包应用** to build a standalone unsigned Windows x64 game, an offline Web ZIP, or a WeChat Mini Program project. The Mac release bundles the Windows player. Install Zig 0.15.2 when building the editor from source to include it.

After extraction, open the Web build's index.html directly or serve the folder over HTTP. Import the WeChat project into WeChat DevTools with your own AppID. No account, AppID or deployment credential is included in the public samples. Mini Program testing is offline only.

[Export and release workflow](docs/exports.md) · [GitHub Actions](https://github.com/ZSeven-W/op-nova/actions)

## Local tools and privacy

Press **Cmd + comma** for routing settings. You can set ordered model preferences for planning, prompt editing, image generation, modeling and battle scripting. The editor discovers local CLIs and supports opt-in ACP clients and custom CLI/MCP adapters. External tools, accounts and credentials are not included.

Automatic fallback may send a brief and reference assets to other enabled services and use their quotas. Disable unwanted services or limit each task to an explicit list before working on a sensitive project. Run the CLI with `--help` for all 15 MCP tools. Use `--project DIR mcp` for a stdio server with project write access.

## Continuous integration and delivery

[CI](.github/workflows/ci.yml) builds on pushes, pull requests and version tags. Windows runners launch the exported players. Linux runs offline browser tests and WeChat page logic. The [release workflow](.github/workflows/release.yml) checks the tested commit and file digests before publishing. For repackaged releases use the explicitly named source archive above. GitHub’s automatic source links continue to point at the original tag.

## Tests

```sh
cargo test --release --locked
python3 scripts/integration.py target/release/op-nova
python3 scripts/check-dispatch.py target/release/op-nova
```

Licensed under [MIT](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.txt) and [asset prompts](docs/prompts.md).
