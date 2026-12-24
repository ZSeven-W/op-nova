//! Desktop language is an app preference, independent of projects and dispatch rules.
use anyhow::Result;
use std::{cell::Cell, fs, path::Path, sync::OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    System,
    Chinese,
    English,
}

impl Language {
    pub const OPTIONS: [Self; 3] = [Self::System, Self::Chinese, Self::English];

    fn code(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Chinese => "zh-CN",
            Self::English => "en",
        }
    }

    fn from_locale(tag: &str) -> Self {
        if tag.trim().split(['-', '_', '.', '@']).next().is_some_and(|s| s.eq_ignore_ascii_case("zh")) {
            Self::Chinese
        } else {
            Self::English
        }
    }

    fn load(dir: &Path) -> Self {
        let value = fs::read_to_string(dir.join("language.txt")).unwrap_or_default();
        Self::OPTIONS.into_iter().find(|l| l.code() == value.trim()).unwrap_or(Self::System)
    }

    fn save(self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir)?;
        crate::library::atomic(&dir.join("language.txt"), self.code().as_bytes())
    }
}

fn system_language() -> Language {
    #[cfg(target_os = "macos")]
    if let Ok(output) =
        std::process::Command::new("/usr/bin/defaults").args(["read", "-g", "AppleLanguages"]).output()
        && output.status.success()
        && let Some(tag) = String::from_utf8_lossy(&output.stdout)
            .split(['(', ')', ',', '"'])
            .map(str::trim)
            .find(|s| !s.is_empty())
    {
        return Language::from_locale(tag);
    }
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        // SAFETY: No arguments or owned resources. The low 10 bits are the primary LANGID.
        let id = unsafe { GetUserDefaultUILanguage() } & 0x3ff;
        if id != 0 {
            return if id == 4 { Language::Chinese } else { Language::English };
        }
    }
    let tag = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|key| std::env::var(key).ok())
        .find(|v| !v.trim().is_empty());
    Language::from_locale(tag.as_deref().unwrap_or("en"))
}

// Keep the CLI/MCP default and saved protocol values stable. The editor sets this
// before opening the library, so only newly seeded projects get localized content.
thread_local! {
    static CURRENT: Cell<Language> = const { Cell::new(Language::Chinese) };
}

pub fn init() {
    CURRENT.set(Language::load(&crate::tools::support()));
}
pub fn current() -> Language {
    CURRENT.get()
}
pub fn select(choice: Language) -> Result<()> {
    choice.save(&crate::tools::support())?;
    CURRENT.set(choice);
    Ok(())
}
pub fn english() -> bool {
    static SYSTEM: OnceLock<Language> = OnceLock::new();
    match current() {
        Language::System => *SYSTEM.get_or_init(system_language) == Language::English,
        l => l == Language::English,
    }
}
pub fn tr(zh: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { zh }
}

// Capture the language at submission, including nested batch jobs. Changing the
// UI mid-run must not change the requested output language halfway through.
pub fn inherit<T>(work: impl FnOnce() -> T) -> impl FnOnce() -> T {
    let language = current();
    move || {
        CURRENT.set(language);
        work()
    }
}

macro_rules! tr_format {
    ($zh:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::i18n::english() {
            format!($en $(, $arg)*)
        } else {
            format!($zh $(, $arg)*)
        }
    };
}

// Device and run statuses are also stored in project history and used by the
// dispatcher. Only translate these known values at the point of presentation.
pub fn status(value: &str) -> &str {
    if !english() {
        return value;
    }
    match value {
        "手动导入" => "Manual import",
        "未安装" => "Not installed",
        "未登录" => "Signed out",
        "已发现" => "Detected",
        "已安装" => "Installed",
        "网页" => "Web",
        "等待" => "Waiting",
        "运行中" => "Running",
        "输出已验证" => "Validated",
        "项目更新或保存失败" => "Save failed",
        "失败" => "Failed",
        "待手动导入" => "Awaiting import",
        "完成" | "已完成" => "Done",
        "超时" => "Timed out",
        "输出无效" => "Invalid output",
        "调用失败" => "Call failed",
        "重新制作" => "Run again",
        "网页导入" => "Web import",
        "待重试" => "Retry",
        "已跳过" => "Skipped",
        "已绑定" => "Linked",
        "未配置" => "Not set",
        "待制作" => "Ready",
        _ => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_matching_and_saved_preferences() -> Result<()> {
        for tag in ["zh", "zh_CN.UTF-8", "ZH-Hant-HK", "zh-Hans-CN", " zh_TW "] {
            assert_eq!(Language::from_locale(tag), Language::Chinese);
        }
        for tag in ["en-US", "en_GB.UTF-8", "C", "", "fr", "zhx"] {
            assert_eq!(Language::from_locale(tag), Language::English);
        }
        let dir = std::env::temp_dir().join(format!("nova-language-{}", crate::library::stamp()));
        assert_eq!(Language::load(&dir), Language::System);
        for pref in Language::OPTIONS {
            pref.save(&dir)?;
            assert_eq!(Language::load(&dir), pref);
        }
        fs::write(dir.join("language.txt"), "invalid")?;
        assert_eq!(Language::load(&dir), Language::System);
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn language_follows_work_without_altering_existing_projects() -> Result<()> {
        let root = std::env::temp_dir().join(format!("nova-bilingual-{}", crate::library::stamp()));
        let chinese = crate::demo::create(&root, false)?;
        let script = crate::battle::current(&chinese)?;
        CURRENT.set(Language::English);
        assert_eq!(script, crate::battle::current(&chinese)?);
        assert_eq!(status("完成"), "Done");
        assert_eq!(status("custom"), "custom");
        let worker =
            inherit(|| std::thread::spawn(inherit(|| crate::design::prompt("测试"))).join().unwrap());
        let english = crate::demo::create(&root, false)?;
        assert_eq!(crate::design::Design::load(&english)?.plan.unwrap().title, "Orbital Defense");
        let rules = crate::battle::current(&english)?;
        assert_eq!(rules.compile()?.path, script.compile()?.path);
        assert!(crate::battle::brief(&rules, "go", &english)?.contains("Use English names"));
        assert!(crate::package::labels().iter().all(|s| s.is_ascii()));
        CURRENT.set(Language::Chinese);
        let result = std::thread::spawn(worker).join().unwrap();
        assert!(result.contains("in English") && result.contains("测试"));
        assert_eq!(status("完成"), "完成");
        assert_eq!(rules, crate::battle::current(&english)?);
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
