//! Re-play commands through the same lab as manual play, then capture real Jian frames.
use crate::{
    design,
    library::{Library, atomic, stamp},
    studio::Forge,
};
use anyhow::{Result, ensure};
use jian_ui::WgpuWindowHost;
use serde_json::{Value, json};
use std::fs;

pub fn review(lib: &Library) -> Result<Value> {
    let mut studio = Forge::new(lib.clone())?;
    studio.mode(3)?;
    studio.immersive = true;
    let graph = studio.lab.script.compile()?;
    let dir = lib.0.join("Reviews").join(stamp());
    fs::create_dir_all(&dir)?;
    atomic(&dir.join("script.json"), &serde_json::to_vec_pretty(&studio.lab.script)?)?;
    let mut trace = vec![studio.lab.state];
    for &step in &graph.path {
        studio.lab.strike(step - 1)?;
        trace.push(studio.lab.state);
    }
    let win = studio.lab.script.result(studio.lab.state) == 1;
    let mut shots = vec![];
    let mut body = String::from(
        r#"<!doctype html><html lang="zh"><meta charset="utf-8"><title>OP Forge · 战斗验收</title>
<style>body{max-width:1060px;margin:40px auto;background:#0f1020;color:#e9e7ff;font:16px system-ui}img{max-width:100%;border-radius:16px}section{margin:32px 0}button,textarea,select{font:inherit;color:inherit;background:#292841;border:1px solid #57577a;padding:10px;border-radius:8px}textarea{width:74%;vertical-align:middle}button{cursor:pointer;background:#7149c9}p{color:#b5b2d6}</style><h1>战斗验收</h1>"#,
    );
    body.push_str(&format!(
        "<p>{} · {} · 检查 {} 个状态 · 技能序列 {:?}</p>",
        design::dimension(lib),
        if win { "已通关" } else { "未找到通关路线" },
        graph.rows.len(),
        graph.path
    ));
    for (w, h) in [(1100, 704), (1600, 900)] {
        let mut host = WgpuWindowHost::new_offscreen(w, h, 1.)?;
        let state = Forge::new(lib.clone())?;
        let view = host.new_entity(|_| state);
        host.mount_root_view(&view);
        host.update_entity(&view, |s, cx| -> Result<()> {
            s.mode(3)?;
            s.lab.script = studio.lab.script.clone();
            s.immersive = true;
            cx.notify();
            Ok(())
        })?;
        for (i, step) in trace.iter().enumerate() {
            if i > 0 && step.wave == trace[i - 1].wave && i + 1 < trace.len() {
                continue;
            }
            host.update_entity(&view, |s, cx| {
                s.lab.state = *step;
                s.lab.attack = None;
                cx.notify();
            });
            let name = format!("{w}x{h}-turn-{i:02}.png");
            let (_, rgba) = host.render_offscreen_rgba8()?;
            image::save_buffer(dir.join(&name), &rgba, w, h, image::ColorType::Rgba8)?;
            let tag = if i == 0 {
                "开局"
            } else if i + 1 == trace.len() {
                "胜利"
            } else {
                "换波"
            };
            body.push_str(&format!(r#"<section><h3>{tag} · 第 {} 波 · {w} × {h}</h3><a href="{name}"><img src="{name}"></a><p><select><option>待检查</option><option>通过</option><option>返工</option></select> <textarea placeholder="记录需要调整的位置和原因"></textarea></p></section>"#,step.wave+1));
            shots.push(name)
        }
    }
    body.push_str(r##"<button onclick="save()">导出验收意见</button><script>
function save(){const report=Array.from(document.querySelectorAll("section")).map(s=>[s.querySelector("h3").innerText,s.querySelector("select").value,s.querySelector("textarea").value,s.querySelector("img").getAttribute("src")].join(" · ")).join("\n\n");const a=document.createElement("a");a.href=URL.createObjectURL(new Blob([report],{type:"text/plain"}));a.download="战斗验收.md";a.click();}</script></html>"##);
    ensure!(
        design::flat(lib) == studio.design.flat && crate::battle::current(lib)? == studio.lab.script,
        "验收期间项目发生变化，请重试"
    );
    let summary = json!({"review":dir.join("index.html"),"solved":win,"dimension":design::dimension(lib),"moves":graph.path,"frames":shots,"trace":trace,"source":if studio.lab.applied{"applied"}else{"draft"}});
    atomic(&dir.join("index.html"), body.as_bytes())?;
    atomic(&dir.join("replay.json"), &serde_json::to_vec_pretty(&summary)?)?;
    Ok(summary)
}
