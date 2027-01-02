//! The language belongs to the user. Keep project data and wire identifiers stable.
use anyhow::Result;
use std::{cell::Cell, collections::HashMap, fs, path::Path, sync::OnceLock};

macro_rules! languages {
    ($($variant:ident => ($code:literal,$name:literal,$ai:literal)),+ $(,)?) => {
        #[derive(Clone,Copy,Debug,PartialEq,Eq)]
        pub enum Language { System, $($variant),+ }
        impl Language {
            pub const OPTIONS:&'static [Self]=&[Self::System,$(Self::$variant),+];
            pub fn code(self)->&'static str {
                match self {Self::System=>"system",$(Self::$variant=>$code),+}
            }
            pub fn label(self)->&'static str {
                match self {Self::System=>tr("跟随系统","System default"),$(Self::$variant=>$name),+}
            }
            pub fn output_language(self)->&'static str {
                match self {Self::System=>resolved().output_language(),$(Self::$variant=>$ai),+}
            }
        }
    }
}
languages! {
    Chinese=>("zh-CN","简体中文","Simplified Chinese"),
    English=>("en","English","English"),
    Traditional=>("zh-TW","繁體中文","Traditional Chinese"),
    Japanese=>("ja","日本語","Japanese"),
    Korean=>("ko","한국어","Korean"),
    French=>("fr","Français","French"),
    Spanish=>("es","Español","Spanish"),
    German=>("de","Deutsch","German"),
    Portuguese=>("pt","Português","Portuguese"),
    Russian=>("ru","Русский","Russian"),
    Hindi=>("hi","हिन्दी","Hindi"),
    Turkish=>("tr","Türkçe","Turkish"),
    Thai=>("th","ไทย","Thai"),
    Vietnamese=>("vi","Tiếng Việt","Vietnamese"),
    Indonesian=>("id","Bahasa Indonesia","Indonesian"),
    Italian=>("it","Italiano","Italian"),
    Dutch=>("nl","Nederlands","Dutch"),
    Polish=>("pl","Polski","Polish"),
}
impl Language {
    fn from_locale(tag: &str) -> Self {
        let norm =
            tag.trim().split(['.', '@']).next().unwrap_or_default().replace('_', "-").to_ascii_lowercase();
        let mut parts = norm.split('-');
        let code = parts.next().unwrap_or_default();
        if code == "zh" {
            let mut region = Self::Chinese;
            for part in parts {
                match part {
                    "hant" => return Self::Traditional,
                    "hans" => return Self::Chinese,
                    "tw" | "mo" | "hk" => region = Self::Traditional,
                    _ => (),
                }
            }
            return region;
        }
        Self::OPTIONS.iter().copied().skip(1).find(|v| v.code() == code).unwrap_or(Self::English)
    }
    fn load(dir: &Path) -> Self {
        let value = fs::read_to_string(dir.join("language.txt")).unwrap_or_default();
        Self::OPTIONS.iter().copied().find(|l| l.code() == value.trim()).unwrap_or(Self::System)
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
            fn GetUserDefaultLocaleName(name: *mut u16, len: i32) -> i32;
        }
        let mut buf = [0u16; 85];
        // SAFETY: Windows receives the writable buffer length including the terminator.
        let len = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        if len > 1 {
            return Language::from_locale(&String::from_utf16_lossy(&buf[..len as usize - 1]));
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
pub fn init_commands() {
    if let Ok(tag) = std::env::var("OP_NOVA_LANG") {
        CURRENT.set(if tag == "system" { Language::System } else { Language::from_locale(&tag) });
    } else if crate::tools::support().join("language.txt").is_file() {
        init();
    }
}
#[cfg(test)]
pub(crate) fn test_language(language: Language) {
    CURRENT.set(language);
}
pub fn current() -> Language {
    CURRENT.get()
}
pub fn select(choice: Language) -> Result<()> {
    choice.save(&crate::tools::support())?;
    CURRENT.set(choice);
    Ok(())
}
pub fn resolved() -> Language {
    static SYSTEM: OnceLock<Language> = OnceLock::new();
    match current() {
        Language::System => *SYSTEM.get_or_init(system_language),
        l => l,
    }
}
pub fn language() -> &'static str {
    resolved().output_language()
}

type Catalog = HashMap<String, String>;
fn catalog(lang: Language) -> Option<&'static Catalog> {
    macro_rules! table {
        ($file:literal) => {{
            static TABLE: OnceLock<Catalog> = OnceLock::new();
            TABLE.get_or_init(|| {
                serde_json::from_str(include_str!(concat!("../locales/", $file, ".json")))
                    .expect("embedded Nova catalog")
            })
        }};
    }
    Some(match lang {
        Language::Traditional => table!("zh-TW"),
        Language::Japanese => table!("ja"),
        Language::Korean => table!("ko"),
        Language::French => table!("fr"),
        Language::Spanish => table!("es"),
        Language::German => table!("de"),
        Language::Portuguese => table!("pt"),
        Language::Russian => table!("ru"),
        Language::Hindi => table!("hi"),
        Language::Turkish => table!("tr"),
        Language::Thai => table!("th"),
        Language::Vietnamese => table!("vi"),
        Language::Indonesian => table!("id"),
        Language::Italian => table!("it"),
        Language::Dutch => table!("nl"),
        Language::Polish => table!("pl"),
        _ => return None,
    })
}
pub fn example(english: &str) -> &str {
    catalog(resolved()).and_then(|c| c.get(english)).map_or(english, String::as_str)
}
pub fn tr(zh: &'static str, en: &'static str) -> &'static str {
    let lang = resolved();
    if lang == Language::Chinese {
        return zh;
    }
    catalog(lang).and_then(|c| c.get(en)).map_or(en, String::as_str)
}

