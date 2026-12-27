use super::*;
use crate::{play::Game, program::Program};
use jian_kit::{Density, Stepper, Theme};

impl Nova {
    pub(super) fn tuning_card(&self, v: &Entity<Self>, program: &Program, width: f32, dialog: bool) -> Div {
        let inner = width - 44.;
        let mut theme = Theme::dark(Density::Default);
        theme.surface = c(0x242538);
        theme.border = c(0x42445c);
        theme.surface_hover = c(ACTIVE);
        theme.text_primary = c(INK);
        let heading = row()
            .w(inner)
            .justify_between()
            .child(row().child(ico(SLIDERS, 18., LILAC)).child(title(tr("调玩法", "Tune game"))))
            .when(dialog, |d| d.child(action(ico_btn(CLOSE), v, "tune-close", |_| Ok(()))));
        let mut card = glass(v_flex().w(width).p(21.).gap(15.), 0.98).child(heading);
        let mut instructions = v_flex().gap(3.).w(inner);
        for r in design_ui::wrap(&program.controls, inner / 13.).into_iter().take(2) {
            instructions = instructions.child(txt(&program.controls[r], 13., MUTED, 480));
        }
        card = card.child(instructions).child(line(inner));
        let changes = program
            .parameters
            .iter()
            .map(|p| (p.id.clone(), serde_json::Value::Null))
            .collect::<serde_json::Map<_, _>>();
        for param in &program.parameters {
            let id = param.id.clone();
            let label = param.label.clone();
            let current = param.current();
            let state = v.clone();
            let meter = (inner - 148.).max(54.);
            let fraction = (current - param.min) as f32 / (param.max - param.min).max(1) as f32;
            let stepper =
                Stepper::new(format!("tune-{}", id), label.clone(), current, param.min, param.max)
                    .step(param.step)
                    .theme(theme)
                    .on_change(move |value, _, app| {
                        state.update(app, |s, cx| {
                            let result = s.tune_game(&json!({(id.as_str()):value}));
                            if result.is_err() {
                                s.menu = None
                            }
                            s.report(result);
                            cx.notify()
                        })
                    });
            card = card.child(
                row()
                    .w(inner)
                    .h(46.)
                    .justify_between()
                    .child(v_flex().w(meter).gap(8.).child(txt(label, 14., INK, 590)).child(
                        div().w(meter).h(4.).rounded(2.).bg(c(LINE)).child(
                            div().w(meter * fraction.clamp(0., 1.)).h(4.).rounded(2.).bg(c(0x9981f3)),
                        ),
                    ))
                    .child(stepper),
            );
        }
        card = card.child(line(inner)).child(
            row()
                .w(inner)
                .justify_between()
                .child(action(
                    subtle(row().px(5.).h(36.)).child(ico(ROTATE, 14., MUTED)).child(txt(
                        tr("恢复默认", "Reset values"),
                        12.,
                        MUTED,
                        540,
                    )),
                    v,
                    "tune-reset",
                    move |s| {
                        s.tune_game(&serde_json::Value::Object(changes.clone()))?;
                        if dialog {
                            s.open_menu(Menu::Tuning)
                        }
                        Ok(())
                    },
                ))
                .child(action(
                    chip(134., 39., PRIMARY)
                        .child(ico(PLAY, 15., INK))
                        .child(txt(tr("试玩", "Play"), 14., INK, 600))
                        .child(txt("F5", 11., 0xe6dfff, 650)),
                    v,
                    "run-plan",
                    Nova::start_game,
                )),
        );
        card
    }

    pub(super) fn tuning_dialog(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let overlay = pos(0., 0., w, h).flex_row().items_center().justify_center().child(action(
            pos(0., 0., w, h).bg(Color::rgba_u8(4, 5, 13, 0.72)),
            v,
            "dismiss-tuning",
            |_| Ok(()),
        ));
        if let Some(Game::Script { program }) = self.design.plan.as_ref().and_then(|p| p.game.as_ref()) {
            return overlay.child(self.tuning_card(v, program, 420f32.min(w - 40.), true));
        }
        overlay
    }
}
