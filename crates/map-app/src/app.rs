//! The window. It does what the pure parts decide: it hands them what the
//! pointer and keys did, and draws and schedules what they answer.

use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState};
use winit::window::{Window, WindowId};

use crate::command_line::MapSource;
use crate::gpu::Gpu;
use crate::map_file;
use crate::palette::{self, Choice};
use crate::pipeline::{DrawTimes, LayoutTimes};
use crate::renderer::Renderer;
use crate::scene::Slot;
use crate::screen::{Region, Screen};
use crate::session::Session;
use crate::sharpen::Next;
use crate::shortcut::{shortcut, Shortcut};
use crate::workers::{BlueprintWorker, Event, PaletteWorker};

const WINDOW_SIZE: LogicalSize<f64> = LogicalSize::new(1280.0, 860.0);

pub fn run(source: MapSource, timings: bool, threads: usize) -> Result<(), String> {
    let map = map_file::load(&source)?;
    let event_loop = EventLoop::<Event>::with_user_event()
        .build()
        .map_err(|why| format!("no event loop: {why}"))?;
    let proxy = event_loop.create_proxy();
    let forward = |proxy: &EventLoopProxy<Event>| {
        let proxy = proxy.clone();
        move |event| {
            let _ = proxy.send_event(event);
        }
    };
    let session = Session::new(
        source.start,
        source.seed,
        map,
        Choice::Kind(atrium_tiles::TileKind::Pasture),
    );
    let mut app = App {
        timings,
        started: Instant::now(),
        blueprint_worker: BlueprintWorker::spawn(source.seed, threads, forward(&proxy)),
        palette_worker: PaletteWorker::spawn(forward(&proxy)),
        session,
        screen: Screen::new(WINDOW_SIZE.width, WINDOW_SIZE.height, 1.0),
        window: None,
        pointer: (0.0, 0.0),
        left_gesture: false,
        right_drag: false,
        modifiers: ModifiersState::empty(),
        palette_requested: None,
        shown_title: String::new(),
        needs_redraw: false,
        failure: None,
        seen_revision: 0,
        edit_times: Vec::new(),
        refresh_layout: None,
        upload: Duration::ZERO,
        source,
    };
    event_loop
        .run_app(&mut app)
        .map_err(|why| format!("the window stopped: {why}"))?;
    app.failure.map_or(Ok(()), Err)
}

/// What exists once the window does.
struct Window3d {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
}

struct App {
    source: MapSource,
    timings: bool,
    started: Instant,
    blueprint_worker: BlueprintWorker,
    palette_worker: PaletteWorker,
    session: Session,
    screen: Screen,
    window: Option<Window3d>,
    pointer: (f64, f64),
    /// A left-button gesture on the map is going on.
    left_gesture: bool,
    right_drag: bool,
    modifiers: ModifiersState,
    /// The choice and scale the palette was last asked to be drawn for.
    palette_requested: Option<(Choice, f64)>,
    shown_title: String,
    needs_redraw: bool,
    failure: Option<String>,
    seen_revision: u64,
    /// When each edit not yet on screen was made, for `--timings`.
    edit_times: Vec<(u64, Instant)>,
    /// What the layout of the refresh now drawing took, for `--timings`.
    refresh_layout: Option<LayoutTimes>,
    /// How long the chunks of the refresh now drawing took to give to the GPU, for `--timings`.
    upload: Duration,
}

