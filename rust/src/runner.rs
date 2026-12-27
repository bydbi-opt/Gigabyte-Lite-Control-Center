//! Low-memory window host for Gigabyte Lite V1.0.1.
//!
//! Instead of `eframe` with an OpenGL (glow) or DX12 (wgpu) renderer, the UI
//! is rasterized on the CPU by `egui_software_backend` and presented through
//! `softbuffer` (GDI BitBlt on Windows). No GPU driver DLLs are loaded, which
//! removes the ~60 MB driver baseline measured with glow and the even larger
//! baseline measured with wgpu on the reference NVIDIA laptop.
//!
//! The renderer runs with its tile/primitive cache disabled and the
//! application only requests a frame when live data or an animation needs
//! one. The cache (`canvas` + per-primitive RGBA buffers) is roughly as large
//! as a full framebuffer for this UI, so skipping it cuts private memory by
//! ~15 MB; painting a full frame on demand keeps idle CPU near zero and
//! short animations fluid.
//!
//! This runner owns the winit event loop directly so that close-to-tray,
//! hardware restore on exit and hidden-window throttling behave exactly like
//! the V0.3 application:
//! * `WindowEvent::CloseRequested` is delivered to egui as
//!   `ViewportEvent::Close`; the app may answer with `ViewportCommand::CancelClose`
//!   (minimize to tray) or let the runner call `App::on_exit` and quit.
//! * `ViewportCommand::Close` calls `App::on_exit` exactly once before exiting.
//! * While the window is hidden or minimized frames are still executed (so
//!   tray polling, hotkeys and background tasks keep working) but the
//!   software rasterizer and presentation are skipped. Tray, hotkey and
//!   second-instance events wake the loop immediately.
//! * Pointer-driven repaints are throttled to ~30 fps so moving the mouse
//!   over the window cannot trigger a full-window rasterization per event.

use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{Context, ViewportCommand, ViewportEvent, ViewportId};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy, OwnedDisplayHandle};
use winit::window::{Icon, Window, WindowId};

const ONE_PIXEL: NonZeroU32 = NonZeroU32::new(1).unwrap();

/// Minimum spacing between frames triggered by pointer/keyboard input.
/// Animations (page transition, toast, hover fades) schedule their own
/// repaints through egui and are not limited by this.
const INPUT_FRAME_INTERVAL: Duration = Duration::from_millis(33);

/// Application callbacks driven by the runner.
pub trait App {
    /// Build the UI and run application logic for one frame. `root` is the
    /// top-level `Ui` of the egui pass; panels are added with `show_inside`.
    fn update(&mut self, ctx: &Context, root: &mut egui::Ui);
    /// Called exactly once before the process exits: restore hardware and save.
    fn on_exit(&mut self, ctx: &Context);
}

/// Static window configuration (all sizes are logical points).
pub struct RunnerConfig {
    pub title: String,
    pub inner_size: (f32, f32),
    pub min_inner_size: (f32, f32),
    pub visible: bool,
    pub centered: bool,
    pub icon: Option<Arc<egui::IconData>>,
}

struct RepaintRequest {
    viewport_id: ViewportId,
    when: Instant,
    cumulative_pass_nr: u64,
}

enum UserEvent {
    /// egui asked for a repaint (`Context::request_repaint*`).
    Repaint(RepaintRequest),
    /// Something outside the window needs attention: tray click or menu,
    /// global hotkey, second-instance wake-up or power notification.
    Wake,
}

type AppFactory = Box<dyn FnOnce(&Context) -> Box<dyn App>>;

struct Runner {
    ctx: Context,
    app: Option<Box<dyn App>>,
    app_factory: Option<AppFactory>,
    config: RunnerConfig,
    sb_context: softbuffer::Context<OwnedDisplayHandle>,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<OwnedDisplayHandle, Rc<Window>>>,
    egui_winit: Option<egui_winit::State>,
    renderer: EguiSoftwareRender,
    window_visible: bool,
    pending_textures: egui::TexturesDelta,
    close_pending: bool,
    repaint_at: Option<Instant>,
    /// When the last frame ran (used to throttle input-driven repaints).
    last_frame: Option<Instant>,
    exited: bool,
    fatal_error: Option<String>,
}

