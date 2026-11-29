//! `--probe`: which parts of the render reach the file, as a list of words.

use atrium_core::probe::Probe;
use atrium_core::speaker::{channel_name, MAX_CHANNELS};

/// The probe a comma-separated list names. Naming parts lets only those
/// through; `none` lets no part through; `no-…` switches one effect off;
/// `channel=` leaves one channel alone.
pub(super) fn parse_probe(text: &str) -> Result<Probe, String> {
    let mut probe = Probe::WHOLE;
    let mut parts_named = false;
    let mut part = |probe: &mut Probe, set: fn(&mut Probe)| {
        if !parts_named {
            parts_named = true;
            probe.direct = false;
            probe.reflections = false;
            probe.reverb = false;
            probe.ambient = false;
        }
        set(probe);
    };
    for word in text
        .split(',')
        .map(str::trim)
        .filter(|word| !word.is_empty())
    {
        match word {
            "direct" => part(&mut probe, |probe| probe.direct = true),
            "reflections" => part(&mut probe, |probe| probe.reflections = true),
            "reverb" => part(&mut probe, |probe| probe.reverb = true),
            "ambient" => part(&mut probe, |probe| probe.ambient = true),
            "none" => part(&mut probe, |_| {}),
            "no-air-absorption" => probe.air_absorption = false,
            "no-moving-air" => probe.moving_air = false,
            "no-ground-effect" => probe.ground_effect = false,
            "no-wall-colour" => probe.wall_colouring = false,
            "no-near-field" => probe.near_field = false,
            "no-headphone-equalisation" => probe.headphone_equalisation = false,
            _ => match word.strip_prefix("channel=") {
                Some(channel) => probe.only_channel = Some(parse_channel(channel)?),
                None => return Err(format!("--probe does not know `{word}`")),
            },
        }
    }
    Ok(probe)
}

/// A channel by its name (L, R, C, LFE, Ls, Rs, any case) or its index.
fn parse_channel(text: &str) -> Result<u8, String> {
    if let Ok(index) = text.parse::<u8>() {
        return Ok(index);
    }
    (0..MAX_CHANNELS)
        .map(|channel| (channel, channel_name(channel)))
        .find(|(_, name)| *name != "?" && name.eq_ignore_ascii_case(text))
        .map(|(channel, _)| channel)
        .map(|channel| channel as u8)
        .ok_or_else(|| format!("`{text}` is not a channel: L, R, C, LFE, Ls, Rs or an index"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_probe_names_parts_effects_and_a_channel() {
        let probe = parse_probe("reverb,ambient,no-air-absorption,channel=Ls").expect("reads");
        assert_eq!(
            probe,
            Probe {
                direct: false,
                reflections: false,
                air_absorption: false,
                only_channel: Some(4),
                ..Probe::WHOLE
            }
        );
        let none = parse_probe("none").expect("reads");
        assert!(!none.direct && !none.reflections && !none.reverb && !none.ambient);
        assert_eq!(
            parse_probe("no-near-field,channel=1").expect("reads"),
            Probe {
                near_field: false,
                only_channel: Some(1),
                ..Probe::WHOLE
            }
        );
        assert!(parse_probe("loud").is_err());
        assert!(parse_probe("channel=Q").is_err());
    }
}
