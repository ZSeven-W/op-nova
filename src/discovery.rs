//! Keep the model identifier sent to a CLI distinct from the display name.
use crate::i18n::tr;
use crate::{
    library::atomic,
    tools::{find_bin, support},
};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    io::{Read, Write},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
pub const AGY: &str = "Antigravity";
pub const NAMES: [&str; 5] = [AGY, "Claude Code", "OpenCode", "Grok Build", "DSH"];
pub type Choices = Vec<(String, String)>;
pub fn parse(name: &str, s: &str) -> Choices {
    let mut list = Choices::new();
    for line in s.lines() {
        let row = line.trim().trim_start_matches(['*', '•', '-', ' ']);
        if name == "Claude Code" {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line)
                && let Some(models) = v["response"]["response"]["models"].as_array()
            {
                for m in models {
                    if let Some(id) = m["value"].as_str()
                        && id != "default"
                    {
                        list.push((id.into(), m["displayName"].as_str().unwrap_or(id).into()));
                    }
                }
            }
            continue;
        }
        let (id, label) = match name {
            "OpenCode" if row.contains('/') && !row.contains(char::is_whitespace) => (row, row),
            "Grok Build" if row.starts_with("grok-") => {
                let id = row.split_whitespace().next().unwrap();
                (id, id)
            }
            AGY => row.split_once('\t').unwrap_or((row, row)),
            _ => continue,
        };
        let id = id.trim();
        if id.is_empty()
            || id.len() > 128
            || id.chars().any(char::is_control)
            || id.starts_with("Fetching")
            || list.iter().any(|(v, _)| v == id)
        {
            continue;
        }
        list.push((id.to_owned(), label.trim().to_owned()))
    }
    list
}
fn cache_path(name: &str) -> std::path::PathBuf {
    support().join(format!("{}-models.json", name.to_lowercase().replace(' ', "-")))
}
pub fn cached(name: &str) -> Choices {
    if !NAMES.contains(&name) {
        return crate::acp::enabled()
            .into_iter()
            .find(|v| v.name == name)
            .map(|v| v.models)
            .unwrap_or_default();
    }
    fs::read(cache_path(name)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn query(name: &str) -> Result<Choices> {
    let exe = match name {
        AGY => "agy",
        "Grok Build" => "grok",
        "Claude Code" => "claude",
        "OpenCode" => "opencode",
        "DSH" => "dsh",
        _ => anyhow::bail!(tr("未知工具", "Unknown tool")),
    };
    if name == "DSH" {
        let a = crate::acp::Adapter {
            name: "DSH".into(),
            command: find_bin("dsh").to_string_lossy().into(),
            args: vec!["--profile".into(), "acp".into()],
            models: vec![],
        };
        let reply = crate::acp::call(&a, "", "", true)?;
        return Ok(serde_json::from_str(&reply)?);
    }
    let mut cmd = Command::new(find_bin(exe));
    if name == "Claude Code" {
        cmd.args([
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--no-session-persistence",
            "--tools",
            "",
            "--strict-mcp-config",
        ]);
    } else {
        cmd.arg("models");
    }
    let mut proc = cmd
        .current_dir(support())
        .env("NO_COLOR", "1")
        .env("PATH", crate::tools::search_path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| tr_format!("未找到 {0}", "Could not find {0}", exe))?;
    let mut input = proc.stdin.take().unwrap();
    if name == "Claude Code" {
        writeln!(
            input,
            "{}",
            serde_json::json!({"type":"control_request","request_id":"models","request":{"subtype":"initialize"}})
        )?
    }
    drop(input);
    let stdout = proc.stdout.take().unwrap();
    let reader = thread::spawn(move || {
        let mut s = String::new();
        let _ = stdout.take(1024 * 1024).read_to_string(&mut s);
        s
    });
    let start = Instant::now();
    loop {
        if let Some(status) = proc.try_wait()? {
            ensure!(status.success(), tr_format!("请检查 {0} 登录状态", "Check sign-in for {0}", exe));
            break;
        }
        if start.elapsed().as_secs() >= 25 {
            let _ = proc.kill();
            let _ = proc.wait();
            anyhow::bail!(tr_format!("读取 {0} 模型超时", "Reading models from {0} timed out", exe))
        }
        thread::sleep(Duration::from_millis(60))
    }
    let text = reader.join().unwrap_or_default();
    if name == "Grok Build" {
        atomic(
            &support().join("grok-login-required"),
            if text.contains("not authenticated") { b"yes" } else { b"no" },
        )?;
    }
    Ok(parse(name, &text))
}
pub fn refresh(name: &str) -> Result<Choices> {
    fs::create_dir_all(support())?;
    if status_command(name).is_some() && login(name).is_none() {
        // A previously successful login is not evidence after a failed
        // status check. Keep a known sign-out blocked until a new sign-in.
        let path = support().join(format!("{name}.login"));
        if fs::read(&path).is_ok_and(|v| v == b"yes") {
            atomic(&path, b"unknown")?;
        }
    }
    if name == "Codex" {
        return Ok(crate::tools::models(name, 0).into_iter().skip(1).map(|n| (n.clone(), n)).collect());
    }
    let mut list = query(name)?;
    if name == "DSH" {
        for (id, label) in &mut list {
            if let Ok(parts) = serde_json::from_str::<Vec<String>>(id)
                && let Some(v) = parts.first()
            {
                label.push_str(if v.contains("account") { " · 账号" } else { " · API" });
            }
        }
    }
    ensure!(
        !list.is_empty(),
        tr_format!("{0} 未返回可选模型，请检查登录状态", "No models from {0}. Check sign-in.", name)
    );
    atomic(&cache_path(name), &serde_json::to_vec(&list)?)?;
    Ok(list)
}
pub fn display(name: &str, id: &str) -> String {
    if name == "Grok Build"
        && id.is_empty()
        && fs::read(support().join("grok-login-required")).is_ok_and(|s| s == b"yes")
    {
        return tr("未登录 · 本地模型列表", "Signed out · Local models").into();
    }
    let list = cached(name);
    if id.is_empty() {
        return if list.is_empty() {
            tr("默认模型", "Default model").into()
        } else {
            tr_format!("自动选择  ·  {0} 个模型", "Auto  ·  {0} models", list.len())
        };
    }
    let label = list.into_iter().find(|v| v.0 == id).map(|v| v.1).unwrap_or_else(|| id.into());
    if name == "DSH"
        && crate::i18n::resolved() != crate::i18n::Language::Chinese
        && let Some(base) = label.strip_suffix(" · 账号")
    {
        return format!("{base} · {}", tr("账号", "Account"));
    }
    label
}
#[derive(Default)]
pub struct Discovery(Vec<(String, mpsc::Receiver<Result<usize>>)>);
impl Discovery {
    pub fn start(&mut self, name: &str) {
        if (!NAMES.contains(&name) && name != "Codex") || self.pending(name) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let name = name.to_owned();
        self.0.push((name.clone(), rx));
        thread::spawn(crate::i18n::inherit(move || {
            let _ = tx.send(refresh(&name).map(|r| r.len()));
        }));
    }
    pub fn poll(&mut self) -> Option<Result<usize>> {
        for i in 0..self.0.len() {
            let result = match self.0[i].1.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Empty) => continue,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Err(anyhow::anyhow!(tr("任务进程已退出", "The task process exited")))
                }
            };
            self.0.remove(i);
            return Some(result);
        }
        None
    }
    pub fn scanning(&self) -> bool {
        !self.0.is_empty()
    }
    pub fn pending(&self, name: &str) -> bool {
        self.0.iter().any(|t| t.0 == name)
    }
}

