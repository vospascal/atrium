//! Listening to the local network's announcements (multicast DNS, DNS-SD)
//! for a while: the one part of finding receivers that needs a network.

use std::collections::BTreeMap;
use std::fmt;
use std::time::{Duration, Instant};

use mdns_sd::{instance_name_unescaped, ServiceDaemon, ServiceEvent};

use crate::announcement::{Announcement, SERVICES};

/// Why the network could not be listened to.
#[derive(Debug)]
pub struct BrowseError(String);

impl fmt::Display for BrowseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "could not listen to the local network: {}",
            self.0
        )
    }
}

impl std::error::Error for BrowseError {}

/// Every receiver service announced and resolved within `listening`.
/// A device answers within a second or so of being asked; one that is
/// asleep may take longer, or not answer.
pub(crate) fn announcements(listening: Duration) -> Result<Vec<Announcement>, BrowseError> {
    let daemon = ServiceDaemon::new().map_err(|error| BrowseError(error.to_string()))?;
    let events = SERVICES
        .iter()
        .map(|service| daemon.browse(service))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| BrowseError(error.to_string()))?;
    let deadline = Instant::now() + listening;
    // Keyed by full name: a device that answers twice is kept once, as it
    // answered last.
    let mut found = BTreeMap::new();
    while Instant::now() < deadline {
        for receiver in &events {
            while let Ok(event) = receiver.try_recv() {
                if let ServiceEvent::ServiceResolved(service) = event {
                    let announcement = Announcement {
                        service: service.ty_domain.clone(),
                        instance: instance_name_unescaped(&service.fullname),
                        host: service.host.clone(),
                        addresses: {
                            let mut addresses: Vec<_> = service
                                .addresses
                                .iter()
                                .map(|address| address.to_ip_addr())
                                .collect();
                            addresses.sort();
                            addresses
                        },
                        port: service.port,
                        text: service
                            .txt_properties
                            .iter()
                            .map(|property| {
                                (
                                    property.key().to_ascii_lowercase(),
                                    property.val_str().to_owned(),
                                )
                            })
                            .collect(),
                    };
                    found.insert(service.fullname.clone(), announcement);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    // The daemon's thread ends on its own; what it says on the way out does
    // not change what was found.
    let _ = daemon.shutdown();
    Ok(found.into_values().collect())
}