fn milliseconds(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

impl ApplicationHandler<Event> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        match open_window(event_loop) {
            Ok(window) => {
                let size = window.window.inner_size();
                self.screen.resized(
                    f64::from(size.width),
                    f64::from(size.height),
                    window.window.scale_factor(),
                );
                self.window = Some(window);
                self.after_change();
            }
            Err(why) => {
                self.failure = Some(why);
                event_loop.exit();
            }
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, event: Event) {
        match event {
            Event::Page { revision, laid } => {
                if let Some(change) =
                    self.screen
                        .page_arrived(revision, laid.extent, laid.on_page, &laid.draw)
                {
                    if let Some(window) = &mut self.window {
                        for piece in change.dropped {
                            window.renderer.remove_chunk(piece);
                        }
                        if change.sharp_dropped {
                            window.renderer.clear_image(Slot::Sharp);
                        }
                    }
                    self.refresh_layout = Some(laid.times);
                    self.upload = Duration::ZERO;
                }
            }
            Event::Chunk { piece, levels } => {
                if self.screen.chunk_arrived(piece) {
                    if let Some(window) = &mut self.window {
                        let started = Instant::now();
                        window.renderer.set_chunk(piece, &levels);
                        self.upload += started.elapsed();
                    }
                }
            }
            Event::Drawn { revision, times } => self.drawn(revision, times),
            Event::Sharpened {
                revision,
                view,
                image,
                times,
            } => {
                if self.timings {
                    eprintln!(
                        "sharpen: {} pieces drawn, {} kept, {:.0} ms",
                        times.drawn,
                        times.reused,
                        milliseconds(times.wall)
                    );
                }
                if self.screen.revision() == Some(revision) {
                    if let Some(window) = &mut self.window {
                        window.renderer.set_image(Slot::Sharp, &[image]);
                    }
                    self.screen.sharpened(revision, &view);
                }
            }
            Event::FontsRead(took) => {
                if self.timings {
                    eprintln!("fonts read in {:.0} ms", milliseconds(took));
                }
            }
            Event::Palette { image } => {
                if let Some(window) = &mut self.window {
                    self.screen.palette_drawn(image.width, image.height);
                    window.renderer.set_image(Slot::Palette, &[image]);
                }
            }
            Event::BlueprintFailed(why) => self.session.blueprint_failed(why),
            Event::Failed(why) => self.session.say(why),
        }
        self.after_change();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => self.resized(size.width, size.height),
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(window) = &self.window {
                    let size = window.window.inner_size();
                    self.resized(size.width, size.height);
                }
            }
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::CursorMoved { position, .. } => self.pointer_moved(position),
            WindowEvent::MouseInput { state, button, .. } => self.button(state, button),
            WindowEvent::MouseWheel { delta, .. } => match delta {
                MouseScrollDelta::LineDelta(_, lines) => {
                    self.screen
                        .wheeled(self.pointer.0, self.pointer.1, f64::from(lines));
                    self.after_change();
                }
                MouseScrollDelta::PixelDelta(PhysicalPosition { x, y }) => {
                    self.screen.panned_by_pixels(x, y);
                    self.after_change();
                }
            },
            WindowEvent::PinchGesture { delta, phase, .. } => {
                if phase != TouchPhase::Cancelled {
                    self.screen.pinched(self.pointer.0, self.pointer.1, delta);
                    self.after_change();
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if let Key::Character(character) = &event.logical_key {
                    let command = self.modifiers.super_key();
                    match shortcut(character, command, self.modifiers.shift_key()) {
                        Some(Shortcut::Undo) => self.session.undo(),
                        Some(Shortcut::Redo) => self.session.redo(),
                        Some(Shortcut::Save) => self.save(),
                        None => {}
                    }
                    self.after_change();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = self.started.elapsed();
        let mut wake: Option<Duration> = None;
        let mut wake_at = |at: Duration| wake = Some(wake.map_or(at, |earlier| earlier.min(at)));
        match self.screen.poll_sharpening(now) {
            Next::Ask(view) => self.blueprint_worker.sharpen(view),
            Next::WakeAt(at) => wake_at(at),
            Next::Nothing => {}
        }
        event_loop.set_control_flow(match wake {
            Some(at) => ControlFlow::WaitUntil(self.started + at),
            None => ControlFlow::Wait,
        });
        if self.needs_redraw {
            self.needs_redraw = false;
            if let Some(window) = &self.window {
                window.window.request_redraw();
            }
        }
    }
}

impl App {
    /// Every chunk the edit of `revision` changed is on screen.
    fn drawn(&mut self, revision: u64, times: DrawTimes) {
        self.session.blueprint_arrived(revision);
        if self.timings {
            let edit_at = self
                .edit_times
                .iter()
                .find(|(edited, _)| *edited <= revision)
                .map(|(_, at)| *at);
            let since_edit = edit_at.map_or(String::new(), |at| {
                format!(", {:.0} ms since the edit", milliseconds(at.elapsed()))
            });
            let layout = self
                .refresh_layout
                .take()
                .map_or(String::new(), |layout| format!(": {layout},"));
            eprintln!(
                "revision {revision}{since_edit}{layout} {times}, upload {:.0} ms",
                milliseconds(self.upload)
            );
        }
        self.edit_times.retain(|(edited, _)| *edited > revision);
    }

    fn resized(&mut self, width: u32, height: u32) {
        let scale_factor = self
            .window
            .as_ref()
            .map_or(1.0, |window| window.window.scale_factor());
        self.screen
            .resized(f64::from(width), f64::from(height), scale_factor);
        if let Some(window) = &mut self.window {
            if width > 0 && height > 0 {
                window.config.width = width;
                window.config.height = height;
                window
                    .surface
                    .configure(window.renderer.device(), &window.config);
            }
        }
        self.after_change();
    }

    fn pointer_moved(&mut self, position: PhysicalPosition<f64>) {
        let previous = std::mem::replace(&mut self.pointer, (position.x, position.y));
        if self.right_drag {
            self.screen
                .panned_by_pixels(position.x - previous.0, position.y - previous.1);
            self.after_change();
        } else if self.left_gesture {
            if let Some(point) = self.screen.metres_at(position.x, position.y) {
                self.session.drag_to(point);
                self.after_change();
            }
        }
    }

    fn button(&mut self, state: ElementState, button: MouseButton) {
        match (button, state) {
            (MouseButton::Left, ElementState::Pressed) => {
                match self.screen.region_at(self.pointer.0, self.pointer.1) {
                    Region::Palette { logical_y } => {
                        if let Some(choice) = palette::choice_at(logical_y) {
                            self.session.choose(choice);
                        }
                    }
                    Region::Map => {
                        if let Some(point) = self.screen.metres_at(self.pointer.0, self.pointer.1) {
                            let take = self.modifiers.alt_key();
                            self.session.press(point, take);
                            self.left_gesture = !take;
                        }
                    }
                }
                self.after_change();
            }
            (MouseButton::Left, ElementState::Released) => {
                self.left_gesture = false;
                self.session.release();
            }
            (MouseButton::Right, state) => self.right_drag = state == ElementState::Pressed,
            _ => {}
        }
    }

    fn save(&mut self) {
        let note = match &self.source.file {
            Some(path) => match map_file::save(path, &self.session.map_text()) {
                Ok(()) => format!("saved to {}", path.display()),
                Err(why) => why,
            },
            None => "to save, start with --file <path>".to_string(),
        };
        self.session.say(note);
    }

    /// Whatever has changed: ask for what is now missing, show what is new.
    fn after_change(&mut self) {
        if self.session.revision() != self.seen_revision {
            self.seen_revision = self.session.revision();
            self.edit_times.push((self.seen_revision, Instant::now()));
        }
        if let Some(refresh) = self.session.next_refresh() {
            self.blueprint_worker
                .rebuild(refresh.revision, refresh.map, self.screen.visible());
        }
        let wanted = (self.session.choice(), self.screen.palette_scale());
        if self.window.is_some()
            && (self.screen.needs_palette() || self.palette_requested != Some(wanted))
        {
            self.palette_requested = Some(wanted);
            self.palette_worker.draw(wanted.0, wanted.1);
        }
        let title = self.session.title();
        if title != self.shown_title {
            if let Some(window) = &self.window {
                window.window.set_title(&title);
            }
            self.shown_title = title;
        }
        self.needs_redraw = true;
    }

    fn redraw(&mut self) {
        let draws = self.screen.draws(&self.session.flat_hexes(), None);
        let Some(window) = &mut self.window else {
            return;
        };
        let (width, height) = (window.config.width, window.config.height);
        match window.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                let view = frame
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default());
                window.renderer.draw(&view, width, height, &draws);
                window.renderer.queue().present(frame);
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                window
                    .surface
                    .configure(window.renderer.device(), &window.config);
                self.needs_redraw = true;
            }
            _ => {}
        }
    }
}

fn open_window(event_loop: &ActiveEventLoop) -> Result<Window3d, String> {
    let window = Arc::new(
        event_loop
            .create_window(
                Window::default_attributes()
                    .with_title("Atrium map")
                    .with_inner_size(WINDOW_SIZE),
            )
            .map_err(|why| format!("no window: {why}"))?,
    );
    let instance = wgpu::Instance::default();
    let surface = instance
        .create_surface(window.clone())
        .map_err(|why| format!("no surface: {why}"))?;
    let gpu = Gpu::new(&instance, Some(&surface))?;
    let size = window.inner_size();
    let mut config = surface
        .get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1))
        .ok_or("the surface cannot be drawn to by this adapter")?;
    // the pictures' colours are the screen's colours, not to be converted (renderer.rs)
    if let Some(format) = surface
        .get_capabilities(&gpu.adapter)
        .formats
        .into_iter()
        .find(|format| !format.has_srgb_suffix())
    {
        config.format = format;
    }
    surface.configure(&gpu.device, &config);
    let renderer = Renderer::new(gpu, config.format);
    Ok(Window3d {
        window,
        surface,
        config,
        renderer,
    })
}