/// Run the application until the window closes. `app_factory` is called after
/// the native window exists, mirroring eframe's `CreationContext` timing.
pub fn run<F>(config: RunnerConfig, app_factory: F) -> Result<(), String>
where
    F: FnOnce(&Context) -> Box<dyn App> + 'static,
{
    let event_loop: EventLoop<UserEvent> = EventLoop::with_user_event()
        .build()
        .map_err(|e| format!("Failed to create the event loop: {e}"))?;
    let proxy: EventLoopProxy<UserEvent> = event_loop.create_proxy();
    let ctx = Context::default();
    let repaint_proxy = proxy.clone();
    ctx.set_request_repaint_callback(move |info| {
        let _ = repaint_proxy.send_event(UserEvent::Repaint(RepaintRequest {
            viewport_id: info.viewport_id,
            when: Instant::now() + info.delay,
            cumulative_pass_nr: info.current_cumulative_pass_nr,
        }));
    });
    // Tray listeners and the hidden message window call `winmsg::wake()` from
    // their own threads; forward that to the event loop.
    let wake_proxy = Mutex::new(proxy);
    crate::winmsg::set_wake_hook(move || {
        if let Ok(proxy) = wake_proxy.lock() {
            let _ = proxy.send_event(UserEvent::Wake);
        }
    });
    let sb_context = softbuffer::Context::new(event_loop.owned_display_handle())
        .map_err(|e| format!("Failed to create the presentation context: {e}"))?;
    let initially_visible = config.visible;
    let mut runner = Runner {
        ctx,
        app: None,
        app_factory: Some(Box::new(app_factory)),
        config,
        sb_context,
        window: None,
        surface: None,
        egui_winit: None,
        // Direct rasterization: no tile canvas and no per-primitive bitmap
        // cache, which keeps private memory close to the blank-window
        // baseline (see the module documentation).
        renderer: EguiSoftwareRender::new(ColorFieldOrder::Bgra).with_caching(false),
        window_visible: initially_visible,
        pending_textures: egui::TexturesDelta::default(),
        close_pending: false,
        repaint_at: None,
        last_frame: None,
        exited: false,
        fatal_error: None,
    };
    let loop_result = event_loop.run_app(&mut runner);
    // Safety net: if the loop ended without going through `finish`, restore
    // hardware and save settings now so an exit is never left half-done.
    runner.run_on_exit();
    if let Some(err) = runner.fatal_error.take() {
        return Err(err);
    }
    loop_result.map_err(|e| format!("Event loop error: {e}"))
}

impl Runner {
    fn fail(&mut self, elwt: &ActiveEventLoop, message: String) {
        crate::log::error("UI host", &message);
        self.fatal_error = Some(message);
        self.run_on_exit();
        elwt.exit();
    }

    fn run_on_exit(&mut self) {
        if let Some(mut app) = self.app.take() {
            app.on_exit(&self.ctx);
        }
    }

    fn finish(&mut self, elwt: &ActiveEventLoop) {
        if self.exited {
            return;
        }
        self.exited = true;
        self.run_on_exit();
        self.surface = None;
        self.egui_winit = None;
        self.window = None;
        elwt.exit();
    }

    fn request_redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// True when the native window can actually be painted. Hidden and
    /// minimized windows do not receive `RedrawRequested` on Windows, so the
    /// runner drives those frames directly from the repaint timer instead
    /// (tray polling, hotkeys, tray menu events and single-instance wake-ups
    /// must keep working while the window lives only in the notification area).
    fn surface_active(&self) -> bool {
        if self.exited || !self.window_visible {
            return false;
        }
        let Some(window) = &self.window else { return false };
        window.is_visible().unwrap_or(true) && !window.is_minimized().unwrap_or(false)
    }

