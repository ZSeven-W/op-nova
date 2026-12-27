//! Roblox Build takes prompts. Only a separately selected Roblox Studio Place
//! can go through Open Cloud, and this endpoint always saves an unpublished revision.
use crate::{
    i18n::tr,
    library::{Library, stamp},
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Cursor, Write},
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

const KEY: &str = "OP_NOVA_ROBLOX_API_KEY";
const API: &str = "https://apis.roblox.com/assets/v1";

fn key() -> Option<String> {
    std::env::var(KEY)
        .ok()
        .filter(|s| !s.is_empty() && s.len() < 8192 && s.bytes().all(|b| b.is_ascii_graphic()))
}
pub fn has_key() -> bool {
    key().is_some()
}

fn valid(xml: bool, bytes: &[u8]) -> bool {
    if xml {
        let Ok(text) = std::str::from_utf8(bytes) else { return false };
        let s = text.trim_start_matches('\u{feff}').trim_start();
        let s = if s.starts_with("<?xml ") {
            s.split_once("?>").map(|(_, t)| t.trim_start()).unwrap_or("")
        } else {
            s
        };
        (s.starts_with("<roblox ") || s.starts_with("<roblox>")) && s.trim_end().ends_with("</roblox>")
    } else {
        bytes.len() > 32 && bytes.starts_with(b"<roblox!\x89\xff\r\n\x1a\n")
    }
}
pub fn bundle(lib: &Library, src: &Path) -> Result<Value> {
    let bad = tr(
        "请选择有效的 Roblox Studio 工程（.rbxl 或 .rbxlx）",
        "Choose a valid Roblox Studio Place (.rbxl or .rbxlx)",
    );
    let xml = match src.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
        "rbxl" => false,
        "rbxlx" => true,
        _ => bail!(bad),
    };
    ensure!(!src.is_symlink() && src.is_file() && src.metadata()?.len() <= 64 * 1024 * 1024, bad);
    let bytes = fs::read(src)?;
    ensure!(valid(xml, &bytes), bad);
    let dir = lib.0.join("Builds").join(format!("roblox-{}", stamp()));
    let root = dir.join("game");
    fs::create_dir_all(&root)?;
    let name = if xml { "Place.rbxlx" } else { "Place.rbxl" };
    fs::write(root.join(name), &bytes)?;
    let zip = dir.join("roblox.zip");
    crate::platform::zip_tree(&root, &zip)?;
    let info = json!({"target":"roblox","name":name,"path":zip,"folder":root,"bytes":zip.metadata()?.len(),
        "unpacked_bytes":bytes.len(),"entries":1,"assets":0,"mode":"place-save-only"});
    fs::write(dir.join("build.json"), serde_json::to_vec_pretty(&info)?)?;
    Ok(info)
}
fn unconfirmed() -> &'static str {
    tr(
        "未获得可确认的上传回执，请先在平台核对，勿重复提交",
        "Missing receipt. Check the portal before retrying.",
    )
}
fn request(bin: &Path, stage: &Path, url: &str, form: Option<(&str, &str)>) -> Result<Value> {
    let secret = key().context(tr("请设置 OP_NOVA_ROBLOX_API_KEY", "Set OP_NOVA_ROBLOX_API_KEY"))?;
    let mut proc = Command::new(bin);
    proc.current_dir(stage)
        .env_remove(KEY)
        .args([
            "--disable",
            "--silent",
            "--fail",
            "--proto",
            "=https",
            "--connect-timeout",
            "10",
            "--max-time",
            "40",
            "--max-filesize",
            "1048576",
            "--header",
            "@-",
        ])
        .arg(url);
    if let Some((body, file)) = form {
        proc.args(["--request", "PATCH", "--form-string", body, "--form", file]);
    }
    // Neither the API key nor vendor errors belong in command lines or project logs.
    let mut child = proc.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let header = writeln!(child.stdin.take().unwrap(), "x-api-key: {secret}");
    let result = child.wait_with_output()?;
    ensure!(header.is_ok() && result.status.success() && result.stdout.len() <= 1024 * 1024, unconfirmed());
    let data: Value = serde_json::from_slice(&result.stdout).context(unconfirmed())?;
    ensure!(data.is_object() && data.get("error").is_none() && data.get("errors").is_none(), unconfirmed());
    Ok(data)
}
pub fn save(bin: &Path, stage: &Path, zip: Vec<u8>, id: &str) -> Result<Value> {
    let place = id.parse::<u64>().ok().filter(|&n| n > 0 && n.to_string() == id).context(unconfirmed())?;
    let mut archive = zip::ZipArchive::new(Cursor::new(zip))?;
    ensure!(archive.len() == 1, unconfirmed());
    let entry = archive.by_index(0)?;
    let part = match entry.name() {
        "Place.rbxl" => "fileContent=@Place.rbxl;type=application/octet-stream",
        "Place.rbxlx" => "fileContent=@Place.rbxlx;type=application/xml",
        _ => bail!(unconfirmed()),
    };
    ensure!(entry.size() <= 64 * 1024 * 1024, unconfirmed());
    drop(entry);
    archive.extract(stage)?;
    let data = format!("request={}", json!({"assetId":place,"assetType":"Place","published":false}));
    let submitted = request(bin, stage, &format!("{API}/assets/{id}"), Some((&data, part)))?;
    let operation = submitted["path"]
        .as_str()
        .and_then(|s| s.strip_prefix("operations/"))
        .filter(|s| {
            (1..=160).contains(&s.len())
                && s.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        })
        .context(unconfirmed())?;
    for attempt in 0..24 {
        if attempt > 0 {
            std::thread::sleep(Duration::from_secs(2));
        }
        let status = request(bin, stage, &format!("{API}/operations/{operation}"), None)?;
        ensure!(status["path"] == submitted["path"], unconfirmed());
        if status["done"] == false {
            continue;
        }
        let asset = &status["response"];
        let revision = asset["revisionId"].as_str().and_then(|v| v.parse::<u64>().ok()).filter(|&v| v > 0);
        ensure!(
            status["done"] == true
                && asset["path"] == format!("assets/{id}")
                && asset["isPublished"] == false
                && revision.is_some(),
            unconfirmed()
        );
        return Ok(json!({"placeId":id,"operationId":operation,"revisionId":revision,"isPublished":false}));
    }
    bail!(unconfirmed())
}
