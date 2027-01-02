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

pub enum Startup {
    Editor,
    Setup,
    Survival { auto: bool },
}
pub fn launch(lib: Library, smoke: bool, start: Startup) -> Result<()> {
    let mut state = Nova::new(lib)?;
    state.updater.init(!smoke && !matches!(start, Startup::Survival { .. }));
    match start {
        Startup::Editor => {}
        Startup::Setup => state.setup_home(),
        Startup::Survival { auto } => state.start_survival(auto)?,
    }
    run_state(state, smoke)
}
pub fn play(lib: Library, smoke: bool, draft: bool) -> Result<()> {
    let mut app = Nova::new(lib)?;
    if draft {
        app.preview_saved_draft()?;
    } else {
        app.start_game()?;
    }
    run_state(app, smoke)
}
pub fn standalone(lib: Library, smoke: bool) -> Result<()> {
    let mut state = Nova::initialize(lib, true)?;
    if lib_is_prototype(&state.lib) {
        let data: crate::star_pack::Project =
            serde_json::from_slice(&std::fs::read(state.lib.path("project.json")?)?)?;
        state.entries = state.lib.list()?;
        state.start_session(data.title, data.game, data.art)?;
    } else {
        state.start_survival(false)?;
    }
    run_state(state, smoke)
}
fn lib_is_prototype(lib: &Library) -> bool {
    lib.0.join("project.json").is_file()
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
    if let (Some(h), Some(v)) = (&mut desktop.host, &desktop.view) {
        h.update_entity(v, |s, _| -> Result<()> {
            if s.busy.is_none() && (s.updater.restart || s.updater.automatic) {
                s.updater.handoff(&s.lib.0)?;
            }
            Ok(())
        })?;
    }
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
// Route keys to the Jian control only on the game brief page. Text editing,
// modal dialogs and running games keep their own input handling.
pub(crate) fn dimension_key(
    host: &mut WgpuWindowHost,
    view: &Entity<Nova>,
    key: &Key,
    mods: ModifiersState,
    repeat: bool,
) -> bool {
    if !mods.is_empty() {
        return false;
    }
    let key = match key {
        Key::Named(NamedKey::Tab) => "tab",
        Key::Named(NamedKey::ArrowLeft) => "arrowleft",
        Key::Named(NamedKey::ArrowRight) => "arrowright",
        Key::Named(NamedKey::Home) => "home",
        Key::Named(NamedKey::End) => "end",
        _ => return false,
    };
    if !host.read_entity(view, |s| {
        s.mode == 0
            && s.design.editing
            && s.trial.is_none()
            && s.phone.is_none()
            && !s.typing
            && s.session.is_none()
            && s.arena.is_none()
            && s.menu.is_none()
            && !s.panel.open
            && s.busy.is_none()
            && s.composing.is_empty()
    }) {
        return false;
    }
    let focused = host.read_entity(view, |s| host.window().is_focused(&s.dimension_focus));
    if key == "tab" && focused {
        host.window_mut().blur();
        host.update_entity(view, |s, cx| {
            s.typing = true;
            cx.notify()
        });
        return true;
    }
    (key == "tab" || focused) && host.key_down(key, Modifiers::empty(), repeat)
}

pub(crate) fn key(s: &mut Nova, key: &Key, text: Option<&str>, mods: ModifiersState) -> Result<()> {
    if s.phone.is_some() {
        return s.phone_key(key);
    }
    if *key == Key::Named(NamedKey::Escape) && (s.session.is_some() || s.return_mode.is_some()) {
        return s.stop_game();
    }
    if let Some(session) = &mut s.session {
        match key {
            Key::Named(NamedKey::F5) => session.reset(),
            Key::Named(NamedKey::Backspace) => {
                if let Some(b) = &mut session.board {
                    b.undo()
                }
            }
            Key::Named(dir) if session.board.is_some() => {
                if let Some(i) =
                    [NamedKey::ArrowUp, NamedKey::ArrowRight, NamedKey::ArrowDown, NamedKey::ArrowLeft]
                        .iter()
                        .position(|d| d == dir)
                {
                    session.act(i)
                }
            }
            Key::Character(k) => {
                let keys =
                    if session.board.is_some() { ["w", "d", "s", "a"] } else { ["1", "2", "3", "4"] };
                if let Some(i) = keys.iter().position(|a| a.eq_ignore_ascii_case(k)) {
                    session.act(i)
                }
            }
            _ => (),
        }
        return Ok(());
    }
    if s.trial.is_some() && !s.panel.open {
        return s.trial_key(key, text, mods);
    }
    if *key == Key::Named(NamedKey::F5)
        && s.panel.guide.is_none()
        && matches!(s.menu, None | Some(crate::studio::Menu::Tuning))
    {
        return s.start_game();
    }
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
    if s.return_mode.is_none()
        && (mods.super_key() || mods.control_key())
        && matches!(key,Key::Character(c) if c==",")
    {
        s.show_dispatch(0);
        return Ok(());
    }
    if s.menu.is_some() || s.panel.open {
        return Ok(());
    }
    if s.mode == 3 && s.lab.authored && *key == Key::Named(NamedKey::F8) {
        return s.play_solution();
    }
    if *key == Key::Named(NamedKey::Tab) && !s.typing && mods.is_empty() {
        if s.return_mode.is_some() {
            return s.stop_game();
        }
        if s.mode != 0 {
            s.toggle_focus();
        }
        return Ok(());
    }
    if s.mode == 3
        && s.lab.authored
        && !s.typing
        && let Key::Character(n) = key
        && let Ok(i) = n.parse::<usize>()
        && (1..=3).contains(&i)
    {
        s.replay = None;
        return s.lab.strike(i - 1);
    }
    if s.mode == 0
        && s.design.editing
        && (mods.control_key() || mods.super_key())
        && matches!(key,Key::Character(ch) if ch.eq_ignore_ascii_case("v"))
    {
        return s.paste_brief();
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
                "z" => s.history(mods.shift_key())?,
                _ => {}
            }
        } else {
            match key {
                Key::Named(NamedKey::Enter) if s.composing.is_empty() => {
                    if cmd && s.design.text.is_empty() && s.design.refs.is_empty() {
                        s.try_idea()?
                    } else if cmd {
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
                self.studio
                    .as_ref()
                    .unwrap()
                    .session
                    .as_ref()
                    .map(|s| s.title.as_str())
                    .unwrap_or(crate::i18n::tr("星潮突围", "Star Surge"))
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
        // Some hosts post one last redraw after the surface has detached.
        if el.exiting() {
            return;
        }
        let (Some(host), Some(win), Some(view)) = (&mut self.host, &self.window, &self.view) else {
            return;
        };
        let scale = win.scale_factor() as f32;
        let mods = Modifiers::empty();
        if host.read_entity(view, |s| s.session.as_ref().is_some_and(|p| p.machine.is_some())) {
            let (w, h) = host.window().viewport_size();
            let size =
                host.read_entity(view, |s| s.session.as_ref().unwrap().machine.as_ref().unwrap().size);
            let r = crate::ui::program_ui::area(w, h, size);
            match &evt {
                WindowEvent::KeyboardInput { event, .. }
                    if !self.keys.super_key() && !self.keys.control_key() =>
                {
                    let down = event.state == ElementState::Pressed;
                    let key = &event.logical_key;
                    if down
                        && !event.repeat
                        && *key == Key::Named(NamedKey::Escape)
                        && host.read_entity(view, |s| s.player_only)
                    {
                        host.detach_surface();
                        el.exit();
                        return;
                    }
                    host.update_entity(view, |s, cx| {
                        if *key == Key::Named(NamedKey::Escape) {
                            if down && !event.repeat {
                                let result = s.stop_game();
                                s.report(result)
                            }
                        } else if *key == Key::Named(NamedKey::F5) {
                            if down && !event.repeat {
                                let result = s.restart_program();
                                s.report(result)
                            }
                        } else if *key == Key::Named(NamedKey::F3) {
                            if down
                                && !event.repeat
                                && let Some(m) = s.machine_mut()
                            {
                                let mut p = m.profiler.borrow_mut();
                                p.overlay = !p.overlay;
                            }
                        } else if *key == Key::Named(NamedKey::F2) {
                            if down
                                && !event.repeat
                                && let Some(m) = s.machine_mut()
                            {
                                let mut lv = m.level.borrow_mut();
                                lv.edit_mode = !lv.edit_mode;
                            }
                        } else if let Some(m) = s.machine_mut() {
                            let code = match key {
                                Key::Character(ch) => ch.to_ascii_lowercase().to_string(),
                                Key::Named(n) => match n {
                                    NamedKey::Space => "space",
                                    NamedKey::Shift => "shift",
                                    NamedKey::Tab => "tab",
                                    NamedKey::Enter => "enter",
                                    NamedKey::ArrowLeft => "left",
                                    NamedKey::ArrowUp => "up",
                                    NamedKey::ArrowDown => "down",
                                    NamedKey::ArrowRight => "right",
                                    _ => "",
                                }
                                .to_owned(),
                                _ => String::new(),
                            };
                            if code == "p" {
                                if down && !event.repeat {
                                    m.pause(!m.paused)
                                }
                            } else if down && m.level.borrow().edit_mode {
                                let mut lv = m.level.borrow_mut();
                                let sel = lv.selected.clone();
                                match code.as_str() {
                                    "w" if !event.repeat => lv.gizmo_mode = crate::level_edit::GizmoMode::Move,
                                    "e" if !event.repeat => lv.gizmo_mode = crate::level_edit::GizmoMode::Rotate,
                                    "r" if !event.repeat => lv.gizmo_mode = crate::level_edit::GizmoMode::Scale,
                                    "g" if !event.repeat => {
                                        let next = if lv.level.grid_snap > 0. { 0. } else { 16. };
                                        lv.set_snap(next);
                                    }
                                    "z" if !event.repeat => {
                                        lv.undo();
                                    }
                                    "y" if !event.repeat => {
                                        lv.redo();
                                    }
                                    "d" if !event.repeat => {
                                        if let Some(id) = sel.as_deref() {
                                            let _ = lv.duplicate(id, 24., 0., 0.);
                                        }
                                    }
                                    "left" | "right" | "up" | "down" => {
                                        if let Some(id) = sel.as_deref() {
                                            let step = lv.level.grid_snap.max(8.);
                                            let (dx, dy) = match code.as_str() {
                                                "left" => (-step, 0.),
                                                "right" => (step, 0.),
                                                "up" => (0., -step),
                                                _ => (0., step),
                                            };
                                            match lv.gizmo_mode {
                                                crate::level_edit::GizmoMode::Move => {
                                                    lv.update(id, &serde_json::json!({"dx": dx, "dy": dy}));
                                                }
                                                crate::level_edit::GizmoMode::Rotate => {
                                                    let cur = lv.level.entities.iter().find(|e| e.id == id).map(|e| e.rz).unwrap_or(0.);
                                                    let delta = if dx != 0. { dx.signum() * 0.2618 } else { dy.signum() * 0.2618 };
                                                    lv.update(id, &serde_json::json!({"rz": cur + delta}));
                                                }
                                                crate::level_edit::GizmoMode::Scale => {
                                                    if let Some((sx, sy)) = lv.level.entities.iter().find(|e| e.id == id).map(|e| (e.sx, e.sy)) {
                                                        lv.update(id, &serde_json::json!({"sx": (sx + dx).max(1.), "sy": (sy - dy).max(1.)}));
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    _ => {
                                        drop(lv);
                                        if !code.is_empty() && !m.paused {
                                            m.input.key(&code, down);
                                        }
                                    }
                                }
                            } else if !code.is_empty() && !m.paused {
                                m.input.key(&code, down);
                            }
                        }
                        cx.notify()
                    });
                    win.request_redraw();
                    return;
                }
                WindowEvent::Focused(false) => host.update_entity(view, |s, cx| {
                    if let Some(m) = s.machine_mut() {
                        m.pause(true)
                    }
                    cx.notify()
                }),
                WindowEvent::CursorMoved { position, .. } => {
                    let cursor = Point2D::new(position.x as f32, position.y as f32) / scale;
                    let pt = (cursor - r.origin) * (size.0 / r.size.x);
                    host.update_entity(view, |s, _| {
                        if let Some(m) = s.machine_mut() {
                            let x = pt.x.clamp(0., size.0);
                            let y = pt.y.clamp(0., size.1);
                            if r.contains(self.cursor) {
                                m.input.dx += x - m.input.mx;
                                m.input.dy += y - m.input.my;
                            }
                            m.input.mx = x;
                            m.input.my = y;
                        }
                    });
                }
                WindowEvent::MouseInput { state, button: winit::event::MouseButton::Left, .. } => {
                    let down = *state == ElementState::Pressed;
                    let consume = host.update_entity(view, |s, _| {
                        let Some(m) = s.machine_mut() else { return false };
                        let play = r.contains(self.cursor) && !m.paused && m.end.is_none();
                        if !down || play {
                            m.input.fire = down;
                        }
                        m.input.click |= down && play;
                        play
                    });
                    if consume {
                        return;
                    }
                }
                WindowEvent::MouseInput { state, button: winit::event::MouseButton::Right, .. } => {
                    let down = *state == ElementState::Pressed;
                    host.update_entity(view, |s, _| {
                        if let Some(m) = s.machine_mut() {
                            let play = r.contains(self.cursor) && !m.paused && m.end.is_none();
                            if !down || play {
                                m.input.rmb = down;
                            }
                        }
                    });
                    return;
                }
                WindowEvent::MouseWheel { delta, .. } => {
                    let dy = match delta {
                        winit::event::MouseScrollDelta::LineDelta(_, y) => *y,
                        winit::event::MouseScrollDelta::PixelDelta(pos) => (pos.y as f32) / 36.0,
                    };
                    host.update_entity(view, |s, _| {
                        if let Some(m) = s.machine_mut()
                            && r.contains(self.cursor)
                            && !m.paused
                            && m.end.is_none()
                        {
                            m.input.wheel += dy;
                        }
                    });
                }
                _ => (),
            }
        }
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
            WindowEvent::Occluded(false) | WindowEvent::Focused(true) => {
                // Resume as soon as a newly visible surface can be acquired.
                self.retry_frame = None;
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
                if host.read_entity(view, |s| s.phone_player().is_some_and(|p| p.track.is_some())) {
                    host.update_entity(view, |s, cx| {
                        if let Some(p) = s.phone_player_mut() {
                            p.scrub(self.cursor.x);
                        }
                        cx.notify();
                    });
                } else if host.read_entity(view, |s| s.drag.is_some() || s.immersive) {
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
                    if host.read_entity(view, |s| host.window().is_focused(&s.dimension_focus)) {
                        host.window_mut().blur();
                    }
                    host.mouse_down(self.cursor, MouseButton::Left, mods, 1);
                } else {
                    host.update_entity(view, |s, cx| {
                        if let Some(p) = s.phone_player_mut() {
                            p.track = None;
                        }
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
                if s.session.is_some() || s.return_mode.is_some() || s.phone.is_some() {
                    return;
                }
                let r = if s.trial.is_some() {
                    if s.panel.open || !s.trial.as_ref().is_some_and(|p| p.section == 1 && !p.original) {
                        return;
                    }
                    s.trial_import(&path)
                } else if s.mode == 0 && s.design.editing && crate::references::accepted(&path) {
                    s.add_refs(vec![crate::references::Source::File(path)])
                } else {
                    s.import(&path)
                };
                s.report(r);
                cx.notify()
            }),
            WindowEvent::Focused(false) => {
                self.keys = ModifiersState::empty();
                host.update_entity(view, |s, _| {
                    s.drag = None;
                    if let Some(p) = s.phone_player_mut() {
                        p.track = None;
                    }
                })
            }
            WindowEvent::ModifiersChanged(m) => self.keys = m.state(),
            WindowEvent::Ime(Ime::Commit(t)) => host.update_entity(view, |s, cx| {
                if s.phone.is_some() {
                    return;
                }
                s.composing.clear();
                s.type_str(&t);
                cx.notify()
            }),
            WindowEvent::Ime(Ime::Preedit(t, _)) => host.update_entity(view, |s, cx| {
                if s.phone.is_some() {
                    return;
                }
                s.composing = t;
                cx.notify()
            }),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if event.repeat
                    && matches!(
                        event.logical_key,
                        Key::Named(NamedKey::Tab | NamedKey::Escape | NamedKey::F5)
                    )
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
                if dimension_key(host, view, &event.logical_key, self.keys, event.repeat) {
                    win.request_redraw();
                    return;
                }
                if event.logical_key == Key::Named(NamedKey::Escape) {
                    host.window_mut().blur();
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
        if let (Some(h), Some(v)) = (&self.host, &self.view)
            && h.read_entity(v, |s| s.updater.restart && s.busy.is_none())
        {
            el.exit();
            return;
        }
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
        if let (Some(h), Some(v)) = (&self.host, &self.view)
            && h.read_entity(v, |s| s.player_only && s.session.is_none() && s.arena.is_none())
        {
            el.exit();
            return;
        }
        let tick_ms = if let (Some(h), Some(v)) = (&self.host, &self.view)
            && h.read_entity(v, |s| {
                s.session
                    .as_ref()
                    .is_some_and(|p| p.machine.as_ref().is_some_and(|m| !m.paused && m.end.is_none()))
                    || s.arena.is_some()
                    || s.phone_player().is_some_and(|p| p.playing())
                    || s.mode == 3 && (s.lab.attack.is_some() || s.replay.is_some())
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

pub fn capture(lib: Library, out: &str, small: bool, mode: Option<usize>, draft: bool) -> Result<()> {
    let (w, h) = if mode == Some(8) {
        if small { (1152, 648) } else { (1440, 810) }
    } else if small {
        (1100, 704)
    } else {
        (1440, 900)
    };
    let mut host = WgpuWindowHost::new_offscreen(w, h, 1.)?;
    let mut studio = Nova::new(lib)?;
    if draft {
        match mode {
            None => studio.show_saved_trial()?,
            Some(8) => studio.preview_saved_draft()?,
            _ => anyhow::bail!(tr("无效工作区", "Invalid workspace")),
        }
    } else if let Some(k) = mode {
        anyhow::ensure!(k <= 10, crate::i18n::tr("无效工作区", "Invalid workspace"));
        if matches!(k, 9 | 10) {
            // Capture both onboarding steps without submitting a task or
            // acknowledging the wizard. Let normal sign-in probes settle.
            studio.setup_home();
            let started = Instant::now();
            while studio.discovery.scanning() && started.elapsed() < Duration::from_secs(31) {
                studio.tick()?;
                std::thread::sleep(Duration::from_millis(25));
            }
            if k == 10 {
                studio.setup_review(true)?;
            }
        } else if k == 8 {
            studio.start_game()?;
        } else if k >= 4 {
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