    fn run_frame(&mut self, elwt: &ActiveEventLoop) {
        if self.exited {
            return;
        }
        self.last_frame = Some(Instant::now());
        let Some(window) = self.window.clone() else { return };
        let Some(egui_winit) = self.egui_winit.as_mut() else { return };

        let had_close = self.close_pending;
        let mut raw_input = egui_winit.take_egui_input(&window);
        if had_close {
            raw_input
                .viewports
                .entry(ViewportId::ROOT)
                .or_default()
                .events
                .push(ViewportEvent::Close);
        }

        // Temporarily take the app out of `self` so the closure can hold a
        // mutable borrow while `&self.ctx` is borrowed separately.
        let mut app = self.app.take();
        let full_output = self.ctx.run_ui(raw_input, |root| {
            if let Some(app) = app.as_deref_mut() {
                let ctx = root.ctx().clone();
                app.update(&ctx, root);
            }
        });
        self.app = app;
        egui_winit.handle_platform_output(&window, full_output.platform_output);

        let mut should_exit = false;
        let mut canceled_close = false;
        if let Some(viewport) = full_output.viewport_output.get(&ViewportId::ROOT) {
            for command in &viewport.commands {
                match command {
                    ViewportCommand::Close => should_exit = true,
                    ViewportCommand::CancelClose => canceled_close = true,
                    ViewportCommand::Visible(visible) => {
                        self.window_visible = *visible;
                        window.set_visible(*visible);
                        if *visible {
                            window.set_minimized(false);
                            window.focus_window();
                        }
                    }
                    ViewportCommand::Minimized(minimized) => {
                        window.set_minimized(*minimized);
                    }
                    ViewportCommand::Maximized(maximized) => {
                        window.set_maximized(*maximized);
                    }
                    ViewportCommand::Focus => {
                        window.focus_window();
                    }
                    ViewportCommand::Title(title) => window.set_title(title),
                    ViewportCommand::Icon(icon) => {
                        let win_icon = icon
                            .as_ref()
                            .and_then(|i| Icon::from_rgba(i.rgba.clone(), i.width, i.height).ok());
                        window.set_window_icon(win_icon);
                    }
                    ViewportCommand::InnerSize(size) => {
                        let _ = window.request_inner_size(winit::dpi::LogicalSize::new(size.x, size.y));
                    }
                    _ => {}
                }
            }
        }
        if had_close {
            if canceled_close {
                self.close_pending = false;
            } else {
                should_exit = true;
            }
        }
        if should_exit {
            self.finish(elwt);
            return;
        }

        let visible = self.window_visible
            && window.is_visible().unwrap_or(true)
            && !window.is_minimized().unwrap_or(false);
        let size = window.inner_size();
        if visible && size.width > 0 && size.height > 0 {
            let width = NonZeroU32::new(size.width).unwrap_or(ONE_PIXEL);
            let height = NonZeroU32::new(size.height).unwrap_or(ONE_PIXEL);
            let Some(surface) = self.surface.as_mut() else { return };
            if let Err(e) = surface.resize(width, height) {
                crate::log::error("Software renderer resize", &e.to_string());
                return;
            }
            let clipped_primitives = self.ctx.tessellate(full_output.shapes, full_output.pixels_per_point);
            let mut deltas = std::mem::take(&mut self.pending_textures);
            deltas.append(full_output.textures_delta);
            match surface.buffer_mut() {
                Ok(mut buffer) => {
                    buffer.fill(0);
                    let buffer_ref = &mut BufferMutRef::new(
                        bytemuck::cast_slice_mut(&mut buffer),
                        width.get() as usize,
                        height.get() as usize,
                    );
                    self.renderer.render(
                        buffer_ref,
                        &clipped_primitives,
                        &deltas,
                        full_output.pixels_per_point,
                    );
                    if let Err(e) = buffer.present() {
                        crate::log::error("Software renderer present", &e.to_string());
                    }
                }
                Err(e) => crate::log::error("Software renderer buffer", &e.to_string()),
            }
        } else {
            // Hidden or minimized: keep the texture deltas so the renderer
            // receives them (e.g. a language/font change) on the next paint.
            self.pending_textures.append(full_output.textures_delta);
        }
    }
}

