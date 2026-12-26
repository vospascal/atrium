//! The one exhaustive `match` over the tools: name, title, description, schema, example and which
//! function runs. A tool added without a line here does not compile.

use serde_json::{json, Value};

use super::{
    bench, choose, drag, erase_way, map, paint, pointer, probe, screenshot, sound, spawn, start,
    stats, storm, view, way, world_state,
};
use super::{Tool, ToolError};
use crate::by_size::Quality;
use crate::control::roots::Roots;
use crate::control::world::World;
use crate::debug_view::DebugView;
use crate::layers::Layer;
use crate::passes::DepthOfField;
use crate::weather::{Quantity, LAST_DAY, MOST_TOLD_SECONDS};
use atrium_tiles::WayKind;

pub(super) fn call(
    tool: Tool,
    world: Option<&mut dyn World>,
    roots: &Roots,
    arguments: Value,
) -> Result<Value, ToolError> {
    if tool == Tool::Bench {
        return bench::run(roots, arguments);
    }
    let world = world.ok_or_else(|| {
        ToolError::failed(format!("`{}` needs a map and none is open", tool.name()))
    })?;
    match tool {
        Tool::View => view::run(world, arguments),
        Tool::Screenshot => screenshot::run(world, roots, arguments),
        Tool::Probe => probe::run(world, arguments),
        Tool::Pointer => pointer::run(world, arguments),
        Tool::World => world_state::run(world, arguments),
        Tool::Map => map::run(world, arguments),
        Tool::Paint => paint::run(world, arguments),
        Tool::Undo => paint::undo(world, arguments),
        Tool::Way => way::run(world, arguments),
        Tool::EraseWay => erase_way::run(world, arguments),
        Tool::Storm => storm::run(world, arguments),
        Tool::Start => start::run(world, arguments),
        Tool::Choose => choose::run(world, arguments),
        Tool::Drag => drag::run(world, arguments),
        Tool::Stats => stats::run(world, arguments),
        Tool::Spawn => spawn::run(world, arguments),
        Tool::Sound => sound::run(world, roots, arguments),
        Tool::Bench => unreachable!("handled above"),
    }
}

impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Tool::View => "view",
            Tool::Screenshot => "screenshot",
            Tool::Probe => "probe",
            Tool::Pointer => "pointer",
            Tool::World => "world",
            Tool::Map => "map",
            Tool::Paint => "paint",
            Tool::Undo => "undo",
            Tool::Way => "way",
            Tool::EraseWay => "erase_way",
            Tool::Storm => "storm",
            Tool::Start => "start",
            Tool::Choose => "choose",
            Tool::Drag => "drag",
            Tool::Stats => "stats",
            Tool::Spawn => "spawn",
            Tool::Sound => "sound",
            Tool::Bench => "bench",
        }
    }
}

pub fn title(tool: Tool) -> &'static str {
    match tool {
        Tool::View => "Camera",
        Tool::Screenshot => "Screenshot",
        Tool::Probe => "Probe a point",
        Tool::Pointer => "What the pointer is on",
        Tool::World => "Weather, time and water",
        Tool::Map => "The map and its water",
        Tool::Paint => "Paint a tile",
        Tool::Undo => "Undo",
        Tool::Way => "Draw a path",
        Tool::EraseWay => "Erase a path",
        Tool::Storm => "Days since a storm",
        Tool::Start => "Another start map",
        Tool::Choose => "Choose a tool",
        Tool::Drag => "Drag the pointer",
        Tool::Stats => "What a frame costs",
        Tool::Spawn => "Bring something to life",
        Tool::Sound => "What is heard",
        Tool::Bench => "The shader bench",
    }
}

