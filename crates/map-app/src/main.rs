//! `atrium-map`: the hex-tile landscape map in a window, to paint tiles on.
//! This file only reads the command line and starts one of the two things the
//! app can do; see `README.md` beside this crate.

// the `world` tool's schema is one `json!` of many properties
#![recursion_limit = "256"]

mod animals;
mod app;
mod bench;
mod birds;
mod by_size;
mod camera;
mod camera_input;
mod carr;
mod carried;
mod chunks;
mod clarity;
mod clock;
mod clouds;
mod command_line;
mod control;
mod creature;
mod day_panel;
mod day_panel_svg;
mod daytime;
mod debug_view;
mod derived;
mod detail;
mod dew_shade;
mod dike;
mod dunes;
mod even_ground;
mod extent;
mod far_ground;
#[cfg(test)]
mod fixtures;
mod fog;
mod fog_field;
mod frame_rate;
mod frame_spans;
mod geometry;
mod gesture;
mod gpu;
mod ground;
mod ground_shadow;
mod grounds_gpu;
mod gusts;
mod haze;
mod headless;
mod held;
mod hidden;
mod history;
mod hover;
mod image;
mod land;
mod landmarks;
mod layers;
mod layers_svg;
mod look;
mod look_pipelines;
mod looks;
mod map_file;
mod model;
mod offscreen;
mod page_frame;
mod palette;
mod palette_svg;
mod parallel;
mod pass_timer;
mod passes;
mod passes_gpu;
mod path_preview;
mod path_snap;
mod path_tool;
mod picture;
mod piece_draw;
mod pin;
mod pipeline;
mod plan;
mod plants;
mod plants_shader;
mod props;
mod puddles;
mod rain;
mod rasterise;
mod renderer;
mod requests;
mod rim;
mod rock;
mod sand;
mod scale_bar;
mod scale_bar_svg;
mod scene;
mod screen;
#[cfg(test)]
mod sea_current;
mod seams;
mod session;
mod shaders;
mod shadow_bar;
mod shadow_count;
mod shelter;
mod shortcut;
mod shown_page;
mod sight;
mod skeleton;
mod sky;
mod slate_stone;
mod sound;
mod spots;
mod stats;
mod stats_svg;
mod steep_shore;
mod storm;
mod storm_texture;
mod stroke;
mod sun;
mod sun_grid;
mod sun_grid_gpu;
mod surroundings;
mod terrain;
mod tide;
#[cfg(test)]
mod toe_tests;
mod tool;
mod tree_forms;
mod tree_species;
mod trees;
mod trees_shader;
mod tufts_gpu;
mod veil_gpu;
mod walk;
mod walls;
mod water_field;
mod water_picture;
mod water_shader;
mod wave_current;
mod waves;
mod weather;
mod wet_ground;
mod wind;
mod workers;

use std::process::ExitCode;

use command_line::Command;

fn main() -> ExitCode {
    let result = match command_line::parse(std::env::args().skip(1)) {
        Ok(Command::Window {
            source,
            timings,
            threads,
            living_water,
            weather_at,
            pins,
            control,
            sound,
            sound_on,
        }) => app::run(
            source,
            timings,
            threads,
            living_water,
            weather_at,
            pins,
            control,
            sound,
            sound_on,
        ),
        Ok(Command::SoundRender {
            source,
            pins,
            weather_at,
            birds,
            request,
        }) => sound::render_command(&source, &pins, weather_at, &birds, &request),
        Ok(Command::Forecast { from, days, pins }) => {
            print!(
                "{}",
                weather::forecast(from, 24 * days, &pins, weather::A_USUAL_MAP)
            );
            Ok(())
        }
        Ok(Command::Lightning {
            seed,
            weather,
            seconds,
            span,
            listener,
        }) => {
            print!(
                "{}",
                weather::lightning_to_come(seed, &weather, seconds, span, listener)
            );
            Ok(())
        }
        Ok(Command::Remote(remote)) => control::command::run(remote),
        Ok(Command::Picture {
            source,
            picture,
            timings,
            threads,
        }) => picture::run(&source, &picture, timings, threads),
        Ok(Command::Bench(command)) => bench::run(command),
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("atrium-map: {message}");
            ExitCode::FAILURE
        }
    }
}
