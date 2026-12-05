//! Google Cast receivers from their announcements.
//!
//! The TXT record's `ca` is a decimal mask of what the device has
//! (pychromecast's `CastCapability`): 1 video out, 4 audio out, 32 a
//! multi-room group. `fn` is the name it is given, `md` its model, `id` a
//! UUID. A group answers on a port of its own, not 8009; pychromecast reads
//! that as a group too.

use crate::announcement::{Announcement, CAST};
use crate::api::{Protocol, Receiver, Route};

const VIDEO_OUT: u32 = 1 << 0;
const MULTIZONE_GROUP: u32 = 1 << 5;

/// The port a single Cast device listens on.
const DEVICE_PORT: u16 = 8009;

/// How a device with capabilities `mask`, listening on `port`, takes sound.
pub(crate) fn route(mask: u32, port: u16) -> Route {
    if mask & MULTIZONE_GROUP != 0 || port != DEVICE_PORT {
        Route::CastGroup
    } else if mask & VIDEO_OUT != 0 {
        Route::CastVideo
    } else {
        Route::CastAudio
    }
}

/// Every Cast receiver among `announcements`.
pub(crate) fn receivers(announcements: &[Announcement]) -> Vec<Receiver> {
    announcements
        .iter()
        .filter(|announcement| announcement.service == CAST)
        .map(|announcement| {
            let mask = announcement
                .value("ca")
                .and_then(|value| value.trim().parse::<u32>().ok())
                .unwrap_or(0);
            Receiver {
                name: announcement
                    .value("fn")
                    .unwrap_or(&announcement.instance)
                    .to_owned(),
                protocol: Protocol::Cast,
                route: route(mask, announcement.port),
                model: announcement.value("md").map(str::to_owned),
                id: announcement
                    .value("id")
                    .unwrap_or(&announcement.instance)
                    .to_owned(),
                host: announcement.host.clone(),
                addresses: announcement.addresses.clone(),
                port: announcement.port,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Layout;

    /// A Chromecast with Google TV has video out (and audio out): a Dolby
    /// stream it passes on, so 5.1. A speaker has audio out only; a group is
    /// a group even with the bit missing, by its port.
    #[test]
    fn a_picture_means_a_video_input() {
        assert_eq!(route(1 | 4, 8009), Route::CastVideo);
        assert_eq!(route(1 | 4, 8009).layouts()[0], Layout::FIVE_ONE);
        assert_eq!(route(4, 8009), Route::CastAudio);
        assert_eq!(route(4 | 32, 8009), Route::CastGroup);
        assert_eq!(route(4, 32_187), Route::CastGroup);
        assert_eq!(route(4, 8009).layouts(), &[Layout::STEREO]);
    }

    #[test]
    fn the_name_is_fn_and_the_id_the_uuid() {
        let receivers = receivers(&[Announcement {
            service: CAST.to_owned(),
            instance: "Chromecast-0123".to_owned(),
            port: 8009,
            text: [
                ("fn", "Living Room TV"),
                ("md", "Chromecast HD"),
                ("id", "0123abcd"),
                ("ca", "463365"),
            ]
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect(),
            ..Announcement::default()
        }]);
        assert_eq!(receivers[0].name, "Living Room TV");
        assert_eq!(receivers[0].model.as_deref(), Some("Chromecast HD"));
        assert_eq!(receivers[0].id, "0123abcd");
        // 463365 has bit 0 set: video out.
        assert_eq!(receivers[0].route, Route::CastVideo);
    }
}
