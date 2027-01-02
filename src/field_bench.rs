//! Opt-in benchmark. This mounts the same Canvas and QuickJS Machine as F5,
//! without the editor chrome. Timings include simulation, drawing and GPU readback.
//! PNG encoding runs after the last measured frame.
use super::*;
use crate::program::{Machine, Program};
use jian_ui::WgpuWindowHost;
use std::{
    fmt::Write as _,
    fs,
    path::PathBuf,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

struct Field(Machine);
impl Render for Field {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(Canvas {
            actors: self.0.motion.objects.clone(),
            logical_width: self.0.size.0,
            data: self.0.commands.clone(),
            packed: self.0.packed.clone(),
            art: Default::default(),
            shaders: self.0.shaders.clone(),
            profiler: self.0.profiler.clone(),
            level: self.0.level.clone(),
        })
    }
}

#[test]
#[ignore = "explicit offscreen GPU benchmark; requires NOVA_BENCH_OUT"]
fn moving_field() -> Result<()> {
    let base = PathBuf::from(std::env::var_os("NOVA_BENCH_OUT").expect("NOVA_BENCH_OUT"));
    let frames = std::env::var("NOVA_BENCH_FRAMES").unwrap_or_else(|_| "600".into()).parse::<u32>()?;
    let mut host = WgpuWindowHost::new_offscreen(1280, 720, 1.)?;
    assert_eq!(host.offscreen_sample_count(), Some(4));
    println!("backend={:?} MSAA=4", host.graphics_backend());
    let spec = Program {
        parameters: vec![],
        portrait: false,
        goal: "Render".into(),
        controls: "Replay".into(),
        systems: vec!["Movement".into()],
        code: include_str!("../benchmarks/field/field.js").into(),
    };
    let run = Machine::new(&spec, &Default::default())?;
    let view = host.new_entity(|_| Field(run));
    host.mount_root_view(&view);
    let mut csv = String::from("frame,update_us,draw_us,total_us\n");
    let mut images = vec![];
    let mut begin = 0;
    for index in 0..frames + 60 {
        if index == 60 {
            begin = SystemTime::now().duration_since(UNIX_EPOCH)?.as_micros();
        }
        let start = Instant::now();
        host.update_entity(&view, |s, cx| -> Result<()> {
            s.0.input.mx = index as f32;
            s.0.step(1. / 60.)?;
            cx.notify();
            Ok(())
        })?;
        let update = start.elapsed().as_micros();
        let (_, image) = host.render_offscreen_frame()?;
        let total = start.elapsed().as_micros();
        assert_eq!(image.len(), 1280 * 720 * 4);
        if index >= 60 {
            writeln!(csv, "{},{},{},{}", index - 60, update, total - update, total)?;
            if index == 60 || index == 60 + frames / 2 || index == frames + 59 {
                images.push((index - 60, image.to_vec()));
            }
        }
    }
    let end = SystemTime::now().duration_since(UNIX_EPOCH)?.as_micros();
    fs::write(base.with_extension("clock"), format!("{begin},{end}"))?;
    fs::write(base.with_extension("csv"), csv)?;
    for (frame, pixels) in images {
        image::save_buffer(
            base.with_extension(format!("{frame}.png")),
            &pixels,
            1280,
            720,
            image::ColorType::Rgba8,
        )?;
    }
    Ok(())
}
