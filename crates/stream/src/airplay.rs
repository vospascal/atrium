//! AirPlay receivers from their announcements.
//!
//! A device announces `_airplay._tcp` (its `features` say what it takes) and
//! usually `_raop._tcp` beside it, named `<MAC>@<name>`; an old speaker may
//! announce only the second. Both are one receiver, matched by MAC address.
//!
//! The `features` bits used, where the open AirPlay specification
//! (openairplay.github.io/airplay-spec/features.html) and pyatv's flags
//! agree: 0 video, 4 HTTP live streams (the page; pyatv does not name it),
//! 9 audio, 43 system pairing and 46 HomeKit pairing.

use crate::announcement::{Announcement, AIRPLAY, RAOP};
use crate::api::{Protocol, Receiver, Route};

const VIDEO: u64 = 1 << 0;
const HTTP_LIVE_STREAMS: u64 = 1 << 4;
const SYSTEM_PAIRING: u64 = 1 << 43;
const HOMEKIT_PAIRING: u64 = 1 << 46;

/// The `features` TXT value as one 64-bit mask: "0x5A7FFFF7,0x1E" is the low
/// 32 bits, a comma, and the high 32. `None` when it is not hexadecimal.
pub(crate) fn features(value: &str) -> Option<u64> {
    let mut halves = value.split(',').map(|half| {
        let digits = half.trim();
        let digits = digits
            .strip_prefix("0x")
            .or_else(|| digits.strip_prefix("0X"))
            .unwrap_or(digits);
        u32::from_str_radix(digits, 16).ok()
    });
    let low = halves.next()??;
    let high = match halves.next() {
        Some(half) => half?,
        None => 0,
    };
    if halves.next().is_some() {
        return None;
    }
    Some(u64::from(low) | (u64::from(high) << 32))
}

/// How a device whose `features` are `mask` takes sound.
pub(crate) fn route(mask: u64) -> Route {
    if mask & VIDEO != 0 && mask & HTTP_LIVE_STREAMS != 0 {
        Route::AirPlayVideo
    } else {
        Route::AirPlayAudio {
            asks_to_pair: mask & (SYSTEM_PAIRING | HOMEKIT_PAIRING) != 0,
        }
    }
}

/// A MAC address as twelve upper-case hex digits, whichever way it is written.
fn mac_digits(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_hexdigit)
        .map(|letter| letter.to_ascii_uppercase())
        .collect()
}

