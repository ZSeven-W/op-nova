<p align="center"><img src="assets/nova.png" alt="OP Nova" width="104"></p>
<h1 align="center">OP Nova · 星启</h1>
<p align="center">An AI-native game engine for 2D and 3D games, from the first gameplay idea to a playable export.</p>
<p align="center"><a href="https://github.com/ZSeven-W/op-nova/releases/tag/v0.1.1">Download v0.1.1</a> · <a href="README.md">简体中文</a> · <a href="examples/orbital-defense">Example project</a> · <a href="LICENSE">MIT</a></p>

<p align="center">
  <a href="https://github.com/ZSeven-W/op-nova/actions/workflows/ci.yml"><img alt="Build and test" src="https://github.com/ZSeven-W/op-nova/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/ZSeven-W/op-nova/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/ZSeven-W/op-nova?color=8054ed"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-29aa92"></a>
</p>

![The Orbital Defense battle editor](docs/screenshots/battle.png)

**Version 0.1.1 includes a real-time survival game and a turn-based combat editor.** Build encounters with 2D sprites or 3D models. The engine resolves each turn, searches for a winning sequence and exports games that run offline on desktop, mobile, the web and WeChat.

You and your AI tools work on the same project. For example, arrange three waves of enemies in the editor, have an agent draft skills through the CLI or MCP, then playtest and adjust the damage before applying the draft. You can choose different models for planning, art, modeling and battle scripts, or work entirely by hand.

