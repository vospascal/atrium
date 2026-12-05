//! `atrium-cli receivers`: the AirPlay and Google Cast receivers on the local
//! network, and which channel layouts each can be sent.

use std::time::Duration;

const USAGE: &str = "\
usage: atrium-cli receivers [--seconds <n>] [--json]

List the AirPlay and Google Cast receivers that announce themselves on the local network,
with the channel layouts each can be sent (5.1, 4.1, 2.0) and why: a music input takes two
channels, a video input (an Apple TV, a Cast device with a picture) takes a Dolby stream it
passes on over HDMI. Nothing is sent to them.

  --seconds <n>   how long to listen (default 3)
  --json          one JSON object per receiver, on a line of its own
";

/// What to check when nothing answers on macOS: a blocked network looks
/// exactly like an empty one, because macOS drops the packets silently.
const LOCAL_NETWORK_HINT: &str = "\
If there are receivers on this network, macOS may be keeping this program off it: it lets the
app a program is started from (Terminal, iTerm, Claude) find devices on the local network only
once allowed. Turn that app on in System Settings → Privacy & Security → Local Network, then run
this again.";

/// The receiver whose name holds `name` (any case), after listening for
/// three seconds; an error lists what answered.
pub(crate) fn find(name: &str) -> Result<atrium_stream::Receiver, String> {
    let wanted = name.to_lowercase();
    let receivers =
        atrium_stream::receivers(Duration::from_secs(3)).map_err(|error| error.to_string())?;
    let names: Vec<String> = receivers
        .iter()
        .map(|receiver| receiver.name.clone())
        .collect();
    receivers
        .into_iter()
        .find(|receiver| receiver.name.to_lowercase().contains(&wanted))
        .ok_or_else(|| {
            format!(
                "no receiver named like `{name}` answered; found: {}",
                if names.is_empty() {
                    "none".to_owned()
                } else {
                    names.join(", ")
                }
            )
        })
}

pub fn main(arguments: &[String]) -> i32 {
    let mut seconds = 3.0;
    let mut json = false;
    let mut remaining = arguments.iter();
    while let Some(argument) = remaining.next() {
        match argument.as_str() {
            "--help" | "-h" => {
                print!("{USAGE}");
                return 0;
            }
            "--json" => json = true,
            "--seconds" => match remaining.next().and_then(|text| text.parse::<f64>().ok()) {
                Some(value) if value > 0.0 && value.is_finite() => seconds = value,
                _ => {
                    eprintln!("atrium-cli receivers: --seconds takes a number above 0\n\n{USAGE}");
                    return 2;
                }
            },
            other => {
                eprintln!("atrium-cli receivers: `{other}` is not an option\n\n{USAGE}");
                return 2;
            }
        }
    }
    eprintln!("Listening for {seconds} s…");
    let receivers = match atrium_stream::receivers(Duration::from_secs_f64(seconds)) {
        Ok(receivers) => receivers,
        Err(error) => {
            eprintln!("atrium-cli receivers: {error}");
            return 1;
        }
    };
    if json {
        for receiver in &receivers {
            let mut line = serde_json::to_value(receiver).unwrap_or_default();
            line["layouts"] = receiver.layouts().iter().map(ToString::to_string).collect();
            println!("{line}");
        }
        return 0;
    }
    if receivers.is_empty() {
        println!("No AirPlay or Google Cast receiver answered within {seconds} s.");
        if cfg!(target_os = "macos") {
            println!("{LOCAL_NETWORK_HINT}");
        }
        return 0;
    }
    for receiver in &receivers {
        let layouts: Vec<String> = receiver.layouts().iter().map(ToString::to_string).collect();
        println!(
            "{}  ({}{})",
            receiver.name,
            receiver.protocol,
            receiver
                .model
                .as_deref()
                .map(|model| format!(", {model}"))
                .unwrap_or_default()
        );
        println!("  layouts  {}", layouts.join(", "));
        println!("  why      {}", receiver.route.reason());
        if receiver.route.pairs_with_pin() {
            println!(
                "  pairing  once, with a PIN: atrium-cli pair \"{}\"",
                receiver.name
            );
        }
        let addresses: Vec<String> = receiver.addresses.iter().map(ToString::to_string).collect();
        println!(
            "  at       {}:{} ({})",
            receiver.host,
            receiver.port,
            addresses.join(", ")
        );
    }
    0
}
