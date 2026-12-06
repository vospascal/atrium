//! A live stream's Dolby Digital cut into HLS "packed audio" segments: the
//! AC-3 syncframes as they are, each segment led by an ID3 tag that says
//! when it starts (Apple's `com.apple.streaming.transportStreamTimestamp`,
//! a 33-bit 90 kHz time) and, when there is something to show, what is
//! playing (`TIT2` title, `TPE1` artist: ID3 timed metadata, which an HLS
//! player reads from packed audio), and a playlist of the newest few.
//!
//! Pure: what is in the stream, not how it is served.

use std::collections::VecDeque;
use std::sync::Arc;

use crate::api::NowPlaying;

/// Syncframes in a segment: 32 of 1536 frames at 48 kHz, 1.024 s.
pub(crate) const FRAMES_PER_SEGMENT: u64 = 32;
/// A segment's length (s).
pub(crate) const SEGMENT_SECONDS: f64 =
    (FRAMES_PER_SEGMENT * atrium_ac3::FRAME_SAMPLES as u64) as f64 / atrium_ac3::SAMPLE_RATE as f64;
/// Segments the playlist lists: a player starts about three from the end,
/// so this leaves it room to fall behind.
const LISTED: usize = 10;
/// Segments kept after they leave the playlist, for a player still
/// fetching one it listed earlier.
const KEPT: usize = 20;
/// The ID3 tag's owner name that marks a packed-audio timestamp.
const TIMESTAMP_OWNER: &[u8] = b"com.apple.streaming.transportStreamTimestamp\0";

/// The stream so far: finished segments, newest last, and the one being
/// filled.
#[derive(Default)]
pub(crate) struct Segments {
    /// The sequence number of `finished[0]`.
    first: u64,
    finished: VecDeque<Arc<Vec<u8>>>,
    filling: Vec<u8>,
    frames_filling: u64,
    /// The ID3 frames saying what is playing, put in every segment's tag:
    /// a player joining late reads them from the first segment it fetches.
    now_playing: Vec<u8>,
}

impl Segments {
    /// A stream whose every segment says it is `now_playing`: its title and
    /// artist; the artwork is left out (it would ride in every segment).
    pub(crate) fn showing(now_playing: &NowPlaying) -> Self {
        let mut frames = Vec::new();
        for (id, text) in [
            (b"TIT2", &now_playing.title),
            (b"TPE1", &now_playing.artist),
        ] {
            if !text.is_empty() {
                text_frame(id, text, &mut frames);
            }
        }
        Self {
            now_playing: frames,
            ..Self::default()
        }
    }

    /// Add one syncframe; every [`FRAMES_PER_SEGMENT`]th finishes a segment.
    pub(crate) fn push(&mut self, frame: &[u8]) {
        if self.frames_filling == 0 {
            let sequence = self.first + self.finished.len() as u64;
            self.filling = segment_tag(sequence, &self.now_playing);
        }
        self.filling.extend_from_slice(frame);
        self.frames_filling += 1;
        if self.frames_filling == FRAMES_PER_SEGMENT {
            self.finished
                .push_back(Arc::new(std::mem::take(&mut self.filling)));
            self.frames_filling = 0;
            if self.finished.len() > KEPT {
                self.finished.pop_front();
                self.first += 1;
            }
        }
    }

    /// Segments finished so far, whether still kept or not.
    pub(crate) fn finished(&self) -> u64 {
        self.first + self.finished.len() as u64
    }

    /// Segment `sequence`, if it is finished and still kept.
    pub(crate) fn segment(&self, sequence: u64) -> Option<Arc<Vec<u8>>> {
        let index = usize::try_from(sequence.checked_sub(self.first)?).ok()?;
        self.finished.get(index).cloned()
    }

    /// The live playlist: the newest finished segments, with no end, so a
    /// player keeps asking for it.
    pub(crate) fn playlist(&self) -> String {
        let listed = self.finished.len().min(LISTED) as u64;
        let first_listed = self.finished() - listed;
        let mut text = format!(
            "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:{}\n#EXT-X-MEDIA-SEQUENCE:{first_listed}\n",
            SEGMENT_SECONDS.round() as u64
        );
        for sequence in first_listed..self.finished() {
            text.push_str(&format!(
                "#EXTINF:{SEGMENT_SECONDS:.3},\n{}\n",
                segment_path(sequence)
            ));
        }
        text
    }
}

/// Where segment `sequence` is served.
pub(crate) fn segment_path(sequence: u64) -> String {
    format!("segment-{sequence}.ac3")
}

/// The sequence number in a segment's path, if `path` is one.
pub(crate) fn sequence_of(path: &str) -> Option<u64> {
    path.strip_prefix('/')
        .unwrap_or(path)
        .strip_prefix("segment-")?
        .strip_suffix(".ac3")?
        .parse()
        .ok()
}

/// The ID3v2.4 tag that starts segment `sequence`: one PRIV frame holding
/// the segment's start in 90 kHz ticks, as eight big-endian bytes, then the
/// frames `now_playing` (none, or what [`text_frame`] makes).
fn segment_tag(sequence: u64, now_playing: &[u8]) -> Vec<u8> {
    let samples = sequence * FRAMES_PER_SEGMENT * atrium_ac3::FRAME_SAMPLES as u64;
    let ticks = (samples * 90_000 / u64::from(atrium_ac3::SAMPLE_RATE)) & ((1 << 33) - 1);
    let mut private = TIMESTAMP_OWNER.to_vec();
    private.extend_from_slice(&ticks.to_be_bytes());
    let mut frames = Vec::with_capacity(10 + private.len() + now_playing.len());
    frame(b"PRIV", &private, &mut frames);
    frames.extend_from_slice(now_playing);
    let mut tag = b"ID3\x04\x00\x00".to_vec();
    tag.extend_from_slice(&syncsafe(frames.len()));
    tag.extend_from_slice(&frames);
    tag
}

