//! `atrium-cli pair`: a lasting pairing with an AirPlay receiver that asks
//! for a PIN (an Apple TV, or a speaker whose flags say so), made once and
//! kept for every later `play --receiver`.

const USAGE: &str = "\
usage: atrium-cli pair <name>

Pair with the AirPlay receiver whose name holds <name> and asks for a PIN: an Apple TV shows one
on its screen; a speaker without a screen has the one set in its own app. Type it here. The
pairing is kept for this user (in Application Support on macOS), so `atrium-cli play --receiver
<name>` plays on it from then on. `atrium-cli receivers` says which ask; the rest need no
pairing.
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
    if !receiver.route.pairs_with_pin() {
        return Err(format!(
            "{} asks for no PIN; it needs no pairing",
            receiver.name
        ));
    }
    let pairing = atrium_stream::Pairing::start(&receiver)?;
    println!(
        "Type the PIN {} shows (or the one set in its app) and press return:",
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
