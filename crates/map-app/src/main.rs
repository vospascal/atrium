//! `atrium-map`: the hex-tile landscape map in a window, to paint tiles on.
//! This file only reads the command line and starts one of the two things the
//! app can do; see `README.md` beside this crate.

mod app;
mod camera;
mod chunks;
mod command_line;
mod detail;
mod extent;
#[cfg(test)]
mod fixtures;
mod geometry;
mod gesture;
mod gpu;
mod history;
mod image;
mod land;
mod map_file;
mod offscreen;
mod page_frame;
mod palette;
mod palette_svg;
mod parallel;
mod picture;
mod piece_draw;
mod pipeline;
mod plan;
mod rasterise;
mod renderer;
mod rim;
mod scene;
mod screen;
mod seams;
mod session;
mod shortcut;
mod shown_page;
mod sight;
mod spots;
mod stroke;
mod terrain;
mod tool;
mod trees;
mod walls;
mod workers;

use std::process::ExitCode;

use command_line::Command;

fn main() -> ExitCode {
    let result = match command_line::parse(std::env::args().skip(1)) {
        Ok(Command::Window {
            source,
            timings,
            threads,
        }) => app::run(source, timings, threads),
        Ok(Command::Picture {
            source,
            picture,
            timings,
            threads,
        }) => picture::run(&source, &picture, timings, threads),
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