OP Nova is written in Rust. [Jian UI](https://github.com/ZSeven-W/jian) renders the editor and 3D viewport. [OP Studio](https://github.com/ZSeven-W/op-studio) supplies model editing and GLB export. The desktop editor currently has a Chinese interface.

## Get the editor

| Host | Download | Start |
| --- | --- | --- |
| Apple silicon · macOS 14+ | [Mac ZIP](https://github.com/ZSeven-W/op-nova/releases/download/v0.1.1/OP-Nova-v0.1.1-macOS-arm64.zip) | Move OP Nova.app to Applications. The build is ad-hoc signed and has not been notarized. |
| Windows 10/11 x64 | [Windows ZIP](https://github.com/ZSeven-W/op-nova/releases/download/v0.1.1/OP-Nova-v0.1.1-Windows-x64.zip) | Extract the entire archive and launch OP Nova.exe. It is unsigned. |
| Linux x86-64 | [Linux tar.gz](https://github.com/ZSeven-W/op-nova/releases/download/v0.1.1/OP-Nova-v0.1.1-Linux-x64.tar.gz) | Extract and run ./op-nova from the op-nova directory on a graphical desktop. |

[Source for this build](https://github.com/ZSeven-W/op-nova/releases/download/v0.1.1/OP-Nova-v0.1.1-source.tar.gz) · [SHA-256 checksums](https://github.com/ZSeven-W/op-nova/releases/download/v0.1.1/SHA256SUMS)

Linux builds target Ubuntu 24.04. Install a graphics driver, CJK fonts, zenity, xdg-utils and either wl-clipboard or xclip.

## Play Star Surge

Select **星潮突围** on the start screen. Move with WASD, the arrow keys or a mouse drag. Weapons auto-target. Press Space to dash, collect crystals and choose upgrades with 1–3. F8 plays a live automated run. Move to take control. Use P to pause, R to restart and Esc to return to the editor.

![Star Surge](docs/screenshots/survival.jpg)

Press Tab to adjust speed, enemy density and boss timing. Save these in survival.json or package a standalone game for your current desktop platform. The cross-platform export table below applies to the turn-based editor and gallery.

## Play and record Orbital Defense

Choose 2D or 3D and open **打开示例 · 轨道防线** from the project menu for a fresh editable project. Press **F8** to replay a winning sequence against three different ships. Press **1**, **2** or **3** to take over. **Tab** toggles immersive play and **Esc** returns to editing. No AI account is required.

![Boss encounter in the editor](docs/screenshots/replay.jpg)

To create a 1080p, 30 fps walkthrough from the editor renderer, run `python3 scripts/record-demo.py --binary /path/to/op-nova --output demo.mp4` with FFmpeg installed. It records Star Surge by default. Add `--demo orbital` for Orbital Defense.

To reproduce Orbital Defense from a source checkout, run these commands on macOS with Git, Xcode and stable Rust installed.

```sh
git clone https://github.com/ZSeven-W/op-nova.git
cd op-nova
scripts/bundle.sh
nova="$PWD/out/OP Nova.app/Contents/MacOS/op-nova"
projects="$(mktemp -d)"
"$nova" --project "$projects" demo 3D
project="$projects/轨道防线"
"$nova" --project "$project" battle '{"op":"simulate","actions":[1,2,1,1,3,1,1,3,2,2,3]}'
"$nova" --project "$project" gui
```

Compare the [game brief](examples/orbital-defense/game.md), [battle rules](examples/orbital-defense/battle.json) and [winning sequence](examples/orbital-defense/solution.json). The sample ends in victory on turn 11 with 33 HP. Try lowering the turn limit from 18 to 10 and run the solver again. Can you still defend the station?

The build script fetches the required source modules at pinned public Git commits. If you already have both Git repositories, set `OP_REPO` and `JIAN_REPO` to use them. Run `scripts/prepare.sh` before invoking Cargo directly.

### Performance profiling

Use the [`$nova-performance` skill](.agents/skills/nova-performance/SKILL.md) to investigate frame pacing, memory and recording overhead. Match camera paths and quality settings, then measure drawing, readback and encoding separately. The [comparison script](.agents/skills/nova-performance/scripts/compare.py) checks frame order and summarizes repeated runs.

`scripts/prepare.sh` pins [OP Studio](https://github.com/ZSeven-W/op-studio) and reads the exact [Jian UI](https://github.com/ZSeven-W/jian) revision from its `vendor/jian` submodule. Animation previews, shadows, and capture use the upstream implementations. Dependency updates replace `.deps/op`. Make source changes in the upstream repositories.

### Upgrading from OP Forge

Open **OP Nova.app**. The editor uses your previous default project and settings in place when their respective new directories are absent. Custom projects still open from the project menu. If an MCP client points to the old app, copy the updated configuration from **开发者工具** to use the new executable path.

## Workflow

- Write a game brief in `game.md`. Split it into tasks manually or with a model. Review the [queue](docs/screenshots/queue.png) before running a batch.
- Import PNG, JPEG, WebP, an editable OP 3D layer, GLB or self-contained glTF 2.0. Imported models use a static pose. The native builds approximate textures with vertex colors.
- Choose [2D sprites](docs/screenshots/sprites.png) or [3D models](docs/screenshots/model.png). Adjust three skills, one to five waves, attack patterns and the turn limit. Review the draft and apply it to `battle.json`.
- Run `review` to replay a solution and capture frames at two sizes. The current runtime supports single-player turn-based combat. Without an applied battle, the exported app is an asset viewer.
- Export native macOS and iOS simulator apps, an unsigned iOS device IPA or a debug-signed Android APK. Apple targets require Xcode and their SDKs. Android requires SDK 36, Build Tools 36.1.0 and a JDK such as Android Studio's JBR.

## Game exports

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
| `linux` | Linux.zip with a native x86-64 GTK 3 player |
| `web` | Static offline folder and ZIP |
| `wechat` | Mini Program source project and ZIP |

```sh
"$nova" --project "$project" package '{"target":"windows"}'
"$nova" --project "$project" package '{"target":"web"}'
"$nova" --project "$project" package '{"target":"wechat"}'
```


Every editor can build games for Windows, Linux, Android, offline Web and WeChat Mini Programs. Apple targets require a Mac with Xcode. For Android, install SDK 36, Build Tools 36.1.0 and JDK 17 or newer. Set ANDROID_HOME and OP_NOVA_JAVA_HOME for nonstandard installations.

Open the extracted Web build’s index.html directly. Import the WeChat project into WeChat DevTools with your own AppID. Mini Program verification is offline only.

[Export and release workflow](docs/exports.md) · [GitHub Actions](https://github.com/ZSeven-W/op-nova/actions)

## Local tools and privacy

Press **Cmd + comma** on macOS or **Ctrl + comma** on Windows and Linux for routing settings. You can set ordered model preferences for planning, prompt editing, image generation, modeling and battle scripting. The editor discovers local CLIs and supports opt-in ACP clients and custom CLI/MCP adapters. External tools, accounts and credentials are not included.

Automatic fallback may send a brief and reference assets to other enabled services and use their quotas. Disable unwanted services or limit each task to an explicit list before working on a sensitive project. Run the CLI with `--help` for all 15 MCP tools. Use `--project DIR mcp` for a stdio server with project write access.

## Continuous integration and delivery

[CI](.github/workflows/ci.yml) builds on GitHub-hosted Apple silicon Macs, Windows and Linux. The [release workflow](.github/workflows/release.yml) verifies all three builds and test results for the same revision. It publishes only the three editors, matching source archive and checksums. For a repackaged version, GitHub’s automatic source links still point at the original tag.

## Tests

```sh
cargo test --release --locked
python3 scripts/integration.py target/release/op-nova
python3 scripts/check-dispatch.py target/release/op-nova
```

Licensed under [MIT](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.txt) and [asset prompts](docs/prompts.md).