/// Every AirPlay receiver among `announcements`, one per device.
pub(crate) fn receivers(announcements: &[Announcement]) -> Vec<Receiver> {
    let mut found: Vec<Receiver> = announcements
        .iter()
        .filter(|announcement| announcement.service == AIRPLAY)
        .map(|announcement| {
            let mask = announcement
                .value("features")
                .and_then(features)
                .unwrap_or(0);
            Receiver {
                name: announcement.instance.clone(),
                protocol: Protocol::AirPlay,
                route: route(mask),
                model: announcement.value("model").map(str::to_owned),
                id: announcement
                    .value("deviceid")
                    .map_or_else(|| announcement.instance.clone(), mac_digits),
                host: announcement.host.clone(),
                addresses: announcement.addresses.clone(),
                port: announcement.port,
            }
        })
        .collect();
    for announcement in announcements
        .iter()
        .filter(|announcement| announcement.service == RAOP)
    {
        let (mac, name) = announcement
            .instance
            .split_once('@')
            .unwrap_or(("", announcement.instance.as_str()));
        let id = mac_digits(mac);
        if found
            .iter()
            .any(|receiver| !id.is_empty() && receiver.id == id)
        {
            continue;
        }
        found.push(Receiver {
            name: name.to_owned(),
            protocol: Protocol::AirPlay,
            route: Route::AirPlayAudio {
                asks_to_pair: false,
            },
            model: announcement.value("am").map(str::to_owned),
            id: if id.is_empty() { name.to_owned() } else { id },
            host: announcement.host.clone(),
            addresses: announcement.addresses.clone(),
            port: announcement.port,
        });
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Layout;

    fn announced(service: &str, instance: &str, text: &[(&str, &str)]) -> Announcement {
        Announcement {
            service: service.to_owned(),
            instance: instance.to_owned(),
            host: "device.local.".to_owned(),
            port: 7000,
            text: text
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
            ..Announcement::default()
        }
    }

    #[test]
    fn features_are_low_then_high_32_bits() {
        assert_eq!(features("0x39f7"), Some(0x39f7));
        assert_eq!(features("0x5A7FFFF7,0x1E"), Some(0x1E_5A7F_FFF7));
        assert_eq!(features(" 0X10 , 0x1 "), Some((1 << 32) | 0x10));
        assert_eq!(features("loud"), None);
        assert_eq!(features("0x1,0x2,0x3"), None);
    }

    /// The specification's own example, an AppleTV2,1 (features 0x39f7):
    /// video and live streams, so a video input that can be sent 5.1.
    #[test]
    fn an_apple_tv_takes_a_stream_as_video() {
        assert_eq!(route(0x39f7), Route::AirPlayVideo);
        assert_eq!(route(0x39f7).layouts()[0], Layout::FIVE_ONE);
    }

    /// Audio, buffered audio and HomeKit pairing but no video, as an AirPlay 2
    /// speaker or receiver announces: two channels, and it asks to pair.
    #[test]
    fn a_speaker_is_a_music_input_that_may_ask_to_pair() {
        let speaker = (1 << 9) | (1 << 40) | (1 << 41) | (1 << 46);
        assert_eq!(route(speaker), Route::AirPlayAudio { asks_to_pair: true });
        assert_eq!(route(speaker).layouts(), &[Layout::STEREO]);
        assert_eq!(
            route(1 << 9),
            Route::AirPlayAudio {
                asks_to_pair: false
            }
        );
        // Pictures without live streams are not a video input for sound.
        assert!(matches!(route(1 << 0), Route::AirPlayAudio { .. }));
    }

    /// What the two receivers on the first network this ran on announce
    /// (2026-12-05, read with `dns-sd -L`): a Denon AVR-X2800H, AirPlay 2
    /// with no video (a music input that asks to pair), and an Apple TV HD
    /// (AppleTV5,3) with video and live streams (a video input).
    #[test]
    fn a_denon_receiver_is_stereo_and_an_apple_tv_takes_five_one() {
        let denon = features("0x445F8A00,0x801C340").expect("hex");
        assert_eq!(route(denon), Route::AirPlayAudio { asks_to_pair: true });
        let apple_tv = features("0x5A7FDFD5,0x3C175FDE").expect("hex");
        assert_eq!(route(apple_tv), Route::AirPlayVideo);
        assert_eq!(
            route(apple_tv).layouts(),
            &[Layout::FIVE_ONE, Layout::FOUR_ONE, Layout::STEREO]
        );
    }

    /// One device announced twice is one receiver; a speaker that announces
    /// only the sound service is one too, named after the `@`.
    #[test]
    fn the_two_services_of_one_device_are_one_receiver() {
        let receivers = receivers(&[
            announced(
                AIRPLAY,
                "Denon AVR-X2800H",
                &[
                    ("deviceid", "00:05:CD:AA:BB:CC"),
                    ("features", "0x445F8A00,0x801C340"),
                    ("model", "AVR-X2800H"),
                ],
            ),
            announced(RAOP, "0005CDAABBCC@Denon AVR-X2800H", &[("ch", "2")]),
            announced(RAOP, "112233445566@Kitchen", &[("am", "AirPort10,115")]),
        ]);
        assert_eq!(receivers.len(), 2);
        assert_eq!(receivers[0].name, "Denon AVR-X2800H");
        assert_eq!(receivers[0].id, "0005CDAABBCC");
        assert_eq!(receivers[0].model.as_deref(), Some("AVR-X2800H"));
        assert_eq!(receivers[0].best_layout(), Layout::STEREO);
        assert_eq!(receivers[1].name, "Kitchen");
        assert_eq!(receivers[1].model.as_deref(), Some("AirPort10,115"));
    }
}
