<p align="center"><img src="assets/nova.png" alt="OP Nova" width="104"></p>
<h1 align="center">OP Nova · 星启</h1>
<p align="center">An AI-native game engine for 2D and 3D games, from the first gameplay idea to a playable export.</p>
<p align="center"><a href="https://github.com/ZSeven-W/op-nova/releases/tag/v0.3.2">Download v0.3.2</a> · <a href="README.md">简体中文</a> · <a href="examples/orbital-defense">Example project</a> · <a href="ROADMAP.md">Roadmap (中文)</a> · <a href="LICENSE">MIT</a></p>

<p align="center">
  <a href="https://github.com/ZSeven-W/op-nova/actions/workflows/ci.yml"><img alt="Build and test" src="https://github.com/ZSeven-W/op-nova/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/ZSeven-W/op-nova/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/ZSeven-W/op-nova?color=8054ed"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-29aa92"></a>
</p>

![OP Nova's English start screen](docs/screenshots/start-en.png)

**Describe what players do and press F5 to play.** OP Nova 0.3.2 generates project-specific rules, controls and artwork tasks. Build a convoy escort, a first-person extraction game or a two-lane siege from the same editor. The editor supports 18 interface languages.

You work in the visual editor. AI agents use the CLI or one of 16 MCP tools to work on the same project. Start with a game brief, let an agent break it into tasks, and choose different models for planning, art, 3D modeling and combat rules. Generate assets in parallel, edit the results and playtest a draft before applying it.

OP Nova is written in Rust. [Jian UI](https://github.com/ZSeven-W/jian) renders the editor and 3D viewport. [OP Studio](https://github.com/ZSeven-W/op-studio) supplies model editing and GLB export.

**Play first** · Start in an empty project with **Play & edit**. No account or model setup is needed. Press Esc to adjust the speed, target or health, then F5 to replay. Type a brief or paste a reference to switch to AI generation. [First game](docs/first-game.md) · [Benchmark](benchmarks/field/README.md) · [Godot feature comparison](docs/godot-coverage.md)

**[Roadmap](ROADMAP.md)** · Recent projects and restorable versions come first, followed by direct 2D and 3D level editing, reproducible input tests, and save games. These are proposals. The [draft editor](docs/try-changes.md) and [phone playtests](docs/phone-playtest.md) are already on `main` after v0.3.2.

**Switch languages** from the start screen or project menu. Choose one of [18 languages](docs/languages.md) or use the system default. New examples, AI output instructions and bundled player labels follow this setting. Switching languages leaves existing project text, scripts and filenames unchanged.

**Play in your browser** · [Lotus Koi](https://zseven-w.github.io/op-nova/koi/) · [Four games in 2D and 3D](https://zseven-w.github.io/op-nova/) · [Desktop frame times](https://zseven-w.github.io/op-nova/#metrics)

## Get the editor

| Host | Download | Start |
| --- | --- | --- |
| Apple silicon · macOS 14+ | [Mac ZIP](https://github.com/ZSeven-W/op-nova/releases/download/v0.3.2/OP-Nova-v0.3.2-macOS-arm64.zip) | Move OP Nova.app to Applications. The build is ad-hoc signed and has not been notarized. |
| Windows 10/11 x64 | [Windows ZIP](https://github.com/ZSeven-W/op-nova/releases/download/v0.3.2/OP-Nova-v0.3.2-Windows-x64.zip) | Extract the entire archive and launch OP Nova.exe. It is unsigned. |
| Linux x86-64 | [Linux tar.gz](https://github.com/ZSeven-W/op-nova/releases/download/v0.3.2/OP-Nova-v0.3.2-Linux-x64.tar.gz) | Extract and run ./op-nova from the op-nova directory on a graphical desktop. |

[Source for this build](https://github.com/ZSeven-W/op-nova/releases/download/v0.3.2/OP-Nova-v0.3.2-source.tar.gz) · [SHA-256 checksums](https://github.com/ZSeven-W/op-nova/releases/download/v0.3.2/SHA256SUMS)

Linux builds target Ubuntu 24.04. Install a graphics driver, CJK fonts, zenity, xdg-utils and either wl-clipboard or xclip.

## Play Star Surge

Select **Star Surge** (星潮突围) on the start screen. Move with WASD, the arrow keys or a mouse drag. Weapons auto-target. Press Space to dash, collect crystals and choose upgrades with 1–3. F8 plays a live automated run. Move to take control. Use P to pause, R to restart and Esc to return to the editor.

![Star Surge](docs/screenshots/survival-en.png)

Press Tab to adjust speed, enemy density and boss timing. Save these in survival.json or package a standalone game for your current desktop platform. The cross-platform export table below applies to the turn-based editor and gallery.

## Play and record Orbital Defense

Select 2D or 3D, then choose **Open Orbital Defense** (打开示例 · 轨道防线) from the project menu for a fresh editable project. Press **F8** to replay a winning sequence against three different ships. Press **1**, **2** or **3** to take over. **Tab** toggles immersive play and **Esc** returns to editing. No AI account is required.

![Orbital Defense in the battle editor](docs/screenshots/battle-en.png)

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

The CLI uses the saved language when available. Set `OP_NOVA_LANG=zh-CN` for scripts that expect the original Chinese project name. Open the example from the English editor for the [English brief and task list](examples/orbital-defense/plan.en.json).

Compare the [game brief](examples/orbital-defense/game.md), [battle rules](examples/orbital-defense/battle.json) and [winning sequence](examples/orbital-defense/solution.json). The sample ends in victory on turn 11 with 33 HP. Try lowering the turn limit from 18 to 10 and run the solver again. Can you still defend the station?

The build script fetches the required source modules at pinned public Git commits. If you already have both Git repositories, set `OP_REPO` and `JIAN_REPO` to use them. Run `scripts/prepare.sh` before invoking Cargo directly.

### Performance profiling

Use the [`$nova-performance` skill](.agents/skills/nova-performance/SKILL.md) to investigate frame pacing, memory and recording overhead. Match camera paths and quality settings, then measure drawing, readback and encoding separately. The [comparison script](.agents/skills/nova-performance/scripts/compare.py) checks frame order and summarizes repeated runs.

`scripts/prepare.sh` pins [OP Studio](https://github.com/ZSeven-W/op-studio/commit/c0f8433121b75c0845e28c46d870f8fe5f5beb6e) and [Jian UI 0.5.0](https://github.com/ZSeven-W/jian/tree/v0.5.0) separately. Studio still declares Jian 0.2.x. Only the staged Studio manifest under `.deps/op` is adjusted so both projects build against the same Jian sources. Changing either pin refreshes the cache and leaves upstream working trees untouched.

### Visual references and 3D

Paste an image or a copied video file into the brief with **Cmd+V** or **Ctrl+V**, or drop files on the editor. Add up to four references. The per-file limits are 64 MiB for images and 1 GiB for movies. A visual planner receives re-encoded images and up to four ordered stills per video. Original movies, audio and the reference directory stay out of game packages. macOS uses AVFoundation when possible. Other desktop platforms and unsupported movie formats need FFmpeg and ffprobe.

Leave the dimension on **Auto** to infer 2D or a depth-tested 3D scene. Portrait and landscape layouts are supported. Camera, lighting, fog, geometry and imported meshes share a Jian viewport. Mechanics that are invisible in a screenshot are inferred.

### Character motion

The [built-in character rig](docs/movement.md) uses individual foot contacts, knee bends, independent aiming and recoil. Use `g.actor` with a stable ID and pass the ground speed for scrolling tracks.

[Script geometry and pointer picking](docs/geometry.md) cover cylinders, cones, hollow rings, HUD outlines and aiming at a horizontal plane. Web exports use soft directional shadows on compatible WebGL2 devices.

### Upgrading from OP Forge

Open **OP Nova.app**. The editor uses your previous default project and settings in place when their respective new directories are absent. Custom projects still open from the project menu. If an MCP client points to the old app, copy the updated configuration from **Developer tools** (开发者工具) to use the new executable path.

## Workflow

- Describe the gameplay and click **Generate game**. Nova creates rules, controls and an art plan in `plan.json`. New projects use a QuickJS runtime with engine drawing and input functions. Only play projects you trust.
- Click **▷ F5**, press **F5**, or run `op-nova --project DIR play`. Press **P** to pause or **Esc** to return.
- **Generate art** shows the proposed work and providers before requests are sent. The queue supports up to five parallel jobs, including multiple jobs on one provider. Provider usage may incur charges.
- Scripted games support local desktop builds, offline Web and game platform packages. Apply a battle script before using the cross-platform battle exporter.
- Open **Project → Software update** for stable release checks and optional installation on quit. The updater requires system curl, a writable installation folder and the complete app. Upgrade from 0.1.x manually once.
- Import PNG, JPEG, WebP, an editable OP 3D layer, GLB/glTF 2.0 (preserving textures, PBR materials, and skeletal animations on Desktop, Web, and WeChat exports), WAV audio, or an existing Godot 4.x project (`op-nova import-godot`).
- Choose [2D sprites](docs/screenshots/sprites.png) or [3D models](docs/screenshots/model-en.png). Adjust three skills, one to five waves, attack patterns and the turn limit. Review the draft and apply it to `battle.json`.
- Run `review` to replay a solution and capture frames at two sizes. The legacy exporter supports applied turn-based battles and asset galleries.
- Export native macOS and iOS simulator apps, an unsigned iOS device IPA or a debug-signed Android APK. Apple targets require Xcode and their SDKs. Android requires SDK 36, Build Tools 36.1.0 and a JDK such as Android Studio's JBR.

### Try changes on an existing game

**Available on `main` after v0.3.2.** Open Deep Echoes, select **Try changes** and ask for two extra seconds at each buoy and a rescue target of four. Switch between **Original** and **Draft** and press **F5** to play each version. Apply the changes when ready, or [export a separate Web draft](docs/try-changes.md#try-changes).

### Playtest on a phone

**Development build.** Choose the phone icon next to F5, start a local session and scan the code on the same trusted Wi-Fi. Players can attach a screenshot or a six-second clip and mark a spot. Review it frame by frame, save an offline report and bring the note and coordinates into a draft. No media goes to AI. [Phone setup and controls](docs/phone-playtest.md#phone-playtests)

### Core engine subsystems on `main` (after v0.3.2)

- **Audio DSP, compressed audio, saves & animation**: 48 kHz cross-platform mixer with 3D spatial sound and per-bus real-time DSP (`g.audio.effect`: Biquad lowpass/highpass, drive, stereo ping-pong delay, Schroeder reverb), pure-Rust PCM/Float/4-bit IMA-ADPCM WAV + macOS `ExtAudioFile` MP3/M4A/AAC/FLAC + Web/WeChat MP3/OGG/AAC decoding, versioned save slots (`g.save`), animation state machines, tweens & keyframe tracks (`g.anim`), and full glTF/GLB PBR + skeletal playback (`g.model(..., anim)`). See [Audio, Save & Animation](docs/audio-and-save.md).
- **2D/3D physics (angular, sleep & joints), particles, TileMap, 3D lighting/skybox/IBL & fast script draw**: Deterministic 2D/3D rigid-body physics with full 3D inertia tensors, sleeping islands, `Ball`/`Hinge`/`Spring`/`Distance` joints, CCD, heightfields, BVH-accelerated concave `trimesh` colliders and slope/stair `moveAndSlide` (`g.phys2d`, `g.phys3d`), native 16,384-particle 2D/3D engine (`g.particles`), built-in 2D TileMap with auto-merged physics baking (`g.tilemap`), A*/NavMesh/FlowField/ORCA crowd navigation (`g.nav`), up to 8 dynamic point/spot lights + procedural Skybox/IBL + ACES HDR (`g.pointLight`, `g.spotLight`, `g.sky`, `g.tonemap`), `g.material` PBR & animated 3D surface presets (`water`/`foliage`/`dissolve`/`toon`/`hologram`), GPU blur/glass `g.postfx`, hardware GPU fragment shaders (`g.shader.define` / `defineCode`), raw QuickJS C fast `g.rect`, and single-call `Float32Array` batching (`g.rects`, `g.circles`, `g.sprites`, `g.boxes`, `g.spheres`).
- **Cross-platform native gamepad, declarative UI, F2 Gizmo/Prefab editor, live profiler, rollback netcode & OpenXR/WebXR**: Zero-dep macOS `IOKit` HID / Windows XInput + rumble / Linux `/dev/input/js` / Web Gamepad and remappable actions (`g.input`, `i.pads`), declarative player UI (`g.ui`), `F2` visual level editor with interactive `W`/`E`/`R` Transform Gizmo, Inspector HUD, parent-child hierarchy, prefabs & 64-step Undo/Redo (`level.json` + CLI/MCP), `F3` live frame profiler (`g.prof`), room-isolated WebSocket + built-in deterministic **rollback netcode** (`g.net`, `g.net.rollback`), and dynamic OpenXR 1.0 / WebXR 6DoF + stereo XR (`g.xr`, `i.xr`, `i.pose`). See [Physics, Navigation & Extensions](docs/physics-and-nav.md).
- **Godot 4.x importer & GDScript transpiler**: Run `op-nova import-godot <dir> [--scene res://...]` (or MCP `import`) to migrate scenes, transforms, PBR materials, models, `ConcavePolygonShape3D` BVH trimeshes, physics bodies and audio, and auto-transpile `.gd` scripts into `godot-transpiled/*.js` with a migration report. See [Godot Import Guide](docs/godot-import.md) and [Godot Parity & Benchmarks](docs/godot-coverage.md).

## Turn-based game and gallery exports

<p align="center">
  <img src="docs/screenshots/build-en.png" width="69%" alt="The export menu">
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

**Creator platforms in v0.3.2** · Generate a project brief, screenshots for real-time games and supported assets for YouTube Playables Builder, Google Playground, Unity Spark, Roblox Build and Meta Horizon. YouTube also gets a Playables SDK bundle and Quest gets a windowed PWA. Existing Roblox Studio places support a separately confirmed, unpublished revision. [Import steps and platform limits](docs/game-platforms.md)

**Game platforms** — Choose **Build → Game platforms** to prepare a local package for Douyin, RedNote MiniTool, WeChat Games, Bilibili Toy or TapTap H5. Uploading requires a separate confirmation and a signed-in platform CLI. Toy stops at preview. TapTap creates a development version. Douyin may start first-screen checks. For RedNote CLI versions without upload access, use Creator Center. See the [platform guide in Chinese](docs/game-platforms.md) for the CLI and MCP workflow.

Open the extracted Web build’s index.html directly. Import the WeChat project into WeChat DevTools with your own AppID. Mini Program verification is offline only.

[Export and release workflow](docs/exports.md) · [GitHub Actions](https://github.com/ZSeven-W/op-nova/actions)

## Local tools and privacy

**Set up AI** · Open **Set up AI** on the start screen, or **AI setup** in Model routing. Check local tools and sign-in, then review the assignments. Finishing setup returns to your draft or queue. Select Generate or Start again to submit the task. Offline play and CLI/MCP workflows stay available without the wizard.

Press **Cmd + comma** on macOS or **Ctrl + comma** on Windows and Linux for routing settings. You can set ordered model preferences for planning, prompt editing, image generation, modeling and battle scripting. The editor discovers local CLIs and supports opt-in ACP clients and custom CLI/MCP adapters. External tools, accounts and credentials are not included.

Automatic fallback may send a brief and reference assets to other enabled services and use their quotas. Disable unwanted services or limit each task to an explicit list before working on a sensitive project. Run the CLI with `--help` for all 16 MCP tools. Use `--project DIR mcp` for a stdio server with project write access.

## Continuous integration and delivery

[CI](.github/workflows/ci.yml) builds on GitHub-hosted Apple silicon Macs, Windows and Linux. The [release workflow](.github/workflows/release.yml) verifies all three builds and test results for the same revision. It publishes only the three editors, matching source archive and checksums. For a repackaged version, GitHub’s automatic source links still point at the original tag.

## Tests

```sh
cargo test --release --locked
python3 scripts/integration.py target/release/op-nova
python3 scripts/check-dispatch.py target/release/op-nova
```

Licensed under [MIT](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.txt) and [asset prompts](docs/prompts.md).
