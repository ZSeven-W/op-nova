//! Re-play commands through the same lab as manual play, then capture real Jian frames.
use crate::i18n::tr;
use crate::{
    design,
    library::{Library, atomic, stamp},
    studio::Nova,
};
use anyhow::{Result, ensure};
use jian_ui::WgpuWindowHost;
use serde_json::{Value, json};
use std::fs;

pub fn review(lib: &Library) -> Result<Value> {
    let mut studio = Nova::new(lib.clone())?;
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
    let title = tr("战斗验收", "Battle review");
    let lang = crate::i18n::resolved().code();
    let css = r#"<style>body{max-width:1060px;margin:40px auto;background:#0f1020;color:#e9e7ff;font:16px system-ui}img{max-width:100%;border-radius:16px}section{margin:32px 0}button,textarea,select{font:inherit;color:inherit;background:#292841;border:1px solid #57577a;padding:10px;border-radius:8px}textarea{width:74%;vertical-align:middle}button{cursor:pointer;background:#7149c9}p{color:#b5b2d6}</style>"#;
    let mut body = format!(
        r#"<!doctype html><html lang="{lang}"><meta charset="utf-8"><title>OP Nova · {title}</title>{css}<h1>{title}</h1>"#
    );
    body.push_str("<p>");
    body.push_str(&tr_format!(
        "{0} · {1} · 检查 {2} 个状态 · 技能序列 {3}",
        "{0} · {1} · {2} states checked · Skill sequence {3}",
        design::dimension(lib),
        if win { tr("已通关", "Won") } else { tr("未找到通关路线", "No winning path") },
        graph.rows.len(),
        format_args!("{:?}", graph.path)
    ));
    body.push_str("</p>");
    for (w, h) in [(1100, 704), (1600, 900)] {
        let mut host = WgpuWindowHost::new_offscreen(w, h, 1.)?;
        let state = Nova::new(lib.clone())?;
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
                tr("开局", "Start")
            } else if i + 1 == trace.len() {
                tr("胜利", "Victory")
            } else {
                tr("换波", "Next wave")
            };
            let wave = tr_format!("第 {0} 波", "Wave {0}", step.wave + 1);
            let pending = tr("待检查", "Pending");
            let pass = tr("通过", "Pass");
            let revise = tr("返工", "Revise");
            let hint = tr("记录需要调整的位置和原因", "Describe what needs changing and why");
            body.push_str(&format!(r#"<section><h3>{tag} · {wave} · {w} × {h}</h3><a href="{name}"><img src="{name}"></a><p><select><option>{pending}</option><option>{pass}</option><option>{revise}</option></select> <textarea placeholder="{hint}"></textarea></p></section>"#));
            shots.push(name)
        }
    }
    let export = tr("导出验收意见", "Export review notes");
    body.push_str(&format!(r#"<button onclick="save()">{export}</button>"#));
    body.push_str(r##"<script>
function save(){const report=Array.from(document.querySelectorAll("section")).map(s=>[s.querySelector("h3").innerText,s.querySelector("select").value,s.querySelector("textarea").value,s.querySelector("img").getAttribute("src")].join(" · ")).join("\n\n");const a=document.createElement("a");a.href=URL.createObjectURL(new Blob([report],{type:"text/plain"}));a.download=document.querySelector("h1").textContent+".md";a.click();}</script></html>"##);
    ensure!(
        design::flat(lib) == studio.design.flat && crate::battle::current(lib)? == studio.lab.script,
        tr("验收期间项目发生变化，请重试", "Project changed during review. Try again.")
    );
    let summary = json!({"review":dir.join("index.html"),"solved":win,"dimension":design::dimension(lib),"moves":graph.path,"frames":shots,"trace":trace,"source":if studio.lab.applied{"applied"}else{"draft"}});
    atomic(&dir.join("index.html"), body.as_bytes())?;
    atomic(&dir.join("replay.json"), &serde_json::to_vec_pretty(&summary)?)?;
    Ok(summary)
}