/// One ID3v2.4 frame: its four-letter id, its size, no flags, `contents`.
fn frame(id: &[u8; 4], contents: &[u8], out: &mut Vec<u8>) {
    out.extend_from_slice(id);
    out.extend_from_slice(&syncsafe(contents.len()));
    out.extend_from_slice(&[0, 0]);
    out.extend_from_slice(contents);
}

/// A text frame (`TIT2`, `TPE1`): encoding 3, UTF-8, then the text.
fn text_frame(id: &[u8; 4], text: &str, out: &mut Vec<u8>) {
    let mut contents = Vec::with_capacity(1 + text.len());
    contents.push(3);
    contents.extend_from_slice(text.as_bytes());
    frame(id, &contents, out);
}

/// `size` in ID3's four seven-bit bytes.
fn syncsafe(size: usize) -> [u8; 4] {
    [21, 14, 7, 0].map(|shift| ((size >> shift) & 0x7F) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled(frames: u64) -> Segments {
        let mut segments = Segments::default();
        for frame in 0..frames {
            segments.push(&[0x0B, 0x77, frame as u8]);
        }
        segments
    }

    #[test]
    fn a_segment_is_a_tag_then_its_frames() {
        let segments = filled(FRAMES_PER_SEGMENT);
        let segment = segments.segment(0).expect("finished");
        let tag = segment_tag(0, &[]);
        assert_eq!(tag.len(), 10 + 10 + 45 + 8);
        assert_eq!(&segment[..tag.len()], &tag[..]);
        assert_eq!(segment.len(), tag.len() + 3 * FRAMES_PER_SEGMENT as usize);
        assert_eq!(&segment[tag.len()..tag.len() + 2], &[0x0B, 0x77]);
    }

    /// Segment n starts n × 1.024 s in: 92 160 ticks of 90 kHz each.
    #[test]
    fn each_segment_says_when_it_starts() {
        let tag = segment_tag(3, &[]);
        let ticks = u64::from_be_bytes(tag[tag.len() - 8..].try_into().unwrap());
        assert_eq!(ticks, 3 * 92_160);
        assert!((SEGMENT_SECONDS - 1.024).abs() < 1e-12);
    }

    #[test]
    fn every_segment_says_what_is_playing_after_its_timestamp() {
        let mut segments = Segments::showing(&NowPlaying {
            title: "Wei".to_owned(),
            artist: "Atrium".to_owned(),
            artwork: Some(vec![0xFF, 0xD8, 0xFF, 0xD9]),
        });
        for frame in 0..FRAMES_PER_SEGMENT * 2 {
            segments.push(&[0x0B, 0x77, frame as u8]);
        }
        let timestamp_only = segment_tag(1, &[]).len();
        let text = b"TIT2\0\0\0\x04\0\0\x03WeiTPE1\0\0\0\x07\0\0\x03Atrium";
        let segment = segments.segment(1).expect("finished");
        assert_eq!(&segment[10..timestamp_only], &segment_tag(1, &[])[10..]);
        assert_eq!(&segment[timestamp_only..timestamp_only + text.len()], text);
        let size = segment[6..10]
            .iter()
            .fold(0usize, |size, &byte| (size << 7) | usize::from(byte));
        assert_eq!(
            size,
            timestamp_only - 10 + text.len(),
            "the tag's size counts every frame"
        );
        assert_eq!(&segment[timestamp_only + text.len()..][..2], &[0x0B, 0x77]);
    }

    #[test]
    fn nothing_to_show_leaves_only_the_timestamp() {
        let mut segments = Segments::showing(&NowPlaying {
            title: String::new(),
            artist: String::new(),
            artwork: None,
        });
        segments.push(&[0x0B, 0x77]);
        assert!(segments.now_playing.is_empty());
    }

    #[test]
    fn the_playlist_lists_the_newest_and_has_no_end() {
        let finished = LISTED as u64 + 3;
        let segments = filled(FRAMES_PER_SEGMENT * finished + 5);
        let playlist = segments.playlist();
        assert!(playlist.contains("#EXT-X-MEDIA-SEQUENCE:3\n"), "{playlist}");
        assert!(playlist.contains("#EXT-X-TARGETDURATION:1\n"));
        assert_eq!(playlist.matches("#EXTINF:1.024,").count(), LISTED);
        assert!(playlist.ends_with(&format!("segment-{}.ac3\n", finished - 1)));
        assert!(!playlist.contains("ENDLIST"));
    }

    #[test]
    fn old_segments_are_let_go() {
        let segments = filled(FRAMES_PER_SEGMENT * (KEPT as u64 + 3));
        assert_eq!(segments.finished(), KEPT as u64 + 3);
        assert!(segments.segment(2).is_none());
        assert!(segments.segment(3).is_some());
        assert!(segments.segment(KEPT as u64 + 3).is_none(), "not finished");
    }

    #[test]
    fn a_segment_path_reads_back() {
        assert_eq!(sequence_of(&format!("/{}", segment_path(41))), Some(41));
        assert_eq!(sequence_of("/live.m3u8"), None);
    }
}
