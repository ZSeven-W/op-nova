<p align="center"><img src="assets/forge.png" alt="" width="84"></p>
<h1 align="center">OP Forge</h1>
<p align="center">Design, playtest and export turn-based battles in 2D and 3D.</p>
<p align="center"><a href="https://github.com/ZSeven-W/op-forge/releases/tag/v0.1.0">Download v0.1.0</a> · <a href="README.md">简体中文</a> · <a href="examples/orbital-defense">Example project</a> · <a href="LICENSE">MIT</a></p>

![The Orbital Defense battle editor](docs/screenshots/battle.png)

OP Forge is a native Rust editor for Apple silicon Macs running macOS 14 or later. [Jian UI](https://github.com/ZSeven-W/jian) renders the interface and 3D viewport. [OP Studio](https://github.com/ZSeven-W/op-studio) provides editable model parts and GLB export. The user interface is currently in Chinese.

## Try the example

Download the [Mac ZIP](https://github.com/ZSeven-W/op-forge/releases/download/v0.1.0/OP-Forge-v0.1.0-macOS-arm64.zip) or build from source. The macOS build is ad-hoc signed and has not been notarized by Apple.

Select **打开现有工作台** and then **战斗**. Use **1**, **2** and **3** to attack, guard and spend energy. Press **Tab** to hide the editor and **Esc** to return. The built-in encounter works offline without an AI account.

To reproduce Orbital Defense from a source checkout, run these commands on macOS with Git, Xcode and stable Rust installed.

```sh
git clone https://github.com/ZSeven-W/op-forge.git
cd op-forge
scripts/bundle.sh
forge="$PWD/out/OP Forge.app/Contents/MacOS/op-forge"
project="$(mktemp -d)/Orbital Defense"
cp -R examples/orbital-defense "$project"
"$forge" --project "$project" battle '{"op":"simulate","actions":[1,2,1,1,3,1,1,3,2,2,3]}'
"$forge" --project "$project" gui
```

The sample ends in victory on turn 11 with 33 HP. The script fetches only the required source modules at pinned public Git commits. If you already have both Git repositories, set `OP_REPO` and `JIAN_REPO` to use them. Run `scripts/prepare.sh` before invoking Cargo directly.

## Workflow

- Write a game brief in `game.md`. Split it into tasks manually or with a model. Review the [queue](docs/screenshots/queue.png) before running a batch.
- Import PNG, JPEG, WebP, an editable OP 3D layer, GLB or self-contained glTF 2.0. Imported models use a static pose. The native builds approximate textures with vertex colors.
- Choose [2D sprites](docs/screenshots/sprites.png) or [3D models](docs/screenshots/model.png). Adjust three skills, one to five waves, attack patterns and the turn limit. Review the draft and apply it to `battle.json`.
- Run `review` to replay a solution and capture frames at two sizes. The current runtime supports single-player turn-based combat. Without an applied battle, the exported app is an asset viewer.
- Export native macOS and iOS simulator apps, an unsigned iOS device IPA or a debug-signed Android APK. Apple targets require Xcode and their SDKs. Android requires SDK 36, Build Tools 36.1.0 and a JDK such as Android Studio's JBR.

## Additional export targets

The editor runs on macOS. Use **打包应用** to build a standalone unsigned Windows x64 game, an offline Web ZIP, or a WeChat Mini Program project. The Mac release bundles the Windows player. Install Zig 0.15.2 when building the editor from source to include it.

After extraction, open the Web build's index.html directly or serve the folder over HTTP. Import the WeChat project into WeChat DevTools with your own AppID. No account, AppID or deployment credential is included in the public samples. Mini Program testing is offline only.

[Export and release workflow](docs/exports.md) · [GitHub Actions](https://github.com/ZSeven-W/op-forge/actions)

## Local tools and privacy

Press **Cmd + comma** for routing settings. You can set ordered model preferences for planning, prompt editing, image generation, modeling and battle scripting. The editor discovers local CLIs and supports opt-in ACP clients and custom CLI/MCP adapters. External tools, accounts and credentials are not included.

Automatic fallback may send a brief and reference assets to other enabled services and use their quotas. Disable unwanted services or limit each task to an explicit list before working on a sensitive project. Run the CLI with `--help` for all 15 MCP tools. Use `--project DIR mcp` for a stdio server with project write access.

## Tests

```sh
cargo test --release --locked
python3 scripts/integration.py target/release/op-forge
python3 scripts/check-dispatch.py target/release/op-forge
```

Licensed under [MIT](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.txt) and [asset prompts](docs/prompts.md).