impl ApplicationHandler<UserEvent> for Runner {
    fn resumed(&mut self, elwt: &ActiveEventLoop) {
        if elwt.exiting() || self.window.is_some() {
            return;
        }
        let mut attributes = Window::default_attributes()
            .with_title(self.config.title.clone())
            .with_inner_size(LogicalSize::new(self.config.inner_size.0, self.config.inner_size.1))
            .with_min_inner_size(LogicalSize::new(self.config.min_inner_size.0, self.config.min_inner_size.1))
            .with_visible(self.config.visible);
        if let Some(icon) = &self.config.icon {
            if let Ok(window_icon) = Icon::from_rgba(icon.rgba.clone(), icon.width, icon.height) {
                attributes = attributes.with_window_icon(Some(window_icon));
            }
        }
        let window = match elwt.create_window(attributes) {
            Ok(window) => Rc::new(window),
            Err(e) => {
                self.fail(elwt, format!("Failed to create the main window: {e}"));
                return;
            }
        };
        if self.config.centered && self.config.visible {
            if let Some(monitor) = window.current_monitor().or_else(|| elwt.primary_monitor()) {
                let outer = window.outer_size();
                let monitor_size = monitor.size();
                let monitor_pos = monitor.position();
                let x = monitor_pos.x + (monitor_size.width.saturating_sub(outer.width) / 2) as i32;
                let y = monitor_pos.y + (monitor_size.height.saturating_sub(outer.height) / 2) as i32;
                window.set_outer_position(PhysicalPosition::new(x, y));
            }
        }
        let surface = match softbuffer::Surface::new(&self.sb_context, window.clone()) {
            Ok(surface) => surface,
            Err(e) => {
                self.fail(elwt, format!("Failed to create the window surface: {e}"));
                return;
            }
        };
        let egui_winit = egui_winit::State::new(
            self.ctx.clone(),
            ViewportId::ROOT,
            window.as_ref(),
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        self.window = Some(window.clone());
        self.surface = Some(surface);
        self.egui_winit = Some(egui_winit);
        if let Some(factory) = self.app_factory.take() {
            self.app = Some(factory(&self.ctx));
        }
        if self.surface_active() {
            window.request_redraw();
        } else {
            // `--tray` starts with a hidden window. Native redraw requests are
            // not delivered for hidden windows, so run the first frame (which
            // creates the tray icon and starts background polling) directly.
            self.run_frame(elwt);
        }
    }

    fn user_event(&mut self, elwt: &ActiveEventLoop, event: UserEvent) {
        if elwt.exiting() {
            return;
        }
        let event = match event {
            UserEvent::Wake => {
                // Run a frame as soon as the loop is idle: `about_to_wait`
                // either requests a native redraw or (when hidden/minimized)
                // executes the frame itself.
                let now = Instant::now();
                self.repaint_at = Some(self.repaint_at.map_or(now, |t| t.min(now)));
                elwt.set_control_flow(ControlFlow::WaitUntil(now));
                return;
            }
            UserEvent::Repaint(event) => event,
        };
        if event.viewport_id != ViewportId::ROOT {
            return;
        }
        let now = Instant::now();
        let due = if event.when < now { now } else { event.when };
        self.repaint_at = Some(self.repaint_at.map_or(due, |t| t.min(due)));
        let current_pass = self.ctx.cumulative_pass_nr_for(ViewportId::ROOT);
        if due <= now && (current_pass == event.cumulative_pass_nr || current_pass == event.cumulative_pass_nr + 1) {
            if self.surface_active() {
                self.request_redraw();
            } else {
                // Hidden/minimized: no native redraw will arrive; let
                // `about_to_wait` run the frame directly right away.
                self.repaint_at = Some(now);
            }
        }
        if let Some(at) = self.repaint_at {
            elwt.set_control_flow(ControlFlow::WaitUntil(at));
        }
    }

    fn about_to_wait(&mut self, elwt: &ActiveEventLoop) {
        if self.exited || elwt.exiting() {
            return;
        }
        if let Some(due) = self.repaint_at {
            let now = Instant::now();
            if now >= due {
                self.repaint_at = None;
                if self.surface_active() {
                    self.request_redraw();
                    elwt.set_control_flow(ControlFlow::Wait);
                } else {
                    // Drive hidden/minimized frames from here; egui calls the
                    // request-repaint callback during this frame, which wakes
                    // the loop for the next tick.
                    self.run_frame(elwt);
                    if self.exited || elwt.exiting() {
                        return;
                    }
                    match self.repaint_at {
                        Some(next) => elwt.set_control_flow(ControlFlow::WaitUntil(next)),
                        None => elwt.set_control_flow(ControlFlow::Wait),
                    }
                }
            } else {
                elwt.set_control_flow(ControlFlow::WaitUntil(due));
            }
        } else {
            elwt.set_control_flow(ControlFlow::Wait);
        }
    }

    fn window_event(&mut self, elwt: &ActiveEventLoop, window_id: WindowId, event: WindowEvent) {
        let Some(window) = self.window.clone() else { return };
        if window.id() != window_id {
            return;
        }
        match event {
            WindowEvent::RedrawRequested => {
                self.run_frame(elwt);
            }
            WindowEvent::CloseRequested => {
                // Let the application decide: it may send `CancelClose` and hide
                // to the tray, otherwise the frame ends with `App::on_exit`.
                self.close_pending = true;
                window.request_redraw();
            }
            WindowEvent::Destroyed => {
                if !self.exited {
                    self.exited = true;
                    self.run_on_exit();
                }
                elwt.exit();
            }
            other => {
                let resized_with_content = matches!(
                    &other,
                    WindowEvent::Resized(size) if size.width > 0 && size.height > 0
                );
                let repaint = if let Some(egui_winit) = self.egui_winit.as_mut() {
                    egui_winit.on_window_event(&window, &other).repaint
                } else {
                    false
                };
                if repaint || resized_with_content {
                    // Throttle input-driven frames (~30 fps): a moving mouse
                    // can deliver a pointer event every few milliseconds and
                    // each frame repaints the whole window on the CPU.
                    let now = Instant::now();
                    let earliest = self.last_frame.map_or(now, |t| t + INPUT_FRAME_INTERVAL);
                    if now >= earliest {
                        window.request_redraw();
                    } else {
                        self.repaint_at = Some(self.repaint_at.map_or(earliest, |t| t.min(earliest)));
                        elwt.set_control_flow(ControlFlow::WaitUntil(earliest));
                    }
                }
            }
        }
    }

    fn exiting(&mut self, _elwt: &ActiveEventLoop) {
        self.run_on_exit();
    }
}
