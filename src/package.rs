//! Build a standalone native viewer, including only assets in the open folder.
use crate::i18n::tr;
use crate::library::{Library, stamp};
use anyhow::{Context, Result, bail, ensure};
use jian_ui::scene3d::Vec3;
use serde_json::{Value, json};
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    process::Command,
};

pub const TARGETS: &[&str] = &[
    #[cfg(target_os = "macos")]
    "macos",
    "android",
    #[cfg(target_os = "macos")]
    "ios-sim",
    #[cfg(target_os = "macos")]
    "ios",
    "windows",
    "linux",
    "web",
    "wechat",
];
pub fn labels() -> [&'static str; TARGETS.len()] {
    [
        #[cfg(target_os = "macos")]
        tr("macOS   /   Apple 芯片  .app", "macOS   /   Apple silicon  .app"),
        tr("Android   /   测试签名  .apk", "Android   /   Debug signed  .apk"),
        #[cfg(target_os = "macos")]
        tr("iOS   /   模拟器  .app", "iOS   /   Simulator  .app"),
        #[cfg(target_os = "macos")]
        tr("iOS   /   真机未签名  .ipa", "iOS   /   Unsigned device  .ipa"),
        tr("Windows   /   x64 单文件  .exe", "Windows   /   x64 executable  .exe"),
        tr("Linux   /   x64 运行包  .zip", "Linux   /   x64 bundle  .zip"),
        tr("Web   /   离线网页  .zip", "Web   /   Offline site  .zip"),
        tr("微信小程序   /   开发者工具工程  .zip", "WeChat   /   Mini Program  .zip"),
    ]
}
fn mesh(m: &op_editor_core::model3d::Model3d) -> Result<Vec<u8>> {
    let scene = op_editor_ui::widgets::model3d::scene(m, 1., 0.);
    pack_geometry(scene.objects)
}
fn imported_mesh(lib: &Library, name: &str) -> Result<Vec<u8>> {
    pack_geometry(crate::imported::load(&fs::read(lib.path(name)?)?)?.pieces)
}
pub(crate) fn vertex_color(mesh: &jian_ui::scene3d::Mesh3d, i: usize) -> Vec3 {
    let mut color = Vec3::ONE;
    if let Some(c) = mesh.colors().and_then(|a| a.get(i)) {
        color *= Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32) / 255.;
    }
    if let (Some(texture), Some(uv)) = (mesh.texture(), mesh.uvs().and_then(|a| a.get(i))) {
        let [w, h] = texture.size();
        let x = (uv[0].clamp(0., 1.) * (w - 1) as f32).round() as u32;
        let y = (uv[1].clamp(0., 1.) * (h - 1) as f32).round() as u32;
        let t = &texture.pixels()[((y * w + x) * 4) as usize..];
        color *= Vec3::new(t[0] as f32, t[1] as f32, t[2] as f32) / 255.;
    }

    color
}
pub(crate) fn pack_geometry(objects: Vec<jian_ui::scene3d::Object3d>) -> Result<Vec<u8>> {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = -lo;
    let mut verts = vec![];
    let mut indices = vec![];
    for o in objects {
        let start = verts.len() as u32;
        let normals = o.mesh.normals();
        let inverse = o.transform.inverse().transpose();
        for (i, pos) in o.mesh.positions().iter().enumerate() {
            let point = o.transform.transform_point3((*pos).into());
            let normal =
                inverse.transform_vector3(normals.map_or(Vec3::Y, |n| n[i].into())).normalize_or_zero();
            lo = lo.min(point);
            hi = hi.max(point);
            let color = Vec3::new(o.color.r, o.color.g, o.color.b) * vertex_color(&o.mesh, i);
            verts.push((point, normal, color.to_array()));
        }
        indices.extend(o.mesh.indices().iter().map(|idx| start + *idx));
    }
    ensure!(!verts.is_empty() && verts.len() < 4_000_000, tr("模型为空或过大", "Model empty or too large"));
    let center = (lo + hi) * 0.5;
    let size = (hi - lo).max_element() * 0.5;
    let mut out = Vec::with_capacity(8 + 36 * verts.len() + 4 * indices.len());
    out.extend((verts.len() as u32).to_le_bytes());
    out.extend((indices.len() as u32).to_le_bytes());
    for (pos, normal, color) in verts {
        for value in
            ((pos - center) / size.max(0.01)).to_array().into_iter().chain(normal.to_array()).chain(color)
        {
            out.extend(value.to_le_bytes());
        }
    }
    for idx in indices {
        out.extend(idx.to_le_bytes())
    }
    Ok(out)
}
fn run(dir: &Path, exe: &str, args: &[&str]) -> Result<()> {
    let status = Command::new(exe)
        .args(args)
        .current_dir(dir)
        .output()
        .with_context(|| tr_format!("未找到 {0}", "Could not find {0}", exe))?;
    if !status.status.success() {
        let error = String::from_utf8_lossy(&status.stderr);
        let log = dir.join("build.log");
        fs::write(&log, format!("{}\n{error}", String::from_utf8_lossy(&status.stdout)))?;
        bail!(tr_format!(
            "{0} 失败，请查看 {1} · {2}",
            "{0} failed. See {1} · {2}",
            exe,
            log.display(),
            error.lines().next().unwrap_or("")
        ))
    }
    Ok(())
}
fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
pub fn build(lib: &Library, target: &str, name: Option<&str>) -> Result<Value> {
    build_with_appid(lib, target, name, None)
}
pub fn build_with_appid(
    lib: &Library,
    target: &str,
    name: Option<&str>,
    appid: Option<&str>,
) -> Result<Value> {
    if crate::publish::CHANNELS.contains(&target) {
        return crate::publish::prepare(lib, target, name, appid);
    }
    ensure!(
        TARGETS.contains(&target),
        tr_format!(
            "当前编辑器不支持此目标，请选择 {0}",
            "Unsupported target. Choose {0}",
            TARGETS.join("、")
        )
    );
    let doc = crate::design::Design::load(lib)?;
    if let Some(plan) = doc.plan
        && let Some(game) = &plan.game
    {
        if !matches!(game, crate::play::Game::Battle { .. }) {
            if target == "web" {
                return crate::mini::build(lib, target, name, "");
            }
            ensure!(
                target == std::env::consts::OS,
                crate::i18n::tr("该原型目前支持本机桌面打包", "Choose local desktop or Web for this game")
            );
            let path = crate::star_pack::prototype(lib, plan, name)?;
            return Ok(json!({"path":path,"target":target,"prototype":true}));
        }
        ensure!(
            crate::project::authored(lib)? == crate::battle::read(lib, crate::battle::LIVE)?,
            crate::i18n::tr("请先在战斗页应用当前脚本", "Apply the current battle script first")
        );
    } else if lib.0.join("plan.json").is_file() && crate::design::read_plan(lib, &doc.text).is_none() {
        anyhow::bail!(crate::i18n::tr(
            "设计已更改，请先重新生成游戏",
            "The brief changed. Generate again."
        ));
    }
    let entries = lib.list()?;
    let battle = crate::battle::read(lib, crate::battle::LIVE)?;
    ensure!(battle.is_some() || !entries.is_empty(), tr("请先添加素材", "Add an asset first"));
    let title = name
        .or_else(|| battle.as_ref().map(|r| r.title.as_str()))
        .or_else(|| lib.0.file_name()?.to_str())
        .unwrap_or("OP Nova Preview");
    ensure!(
        title.len() <= 120 && !title.trim().is_empty() && !title.chars().any(char::is_control),
        tr("应用名无效", "Invalid app name")
    );
    let mut hash = DefaultHasher::new();
    lib.0.hash(&mut hash);
    title.hash(&mut hash);
    let bundle = format!("studio.opforge.p{:x}", hash.finish());
    let dir = lib.0.join("Builds").join(format!("{target}-{}", stamp()));
    let work = dir.join("work");
    let assets = work.join("Assets");
    fs::create_dir_all(&assets)?;
    if matches!(target, "windows" | "linux" | "web" | "wechat") {
        let built = crate::portable::build(lib, &dir, target, title, &bundle, battle.as_ref(), appid)?;
        fs::remove_dir_all(&work)?;
        return Ok(built);
    }
    let mut items = vec![];
    for (i, e) in entries.iter().enumerate() {
        let ext = if e.image { e.file.rsplit('.').next().unwrap() } else { "mesh" };
        let key = format!("a{i}.{ext}");
        if e.image {
            let bytes = fs::read(lib.path(&e.file)?)?;
            jian_ui::scene3d::decode_texture(&bytes).map_err(anyhow::Error::msg)?;
            fs::write(assets.join(&key), bytes)?;
        } else {
            fs::write(
                assets.join(&key),
                if crate::imported::external(&e.file) {
                    imported_mesh(lib, &e.file)?
                } else {
                    mesh(&lib.model(&e.file)?)?
                },
            )?;
        }
        items.push(json!({"name":e.name,"file":key}));
    }
    fs::write(assets.join("index.json"), serde_json::to_vec(&json!({"title":title,"items":items}))?)?;
    if let Some(script) = &battle {
        let graph = script.compile()?;
        ensure!(
            !graph.path.is_empty(),
            tr("已应用的脚本缺少通关路径", "Applied script has no winning path")
        );
        let mut actors = vec![];
        for (index, file) in
            std::iter::once(&script.model).chain(script.waves.iter().map(|e| &e.model)).enumerate()
        {
            if crate::design::flat(lib) {
                let sprite = if index == 0 { &script.sprite } else { &script.waves[index - 1].sprite };
                let file = if sprite.is_empty() {
                    let key = format!("actor{index}.png");
                    fs::write(assets.join(&key), crate::battle::sprite(index > 0))?;
                    key
                } else {
                    let n = entries
                        .iter()
                        .position(|e| e.file == *sprite && e.image)
                        .context(tr("未找到精灵图", "Sprite not found"))?;
                    items[n]["file"].as_str().unwrap().to_string()
                };
                actors.push(file);
                continue;
            }
            let key = format!("actor{index}.mesh");
            let geometry = if crate::imported::external(file) {
                imported_mesh(lib, file)?
            } else {
                mesh(&crate::battle::actor(lib, file, index > 0)?)?
            };
            fs::write(assets.join(&key), geometry)?;
            actors.push(key);
        }
        if script.background.is_empty() {
            fs::write(assets.join("arena.png"), include_bytes!("../assets/arena.png"))?;
        } else {
            fs::copy(lib.path(&script.background)?, assets.join("arena.png"))?;
        }
        fs::write(
            assets.join("battle.json"),
            serde_json::to_vec(&json!({"rules":script,"rows":graph.rows,"actors":actors}))?,
        )?;
    }
    let result = if target == "android" {
        let manifest = format!(
            r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="{bundle}" android:versionCode="1" android:versionName="1.0">
          <uses-feature android:glEsVersion="0x00030000" android:required="true"/>
          <application android:label="{}" android:icon="@drawable/icon" android:allowBackup="false" android:theme="@android:style/Theme.Material.NoActionBar">
          <activity android:name="studio.opforge.Player" android:exported="true" android:configChanges="screenSize|orientation|keyboardHidden"><intent-filter><action android:name="android.intent.action.MAIN"/><category android:name="android.intent.category.LAUNCHER"/></intent-filter></activity>
          </application></manifest>"#,
            xml(title)
        );
        fs::write(work.join("AndroidManifest.xml"), manifest)?;
        fs::write(
            work.join("Player.java"),
            include_str!("../native/Player.java").replace(
                "// FORGE_COMBAT",
                &crate::export_i18n::template(include_str!("../native/Battle.java")),
            ),
        )?;
        crate::android::build(&work)?;
        dir.join("Preview.apk")
    } else {
        apple(&dir, &work, &assets, target, &bundle, title)?
    };
    fs::remove_dir_all(&work)?;
    let info = json!({"battle":battle.is_some(),"dimension":crate::design::dimension(lib),"path":result,"name":title,"target":target,"bundle":bundle,"assets":items.len(),"signing":match target{"android"=>"debug","macos"=>"ad-hoc","ios"=>"unsigned",_=>"simulator"}});
    fs::write(dir.join("build.json"), serde_json::to_vec_pretty(&info)?)?;
    Ok(info)
}
fn apple(
    dir: &Path,
    work: &Path,
    assets: &Path,
    target: &str,
    bundle: &str,
    title: &str,
) -> Result<PathBuf> {
    let mac = target == "macos";
    let (sdk, triple) = match target {
        "macos" => ("macosx", "arm64-apple-macosx14.0"),
        "ios-sim" => ("iphonesimulator", "arm64-apple-ios17.0-simulator"),
        _ => ("iphoneos", "arm64-apple-ios17.0"),
    };
    let app = if target == "ios" { work.join("Payload/Preview.app") } else { dir.join("Preview.app") };
    let root = if mac { app.join("Contents") } else { app.clone() };
    let bin = if mac { root.join("MacOS") } else { root.clone() };
    let res = if mac { root.join("Resources") } else { root.clone() };
    fs::create_dir_all(&bin)?;
    fs::create_dir_all(&res)?;
    fs::rename(assets, res.join("Assets"))?;
    let attrs = if mac {
        "<key>NSPrincipalClass</key><string>NSApplication</string><key>LSMinimumSystemVersion</key><string>14.0</string><key>NSHighResolutionCapable</key><true/><key>CFBundleIconFile</key><string>Nova.icns</string>"
    } else {
        "<key>UIApplicationSceneManifest</key><dict><key>UIApplicationSupportsMultipleScenes</key><false/><key>UISceneConfigurations</key><dict/></dict><key>CFBundleIcons</key><dict><key>CFBundlePrimaryIcon</key><dict><key>CFBundleIconFiles</key><array><string>AppIcon60x60</string></array></dict></dict><key>MinimumOSVersion</key><string>17.0</string><key>UILaunchScreen</key><dict/><key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array><key>UIRequiresFullScreen</key><true/>"
    };
    let info = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
    <key>CFBundleIdentifier</key><string>{bundle}</string><key>CFBundleExecutable</key><string>Player</string>
    <key>CFBundleName</key><string>{0}</string><key>CFBundleDisplayName</key><string>{0}</string>
    <key>CFBundleShortVersionString</key><string>1.0</string><key>CFBundleVersion</key><string>1</string>
    <key>CFBundlePackageType</key><string>APPL</string>{attrs}</dict></plist>"#,
        xml(title)
    );
    fs::write(root.join("Info.plist"), info)?;
    if mac
        && let Some(p) = std::env::current_exe()?.parent().map(|p| p.join("../Resources/Nova.icns"))
        && p.exists()
    {
        fs::copy(p, res.join("Nova.icns"))?;
    }
    if !mac {
        fs::write(work.join("Icon.png"), include_bytes!("../assets/nova.png"))?;
        for (scale, size) in [(2, "120"), (3, "180")] {
            let icon = res.join(format!("AppIcon60x60@{scale}x.png"));
            run(work, "/usr/bin/sips", &["-z", size, size, "Icon.png", "--out", icon.to_str().unwrap()])?;
        }
    }
    fs::write(
        work.join("Player.swift"),
        crate::export_i18n::template(concat!(
            include_str!("../native/Player.swift"),
            "\n",
            include_str!("../native/Battle.swift")
        )),
    )?;
    run(
        work,
        "/usr/bin/xcrun",
        &[
            "--sdk",
            sdk,
            "swiftc",
            "-O",
            "-suppress-warnings",
            "-target",
            triple,
            "Player.swift",
            "-o",
            bin.join("Player").to_str().unwrap(),
        ],
    )?;
    if target == "ios" {
        run(work, "/usr/bin/zip", &["-qry", "../Preview-unsigned.ipa", "Payload"])?;
        return Ok(dir.join("Preview-unsigned.ipa"));
    }
    run(work, "/usr/bin/codesign", &["--force", "--sign", "-", app.to_str().unwrap()])?;
    Ok(app)
}
