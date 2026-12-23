mod acp;
mod api;
mod art;
mod backdrop;
mod battle;
mod design;
mod desktop;
mod discovery;
mod dispatch;
mod dispatch_panel;
mod imported;
mod library;
mod package;
mod portable;
mod review;
mod routing;
mod samples;
mod studio;
mod tools;
mod ui;
mod win_export;
use anyhow::Result;
use library::{Library, default_dir};
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    let mut root = default_dir();
    if args.first().is_some_and(|a| a == "--project") {
        anyhow::ensure!(args.len() > 1, "缺少项目路径");
        root = args[1].clone().into();
        args.drain(..2);
    }
    let command = args.first().map(String::as_str).unwrap_or("gui");
    if matches!(command, "-h" | "--help" | "help") {
        println!(
            "OP Forge {}\nUsage: op-forge [--project DIR] [gui | init | mcp | COMMAND '[JSON object]']\n{}",
            env!("CARGO_PKG_VERSION"),
            serde_json::to_string_pretty(&api::schema())?
        );
        return Ok(());
    }
    let lib = Library::open(&root, root == default_dir() || command == "init")?;
    match command {
        "acp-enable" | "acp-disable" => {
            println!(
                "{}",
                acp::configure(
                    args.get(1).ok_or_else(|| anyhow::anyhow!("需要 ACP 名称"))?,
                    command == "acp-enable"
                )?
            );
            Ok(())
        }
        "mcp" => api::serve(&lib),
        "gui" => desktop::run(lib),
        "capture" => desktop::capture(
            lib,
            args.get(1).map(String::as_str).unwrap_or("forge.png"),
            args.iter().any(|v| v == "small"),
            args.iter().find_map(|v| v.parse::<usize>().ok()),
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
