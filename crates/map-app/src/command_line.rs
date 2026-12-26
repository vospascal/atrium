//! The command line, read into what to do. Nothing here opens a window or a
//! file, so every way of getting it wrong is tested.

use std::path::PathBuf;

use atrium_tiles::{Coast, Place, Start, TileKind, Way, WayKind};

use crate::camera;
use crate::debug_view::DebugView;
use crate::palette::Choice;
use crate::parallel;
use crate::requests::{coast_named, pair, MapSource, Paint, PictureRequest, ViewRequest};
use crate::weather::{
    weather_at as worked_out_at, Moment, Pins, Weather, A_USUAL_MAP, MOST_TOLD_SECONDS,
};
use crate::wind::Wind;

const USAGE: &str = "\
usage: atrium-map [--start <columns>x<rows> | --blank [<kind>]] [--coast dutch|chalk|cornish] [--seed <n>]
                   [--file <path.map>]
                   [--timings] [--threads <n>] [--no-water]
                   [--control <port|0>] [--read-root <dir>] [--write-root <dir>] [--sound]
                   [--sound-on headphones|5.1]
       atrium-map --sound-render <out.wav> --at <east>,<north> [--facing <degrees>] [--seconds <n>] [--hours <n>]
                   [--sound-on headphones|5.1]
                   [--only surf|wind|rain|wood|reeds|stream|gull|blackbird|robin|blue-tit|dunnock|frog|crickets]
                   [--bird '<species> at=<east>,<north> up=<metres> radius=<metres>']...
                  [--waves <metres>] [--start ...] [--coast ...] [--seed ...] [--file ...] [--wind ...]
                  [--weather ...] [--pin ...] [--weather-at ...]
       atrium-map mcp [--connect [<port>]] [--start ... | --blank ...] [--coast ...] [--seed <n>] [--file <path>]
                   [--read-root <dir>] [--write-root <dir>]       the tools over MCP on standard input and output
       atrium-map call <tool> '<json>' [--connect [<port>]] [map and root options as mcp]
                                                                 one tool from a shell, the result as JSON
       atrium-map --bench... (the shader bench: atrium-map --bench-help)
       atrium-map --picture <out.png> [--size <width>x<height>] [--scale <factor>]
                  [--view <east>,<north>,<metres across> | --walk <east>,<north>] [--tilt <degrees>] [--turn <degrees>]
                  [--pointer <east>,<north> [--placing]]
                  [--paint <row>,<column>=<kind or tool>]... [--choose <kind or tool>]
                  [--no-generated-path] [--way <kind>=<east>,<north>:<east>,<north>[:...]]... [--storm <days>]
                  [--unrefreshed | --patched] [--seams] [--time <seconds>] [--start ...] [--coast ...] [--seed ...]
                  [--file ...] [--timings] [--no-water] [--by-size on|off|<pixels>,...]
                  [--quality low|medium|high] [--no-ground-paint] [--no-plants] [--no-trees] [--no-timber] [--no-birds] [--no-animals] [--layer <name>] [--hour <0 to 24>] [--tide <hours>]
                  [--world-scale <0.5 to 1>]

  --start      the size of the start map, at least 20x16 (default 30x26)
  --coast      which coast the start map is: dutch (the default: an estuary with dunes and polders), chalk
               (downs cut off by white cliffs, with a bay, a landslip and a river's valley) or cornish
               (slate cliffs with heath over them, a headland, coves and a wooded tidal creek)
  --blank      begin from one tile of a kind (default pasture) at row 0, column 0, laid out with
               --seed, instead of a start map; there is then no share code in the title
  --seed       the seed of the start map and of the layout (default 1)
  --file       a map to read if the file exists, and where Cmd+S saves
  --timings    print how long each part of a refresh and of a detail drawing took; in the window also the
               frame rate every half second, a frame over 12 ms (its list and its recording; the rest is
               waiting for the display or the GPU) and an event that held the window's thread over 4 ms
  --threads    how many threads draw chunks side by side (default: the cores but one)
  --sound      with the window: hear the map, the sea, the wind and the rain where the listener is, on headphones or on
               what --sound-on says (the Y key turns it off and on). Off unless asked for: without it no sound device
               is opened
  --sound-on   what it is heard on: headphones (the default) or 5.1, five speakers and a subwoofer round one seat,
               where what the walker faces is at the front. Shift+Y goes to the other one in the window. With
               --sound-render the file has six channels: L, R, C, LFE, Ls, Rs
  --sound-render  no window and no sound device: play what is heard at --at, facing --facing (a compass bearing,
               default 0, north), to a WAV file for --sound-on, --seconds long (default 20, at most 600), with its
               sidecar; prints the beds and the levels of each channel. --waves sets the sea's significant wave height
               at the shore in metres, in place of what the wind raises. With --hours so many hours of the day go
               by in it from --weather-at on, and each hour's forecast is printed beside the level said and
               measured; --only plays one kind of bed or voice alone. --bird flies a bird over the place, as a
               bench scenario's `bird:` line does, `up` metres over the listener's ground (only the herring-gull
               has a voice); it comes and goes, so --seconds 60 or more
  --wind       the wind of the world, <speed in m/s at 10 m>,<degrees it comes from>, as 8,225 (default
               4,225: a light breeze from the south west). The sea, the swell and the ripples of every
               water are made from it. In the window the + and - keys step its speed along the Beaufort
               scale and the , and . keys turn it 22.5 degrees; the title says it.
  --weather    the weather, <cloud cover from 0 to 1>[,<rain mm an hour>[,<wetness from 0 to 1>]], as
               0.4 or 1,4 (default 0, a clear sky; the land is as wet as the rain makes it, or as said).
               Clouds drift with the wind and cast shadows; rain falls, rings the water and darkens the
               land, and needs at least a broken sky. In the window the K key steps the cover: clear, few,
               scattered, broken, overcast (shift goes back).
  --pin        any value of the weather held, <name>=<value>[,...], as temperature=9,humidity=1: wind_speed,
               wind_from, gustiness, cloud_cover, cloud_base, cloud_heaped, rain, showery, temperature, humidity,
               visibility, fog_depth, dew, wetness, and thunder (0 to 1: a thunderstorm with its own cloud, rain
               and lightning, over the map unless storm_front says how many metres off). In the window what is not held by --wind, --weather or
               --pin follows the map's own weather, which goes on with the day's clock; X lets go of all of it
  --weather-at the weather worked out for a time, <seed>,<day from 0>,<hour>, as 7,3,14.5, lit by the sun of that
               hour. Without it a picture has a clear dry day and the window begins on the first day of its
               map's seed, a calm and fair one
  --forecast   print the weather of so many days (1 to 60) an hour a line, for --seed from its first day or from
               --weather-at on, with what is held; no window
  --lightning  print a thunderstorm's flashes of so many seconds (1 to 3600) from --time on, each with where it is
               and when its thunder comes to the middle of --view or to --walk; with --pin thunder=1 or
               --weather-at, no window
  --control    open the control channel on 127.0.0.1:<port> (0 picks a free port, printed and written to
               <write root>/control-port), off unless given: the tools (view, screenshot, probe, pointer,
               world, map, paint, undo, spawn) driven from outside while the window is open; see `atrium-map mcp`
  --read-root, --write-root   the only folders the tools may read and write (default: the repository,
               and target/map-app/mcp under it)
  --no-water   start with the drawing's own water, without the living water painted over it (the
               W key turns it on and off; it moves for as long as some is in sight)
  --debug      with --picture: what the water shows in place of the look, in false colour: depth, flow,
               kind, sea, wetness, filled, shelter, slope, phase or near, or of a pass over the frame: circle
               (the depth of field's circle of confusion) or occlusion (the ambient occlusion alone) (the D key steps
               through them in the window and the bench)
  --dof        with --picture: the depth of field, off (the default), mild or tilt (a strong tilt-shift): it is none
               from straight above or with the whole map in view (the F key steps through them in the window and the
               bench)
  --ao         with --picture: the mild ambient occlusion, on (the default) or off (the O key in the window and the
               bench)
  --by-size    with --picture: what is drawn of a thing by its size on the screen, on (the default), off
               (everything in full) or numbers of pixels: thing,line,curve, or those and the shaders'
               detail_from,detail_full, or those and plant (a tuft is one triangle under that tall), or those and
               leaves (a tree seen near has fewer leaves under that wide; the L key in the window); numbers left
               out are those of --quality if it comes before, else low's
  --quality    with --picture: how far out the cheaper far forms of the grass (one triangle) and the trees
               (fewer, larger leaves) begin: low (the default, as the window starts) from furthest out, medium
               from half as far, high never (the Q key steps through them in the window)
  --no-ground-paint  with --picture: the generator's drawing as it is, with nothing painted over the ground (Shift+G)
  --no-plants  with --picture: without the grass and its flowers on the ground
  --no-trees   with --picture: without the trees and their shadows
  --no-animals with --picture: without the sheep, cows, ducks, swans and geese (the A key in the window)
  --no-timber  with --picture: without the fences, gates, stiles and bridges (the J key)
  --no-birds   with --picture: without the birds that come into the view while the map is seen from afar (the B
               key in the window)
  --layer      with --picture: what the map shows, as the layers' button in the window's bottom left picks it:
               look (everything), ground (the painted ground, without the living water and what stands on it),
               drawing (the generator's drawing as it is: flat colours, contour lines and their heights), or a
               debug view by its name (as --debug)
  --hour       with --picture: the hour of the day the light is the sun's of, local solar time (12 is
               the sun due south); without it the light is the drawing's own
  --tide       with --picture: the tide, in hours after high water (0, the drawing's sea, up to 12.42); at
               6.21 the sea is at low water, 1.4 m lower, and the bed it uncovers is wet sand
  --world-scale with --picture: the share of the pixels each way the world is drawn at and then stretched
               over the picture, the controls sharp (the window's R steps it); default 1, all of them
  --time       with --picture: the living water's time in seconds (default 0)
  --picture    draw one frame offscreen to a PNG instead of opening a window
  --size       the picture's size in pixels, the palette included (default 1440x900)
  --scale      the screen's scale factor the picture is drawn for (default 1)
  --view       the point the camera looks at, in metres east and north, and how many metres of
               ground are across the map area at that point
  --walk       in place of --view: a person standing at a point, in metres east and north, the eyes
               1.9 m above the ground there
  --tilt       the camera's angle: 0 looks straight down (the old top view), at most 70; walking 90
               is level and 120 the most up (default 50, as the window starts; walking 85)
  --turn       the camera's turn round the vertical in degrees: 0 looks north, 90 east (default 0)
  --pointer    where the pointer is, as a point of the ground, for the spot under it
  --placing    with --pointer: the person's circle lies there, as while their button places them
  --paint      before drawing, apply a kind or a tool (raise, lower, level, erase) to a tile
  --no-generated-path  with --picture: erase the path the generator makes (after the paints, before the ways)
  --way        with --picture: draw a path after the paints, as the `way` tool does: a kind (footpath, 1.4 m wide,
               or track, 3 m) and its points, each east,north in metres and joined by `:`, as in
               --way footpath=12.3,-30.5:18.2,-34.0:25,-40; refused where it goes into a lake, a pond or
               the sea or off the map. It crosses a ditch, a canal or a stream on a bridge and a fence or a
               hedge through a gate. Any number of --way, drawn in order
  --storm      with --picture: say it is this many days since a storm (a whole number), after the ways, as the
               `storm` tool does (the S key in the window steps it): the bar and the muis of a sandy beach follow it.
               Up to two days: the bar lies further out and lower with few, wide muis; five to fourteen: the beach as
               the generator makes it, which is what a map that says nothing has; six weeks and more: the bar has
               welded onto the beach and most muis are filled in. A map file says it in a line, `storm 5`
  --choose     the chosen row of the palette (default pasture)
  --unrefreshed  with --paint: draw the flat hexagons over the old blueprint, as at the
               moment of the click, instead of the blueprint laid out again
  --patched    with --paint: after the paints, draw only the pieces whose fingerprint changed, as the
               window does after an edit, then draw every chunk again from its piece and say how
               the page differs from that (it should not)
  --seams      (with --tilt 0) also draw the frame with the page in one piece (the generator's whole drawing)
               instead of the chunks, and say how far the two frames differ and where, which is
               the chunks' seams and the gutter; at a close view, the same for the chunks' detail

controls (Pascal's own choice, 2026-12-10; not tried by hand yet):
  left button   drag turns (sideways) and tilts (up and down) the camera round the point looked at
                at the middle of the map; a click (a press that moves no more than 4 logical px) applies
                the chosen kind or tool to the place under the pointer when the button comes up
  palette       a click on a row chooses it; a click on the chosen row chooses none, and then a click
                or a stroke on the map changes nothing and no tile lights up, until a row is chosen
  Shift + left  a stroke: applies the choice to every tile the pointer passes while the button is down
  Alt + left    takes the kind of the tile under the pointer as the choice
  middle, right drag  moves along the ground: the ground under the pointer stays under it
  wheel         zooms about the point looked at; pinch on a trackpad too
  + and - in the bottom right corner  a click steps the zoom, half or twice the ground across; the line
                under them says how many metres of ground it is long, at the point looked at
  trackpad      two fingers move along the ground; with Option they turn and tilt; rotating turns
  T             top view and 50 degrees, looking at the same point
  W             the living water on and off
  G             the grass and its flowers on and off
  B             the birds that come into the window while the map is seen from afar on and off
  N             a bird comes now, in the middle of the view: a gull, buzzard, crow and stork in turn (the spawn
                tool)
  H             the day's clock to the next whole hour, the sun and the tide together (from noon);
                shift-H the drawing's own light
  T             the day's clock runs or stands (the panel at the top); shift-T its next speed
  V             the tide an hour later, from high water to low water and back; shift-V high water
  S             the days since a storm one step on (nothing said, 1, 28, 56 days), shift-S nothing said again: an
                edit of the map, which the bar and the muis of a sandy beach follow (the storm tool)
  M             another start map: the next seed, shift-M the one before (not under 1); C: the next coast.
                Not where the map has changes of its own: the title says so (the start tool, with discard)
  K, J          K holds the cloud cover at the next of clear, few, scattered, broken and overcast (shift the one
                before); X lets go of all that is held of the weather, which then follows the day again
  L             what is drawn by its size on the screen, and everything in full, to compare
  Q             the quality: low (as the window starts), medium, high
  U             vsync off and on: off, the window draws as fast as it can and the stats panel's frames a
                second are what a frame costs
  R             the share of the pixels the world is drawn at: 1.5 a point on a retina screen (as the window
                starts), one a point, every pixel; the palette and the panels stay sharp
  I             the stats panel: frames, the processor's and the GPU's time, what is drawn and held;
                shift-I measures what each part of the frame costs (the window stands a second or two)
  0             the whole map in view again, from the tilt and turn the camera has (the button over the + and -)
  the person    the top button of the stack: a circle follows the pointer over the ground, and a click there (or
                letting the button go there) stands a person on it; Escape or the button again does not
  E             a person standing on the ground under the pointer at once, or back to the map
  arrows        walking: up and down walk, left and right turn, with Shift held run; a drag looks round, the
                wheel and a pinch walk, two fingers walk as the ground is pulled, T is the map again
  P             a snapshot: a picture of the window, its camera, wind and time, written under the write
                root, and the command that draws it again printed
  Cmd+Z, Cmd+Shift+Z, Cmd+S  undo, redo, save (with --file)";

/// The most days `--forecast` prints.
const MOST_FORECAST_DAYS: u32 = 60;

/// The columns and rows of the start map when none are asked for.
pub(crate) const DEFAULT_START: (usize, usize) = (30, 26);

/// The control channel and the folders the tools are held to, which the window takes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ControlOptions {
    /// `--control`: the port to listen on (0 for any free one); none leaves the channel off.
    pub port: Option<u16>,
    pub read_root: Option<PathBuf>,
    pub write_root: Option<PathBuf>,
}

#[derive(Debug, PartialEq)]
pub enum Command {
    Window {
        source: MapSource,
        timings: bool,
        threads: usize,
        living_water: bool,
        /// The time the weather begins at, or the map's own first day; and what of it is held.
        weather_at: Option<Moment>,
        pins: Pins,
        control: ControlOptions,
        /// `--sound`: the map is heard. Off unless asked for.
        sound: bool,
        /// `--sound-on`: what on, once it is.
        sound_on: crate::sound::Output,
    },
    /// `--sound-render`: what is heard at a point, to a file, with no window and no device.
    SoundRender {
        source: MapSource,
        pins: Pins,
        weather_at: Option<Moment>,
        birds: Vec<crate::birds::Bird>,
        request: crate::sound::RenderRequest,
    },
    /// `mcp` and `call`: the tools of `control/`.
    Remote(crate::control::command::Remote),
    Picture {
        source: MapSource,
        picture: Box<PictureRequest>,
        timings: bool,
        threads: usize,
    },
    /// `--forecast`: the weather's hours from a time on, as text.
    Forecast { from: Moment, days: u32, pins: Pins },
    /// `--lightning`: a thunderstorm's flashes of `span` seconds of the world's time after `seconds`, as text.
    Lightning {
        seed: u64,
        weather: Weather,
        seconds: f64,
        span: f64,
        listener: Option<[f64; 2]>,
    },
    /// The shader bench (`bench/`).
    Bench(crate::bench::command::Command),
}

pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut arguments = arguments.into_iter().peekable();
    if crate::bench::command::is_bench(arguments.peek().map(String::as_str)) {
        return crate::bench::command::parse(arguments).map(Command::Bench);
    }
    if crate::control::command::is_remote(arguments.peek().map(String::as_str)) {
        return crate::control::command::parse(arguments).map(Command::Remote);
    }
    let mut start = DEFAULT_START;
    let mut coast = Coast::default();
    let mut seed = 1;
    let mut file = None;
    let mut timings = false;
    let mut output = None;
    let mut size = (1440, 900);
    let mut scale_factor = 1.0;
    let mut view = None;
    let mut tilt = None;
    let mut turn = None;
    let mut pointer = None;
    let mut placing = false;
    let mut blank = None;
    let mut start_given = false;
    let mut paints = Vec::new();
    let mut ways = Vec::new();
    let mut generated_path = true;
    let mut days_since_storm = None;
    let mut choice = Choice::Kind(atrium_tiles::TileKind::Pasture);
    let mut unrefreshed = false;
    let mut patched = false;
    let mut seams = false;
    let mut seconds = 0.0;
    let mut living_water = true;
    let mut weather_at = None;
    let mut pins = Pins::default();
    let mut forecast_days = None;
    let mut lightning_span = None;
    let mut debug = DebugView::Off;
    let mut passes = crate::passes::Passes::START;
    let mut steps = crate::by_size::Steps::default();
    let mut ground_paint = true;
    let mut plants = true;
    let mut trees = true;
    let mut timber = true;
    let mut birds = true;
    let mut animals = true;
    let mut hour = None;
    let mut tide = 0.0;
    let mut world_scale = 1.0;
    let mut threads = parallel::default_threads();
    let mut picture_option_seen = None;
    let mut control = ControlOptions::default();
    let mut window_option_seen = None;
    let mut sound = false;
    let mut sound_render = None;
    let mut sound_option_seen = None;
    let mut sound_seconds = 20.0;
    let mut sound_at = None;
    let mut sound_hours = 0;
    let mut sound_only = None;
    let mut sound_on = None;
    let mut sound_birds = Vec::new();
    let mut sound_facing = 0.0;
    let mut wave_height = None;

    while let Some(argument) = arguments.next() {
        let mut value = |name: &str| {
            arguments
                .next()
                .ok_or_else(|| format!("{name} needs a value\n\n{USAGE}"))
        };
        match argument.as_str() {
            "--start" => {
                start_given = true;
                start = pair(&value("--start")?, 'x', "--start", "<columns>x<rows>")?;
            }
            "--coast" => coast = coast_named(&value("--coast")?)?,
            "--blank" => {
                // the kind is optional: a word that is not an option is the kind
                let kind = match arguments.next_if(|next| !next.starts_with("--")) {
                    None => TileKind::Pasture,
                    Some(name) => match Choice::from_label(&name) {
                        Some(Choice::Kind(kind)) => kind,
                        _ => return Err(format!("--blank: `{name}` is not a kind of tile")),
                    },
                };
                blank = Some(kind);
            }
            "--seed" => {
                let text = value("--seed")?;
                seed = text
                    .parse()
                    .map_err(|_| format!("--seed wants a whole number, not `{text}`"))?;
            }
            "--file" => file = Some(PathBuf::from(value("--file")?)),
            "--timings" => timings = true,
            "--threads" => {
                let text = value("--threads")?;
                threads = text
                    .parse::<usize>()
                    .ok()
                    .filter(|threads| *threads >= 1)
                    .ok_or_else(|| {
                        format!("--threads wants a whole number from 1, not `{text}`")
                    })?;
            }
            "--picture" => output = Some(PathBuf::from(value("--picture")?)),
            "--size" => {
                picture_option_seen = Some("--size");
                size = pair(&value("--size")?, 'x', "--size", "<width>x<height>")?;
            }
            "--scale" => {
                picture_option_seen = Some("--scale");
                let text = value("--scale")?;
                scale_factor = text
                    .parse::<f64>()
                    .ok()
                    .filter(|factor| *factor >= 0.5 && *factor <= 4.0)
                    .ok_or_else(|| format!("--scale wants a number from 0.5 to 4, not `{text}`"))?;
            }
            "--view" => {
                picture_option_seen = Some("--view");
                view = Some(view_request(&value("--view")?)?);
            }
            "--walk" => {
                picture_option_seen = Some("--walk");
                let (east, north) = pair(&value("--walk")?, ',', "--walk", "<east>,<north>")?;
                view = Some(ViewRequest {
                    east,
                    north,
                    metres_across: 1.0,
                    walking: true,
                });
            }
            "--tilt" => {
                picture_option_seen = Some("--tilt");
                let text = value("--tilt")?;
                tilt = Some(
                    text.parse::<f64>()
                        .ok()
                        .filter(|degrees| (0.0..=camera::MOST_WALK_TILT_DEGREES).contains(degrees))
                        .ok_or_else(|| {
                            format!(
                                "--tilt wants degrees from 0 to {} ({} walking), not `{text}`",
                                camera::MOST_TILT_DEGREES,
                                camera::MOST_WALK_TILT_DEGREES
                            )
                        })?,
                );
            }
            "--turn" => {
                picture_option_seen = Some("--turn");
                let text = value("--turn")?;
                turn = Some(
                    text.parse::<f64>()
                        .ok()
                        .filter(|degrees| degrees.is_finite())
                        .ok_or_else(|| format!("--turn wants degrees, not `{text}`"))?,
                );
            }
            "--placing" => {
                picture_option_seen = Some("--placing");
                placing = true;
            }
            "--pointer" => {
                picture_option_seen = Some("--pointer");
                pointer = Some(pair(
                    &value("--pointer")?,
                    ',',
                    "--pointer",
                    "<east>,<north>",
                )?);
            }
            "--paint" => {
                picture_option_seen = Some("--paint");
                paints.push(paint(&value("--paint")?)?);
            }
            "--way" => {
                picture_option_seen = Some("--way");
                ways.push(way(&value("--way")?)?);
            }
            "--no-generated-path" => {
                picture_option_seen = Some("--no-generated-path");
                generated_path = false;
            }
            "--storm" => {
                picture_option_seen = Some("--storm");
                let text = value("--storm")?;
                days_since_storm = Some(text.parse::<u32>().map_err(|_| {
                    format!(
                        "--storm wants a whole number of days since a storm, as 5, not `{text}`"
                    )
                })?);
            }
            "--choose" => {
                picture_option_seen = Some("--choose");
                let name = value("--choose")?;
                choice = Choice::from_label(&name)
                    .ok_or_else(|| format!("--choose: `{name}` is not a kind or a tool"))?;
            }
            "--unrefreshed" => {
                picture_option_seen = Some("--unrefreshed");
                unrefreshed = true;
            }
            "--patched" => {
                picture_option_seen = Some("--patched");
                patched = true;
            }
            "--seams" => {
                picture_option_seen = Some("--seams");
                seams = true;
            }
            "--control" => {
                window_option_seen = Some("--control");
                let text = value("--control")?;
                control.port = Some(text.parse::<u16>().map_err(|_| {
                    format!("--control wants a port from 0 to 65535 (0 for any), not `{text}`")
                })?);
            }
            "--read-root" => {
                window_option_seen = Some("--read-root");
                control.read_root = Some(PathBuf::from(value("--read-root")?));
            }
            "--write-root" => {
                window_option_seen = Some("--write-root");
                control.write_root = Some(PathBuf::from(value("--write-root")?));
            }
            "--sound" => {
                window_option_seen = Some("--sound");
                sound = true;
            }
            "--sound-on" => {
                let text = value("--sound-on")?;
                sound_on = Some(crate::sound::Output::named(&text).ok_or_else(|| {
                    format!(
                        "--sound-on wants {}, not `{text}`",
                        crate::sound::Output::names().join(" or ")
                    )
                })?);
            }
            "--sound-render" => sound_render = Some(PathBuf::from(value("--sound-render")?)),
            "--seconds" => {
                sound_option_seen = Some("--seconds");
                let text = value("--seconds")?;
                sound_seconds = text
                    .parse::<f64>()
                    .ok()
                    .filter(|seconds| {
                        *seconds > 0.0 && *seconds <= crate::sound::MOST_RENDER_SECONDS
                    })
                    .ok_or_else(|| {
                        format!(
                            "--seconds wants more than 0 and at most {}, not `{text}`",
                            crate::sound::MOST_RENDER_SECONDS
                        )
                    })?;
            }
            "--hours" => {
                sound_option_seen = Some("--hours");
                let text = value("--hours")?;
                sound_hours = text
                    .parse::<u32>()
                    .ok()
                    .filter(|hours| (1..=crate::sound::MOST_RENDER_HOURS).contains(hours))
                    .ok_or_else(|| {
                        format!(
                            "--hours wants whole hours from 1 to {}, not `{text}`",
                            crate::sound::MOST_RENDER_HOURS
                        )
                    })?;
            }
            "--only" => {
                sound_option_seen = Some("--only");
                let text = value("--only")?;
                sound_only = Some(crate::sound::Kind::named(&text).ok_or_else(|| {
                    format!(
                        "--only wants one of {}, not `{text}`",
                        crate::sound::Kind::names().join(", ")
                    )
                })?);
            }
            "--bird" => {
                sound_option_seen = Some("--bird");
                sound_birds.push(crate::birds::Bird::parse(&value("--bird")?)?);
            }
            "--at" => {
                sound_option_seen = Some("--at");
                sound_at = Some(pair(&value("--at")?, ',', "--at", "<east>,<north>")?);
            }
            "--facing" => {
                sound_option_seen = Some("--facing");
                let text = value("--facing")?;
                sound_facing = text
                    .parse::<f64>()
                    .ok()
                    .filter(|degrees| degrees.is_finite())
                    .ok_or_else(|| format!("--facing wants degrees, not `{text}`"))?;
            }
            "--waves" => {
                sound_option_seen = Some("--waves");
                let text = value("--waves")?;
                wave_height = Some(
                    text.parse::<f64>()
                        .ok()
                        .filter(|metres| (0.0..=10.0).contains(metres))
                        .ok_or_else(|| {
                            format!("--waves wants metres from 0 to 10, not `{text}`")
                        })?,
                );
            }
            "--no-water" => living_water = false,
            "--wind" => pins = pins.with_wind(Wind::parse(&value("--wind")?)?),
            "--weather" => pins = pins.under(&Pins::parse_sky(&value("--weather")?)?),
            "--pin" => pins = pins.under(&Pins::parse(&value("--pin")?)?),
            "--weather-at" => weather_at = Some(Moment::parse(&value("--weather-at")?)?),
            "--forecast" => {
                let text = value("--forecast")?;
                forecast_days = Some(
                    text.parse::<u32>()
                        .ok()
                        .filter(|days| (1..=MOST_FORECAST_DAYS).contains(days))
                        .ok_or_else(|| {
                            format!(
                                "--forecast wants a number of days from 1 to {MOST_FORECAST_DAYS}, not `{text}`"
                            )
                        })?,
                );
            }
            "--lightning" => {
                let text = value("--lightning")?;
                lightning_span = Some(
                    text.parse::<f64>()
                        .ok()
                        .filter(|span| (1.0..=MOST_TOLD_SECONDS).contains(span))
                        .ok_or_else(|| {
                            format!(
                                "--lightning wants seconds from 1 to {MOST_TOLD_SECONDS}, not `{text}`"
                            )
                        })?,
                );
            }
            "--debug" => {
                picture_option_seen = Some("--debug");
                let text = value("--debug")?;
                debug = DebugView::from_name(&text).ok_or_else(|| {
                    format!("--debug is one of {}, not `{text}`", DebugView::names())
                })?;
            }
            "--dof" => {
                picture_option_seen = Some("--dof");
                let text = value("--dof")?;
                passes.dof = crate::passes::DepthOfField::from_name(&text).ok_or_else(|| {
                    format!(
                        "--dof is one of {}, not `{text}`",
                        crate::passes::DepthOfField::names()
                    )
                })?;
            }
            "--ao" => {
                picture_option_seen = Some("--ao");
                passes.occlusion = match value("--ao")?.as_str() {
                    "on" => true,
                    "off" => false,
                    text => return Err(format!("--ao is on or off, not `{text}`")),
                };
            }
            "--no-plants" => {
                picture_option_seen = Some("--no-plants");
                plants = false;
            }
            "--no-trees" => {
                picture_option_seen = Some("--no-trees");
                trees = false;
            }
            "--no-ground-paint" => {
                picture_option_seen = Some("--no-ground-paint");
                ground_paint = false;
            }
            "--no-timber" => {
                picture_option_seen = Some("--no-timber");
                timber = false;
            }
            "--no-birds" => {
                picture_option_seen = Some("--no-birds");
                birds = false;
            }
            "--no-animals" => {
                picture_option_seen = Some("--no-animals");
                animals = false;
            }
            "--layer" => {
                picture_option_seen = Some("--layer");
                let name = value("--layer")?;
                let change = crate::layers::Layer::from_name(&name)
                    .ok_or_else(|| {
                        format!(
                            "--layer is one of {}, not `{name}`",
                            crate::layers::Layer::names()
                        )
                    })?
                    .change();
                living_water = change.living_water.unwrap_or(living_water);
                ground_paint = change.ground_paint.unwrap_or(ground_paint);
                plants = change.plants.unwrap_or(plants);
                trees = change.trees.unwrap_or(trees);
                timber = change.timber.unwrap_or(timber);
                birds = change.birds.unwrap_or(birds);
                animals = change.animals.unwrap_or(animals);
                passes.occlusion = change.ao.unwrap_or(passes.occlusion);
                debug = change.debug.unwrap_or(debug);
            }
            "--hour" => {
                picture_option_seen = Some("--hour");
                let text = value("--hour")?;
                let asked: f64 = text
                    .parse()
                    .map_err(|_| format!("--hour is a number from 0 up to 24, not `{text}`"))?;
                if let Some(why) = crate::sun::refusal(asked) {
                    return Err(format!("--hour: {why}"));
                }
                hour = Some(asked);
            }
            "--tide" => {
                picture_option_seen = Some("--tide");
                let text = value("--tide")?;
                let asked: f64 = text.parse().map_err(|_| {
                    format!("--tide is a number of hours after high water, not `{text}`")
                })?;
                if let Some(why) = crate::tide::refusal(asked) {
                    return Err(format!("--tide: {why}"));
                }
                tide = asked;
            }
            "--world-scale" => {
                picture_option_seen = Some("--world-scale");
                let text = value("--world-scale")?;
                world_scale = text
                    .parse::<f64>()
                    .ok()
                    .filter(|scale| (crate::scene::WORLD_SCALE_LEAST..=1.0).contains(scale))
                    .ok_or_else(|| {
                        format!(
                            "--world-scale is a share from {} up to 1, not `{text}`",
                            crate::scene::WORLD_SCALE_LEAST
                        )
                    })?;
            }
            "--quality" => {
                picture_option_seen = Some("--quality");
                let name = value("--quality")?;
                steps = crate::by_size::Quality::from_name(&name)
                    .ok_or_else(|| {
                        format!(
                            "--quality is one of {}, not `{name}`",
                            crate::by_size::Quality::names()
                        )
                    })?
                    .steps();
            }
            "--by-size" => {
                picture_option_seen = Some("--by-size");
                steps = match value("--by-size")?.as_str() {
                    "on" => crate::by_size::Steps::USUAL,
                    "off" => crate::by_size::Steps::ALL_IN_FULL,
                    text => {
                        let pixels: Vec<f64> = text
                            .split(',')
                            .map(|number| number.parse().unwrap_or(f64::NAN))
                            .collect();
                        // what is left out is the quality's, or low's
                        let usual = steps;
                        let steps = match *pixels.as_slice() {
                            [thing, line, curve] => crate::by_size::Steps {
                                thing,
                                line,
                                curve,
                                ..usual
                            },
                            [thing, line, curve, detail_from, detail_full] => crate::by_size::Steps {
                                thing,
                                line,
                                curve,
                                detail_from,
                                detail_full,
                                ..usual
                            },
                            [thing, line, curve, detail_from, detail_full, plant] => crate::by_size::Steps {
                                thing,
                                line,
                                curve,
                                plant,
                                detail_from,
                                detail_full,
                                ..usual
                            },
                            [thing, line, curve, detail_from, detail_full, plant, leaves] => crate::by_size::Steps {
                                thing,
                                line,
                                curve,
                                plant,
                                leaves,
                                detail_from,
                                detail_full,
                            },
                            _ => {
                                return Err(format!(
                                    "--by-size is on, off or numbers of pixels (thing,line,curve; those and detail_from,detail_full; those and plant; or those and leaves), not `{text}`"
                                ))
                            }
                        };
                        if let Some(why) = steps.refusal() {
                            return Err(format!("--by-size: {why}"));
                        }
                        steps
                    }
                };
            }
            "--time" => {
                picture_option_seen = Some("--time");
                let text = value("--time")?;
                seconds = text
                    .parse::<f64>()
                    .ok()
                    .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
                    .ok_or_else(|| format!("--time wants seconds from 0, not `{text}`"))?;
            }
            "--help" | "-h" => return Err(USAGE.into()),
            other => return Err(format!("unknown argument `{other}`\n\n{USAGE}")),
        }
    }

    if blank.is_some() && start_given {
        return Err(format!(
            "--blank and --start exclude each other: a map begins from one tile or from a start map\n\n{USAGE}"
        ));
    }
    let source = MapSource {
        start: Start::new(start.0, start.1)
            .map_err(|why| why.to_string())?
            .with_coast(coast),
        start_size: start,
        seed,
        file,
        blank,
    };
    if unrefreshed && patched {
        return Err(format!(
            "--unrefreshed and --patched exclude each other\n\n{USAGE}"
        ));
    }
    if let (Some(_), Some(option)) = (&output, window_option_seen) {
        return Err(format!(
            "{option} goes with the window, not with --picture\n\n{USAGE}"
        ));
    }
    if placing && pointer.is_none() {
        return Err("--placing wants --pointer, the point the circle lies at".into());
    }
    let walking = view.as_ref().is_some_and(|view| view.walking);
    if let Some(degrees) = tilt.filter(|degrees| !walking && *degrees > camera::MOST_TILT_DEGREES) {
        return Err(format!(
            "--tilt goes past {} only with --walk, not {degrees}",
            camera::MOST_TILT_DEGREES
        ));
    }
    if weather_at.is_some() && hour.is_some() {
        return Err(format!(
            "--weather-at says the hour, --hour says it again\n\n{USAGE}"
        ));
    }
    if let Some(wav) = sound_render {
        if let Some(option) = picture_option_seen
            .or(window_option_seen)
            .or(output.is_some().then_some("--picture"))
        {
            return Err(format!(
                "{option} does not go with --sound-render\n\n{USAGE}"
            ));
        }
        let at =
            sound_at.ok_or("--sound-render wants --at <east>,<north>, where the listener is")?;
        return Ok(Command::SoundRender {
            source,
            pins,
            weather_at,
            birds: sound_birds,
            request: crate::sound::RenderRequest {
                wav,
                seconds: sound_seconds,
                hours: sound_hours,
                only: sound_only,
                output: sound_on.unwrap_or_default(),
                at,
                facing_degrees: sound_facing,
                wave_height,
            },
        });
    }
    if let Some(option) = sound_option_seen {
        return Err(format!("{option} goes with --sound-render\n\n{USAGE}"));
    }
    if sound_on.is_some() && output.is_some() {
        return Err(format!(
            "--sound-on goes with the window or --sound-render\n\n{USAGE}"
        ));
    }
    if let Some(days) = forecast_days {
        let from = weather_at.unwrap_or(Moment {
            hour: 0.0,
            ..Moment::start_of(source.seed)
        });
        return match output {
            Some(_) => Err(format!("--forecast is text, not a picture\n\n{USAGE}")),
            None => Ok(Command::Forecast { from, days, pins }),
        };
    }
    if let Some(span) = lightning_span {
        if output.is_some() {
            return Err(format!("--lightning is text, not a picture\n\n{USAGE}"));
        }
        return Ok(Command::Lightning {
            seed: weather_at.map_or(source.seed, |moment| moment.seed),
            weather: weather_at.map_or_else(
                || pins.still(),
                |moment| worked_out_at(moment, &pins, A_USUAL_MAP),
            ),
            seconds,
            span,
            listener: view.map(|view: ViewRequest| [view.east, view.north]),
        });
    }
    match output {
        Some(output) => Ok(Command::Picture {
            source,
            picture: Box::new(PictureRequest {
                output,
                width: size.0,
                height: size.1,
                scale_factor,
                view,
                tilt,
                turn,
                pointer,
                placing,
                paints,
                ways,
                generated_path,
                days_since_storm,
                choice,
                unrefreshed,
                patched,
                seams,
                seconds,
                living_water,
                weather_at,
                pins,
                debug,
                passes,
                steps,
                ground_paint,
                plants,
                trees,
                timber,
                birds,
                animals,
                hour: hour.or(weather_at.map(|moment| moment.hour)),
                tide,
                world_scale,
            }),
            timings,
            threads,
        }),
        None => match picture_option_seen {
            Some(option) => Err(format!("{option} goes with --picture\n\n{USAGE}")),
            None => Ok(Command::Window {
                source,
                timings,
                threads,
                living_water,
                weather_at,
                pins,
                control,
                sound,
                sound_on: sound_on.unwrap_or_default(),
            }),
        },
    }
}

fn view_request(text: &str) -> Result<ViewRequest, String> {
    let wrong =
        || format!("--view wants <centre east>,<centre north>,<metres across>, not `{text}`");
    let numbers: Vec<f64> = text
        .split(',')
        .map(|number| number.trim().parse::<f64>().map_err(|_| wrong()))
        .collect::<Result<_, _>>()?;
    match numbers[..] {
        [east, north, metres_across] if metres_across > 0.0 => Ok(ViewRequest {
            east,
            north,
            metres_across,
            walking: false,
        }),
        _ => Err(wrong()),
    }
}

fn paint(text: &str) -> Result<Paint, String> {
    let wrong = || format!("--paint wants <row>,<column>=<kind or tool>, not `{text}`");
    let (place, name) = text.split_once('=').ok_or_else(wrong)?;
    let (row, column): (i32, i32) = pair(place, ',', "--paint", "<row>,<column>=<kind or tool>")?;
    let choice = Choice::from_label(name.trim())
        .ok_or_else(|| format!("--paint: `{}` is not a kind or a tool", name.trim()))?;
    Ok(Paint {
        place: Place::new(row, column),
        choice,
    })
}

/// `--way`: a kind, then its points east,north joined by colons.
fn way(text: &str) -> Result<Way, String> {
    let wrong = || {
        format!("--way wants <kind>=<east>,<north>:<east>,<north>[:...], as in footpath=12.3,-30.5:18.2,-34.0, not `{text}`")
    };
    let (name, points) = text.split_once('=').ok_or_else(wrong)?;
    let kind = WayKind::from_name(name.trim()).ok_or_else(|| {
        format!(
            "--way: `{}` is not a kind of way: footpath or track",
            name.trim()
        )
    })?;
    let points: Vec<(f64, f64)> = points
        .split(':')
        .map(|point| pair(point, ',', "--way", "<east>,<north>").map_err(|_| wrong()))
        .collect::<Result<_, _>>()?;
    Way::new(kind, &points).map_err(|why| format!("--way: {why}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::Quantity;
    use atrium_tiles::TileKind;

    fn parse_words(words: &[&str]) -> Result<Command, String> {
        parse(words.iter().map(|word| word.to_string()))
    }

    #[test]
    fn the_water_lives_unless_asked_not_to_and_the_time_is_for_pictures() {
        let Ok(Command::Window { living_water, .. }) = parse_words(&["--no-water"]) else {
            panic!("a window");
        };
        assert!(!living_water);
        let Ok(Command::Picture { picture, .. }) =
            parse_words(&["--picture", "a.png", "--time", "1.5"])
        else {
            panic!("a picture");
        };
        assert_eq!((picture.seconds, picture.living_water), (1.5, true));
        let Ok(Command::Picture { picture, .. }) =
            parse_words(&["--picture", "a.png", "--no-water"])
        else {
            panic!("a picture");
        };
        assert!(!picture.living_water);
        assert!(
            parse_words(&["--time", "1"]).is_err(),
            "--time is for pictures"
        );
        assert!(parse_words(&["--picture", "a.png", "--time", "-1"]).is_err());
        assert!(parse_words(&["--picture", "a.png", "--time", "soon"]).is_err());
    }

    #[test]
    fn a_picture_has_its_grass_and_the_drawing_s_light_unless_it_is_asked_otherwise() {
        let picture = |words: &[&str]| match parse_words(words) {
            Ok(Command::Picture { picture, .. }) => picture,
            other => panic!("a picture, not {other:?}"),
        };
        let usual = picture(&["--picture", "a.png"]);
        assert_eq!((usual.plants, usual.hour), (true, None));
        let asked = picture(&["--picture", "a.png", "--no-plants", "--hour", "19.5"]);
        assert_eq!((asked.plants, asked.hour), (false, Some(19.5)));
        for refused in [["--hour", "24"], ["--hour", "noon"], ["--hour", "-1"]] {
            let words = [&["--picture", "a.png"][..], &refused[..]].concat();
            assert!(parse_words(&words).is_err(), "{refused:?}");
        }
        assert!(parse_words(&["--no-plants"]).is_err(), "for pictures");
        assert!(parse_words(&["--hour", "12"]).is_err(), "for pictures");
    }

    #[test]
    fn a_debug_view_is_for_a_picture_and_is_one_of_the_views() {
        let Ok(Command::Picture { picture, .. }) =
            parse_words(&["--picture", "a.png", "--debug", "depth"])
        else {
            panic!("a picture");
        };
        assert_eq!(picture.debug, DebugView::Depth);
        let Ok(Command::Picture { picture, .. }) = parse_words(&["--picture", "a.png"]) else {
            panic!("a picture");
        };
        assert_eq!(picture.debug, DebugView::Off);
        assert!(
            parse_words(&["--debug", "depth"]).is_err(),
            "it goes with --picture"
        );
        let why = parse_words(&["--picture", "a.png", "--debug", "smoke"]).unwrap_err();
        assert!(why.contains("depth, flow, kind"), "{why}");
    }

    #[test]
    fn a_layer_sets_its_switches_for_a_picture_and_a_wrong_one_is_refused() {
        let picture = |words: &[&str]| match parse_words(words) {
            Ok(Command::Picture { picture, .. }) => picture,
            _ => panic!("a picture"),
        };
        for (layer, ground_paint) in [("ground", true), ("drawing", false)] {
            let bare = picture(&["--picture", "a.png", "--layer", layer]);
            assert_eq!(bare.ground_paint, ground_paint);
            assert!(!bare.living_water && !bare.plants && !bare.passes.occlusion && !bare.trees);
            assert!(!bare.timber && !bare.birds && !bare.animals);
        }
        let flow = picture(&["--picture", "a.png", "--no-plants", "--layer", "flow"]);
        assert_eq!(flow.debug, DebugView::Flow);
        assert!(!flow.plants, "a debug view leaves the other switches");
        assert!(parse_words(&["--picture", "a.png", "--layer", "satellite"]).is_err());
    }

    #[test]
    fn what_is_drawn_by_size_is_on_off_or_three_numbers_of_pixels() {
        use crate::by_size::Steps;
        let steps = |text: &str| match parse_words(&["--picture", "a.png", "--by-size", text]) {
            Ok(Command::Picture { picture, .. }) => Ok(picture.steps),
            Ok(_) => panic!("a picture"),
            Err(why) => Err(why),
        };
        assert_eq!(steps("on"), Ok(Steps::USUAL));
        assert_eq!(steps("off"), Ok(Steps::ALL_IN_FULL));
        assert_eq!(
            steps("2,0.5,0.1"),
            Ok(Steps {
                thing: 2.0,
                line: 0.5,
                curve: 0.1,
                ..Steps::USUAL
            })
        );
        assert_eq!(
            steps("2,0.5,0.1,1,4"),
            Ok(Steps {
                thing: 2.0,
                line: 0.5,
                curve: 0.1,
                detail_from: 1.0,
                detail_full: 4.0,
                ..Steps::USUAL
            })
        );
        assert_eq!(
            steps("2,0.5,0.1,1,4,6"),
            Ok(Steps {
                thing: 2.0,
                line: 0.5,
                curve: 0.1,
                plant: 6.0,
                detail_from: 1.0,
                detail_full: 4.0,
                ..Steps::USUAL
            })
        );
        assert_eq!(
            steps("2,0.5,0.1,1,4,6,40"),
            Ok(Steps {
                thing: 2.0,
                line: 0.5,
                curve: 0.1,
                plant: 6.0,
                leaves: 40.0,
                detail_from: 1.0,
                detail_full: 4.0,
            })
        );
        for wrong in [
            "1,2",
            "1,x,2,3",
            "1,x,3",
            "1,2,900",
            "1,2,3,4",
            "1,1,1,4,2",
            "sometimes",
        ] {
            assert!(steps(wrong).is_err(), "{wrong}");
        }
        let Ok(Command::Picture { picture, .. }) = parse_words(&["--picture", "a.png"]) else {
            panic!("a picture");
        };
        assert_eq!(picture.steps, Steps::USUAL, "on unless it says");
        let quality = |words: &[&str]| match parse_words(words) {
            Ok(Command::Picture { picture, .. }) => Ok(picture.steps),
            Ok(_) => panic!("a picture"),
            Err(why) => Err(why),
        };
        assert_eq!(
            quality(&["--picture", "a.png", "--quality", "high"]),
            Ok(crate::by_size::Quality::High.steps())
        );
        assert_eq!(
            quality(&[
                "--picture",
                "a.png",
                "--quality",
                "medium",
                "--by-size",
                "2,0.5,0.1"
            ]),
            Ok(Steps {
                thing: 2.0,
                line: 0.5,
                curve: 0.1,
                ..crate::by_size::Quality::Medium.steps()
            }),
            "numbers left out are the quality's"
        );
        assert!(quality(&["--picture", "a.png", "--quality", "ultra"]).is_err());
        assert!(
            parse_words(&["--by-size", "off"]).is_err(),
            "it goes with --picture"
        );
    }

    #[test]
    fn the_wind_is_set_for_the_window_and_for_a_picture_and_checked() {
        let Ok(Command::Window { pins, .. }) = parse_words(&["--wind", "8,270"]) else {
            panic!("a window");
        };
        let wind = pins.still().wind();
        assert_eq!((wind.speed(), wind.bearing_degrees()), (8.0, 270.0));
        let Ok(Command::Picture { picture, .. }) =
            parse_words(&["--picture", "a.png", "--wind", "12,90"])
        else {
            panic!("a picture");
        };
        assert_eq!(picture.pins.still().wind(), Wind::new(12.0, 90.0).unwrap());
        assert!(parse_words(&["--wind"]).is_err());
        assert!(parse_words(&["--wind", "windy"]).is_err());
        assert!(parse_words(&["--wind", "99,0"]).is_err());
    }

    #[test]
    fn the_weather_is_held_worked_out_for_a_time_or_told_as_a_forecast() {
        let words = [
            "--weather",
            "0.5,2",
            "--pin",
            "temperature=9,rain=3",
            "--weather-at",
            "7,3,14.5",
        ];
        let Ok(Command::Window {
            pins, weather_at, ..
        }) = parse_words(&words)
        else {
            panic!("a window");
        };
        assert_eq!(pins.to_string(), "cloud_cover=0.5,rain=3,temperature=9");
        assert_eq!(weather_at, Some(Moment::parse("7,3,14.5").unwrap()));
        let Ok(Command::Picture { picture, .. }) =
            parse_words(&["--picture", "a.png", "--weather-at", "7,3,14.5"])
        else {
            panic!("a picture");
        };
        assert_eq!(picture.hour, Some(14.5), "it is lit by the sun of its hour");
        assert!(parse_words(&["--weather-at", "7,3,14.5", "--hour", "3"]).is_err());
        let Ok(Command::Forecast { from, days, .. }) =
            parse_words(&["--forecast", "3", "--seed", "9"])
        else {
            panic!("a forecast");
        };
        assert_eq!((from.seed, from.day, from.hour, days), (9, 0, 0.0, 3));
        assert!(parse_words(&["--forecast", "0"]).is_err());
        let words = [
            "--lightning",
            "60",
            "--pin",
            "thunder=1",
            "--walk",
            "430,-330",
        ];
        let Ok(Command::Lightning {
            weather, listener, ..
        }) = parse_words(&words)
        else {
            panic!("a storm's lightning");
        };
        assert_eq!(weather.value(Quantity::Thunder), 1.0);
        assert_eq!(listener, Some([430.0, -330.0]));
        assert!(parse_words(&["--lightning", "0"]).is_err());
    }

    #[test]
    fn no_arguments_open_the_window_on_the_default_start() {
        let Ok(Command::Window {
            source,
            timings,
            threads,
            living_water,
            weather_at,
            pins,
            control,
            sound: _,
            sound_on: _,
        }) = parse_words(&[])
        else {
            panic!("a window");
        };
        assert!(living_water, "the water lives unless it is asked not to");
        assert!(
            weather_at.is_none() && pins.is_empty(),
            "the weather is the map's own"
        );
        assert_eq!(
            control,
            ControlOptions::default(),
            "the control channel is off unless asked for"
        );
        assert_eq!(source.start, Start::new(30, 26).unwrap());
        assert_eq!((source.seed, source.file, timings), (1, None, false));
        assert_eq!(threads, parallel::default_threads());
    }

    #[test]
    fn a_start_a_seed_and_a_file_are_read() {
        let Ok(Command::Window { source, .. }) =
            parse_words(&["--start", "44x36", "--seed", "7", "--file", "a/b.map"])
        else {
            panic!("a window");
        };
        assert_eq!(source.start, Start::new(44, 36).unwrap());
        assert_eq!(source.seed, 7);
        assert_eq!(source.file, Some(PathBuf::from("a/b.map")));
    }

    #[test]
    fn a_coast_is_read_for_the_start_map_and_one_that_is_no_coast_names_the_coasts() {
        let Ok(Command::Window { source, .. }) =
            parse_words(&["--start", "44x36", "--coast", "cornish"])
        else {
            panic!("a window");
        };
        assert_eq!(
            source.start,
            Start::new(44, 36).unwrap().with_coast(Coast::Cornish)
        );
        let Ok(Command::Window { source, .. }) = parse_words(&["--coast", "chalk"]) else {
            panic!("a window");
        };
        assert_eq!(source.start.coast(), Coast::Chalk);
        let error = parse_words(&["--coast", "norway"]).unwrap_err();
        for name in ["dutch", "chalk", "cornish", "norway"] {
            assert!(error.contains(name), "{error}");
        }
    }

    #[test]
    fn a_start_that_is_too_small_says_why_in_the_generators_words() {
        let error = parse_words(&["--start", "10x10"]).unwrap_err();
        assert!(error.contains("at least 20 columns"), "{error}");
    }

    #[test]
    fn a_picture_reads_its_size_view_and_paints() {
        let Ok(Command::Picture { picture, .. }) = parse_words(&[
            "--picture",
            "out.png",
            "--size",
            "800x600",
            "--scale",
            "2",
            "--view",
            "120.5,-40,60",
            "--paint",
            "3,4=wood",
            "--paint",
            "5,6=raise",
            "--choose",
            "heath",
            "--unrefreshed",
        ]) else {
            panic!("a picture");
        };
        assert_eq!((picture.width, picture.height), (800, 600));
        assert_eq!(picture.scale_factor, 2.0);
        assert_eq!(
            picture.view,
            Some(ViewRequest {
                east: 120.5,
                north: -40.0,
                metres_across: 60.0,
                walking: false,
            })
        );
        assert_eq!(
            picture.paints,
            [
                Paint {
                    place: Place::new(3, 4),
                    choice: Choice::Kind(TileKind::Wood)
                },
                Paint {
                    place: Place::new(5, 6),
                    choice: Choice::Raise
                }
            ]
        );
        assert_eq!(picture.choice, Choice::Kind(TileKind::Heath));
        assert!(picture.unrefreshed);
    }

    #[test]
    fn what_is_wrong_is_named() {
        for (words, expected) in [
            (&["--seed", "x"][..], "--seed wants a whole number"),
            (&["--start"][..], "--start needs a value"),
            (&["--picture", "o.png", "--view", "1,2"][..], "--view wants"),
            (
                &["--picture", "o.png", "--paint", "1,2=water"][..],
                "not a kind or a tool",
            ),
            (
                &["--picture", "o.png", "--paint", "1,2"][..],
                "--paint wants",
            ),
            (&["--picture", "o.png", "--size", "800"][..], "--size wants"),
            (&["--size", "800x600"][..], "--size goes with --picture"),
            (&["--bogus"][..], "unknown argument"),
        ] {
            let error = parse_words(words).unwrap_err();
            assert!(error.contains(expected), "{words:?}: {error}");
        }
    }

    #[test]
    fn blank_begins_from_one_tile_of_a_kind_and_the_kind_is_optional() {
        for (words, kind) in [
            (&["--blank"][..], TileKind::Pasture),
            (&["--blank", "wood"][..], TileKind::Wood),
            (&["--blank", "--seed", "4"][..], TileKind::Pasture),
            (&["--seed", "4", "--blank", "heath"][..], TileKind::Heath),
        ] {
            let Ok(Command::Window { source, .. }) = parse_words(words) else {
                panic!("{words:?}");
            };
            assert_eq!(source.blank, Some(kind), "{words:?}");
        }
        let Ok(Command::Window { source, .. }) = parse_words(&[]) else {
            panic!("a window");
        };
        assert_eq!(source.blank, None);
    }

    #[test]
    fn blank_and_start_exclude_each_other_and_a_blank_kind_must_be_a_kind() {
        let error = parse_words(&["--blank", "--start", "20x16"]).unwrap_err();
        assert!(error.contains("exclude each other"), "{error}");
        let error = parse_words(&["--start", "20x16", "--blank", "wood"]).unwrap_err();
        assert!(error.contains("exclude each other"), "{error}");
        let error = parse_words(&["--blank", "raise"]).unwrap_err();
        assert!(error.contains("not a kind"), "{error}");
        let error = parse_words(&["--blank", "nonsense"]).unwrap_err();
        assert!(error.contains("not a kind"), "{error}");
    }

    #[test]
    fn a_picture_reads_its_angles_and_pointer() {
        let Ok(Command::Picture { picture, .. }) = parse_words(&[
            "--picture",
            "o.png",
            "--tilt",
            "60",
            "--turn",
            "-40",
            "--pointer",
            "10.5,-3",
        ]) else {
            panic!("a picture");
        };
        assert_eq!(picture.tilt, Some(60.0));
        assert_eq!(picture.turn, Some(-40.0));
        assert_eq!(picture.pointer, Some((10.5, -3.0)));
        // walking the tilt goes past level, and a walk starts a little below it
        let Ok(Command::Picture { picture, .. }) =
            parse_words(&["--picture", "o.png", "--walk", "12,-3", "--tilt", "100"])
        else {
            panic!("a picture");
        };
        let view = picture.camera_view().expect("a camera");
        assert!(view.walking && (view.east, view.north, view.tilt_degrees) == (12.0, -3.0, 100.0));
        let Ok(Command::Picture { picture, .. }) =
            parse_words(&["--picture", "o.png", "--walk", "12,-3"])
        else {
            panic!("a picture");
        };
        assert_eq!(
            picture.camera_view().expect("a camera").tilt_degrees,
            camera::WALK_TILT_DEGREES
        );
        for (words, expected) in [
            (
                &["--picture", "o.png", "--tilt", "80"][..],
                "only with --walk",
            ),
            (&["--picture", "o.png", "--tilt", "130"][..], "--tilt wants"),
            (&["--picture", "o.png", "--tilt", "-1"][..], "--tilt wants"),
            (&["--picture", "o.png", "--turn", "x"][..], "--turn wants"),
            (&["--tilt", "50"][..], "--tilt goes with --picture"),
        ] {
            let error = parse_words(words).unwrap_err();
            assert!(error.contains(expected), "{words:?}: {error}");
        }
    }

    #[test]
    fn the_days_since_a_storm_are_a_whole_number_for_a_picture() {
        let picture = |words: &[&str]| match parse_words(words) {
            Ok(Command::Picture { picture, .. }) => picture,
            other => panic!("a picture, not {other:?}"),
        };
        assert_eq!(picture(&["--picture", "a.png"]).days_since_storm, None);
        assert_eq!(
            picture(&["--picture", "a.png", "--storm", "3"]).days_since_storm,
            Some(3)
        );
        for wrong in ["soon", "-1", "2.5", ""] {
            let error = parse_words(&["--picture", "a.png", "--storm", wrong]).unwrap_err();
            assert!(error.contains("--storm wants a whole number"), "{error}");
        }
        // a picture's option: a window has none
        let error = parse_words(&["--storm", "3"]).unwrap_err();
        assert!(error.contains("--storm"), "{error}");
    }

    #[test]
    fn ways_are_a_kind_and_points_for_a_picture_and_the_generated_path_can_be_left_out() {
        let picture = |words: &[&str]| match parse_words(words) {
            Ok(Command::Picture { picture, .. }) => picture,
            other => panic!("a picture, not {other:?}"),
        };
        let none = picture(&["--picture", "a.png"]);
        assert!(none.ways.is_empty() && none.generated_path);
        let drawn = picture(&[
            "--picture",
            "a.png",
            "--no-generated-path",
            "--way",
            "footpath=12.3,-30.5:18.2,-34.0",
            "--way",
            "track=0,0:10,0:10,10",
        ]);
        assert!(!drawn.generated_path);
        assert_eq!(drawn.ways.len(), 2);
        assert_eq!(drawn.ways[0].kind(), WayKind::Footpath);
        assert_eq!(drawn.ways[0].points(), [(12.3, -30.5), (18.2, -34.0)]);
        assert_eq!(drawn.ways[1].kind(), WayKind::Track);
        assert_eq!(drawn.ways[1].points().len(), 3);
        for wrong in [
            "footpath",
            "footpath=",
            "footpath=1,2",
            "road=1,2:3,4",
            "footpath=1,2:3",
            "footpath=1,2:x,4",
            "footpath=1,2:1.04,2.01",
        ] {
            assert!(
                parse_words(&["--picture", "a.png", "--way", wrong]).is_err(),
                "{wrong}"
            );
        }
        assert!(
            parse_words(&["--way", "footpath=1,2:3,4"]).is_err(),
            "for pictures"
        );
        assert!(
            parse_words(&["--no-generated-path"]).is_err(),
            "for pictures"
        );
    }

    #[test]
    fn sound_is_off_unless_asked_for_and_a_render_wants_a_place() {
        let Ok(Command::Window { sound, .. }) = parse_words(&[]) else {
            panic!("a window");
        };
        assert!(!sound);
        let Ok(Command::Window { sound, .. }) = parse_words(&["--sound"]) else {
            panic!("a window");
        };
        assert!(sound);
        let Ok(Command::SoundRender { request, .. }) = parse_words(&[
            "--sound-render",
            "out.wav",
            "--at",
            "10,-20",
            "--facing",
            "270",
            "--seconds",
            "5",
            "--waves",
            "1",
            "--hours",
            "24",
            "--only",
            "rain",
            "--sound-on",
            "5.1",
        ]) else {
            panic!("a render");
        };
        assert_eq!(
            (
                request.at,
                request.facing_degrees,
                request.seconds,
                request.wave_height
            ),
            ((10.0, -20.0), 270.0, 5.0, Some(1.0))
        );
        assert_eq!(
            (request.hours, request.only),
            (
                24,
                Some(crate::sound::Kind::Bed(atrium_earshot::BedKind::Rain))
            )
        );
        assert_eq!(request.output, crate::sound::Output::Surround51);
        let Ok(Command::Window { sound_on, .. }) = parse_words(&["--sound"]) else {
            panic!("a window");
        };
        assert_eq!(sound_on, crate::sound::Output::Headphones);
        assert!(parse_words(&["--sound", "--sound-on", "7.1"]).is_err());
        assert!(parse_words(&["--sound-on", "5.1", "--picture", "a.png"]).is_err());
        assert!(parse_words(&["--sound-render", "out.wav"]).is_err());
        assert!(parse_words(&["--at", "1,2"]).is_err());
        assert!(parse_words(&["--sound", "--picture", "a.png"]).is_err());
    }
}
