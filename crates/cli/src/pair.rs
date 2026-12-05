//! `atrium-cli pair`: a lasting pairing with an AirPlay video input (an
//! Apple TV), made once with the PIN it shows and kept for every later
//! `play --receiver`.

const USAGE: &str = "\
usage: atrium-cli pair <name>

Pair with the AirPlay video input (an Apple TV) whose name holds <name>: it shows a PIN on its
screen; type it here. The pairing is kept for this user (in Application Support on macOS), so
`atrium-cli play --receiver <name>` can send it surround sound from then on. Music inputs (an
AirPlay receiver's own input) need no pairing.
";

pub fn main(arguments: &[String]) -> i32 {
    let name = match arguments {
        [flag] if flag == "--help" || flag == "-h" => {
            print!("{USAGE}");
            return 0;
        }
        [name] => name,
        _ => {
            eprint!("{USAGE}");
            return 2;
        }
    };
    match pair(name) {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("atrium-cli pair: {message}");
            1
        }
    }
}

fn pair(name: &str) -> Result<(), String> {
    println!("Looking for `{name}` on the network…");
    let receiver = crate::receivers::find(name)?;
    if receiver.route != atrium_stream::Route::AirPlayVideo {
        return Err(format!(
            "{} is not an AirPlay video input; it needs no pairing",
            receiver.name
        ));
    }
    let pairing = atrium_stream::Pairing::start(&receiver)?;
    println!(
        "{} is showing a PIN; type it and press return:",
        receiver.name
    );
    let mut pin = String::new();
    std::io::stdin()
        .read_line(&mut pin)
        .map_err(|error| error.to_string())?;
    let credentials = pairing.finish(&pin)?;
    let path = atrium_stream::Pairings::standard()?.keep(&receiver, &credentials)?;
    println!("Paired with {}; kept in {}", receiver.name, path.display());
    Ok(())
}
