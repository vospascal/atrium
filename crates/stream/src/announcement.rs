//! One service a device announces on the local network (DNS-SD): what any
//! browser hands on, whichever platform found it.

use std::collections::BTreeMap;
use std::net::IpAddr;

/// One announced service, resolved.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Announcement {
    /// The service type, such as `_airplay._tcp.local.`.
    pub(crate) service: String,
    /// The instance's own name, before the service type ("Living Room").
    pub(crate) instance: String,
    pub(crate) host: String,
    pub(crate) addresses: Vec<IpAddr>,
    pub(crate) port: u16,
    /// Its TXT record, keys in lower case.
    pub(crate) text: BTreeMap<String, String>,
}

impl Announcement {
    /// The TXT value of `key`, if it has one that is not empty.
    pub(crate) fn value(&self, key: &str) -> Option<&str> {
        self.text
            .get(key)
            .map(String::as_str)
            .filter(|value| !value.is_empty())
    }
}

/// The AirPlay service, sound, video and pictures.
pub(crate) const AIRPLAY: &str = "_airplay._tcp.local.";
/// AirPlay's older sound-only service ("Remote Audio Output Protocol"),
/// which every AirPlay speaker still announces beside it, or alone.
pub(crate) const RAOP: &str = "_raop._tcp.local.";
/// Google Cast.
pub(crate) const CAST: &str = "_googlecast._tcp.local.";

/// Every service the receivers are found by.
pub(crate) const SERVICES: [&str; 3] = [AIRPLAY, RAOP, CAST];
