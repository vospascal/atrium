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

/// Play `config` on the receiver whose name holds `name` until
/// interrupted: a video input (an Apple TV) in the scene's own speaker
/// layout, a music input in stereo. The engine renders with no device, as
/// fast as the stream lets it: the stream holds it to real time.
fn play_on_receiver(config: SceneConfig, name: &str, arguments: &Arguments) -> Result<(), String> {
    println!("Looking for `{name}` on the network…");
    let receiver = crate::receivers::find(name)?;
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
    let playing = || !interrupted.load(std::sync::atomic::Ordering::Relaxed);
    if receiver.route == atrium_stream::Route::AirPlayVideo {
        play_surround(config, &receiver, arguments, playing)
    } else {
        play_stereo(config, &receiver, arguments, playing)
    }?;
    println!("Stopped; {} was told.", receiver.name);
    Ok(())
}

/// The pairing `atrium-cli pair` kept for `receiver`, which asks for a PIN.
fn kept_pairing(receiver: &atrium_stream::Receiver) -> Result<atrium_stream::Credentials, String> {
    atrium_stream::Pairings::standard()?
        .get(receiver)?
        .ok_or_else(|| {
            format!(
                "{name} is not paired yet: run `atrium-cli pair \"{name}\"` and type its PIN",
                name = receiver.name
            )
        })
}

/// What the receiver shows while `config` plays: the scene's title (from
/// its file name if it has none), by Atrium.
fn now_playing(config: &SceneConfig, arguments: &Arguments) -> atrium_stream::NowPlaying {
    atrium_stream::NowPlaying {
        title: config.summary(&arguments.scene).title,
        artist: "Atrium".to_owned(),
    }
}

/// A stepped engine for `config` at `sample_rate`, calibrated as asked.
fn stepped_engine(
    config: SceneConfig,
    sample_rate: u32,
    block_frames: usize,
    arguments: &Arguments,
) -> Result<std::sync::Arc<Engine>, String> {
    let engine =
        Engine::stepped(config, sample_rate, block_frames).map_err(|error| error.to_string())?;
    if let Some(full_scale_db_spl) = arguments.full_scale_db_spl {
        engine
            .execute(Command::OutputCalibration {
                full_scale_db_spl: Some(full_scale_db_spl),
            })
            .map_err(|error| error.to_string())?;
    }
    Ok(engine)
}

/// Two channels over AirPlay 2: binaural if asked, else the scene's own
/// speakers drawn as a stereo pair.
fn play_stereo(
    mut config: SceneConfig,
    receiver: &atrium_stream::Receiver,
    arguments: &Arguments,
    playing: impl Fn() -> bool,
) -> Result<(), String> {
    atrium_session::fit_to_stereo(&mut config);
    let now_playing = now_playing(&config, arguments);
    let block_frames = 352;
    let engine = stepped_engine(
        config,
        atrium_stream::Stream::SAMPLE_RATE,
        block_frames,
        arguments,
    )?;
    let pairing = if receiver.route.pairs_with_pin() {
        Some(kept_pairing(receiver)?)
    } else {
        None
    };
    let mut stream = atrium_stream::Stream::open(receiver, &now_playing, pairing.as_ref())?;
    println!(
        "Playing on {} (AirPlay 2, stereo, at the receiver's own volume) until Ctrl+C.",
        receiver.name
    );
    while playing() {
        stream.write(&engine.advance_frames(block_frames))?;
    }
    Ok(())
}

/// The scene's own speaker layout as live Dolby Digital, which the video
/// input fetches and hands on over HDMI. It needs a pairing kept by
/// `atrium-cli pair`.
fn play_surround(
    config: SceneConfig,
    receiver: &atrium_stream::Receiver,
    arguments: &Arguments,
    playing: impl Fn() -> bool,
) -> Result<(), String> {
    let credentials = kept_pairing(receiver)?;
    let now_playing = now_playing(&config, arguments);
    let layout = atrium_session::surround_layout(&config);
    let channels = atrium_session::engine_channels(layout)
        .ok_or_else(|| format!("the engine does not render {layout}"))?;
    // 10 ms at a time.
    let block_frames = 480;
    let engine = stepped_engine(
        config,
        atrium_stream::SurroundStream::SAMPLE_RATE,
        block_frames,
        arguments,
    )?;
    let mut stream =
        atrium_stream::SurroundStream::open(receiver, &credentials, layout, &now_playing)?;
    println!(
        "Playing on {} ({layout}, Dolby Digital over AirPlay, at the receiver's own volume) until \
         Ctrl+C. It starts in a few seconds and plays about six seconds behind.",
        receiver.name
    );
    let mut sent = Vec::with_capacity(block_frames * channels.len());
    let mut state = None;
    while playing() {
        let rendered = engine.advance_frames(block_frames);
        let width = rendered.len() / block_frames;
        sent.clear();
        for frame in rendered.chunks_exact(width) {
            sent.extend(channels.iter().map(|&channel| frame[channel]));
        }
        stream.write(&sent)?;
        if stream.state() != state.as_deref() {
            state = stream.state().map(str::to_owned);
            if let Some(state) = &state {
                println!("{}: {state}", receiver.name);
            }
        }
    }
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
