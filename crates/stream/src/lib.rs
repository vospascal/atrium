//! Atrium's sound to receivers on the network: AirPlay and Google Cast,
//! whichever device is behind them.
//!
//! So far: which receivers are on the local network, and which channel
//! layouts each can be sent, decided from what they announce (no model
//! list). Sending comes next; `README.md` has the plan and what is known.

mod airplay;
mod announcement;
mod api;
mod browse;
mod cast;

use std::time::Duration;

pub use api::{Layout, Protocol, Receiver, Route};
pub use browse::BrowseError;

/// Every receiver that announces itself within `listening`, AirPlay before
/// Cast, each by name.
pub fn receivers(listening: Duration) -> Result<Vec<Receiver>, BrowseError> {
    Ok(receivers_in(&browse::announcements(listening)?))
}

/// The receivers `announcements` describe, AirPlay before Cast, each by name.
fn receivers_in(announcements: &[announcement::Announcement]) -> Vec<Receiver> {
    let mut found = airplay::receivers(announcements);
    found.extend(cast::receivers(announcements));
    found.sort_by(|first, second| {
        (first.protocol, first.name.to_lowercase())
            .cmp(&(second.protocol, second.name.to_lowercase()))
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use announcement::{Announcement, AIRPLAY, CAST};

    #[test]
    fn airplay_comes_before_cast_and_names_are_in_order() {
        let announced = |service: &str, instance: &str, port: u16| Announcement {
            service: service.to_owned(),
            instance: instance.to_owned(),
            port,
            ..Announcement::default()
        };
        let names: Vec<_> = receivers_in(&[
            announced(CAST, "kitchen", 8009),
            announced(AIRPLAY, "Living Room", 7000),
            announced(AIRPLAY, "bedroom", 7000),
        ])
        .into_iter()
        .map(|receiver| (receiver.protocol, receiver.name))
        .collect();
        assert_eq!(
            names,
            [
                (Protocol::AirPlay, "bedroom".to_owned()),
                (Protocol::AirPlay, "Living Room".to_owned()),
                (Protocol::Cast, "kitchen".to_owned()),
            ]
        );
    }
}
