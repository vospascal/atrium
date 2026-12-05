//! A live stream's Dolby Digital cut into HLS "packed audio" segments: the
//! AC-3 syncframes as they are, each segment led by an ID3 tag that says
//! when it starts (Apple's `com.apple.streaming.transportStreamTimestamp`,
//! a 33-bit 90 kHz time), and a playlist of the newest few.
//!
//! Pure: what is in the stream, not how it is served.

use std::collections::VecDeque;
use std::sync::Arc;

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
}

impl Segments {
    /// Add one syncframe; every [`FRAMES_PER_SEGMENT`]th finishes a segment.
    pub(crate) fn push(&mut self, frame: &[u8]) {
        if self.frames_filling == 0 {
            let sequence = self.first + self.finished.len() as u64;
            self.filling = timestamp_tag(sequence);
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
/// the segment's start in 90 kHz ticks, as eight big-endian bytes.
fn timestamp_tag(sequence: u64) -> Vec<u8> {
    let samples = sequence * FRAMES_PER_SEGMENT * atrium_ac3::FRAME_SAMPLES as u64;
    let ticks = (samples * 90_000 / u64::from(atrium_ac3::SAMPLE_RATE)) & ((1 << 33) - 1);
    let mut private = TIMESTAMP_OWNER.to_vec();
    private.extend_from_slice(&ticks.to_be_bytes());
    let mut frame = b"PRIV".to_vec();
    frame.extend_from_slice(&syncsafe(private.len()));
    frame.extend_from_slice(&[0, 0]);
    frame.extend_from_slice(&private);
    let mut tag = b"ID3\x04\x00\x00".to_vec();
    tag.extend_from_slice(&syncsafe(frame.len()));
    tag.extend_from_slice(&frame);
    tag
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
        let tag = timestamp_tag(0);
        assert_eq!(tag.len(), 10 + 10 + 45 + 8);
        assert_eq!(&segment[..tag.len()], &tag[..]);
        assert_eq!(segment.len(), tag.len() + 3 * FRAMES_PER_SEGMENT as usize);
        assert_eq!(&segment[tag.len()..tag.len() + 2], &[0x0B, 0x77]);
    }

    /// Segment n starts n × 1.024 s in: 92 160 ticks of 90 kHz each.
    #[test]
    fn each_segment_says_when_it_starts() {
        let tag = timestamp_tag(3);
        let ticks = u64::from_be_bytes(tag[tag.len() - 8..].try_into().unwrap());
        assert_eq!(ticks, 3 * 92_160);
        assert!((SEGMENT_SECONDS - 1.024).abs() < 1e-12);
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
