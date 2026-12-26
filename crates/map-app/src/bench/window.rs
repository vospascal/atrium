//! `atrium-map --bench [scenario]`: a scenario in a window, with the shader's files read from the
//! source folder and loaded again when one is saved. A shader that does not build changes nothing on
//! the screen: the last good one stays, and the error (file and line) is in the title and on stderr.
//!
//! A scenario can be walked through as the map can (`camera_input.rs`): `E` stands a person under the
//! pointer, and while they walk the arrows are theirs and not the clock's.
//!
//! The decisions that are not the window's (what a key means, how the clock moves, what the
//! title says) are in `Clock` and `title` below, which are pure and tested.

use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::WindowId;

use crate::app::{open_window, Window3d};
use crate::bench::reload::{LookWatch, Reloaded, Watch};
use crate::bench::scenario::Scenario;
use crate::bench::show::Show;
use crate::bench::{scenarios_directory, shaders_directory};
use crate::camera_input;
use crate::debug_view::DebugView;
use crate::gesture::{self, Gesture};
use crate::passes::DepthOfField;
use crate::shortcut::wind_key;

/// How often the shader's files are looked at. A save is seen within this and then built, so a new
/// frame follows a save within about a quarter of a second plus the build.
const POLL: Duration = Duration::from_millis(250);

/// How long a frame waits when the window is only waiting for a file to change.
const FRAME: Duration = Duration::from_millis(16);

const SLOWEST: f32 = 0.125;
const FASTEST: f32 = 4.0;
const STEP_SECONDS: f32 = 0.25;

/// The water's clock: it runs at a speed, can be paused and stepped, and is the time the shader is drawn at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clock {
    pub seconds: f32,
    pub paused: bool,
    pub speed: f32,
}

impl Clock {
    pub fn new(seconds: f32) -> Clock {
        Clock {
            seconds,
            paused: false,
            speed: 1.0,
        }
    }

    /// Time passes by `elapsed` of the wall's: nothing if paused.
    pub fn advanced(self, elapsed: Duration) -> Clock {
        if self.paused {
            self
        } else {
            Clock {
                seconds: self.seconds + elapsed.as_secs_f32() * self.speed,
                ..self
            }
        }
    }

    pub fn toggled(self) -> Clock {
        Clock {
            paused: !self.paused,
            ..self
        }
    }

    /// A step of a quarter second, forwards or back (never before 0), which pauses the clock.
    pub fn stepped(self, forwards: bool) -> Clock {
        let step = if forwards {
            STEP_SECONDS
        } else {
            -STEP_SECONDS
        };
        Clock {
            seconds: (self.seconds + step).max(0.0),
            paused: true,
            ..self
        }
    }

    /// Twice as fast or half as fast, between an eighth and four times.
    pub fn sped(self, faster: bool) -> Clock {
        let speed = if faster {
            self.speed * 2.0
        } else {
            self.speed / 2.0
        };
        Clock {
            speed: speed.clamp(SLOWEST, FASTEST),
            ..self
        }
    }
}

/// A watch for every shader of the list.
fn watches() -> Vec<Watch> {
    crate::shaders::LIST
        .iter()
        .map(|shader| Watch::new(shader, &shaders_directory()))
        .collect()
}

/// The title: where the bench is, the wind, the clock, and what the shader's last reload said.
pub fn title(
    index: usize,
    count: usize,
    scenario: &Scenario,
    wind: &str,
    clock: Clock,
    shader: &str,
) -> String {
    format!(
        "bench {}/{count} {} | {wind} | t = {:.2} s x{}{} | {shader}",
        index + 1,
        scenario.name,
        clock.seconds,
        clock.speed,
        if clock.paused { " paused" } else { "" }
    )
}