// Numbered slots can change order in translation. Never parse a substituted
// value as a second template (a project name may itself contain braces).
pub fn render(mut template: &str, args: &[&dyn std::fmt::Display]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(template.len() + 24);
    while let Some((prefix, rest)) = template.split_once('{') {
        out.push_str(prefix);
        if let Some((key, tail)) = rest.split_once('}')
            && let Ok(i) = key.parse::<usize>()
            && let Some(arg) = args.get(i)
        {
            write!(out, "{arg}").unwrap();
            template = tail;
        } else {
            out.push('{');
            template = rest
        }
    }
    out.push_str(template);
    out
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
        $crate::i18n::render($crate::i18n::tr($zh,$en),&[$(&$arg),*])
    };
}

// Device and run statuses are also stored in project history and used by the
// dispatcher. Only translate these known values at the point of presentation.
pub fn status(value: &str) -> &str {
    if resolved() == Language::Chinese {
        return value;
    }
    match value {
        "手动导入" => tr("手动导入", "Manual import"),
        "未安装" => tr("未安装", "Not installed"),
        "未登录" => tr("未登录", "Signed out"),
        "已发现" => tr("已发现", "Detected"),
        "已安装" => tr("已安装", "Installed"),
        "网页" => tr("网页", "Web"),
        "等待" => tr("等待", "Waiting"),
        "运行中" => tr("运行中", "Running"),
        "输出已验证" => tr("输出已验证", "Validated"),
        "项目更新或保存失败" => tr("项目更新或保存失败", "Save failed"),
        "失败" => tr("失败", "Failed"),
        "待手动导入" => tr("待手动导入", "Awaiting import"),
        "完成" | "已完成" => tr("完成", "Done"),
        "超时" => tr("超时", "Timed out"),
        "输出无效" => tr("输出无效", "Invalid output"),
        "调用失败" => tr("调用失败", "Call failed"),
        "重新制作" => tr("重新制作", "Run again"),
        "网页导入" => tr("网页导入", "Web import"),
        "待重试" => tr("待重试", "Retry"),
        "已跳过" => tr("已跳过", "Skipped"),
        "已绑定" => tr("已绑定", "Linked"),
        "未配置" => tr("未配置", "Not set"),
        "待制作" => tr("待制作", "Ready"),
        "已停用" => tr("已停用", "Disabled"),
        "不支持图片参考" => tr("不支持图片参考", "Image references unsupported"),
        "网页工具只能作为首选" => tr("网页工具只能作为首选", "Web tools must be primary"),
        _ => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_matching_and_saved_preferences() -> Result<()> {
        for tag in ["zh", "zh_CN.UTF-8", "zh-Hans-CN", "zh-Hans-HK"] {
            assert_eq!(Language::from_locale(tag), Language::Chinese);
        }
        for tag in ["en-US", "en_GB.UTF-8", "C", "", "zhx"] {
            assert_eq!(Language::from_locale(tag), Language::English);
        }
        assert_eq!(Language::OPTIONS.len(), 19);
        for tag in ["zh-HK", "zh-Hant-SG", " zh_TW.UTF-8 ", "zh-MO"] {
            assert_eq!(Language::from_locale(tag), Language::Traditional);
        }
        assert_eq!(Language::from_locale("pt_BR.UTF-8"), Language::Portuguese);
        assert_eq!(Language::from_locale("fr-CA"), Language::French);
        for &lang in &Language::OPTIONS[1..] {
            assert_eq!(Language::from_locale(lang.code()), lang);
        }
        let dir = std::env::temp_dir().join(format!("nova-language-{}", crate::library::stamp()));
        assert_eq!(Language::load(&dir), Language::System);
        for &pref in Language::OPTIONS {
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

#[cfg(test)]
mod coverage {
    use super::*;
    #[test]
    fn every_language_can_open_a_fresh_game() -> Result<()> {
        let root = std::env::temp_dir().join(format!("nova-locales-{}", crate::library::stamp()));
        let previous = current();
        for &lang in &Language::OPTIONS[1..] {
            CURRENT.set(lang);
            let result = (|| -> Result<()> {
                let lib = crate::library::Library::open(&root.join(lang.code()), true)?;
                let game = crate::demo::create(&lib.0, true)?;
                assert!(!crate::battle::current(&game)?.compile()?.path.is_empty());
                let words = crate::export_i18n::desktop_labels();
                assert_eq!(words.len(), 18);
                assert!(words.iter().all(|word| word.len() < 256));
                assert!(crate::design::prompt("xyz").contains(lang.output_language()));
                assert!(crate::package::labels().iter().all(|s| s.contains('/')));
                let packaged = crate::mini::build(&game, "btoy", None, "")?;
                assert!(packaged["bytes"].as_u64().unwrap() > 0);
                let folder = std::path::Path::new(packaged["folder"].as_str().unwrap());
                let html = fs::read_to_string(folder.join("index.html"))?;
                assert!(html.contains(&format!("lang=\"{}\"", lang.code())));
                if lang != Language::Chinese {
                    let runtime = fs::read_to_string(folder.join("runtime.js"))?;
                    assert!(runtime.contains(example("WebGL rendering failed")), "{}", lang.code());
                }
                if !matches!(lang, Language::Chinese | Language::Traditional) {
                    for file in ["game.js", "runtime.js", "index.html"] {
                        let s = fs::read_to_string(folder.join(file))?;
                        assert!(
                            !s.contains("游戏加载失败")
                                && !s.contains("点击再玩一局")
                                && !s.contains("战斗胜利")
                        );
                    }
                }
                Ok(())
            })();
            if let Err(e) = result {
                panic!("{}: {e:#}", lang.code())
            }
        }
        CURRENT.set(previous);
        fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    fn indexed_slots_allow_reordering_and_literal_braces() {
        assert_eq!(render("{1} {0} {1}", &[&"{1}", &42]), "42 {1} 42");
    }
}
