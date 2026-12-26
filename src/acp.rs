//! Minimal stdio ACP client. Discovery does not execute a candidate until it is enabled.
use crate::i18n::tr;
use crate::{
    library::{atomic, stamp},
    tools::{find_bin, invoke, support},
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, Write},
    path::Path,
    process::Command,
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Adapter {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub models: Vec<(String, String)>,
}
pub fn enabled() -> Vec<Adapter> {
    fs::read(support().join("acp.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
pub fn scan() -> Vec<Adapter> {
    let mut candidates = BTreeMap::new();
    let mut add = |name: &str, cmd: &str, args: &str| {
        let path = find_bin(cmd);
        if path.is_file() {
            candidates.insert(
                name.to_owned(),
                Adapter {
                    name: format!("{name} · ACP"),
                    command: path.to_string_lossy().into(),
                    args: args.split_whitespace().map(String::from).collect(),
                    models: vec![],
                },
            );
        }
    };
    for (name, cmd, args) in [
        ("OpenCode", "opencode", "acp"),
        ("Antigravity", "agy", "acp"),
        ("DSH", "dsh", "--profile acp"),
        ("Gemini CLI", "gemini", "--acp"),
        ("Kimi", "kimi", "acp"),
        ("Copilot", "copilot", "--acp"),
        ("Goose", "goose", "acp"),
        ("Qwen", "qwen", "--acp"),
        ("Cursor", "cursor-agent", "acp"),
        ("Auggie", "auggie", "--acp"),
    ] {
        add(name, cmd, args)
    }
    for folder in crate::tools::bin_dirs() {
        if let Ok(list) = fs::read_dir(folder) {
            for entry in list.flatten() {
                if let Some(name) = entry.file_name().to_str()
                    && name.ends_with("-acp")
                {
                    add(name, name, "")
                }
            }
        }
    }
    let mut result = candidates.into_values().collect::<Vec<_>>();
    for adapter in enabled() {
        if let Some(old) = result.iter_mut().find(|a| a.name == adapter.name) {
            *old = adapter
        } else {
            result.push(adapter)
        }
    }
    result
}
pub fn configure(name: &str, on: bool) -> Result<Value> {
    let mut list = enabled();
    list.retain(|a| a.name != name);
    if on {
        let mut entry = scan()
            .into_iter()
            .find(|a| a.name == name)
            .context(tr("找不到这个 ACP 程序", "ACP program not found"))?;
        let output = call(&entry, "", "", true)?;
        entry.models = serde_json::from_str(&output)?;
        list.push(entry)
    }
    fs::create_dir_all(support())?;
    atomic(&support().join("acp.json"), &serde_json::to_vec_pretty(&list)?)?;
    Ok(json!({"name":name,"enabled":on,"models":list.iter().find(|a|a.name==name).map(|v|&v.models)}))
}
pub fn call(a: &Adapter, model: &str, text: &str, probe: bool) -> Result<String> {
    let folder = support().join("Runs").join(stamp());
    fs::create_dir_all(&folder)?;
    let mut cmd = Command::new(&a.command);
    cmd.args(&a.args);
    invoke(cmd, &folder, text.into(), None, Some((model.into(), probe)), false)
}
pub fn exchange<R: BufRead, W: Write>(
    mut input: W,
    mut output: R,
    folder: &Path,
    model: &str,
    prompt: &str,
    probe: bool,
) -> Result<String> {
    let mut content = String::new();
    let mut session = String::new();
    let mut rpc = |id: i32, method: &str, params: Value, expected: &str| -> Result<Value> {
        writeln!(input, "{}", json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))?;
        input.flush()?;
        loop {
            let mut line = String::new();
            ensure!(
                output.read_line(&mut line)? > 0,
                tr(
                    "ACP 连接中断，请检查命令和登录状态",
                    "ACP disconnected. Check the command and sign-in status."
                )
            );
            let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
            if let Some(kind) = msg["method"].as_str() {
                if kind == "session/update" && msg["params"]["sessionId"] == expected {
                    let update = &msg["params"]["update"];
                    if update["sessionUpdate"] == "agent_message_chunk"
                        && update["content"]["type"] == "text"
                    {
                        content.push_str(update["content"]["text"].as_str().unwrap_or(""));
                        ensure!(content.len() < 2_000_000, tr("ACP 回复过长", "ACP response too long"));
                    }
                }
                if let Some(rid) = msg.get("id") {
                    let answer = if kind == "session/request_permission" {
                        json!({"jsonrpc":"2.0","id":rid,"result":{"outcome":{"outcome":"cancelled"}}})
                    } else {
                        json!({"jsonrpc":"2.0","id":rid,"error":{"code":-32601,"message":"Unsupported client capability"}})
                    };
                    writeln!(input, "{answer}")?;
                    input.flush()?;
                }
                continue;
            }
            if msg["id"] == id {
                if let Some(err) = msg.get("error") {
                    bail!("ACP {method} · {}", err["message"])
                }
                return Ok(msg["result"].clone());
            }
        }
    };
    let init = rpc(
        1,
        "initialize",
        json!({"protocolVersion":1,"clientCapabilities":{},"clientInfo":{"name":"op-nova","version":env!("CARGO_PKG_VERSION")}}),
        "",
    )?;
    ensure!(init["protocolVersion"] == 1, tr("需要 ACP v1", "ACP v1 required"));
    let new = rpc(2, "session/new", json!({"cwd":folder,"mcpServers":[]}), "")?;
    session.push_str(new["sessionId"].as_str().context(tr("未取得 ACP 会话", "No ACP session received"))?);
    let opt = new["configOptions"]
        .as_array()
        .and_then(|a| a.iter().find(|v| v["category"] == "model" || v["id"] == "model"));
    let mut list = vec![];
    fn collect(v: &Value, out: &mut Vec<(String, String)>) {
        if let Some(opts) = v.as_array() {
            for item in opts {
                if let Some(id) = item["value"].as_str().or_else(|| item["modelId"].as_str()) {
                    out.push((id.to_owned(), item["name"].as_str().unwrap_or(id).to_owned()));
                } else {
                    collect(&item["options"], out)
                }
            }
        }
    }
    if let Some(config) = opt {
        collect(&config["options"], &mut list)
    }
    if list.is_empty() {
        collect(&new["models"]["availableModels"], &mut list)
    }
    if probe {
        return Ok(serde_json::to_string(&list)?);
    }
    if !model.is_empty() {
        if let Some(config) = opt {
            rpc(
                3,
                "session/set_config_option",
                json!({"sessionId":session,"configId":config["id"],"value":model}),
                &session,
            )?;
        } else {
            rpc(3, "session/set_model", json!({"sessionId":session,"modelId":model}), &session)?;
        }
    }
    let end = rpc(
        4,
        "session/prompt",
        json!({"sessionId":session,"prompt":[{"type":"text","text":prompt}]}),
        &session,
    )?;
    ensure!(
        end["stopReason"] == "end_turn" && !content.trim().is_empty(),
        tr_format!("ACP 未完成回复 · {0}", "Incomplete ACP reply · {0}", end["stopReason"])
    );
    Ok(content)
}