pub fn description(tool: Tool) -> &'static str {
    match tool {
        Tool::View => "Get the camera, or set it (any of east, north, metres, tilt, turn; what is left out stays). \
            east and north are the ground point looked at, in metres; metres is the ground across the map area there; \
            tilt is 0 (straight down) to 70; turn is 0 looking north, 90 east. zoom is `in` or `out`: one step, as the + \
            and the - in the window's bottom right corner make it (half or twice the ground across), or `whole`: the whole \
            map in view again from the tilt and turn the camera has, as the button over them does. walk true is a \
            person standing at east, north with their eyes 1.9 m above the ground, looking along turn; tilt 90 is \
            then level and goes to 120 (30 degrees up); a walk starts at 85. The answer has the \
            scale the screen shows: the metres of ground its line stands for (the line is always as long, so this number alone says how far in the view is), the line's length in logical \
            pixels, and `eye_above_ground`: the metres the eye is over the ground at the point looked at, as the panel says over the line's number; and `drawn`: of the trees standing on the map, how many a frame of this view draws seen near and \
            far, with a trunk and a shadow, and the triangles of it, and from what size in metres a \
            shader's detail is drawn in full at the point looked at and under what size not at all (`world`'s `sizes` are \
            the steps). In a window this moves the person's own view.",
        Tool::Screenshot => "A picture of the map as a PNG file under the write root, with the camera, wind, time and \
            size it was drawn with. In a window it is what is on screen now; give a camera to draw that view offscreen \
            without moving the person's. width and height choose another size headless; a window draws at its own size.",
        Tool::Probe => "What is at a point of the ground, given as east and north (metres) or as a pixel x, y of the \
            current view: the tile (row, column, kind, lift), the ground height, for water its kind, depth, flow, \
            wetness and sea share as the shader is given them, the fence, post, gate, stile or bridge there, the animal there with what it is doing, and the chunk it is in. With to_east and to_north as well \
            it answers for every point of the line from east, north to there, step metres apart (1 if not said), a short \
            row each: one call for a profile of the bed or the ground.",
        Tool::Pointer => "What is under the person's mouse pointer now (the same answer as probe), and the last place \
            they clicked, so they can point and say \"here\". A headless world has no pointer.",
        Tool::World => "Get, and set, the weather, the time of \
            the living water (time in seconds, paused, rate) and whether the living water is on (living_water). `ground_paint` switches what is painted over the ground's drawing: off, the ground is the generator's own drawing (its flat colours, its water, its contour lines and heights) by the drawing's light on a clear dry day, whatever the hour and the weather are, with no living water and no landmarks. `plants` switches the grass and its flowers on the ground, `trees` the trees and their shadows, `birds` the birds that come into the view while the map is seen from afar, by what is under it: gulls at the coast, buzzards over wood and fields, crows over fields and pasture, a stork now and then over wet meadow (one out of the view is gone, and nearer than afar those in sight fly off and none come). `animals` switches the sheep, cows, ducks, swans and geese that live on the map (where they are follows from the map and its seed, what they do from the time). `hour` lights the map by the sun at that hour of the day (0 up to 24, local solar time: 12 is the sun due south; the map is at 53.1 north on the first of June), and the word drawn gives the drawing's own light back. The weather is worked out for a seed, a day and the hour (weather_seed, weather_day, hour): wind, cloud, rain, the air's warmth and damp, fog, dew and the wet of the land, which agree and go on with the day. A value given by its name (wind_speed in m/s at 10 m, wind_from in compass degrees, cloud_cover, rain, temperature and the others) is held at that until `release` (its name, a list or all) lets it go; a headless world begins with a clear dry day held whole, a window with nothing held. `forecast` answers with the weather of so many hours to come, an hour a line, as text. `thunder` holds a thunderstorm (0 none to 1 the heaviest) over the map with its own cloud, rain and lightning until it is released, and `storm_front` says how far its rain still has to come; without them the days bring their own at cold fronts and after hot, damp days. `lightning` answers with the flashes of so many seconds of the world's time to come: when and where each is, whether it reaches the ground, and when its thunder comes to where the camera looks or the person stands, after those whose thunder is still on its way. `debug` replaces the water's look with what the shader is \
            given, in false colour (depth, flow, kind, sea, wetness, filled, detail and more; off for the look), to tell a generator bug \
            from a shader bug; the answer says what the colours mean. `dof` (off, mild, tilt) and `ao` switch the passes over the frame (depth of field, ambient occlusion); the debug views circle and occlusion show them. `look` sets numbers of the water's look (water.look) or the frame's (frame.look) in the running world \
            without touching the file; the answer has every key and its value, which `{}` returns too. `layer` picks what the map shows as the window's layers' panel does: look, ground (the painted ground with nothing standing on it), drawing (the generator's drawing with nothing painted over it) or a debug view. `quality` (low, medium, high; \
            low as the app starts) sets how far out the cheaper far forms of the grass and the trees begin, and the answer \
            says which one the steps are (null when set by hand). `sizes` sets from how many \
            pixels on the screen a thing (`thing`), a thin part of it (`line`) and its full form (`curve`, how far a simpler \
            form's outline may be off) are drawn, and between how many pixels a shader's detail goes from its average to all \
            of it (`detail_from`, `detail_full`); all at 0 draws everything in full. `view` counts what that draws of the \
            trees, and the debug view `detail` shows the smallest detail drawn in full at each place.",
        Tool::Map => "The map: size, seed, file, the number of tiles of each kind, the animals of each species, the ways drawn on it and whether it has the \
            path the generator makes, and a list of water features with \
            their positions (each mouth, each place a line meets open water, a pond or another line, each closed lake, \
            each pond), where the landmarks stand and the timber (fences as runs of bays, gates, stiles, bridges, lone posts), \
            and what the generator's public surface did not let it find.",
        Tool::Paint => "Apply a palette tool or a kind (raise, lower, level, erase, pasture, lake, ...) at a tile, as a \
            click does, given as row and column or as east and north. In a window the person sees it happen.",
        Tool::Undo => "Undo the last edit of the map.",
        Tool::Way => "Draw a path on the map: a kind (footpath, 1.4 m wide, or track, 3 m) and points, each [east, north] in \
            metres, from one end to the other, at least two. The way lies on the ground as it is, with a bridge where \
            it crosses a ditch, a canal or a stream and a gate where it crosses a fence or a hedge; no grass grows \
            on it and no tree or reed stands on it. Refused, and the map as it was, where the way goes into a lake, a \
            pond or the sea or off the map; the error says where. One step of the undo history, as a paint is.",
        Tool::EraseWay => "Erase paths: the parts of the drawn ways within `radius` metres of `at` [east, north] (a way whose \
            middle is taken becomes two, and a piece left under a metre goes), or with `generated` true the path the \
            generator makes, which the map then does not have again (its text says `path off`). One step of the undo \
            history. The answer says how many drawn ways are left and whether the generated path is.",
        Tool::Storm => "Say how many days it is since a storm (`days`, a whole number), or take what the map says away \
            (`clear` true), or with neither only read it. The map keeps it (its text has the line `storm 5`) and the bar and \
            the muis of every sandy beach follow it: up to two days after a storm the bar lies further out and lower with few, \
            wide muis; from five to fourteen days the beach is as the generator always made it, and so it is when the map says \
            nothing; from fourteen days to six weeks of calm the bar welds onto the beach, lower and nearer, and most muis fill \
            in. One step of the undo history, as a paint is. The answer has the days now.",
        Tool::Start => "Replace the map by another start map of the same world, window or headless: `columns` and `rows` (at \
            least 20 by 16), `coast` (dutch, chalk or cornish) and `seed`, each staying as the map's present start has it when \
            left out; with none given it only reads them. A map that has no start (one tile) is taken for 30 by 26 of the \
            Dutch coast. Refused, and the map as it was, when the map has changes of its own (it differs from its start map): \
            `discard` true starts another anyway. The undo history is emptied, undo does not cross from one start map to \
            another, and the whole new map is in view. The answer has the columns, rows, coast and seed now, and the revision.",
        Tool::Choose => "Choose a row of the palette as a click on it does: a tool (raise, lower, level, erase, footpath, track, \
            erase path) or a kind of tile (pasture, wood, lake, ...). With footpath or track a left drag over the map draws a \
            path, free and smoothed, and a click starts a straight one that the next click ends; with erase path a left drag \
            erases the drawn paths it passes over and a click on the generated path erases that. Choosing again forgets the \
            start of a straight path.",
        Tool::Drag => "Press a mouse button at the first of `pixels`, move the pointer over the others and let go at the last, through \
            the window's own input code, so a drag does what a person's does: with the left button and no path tool it turns and \
            tilts the camera, with a kind of tile it is a click (or with shift a stroke that paints), with footpath, track or erase \
            path it draws or erases; the middle and right buttons move along the ground. Pixels are the window's own, physical, from \
            the top left (a screenshot's). A drag of under 4 logical pixels is a click. Without a button the pointer only moves, which \
            shows the preview of a straight path from its start; release false leaves the button down for a screenshot of the preview \
            of a path being drawn, and a drag with the same button goes on with it. Only a window has a pointer.",
        Tool::Spawn => "Something that lives in the world comes now, because it was asked for: `what` is its name \
            (today a bird: herring-gull, buzzard, carrion-crow, white-stork). It comes into sight round `at` \
            ([east, north] in metres), or round the middle of the view, whether or not birds come by themselves \
            (`world`'s `birds`), and is then one of the world's own: a gull, a buzzard or a stork fades in circling at \
            the height the view's birds fly at, a crow comes across the view and is over `at` a few seconds after; it \
            flies on and is gone, `seconds` in all, and sooner once it is out of the view. `size` draws it that many times life size (its own size if \
            not said), to judge how large a thing should be drawn. In a window the person sees it come; the `N` key \
            asks for one too.",
        Tool::Stats => "What a frame of the current view costs and what it draws, as the window's stats panel (key I) says \
            it: the frames a second (`frames`, in a window that is drawing), the processor's time for each frame \
            (`processor`: making the draw list and recording it, mean and worst over half a second), the GPU's time for \
            the frame and for each pass (`gpu`, read from its timestamps while the panel is shown; the passes overlap on \
            the GPU, so they do not add up to the frame), the plants' tufts and the trees drawn, and what the renderer \
            holds in MB. `parts` true first measures what each part costs (the ground, plants, trees, tree shadows, \
            water, landmarks, the passes over the frame) by drawing the frame 15 times without it, at the window's size; \
            the window stands for a second or two. `panel` shows or hides the panel in the window. `says` is the \
            panel's lines.",
        Tool::Sound => "What is heard where the listener is (the walker, or the point the camera looks at, at ear height, \
            facing as the camera looks): `beds`, loudest first, each with its kind (surf, wind, rain, wood, reeds, \
            stream), compass bearing, width, distance and A-weighted level; `voices`, the birds, frogs and crickets that call \
            there, at most ten, with the level of a call; `silent`, the birds and animals within 300 m that have no \
            recording; `nearest`, where the nearest wood, reed \
            bed and running water are from there, heard or not; and `air`: the mean wind, the wind of the moment (its \
            gusts) and the rain there. With `seconds` or `path` it also plays them with no sound device, for headphones or `on` the 5.1 \
            (L, R, C, LFE, Ls, Rs round one seat, what the listener faces at the front), \
            into a WAV file under the write root and answers with what the capture measured: each channel's level, `level_db_a` where the listener is, and on headphones how much \
            louder the right is than the left in each octave; with `hours` so much of the day goes by in it, and `by_hour` \
            has each hour's forecast beside the level said and measured. It never opens a device and never plays aloud; the person \
            hears the window only with `world`'s `sound` true (or the Y key, or --sound).",
        Tool::Bench => "The shader bench, in this process: action list (the scenarios), draw (one scenario as a picture \
            under the write root), check (compare scenarios with their approved pictures; writes nothing) or sheet \
            (the sheet of scenarios as pictures). Approving a picture is a deliberate command-line act with a reason, \
            not a tool.",
    }
}

