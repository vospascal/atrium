//! What is playing, as an AirPlay receiver takes it: a DMAP list item
//! (`mlit`) holding the title (`minm`) and the artist (`asar`), then the
//! artwork as a JPEG body, each sent with SET_PARAMETER before RECORD. pyatv (MIT) sends it the same way; read, not
//! copied. A receiver announces in `md` whether it shows text (0), artwork
//! (1) and progress (2); the Denon and the Apple TV both announce 0,1,2.

use crate::api::NowPlaying;

pub(super) const CONTENT_TYPE: &str = "application/x-dmap-tagged";
/// The artwork's type: JPEG, as pyatv sends it.
pub(super) const ARTWORK_TYPE: &str = "image/jpeg";

/// One DMAP item: a four-letter code, the length in bytes (big-endian), the
/// bytes.
fn tag(code: &[u8; 4], contents: &[u8], out: &mut Vec<u8>) {
    out.extend_from_slice(code);
    let length = u32::try_from(contents.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(contents);
}

/// `now_playing` as a DMAP list item; an empty field is left out.
pub(super) fn dmap(now_playing: &NowPlaying) -> Vec<u8> {
    let mut fields = Vec::new();
    for (code, text) in [
        (b"minm", &now_playing.title),
        (b"asar", &now_playing.artist),
    ] {
        if !text.is_empty() {
            tag(code, text.as_bytes(), &mut fields);
        }
    }
    let mut item = Vec::with_capacity(fields.len() + 8);
    tag(b"mlit", &fields, &mut item);
    item
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(title: &str, artist: &str) -> NowPlaying {
        NowPlaying {
            title: title.to_owned(),
            artist: artist.to_owned(),
            artwork: None,
        }
    }

    /// The icon is a JPEG (it starts with SOI and ends with EOI) and small
    /// enough to send at once.
    #[test]
    fn atriums_artwork_is_a_small_jpeg() {
        let artwork = NowPlaying::by_atrium("Meadow").artwork.expect("artwork");
        assert_eq!(&artwork[..2], &[0xFF, 0xD8]);
        assert_eq!(&artwork[artwork.len() - 2..], &[0xFF, 0xD9]);
        assert!(artwork.len() < 100_000, "{} bytes", artwork.len());
    }

    #[test]
    fn title_then_artist_inside_one_list_item() {
        let bytes = dmap(&playing("Meadow", "Atrium"));
        assert_eq!(
            bytes,
            b"mlit\0\0\0\x1Cminm\0\0\0\x06Meadowasar\0\0\0\x06Atrium"
        );
    }

    #[test]
    fn lengths_count_bytes_not_letters() {
        let bytes = dmap(&playing("Vogels in de wei — één", ""));
        let title = "Vogels in de wei — één".as_bytes();
        assert_eq!(&bytes[8..12], b"minm");
        assert_eq!(
            u32::from_be_bytes(bytes[12..16].try_into().unwrap()) as usize,
            title.len()
        );
        assert_eq!(&bytes[16..], title);
        assert_eq!(
            u32::from_be_bytes(bytes[4..8].try_into().unwrap()) as usize,
            8 + title.len()
        );
    }

    #[test]
    fn nothing_to_show_is_an_empty_item() {
        assert_eq!(dmap(&playing("", "")), b"mlit\0\0\0\0");
    }
}