pub fn run(first: Option<&str>) -> Result<(), String> {
    let scenarios = crate::bench::scenario::load_all(&scenarios_directory())?;
    if scenarios.is_empty() {
        return Err(format!(
            "no scenarios in {}",
            scenarios_directory().display()
        ));
    }
    let index = match first {
        None => 0,
        Some(name) => scenarios
            .iter()
            .position(|scenario| scenario.name == name)
            .ok_or_else(|| format!("no scenario `{name}`; there are {}", names(&scenarios)))?,
    };
    let event_loop = EventLoop::new().map_err(|why| format!("no event loop: {why}"))?;
    let mut bench = Bench {
        watches: watches(),
        look_watch: LookWatch::new(&shaders_directory(), &crate::look::WATER),
        frame_look_watch: LookWatch::new(&shaders_directory(), &crate::look::FRAME),
        scenarios,
        index,
        window: None,
        show: None,
        clock: Clock::new(0.0),
        started: Instant::now(),
        last_tick: Instant::now(),
        last_poll: Instant::now(),
        shader_status: "shader from the source folder".into(),
        shown_title: String::new(),
        press: None,
        modifiers: ModifiersState::empty(),
        pointer: (0.0, 0.0),
        failure: None,
    };
    event_loop
        .run_app(&mut bench)
        .map_err(|why| format!("the window stopped: {why}"))?;
    bench.failure.map_or(Ok(()), Err)
}