fn camera_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "east": {"type": "number", "description": "metres east of the origin"},
            "north": {"type": "number", "description": "metres north of the origin"},
            "metres": {"type": "number", "exclusiveMinimum": 0, "description": "metres of ground across the map area at the point looked at"},
            "tilt": {"type": "number", "minimum": 0, "maximum": 120, "description": "degrees: 0 looks straight down; at most 70, or walking 90 is level and 120 the most up"},
            "turn": {"type": "number", "description": "degrees round the vertical: 0 looks north, 90 east"},
            "walk": {"type": "boolean", "description": "a person standing at east, north, the eyes 1.9 m above the ground"},
        },
        "additionalProperties": false,
    })
}

pub fn schema(tool: Tool) -> Value {
    match tool {
        Tool::View => {
            let mut camera = camera_schema();
            camera["properties"]["zoom"] = json!({"type": "string", "enum": ["in", "out", "whole"], "description": "one step nearer or further, as the scale's + and - make it, or the whole map in view again, as the button over them does"});
            camera
        }
        Tool::Screenshot => {
            let mut camera = camera_schema();
            camera["required"] = json!(["east", "north", "metres", "tilt", "turn"]);
            json!({
                "type": "object",
                "properties": {
                    "width": {"type": "integer", "minimum": 16, "maximum": 4096},
                    "height": {"type": "integer", "minimum": 16, "maximum": 4096},
                    "camera": camera,
                    "path": {"type": "string", "description": "a .png file inside the write root; by default one is named under screenshots/"},
                },
                "additionalProperties": false,
            })
        }
        Tool::Probe => json!({
            "type": "object",
            "properties": {
                "east": {"type": "number"},
                "north": {"type": "number"},
                "x": {"type": "number", "description": "a pixel of the current view, from the left"},
                "y": {"type": "number", "description": "a pixel of the current view, from the top"},
                "to_east": {"type": "number", "description": "with to_north: the other end of a line from east, north"},
                "to_north": {"type": "number"},
                "step": {"type": "number", "description": "metres between the points of the line (default 1)"},
            },
            "additionalProperties": false,
        }),
        Tool::Pointer | Tool::Undo => {
            json!({"type": "object", "properties": {}, "additionalProperties": false})
        }
        Tool::Spawn => json!({
            "type": "object",
            "properties": {
                "what": {"type": "string", "enum": spawn::names(), "description": "the name of what comes"},
                "at": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "[east, north] in metres: where it comes (a bird: the middle of its circle); the middle of the view if not said"},
                "size": {"type": "number", "exclusiveMinimum": 0, "maximum": spawn::LARGEST, "description": "how many times life size it is drawn (its own size if not said)"},
            },
            "required": ["what"],
            "additionalProperties": false,
        }),
        Tool::Sound => json!({
            "type": "object",
            "properties": {
                "at": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "[east, north] in metres: where the listener is; the point the camera looks at if not said"},
                "facing": {"type": "number", "description": "the compass bearing the listener faces; the camera's turn if not said"},
                "waves": {"type": "number", "minimum": 0, "maximum": 10, "description": "the sea's significant wave height at the shore in metres, in place of what the wind raises"},
                "seconds": {"type": "number", "exclusiveMinimum": 0, "maximum": sound::MOST_SECONDS, "description": "render so many seconds (10 if only `path` is said)"},
                "hours": {"type": "integer", "minimum": 1, "maximum": crate::sound::MOST_RENDER_HOURS, "description": "the hours of the day that go by, evenly, in a render; the day stands still if not said"},
                "only": {"type": "string", "enum": crate::sound::Kind::names(), "description": "render this kind of bed or voice alone"},
                "on": {"type": "string", "enum": crate::sound::Output::names(), "description": "what to render for (headphones if not said)"},
                "path": {"type": "string", "description": "the .wav to write, under the write root"},
            },
            "additionalProperties": false,
        }),
        Tool::Stats => json!({
            "type": "object",
            "properties": {
                "parts": {"type": "boolean", "description": "measure what each part of the frame costs first (default false)"},
                "panel": {"type": "boolean", "description": "show the stats panel in the window, or hide it"},
            },
            "additionalProperties": false,
        }),
        Tool::Way => json!({
            "type": "object",
            "properties": {
                "kind": {"type": "string", "enum": WayKind::ALL.map(WayKind::name), "description": "footpath (1.4 m wide) or track (3 m)"},
                "points": {"type": "array", "minItems": 2, "items": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2}, "description": "the line of the way, each point [east, north] in metres, rounded to 0.1 m"},
            },
            "required": ["kind", "points"],
            "additionalProperties": false,
        }),
        Tool::EraseWay => json!({
            "type": "object",
            "properties": {
                "at": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "the point to erase round, [east, north] in metres; with radius"},
                "radius": {"type": "number", "exclusiveMinimum": 0, "description": "metres from `at` within which the drawn ways are erased"},
                "generated": {"type": "boolean", "description": "true: erase the path the generator makes, in place of at and radius"},
            },
            "additionalProperties": false,
        }),
        Tool::Storm => json!({
            "type": "object",
            "properties": {
                "days": {"type": "integer", "minimum": 0, "description": "how many days it is since a storm: 0 to 1 just after, 5 to 14 as the generator makes the beach, 42 and more welded"},
                "clear": {"type": "boolean", "description": "true: the map says nothing about it again, as the generator makes the beach"},
            },
            "additionalProperties": false,
        }),
        Tool::Start => json!({
            "type": "object",
            "properties": {
                "columns": {"type": "integer", "minimum": 20, "description": "columns of hexes; stays as it is when left out"},
                "rows": {"type": "integer", "minimum": 16, "description": "rows of hexes; stays as it is when left out"},
                "coast": {"type": "string", "enum": ["dutch", "chalk", "cornish"], "description": "the coast; stays as it is when left out"},
                "seed": {"type": "integer", "minimum": 0, "description": "the seed of the start map and of its layout; stays as it is when left out"},
                "discard": {"type": "boolean", "description": "true: start another map although this one has changes of its own, which are lost"},
            },
            "additionalProperties": false,
        }),
        Tool::Choose => json!({
            "type": "object",
            "properties": {
                "choice": {"type": "string", "description": "raise, lower, level, erase, footpath, track, erase path, a kind of tile (pasture, wood, lake, sea, canal, ...), or none: no row chosen, as a click on the chosen row makes it, and then a click or a drag on the map changes nothing"},
            },
            "required": ["choice"],
            "additionalProperties": false,
        }),
        Tool::Drag => json!({
            "type": "object",
            "properties": {
                "button": {"type": "string", "enum": ["left", "middle", "right"], "description": "pressed at the first pixel; left out, the pointer only moves over the pixels"},
                "pixels": {"type": "array", "minItems": 1, "maxItems": 10000, "items": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2}, "description": "the window's pixels the pointer goes over, each [x, y], physical, from the top left"},
                "shift": {"type": "boolean", "description": "Shift held (default false)"},
                "release": {"type": "boolean", "description": "the button comes up at the last pixel (default true); false leaves it down"},
            },
            "required": ["pixels"],
            "additionalProperties": false,
        }),
        Tool::World => with_the_weather(json!({
            "type": "object",
            "properties": {
                "release": {"description": "what to let go of the weather's held values, before any given with it are held: a name, a list of names, or all", "anyOf": [{"type": "string"}, {"type": "array", "items": {"type": "string", "enum": Quantity::ALL.map(Quantity::name)}}]},
                "weather_seed": {"type": "integer", "minimum": 0, "description": "the seed the weather is worked out from (the map's own as it starts)"},
                "weather_day": {"type": "integer", "minimum": 0, "maximum": LAST_DAY, "description": "the day of that seed's weather, from 0, a calm and fair one"},
                "forecast": {"type": "integer", "minimum": 1, "maximum": world_state::MOST_FORECAST_HOURS, "description": "answer with the weather of so many hours to come (24 is a day), an hour a line"},
                "lightning": {"type": "number", "minimum": 1, "maximum": MOST_TOLD_SECONDS, "description": "answer with a thunderstorm's flashes of so many seconds to come, each with its thunder at the camera, a flash a line"},
                "time": {"type": "number", "minimum": 0},
                "paused": {"type": "boolean"},
                "rate": {"type": "number", "minimum": 0, "maximum": 100},
                "living_water": {"type": "boolean"},
                "plants": {"type": "boolean", "description": "the grass and its flowers on the ground"},
                "vsync": {"type": "boolean", "description": "the window's frames wait for the screen's refresh (on, as it starts); off it draws as fast as it can, so its frames a second are what a frame costs (the window's U); refused headless"},
                "world_scale": {"type": "number", "minimum": crate::scene::WORLD_SCALE_LEAST, "maximum": 1.0, "description": "the share of the window's pixels each way the world is drawn at, then stretched over them, the palette and the panels sharp: 1 all of them; the window starts at 1.5 pixels a point on a retina screen (0.75)"},
                "trees": {"type": "boolean", "description": "the trees and their shadows"},
                "ground_paint": {"type": "boolean", "description": "the ground's painting over the generator's drawing (Shift+G)"},
                "timber": {"type": "boolean", "description": "the fences, gates, stiles and bridges (the J key); `map` lists them and `probe` names the one under a point"},
                "birds": {"type": "boolean", "description": "the birds that come into the view while the map is seen from afar"},
                "animals": {"type": "boolean", "description": "the animals that live on the map: sheep, cows, ducks, swans and geese"},
                "sound": {"type": "boolean", "description": "the map is heard (the Y key) on what `sound_on` says; off unless asked for. Only a window can be heard: refused headless, where the `sound` tool renders to a file instead"},
                "sound_on": {"type": "string", "enum": crate::sound::Output::names(), "description": "what the map is heard on (Shift+Y): headphones, or the 5.1 round one seat, where what the walker faces is at the front; refused headless"},
                "hour": {"description": "the hour of the day the light is the sun's of, from 0 up to 24, or \"drawn\" for the drawing's own light", "anyOf": [{"type": "number", "minimum": 0, "exclusiveMaximum": 24}, {"type": "string", "enum": ["drawn"]}]},
                "tide": {"type": "number", "minimum": 0, "exclusiveMaximum": crate::tide::PERIOD_HOURS, "description": "the tide, in hours after high water: 0 is high water, where the drawing has the sea, and half a tide (6.21) low water, 1.4 m lower, with the bed it uncovers wet sand; the answer's tide_fall says how far below high water the sea is"},
                "advance": {"type": "number", "minimum": -48, "maximum": 48, "description": "hours to move the day's clock: the hour of the day and the tide move together by them (after hour and tide, if given), so high water comes about 50 minutes later each day; from the drawing's own light the clock starts at noon"},
                "day_playing": {"type": "boolean", "description": "whether the day's clock runs, moving the hour and the tide on in the window (a headless world keeps it standing: a picture is one moment)"},
                "day_speed": {"type": "number", "enum": crate::daytime::SPEEDS, "description": "seconds of the day for each real second: 60 (a minute a second), 600 or 3600 (an hour a second)"},
                "look": {"type": "object", "description": "keys of the water's look to set, to try one without touching water.look: {\"shallow_amount\": 0.3, \"foam_colour\": [1, 1, 1]}; the answer has every key with its value", "additionalProperties": {"anyOf": [{"type": "number"}, {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3}]}},
                "debug": {"type": "string", "enum": DebugView::ALL.map(DebugView::name)},
                "dof": {"type": "string", "enum": DepthOfField::ALL.map(DepthOfField::name), "description": "depth of field over the finished frame: off, mild, or tilt (a strong tilt-shift); it is none from straight above or with the whole map in view"},
                "ao": {"type": "boolean", "description": "a mild horizon-based ambient occlusion over the finished frame"},
                "layer": {"type": "string", "enum": Layer::all().map(Layer::name).collect::<Vec<_>>(), "description": "what the map shows, as the layers' panel in the window picks it: look (everything), drawing (the generator's blueprint without the living water, the grass or the occlusion) or a debug view; any of living_water, plants, ao or debug given with it go on top; the answer says which layer is shown"},
                "quality": {"type": "string", "enum": Quality::ALL.map(Quality::name), "description": "how far out the far forms of the small plants (one triangle) and the trees (fewer, larger leaves) begin: low (the app's start) from furthest out, high never; any sizes given with it go on top"},
                "sizes": {"type": "object", "description": "the steps things are drawn by, in pixels on the screen; what is left out stays, and all at 0 draws everything in full", "properties": {
                    "thing": {"type": "number", "minimum": 0, "maximum": 256, "description": "a thing is drawn from this many pixels across (usual 1)"},
                    "line": {"type": "number", "minimum": 0, "maximum": 256, "description": "a thin part, a trunk, from this many pixels wide (usual 0.25)"},
                    "curve": {"type": "number", "minimum": 0, "maximum": 256, "description": "a simpler form while its outline is no further than this from the full one's (usual 0.25)"},
                    "plant": {"type": "number", "minimum": 0, "maximum": 256, "description": "a small plant (a tuft of grass, a reed) is one triangle, not its full strip, under this many pixels tall (usual 24)"},
                    "leaves": {"type": "number", "minimum": 0, "maximum": 256, "description": "a tree seen near has every leaf rosette from this many pixels across its crown, fewer and larger under (usual 128)"},
                    "detail_from": {"type": "number", "minimum": 0, "maximum": 256, "description": "a shader's detail (a ripple, the foam's lace) is not drawn under this many pixels across: its average is (usual 1.25)"},
                    "detail_full": {"type": "number", "minimum": 0, "maximum": 256, "description": "a shader's detail is drawn in full from this many pixels across (usual 3.33); no less than detail_from"},
                }, "additionalProperties": false},
            },
            "additionalProperties": false,
        })),
        Tool::Map => json!({
            "type": "object",
            "properties": {
                "water_features": {"type": "boolean", "default": true},
            },
            "additionalProperties": false,
        }),
        Tool::Paint => json!({
            "type": "object",
            "properties": {
                "tool": {"type": "string", "description": "raise, lower, level, erase, or a kind of tile: pasture, wood, lake, sea, canal, ..."},
                "row": {"type": "integer"},
                "column": {"type": "integer"},
                "east": {"type": "number"},
                "north": {"type": "number"},
            },
            "required": ["tool"],
            "additionalProperties": false,
        }),
        Tool::Bench => json!({
            "type": "object",
            "properties": {
                "action": {"type": "string", "enum": ["list", "draw", "check", "sheet", "profile"], "description": "profile: what a frame of each scenario costs, whole and without each of its parts (plants, trees, tree shadows, water, the passes over the frame), the median of `frames` frames each waited for; a part's cost is what leaving it out saves"},
                "scenario": {"type": "string", "description": "draw: the scenario's name"},
                "scenarios": {"type": "array", "items": {"type": "string"}, "description": "check, sheet and profile: these scenarios; all if left out"},
                "quality": {"type": "string", "enum": Quality::ALL.map(Quality::name), "description": "draw, profile: at this quality in place of each scenario's own, which is high unless it says; a window starts at low"},
                "frames": {"type": "integer", "minimum": 1, "maximum": 200, "description": "profile: how many frames each median is of (15)"},
                "time": {"type": "number", "minimum": 0, "description": "draw: seconds of the living water's clock (the scenario's first by default)"},
                "width": {"type": "integer", "minimum": 16, "maximum": 4096},
                "height": {"type": "integer", "minimum": 16, "maximum": 4096},
                "wind_speed": {"type": "number", "minimum": 0, "maximum": 30},
                "wind_from": {"type": "number"},
                "cloud_cover": {"type": "number", "minimum": 0, "maximum": 1, "description": "draw: the cloud cover instead of the scenario's"},
                "rain": {"type": "number", "minimum": 0, "maximum": 100, "description": "draw: the rain instead of the scenario's"},
                "debug": {"type": "string", "enum": DebugView::ALL.map(DebugView::name), "description": "draw: what the water shows in place of the look"},
                "hour": {"type": "number", "minimum": 0, "maximum": 24, "description": "draw and profile: the hour of the sun's light instead of the scenario's"},
                "camera": {"type": "string", "description": "draw: the camera instead of the scenario's, as its `camera:` line: view=<east>,<north>,<metres across> tilt=<degrees> turn=<degrees>"},
            },
            "required": ["action"],
            "additionalProperties": false,
        }),
    }
}

