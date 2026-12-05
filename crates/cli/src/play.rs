//! `atrium-cli play`: a scene on the sound device, from a terminal.
//!
//! The same session the app plays (`Engine`, on the device), with what the
//! terminal has to offer: headphones, a head tracker, a dashboard of the
//! output, span profiling, and the control channel, so a program can drive
//! this session while it is heard (`atrium-cli send`).

mod arguments;
#[cfg(feature = "tui")]
mod dashboard;
#[cfg(feature = "profiler")]
mod profiler;

use atrium::config::SceneConfig;
use atrium_session::{Command, Engine};

use arguments::{parse, Arguments, USAGE};

/// How often the dashboard is drawn.
#[cfg(feature = "tui")]
const DASHBOARD_PERIOD: std::time::Duration = std::time::Duration::from_millis(66);

/// `atrium-cli play`: the arguments after the subcommand. The exit code.
pub fn main(arguments: &[String]) -> i32 {
    if arguments
        .iter()
        .any(|argument| argument == "--help" || argument == "-h")
    {
        print!("{USAGE}");
        return 0;
    }
    let arguments = match parse(arguments) {
        Ok(arguments) => arguments,
        Err(message) => {
            eprintln!("atrium-cli play: {message}\n\n{USAGE}");
            return 2;
        }
    };
    match play(arguments) {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("atrium-cli play: {message}");
            1
        }
    }
}

fn play(arguments: Arguments) -> Result<(), String> {
    #[cfg(feature = "profiler")]
    let _profiler = arguments
        .profile
        .as_deref()
        .map(profiler::start)
        .transpose()?;
    #[cfg(not(feature = "profiler"))]
    if arguments.profile.is_some() {
        return Err(
            "this build has no profiler: build with `cargo run --release -p atrium-cli \
             --features profiler -- play …`"
                .into(),
        );
    }
    #[cfg(not(feature = "tui"))]
    if arguments.dashboard {
        return Err("this build has no terminal dashboard: build with the `tui` feature".into());
    }

    println!("Loading scene: {}", arguments.scene);
    let mut config = SceneConfig::load(&arguments.scene).map_err(|error| error.to_string())?;
    // Any scene, heard binaurally, whatever speakers it names.
    if arguments.headphones {
        config = config.for_headphones();
    }
    let engine = Engine::on_device(config).map_err(|error| error.to_string())?;

    // Held until exit, with the engine, so a bridge it started stops with it.
    if let Some(tracker) = arguments.head_tracker {
        engine
            .execute(Command::ListenerHeadTracker {
                tracker: Some(tracker),
            })
            .map_err(|error| error.to_string())?;
    }
    if let Some(full_scale_db_spl) = arguments.full_scale_db_spl {
        engine
            .execute(Command::OutputCalibration {
                full_scale_db_spl: Some(full_scale_db_spl),
            })
            .map_err(|error| error.to_string())?;
        println!("Calibrated: full scale plays at {full_scale_db_spl} dB SPL");
    }
    if let Some(control) = arguments.control {
        let port = engine
            .clone()
            .start_control(control.port, control.read_root, control.write_root)
            .map_err(|error| error.to_string())?;
        println!("Control channel: 127.0.0.1:{port}");
    }

    println!();
    println!("=== Atrium Spatial Audio ===");
    println!("Scene: {}", arguments.scene);
    if arguments.dashboard {
        println!("Terminal dashboard: active");
    }
    println!();

    #[cfg(feature = "tui")]
    if arguments.dashboard {
        let mut dashboard = dashboard::Dashboard::new(&arguments.scene);
        loop {
            std::thread::sleep(DASHBOARD_PERIOD);
            if let Some(telemetry) = engine.latest_telemetry() {
                dashboard.show(&engine, &telemetry);
            }
        }
    }
    // The session plays on its own threads; this one only has to stay.
    loop {
        std::thread::park();
    }
}