pub fn names(scenarios: &[Scenario]) -> String {
    scenarios
        .iter()
        .map(|scenario| scenario.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

struct Bench {
    scenarios: Vec<Scenario>,
    index: usize,
    window: Option<Surface>,
    show: Option<Show>,
    /// One for each shader of the list: a saved file reloads the pipeline of the shader it is of.
    watches: Vec<Watch>,
    look_watch: LookWatch,
    frame_look_watch: LookWatch,
    clock: Clock,
    /// When the window began: the walk is moved by the time since (`Screen::walk_on`).
    started: Instant,
    last_tick: Instant,
    last_poll: Instant,
    shader_status: String,
    shown_title: String,
    /// The mouse button held down, if one is: the camera's controls are the map window's (`camera_input`).
    press: Option<Gesture>,
    modifiers: ModifiersState,
    pointer: (f64, f64),
    failure: Option<String>,
}

/// The window and its surface; the renderer is in the show.
struct Surface {
    window: std::sync::Arc<winit::window::Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

impl Bench {
    fn load(&mut self) {
        let Some(show) = &mut self.show else { return };
        let scenario = &self.scenarios[self.index];
        match show.load(scenario) {
            Ok(loaded) => {
                eprintln!(
                    "{}: {} chunks made in {:.0} ms, given to the renderer in {:.0} ms",
                    scenario.name,
                    loaded.chunks,
                    loaded.made.as_secs_f64() * 1000.0,
                    loaded.given.as_secs_f64() * 1000.0
                );
                // a scenario has the wind it names, until a key changes it
                show.set_clock(scenario.times[0], scenario.wind);
                self.clock = Clock::new(scenario.times[0]);
            }
            Err(why) => self.failure = Some(why),
        }
    }

    fn go_to(&mut self, index: usize) {
        self.index = index;
        self.load();
    }

    fn refresh_title(&mut self) {
        let (Some(surface), Some(show)) = (&self.window, &self.show) else {
            return;
        };
        let text = title(
            self.index,
            self.scenarios.len(),
            &self.scenarios[self.index],
            &{
                let text = match show.debug() {
                    DebugView::Off => show.wind().to_string(),
                    view => format!("{} | debug: {}", show.wind(), view.name()),
                };
                let passes = show.passes();
                match (passes.dof, passes.occlusion) {
                    (DepthOfField::Off, false) => text,
                    (dof, occlusion) => format!(
                        "{text} | dof {}{}",
                        dof.name(),
                        if occlusion { " + ao" } else { "" }
                    ),
                }
            },
            self.clock,
            &self.shader_status,
        );
        if text != self.shown_title {
            surface.window.set_title(&text);
            self.shown_title = text;
        }
    }

    fn poll_shader(&mut self) {
        let Some(show) = &mut self.show else { return };
        for watch in &mut self.watches {
            let name = watch.name();
            match watch.poll(&mut show.renderer) {
                None => {}
                Some(Reloaded::Used { milliseconds }) => {
                    eprintln!("{name} shader reloaded in {milliseconds:.0} ms");
                    self.shader_status = format!("{name} shader reloaded in {milliseconds:.0} ms");
                }
                Some(Reloaded::Refused(why)) => {
                    eprintln!("{name} shader REFUSED, the last good one stays: {why}");
                    self.shader_status = format!("{name} SHADER ERROR (last good stays) {why}");
                }
            }
        }
    }

    /// The look file, read again when it is saved: a change is in the next frame, a refused one changes nothing.
    fn poll_look(&mut self) {
        let Some(show) = &mut self.show else { return };
        match self.look_watch.poll() {
            None => {}
            Some(Ok(look)) => {
                show.set_look(look);
                eprintln!("water.look read again");
                self.shader_status = "water.look read again".into();
            }
            Some(Err(why)) => {
                eprintln!("water.look REFUSED, the last good look stays: {why}");
                self.shader_status = format!("LOOK ERROR (last good stays) {why}");
            }
        }
    }

    /// `frame.look`, the same: the numbers of the depth of field and the occlusion.
    fn poll_frame_look(&mut self) {
        let Some(show) = &mut self.show else { return };
        match self.frame_look_watch.poll() {
            None => {}
            Some(Ok(look)) => {
                show.set_frame_look(look);
                eprintln!("frame.look read again");
                self.shader_status = "frame.look read again".into();
            }
            Some(Err(why)) => {
                eprintln!("frame.look REFUSED, the last good look stays: {why}");
                self.shader_status = format!("LOOK ERROR (last good stays) {why}");
            }
        }
    }

    fn redraw(&mut self) {
        let (Some(surface), Some(show)) = (&mut self.window, &mut self.show) else {
            return;
        };
        let wind = show.wind();
        show.set_clock(self.clock.seconds, wind);
        let draws = show.draws();
        match surface.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                let view = frame
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default());
                show.renderer
                    .draw(&view, surface.config.width, surface.config.height, &draws);
                show.renderer.queue().present(frame);
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                surface
                    .surface
                    .configure(show.renderer.device(), &surface.config);
            }
            _ => {}
        }
    }

    fn key(&mut self, key: &Key, event_loop: &ActiveEventLoop) {
        let count = self.scenarios.len();
        match key {
            Key::Named(NamedKey::Space) => self.clock = self.clock.toggled(),
            Key::Named(NamedKey::ArrowRight) => self.clock = self.clock.stepped(true),
            Key::Named(NamedKey::ArrowLeft) => self.clock = self.clock.stepped(false),
            Key::Named(NamedKey::ArrowUp) => self.clock = self.clock.sped(true),
            Key::Named(NamedKey::ArrowDown) => self.clock = self.clock.sped(false),
            Key::Named(NamedKey::Escape) => event_loop.exit(),
            Key::Character(text) => {
                let text = text.as_str();
                let camera = !self.modifiers.super_key()
                    && self
                        .show
                        .as_mut()
                        .is_some_and(|show| camera_input::keyed(show.screen_mut(), text));
                if camera {
                    return;
                }
                if !self.modifiers.super_key() {
                    let walk = self.show.as_mut().and_then(|show| {
                        camera_input::walk_keyed(show.screen_mut(), text, self.pointer)
                    });
                    if let Some(walking) = walk {
                        eprintln!("{}", camera_input::walk_said(walking));
                        return;
                    }
                }
                if let Some(step) = wind_key(text, false) {
                    if let Some(show) = &mut self.show {
                        show.wind_stepped(step);
                    }
                } else if text == "]" {
                    self.go_to((self.index + 1) % count);
                } else if text == "[" {
                    self.go_to((self.index + count - 1) % count);
                } else if text.eq_ignore_ascii_case("w") {
                    if let Some(show) = &mut self.show {
                        show.water_toggled();
                    }
                } else if text.eq_ignore_ascii_case("k") {
                    let back = self.modifiers.shift_key();
                    if let Some(show) = &mut self.show {
                        if let Err(why) = show.weather_stepped(back) {
                            eprintln!("{why}");
                        }
                    }
                } else if text == "G" {
                    // a capital, which is the key with shift, is the ground's painting
                    if let Some(show) = &mut self.show {
                        let on = show.ground_paint_toggled();
                        eprintln!("the ground's painting: {}", if on { "on" } else { "off" });
                    }
                } else if text.eq_ignore_ascii_case("g") {
                    if let Some(show) = &mut self.show {
                        let on = show.plants_toggled();
                        eprintln!("grass and flowers: {}", if on { "on" } else { "off" });
                    }
                } else if text.eq_ignore_ascii_case("a") {
                    if let Some(show) = &mut self.show {
                        let on = show.animals_toggled();
                        eprintln!("animals: {}", if on { "on" } else { "off" });
                    }
                } else if text.eq_ignore_ascii_case("b") {
                    if let Some(show) = &mut self.show {
                        let on = show.birds_toggled();
                        eprintln!("birds: {}", if on { "on" } else { "off" });
                    }
                } else if text.eq_ignore_ascii_case("q") {
                    if let Some(show) = &mut self.show {
                        eprintln!("quality {}", show.quality_stepped().name());
                    }
                } else if text.eq_ignore_ascii_case("h") {
                    // a capital, which is the key with shift, is the drawing's own light again
                    if let Some(show) = &mut self.show {
                        match show.hour_stepped(text == "H") {
                            Some(hour) => eprintln!("the light of {hour}:00, by the sun"),
                            None => eprintln!("the drawing's own light"),
                        }
                    }
                } else if text.eq_ignore_ascii_case("v") {
                    // a capital, which is the key with shift, is high water again
                    if let Some(show) = &mut self.show {
                        let tide = show.tide_stepped(text == "V");
                        eprintln!(
                            "the tide {tide} hours after high water, {:.2} m below it",
                            crate::tide::fall(tide)
                        );
                    }
                } else if text.eq_ignore_ascii_case("d") {
                    // what the shader is given, in false colour; the legend is printed once as it is chosen
                    if let Some(show) = &mut self.show {
                        eprintln!("water debug view {}", show.debug_stepped().legend());
                    }
                } else if text.eq_ignore_ascii_case("f") {
                    if let Some(show) = &mut self.show {
                        eprintln!("depth of field {}", show.dof_stepped().name());
                    }
                } else if text.eq_ignore_ascii_case("o") {
                    if let Some(show) = &mut self.show {
                        let on = show.occlusion_toggled();
                        eprintln!("ambient occlusion {}", if on { "on" } else { "off" });
                    }
                } else if text.eq_ignore_ascii_case("r") {
                    // a reload of the shader's files on request
                    self.watches = watches();
                    for watch in &mut self.watches {
                        watch.forget();
                    }
                    self.look_watch.forget();
                    self.frame_look_watch.forget();
                } else if text == "0" {
                    if let Some(show) = &mut self.show {
                        show.look_at_start(&self.scenarios[self.index]);
                    }
                }
            }
            _ => {}
        }
    }
}

