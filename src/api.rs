use crate::{
    dispatch::generate,
    library::{Library, change_part},
    routing::{self, NAMES as KINDS},
    tools::Settings,
};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};

pub fn schema() -> Vec<Value> {
    let s = json!({"type":"string"});
    let k = json!({"type":"string","enum":KINDS});
    let destinations = [crate::package::TARGETS, crate::publish::CHANNELS].concat();
    let defs = [
        (
            "publish",
            "List platforms or prepare a kit. Only upload a local build after user confirmation. Manual kits cannot be uploaded. For a Roblox save-only revision set appid to Place ID and place to an existing project .rbxl or .rbxlx filename. No public release.",
            json!({"op":{"enum":["list","prepare","upload"]},"target":{"enum":crate::publish::CHANNELS},"appid":s,"dev_id":s,"version":s,"build":s,"place":s,"confirm":{"type":"boolean"}}),
            vec![],
        ),
        (
            "schedule",
            "Preview routing, configure rules, inspect history or run selected zero-based plan indices",
            json!({"op":{"enum":["preview","configure","queue","batch","history"]},"kind":k,"rule":{"type":"object"},"disabled":{"type":"array","items":s},"retry":{"type":"boolean"},"workers":{"type":"integer","minimum":1,"maximum":routing::MAX_WORKERS},"indices":{"type":"array","items":{"type":"integer","minimum":0}},"reference_image":{"type":"boolean"}}),
            vec![],
        ),
        ("review", "Replay the current script and capture a local visual review report", json!({}), vec![]),
        ("acp", "List available and enabled local ACP clients", json!({}), vec![]),
        (
            "package",
            "Package the current desktop prototype, an applied battle or an asset gallery",
            json!({"target":{"type":"string","enum":destinations},"name":s,"appid":s}),
            vec!["target"],
        ),
        (
            "game",
            "Read a game, save a brief, generate a game, bind a project file to an art role, edit level entities (op=level), or tune exposed integer parameters. Set values by ID, null resets a parameter. For script games use op=draft, action=start/status. With its revision use edit (values, bindings or patch), revise (explicitly send a prompt and code to the planner), export (local Web ZIP only), accept or discard. Normal play, package and publish use the saved project.",
            json!({"op":{"enum":["get","save","plan","tune","starter","bind","draft","level"]},"action":{"enum":["start","status","edit","revise","export","accept","discard","doc","list","get","add","set","update","move","duplicate","remove","undo","redo","snap","clear"]},"revision":s,"prompt":s,"patch":{"type":"object"},"bindings":{"type":"object","additionalProperties":{"type":["string","null"]}},"role":s,"file":s,"idea":{"type":"integer","minimum":0,"maximum":3},"values":{"type":"object","additionalProperties":{"type":["integer","null"]}},"brief":s,"dimension":{"enum":["auto","2D","3D"]}}),
            vec![],
        ),
        (
            "battle",
            "Inspect, draft, simulate or apply combat scripts. Actions are one-based skill numbers.",
            json!({"op":{"enum":["get","draft","simulate","apply"]},"script":{"type":"object"},"actions":{"type":"array","items":{"type":"integer"}}}),
            vec![],
        ),
        ("assets", "List project assets", json!({}), vec![]),
        (
            "providers",
            "List configured tools and selected models",
            json!({"refresh":{"type":"boolean"}}),
            vec![],
        ),
        (
            "select",
            "Select a provider and optional model for a task",
            json!({"kind":k,"provider":s,"model":s}),
            vec!["kind", "provider"],
        ),
        ("inspect", "Read an OP Studio model and named parts", json!({"file":s}), vec!["file"]),
        (
            "import",
            "Import a local PNG, JPEG, WebP, WAV audio, OP 3D, GLB, embedded glTF asset, or a Godot 4.x project directory / .tscn scene",
            json!({"path":s,"name":s,"scene":s}),
            vec!["path"],
        ),
        (
            "create",
            "Create an editable OP model from a parts array",
            json!({"name":s,"parts":{"type":"array","items":{"type":"object"}}}),
            vec!["name", "parts"],
        ),
        (
            "patch",
            "Change one named part with an optional expected revision",
            json!({"file":s,"part":s,"patch":{"type":"object"},"revision":{"type":"string"}}),
            vec!["file", "part", "patch"],
        ),
        (
            "generate",
            "Use a configured tool to refine a prompt or make a new image or 3D model",
            json!({"kind":k,"prompt":s,"source":s}),
            vec!["kind", "prompt"],
        ),
        ("export", "Export a GLB or copy an image to Exports", json!({"file":s}), vec!["file"]),
    ];
    defs.into_iter().map(|(name,desc,props,req)|json!({"name":name,"description":desc,"inputSchema":{"type":"object","properties":props,"required":req,"additionalProperties":false}})).collect()
}
pub fn call(lib: &Library, name: &str, args: &Value) -> Result<Value> {
    let s = |key: &str| {
        args[key].as_str().with_context(|| tr_format!("需要字符串 {0}", "Expected a string for {0}", key))
    };
    let kind = || routing::kind(s("kind")?);
    let mut settings = Settings::load()?;
    Ok(match name {
        "publish" => crate::publish::api(lib, args)?,
        "schedule" => crate::dispatch::api(lib, settings, args)?,
        "package" => crate::package::build_with_appid(
            lib,
            s("target")?,
            args["name"].as_str(),
            args["appid"].as_str(),
        )?,
        "review" => crate::review::review(lib)?,
        "battle" => crate::battle::api(lib, args)?,
        "game" if args["op"] == "draft" => crate::trial::api(lib, &settings, args)?,
        "game" if args["op"] == "level" => crate::level_edit::api(lib, args)?,
        "game" => {
            let mut doc = crate::design::Design::load(lib)?;
            match args["op"].as_str().unwrap_or("get") {
                "save" => {
                    if let Some(value) = args["dimension"].as_str() {
                        crate::design::change_dimension(lib, value)?;
                    }
                    doc.replace(lib, s("brief")?.into(), false)?;
                    json!({"brief":doc.text})
                }
                "starter" => {
                    let i = match args.get("idea") {
                        Some(v) => v
                            .as_u64()
                            .filter(|n| *n < 4)
                            .context(crate::i18n::tr("没有此任务", "Task not found"))?
                            as usize,
                        None => 0,
                    };
                    let starter =
                        crate::starter::create(lib, i, args["dimension"].as_str().unwrap_or("auto"))?;
                    json!({"project":starter.0,"plan":crate::design::Design::load(&starter)?.plan})
                }
                "bind" => {
                    let plan = doc
                        .plan
                        .as_ref()
                        .context(crate::i18n::tr("请先生成游戏", "Generate a game first"))?;
                    let (role, file) = (s("role")?, s("file")?);
                    let index = plan
                        .tasks
                        .iter()
                        .position(|t| {
                            !role.is_empty() && crate::project::role(t) == role && t.kind != "battle"
                        })
                        .context(crate::i18n::tr("没有此任务", "Task not found"))?;
                    let asset = lib
                        .list()?
                        .into_iter()
                        .find(|e| e.file == file)
                        .context(crate::i18n::tr("找不到制作结果", "Missing task output"))?;
                    // Refuse a corrupt or renamed file before replacing a working binding.
                    crate::art::Media::load(lib, &asset)?;
                    crate::project::attach(lib, plan, index, file)?;
                    anyhow::ensure!(
                        crate::project::art(lib)?.get(role).is_some_and(|bound| bound == file),
                        crate::i18n::tr(
                            "素材类型与任务不符或项目已更改",
                            "Asset type mismatch or the project changed"
                        )
                    );
                    json!({"role":role,"file":file})
                }
                "tune" => {
                    let plan = doc
                        .plan
                        .as_ref()
                        .context(crate::i18n::tr("请先生成游戏", "Generate a game first"))?;
                    json!({"plan":crate::tuning::tune(lib,plan,&args["values"])?})
                }
                "plan" => generate(lib, &settings, 4, &doc.text, None)?,
                "get" => {
                    json!({"brief":doc.text,"plan":doc.plan,"art":crate::project::art(lib)?,"draft_pending":crate::trial::pending(lib),"dimension":crate::design::dimension(lib)})
                }
                _ => bail!(crate::i18n::tr("未知游戏设计操作", "Unknown design action")),
            }
        }
        "assets" => {
            let audio = lib.list_audio()?;
            if audio.is_empty() {
                json!({"project":lib.0,"assets":lib.list()?})
            } else {
                json!({"project":lib.0,"assets":lib.list()?,"audio":audio})
            }
        }
        "acp" => json!({"available":crate::acp::scan(),"enabled":crate::acp::enabled()}),
        "providers" => {
            let mut errors = vec![];
            if args["refresh"] == true {
                for name in crate::discovery::NAMES.into_iter().chain(["Codex"]) {
                    if let Err(err) = crate::discovery::refresh(name) {
                        errors.push(format!("{name}: {err}"));
                    }
                }
            }
            let mut catalog = settings.catalog();
            catalog["errors"] = json!(errors);
            catalog
        }
        "select" => {
            settings.select(kind()?, s("provider")?, args["model"].as_str().unwrap_or(""))?;
            json!(settings)
        }
        "inspect" if crate::imported::external(s("file")?) => {
            let imported = crate::imported::load(&std::fs::read(lib.path(s("file")?)?)?)?;
            json!({
                "meshes": imported.names,
                "triangles": imported.triangles,
                "clips": imported.clips,
                "clip_details": imported.clip_metas,
                "joints": imported.joints,
                "textured_parts": imported.textured_parts,
                "pbr_parts": imported.pbr_parts,
                "normal_mapped_parts": imported.normal_mapped_parts
            })
        }
        "inspect" => json!(lib.model(s("file")?)?),
        "import" => {
            let path = std::path::Path::new(s("path")?);
            if crate::godot_import::looks_like_godot(path) {
                serde_json::to_value(crate::godot_import::import_godot_project(
                    lib,
                    path,
                    args["scene"].as_str(),
                )?)?
            } else {
                json!({"file":lib.import(path,args["name"].as_str())?})
            }
        }
        "create" => {
            let m = serde_json::from_value(json!({"parts":args["parts"],"softbox":true}))?;
            json!({"file":lib.add_model(s("name")?,&m)?})
        }
        "patch" => {
            let file = s("file")?;
            let old = lib.model(file)?;
            if let Some(rev) = args["revision"].as_str() {
                anyhow::ensure!(
                    lib.list()?.iter().any(|e| e.file == file && e.revision == rev),
                    crate::i18n::tr("素材版本已变化", "Asset version changed")
                )
            }
            let mut m = old.clone();
            change_part(&mut m, s("part")?, &args["patch"])?;
            lib.replace(file, &old, &m)?;
            json!({"file":file,"part":m.parts[m.active]})
        }
        "generate" => generate(lib, &settings, kind()?, s("prompt")?, args["source"].as_str())?,
        "export" => json!({"path":lib.export(s("file")?)?}),
        _ => bail!(tr_format!("未知命令 {0}", "Unknown command {0}", name)),
    })
}
fn handle(lib: &Library, msg: Value) -> Option<Value> {
    let id = msg.get("id")?.clone();
    let p = &msg["params"];
    let output = match msg["method"].as_str()? {
        "initialize" => json!({"protocolVersion":match p["protocolVersion"].as_str(){
            Some(v @ ("2024-11-05"|"2025-03-26"|"2025-06-18"|"2025-11-25"))=>v,_=>"2025-06-18"
        },"capabilities":{"tools":{}},"serverInfo":{"name":"op-nova","version":env!("CARGO_PKG_VERSION")}}),
        "ping" => json!({}),
        "tools/list" => json!({"tools":schema()}),
        "tools/call" => match call(lib, p["name"].as_str().unwrap_or(""), &p["arguments"]) {
            Ok(v) => {
                let mut result = json!({"content":[{"type":"text","text":v.to_string()}]});
                // MCP structuredContent must be an object. Lists such as publish targets stay in text.
                if v.is_object() {
                    result["structuredContent"] = v;
                }
                result
            }
            Err(e) => json!({"isError":true,"content":[{"type":"text","text":format!("{e:#}")}]}),
        },
        _ => {
            return Some(
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not found"}}),
            );
        }
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":output}))
}
pub fn serve(lib: &Library) -> Result<()> {
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let reply = match serde_json::from_str(&line?) {
            Ok(v) => handle(lib, v),
            Err(_) => {
                Some(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}))
            }
        };
        if let Some(value) = reply {
            writeln!(out, "{value}")?;
            out.flush()?;
        }
    }
    Ok(())
}
