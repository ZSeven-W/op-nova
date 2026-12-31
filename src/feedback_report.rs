//! An explicit local save. The self-contained report has no playtest URL,
//! game sources, project paths, network requests or references to temporary files.
use crate::{
    feedback::Note,
    i18n::{self, tr},
    library::{self, Library},
    phone::Source,
};
use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;
use std::{fs, path::PathBuf};

pub fn save(lib: &Library, src: &Source, notes: &[Note]) -> Result<PathBuf> {
    ensure!(!notes.is_empty(), tr("还没有反馈", "No feedback yet"));
    let folder = lib.0.join("Reviews");
    ensure!(!folder.is_symlink(), tr("无效工作区", "Invalid workspace"));
    fs::create_dir_all(&folder)?;
    let path = folder.join(format!("playtest-{}.html", library::stamp()));
    let rows = notes
        .iter()
        .map(|note| {
            let clip = note.clip.as_ref().map(|c| {
                let frames = c
                    .frames
                    .iter()
                    .map(|frame| json!([frame.ms, STANDARD.encode(&*frame.bytes)]))
                    .collect::<Vec<_>>();
                json!({"frames": frames, "mark": c.mark, "portrait": c.portrait})
            });
            json!({"text":note.request(),"clip":clip})
        })
        .collect::<Vec<_>>();
    let info = json!({
        "title":src.title,"edition":src.label(),"rows":rows,
        "heading":tr("试玩记录","Playtest report"),
        "play":tr("播放","Play"), "pause":tr("暂停","Pause"),
        "previous":tr("上一帧","Previous frame"),"next":tr("下一帧","Next frame"),
        "marker":tr("标记位置","Marked position"),"timeline":tr("回放","Replay"),
        "number":tr("试玩反馈","Feedback")
    });
    // No user-controlled text enters HTML or script markup.
    let json = serde_json::to_string(&info)?
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026");
    let html = include_str!("../native/feedback.html")
        .replace("__LANG__", i18n::resolved().code())
        .replacen("__REPORT__", &json, 1);
    library::atomic(&path, html.as_bytes())?;
    Ok(path)
}
