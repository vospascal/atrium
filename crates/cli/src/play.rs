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

/// Play `config` on the AirPlay receiver whose name holds `name`, in stereo,
/// until interrupted. The engine renders with no device, as fast as the
/// stream lets it: the stream holds it to real time.
fn play_on_receiver(
    mut config: SceneConfig,
    name: &str,
    arguments: &Arguments,
) -> Result<(), String> {
    println!("Looking for `{name}` on the network…");
    let wanted = name.to_lowercase();
    let receivers = atrium_stream::receivers(std::time::Duration::from_secs(3))
        .map_err(|error| error.to_string())?;
    let receiver = receivers
        .iter()
        .find(|receiver| receiver.name.to_lowercase().contains(&wanted))
        .ok_or_else(|| {
            let names: Vec<&str> = receivers
                .iter()
                .map(|receiver| receiver.name.as_str())
                .collect();
            format!(
                "no receiver named like `{name}` answered; found: {}",
                if names.is_empty() {
                    "none".to_owned()
                } else {
                    names.join(", ")
                }
            )
        })?;
    // Two channels: binaural if asked, else the scene's own speakers drawn
    // as a stereo pair.
    atrium_session::fit_to_stereo(&mut config);
    let sample_rate = atrium_stream::Stream::SAMPLE_RATE;
    let block_frames = 352;
    let engine =
        Engine::stepped(config, sample_rate, block_frames).map_err(|error| error.to_string())?;
    if let Some(full_scale_db_spl) = arguments.full_scale_db_spl {
        engine
            .execute(Command::OutputCalibration {
                full_scale_db_spl: Some(full_scale_db_spl),
            })
            .map_err(|error| error.to_string())?;
    }
    // Ctrl+C ends the loop, so the stream is dropped and says goodbye to the
    // receiver instead of leaving it to notice the silence.
    let interrupted = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    {
        let interrupted = interrupted.clone();
        ctrlc::set_handler(move || {
            interrupted.store(true, std::sync::atomic::Ordering::Relaxed);
        })
        .map_err(|error| format!("Ctrl+C could not be caught: {error}"))?;
    }
    let mut stream = atrium_stream::Stream::open(receiver)?;
    println!(
        "Playing on {} (AirPlay 2, stereo, at the receiver's own volume) until Ctrl+C.",
        receiver.name
    );
    while !interrupted.load(std::sync::atomic::Ordering::Relaxed) {
        let frames = engine.advance_frames(block_frames);
        stream.write(&frames)?;
    }
    drop(stream);
    println!("Stopped; {} was told.", receiver.name);
    Ok(())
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
    if let Some(name) = &arguments.receiver {
        return play_on_receiver(config, name, &arguments);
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
