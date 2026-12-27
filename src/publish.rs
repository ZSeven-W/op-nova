//! Developer uploads only. Never launch a CLI, choose an account or submit a
//! review from a project file. The offline step works without any vendor tools.
use crate::{
    creator,
    i18n::tr,
    library::{self, Library},
    tools,
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

pub const CHANNELS: &[&str] = &[
    "douyin",
    "xiaohongshu",
    "wxgame",
    "btoy",
    "taptap",
    "youtube",
    "playground",
    "unity-spark",
    "roblox",
    "meta-horizon",
];
pub fn label(id: &str) -> &'static str {
    match id {
        "douyin" => tr("抖音小站", "Douyin"),
        "xiaohongshu" => tr("小红书小工具", "RedNote MiniTool"),
        "wxgame" => tr("微信小游戏", "WeChat Games"),
        "btoy" => tr("B 站 Toy", "Bilibili Toy"),
        "taptap" => tr("TapTap 小游戏", "TapTap H5"),
        "youtube" => "YouTube Playables Builder",
        "playground" => "Google Playground",
        "unity-spark" => "Unity Spark",
        "roblox" => "Roblox Build",
        "meta-horizon" => "Meta Horizon",
        _ => unreachable!(),
    }
}
pub fn detail(id: &str) -> &'static str {
    match id {
        "douyin" => {
            tr("创建新草稿，官方工具可能送检首屏", "New draft. CLI may request a first-screen check.")
        }
        "xiaohongshu" => tr("上传离线包，返回文件 ID", "Upload an offline ZIP and get a file ID."),
        "wxgame" => tr("通过微信开发者工具上传开发版", "Upload a development build via WeChat DevTools."),
        "btoy" => tr("新建 Toy 预览，返回预览链接", "Create a Toy preview and get its link."),
        "taptap" => tr("上传并创建 H5 开发版本", "Upload and create an H5 development version."),
        "youtube" => tr(
            "在 Builder 粘贴创意，或用受邀账号在开发者后台上传 SDK 包。",
            "Paste the prompt in Builder or upload the SDK ZIP in the invite-only portal.",
        ),
        "playground" => tr(
            "粘贴创意，添加试玩截图或 PNG、JPG 素材作为参考。",
            "Paste the prompt and add a game screenshot or PNG/JPG references.",
        ),
        "unity-spark" => tr(
            "在 Spark 导入模型和图片，粘贴创意后继续编辑。",
            "Import models and images into Spark, then paste the prompt to keep editing.",
        ),
        "roblox" => tr(
            "在 Build 粘贴创意，素材可导入 Studio。也可单独保存已有 Place。",
            "Paste into Build and import art in Studio, or save an existing Place separately.",
        ),
        "meta-horizon" => tr(
            "在 Create 或 Studio 粘贴创意。Quest 窗口版可部署为 HTTPS 网页。",
            "Paste into Create or Studio. Host the windowed Quest game over HTTPS.",
        ),
        _ => unreachable!(),
    }
}
pub fn portal(id: &str) -> &'static str {
    match id {
        "douyin" => "https://creator.douyin.com/doubridge",
        "xiaohongshu" => "https://creator.xiaohongshu.com/",
        "wxgame" => "https://mp.weixin.qq.com/",
        "btoy" => "https://www.bilibili.com/toy/publish",
        "taptap" => "https://developer.taptap.cn/",
        "youtube" => "https://www.youtube.com/playablesbuilder/",
        "playground" => "https://playground.google/create",
        "unity-spark" => "https://spark.unity.com/",
        "roblox" => "https://www.roblox.com/",
        "meta-horizon" => "https://developers.meta.com/horizon/",
        _ => unreachable!(),
    }
}
pub fn guide(id: &str) -> &'static str {
    match id {
        "douyin" => "https://creator.douyin.com/doubridge/portal/guide",
        "xiaohongshu" => "https://miniapp-sandbox.xiaohongshu.com/minitool/guide/docs/agent-setup",
        "wxgame" => "https://developers.weixin.qq.com/miniprogram/dev/devtools/download.html",
        "btoy" => "https://github.com/bilibili/toy",
        "taptap" => "https://developer.taptap.cn/v3/cli/",
        "youtube" => "https://developers.google.com/youtube/gaming/playables/developer_portal",
        "playground" => "https://playground.google/helpcenter",
        "unity-spark" => {
            "https://docs.unity.com/en-us/unity-spark/create/assets/add-files/supported-file-formats"
        }
        "roblox" => "https://create.roblox.com/docs/cloud/guides/usage-place-publishing",
        "meta-horizon" => "https://developers.meta.com/vr/documentation/web/pwa-packaging/",
        _ => unreachable!(),
    }
}
pub fn tool(id: &str) -> &'static str {
    match id {
        "douyin" => "douyin-interact-bridge-cli",
        "xiaohongshu" => "redminitool",
        "wxgame" => "wechat-devtools-cli",
        "btoy" => "toy",
        "taptap" => "taptap-cli",
        "roblox" => "curl",
        "youtube" | "playground" | "unity-spark" | "meta-horizon" => "",
        _ => unreachable!(),
    }
}
pub fn executable(id: &str) -> Option<PathBuf> {
    if tool(id).is_empty() {
        return None;
    }
    let key = format!("OP_NOVA_{}_CLI", id.to_ascii_uppercase());
    if let Some(path) = std::env::var_os(key) {
        let path = PathBuf::from(path);
        return (path.is_absolute() && path.is_file()).then_some(path);
    }
    let name = tool(id);
    let mut paths = vec![tools::find_bin(name)];
    if id == "wxgame" {
        paths.push("/Applications/wechatwebdevtools.app/Contents/MacOS/cli".into());
        #[cfg(windows)]
        for base in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(p) = std::env::var_os(base) {
                paths.push(PathBuf::from(p).join("Tencent/微信web开发者工具/cli.bat"))
            }
        }
    }
    #[cfg(windows)]
    if id == "douyin"
        && let Some(d) = std::env::var_os("LOCALAPPDATA")
    {
        paths.push(
            PathBuf::from(d).join("Programs/douyin-interact-bridge-cli/douyin-interact-bridge-cli.exe"),
        );
    }
    paths.into_iter().find(|p| p.is_absolute() && p.is_file())
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    pub appid: String,
    pub dev_id: String,
    pub version: String,
}
fn local(lib: &Library) -> PathBuf {
    tools::support()
        .join("publishing")
        .join(format!("{:x}", Sha256::digest(lib.0.as_os_str().as_encoded_bytes())))
}
impl Profile {
    pub fn load(lib: &Library, id: &str) -> Result<Self> {
        let file = local(lib).join(format!("{id}.json"));
        if file.exists() {
            return Ok(serde_json::from_slice(&fs::read(file)?)?);
        }
        let env =
            |k: &str| std::env::var(format!("OP_NOVA_{}_{k}", id.to_ascii_uppercase())).unwrap_or_default();
        Ok(Self { appid: env("APPID"), dev_id: env("DEV_ID"), version: env("VERSION") })
    }
    pub fn save(&self, lib: &Library, id: &str) -> Result<()> {
        self.validate(id)?;
        let dir = local(lib);
        fs::create_dir_all(&dir)?;
        library::atomic(&dir.join(format!("{id}.json")), &serde_json::to_vec_pretty(self)?)
    }
    fn validate(&self, id: &str) -> Result<()> {
        let number = |v: &str| {
            v.is_empty() || v.bytes().all(|b| b.is_ascii_digit()) && v.parse::<i64>().is_ok_and(|i| i > 0)
        };
        if id == "wxgame" {
            ensure!(
                self.appid.is_empty()
                    || self.appid.len() == 18
                        && self.appid.starts_with("wx")
                        && self.appid[2..].bytes().all(|b| b.is_ascii_hexdigit()),
                crate::i18n::tr("微信小游戏 AppID 格式无效", "Invalid WeChat Games AppID")
            );
            ensure!(
                self.version.is_empty()
                    || self.version.split('.').count() == 3
                        && self.version.split('.').all(|x| !x.is_empty()
                            && x.len() <= 6
                            && x.bytes().all(|b| b.is_ascii_digit())),
                crate::i18n::tr("版本格式示例 1.0.0", "Example version 1.0.0")
            );
        } else if id == "roblox" {
            ensure!(
                number(&self.appid) && !self.appid.starts_with('0'),
                tr("Place ID 应为正整数", "Use a positive integer for the Place ID")
            );
        } else if id == "taptap" {
            ensure!(
                number(&self.appid) && number(&self.dev_id),
                crate::i18n::tr(
                    "TapTap 开发者和应用 ID 应为正整数",
                    "TapTap IDs must be positive integers"
                )
            );
        }
        Ok(())
    }
    pub fn ready(&self, id: &str) -> bool {
        match id {
            "roblox" => !self.appid.is_empty() && crate::roblox::has_key(),
            "wxgame" => !self.appid.is_empty() && !self.version.is_empty(),
            "taptap" => !self.appid.is_empty() && !self.dev_id.is_empty(),
            _ => true,
        }
    }
}
fn check_target(id: &str) -> Result<()> {
    ensure!(CHANNELS.contains(&id), crate::i18n::tr("不支持的小游戏平台", "Unsupported platform"));
    Ok(())
}
fn upload_mode(id: &str) -> &'static str {
    match id {
        "roblox" => "place-save-only",
        _ if creator::creator(id) => "manual",
        _ => "developer-cli",
    }
}
pub fn console(id: &str) -> &'static str {
    match id {
        "youtube" => "https://www.youtube.com/playables_portal",
        "roblox" => "https://create.roblox.com/dashboard/creations",
        "unity-spark" => "https://docs.unity.com/en-us/unity-spark/publish/send-to-playground",
        "meta-horizon" => {
            "https://developers.meta.com/blog/meta-connect-recap-horizon-create-and-horizon-studio/"
        }
        _ => portal(id),
    }
}
pub fn list() -> Value {
    json!(
        CHANNELS
            .iter()
            .map(|id| json!({"target":id,"label":label(id),"action":detail(id),
        "cli":tool(id),"installed":executable(id).is_some(),"guide":guide(id),"portal":portal(id),
        "mode":creator::mode(id),"upload":upload_mode(id),"console":console(id)}))
            .collect::<Vec<_>>()
    )
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn prepare(lib: &Library, id: &str, name: Option<&str>, appid: Option<&str>) -> Result<Value> {
    check_target(id)?;
    let mut p = Profile::load(lib, id)?;
    if let Some(appid) = appid {
        p.appid = appid.into()
    }
    prepare_profile(lib, id, name, &p, None)
}
fn prepare_profile(
    lib: &Library,
    id: &str,
    name: Option<&str>,
    p: &Profile,
    place: Option<&Path>,
) -> Result<Value> {
    check_target(id)?;
    p.validate(id)?;
    let mut info = if let Some(path) = place {
        ensure!(id == "roblox", tr("不支持的小游戏平台", "Unsupported platform"));
        crate::roblox::bundle(lib, path)?
    } else {
        crate::mini::build(lib, id, name, &p.appid)?
    };
    let direct = !creator::creator(id) || place.is_some();
    info["mode"] = json!(if place.is_some() { "place-save-only" } else { creator::mode(id) });
    info["upload"] = json!(if direct { upload_mode(id) } else { "manual" });
    info["console"] = json!(console(id));
    let path = Path::new(info["path"].as_str().unwrap());
    let ticket = path.parent().unwrap().file_name().unwrap().to_str().unwrap().to_owned();
    let hash = digest(&fs::read(path)?);
    let bin = executable(id);
    let local = local(lib).join("prepared");
    fs::create_dir_all(&local)?;
    info["build"] = json!(ticket);
    info["sha256"] = json!(hash);
    info["state"] = json!("prepared");
    info["channel"] = json!(id);
    info["configured"] = json!(!direct || p.ready(id));
    info["installed"] = json!(direct && bin.is_some());
    info["profile"] = json!(p);
    info["cli"] = json!(if direct { tool(id) } else { "" });
    info["portal"] = json!(portal(id));
    info["guide"] = json!(guide(id));
    info["action"] = json!(if place.is_some() {
        tr("仅保存未发布版本", "Save an unpublished revision only")
    } else {
        detail(id)
    });
    // The trusted ticket is outside the game. Do not trust a build.json supplied by a project.
    library::atomic(&local.join(format!("{ticket}.json")), &serde_json::to_vec(&info)?)?;
    Ok(info)
}
fn args(id: &str, p: &Profile, portrait: bool) -> Vec<String> {
    let v = match id {
        "douyin" => vec!["upload", "game", "--new", "--json"],
        "xiaohongshu" => vec!["upload", "--file", "xiaohongshu.zip", "--type", "pkg", "--yes", "--json"],
        "wxgame" => vec![
            "upload",
            "--project",
            "game",
            "--version",
            &p.version,
            "--desc",
            "OP Nova",
            "--info-output",
            "wechat-result.json",
        ],
        "btoy" => vec!["create", "btoy.zip", "--category", "GAME", "--visibility", "link-only", "--json"],
        "taptap" => vec![
            "upload-h5-package",
            "taptap.zip",
            "--dev-id",
            &p.dev_id,
            "--app-id",
            &p.appid,
            "--screen-orientation",
            if portrait { "1" } else { "0" },
            "--yes",
            "--json",
        ],
        _ => unreachable!(),
    };
    v.into_iter().map(String::from).collect()
}
// Drain stdout without copying tokens or the vendor's entire output to a
// project log. Only allow-listed receipt fields are returned to the editor.
fn run(bin: &Path, argv: &[String], cwd: &Path) -> Result<Value> {
    let mut child = Command::new(bin)
        .args(argv)
        .current_dir(cwd)
        .env("PATH", tools::search_path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context(crate::i18n::tr(
            "无法启动平台 CLI，请检查安装和登录状态",
            "Could not start the official CLI. Check installation and login.",
        ))?;
    let mut pipe = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut bytes = vec![];
        let _ = (&mut pipe).take(2 * 1024 * 1024).read_to_end(&mut bytes);
        let _ = std::io::copy(&mut pipe, &mut std::io::sink());
        let _ = tx.send(bytes);
    });
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if start.elapsed() > Duration::from_secs(720) {
            let _ = child.kill();
            let _ = child.wait();
            bail!(crate::i18n::tr(
                "上传超时，结果未知，请先查看平台后台",
                "Upload timed out. Check the portal."
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    // A desktop IDE may inherit the pipe and outlive its launcher.
    let bytes = rx.recv_timeout(Duration::from_secs(3)).unwrap_or_default();
    let reply = serde_json::from_slice::<Value>(&bytes).unwrap_or_default();
    if reply["error"]["code"] == "CAPABILITY_DISABLED" {
        bail!(tr(
            "此版本未开放上传，请在创作后台上传 ZIP",
            "CLI upload disabled. Upload the ZIP in Creator Center."
        ));
    }
    if reply["exit_code"] == 4 || status.code() == Some(4) {
        bail!(tr("请先在官方 CLI 登录并完成授权", "Sign in and authorize the official CLI first."));
    }
    ensure!(
        status.success() && reply["ok"] != false && reply["success"] != false && reply["cancelled"] != true,
        tr_format!(
            "官方 CLI 未确认成功（退出码 {0}），请核对授权、权限及平台记录",
            "CLI exit code {0}. Check permissions and upload history.",
            status.code().unwrap_or(-1)
        )
    );
    Ok(reply)
}
fn receipt(id: &str, v: &Value) -> Result<Value> {
    let data = if v["data"].is_object() { &v["data"] } else { v };
    for value in [v, data] {
        ensure!(
            value["dryRun"] != true
                && value["dry_run"] != true
                && value["cancelled"] != true
                && value["success"] != false
                && value["ok"] != false
                && value["status"] != "failed",
            crate::i18n::tr("平台未确认上传成功", "Platform did not confirm upload")
        );
    }
    let mut fields = json!({});
    for key in [
        "preview_url",
        "fileId",
        "md5",
        "task_id",
        "taskId",
        "version_id",
        "versionId",
        "package_id",
        "packageId",
        "artifact_id",
        "artifactId",
        "status",
        "version",
        "size",
    ] {
        if data[key].is_number()
            || data[key]
                .as_str()
                .is_some_and(|s| !s.is_empty() && s.len() < 2048 && !s.chars().any(char::is_control))
        {
            fields[key] = data[key].clone()
        }
    }
    let ok = match id {
        "btoy" => fields["preview_url"].as_str().is_some_and(|url| url.starts_with("https://")),
        "xiaohongshu" => fields.get("fileId").is_some(),
        "wxgame" => {
            if v["size"]["total"].is_number() {
                fields["size"] = v["size"]["total"].clone()
            }
            if let Some(packages) = v["subPackageInfo"].as_array() {
                fields["packages"] = json!(packages.len())
            }
            v.is_object()
                && v["errCode"].as_i64().unwrap_or(0) == 0
                && v["errcode"].as_i64().unwrap_or(0) == 0
                && (v.get("size").is_some() || v.get("subPackageInfo").is_some())
        }
        "douyin" => v["ok"] == true && (fields.get("task_id").is_some() || fields.get("taskId").is_some()),
        "taptap" => {
            fields.get("versionId").is_some()
                || fields.get("version_id").is_some()
                || fields.get("packageId").is_some()
                || fields.get("package_id").is_some()
        }
        _ => false,
    };
    ensure!(
        ok,
        crate::i18n::tr(
            "未获得可确认的上传回执，请先在平台核对，勿重复提交",
            "Missing receipt. Check the portal before retrying."
        )
    );
    Ok(fields)
}
fn upload(lib: &Library, id: &str, ticket: &str) -> Result<Value> {
    check_target(id)?;
    let suffix = ticket
        .strip_prefix(id)
        .and_then(|t| t.strip_prefix('-'))
        .context(crate::i18n::tr("请先为该平台打包", "Build for this platform first"))?;
    ensure!(
        suffix.len() < 80
            && suffix.split('-').count() == 3
            && suffix.split('-').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())),
        crate::i18n::tr("无效的构建编号", "Invalid build ID")
    );
    let root = local(lib);
    let mut info: Value = serde_json::from_slice(
        &fs::read(root.join("prepared").join(format!("{ticket}.json")))
            .context(crate::i18n::tr("请在本机重新打包", "Rebuild locally"))?,
    )?;
    ensure!(
        info["state"] == "prepared",
        crate::i18n::tr("该构建已有回执，请先在平台核对", "Receipt exists. Check the portal.")
    );
    ensure!(
        !creator::creator(id)
            || (id == "roblox" && info["mode"] == "place-save-only" && info["upload"] == "place-save-only"),
        tr("请在平台内完成导入", "Complete the import on the platform")
    );
    let profile: Profile = serde_json::from_value(info["profile"].clone())?;
    profile.validate(id)?;
    if id == "roblox" {
        ensure!(
            crate::roblox::has_key(),
            tr("请设置 OP_NOVA_ROBLOX_API_KEY", "Set OP_NOVA_ROBLOX_API_KEY")
        );
    }
    ensure!(
        profile.ready(id),
        crate::i18n::tr(
            "请先配置平台 ID 和版本，再重新打包",
            "Set the platform ID and version, then rebuild."
        )
    );
    let bin = executable(id)
        .with_context(|| tr_format!("请先安装并登录 {0}", "Install and sign in to {0}", tool(id)))?;
    let project = lib.0.join("Builds").join(ticket);
    let package = project.join(format!("{id}.zip"));
    ensure!(
        info["channel"] == id
            && info["build"] == ticket
            && !package.is_symlink()
            && package.metadata()?.len() == info["bytes"].as_u64().unwrap_or_default(),
        crate::i18n::tr("包体已变化，请重新打包", "Package changed. Rebuild.")
    );
    let bytes = fs::read(&package)?;
    ensure!(
        info["sha256"] == digest(&bytes),
        crate::i18n::tr("包体已变化，请重新打包", "Package changed. Rebuild.")
    );
    // Ignore edits to the expanded preview, including hidden credentials.
    // A single-use staging directory also blocks concurrent or accidental retries.
    let stage = root.join(ticket);
    fs::create_dir(&stage).context(crate::i18n::tr(
        "该包已尝试上传，请核对平台记录后重新打包",
        "Upload attempted. Check the portal first.",
    ))?;
    if id == "roblox" {
        let receipt = crate::roblox::save(&bin, &stage, bytes, &profile.appid)?;
        info["receipt"] = receipt;
        info["state"] = json!("saved");
        library::atomic(
            &root.join("prepared").join(format!("{ticket}.json")),
            &serde_json::to_vec(&info)?,
        )?;
        return Ok(info);
    }
    if matches!(id, "douyin" | "wxgame") {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
        zip.extract(stage.join("game"))?;
    } else {
        fs::write(stage.join(format!("{id}.zip")), bytes)?;
    }
    let portrait = info["portrait"] == true;
    if id == "douyin" {
        for cmd in [
            vec!["template", "template", "--engine", "canvas", "--detail-entry", "host", "--json"],
            vec!["check", "game", "--json"],
        ] {
            let args = cmd.into_iter().map(str::to_owned).collect::<Vec<_>>();
            let result = run(&bin, &args, &stage)?;
            ensure!(
                result["ok"] == true && result["api_compatibility"]["status"] != "failed",
                crate::i18n::tr("抖音小站转换未通过，未上传", "Douyin conversion failed. Upload stopped.")
            );
            if args[0] == "template" {
                crate::mini::douyin_source(&stage, portrait)?;
            }
        }
    }
    let argv = args(id, &profile, portrait);
    if matches!(id, "xiaohongshu" | "taptap") {
        let mut check = argv.clone();
        *check.iter_mut().find(|a| *a == "--yes").unwrap() = "--dry-run".into();
        let result = run(&bin, &check, &stage)?;
        ensure!(
            result["dry_run"] == true || result["dryRun"] == true || result["data"]["dryRun"] == true,
            crate::i18n::tr("未获得平台预检回执，已停止上传", "Preflight failed. Upload stopped.")
        );
    }
    let mut v = run(&bin, &argv, &stage)?;
    if id == "wxgame" {
        v = serde_json::from_slice(
            &fs::read(stage.join("wechat-result.json"))
                .context(crate::i18n::tr("请在微信后台核对上传结果", "Check upload in WeChat"))?,
        )?;
    }
    info["receipt"] = receipt(id, &v)?;
    info["state"] = json!(if id == "btoy" { "preview" } else { "uploaded" });
    library::atomic(&root.join("prepared").join(format!("{ticket}.json")), &serde_json::to_vec(&info)?)?;
    Ok(info)
}
pub fn api(lib: &Library, a: &Value) -> Result<Value> {
    let id = a["target"].as_str().unwrap_or("");
    for key in ["op", "target", "appid", "dev_id", "version", "build", "place"] {
        ensure!(
            a.get(key).is_none_or(Value::is_string),
            tr_format!("参数 {0} 需要字符串", "Expected a string for {0}", key)
        );
    }
    match a["op"].as_str().unwrap_or("list") {
        "list" => Ok(list()),
        "prepare" => {
            check_target(id)?;
            let mut p = Profile::load(lib, id)?;
            if let Some(v) = a["appid"].as_str() {
                p.appid = v.into()
            }
            if let Some(v) = a["dev_id"].as_str() {
                p.dev_id = v.into()
            }
            if let Some(v) = a["version"].as_str() {
                p.version = v.into()
            }
            let place = a["place"].as_str().map(|file| lib.path(file)).transpose()?;
            prepare_profile(lib, id, None, &p, place.as_deref())
        }
        "upload" => {
            ensure!(
                a["confirm"] == true,
                crate::i18n::tr("上传需要显式确认 confirm=true", "Upload requires confirm=true")
            );
            upload(
                lib,
                id,
                a["build"]
                    .as_str()
                    .context(crate::i18n::tr("缺少本机构建编号", "Missing local build ID"))?,
            )
        }
        _ => bail!(crate::i18n::tr("未知上传操作", "Unknown upload action")),
    }
}

pub fn preview(info: &Value) -> Option<crate::art::Media> {
    if info["handoff"]["preview"] != "Preview.png" {
        return None;
    }
    let path = Path::new(info["kit"].as_str()?).join("Preview.png");
    if path.is_symlink() || path.metadata().ok()?.len() > 8 * 1024 * 1024 {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let hash = Sha256::digest(&bytes);
    let id = u64::from_le_bytes(hash[..8].try_into().ok()?);
    Some(crate::art::Media::Photo(
        std::sync::Arc::new(bytes),
        id,
        if info["portrait"] == true { 9. / 16. } else { 16. / 9. },
    ))
}

#[derive(Default)]
pub struct Panel {
    pub selected: usize,
    pub place: Option<PathBuf>,
    pub preview: Option<crate::art::Media>,
    pub copied: bool,
    pub profile: Profile,
    pub info: Value,
    pub pending: bool,
    pub message: String,
}

impl crate::studio::Nova {
    pub fn select_channel(&mut self, i: usize) -> Result<()> {
        ensure!(
            !self.publishing.pending,
            crate::i18n::tr("请等待当前操作结束", "Wait for the current task")
        );
        if self.publishing.selected != i {
            self.publishing = Panel::default()
        }
        self.publishing.selected = i;
        let p = Profile::load(&self.lib, CHANNELS[i])?;
        if self.publishing.profile != p {
            self.publishing.info = Value::Null;
            self.publishing.message.clear();
        }
        self.publishing.profile = p;
        self.open_menu(crate::studio::Menu::Publish);
        Ok(())
    }
    pub fn publish_job(&mut self, send: bool) -> Result<()> {
        ensure!(self.busy.is_none(), tr("请等待当前任务结束", "Wait for the current task to finish"));
        if self.mode == 3 && self.publishing.place.is_none() {
            ensure!(
                self.lab.applied,
                crate::i18n::tr("请先应用当前战斗脚本", "Apply the current battle script first")
            )
        }
        let id = CHANNELS[self.publishing.selected];
        let lib = self.lib.clone();
        let p = self.publishing.profile.clone();
        let place = self.publishing.place.clone();
        let info = &self.publishing.info;
        let ticket = info["build"].as_str().unwrap_or_default().to_string();
        if send {
            ensure!(
                info["state"] == "prepared" && info["channel"] == id && info["profile"] == json!(p),
                crate::i18n::tr("目标已变化，请重新打包", "Target changed. Rebuild.")
            );
        } else {
            self.publishing.info = Value::Null;
        }
        self.publishing.message.clear();
        self.publishing.copied = false;
        self.publishing.preview = None;
        self.publishing.pending = true;
        self.open_menu(crate::studio::Menu::Publish);
        let (tx, rx) = std::sync::mpsc::channel();
        self.busy = Some((rx, Instant::now()));
        std::thread::spawn(crate::i18n::inherit(move || {
            let _ = tx.send(if send {
                upload(&lib, id, &ticket)
            } else {
                prepare_profile(&lib, id, None, &p, place.as_deref())
            });
        }));
        Ok(())
    }
}
