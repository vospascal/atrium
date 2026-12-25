//! The window. It does what the pure parts decide: it hands them what the
//! pointer and keys did, and draws and schedules what they answer.

use std::sync::Arc;
use std::time::{Duration, Instant};

use atrium_tiles::{Piece, Pieces, Stretch};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState};
use winit::window::{Window, WindowId};

use crate::camera_input;
use crate::clock::Clock;
use crate::command_line::ControlOptions;
use crate::control::channel::{port_file, ControlServer, Failure, Limits};
use crate::control::commands::{self, Tool};
use crate::control::keys;
use crate::control::roots::Roots;
use crate::control::snapshot;
use crate::debug_view::DebugView;
use crate::derived::Worker;
use crate::detail::Next;
use crate::frame_rate::FrameCounter;
use crate::gesture::{self, Gesture};
use crate::gpu::Gpu;
use crate::grounds_gpu;
use crate::map_file;
use crate::palette::{self, Choice};
use crate::passes::DepthOfField;
use crate::path_snap;
use crate::pipeline::{DrawTimes, LayoutTimes};
use crate::renderer::Renderer;
use crate::requests::MapSource;
use crate::scene::Slot;
use crate::screen::{Opening, Region, Screen};
use crate::session::Session;
use crate::shortcut::{shortcut, wind_key, Shortcut};
use crate::sound::{Output, Sound, Surroundings};
use crate::weather::{Moment, Pins, Running};
use crate::workers::{BlueprintWorker, ControlRequest, DetailWorker, Event, PaletteWorker};

mod control;
mod world;

const WINDOW_SIZE: LogicalSize<f64> = LogicalSize::new(1280.0, 860.0);

// the arguments are what the command line says of a window, each once
#[allow(clippy::too_many_arguments)]
pub fn run(
    source: MapSource,
    timings: bool,
    threads: usize,
    living_water: bool,
    weather_at: Option<Moment>,
    pins: Pins,
    control: ControlOptions,
    sound: bool,
    sound_on: Output,
) -> Result<(), String> {
    let map = map_file::load(&source)?;
    let roots = Roots::new(control.read_root.as_deref(), control.write_root.as_deref())?;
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
    // what a worker says when it has made something: the window draws again and takes it
    let woken = |proxy: &EventLoopProxy<Event>| {
        let deliver = std::sync::Mutex::new(forward(proxy));
        move || {
            if let Ok(deliver) = deliver.lock() {
                deliver(Event::Derived);
            }
        }
    };
    let session = Session::new(
        (source.blank.is_none()).then_some(source.start),
        source.seed,
        map,
        Choice::Kind(atrium_tiles::TileKind::Pasture),
    );
    // the control channel is off unless it was asked for; the port goes to the terminal and to a file under
    // the write root, so that a client finds the window without being told
    let server = match control.port {
        Some(port) => {
            let handler = Arc::new(control::WindowHandler::new(proxy.clone()));
            let server = ControlServer::start(port, handler, Limits::STANDARD)?;
            port_file::write(roots.write_root(), server.port())?;
            println!(
                "control channel on 127.0.0.1:{} (port also in {})",
                server.port(),
                roots.write_root().join(port_file::NAME).display()
            );
            Some(server)
        }
        None => None,
    };
    let sound = sound.then(|| Sound::start(sound_on)).transpose()?;
    let mut app = App {
        sound,
        sound_on,
        sound_map: None,
        sound_behind: false,
        roots,
        clock: Clock::running(),
        last_click: None,
        pointer_known: false,
        survey: None,
        timings,
        started: Instant::now(),
        blueprint_worker: BlueprintWorker::spawn(threads, forward(&proxy)),
        chunks_arrived: Vec::new(),
        palette_worker: PaletteWorker::spawn(forward(&proxy)),
        derived_worker: Worker::spawn(woken(&proxy)),
        ground_workers: (0..grounds_gpu::WORKERS)
            .map(|_| Worker::spawn(woken(&proxy)))
            .collect(),
        detail_worker: DetailWorker::spawn(threads, forward(&proxy)),

        pieces: None,
        session,
        screen: {
            let mut screen = Screen::new(WINDOW_SIZE.width, WINDOW_SIZE.height, 1.0);
            screen.open_with(Opening::for_source(&source, None, None));
            screen.set_living(living_water);
            if let Some(moment) = weather_at {
                screen.set_hour(Some(moment.hour));
            }
            // the weather of this map goes on by itself with the day's clock, but for what was asked for
            let moment = weather_at.unwrap_or(Moment::start_of(source.seed));
            screen.set_running_weather(Running::from(moment, pins));
            screen.set_sky_birds(true);
            screen
        },
        window: None,
        pointer: (0.0, 0.0),
        person_dragged: false,
        day_dragged: false,
        gesture: None,
        modifiers: ModifiersState::empty(),
        palette_requested: None,
        shown_title: String::new(),
        frame_counter: FrameCounter::default(),
        stats: crate::stats::Keeper::default(),
        day_ticked: 0.0,
        spawned: 0,
        needs_redraw: false,
        failure: None,
        seen_revision: 0,
        edit_times: Vec::new(),
        refresh_layout: None,
        upload: Duration::ZERO,
        source,
    };
    let ran = event_loop.run_app(&mut app);
    if server.is_some() {
        port_file::remove(app.roots.write_root());
    }
    drop(server);
    ran.map_err(|why| format!("the window stopped: {why}"))?;
    app.failure.map_or(Ok(()), Err)
}