/// The `world` tool's schema with a property for each value of the weather that can be held.
fn with_the_weather(mut schema: Value) -> Value {
    for quantity in Quantity::ALL {
        let mut property = json!({"type": "number", "description": quantity.meaning()});
        // a direction goes round: any number of degrees is one
        if quantity != Quantity::WindFrom {
            let [least, most] = quantity.range();
            property["minimum"] = json!(least);
            property["maximum"] = json!(most);
        }
        schema["properties"][quantity.name()] = property;
    }
    schema
}

/// An example call's arguments, which the tests read with the tool's own arguments type.
pub fn example(tool: Tool) -> Value {
    match tool {
        Tool::View => json!({"east": 334, "north": -345, "metres": 120, "tilt": 55, "turn": 0}),
        Tool::Screenshot => json!({"width": 960, "height": 600}),
        Tool::Probe => json!({"east": 334, "north": -345}),
        Tool::Pointer | Tool::Undo => json!({}),
        Tool::World => {
            json!({"wind_speed": 8, "wind_from": 225, "time": 12.5, "paused": true, "debug": "flow"})
        }
        Tool::Map => json!({"water_features": true}),
        Tool::Paint => json!({"tool": "wood", "row": 3, "column": 4}),
        Tool::Way => {
            json!({"kind": "footpath", "points": [[300, -340], [320, -335], [340, -338]]})
        }
        Tool::EraseWay => json!({"at": [320, -335], "radius": 4}),
        Tool::Storm => json!({"days": 1}),
        Tool::Start => json!({"coast": "cornish", "seed": 2, "columns": 44, "rows": 36}),
        Tool::Choose => json!({"choice": "footpath"}),
        Tool::Drag => json!({"button": "left", "pixels": [[400, 300], [460, 320], [520, 310]]}),
        Tool::Stats => json!({"parts": true}),
        Tool::Spawn => json!({"what": "herring-gull", "at": [334, -345], "size": 3}),
        Tool::Sound => json!({"at": [120, -80], "facing": 270, "waves": 1}),
        Tool::Bench => json!({"action": "draw", "scenario": "pond-tiles", "time": 0}),
    }
}
