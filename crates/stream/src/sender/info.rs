//! A receiver asked directly, for a network where announcements do not
//! arrive (a blocked multicast, a VPN, another subnet): `GET /info` on its
//! AirPlay port, which an AirPlay 2 receiver answers before any pairing with
//! a binary plist of what it would announce. pyatv asks the same way.
//!
//! The answer is turned into the [`Announcement`] the network would have
//! given, so a receiver found this way is judged as one found by listening.

use std::collections::BTreeMap;
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use super::plist::{self, Value};
use super::rtsp::Rtsp;
use crate::announcement::{Announcement, AIRPLAY};

/// Ask the receiver at `address` what it is.
pub(crate) fn ask(address: SocketAddr) -> Result<Announcement, String> {
    let tcp = TcpStream::connect_timeout(&address, Duration::from_secs(3))
        .map_err(|error| format!("nothing answered at {address}: {error}"))?;
    tcp.set_read_timeout(Some(Duration::from_secs(3)))
        .map_err(|error| error.to_string())?;
    let reply = Rtsp::new(tcp).request("GET", "/info", &[], &[])?;
    let info = plist::decode(&reply.body)
        .ok_or_else(|| format!("{address} answered, but not as an AirPlay receiver does"))?;
    announcement(&info, address).ok_or_else(|| format!("{address} answered, but gave no name"))
}

/// What `info` (a `GET /info` answer from `address`) says, as the network
/// would have announced it; `None` without a name.
fn announcement(info: &Value, address: SocketAddr) -> Option<Announcement> {
    let text_of = |key: &str| match info.get(key)? {
        Value::String(text) => Some(text.clone()),
        _ => None,
    };
    let name = text_of("name").filter(|name| !name.is_empty())?;
    let mut text = match info.get("txtAirPlay") {
        Some(Value::Data(record)) => txt_record(record),
        _ => BTreeMap::new(),
    };
    if let Some(features) = info.get("features").and_then(Value::integer) {
        let features = features as u64;
        text.entry("features".to_owned())
            .or_insert_with(|| format!("0x{:X},0x{:X}", features & 0xFFFF_FFFF, features >> 32));
    }
    if let Some(flags) = info.get("statusFlags").and_then(Value::integer) {
        text.entry("flags".to_owned())
            .or_insert_with(|| format!("0x{flags:X}"));
    }
    for (key, field) in [("model", "model"), ("deviceid", "deviceID")] {
        if let Some(value) = text_of(field) {
            text.entry(key.to_owned()).or_insert(value);
        }
    }
    Some(Announcement {
        service: AIRPLAY.to_owned(),
        instance: name,
        host: address.ip().to_string(),
        addresses: vec![address.ip()],
        port: address.port(),
        text,
    })
}

/// A DNS TXT record (each entry a length byte, then `key=value`), keys in
/// lower case as the network browser hands them on.
fn txt_record(record: &[u8]) -> BTreeMap<String, String> {
    let mut entries = BTreeMap::new();
    let mut rest = record;
    while let Some((&length, after)) = rest.split_first() {
        let Some(entry) = after.get(..usize::from(length)) else {
            break;
        };
        let entry = String::from_utf8_lossy(entry);
        let (key, value) = entry.split_once('=').unwrap_or((&entry, ""));
        entries.insert(key.to_lowercase(), value.to_owned());
        rest = &after[usize::from(length)..];
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address() -> SocketAddr {
        "192.168.1.3:7000".parse().expect("an address")
    }

    fn info(entries: Vec<(&'static str, Value)>) -> Value {
        plist::dictionary(entries)
    }

    /// The Denon's own announcement (features, flags 0x4), given as `/info`
    /// fields: the same music input, with no PIN, at the asked address.
    #[test]
    fn an_answer_is_judged_as_an_announcement_would_be() {
        let answer = info(vec![
            ("name", Value::String("Denon AVR-X2800H".into())),
            ("model", Value::String("AVR-X2800H".into())),
            ("deviceID", Value::String("8C:A9:6F:35:F0:3B".into())),
            ("features", Value::Integer(0x0801_C340_445F_8A00)),
            ("statusFlags", Value::Integer(0x4)),
            ("initialVolume", Value::Unread),
        ]);
        let announced = announcement(&answer, address()).expect("named");
        assert_eq!(announced.value("features"), Some("0x445F8A00,0x801C340"));
        assert_eq!(announced.value("flags"), Some("0x4"));
        let receiver = crate::airplay::receivers(&[announced]).remove(0);
        assert_eq!(receiver.name, "Denon AVR-X2800H");
        assert_eq!(receiver.id, "8CA96F35F03B");
        assert_eq!(
            receiver.route,
            crate::Route::AirPlayAudio { needs_pin: false }
        );
        assert_eq!(
            (receiver.addresses[0], receiver.port),
            (address().ip(), 7000)
        );
    }

    /// The raw TXT record, when given, says it all; the plain fields only
    /// fill what it leaves out.
    #[test]
    fn the_txt_record_comes_first() {
        let mut record = Vec::new();
        for entry in [
            "features=0x5A7FDFD5,0x3C175FDE",
            "flags=0x100644",
            "Model=AppleTV5,3",
        ] {
            record.push(entry.len() as u8);
            record.extend_from_slice(entry.as_bytes());
        }
        let answer = info(vec![
            ("name", Value::String("Living Room".into())),
            ("txtAirPlay", Value::Data(record)),
            ("statusFlags", Value::Integer(0)),
        ]);
        let announced = announcement(&answer, address()).expect("named");
        assert_eq!(announced.value("flags"), Some("0x100644"));
        assert_eq!(announced.value("model"), Some("AppleTV5,3"));
        let receiver = crate::airplay::receivers(&[announced]).remove(0);
        assert_eq!(receiver.route, crate::Route::AirPlayVideo);
    }

    #[test]
    fn no_name_is_no_receiver_and_a_cut_record_stops_cleanly() {
        assert!(announcement(&info(vec![("features", Value::Integer(1))]), address()).is_none());
        assert_eq!(txt_record(&[9, b'a', b'=']).len(), 0);
    }
}