/// What exists once the window does.
pub struct Window3d {
    pub window: Arc<Window>,
    pub surface: wgpu::Surface<'static>,
    pub config: wgpu::SurfaceConfiguration,
    pub renderer: Renderer,
}

impl Window3d {
    /// Whether a frame waits for the screen's refresh: off, the window draws as fast as it can and its
    /// frames a second are what the frame costs (Pascal: "we see locked to 8ms 120fps now can we see the
    /// actual non vsync fps?"). Off is the screen's own way to not wait, or waiting where it has none.
    pub fn set_vsync(&mut self, vsync: bool) {
        self.config.present_mode = if vsync {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        self.surface.configure(self.renderer.device(), &self.config);
    }

    pub fn vsync(&self) -> bool {
        !matches!(
            self.config.present_mode,
            wgpu::PresentMode::AutoNoVsync
                | wgpu::PresentMode::Immediate
                | wgpu::PresentMode::Mailbox
        )
    }
}

struct App {
    /// The sound of the map, while it is on (`--sound`, the `Y` key).
    sound: Option<Sound>,
    /// What the map is heard on, now or once it is (`--sound-on`, `Shift+Y`).
    sound_on: Output,
    /// The map the sound was last handed, and its revision.
    sound_map: Option<(u64, Arc<atrium_tiles::TileMap>)>,
    /// The sound thread had not taken the last surroundings, so they are handed again soon.
    sound_behind: bool,
    /// Where the tools may read and write.
    roots: Roots,
    /// The living water's clock: the tools set it, and a frame is drawn at its time.
    clock: Clock,
    /// Where the person last clicked on the map, in metres east and north.
    last_click: Option<(f64, f64)>,
    /// Whether the pointer has been over the window.
    pointer_known: bool,
    /// The generator's layout of the map as of a revision, made for a tool when the window's own is older.
    survey: Option<(u64, Arc<crate::control::survey::Survey>)>,
    source: MapSource,
    timings: bool,
    started: Instant,
    blueprint_worker: BlueprintWorker,
    /// The chunks that have come since the last `Event::Drawn`.
    chunks_arrived: Vec<Piece>,
    palette_worker: PaletteWorker,
    /// The thread the maps that follow the clock and the weather are made on, given to the screen with the
    /// window's graphics device (`derived.rs`).
    derived_worker: Worker,
    /// The threads the chunks' meshes are made on, given to the renderer (`grounds_gpu.rs`).
    ground_workers: Vec<Worker>,
    detail_worker: DetailWorker,
    /// The pieces of the map the page shows, and its revision, which the detail is drawn from.
    pieces: Option<(u64, Arc<Pieces>)>,
    session: Session,
    screen: Screen,
    window: Option<Window3d>,
    pointer: (f64, f64),
    /// The person's button was pressed and has not been let go: let go on the map, they stand there.
    person_dragged: bool,
    /// Whether the day's slider is held and follows the pointer.
    day_dragged: bool,
    /// The press on the map that is going on, if one is.
    gesture: Option<Gesture>,
    modifiers: ModifiersState,
    /// The choice and scale the palette was last asked to be drawn for.
    palette_requested: Option<(Option<Choice>, f64)>,
    shown_title: String,
    /// How fast the window draws, said in its title (`frame_rate.rs`).
    frame_counter: FrameCounter,
    /// The stats panel's readings and whether it is shown (`stats.rs`, key `I`).
    stats: crate::stats::Keeper,
    /// The window's time the day's clock last moved at.
    day_ticked: f64,
    /// How many times the `N` key asked for something to come to life.
    spawned: usize,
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
        match open_window(event_loop, "Atrium map", WINDOW_SIZE) {
            Ok(mut window) => {
                let size = window.window.inner_size();
                self.screen.resized(
                    f64::from(size.width),
                    f64::from(size.height),
                    window.window.scale_factor(),
                );
                self.screen
                    .set_world_scale(keys::starting_world_scale(window.window.scale_factor()));
                let worker = self.derived_worker.clone();
                self.screen
                    .set_worker(Some(worker.uploading_to(window.renderer.device().clone())));
                window.renderer.make_grounds_on(self.ground_workers.clone());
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
        let began = Instant::now();
        let kind = match &event {
            Event::Control(_) => "a control request",
            Event::Page { .. } => "a page",
            Event::Drawn { .. } => "the chunks",
            Event::Detail { .. } => "a detail",
            _ => "another event",
        };
        self.handle(event);
        if self.timings && began.elapsed() > Duration::from_millis(4) {
            eprintln!(
                "slow event: {kind}, {:.1} ms",
                milliseconds(began.elapsed())
            );
        }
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
            WindowEvent::MouseWheel { delta, .. } => {
                camera_input::scrolled(&mut self.screen, delta, self.modifiers.alt_key());
                self.after_change();
            }
            WindowEvent::PinchGesture { delta, phase, .. } => {
                if camera_input::pinched(&mut self.screen, delta, phase) {
                    self.after_change();
                }
            }
            WindowEvent::RotationGesture { delta, phase, .. } => {
                if camera_input::rotated(&mut self.screen, delta, phase) {
                    self.after_change();
                }
            }
            // the arrows walk while they are held, so their going up counts as much as their going down
            WindowEvent::KeyboardInput { event, .. }
                if walk_arrow(&event.logical_key).is_some() =>
            {
                if let Some(arrow) = walk_arrow(&event.logical_key) {
                    let down = event.state == ElementState::Pressed;
                    if self
                        .screen
                        .walk_arrow(arrow, down, self.modifiers.shift_key())
                    {
                        self.after_change();
                    }
                }
            }
            // Escape: the person being placed is not
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && event.logical_key == Key::Named(winit::keyboard::NamedKey::Escape) =>
            {
                self.screen.placing_cancelled();
                self.person_dragged = false;
                self.day_dragged = false;
                self.session.path_cancel();
                self.after_change();
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if let Key::Character(character) = &event.logical_key {
                    let command = self.modifiers.super_key();
                    if !command && !event.repeat && camera_input::keyed(&mut self.screen, character)
                    {
                        self.after_change();
                    }
                    // the keys that change the world are the `world` tool's changes, asked for by key
                    if !command && !event.repeat && character.eq_ignore_ascii_case("w") {
                        let _ = keys::toggle_living_water(self);
                        self.after_change();
                    }
                    if !event.repeat {
                        if let Some(step) = wind_key(character, command) {
                            let _ = keys::step_wind(self, step);
                            self.after_change();
                        }
                    }
                    if !command && !event.repeat && character.eq_ignore_ascii_case("p") {
                        self.snapshot();
                    }
                    // `D`: the next view of what the water's shader is given; what its colours mean is
                    // printed once as it is chosen
                    if !command && !event.repeat && character.eq_ignore_ascii_case("d") {
                        if let Ok(view) = keys::step_debug(self) {
                            println!("water debug view {}", view.legend());
                        }
                    }
                    // `F`: the next depth of field mode, `O`: the ambient occlusion on and off
                    if !command && !event.repeat && character.eq_ignore_ascii_case("f") {
                        if let Ok(mode) = keys::step_dof(self) {
                            println!("depth of field {}", mode.name());
                        }
                    }
                    if !command && !event.repeat && character.eq_ignore_ascii_case("o") {
                        if let Ok(on) = keys::toggle_occlusion(self) {
                            println!("ambient occlusion {}", if on { "on" } else { "off" });
                        }
                    }
                    // `G`: the grass and its flowers on and off; `H`: the day's clock an hour on, the sun
                    // and the tide together, with shift the drawing's own light again
                    if !command && !event.repeat && character.eq_ignore_ascii_case("g") {
                        if let Ok(on) = keys::toggle_plants(self) {
                            println!("grass and flowers: {}", if on { "on" } else { "off" });
                        }
                    }
                    // `Y`: the sound of the map on and off; with shift, on headphones or on the 5.1
                    if !command && !event.repeat && character.eq_ignore_ascii_case("y") {
                        let said = if self.modifiers.shift_key() {
                            keys::next_sound_output(self).map(|output| output.name())
                        } else {
                            keys::toggle_sound(self).map(|on| if on { "on" } else { "off" })
                        };
                        match said {
                            Ok(said) => println!("sound: {said}"),
                            Err(why) => eprintln!("atrium-map: {why}"),
                        }
                    }
                    // `A`: the animals of the map on and off
                    if !command && !event.repeat && character.eq_ignore_ascii_case("a") {
                        if let Ok(on) = keys::toggle_animals(self) {
                            println!("animals: {}", if on { "on" } else { "off" });
                        }
                    }
                    // `J`: the joinery, the fences, gates, stiles and bridges, on and off
                    if !command && !event.repeat && character.eq_ignore_ascii_case("j") {
                        if let Ok(on) = keys::toggle_timber(self) {
                            println!(
                                "fences, gates and bridges: {}",
                                if on { "on" } else { "off" }
                            );
                        }
                    }
                    // `N`: one of the things that can come to life comes now, in the middle of the view
                    if !command && !event.repeat && character.eq_ignore_ascii_case("n") {
                        let turn = self.spawned;
                        self.spawned += 1;
                        match keys::spawn_in_turn(self, turn) {
                            Ok((what, seconds)) => println!("{what}: here for {seconds:.0} s"),
                            Err(why) => println!("nothing came: {why}"),
                        }
                    }
                    // `B`: the birds that come into the window from afar on and off
                    if !command && !event.repeat && character.eq_ignore_ascii_case("b") {
                        if let Ok(on) = keys::toggle_birds(self) {
                            println!("birds: {}", if on { "on" } else { "off" });
                        }
                    }
                    if !command && !event.repeat && character.eq_ignore_ascii_case("h") {
                        let shift = self.modifiers.shift_key();
                        if let Ok(hour) = keys::step_hour(self, shift) {
                            match hour {
                                Some(hour) => println!(
                                    "the light of {}, by the sun; {}",
                                    crate::daytime::clock_words(hour),
                                    crate::daytime::tide_words(self.screen.tide())
                                ),
                                None => println!("the drawing's own light"),
                            }
                        }
                    }
                    // `T`: the day's clock runs or stands, with shift its next speed
                    if !command && !event.repeat && character.eq_ignore_ascii_case("t") {
                        let shift = self.modifiers.shift_key();
                        if let Ok(day) = keys::toggle_day(self, shift) {
                            println!(
                                "the day's clock {} at {}",
                                if day.playing { "runs" } else { "stands" },
                                crate::daytime::speed_name(day.speed)
                            );
                        }
                    }
                    // `V`: the tide an hour later, with shift high water again
                    if !command && !event.repeat && character.eq_ignore_ascii_case("v") {
                        let shift = self.modifiers.shift_key();
                        if let Ok(tide) = keys::step_tide(self, shift) {
                            println!(
                                "the tide {tide} hours after high water, {:.2} m below it",
                                crate::tide::fall(tide)
                            );
                        }
                    }
                    // `S`: the days since a storm one step on, with shift nothing said; an edit of the map
                    if !command && !event.repeat && character.eq_ignore_ascii_case("s") {
                        let shift = self.modifiers.shift_key();
                        match keys::step_storm(self, shift) {
                            Ok(Some(days)) => println!("{days} days since a storm"),
                            Ok(None) => println!("the map says nothing of a storm"),
                            Err(why) => self.session.say(why),
                        }
                    }
                    // `M`: the next seed of the start map, with shift the one before; `C`: the next coast. A map
                    // with changes of its own is not replaced, and the title says so
                    if !command && !event.repeat && character.eq_ignore_ascii_case("m") {
                        let shift = self.modifiers.shift_key();
                        match keys::step_seed(self, shift) {
                            Ok(seed) => println!("start map of seed {seed}"),
                            Err(why) => self.session.say(why),
                        }
                    }
                    if !command && !event.repeat && character.eq_ignore_ascii_case("c") {
                        match keys::step_coast(self) {
                            Ok(coast) => println!("start map of the {} coast", coast.name()),
                            Err(why) => self.session.say(why),
                        }
                    }
                    // `K`: the next cloud cover, with shift the one before
                    if !command && !event.repeat && character.eq_ignore_ascii_case("k") {
                        let shift = self.modifiers.shift_key();
                        if let Ok(weather) = keys::step_weather(self, shift) {
                            println!("{weather}");
                        }
                    }
                    // `Z`: a thunderstorm over the map, or it is let go (with command it is undo)
                    if !command && !event.repeat && character.eq_ignore_ascii_case("z") {
                        if let Ok(weather) = keys::toggle_thunderstorm(self) {
                            println!("{weather}");
                        }
                    }
                    // `X`: the weather follows the day again, whatever was held of it
                    if !command && !event.repeat && character.eq_ignore_ascii_case("x") {
                        if let Ok(weather) = keys::release_weather(self) {
                            println!("nothing of the weather is held: {weather}");
                        }
                    }
                    // `L`: the levels by size on the screen, and everything in full
                    if !command && !event.repeat && character.eq_ignore_ascii_case("l") {
                        if let Ok(on) = keys::toggle_by_size(self) {
                            println!(
                                "drawn by size on the screen: {}",
                                if on { "on" } else { "off, everything in full" }
                            );
                        }
                    }
                    // `E`: a person standing on the ground under the pointer, or back to the map
                    if !command && !event.repeat && character.eq_ignore_ascii_case("e") {
                        self.screen.walk_toggled(Some(self.pointer));
                        println!(
                            "{}",
                            if self.screen.walking() {
                                "walking: the arrows walk and turn, Shift runs, a drag looks round"
                            } else {
                                "the map"
                            }
                        );
                    }
                    // `0`: the whole map in view again, as the button over the zoom's does
                    if !command && !event.repeat && character == "0" {
                        self.screen.zoom_stepped(crate::scale_bar::Step::Whole);
                    }
                    // `I`: the stats panel on and off; shift-I measures what each part of the frame costs
                    if !command && !event.repeat && character.eq_ignore_ascii_case("i") {
                        use crate::control::world::World;
                        let result = if self.modifiers.shift_key() {
                            self.show_stats(true)
                                .and_then(|()| self.stats(true).map(|_| ()))
                        } else {
                            let shown = self.stats.shown;
                            self.show_stats(!shown)
                        };
                        if let Err(why) = result {
                            self.session.say(why);
                        }
                    }
                    // `R`: the next share of the pixels the world is drawn at (`keys::WORLD_SCALES`)
                    if !command && !event.repeat && character.eq_ignore_ascii_case("r") {
                        if let Ok(scale) = keys::step_world_scale(self) {
                            println!("the world at {scale} of the pixels each way");
                        }
                    }
                    // `U`: vsync off and on, to see what a frame really costs
                    if !command && !event.repeat && character.eq_ignore_ascii_case("u") {
                        if let Ok(vsync) = keys::toggle_vsync(self) {
                            println!("vsync {}", if vsync { "on" } else { "off" });
                        }
                    }
                    // `Q`: the next quality, low after high
                    if !command && !event.repeat && character.eq_ignore_ascii_case("q") {
                        if let Ok(quality) = keys::step_quality(self) {
                            println!("quality {}", quality.name());
                        }
                    }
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
        if self.screen.walk_on(now) {
            self.after_change();
        }
        let mut wake: Option<Duration> = None;
        let mut wake_at = |at: Duration| wake = Some(wake.map_or(at, |earlier| earlier.min(at)));
        self.hand_to_sound();
        if self.sound_behind {
            wake_at(now + Duration::from_millis(50));
        } else if self.sound.is_some() {
            wake_at(now + crate::sound::TICK);
        }
        match self.screen.poll_detail(now) {
            Next::Ask(wanted) => {
                if let Some((revision, pieces)) = &self.pieces {
                    self.detail_worker
                        .draw(*revision, Arc::clone(pieces), wanted);
                }
            }
            Next::WakeAt(at) => wake_at(at),
            Next::Nothing => {}
        }
        event_loop.set_control_flow(match wake {
            Some(at) => ControlFlow::WaitUntil(self.started + at),
            None => ControlFlow::Wait,
        });
        // living water in sight changes the picture with every moment: one frame follows the last,
        // at the display's pace (presenting waits for it), until none is in sight or the key turns it off
        if self.screen.animating() {
            self.needs_redraw = true;
        }
        // with vsync off one frame follows the last as fast as they can be drawn, so the frames a second are
        // what a frame costs, standing still too
        if self.window.as_ref().is_some_and(|window| !window.vsync()) {
            self.needs_redraw = true;
        }
        if self.needs_redraw {
            self.needs_redraw = false;
            if let Some(window) = &self.window {
                window.window.request_redraw();
            }
        }
    }
}

impl App {
    /// What is around the listener, handed to the sound thread. Nothing when the sound is off.
    fn hand_to_sound(&mut self) {
        let Some(sound) = &self.sound else {
            return;
        };
        let Some(view) = self.screen.camera_view() else {
            return;
        };
        // the gusts go on where no frame is drawn
        self.screen
            .set_seconds(self.clock.seconds(self.started.elapsed().as_secs_f64()) as f32);
        let revision = self.session.revision();
        if self
            .sound_map
            .as_ref()
            .is_none_or(|(held, _)| *held != revision)
        {
            self.sound_map = Some((revision, Arc::new(self.session.map().clone())));
        }
        let Some((_, map)) = &self.sound_map else {
            return;
        };
        let around = Surroundings::new(
            Arc::clone(map),
            revision,
            (view.east, view.north),
            view.turn_degrees,
            &self.screen.sky(),
            &self.screen.creatures(view.east, view.north),
        );
        self.sound_behind = !sound.hear(around);
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::Control(request) => self.control(request),
            Event::Page { revision, laid } => {
                if let Some(change) =
                    self.screen
                        .page_arrived(revision, laid.extent, laid.on_page, &laid.draw)
                {
                    self.screen
                        .set_map_sea(crate::screen::MapSea::of(&laid.pieces));
                    self.screen
                        .set_underfoot(crate::birds::Underfoot::of(self.session.map()));
                    if let Some(window) = &mut self.window {
                        for piece in change.dropped {
                            window.renderer.remove_chunk(piece);
                        }
                        for piece in change.detail_dropped {
                            window.renderer.remove_detail(piece);
                        }
                    }
                    self.pieces = Some((revision, laid.pieces));
                    self.refresh_layout = Some(laid.times);
                    self.upload = Duration::ZERO;
                }
            }
            Event::Chunk { piece, drawn } => {
                let land = &drawn.land;
                if self.screen.chunk_arrived(piece, land) {
                    self.chunks_arrived.push(piece);
                    if let Some(window) = &mut self.window {
                        let started = Instant::now();
                        window.renderer.set_chunk(piece, &drawn.levels);
                        window.renderer.set_ground(piece, &land.heights);
                        window.renderer.set_plants(piece, land.plants.as_deref());
                        window
                            .renderer
                            .set_water(piece, land.water.as_deref().zip(drawn.water.as_deref()));
                        if let Some(stand) = self.screen.stand(piece) {
                            window.renderer.set_trees(piece, &stand);
                        }
                        self.upload += started.elapsed();
                    }
                }
            }
            Event::Drawn { revision, times } => {
                // the trees stood as each chunk came; now the ground beside each is the new map's
                let arrived = std::mem::take(&mut self.chunks_arrived);
                if let Some(window) = &mut self.window {
                    for (piece, stand) in self.screen.stands_beside(&arrived) {
                        window.renderer.set_trees(piece, &stand);
                    }
                }
                self.drawn(revision, times);
            }
            Event::Detail {
                revision,
                piece,
                level,
                levels,
                water,
                took,
            } => {
                if let Some(let_go) = self.screen.detail_arrived(revision, piece, level) {
                    if let Some(window) = &mut self.window {
                        let started = Instant::now();
                        window.renderer.set_detail(piece, &levels);
                        if let Some(cover) = &water {
                            window.renderer.set_water_detail(piece, cover);
                        }
                        for piece in let_go {
                            window.renderer.remove_detail(piece);
                        }
                        if self.timings {
                            eprintln!(
                                "detail: column {}, row {} at {level}: drawn in {:.0} ms of one thread, uploaded in {:.0} ms",
                                piece.column(),
                                piece.row(),
                                milliseconds(took),
                                milliseconds(started.elapsed())
                            );
                        }
                    }
                }
            }
            Event::Derived => self.needs_redraw = true,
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
            let layout = self.refresh_layout.take().map_or(String::new(), |layout| {
                eprintln!("{}", layout.steps());
                format!(": {layout},")
            });
            eprintln!(
                "revision {revision}{since_edit}{layout} {times}, upload {:.0} ms",
                milliseconds(self.upload)
            );
            // the worker's own (what the generator keeps for the next layout) is not in it
            let mut held = self
                .window
                .as_ref()
                .map_or(Vec::new(), |window| window.renderer.held());
            held.push((
                "the generator's pieces",
                self.pieces
                    .as_ref()
                    .map_or(0, |(_, pieces)| pieces.held_bytes()),
            ));
            eprintln!("memory held, MB: {}", crate::held::holders(&held));
            // asking the system takes a moment, which the window does not wait for
            std::thread::spawn(|| {
                if let Some(system) = crate::held::of_the_system() {
                    eprintln!("  the system has for the program: {system}");
                }
            });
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
        self.pointer_known = true;
        // the spot under the pointer follows it, and the circle of a person being placed
        self.needs_redraw = true;
        self.screen.placing_pointer(position.x, position.y);
        if self.day_dragged {
            if let Some(hour) = self.screen.day_slider_hour(position.x) {
                let _ = keys::set_day_hour(self, hour);
            }
            return;
        }
        let slop = self.screen.click_slop();
        let position = (position.x, position.y);
        let kind = self
            .gesture
            .as_mut()
            .map(|gesture| gesture.moved(position, slop));
        match kind {
            // no button down, or a press of a path tool that may still be a click: a straight way
            // from its start follows the pointer
            None | Some(gesture::Kind::ClickOrDraw) => {
                if !self.session.choice().is_some_and(Choice::draws_paths) {
                    return;
                }
                if let Some(point) = self.screen.metres_at(position.0, position.1) {
                    let others = self.other_paths();
                    self.session.path_hover(point, &others);
                }
            }
            Some(gesture::Kind::Draw) => {
                if let Some(point) = self.screen.metres_at(position.0, position.1) {
                    let others = self.other_paths();
                    self.session.path_drag_to(point, &others);
                }
            }
            Some(gesture::Kind::Stroke) => {
                if let Some(point) = self.screen.metres_at(position.0, position.1) {
                    self.session.drag_to(point);
                }
            }
            Some(kind) => {
                if !camera_input::followed(&mut self.screen, kind, previous, position) {
                    return;
                }
            }
        }
        self.after_change();
    }

    /// The paths near a point, from the pieces the window holds: what an end of a way being drawn
    /// snaps to (`path_snap.rs`). Owns what it needs, so the session can be handed it while it is
    /// changed.
    fn other_paths(&self) -> impl Fn((f64, f64)) -> Vec<Stretch> + use<> {
        let pieces = self.pieces.as_ref().map(|(_, pieces)| Arc::clone(pieces));
        move |point| {
            pieces.as_ref().map_or_else(Vec::new, |pieces| {
                path_snap::near(pieces, point, path_snap::SNAP_METRES)
            })
        }
    }

    fn button(&mut self, state: ElementState, button: MouseButton) {
        let button = match button {
            MouseButton::Left => gesture::Button::Left,
            MouseButton::Middle => gesture::Button::Middle,
            MouseButton::Right => gesture::Button::Right,
            _ => return,
        };
        match state {
            ElementState::Pressed => self.pressed(button),
            ElementState::Released => self.released(button),
        }
        self.after_change();
    }

    fn pressed(&mut self, button: gesture::Button) {
        if self.gesture.is_some() {
            return;
        }
        let (x, y) = self.pointer;
        match self.screen.region_at(x, y) {
            Region::Palette { logical_y } => {
                if button == gesture::Button::Left {
                    if let Some(choice) = palette::choice_at(logical_y) {
                        self.session.row_clicked(choice);
                    }
                }
            }
            Region::Zoom(step) => {
                if button == gesture::Button::Left {
                    self.screen.zoom_stepped(step);
                    // the person may be dragged off their button and let go on the map
                    self.person_dragged = step == crate::scale_bar::Step::Walk;
                }
            }
            Region::Day(hit) => {
                if button == gesture::Button::Left {
                    let _ = match hit {
                        crate::day_panel::Hit::Play => keys::toggle_day(self, false).map(|_| ()),
                        crate::day_panel::Hit::Speed => keys::toggle_day(self, true).map(|_| ()),
                        crate::day_panel::Hit::Slider(hour) => {
                            self.day_dragged = true;
                            keys::set_day_hour(self, hour)
                        }
                    };
                    self.after_change();
                }
            }
            Region::Layers(hit) => {
                if button == gesture::Button::Left {
                    match hit {
                        crate::layers::Hit::Toggle => self.screen.layers_toggled(),
                        crate::layers::Hit::Choose(layer) => {
                            let _ = keys::choose_layer(self, layer);
                        }
                    }
                    self.after_change();
                }
            }
            Region::Map if self.screen.placing() => {
                if button == gesture::Button::Left {
                    self.screen.drop_person(x, y);
                }
            }
            Region::Map => {
                let keys = gesture::Keys {
                    shift: self.modifiers.shift_key(),
                    alt: self.modifiers.alt_key(),
                };
                let drawing = self.session.choice().is_some_and(Choice::draws_paths);
                let gesture =
                    camera_input::pressed(&mut self.screen, button, keys, self.pointer, drawing);
                if gesture.kind() == gesture::Kind::ClickOrDraw {
                    if let Some(point) = self.screen.metres_at(x, y) {
                        self.session.path_press(point);
                    }
                }
                if matches!(gesture.kind(), gesture::Kind::Pick | gesture::Kind::Stroke) {
                    let Some(point) = self.screen.metres_at(x, y) else {
                        return;
                    };
                    self.session
                        .press(point, gesture.kind() == gesture::Kind::Pick);
                }
                self.gesture = Some(gesture);
            }
        }
    }

    fn released(&mut self, button: gesture::Button) {
        // the day's slider is let go of wherever the pointer is
        if std::mem::take(&mut self.day_dragged) {
            return;
        }
        // the person dragged off their button is dropped where they are let go, if that is the map
        if std::mem::take(&mut self.person_dragged) && button == gesture::Button::Left {
            let (x, y) = self.pointer;
            if self.screen.region_at(x, y) == Region::Map {
                self.screen.drop_person(x, y);
            }
            return;
        }
        // a button that did not start the press going on does not end it
        let Some(gesture) = self.gesture else {
            return;
        };
        if gesture.button() != button {
            return;
        }
        self.gesture = None;
        match camera_input::released(&mut self.screen, gesture) {
            gesture::Release::Click => {
                let point = self.screen.metres_at(self.pointer.0, self.pointer.1);
                if let Some(point) = point {
                    self.last_click = Some(point);
                }
                if self.session.choice().is_some_and(Choice::draws_paths) {
                    let others = self.other_paths();
                    match point {
                        Some(point) => self.session.path_click(point, &others),
                        // let go over the sky: the press ends with nothing done
                        None => self.session.path_release(&others),
                    }
                } else if let Some(point) = point {
                    self.session.press(point, false);
                    self.session.release();
                }
            }
            gesture::Release::EndDraw => {
                let others = self.other_paths();
                self.session.path_release(&others);
            }
            gesture::Release::EndStroke => self.session.release(),
            gesture::Release::EndGrab | gesture::Release::Nothing => {}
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
            self.blueprint_worker.rebuild(
                refresh.revision,
                refresh.seed,
                refresh.map,
                self.screen.visible(),
            );
        }
        let wanted = (self.session.choice(), self.screen.palette_scale());
        if self.window.is_some()
            && (self.screen.needs_palette() || self.palette_requested != Some(wanted))
        {
            self.palette_requested = Some(wanted);
            self.palette_worker.draw(wanted.0, wanted.1);
        }
        self.show_title();
        self.needs_redraw = true;
    }

    /// The window's title: the tool and the share code, the wind, what is on, and how fast it draws.
    fn show_title(&mut self) {
        let title = self.session.title();
        // the wind is said where it is of use: with the living water, which is made from it
        let title = if self.screen.living() {
            format!("{title} | {}", self.screen.wind())
        } else {
            title
        };
        let weather = self.screen.weather();
        let title = if weather.is_clear() {
            title
        } else {
            format!("{title} | {weather}")
        };
        let title = match self.screen.debug() {
            DebugView::Off => title,
            view => format!("{title} | debug view: {}", view.legend()),
        };
        let passes = self.screen.passes();
        let title = match (passes.dof, passes.occlusion) {
            (DepthOfField::Off, false) => title,
            (dof, occlusion) => format!(
                "{title} | depth of field {}{}",
                dof.name(),
                if occlusion { ", occlusion" } else { "" }
            ),
        };
        let title = match self.frame_counter.reading() {
            Some(rate) => format!("{title} | {rate}"),
            None => title,
        };
        if title != self.shown_title {
            if let Some(window) = &self.window {
                window.window.set_title(&title);
            }
            self.shown_title = title;
        }
    }

    /// Real seconds since the window opened, which the clock is read against.
    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// What the frame shows now: the page, the spot under the pointer, the rim.
    fn frame_draws(&mut self) -> Vec<crate::scene::Draw> {
        let now = self.now();
        self.screen.set_seconds(self.clock.seconds(now) as f32);
        // the day's clock moves the sun and the tide by the time since the last frame, while it runs
        let passed = now - self.day_ticked;
        let hours = self.screen.day().hours_in(passed);
        self.day_ticked = now;
        if hours > 0.0 {
            let clouds = self.screen.day().clouds_in(passed);
            self.screen.advance_day(hours, clouds);
            self.screen.step_the_ground(hours);
        } else {
            self.screen.ground_after(passed / 3600.0);
            self.screen.step_the_ground(passed / 3600.0);
        }
        let pointer = match self.screen.region_at(self.pointer.0, self.pointer.1) {
            Region::Map if Gesture::shows_hover(self.gesture.as_ref()) => {
                self.screen.metres_at(self.pointer.0, self.pointer.1)
            }
            _ => None,
        };
        self.screen
            .set_path_preview(self.session.path_preview().cloned());
        self.screen.set_hover(self.session.hover(pointer));
        self.screen.draws(
            &self.session.flat_hexes(),
            &self.session.spot_hexes(pointer),
            self.session.rim(),
            None,
        )
    }

    /// A control request, answered on this thread: the same tools, run on the window's own state.
    fn control(&mut self, request: ControlRequest) {
        let ControlRequest {
            method,
            params,
            reply,
        } = request;
        let answer = match Tool::from_name(&method) {
            None => Err(Failure::new(format!("unknown method `{method}`; the methods are the tools'"))),
            Some(tool) if !tool.needs_world() => Err(Failure::new(format!(
                "`{method}` runs in the process that is asked: use `atrium-map call` or the MCP server without --connect"
            ))),
            Some(tool) => {
                let roots = self.roots.clone();
                commands::call(tool, self, &roots, params).map_err(|why| Failure::new(why.message()))
            }
        };
        let _ = reply.send(answer);
        // a moved camera, a changed wind or an edit is to be seen, and its work asked for
        self.after_change();
    }

    /// `P`: a picture of what is on screen, the numbers it was drawn with, and the command that draws it again.
    fn snapshot(&mut self) {
        let roots = self.roots.clone();
        let note = match snapshot::take(self, &roots) {
            Ok(taken) => {
                println!(
                    "{} (numbers in {})\n{}",
                    taken.picture.display(),
                    taken.sidecar.display(),
                    taken.command
                );
                format!("snapshot {}", taken.picture.display())
            }
            Err(why) => format!("no snapshot: {why}"),
        };
        self.session.say(note);
    }

    /// The stats panel says what the stats are now (`stats.rs`).
    fn refresh_stats_panel(&mut self) {
        let lines = self.current_stats().lines();
        self.screen.set_stats_lines(Some(lines));
    }

    /// What a frame costs and draws, from the readings and the frame's counts, without measuring.
    fn current_stats(&mut self) -> crate::stats::Stats {
        crate::stats::Stats {
            frames: self.frame_counter.reading(),
            vsync: self.window.as_ref().map(Window3d::vsync),
            processor: self.stats.processor,
            gpu: self.stats.gpu.clone(),
            plants: self.screen.plants_counted(),
            trees: self.screen.trees_counted(),
            held: self
                .window
                .as_ref()
                .map(|window| crate::stats::held(&window.renderer.held()))
                .unwrap_or_default(),
            parts: self.stats.parts.clone(),
        }
    }

    fn redraw(&mut self) {
        // the scale's number changes a few times between the whole map and the nearest view, and
        // its picture is a millisecond's drawing: done here, before the frame that shows it
        if let Some(window) = &mut self.window {
            if let Err(why) =
                crate::scale_bar_svg::keep_current(&mut self.screen, &mut window.renderer)
                    .and_then(|()| {
                        crate::layers_svg::keep_current(&mut self.screen, &mut window.renderer)
                    })
                    .and_then(|()| {
                        crate::day_panel_svg::keep_current(&mut self.screen, &mut window.renderer)
                    })
                    .and_then(|()| {
                        crate::stats_svg::keep_current(&mut self.screen, &mut window.renderer)
                    })
            {
                self.session.say(why);
            }
        }
        let began = Instant::now();
        let draws = self.frame_draws();
        let listed = began.elapsed();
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
                let recording = Instant::now();
                window.renderer.draw(&view, width, height, &draws);
                let recorded = recording.elapsed();
                window.renderer.queue().present(frame);
                if self.stats.shown {
                    let gpu = window.renderer.take_live_times();
                    self.stats.frame(listed, recorded, gpu);
                }
                if self.timings && began.elapsed() > Duration::from_millis(12) {
                    eprintln!(
                        "slow frame: {:.1} ms, the list {:.1}, recorded and submitted {:.1}",
                        milliseconds(began.elapsed()),
                        milliseconds(listed),
                        milliseconds(recorded)
                    );
                }
                if let Some(reading) = self.frame_counter.frame(self.now()) {
                    if self.timings {
                        eprintln!("frames: {reading}");
                    }
                    self.show_title();
                    if self.stats.shown {
                        self.stats.read();
                        self.refresh_stats_panel();
                    }
                }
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

/// Opens the window and the renderer that draws to it (also the shader bench's).
pub fn open_window(
    event_loop: &ActiveEventLoop,
    title: &str,
    size: LogicalSize<f64>,
) -> Result<Window3d, String> {
    let window = Arc::new(
        event_loop
            .create_window(
                Window::default_attributes()
                    .with_title(title)
                    .with_inner_size(size),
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
    let mut renderer = Renderer::new(gpu, config.format);
    renderer.draw_by_looks(true);
    Ok(Window3d {
        window,
        surface,
        config,
        renderer,
    })
}

/// The arrow a key is for walking, if it is one.
fn walk_arrow(key: &Key) -> Option<crate::walk::Arrow> {
    use crate::walk::Arrow;
    use winit::keyboard::NamedKey;
    match key {
        Key::Named(NamedKey::ArrowUp) => Some(Arrow::Forward),
        Key::Named(NamedKey::ArrowDown) => Some(Arrow::Back),
        Key::Named(NamedKey::ArrowLeft) => Some(Arrow::Left),
        Key::Named(NamedKey::ArrowRight) => Some(Arrow::Right),
        _ => None,
    }
}
