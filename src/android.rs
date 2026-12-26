//! Invoke the SDK tools directly on all three desktop platforms, including paths with spaces.
use crate::i18n::tr;
use crate::{library::home, tools::support};
use anyhow::{Context, Result, ensure};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

fn executable(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}{}", env::consts::EXE_SUFFIX))
}
fn configured(names: &[&str]) -> Option<PathBuf> {
    names.iter().filter_map(env::var_os).map(PathBuf::from).find(|p| p.is_absolute())
}
#[cfg(not(windows))]
pub(crate) fn build(work: &Path) -> Result<()> {
    compile(work)
}

#[cfg(windows)]
pub(crate) fn build(work: &Path) -> Result<()> {
    // aapt2 on Windows can fail when its working directory contains non-ASCII
    // names. Keep SDK paths short and move the verified APK back via Rust.
    let stage = env::temp_dir().join(format!("nova-apk-{}", crate::library::stamp()));
    fs::create_dir(&stage)?;
    let result = (|| -> Result<()> {
        let temp = stage.join("build");
        fs::create_dir(&temp)?;
        fs::create_dir(temp.join("Assets"))?;
        for name in ["AndroidManifest.xml", "Player.java"] {
            fs::copy(work.join(name), temp.join(name))?;
        }
        for entry in fs::read_dir(work.join("Assets"))? {
            let f = entry?;
            ensure!(f.file_type()?.is_file(), tr("无效的安卓素材", "Invalid Android asset"));
            fs::copy(f.path(), temp.join("Assets").join(f.file_name()))?;
        }
        compile(&temp)?;
        fs::copy(stage.join("Preview.apk"), work.parent().unwrap().join("Preview.apk"))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::copy(stage.join("build/build.log"), work.join("build.log"));
    }
    let _ = fs::remove_dir_all(&stage);
    result.with_context(|| {
        tr_format!("Android 打包失败 · {0}", "Android build failed · {0}", work.join("build.log").display())
    })
}
fn compile(work: &Path) -> Result<()> {
    let sdk = configured(&["ANDROID_HOME", "ANDROID_SDK_ROOT"]).unwrap_or_else(|| {
        if cfg!(windows) {
            configured(&["LOCALAPPDATA"])
                .unwrap_or_else(|| home().join("AppData/Local"))
                .join("Android/Sdk")
        } else {
            if cfg!(target_os = "linux") {
                home().join("Android/Sdk")
            } else {
                home().join("Library/Android/sdk")
            }
        }
    });
    let bt = sdk.join("build-tools").join("36.1.0");
    let jar = sdk.join("platforms").join("android-36").join("android.jar");
    ensure!(
        jar.is_file() && executable(&bt, "aapt2").is_file(),
        tr(
            "请安装 Android SDK 36、Build Tools 36.1.0，或设置 ANDROID_HOME",
            "Install Android SDK 36 and Build Tools 36.1.0 or set ANDROID_HOME"
        )
    );
    let jdk = configured(&["OP_NOVA_JAVA_HOME", "FORGE_JAVA_HOME", "JAVA_HOME"]).unwrap_or_else(|| {
        if cfg!(windows) {
            configured(&["ProgramFiles"])
                .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
                .join("Android/Android Studio/jbr")
        } else {
            if cfg!(target_os = "linux") {
                PathBuf::from("/opt/android-studio/jbr")
            } else {
                PathBuf::from("/Applications/Android Studio.app/Contents/jbr/Contents/Home")
            }
        }
    });
    let bin = jdk.join("bin");
    ensure!(
        executable(&bin, "javac").is_file(),
        tr("请选择 JDK 17 或以上版本，设置 OP_NOVA_JAVA_HOME", "Set OP_NOVA_JAVA_HOME to JDK 17 or later")
    );
    let run = |c: &mut Command| -> Result<()> {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x08000000);
        }
        let tool = c.get_program().to_string_lossy().into_owned();
        let result = c
            .current_dir(work)
            .output()
            .with_context(|| tr_format!("无法运行 {0}", "Could not run {0}", tool))?;
        if !result.status.success() {
            let log = work.join("build.log");
            let output = [result.stdout, result.stderr].concat();
            let reason = String::from_utf8_lossy(&output);
            let stage = c.get_args().next().unwrap_or_default().to_string_lossy();
            fs::write(&log, &output)?;
            anyhow::bail!(tr_format!(
                "{0} {1} 失败 ({2}) · {3}",
                "{0} {1} failed ({2}) · {3}",
                tool,
                stage,
                result.status,
                reason.lines().take(3).collect::<Vec<_>>().join(" / ")
            ));
        }
        Ok(())
    };
    for dir in ["classes", "dex", "res/drawable-nodpi"] {
        fs::create_dir_all(work.join(dir))?;
    }
    fs::write(work.join("res/drawable-nodpi/icon.png"), include_bytes!("../assets/nova.png"))?;
    let aapt = executable(&bt, "aapt2");
    run(Command::new(&aapt).args(["compile", "--dir", "res", "-o", "res.zip"]))?;
    run(Command::new(&aapt).arg("link").arg("-I").arg(&jar).args([
        "--manifest",
        "AndroidManifest.xml",
        "-A",
        "Assets",
        "--min-sdk-version",
        "26",
        "--target-sdk-version",
        "36",
        "-o",
        "unsigned.apk",
        "res.zip",
    ]))?;
    run(Command::new(executable(&bin, "javac"))
        .args(["-source", "8", "-target", "8", "-encoding", "UTF-8", "-classpath"])
        .arg(&jar)
        .args(["-d", "classes", "Player.java"]))?;
    let mut d8 = Command::new(executable(&bin, "java"));
    d8.arg("-cp").arg(bt.join("lib/d8.jar")).args(["com.android.tools.r8.D8", "--lib"]).arg(&jar).args([
        "--min-api",
        "26",
        "--output",
        "dex",
    ]);
    for entry in fs::read_dir(work.join("classes/studio/opforge"))? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "class") {
            d8.arg(path);
        }
    }
    run(&mut d8)?;
    let apk = fs::OpenOptions::new().read(true).write(true).open(work.join("unsigned.apk"))?;
    let mut zip = zip::ZipWriter::new_append(apk)?;
    zip.start_file("classes.dex", zip::write::SimpleFileOptions::default())?;
    io::copy(&mut fs::File::open(work.join("dex/classes.dex"))?, &mut zip)?;
    drop(zip.finish()?);
    run(Command::new(executable(&bt, "zipalign")).args([
        "-f",
        "-P",
        "16",
        "4",
        "unsigned.apk",
        "aligned.apk",
    ]))?;
    let mut key = home().join(".android/debug.keystore");
    if !key.is_file() {
        fs::create_dir_all(support())?;
        key = support().join("test.keystore");
        if !key.is_file() {
            run(Command::new(executable(&bin, "keytool"))
                .args(["-genkeypair", "-keystore"])
                .arg(&key)
                .args([
                    "-storepass",
                    "android",
                    "-keypass",
                    "android",
                    "-alias",
                    "androiddebugkey",
                    "-keyalg",
                    "RSA",
                    "-validity",
                    "3650",
                    "-dname",
                    "CN=Android Debug,O=Android,C=US",
                ]))?;
        }
    }
    let signer = bt.join("lib/apksigner.jar");
    let java = executable(&bin, "java");
    run(Command::new(&java).arg("-jar").arg(&signer).args(["sign", "--ks"]).arg(key).args([
        "--ks-pass",
        "pass:android",
        "--key-pass",
        "pass:android",
        "--ks-key-alias",
        "androiddebugkey",
        "--out",
        "../Preview.apk",
        "aligned.apk",
    ]))?;
    run(Command::new(&java).arg("-jar").arg(signer).args(["verify", "../Preview.apk"]))
}
