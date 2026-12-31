use super::*;
impl Nova {
    pub(super) fn composer(&self, v: &Entity<Self>, x: f32, y: f32, w: f32, win: &Window) -> Div {
        let k = self.mode;
        let hint = if k == 3 {
            tr(
                "描述这一关的敌人、技能、触发条件和胜负规则…",
                "Describe enemies, skills, triggers and win conditions…",
            )
        } else if k == 1 {
            tr("描述想生成的图片…", "Describe the image you want to create…")
        } else if self.reference {
            tr("描述希望对参考素材做的修改…", "Describe how to change the reference…")
        } else {
            tr("描述你想创建的 3D 模型…", "Describe the 3D model you want to create…")
        };
        let raw = format!("{}{}{}", self.prompt, self.composing, if self.typing { "│" } else { "" });
        let limit = ((w - 86.) / 14.) as usize;
        let value = if self.prompt.is_empty() && !self.typing {
            hint.to_owned()
        } else if raw.chars().count() > limit {
            format!("…{}", raw.chars().skip(raw.chars().count() - limit).collect::<String>())
        } else {
            raw
        };
        let input = row().w(w - 32.).h(32.).rounded(7.).child(ico(SPARK, 17., LILAC)).child(txt(
            value,
            14.,
            if self.prompt.is_empty() {
                MUTED
            } else if self.select_all {
                LILAC
            } else {
                INK
            },
            450,
        ));
        let mut d = pos(x, y, w, 93.)
            .id("composer")
            .border_1()
            .border_color(c(if self.typing { 0xb49cff } else { 0x404459 }))
            .rounded(13.)
            .bg(Color::rgba_u8(22, 23, 36, 0.93))
            .block_mouse()
            .px(15.)
            .py(9.)
            .flex_col()
            .justify_between()
            .shadow(BoxShadow {
                offset_x: 0.,
                offset_y: 6.,
                blur_radius: 24.,
                spread_radius: 0.,
                color: Color::rgba_u8(3, 2, 15, 0.42),
            })
            .child(action(input, v, "prompt", |s| {
                s.typing = true;
                Ok(())
            }));
        let mut buttons = row().gap(6.);
        if matches!(k, 1 | 2)
            && !self.current.is_empty()
            && (self.spec().is_some() && k == 2 || !self.is_model())
        {
            buttons = buttons.child(action(
                controls::fit(
                    win,
                    w * 0.21,
                    tr("参考当前", "Reference"),
                    LAYERS,
                    if self.reference { Tone::Accent } else { Tone::Secondary },
                ),
                v,
                "ref",
                |s| {
                    s.reference = !s.reference;
                    Ok(())
                },
            ));
        }
        if !self.design.text.is_empty() {
            buttons = buttons.child(action(
                controls::fit(win, w * 0.235, tr("引用游戏设定", "Game brief"), BOOK, Tone::Quiet),
                v,
                "context",
                |s| {
                    s.mode(0)?;
                    s.design.editing = true;
                    Ok(())
                },
            ));
        }
        let send = action(
            controls::fit(
                win,
                w * 0.27,
                if self.busy.is_some() {
                    tr("处理中", "Working…")
                } else if k == 3 {
                    tr("生成脚本", "Write script")
                } else if k == 1 {
                    tr("生成图片", "Create image")
                } else {
                    tr("生成模型", "Build model")
                },
                if self.busy.is_some() { ROTATE } else { SEND },
                Tone::Primary,
            ),
            v,
            "send",
            move |s| s.run(k),
        );
        let enhance = action(
            controls::fit(win, w * 0.165, tr("润色", "Refine"), SPARK, Tone::Quiet),
            v,
            "enhance",
            |s| s.run(0),
        );
        d = d.child(
            row().justify_between().w(w - 32.).child(buttons).child(row().child(enhance).child(send)),
        );
        d
    }
}
