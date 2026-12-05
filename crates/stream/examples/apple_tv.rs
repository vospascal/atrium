//! Pair with an Apple TV and have it play a URL, to try the video route by
//! hand:
//!
//! ```sh
//! cargo run -p atrium-stream --example apple_tv -- pair "Living Room" pairing.txt   # type the PIN it shows
//! cargo run -p atrium-stream --example apple_tv -- play "Living Room" pairing.txt http://…/walk51.mp4 30
//! cargo run --release -p atrium-stream --example apple_tv -- live "Living Room" pairing.txt 30 [5.1]   # a soft beep walking the channels
//! ```

use std::time::Duration;

use atrium_stream::{Credentials, Layout, NowPlaying, Pairing, Playback, Receiver, SurroundStream};

fn find(name: &str) -> Result<Receiver, String> {
    atrium_stream::receivers(Duration::from_secs(3))
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|receiver| receiver.name == name)
        .ok_or_else(|| format!("no receiver called {name} answered"))
}

fn main() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["pair", name, path] => {
            let pairing = Pairing::start(&find(name)?)?;
            println!("{name} is showing a PIN; type it and press return:");
            let mut pin = String::new();
            std::io::stdin()
                .read_line(&mut pin)
                .map_err(|error| error.to_string())?;
            let credentials = pairing.finish(&pin)?;
            std::fs::write(path, credentials.to_text()).map_err(|error| error.to_string())?;
            println!("paired; kept in {path}");
        }
        ["play", name, path, url, seconds] => {
            let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
            let credentials = Credentials::from_text(&text)?;
            let mut playback = Playback::start(&find(name)?, &credentials, url)?;
            let seconds: u64 = seconds.parse().map_err(|_| "seconds: a whole number")?;
            for _ in 0..seconds {
                std::thread::sleep(Duration::from_secs(1));
                match playback.info() {
                    Ok(info) => println!("{info:?}"),
                    Err(error) => println!("{error}"),
                }
            }
        }
        ["live", name, path, seconds, ref layout @ ..] => {
            let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
            let credentials = Credentials::from_text(&text)?;
            let layout: Layout = match layout {
                [] => Layout::FIVE_ONE,
                [layout] => layout.parse().map_err(|error| format!("{error}"))?,
                _ => return Err("one layout at most".into()),
            };
            let now_playing = NowPlaying {
                title: "Channel check".to_owned(),
                artist: "Atrium".to_owned(),
            };
            let mut stream = SurroundStream::open(&find(name)?, &credentials, layout, &now_playing)?;
            let seconds: u64 = seconds.parse().map_err(|_| "seconds: a whole number")?;
            let rate = SurroundStream::SAMPLE_RATE as usize;
            let channels = layout.channels();
            // Where the LFE is in the input order: after L, R and C, if any.
            let lfe = layout
                .lfe
                .then(|| channels - 1 - surrounds(layout));
            let mut block = vec![0.0f32; 480 * channels];
            let mut state = None;
            for frame_number in (0..seconds as usize * rate).step_by(480) {
                for (offset, frame) in block.chunks_exact_mut(channels).enumerate() {
                    let time = (frame_number + offset) as f64 / rate as f64;
                    // Each channel in turn, a second each with a gap; the LFE lower.
                    let channel = (time as usize) % channels;
                    let frequency = if Some(channel) == lfe { 60.0 } else { 440.0 };
                    let sounding = time.fract() < 0.7;
                    frame.fill(0.0);
                    if sounding {
                        frame[channel] = 0.3 * (std::f64::consts::TAU * frequency * time).sin() as f32;
                    }
                }
                stream.write(&block)?;
                if stream.state() != state.as_deref() {
                    state = stream.state().map(str::to_owned);
                    println!("{:.1} s: {state:?}", frame_number as f64 / rate as f64);
                }
            }
        }
        _ => {
            return Err(
                "usage: apple_tv pair NAME FILE | play NAME FILE URL SECONDS | live NAME FILE SECONDS [LAYOUT]"
                    .into(),
            )
        }
    }
    Ok(())
}

/// Surround channels in `layout`.
fn surrounds(layout: Layout) -> usize {
    match layout.surround {
        atrium_stream::Surround::None => 0,
        atrium_stream::Surround::Single => 1,
        atrium_stream::Surround::Pair => 2,
    }
}
