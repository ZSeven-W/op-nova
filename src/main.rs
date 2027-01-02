#![cfg_attr(windows, windows_subsystem = "windows")]
#[macro_use]
mod i18n;
mod acp;
mod android;
mod api;
mod art;
mod audio;
mod backdrop;
mod battle;
mod creator;
mod demo;
mod design;
mod desktop;
mod discovery;
mod dispatch;
mod dispatch_panel;
mod export_i18n;
mod feedback;
mod feedback_report;
mod gamepad;
mod gltf_normalize;
mod godot_import;
mod imported;
mod level_edit;
mod library;
mod mini;
mod motion;
mod multiplayer;
mod native_export;
mod nav;
mod package;
mod particles;
mod phone;
mod phone_http;
#[cfg(test)]
mod phone_tests;
mod physics2d;
mod physics3d;
mod platform;
mod play;
#[cfg(test)]
mod play_tests;
mod portable;
mod program;
mod project;
mod publish;
mod references;
mod review;
mod roblox;
mod routing;
mod samples;
mod save;
mod sculpt;
mod setup;
#[cfg(test)]
mod setup_tests;
mod shader_dsl;
mod space;
mod star_pack;
mod starter;
#[cfg(test)]
mod starter_tests;
mod studio;
mod survival;
mod swim;
mod tools;
mod trial;
mod trial_editor;
#[cfg(test)]
mod trial_tests;
mod tuning;
mod ui;
mod update;
mod xr;
use anyhow::Result;
use library::{Library, default_dir};
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.first().is_some_and(|a| a == "--nova-install") {
        return update::helper(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "--nova-version" || a == "--version") {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "--check-update") {
        println!("{}", update::latest()?.version);
        return Ok(());
    }
    if let Some(dir) = star_pack::game_resources(&std::env::current_exe()?) {
        i18n::init();
        return desktop::standalone(Library(dir), args.iter().any(|v| v == "--smoke-test"));
    }
    let mut root = default_dir();
    if args.first().is_some_and(|a| a == "--project") {
        anyhow::ensure!(args.len() > 1, crate::i18n::tr("缺少项目路径", "Missing project path"));
        root = args[1].clone().into();
        args.drain(..2);
    }
    let command = args.first().map(String::as_str).unwrap_or("gui");
    if matches!(
        command,
        "gui" | "play" | "capture" | "review" | "survival" | "survival-frames" | "demo-frames"
    ) {
        i18n::init();
    }
    // Explicit overrides also work for headless exports. Without one, CLI and
    // MCP retain their historical language unless a preference has been saved.
    i18n::init_commands();
    if matches!(command, "-h" | "--help" | "help") {
        println!(
            "OP Nova {}\nUsage: op-nova [--project DIR] [gui [--setup-ai] | play [--draft] | playtest [--draft] [--bind IP] [--save-feedback] | import-godot DIR [--scene RES] | init | mcp | survival [--auto] | survival-export | demo [2D|3D] | capture FILE [small] [8] [--draft] | COMMAND '[JSON object]']\n{}",
            env!("CARGO_PKG_VERSION"),
            serde_json::to_string_pretty(&api::schema())?
        );
        return Ok(());
    }
    if command == "demo" {
        let sample = demo::create(&root, args.iter().any(|s| s == "2D"))?;
        println!("{}", serde_json::json!({"project":sample.0}));
        return Ok(());
    }
    let lib = Library::open(&root, root == default_dir() || command == "init")?;
    match command {
        "acp-enable" | "acp-disable" => {
            println!(
                "{}",
                acp::configure(
                    args.get(1).ok_or_else(|| anyhow::anyhow!(crate::i18n::tr(
                        "需要 ACP 名称",
                        "ACP name required"
                    )))?,
                    command == "acp-enable"
                )?
            );
            Ok(())
        }
        "mcp" => api::serve(&lib),
        "import-godot" => {
            let src = args.get(1).ok_or_else(|| anyhow::anyhow!("Missing Godot project directory"))?;
            let scene = args.windows(2).find(|w| w[0] == "--scene").map(|w| w[1].as_str());
            let report = godot_import::import_godot_project(&lib, std::path::Path::new(src), scene)?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            Ok(())
        }
        "level" => {
            let payload: serde_json::Value = match args.get(1) {
                Some(raw) => serde_json::from_str(raw)?,
                None => serde_json::json!({"action": "doc"}),
            };
            println!("{}", serde_json::to_string_pretty(&level_edit::api(&lib, &payload)?)?);
            Ok(())
        }
        "playtest" => phone::cli(&lib, &args[1..]),
        "play" => desktop::play(
            lib,
            args.iter().any(|a| a == "--smoke-test"),
            args.iter().any(|a| a == "--draft"),
        ),
        "gui" => desktop::launch(
            lib,
            args.iter().any(|a| a == "--smoke-test"),
            if args.iter().any(|a| a == "--setup-ai") {
                desktop::Startup::Setup
            } else {
                desktop::Startup::Editor
            },
        ),
        "survival-frames" => survival::frames(lib),
        "survival-export" => {
            let cfg = survival::Config::load(&lib)?;
            println!(
                "{}",
                serde_json::json!({"path":star_pack::pack(&lib,&cfg)?,"target":std::env::consts::OS})
            );
            Ok(())
        }
        "survival" => desktop::launch(
            lib,
            args.iter().any(|a| a == "--smoke-test"),
            desktop::Startup::Survival { auto: args.iter().any(|v| v == "--auto") },
        ),
        "demo-frames" => demo::frames(lib),
        "capture" => desktop::capture(
            lib,
            args.get(1).map(String::as_str).unwrap_or("nova.png"),
            args.iter().any(|v| v == "small"),
            args.iter().skip(2).find_map(|v| v.parse::<usize>().ok()),
            args.iter().any(|v| v == "--draft"),
        ),
        name => {
            let params = serde_json::from_str(args.get(1).map(|v| v.as_str()).unwrap_or("{}"))?;
            println!(
                "{}",
                serde_json::to_string_pretty(&api::call(
                    &lib,
                    if name == "init" { "assets" } else { name },
                    &params
                )?)?
            );
            Ok(())
        }
    }
}

#[cfg(test)]
mod checks;
