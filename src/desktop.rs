use crate::i18n::tr;
use crate::{library::Library, studio::Nova};
use anyhow::Result;
use jian_gpu::{GpuConfig, PhysicalSize};
use jian_ui::{Entity, Modifiers, MouseButton, Point2D, WgpuWindowHost};
use std::time::{Duration, Instant};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalPosition, LogicalSize},
    event::{ElementState, Ime, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{Key, ModifiersState, NamedKey},
    raw_window_handle::{HasDisplayHandle, HasWindowHandle},
    window::{Window, WindowId},
};

pub fn run(lib: Library, smoke: bool) -> Result<()> {
    launch(lib, smoke, None)
}
pub fn launch(lib: Library, smoke: bool, arena: Option<bool>) -> Result<()> {
    let mut state = Nova::new(lib)?;
    if let Some(auto) = arena {
        state.start_survival(auto)?;
    }
    run_state(state, smoke)
}
pub fn standalone(lib: Library, smoke: bool) -> Result<()> {
    let mut state = Nova::initialize(lib, true)?;
    state.start_survival(false)?;
    run_state(state, smoke)
}
fn run_state(state: Nova, smoke: bool) -> Result<()> {
    let mut desktop = Desktop {
        host: None,
        window: None,
        view: None,
        studio: Some(state),
        cursor: Point2D::ZERO,
        keys: ModifiersState::empty(),
        ime: false,
        smoke,
        presented: false,
        started: Instant::now(),
        retry_frame: None,
    };
    EventLoop::new()?.run_app(&mut desktop)?;
    anyhow::ensure!(
        !smoke || desktop.presented,
        tr("编辑器首帧未显示", "Editor failed to draw the first frame")
    );
    Ok(())
}
struct Desktop {
    host: Option<WgpuWindowHost>,
    window: Option<Window>,
    view: Option<Entity<Nova>>,
    studio: Option<Nova>,
    cursor: Point2D,
    keys: ModifiersState,
    ime: bool,
    smoke: bool,
    presented: bool,
    started: Instant,
    retry_frame: Option<Instant>,
}
pub(crate) fn key(s: &mut Nova, key: &Key, text: Option<&str>, mods: ModifiersState) -> Result<()> {
    if *key == Key::Named(NamedKey::Escape) {
        if s.panel.open && s.menu.is_none() {
            s.dispatch_key();
            return Ok(());
        }
        if s.immersive && s.menu.is_none() {
            s.toggle_focus();
            return Ok(());
        }
        s.menu = None;
        s.typing = false;
        s.composing.clear();
        return Ok(());
    }
    if (mods.super_key() || mods.control_key()) && matches!(key,Key::Character(c) if c==",") {
        s.show_dispatch(0);
        return Ok(());
    }
    if s.menu.is_some() || s.panel.open {
        return Ok(());
    }
    if s.mode == 3 && *key == Key::Named(NamedKey::F8) {
        return s.play_solution();
    }
    if *key == Key::Named(NamedKey::Tab) && !s.typing && mods.is_empty() {
        if s.mode != 0 {
            s.toggle_focus();
        }
        return Ok(());
    }
    if s.mode == 3
        && !s.typing
        && let Key::Character(n) = key
        && let Ok(i) = n.parse::<usize>()
        && (1..=3).contains(&i)
    {
        s.replay = None;
        return s.lab.strike(i - 1);
    }
    if s.mode == 0 && s.typing {
        let cmd = mods.super_key() || mods.control_key();
        if cmd && let Key::Character(ch) = key {
            match ch.to_lowercase().as_str() {
                "c" => crate::tools::copy(&s.design.text)?,
                "x" => {
                    crate::tools::copy(&s.design.text)?;
                    s.design.replace(&s.lib, String::new(), true)?
                }
                "a" => s.select_all = true,
                "v" => s.type_str(&crate::platform::paste()?),
                "z" => s.history(mods.shift_key())?,
                _ => {}
            }
        } else {
            match key {
                Key::Named(NamedKey::Enter) if s.composing.is_empty() => {
                    if cmd {
                        s.run(4)?
                    } else {
                        s.type_str("\n")
                    }
                }
                Key::Named(NamedKey::Backspace) => {
                    s.design.insert(&s.lib, "", s.select_all, true)?;
                    s.select_all = false;
                }
                Key::Named(NamedKey::ArrowLeft) => {
                    s.select_all = false;
                    s.design.caret = if cmd {
                        0
                    } else {
                        s.design.text[..s.design.caret].char_indices().next_back().map_or(0, |v| v.0)
                    }
                }
                Key::Named(NamedKey::ArrowRight) => {
                    s.select_all = false;
                    s.design.caret = if cmd {
                        s.design.text.len()
                    } else {
                        s.design.caret
                            + s.design.text[s.design.caret..].chars().next().map_or(0, char::len_utf8)
                    }
                }
                Key::Character(_) | Key::Named(NamedKey::Space) => {
                    if let Some(t) = text {
                        s.type_str(t)
                    }
                }
                _ => {}
            }
        }
        return Ok(());
    }
    if s.immersive {
        if s.mode == 3 {
            return Ok(());
        }
        s.show_controls();
        return match key {
            Key::Named(NamedKey::ArrowLeft) => s.browse(-1),
            Key::Named(NamedKey::ArrowRight) => s.browse(1),
            Key::Character(ch) if ch == "0" => {
                s.camera = Default::default();
                Ok(())
            }
            _ => Ok(()),
        };
    }
    if mods.super_key() || mods.control_key() {
        if let Key::Character(letter) = key {
            match letter.to_lowercase().as_str() {
                "z" if !s.typing => s.history(mods.shift_key())?,
                "o" => s.choose(false)?,
                "n" => s.blank()?,
                "e" => s.export()?,
                "v" => {
                    s.typing = true;
                    s.type_str(&crate::platform::paste()?);
                }
                "a" if s.typing => s.select_all = true,
                "c" if s.typing => crate::tools::copy(&s.prompt)?,
                "x" if s.typing => {
                    crate::tools::copy(&s.prompt)?;
                    s.prompt.clear();
                }
                _ => {}
            }
        } else if *key == Key::Named(NamedKey::Backspace) {
            s.prompt.clear()
        }
    } else if s.typing {
        match key {
            Key::Named(NamedKey::Backspace) => {
                if s.select_all {
                    s.prompt.clear();
                    s.select_all = false;
                } else {
                    s.prompt.pop();
                }
            }
            Key::Named(NamedKey::Enter) if s.composing.is_empty() => s.run(s.mode)?,
            Key::Character(_) | Key::Named(NamedKey::Space) => {
                if let Some(t) = text {
                    s.type_str(t)
                }
            }
            _ => {}
        }
    }
    Ok(())
}
impl ApplicationHandler for Desktop {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.host.is_some() {
            return;
        }
        let attr = Window::default_attributes()
            .with_title(if self.studio.as_ref().unwrap().player_only {
                tr("星潮突围", "Star Surge")
            } else {
                "OP Nova"
            })
            .with_min_inner_size(LogicalSize::new(1100., 704.))
            .with_inner_size(LogicalSize::new(1376., 850.));
        #[cfg(target_os = "macos")]
        let attr = {
            use winit::platform::macos::WindowAttributesExtMacOS;
            self.studio.as_mut().unwrap().title_inset = 78.;
            attr.with_titlebar_transparent(true)
                .with_title_hidden(true)
                .with_fullsize_content_view(true)
                .with_theme(Some(winit::window::Theme::Dark))
        };
        #[cfg(windows)]
        let attr = {
            use winit::platform::windows::WindowAttributesExtWindows;
            let image =
                image::load_from_memory(include_bytes!("../assets/nova-mark-64.png")).unwrap().to_rgba8();
            let icon = winit::window::Icon::from_rgba(image.into_raw(), 64, 64).ok();
            attr.with_window_icon(icon.clone())
                .with_taskbar_icon(icon)
                .with_theme(Some(winit::window::Theme::Dark))
        };
        let win = el.create_window(attr).expect("create window");
        let size = win.inner_size();
        let scale = win.scale_factor() as f32;
        let mut host =
            WgpuWindowHost::new_native(GpuConfig::headless(), size.width, size.height, scale).expect("GPU");
        let view = host.new_entity(|_| self.studio.take().unwrap());
        host.mount_root_view(&view);
        // SAFETY: The surface is detached before the owning native window is dropped.
        unsafe {
            host.attach_surface(
                win.window_handle().unwrap().as_raw(),
                win.display_handle().unwrap().as_raw(),
                PhysicalSize::new(size.width, size.height),
                scale,
            )
            .expect("surface");
        }
        win.request_redraw();
        self.view = Some(view);
        self.host = Some(host);
        self.window = Some(win);
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, evt: WindowEvent) {
        let (Some(host), Some(win), Some(view)) = (&mut self.host, &self.window, &self.view) else {
            return;
        };
        let scale = win.scale_factor() as f32;
        let mods = Modifiers::empty();
        if host.read_entity(view, |s| s.arena.is_some()) {
            match &evt {
                WindowEvent::KeyboardInput { event, .. }
                    if !self.keys.super_key() && !self.keys.control_key() && !self.keys.alt_key() =>
                {
                    if let winit::keyboard::PhysicalKey::Code(code) = event.physical_key {
                        if code == winit::keyboard::KeyCode::Escape
                            && host.read_entity(view, |s| s.player_only)
                        {
                            host.detach_surface();
                            el.exit();
                            return;
                        }
                        host.update_entity(view, |s, cx| {
                            s.survival_key(code, event.state == ElementState::Pressed, event.repeat);
                            cx.notify()
                        });
                    }
                    win.request_redraw();
                    return;
                }
                WindowEvent::Focused(false) => host.update_entity(view, |s, cx| {
                    if let Some(g) = &mut s.arena {
                        g.input = [false; 4];
                        g.target = None;
                        if !g.auto && g.ended == 0 {
                            g.paused = true;
                        }
                    }
                    cx.notify();
                }),
                WindowEvent::DroppedFile(_) | WindowEvent::Ime(_) => return,
                WindowEvent::CursorMoved { position, .. } => host.update_entity(view, |s, _| {
                    if let Some(g) = &mut s.arena
                        && g.target.is_some()
                    {
                        let size = win.inner_size();
                        g.target = Some(
                            Point2D::new(
                                position.x as f32 / size.width.max(1) as f32,
                                position.y as f32 / size.height.max(1) as f32,
                            ) * crate::survival::FIELD,
                        );
                    }
                }),
                WindowEvent::MouseInput { button: winit::event::MouseButton::Left, state, .. } => {
                    let size = win.inner_size().to_logical::<f32>(scale as f64);
                    let pt = self.cursor / Point2D::new(size.width, size.height) * crate::survival::FIELD;
                    host.update_entity(view, |s, _| {
                        if let Some(g) = &mut s.arena {
                            if *state == ElementState::Released {
                                g.target = None;
                            } else if pt.y > 105.
                                && pt.y < 710.
                                && !g.editing
                                && !g.paused
                                && g.choices.is_none()
                                && g.ended == 0
                            {
                                g.auto = false;
                                g.target = Some(pt);
                            }
                        }
                    });
                }
                _ => (),
            }
        }
        match evt {
            WindowEvent::CloseRequested => {
                host.detach_surface();
                el.exit();
                return;
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                let size = win.inner_size();
                let _ = host.resize(size.width.max(1), size.height.max(1), scale);
            }
            WindowEvent::RedrawRequested => {
                if self.retry_frame.is_some_and(|deadline| Instant::now() < deadline) {
                    return;
                }
                if let Err(e) = host.present_surface_frame(|| win.pre_present_notify()) {
                    if self.retry_frame.is_none() {
                        eprintln!("{e}");
                    }
                    self.retry_frame = Some(Instant::now() + Duration::from_millis(220));
                    return;
                }
                self.retry_frame = None;
                if self.smoke {
                    self.presented = true;
                    host.detach_surface();
                    el.exit();
                    return;
                }
                let typing = host.read_entity(view, |s| s.typing);
                if typing != self.ime {
                    self.ime = typing;
                    win.set_ime_allowed(typing);
                    let size = win.inner_size().to_logical::<f64>(win.scale_factor());
                    win.set_ime_cursor_area(
                        LogicalPosition::new(size.width * 0.3, size.height - 100.),
                        LogicalSize::new(1., 21.),
                    );
                }
                return;
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Point2D::new(position.x as f32, position.y as f32) / scale;
                host.mouse_move(self.cursor, mods);
                if host.read_entity(view, |s| s.drag.is_some() || s.immersive) {
                    host.update_entity(view, |s, cx| {
                        s.show_controls();
                        s.drag_to(self.cursor);
                        cx.notify()
                    });
                }
            }
            WindowEvent::MouseInput { button: winit::event::MouseButton::Left, state, .. } => {
                if state == ElementState::Pressed {
                    let draggable = self.cursor.y < 56. && host.window().hit_test(self.cursor).is_empty();
                    if draggable && win.fullscreen().is_none() {
                        let _ = win.drag_window();
                        return;
                    }
                    host.mouse_down(self.cursor, MouseButton::Left, mods, 1);
                } else {
                    host.update_entity(view, |s, cx| {
                        s.release(self.cursor);
                        cx.notify()
                    });
                    host.mouse_up(self.cursor, MouseButton::Left, mods);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y * 30.,
                    MouseScrollDelta::PixelDelta(d) => d.y as f32 / scale,
                };
                host.scroll_wheel(self.cursor, 0., -y, mods);
            }
            WindowEvent::DroppedFile(path) => host.update_entity(view, |s, cx| {
                let r = s.import(&path);
                s.report(r);
                cx.notify()
            }),
            WindowEvent::Focused(false) => {
                self.keys = ModifiersState::empty();
                host.update_entity(view, |s, _| s.drag = None)
            }
            WindowEvent::ModifiersChanged(m) => self.keys = m.state(),
            WindowEvent::Ime(Ime::Commit(t)) => host.update_entity(view, |s, cx| {
                s.composing.clear();
                s.type_str(&t);
                cx.notify()
            }),
            WindowEvent::Ime(Ime::Preedit(t, _)) => host.update_entity(view, |s, cx| {
                s.composing = t;
                cx.notify()
            }),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if event.repeat && matches!(event.logical_key, Key::Named(NamedKey::Tab | NamedKey::Escape))
                {
                    return;
                }
                if self.keys.control_key()
                    && self.keys.super_key()
                    && matches!(&event.logical_key, Key::Character(c) if c.eq_ignore_ascii_case("f"))
                {
                    if !event.repeat {
                        let next = win
                            .fullscreen()
                            .is_none()
                            .then_some(winit::window::Fullscreen::Borderless(None));
                        win.set_fullscreen(next);
                    }
                    return;
                }
                if self.keys.super_key() && matches!(&event.logical_key,Key::Character(c) if c=="q"||c=="w")
                {
                    host.detach_surface();
                    el.exit();
                    return;
                }
                host.update_entity(view, |s, cx| {
                    let r = key(s, &event.logical_key, event.text.as_deref(), self.keys);
                    s.report(r);
                    cx.notify()
                });
            }
            _ => return,
        }
        win.request_redraw()
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.smoke && self.started.elapsed() > Duration::from_secs(45) {
            if let Some(host) = &mut self.host {
                host.detach_surface();
            }
            el.exit();
            return;
        }
        if let Some(deadline) = self.retry_frame {
            if let Some(win) = &self.window
                && Instant::now() >= deadline
            {
                win.request_redraw();
            }
            el.set_control_flow(ControlFlow::WaitUntil(
                deadline.max(Instant::now() + Duration::from_millis(16)),
            ));
            return;
        }
        let tick_ms = if let (Some(h), Some(v)) = (&self.host, &self.view)
            && h.read_entity(v, |s| {
                s.arena.is_some() || s.mode == 3 && (s.lab.attack.is_some() || s.replay.is_some())
            }) {
            16
        } else {
            200
        };
        el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(tick_ms)));
        if let (Some(host), Some(view), Some(win)) = (&mut self.host, &self.view, &self.window) {
            host.update_entity(view, |s, cx| {
                let redraw = match s.tick() {
                    Ok(d) => d,
                    Err(e) => {
                        s.report(Err(e));
                        true
                    }
                };
                if redraw {
                    cx.notify();
                    win.request_redraw();
                }
            })
        }
    }
}

pub fn capture(lib: Library, out: &str, small: bool, mode: Option<usize>) -> Result<()> {
    let (w, h) = if small { (1100, 704) } else { (1440, 900) };
    let mut host = WgpuWindowHost::new_offscreen(w, h, 1.)?;
    let mut studio = Nova::new(lib)?;
    if let Some(k) = mode {
        anyhow::ensure!(k <= 7, tr("无效工作区", "Invalid workspace"));
        if k >= 4 {
            studio.show_dispatch(k - 4);
        } else {
            studio.mode(k)?;
        }
    }
    let v = host.new_entity(|_| studio);
    host.mount_root_view(&v);
    let (_, pixels) = host.render_offscreen_rgba8()?;
    image::save_buffer(out, &pixels, w, h, image::ColorType::Rgba8)?;
    Ok(())
}