impl ApplicationHandler for Bench {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let opened = open_window(event_loop, "bench", LogicalSize::new(1280.0, 800.0));
        match opened {
            Ok(Window3d {
                window,
                surface,
                config,
                renderer,
            }) => {
                let scale = window.scale_factor();
                self.show = Some(Show::on(renderer, config.width, config.height, scale));
                self.window = Some(Surface {
                    window,
                    surface,
                    config,
                });
                self.load();
                eprintln!(
                    "keys: ] next scenario, [ previous, space pause, left and right step the time, up and down slower and faster, + - and , . the wind, W the living water, G the grass and its flowers (shift-G the ground's painting over its drawing), Q the quality (low, medium, high), H an hour later by the sun (shift-H the drawing's light), V the tide an hour later (shift-V high water), 0 the scenario's camera, R read the shader again, Esc quits; the camera as in the map's window: the left drag turns and tilts, the right or middle drag and two fingers move along the ground, Option and two fingers turn and tilt, the wheel and a pinch zoom, T between straight down and tilted, E a person standing under the pointer (the arrows then walk and turn, Shift runs, a drag looks round) and E again the map"
                );
            }
            Err(why) => {
                self.failure = Some(why);
                event_loop.exit();
            }
        }
        if self.failure.is_some() {
            event_loop.exit();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                let (Some(surface), Some(show)) = (&mut self.window, &mut self.show) else {
                    return;
                };
                surface.config.width = size.width.max(1);
                surface.config.height = size.height.max(1);
                surface
                    .surface
                    .configure(show.renderer.device(), &surface.config);
                show.resized(
                    surface.config.width,
                    surface.config.height,
                    surface.window.scale_factor(),
                );
            }
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::KeyboardInput { event, .. } => {
                let down = event.state == ElementState::Pressed;
                // walking, the arrows walk while they are held, so their going up counts as much as their
                // going down; looking at the map they are the clock's, which only hears them go down
                if let (Some(arrow), Some(show)) =
                    (camera_input::walk_arrow(&event.logical_key), &mut self.show)
                {
                    let screen = show.screen_mut();
                    if screen.walk_arrow(arrow, down, self.modifiers.shift_key()) {
                        return;
                    }
                }
                if down && !event.repeat {
                    self.key(&event.logical_key, event_loop);
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::CursorMoved { position, .. } => {
                let position = (position.x, position.y);
                let previous = std::mem::replace(&mut self.pointer, position);
                if let (Some(press), Some(show)) = (&mut self.press, &mut self.show) {
                    let screen = show.screen_mut();
                    let kind = press.moved(position, screen.click_slop());
                    camera_input::followed(screen, kind, previous, position);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    MouseButton::Left => gesture::Button::Left,
                    MouseButton::Middle => gesture::Button::Middle,
                    MouseButton::Right => gesture::Button::Right,
                    _ => return,
                };
                match state {
                    // the bench paints nothing, so no key makes a press a stroke or a pick, and no tool draws
                    ElementState::Pressed if self.press.is_none() => {
                        if let Some(show) = &mut self.show {
                            let keys = gesture::Keys::default();
                            self.press = Some(camera_input::pressed(
                                show.screen_mut(),
                                button,
                                keys,
                                self.pointer,
                                false,
                            ));
                        }
                    }
                    ElementState::Released => {
                        if let (Some(press), Some(show)) = (self.press, &mut self.show) {
                            if press.button() == button {
                                self.press = None;
                                camera_input::released(show.screen_mut(), press);
                            }
                        }
                    }
                    _ => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if let Some(show) = &mut self.show {
                    camera_input::scrolled(show.screen_mut(), delta, self.modifiers.alt_key());
                }
            }
            WindowEvent::PinchGesture { delta, phase, .. } => {
                if let Some(show) = &mut self.show {
                    camera_input::pinched(show.screen_mut(), delta, phase);
                }
            }
            WindowEvent::RotationGesture { delta, phase, .. } => {
                if let Some(show) = &mut self.show {
                    camera_input::rotated(show.screen_mut(), delta, phase);
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.failure.is_some() {
            event_loop.exit();
            return;
        }
        let now = Instant::now();
        self.clock = self.clock.advanced(now - self.last_tick);
        self.last_tick = now;
        if let Some(show) = &mut self.show {
            show.screen_mut().walk_on(now - self.started);
        }
        if now - self.last_poll >= POLL {
            self.last_poll = now;
            self.poll_shader();
            self.poll_look();
            self.poll_frame_look();
        }
        self.refresh_title();
        if let Some(surface) = &self.window {
            surface.window.request_redraw();
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(now + FRAME));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_runs_at_its_speed_and_not_when_paused() {
        let clock = Clock::new(1.0);
        assert_eq!(clock.advanced(Duration::from_millis(500)).seconds, 1.5);
        let fast = clock.sped(true);
        assert_eq!(fast.speed, 2.0);
        assert_eq!(fast.advanced(Duration::from_millis(500)).seconds, 2.0);
        let paused = clock.toggled();
        assert!(paused.paused);
        assert_eq!(paused.advanced(Duration::from_secs(5)).seconds, 1.0);
        assert!(!paused.toggled().paused);
    }

    #[test]
    fn a_step_is_a_quarter_of_a_second_pauses_and_never_goes_before_0() {
        let clock = Clock::new(0.1);
        let back = clock.stepped(false);
        assert_eq!(back.seconds, 0.0);
        assert!(back.paused);
        assert_eq!(clock.stepped(true).seconds, 0.35);
    }

    #[test]
    fn the_speed_is_kept_between_an_eighth_and_four_times() {
        let mut clock = Clock::new(0.0);
        for _ in 0..10 {
            clock = clock.sped(true);
        }
        assert_eq!(clock.speed, FASTEST);
        for _ in 0..10 {
            clock = clock.sped(false);
        }
        assert_eq!(clock.speed, SLOWEST);
    }

    #[test]
    fn the_title_says_where_the_bench_is_and_what_the_shader_did() {
        let scenario = crate::bench::scenario::parse(
            "sea",
            "shows: x\nscene: faked\narea: 0,0,1,1\nshape: pond radius=1 depth=1\ncamera: view=0,0,10\n",
        )
        .unwrap();
        let text = title(
            2,
            9,
            &scenario,
            "wind 4.0 m/s",
            Clock::new(1.5).toggled(),
            "shader reloaded in 12 ms",
        );
        assert_eq!(
            text,
            "bench 3/9 sea | wind 4.0 m/s | t = 1.50 s x1 paused | shader reloaded in 12 ms"
        );
    }
}