pub fn status_command(name: &str) -> Option<(&'static str, &'static [&'static str])> {
    match name {
        "Codex" => Some(("codex", &["login", "status"])),
        "Claude Code" => Some(("claude", &["auth", "status", "--json"])),
        AGY => Some(("agy", &["login", "--status"])),
        _ => None,
    }
}

fn agy_status(success: bool, out: &[u8], err: &[u8]) -> Option<bool> {
    let output =
        format!("{}\n{}", String::from_utf8_lossy(out), String::from_utf8_lossy(err)).to_ascii_lowercase();
    if ["not signed in", "not currently signed in", "signed out", "not logged in"]
        .iter()
        .any(|msg| output.contains(msg))
    {
        Some(false)
    } else if success && (output.contains("signed in") || output.contains("logged in")) {
        Some(true)
    } else {
        None
    }
}

/// Only persist the login bit. Neither the account identifier nor the status output goes to disk.
pub fn login(name: &str) -> Option<bool> {
    let (bin, args) = status_command(name)?;
    let mut p = Command::new(find_bin(bin))
        .args(args)
        .env("PATH", crate::tools::search_path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let start = Instant::now();
    while p.try_wait().ok()?.is_none() {
        if start.elapsed().as_secs() >= 5 {
            let _ = p.kill();
            let _ = p.wait();
            return None;
        }
        thread::sleep(Duration::from_millis(30));
    }
    let output = p.wait_with_output().ok()?;
    let ready = if name == "Codex" {
        if output.status.success() {
            true
        } else if [&output.stdout, &output.stderr]
            .iter()
            .any(|b| String::from_utf8_lossy(b).to_lowercase().contains("not logged in"))
        {
            false
        } else {
            return None;
        }
    } else if name == AGY {
        agy_status(output.status.success(), &output.stdout, &output.stderr)?
    } else {
        serde_json::from_slice::<serde_json::Value>(&output.stdout).ok()?["loggedIn"].as_bool()?
    };
    let _ = fs::create_dir_all(support());
    let _ = atomic(&support().join(format!("{name}.login")), if ready { b"yes" } else { b"no" });
    Some(ready)
}

#[cfg(test)]
mod login_tests {
    use super::*;
    #[test]
    fn login_errors_do_not_imply_success_or_sign_out() {
        assert_eq!(agy_status(true, b"Signed in", b""), Some(true));
        assert_eq!(agy_status(true, b"Not signed in", b""), Some(false));
        assert_eq!(agy_status(false, b"", b"You are not currently signed in"), Some(false));
        assert_eq!(agy_status(false, b"", b"Could not check whether you are signed in"), None);
        assert_eq!(agy_status(true, b"usage: login", b""), None);
    }
}
