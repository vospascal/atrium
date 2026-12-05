//! The UDP packets of a stream, apart from any socket, so they can be
//! tested: the audio packet's header, the sync packet, the timing answer.
//!
//! From the open AirPlay specification (openairplay.github.io/airplay-spec,
//! "Audio"): audio is RTP payload type 0x60, 352 frames a packet; a sync
//! packet (0xD4) on the control port says which RTP time plays at which NTP
//! time; the receiver asks the sender's clock with timing requests (0xD2)
//! and is answered with 0xD3.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Frames in one audio packet, as every AirPlay sender sends.
pub(crate) const FRAMES_PER_PACKET: usize = 352;

/// The rate the stream plays (Hz).
pub(crate) const SAMPLE_RATE: u32 = 44_100;

/// How far behind the newest frame the receiver plays (frames): a quarter
/// of a second, SETUP's `latencyMin`, as the stream the Denon played used.
pub(crate) const LATENCY_FRAMES: u32 = 11_025;

/// Seconds from 1900 (NTP's epoch) to 1970 (Unix's).
const NTP_FROM_UNIX: u64 = 2_208_988_800;

/// Start `packet` with an audio packet's RTP header, the marker bit on the
/// `first`; the payload goes after it.
pub(crate) fn audio_header(
    first: bool,
    sequence: u16,
    timestamp: u32,
    source: u32,
    packet: &mut Vec<u8>,
) {
    packet.clear();
    packet.push(0x80);
    packet.push(if first { 0xE0 } else { 0x60 });
    packet.extend_from_slice(&sequence.to_be_bytes());
    packet.extend_from_slice(&timestamp.to_be_bytes());
    packet.extend_from_slice(&source.to_be_bytes());
}

/// NTP time: whole seconds since 1900 in the high 32 bits, the fraction in
/// the low 32.
pub(crate) fn ntp(time: SystemTime) -> u64 {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO);
    let seconds = since.as_secs() + NTP_FROM_UNIX;
    let fraction = (u64::from(since.subsec_nanos()) << 32) / 1_000_000_000;
    (seconds << 32) | fraction
}

/// A sync packet: RTP time `now` is the newest reached, `now − latency`
/// plays at NTP time `at`. The first has the extension bit set.
pub(crate) fn sync_packet(first: bool, now: u32, at: u64) -> [u8; 20] {
    let mut packet = [0u8; 20];
    packet[0] = if first { 0x90 } else { 0x80 };
    packet[1] = 0xD4;
    packet[2..4].copy_from_slice(&7u16.to_be_bytes());
    packet[4..8].copy_from_slice(&now.wrapping_sub(LATENCY_FRAMES).to_be_bytes());
    packet[8..16].copy_from_slice(&at.to_be_bytes());
    packet[16..20].copy_from_slice(&now.to_be_bytes());
    packet
}

/// The answer to a timing request (`0xD2`, 32 bytes): its send time as the
/// origin, ours on arrival and on leaving. `None` for anything else.
pub(crate) fn timing_reply(request: &[u8], received: u64, sent: u64) -> Option<[u8; 32]> {
    if request.len() < 32 || request[1] & 0x7F != 0x52 {
        return None;
    }
    let mut reply = [0u8; 32];
    reply[0] = 0x80;
    reply[1] = 0xD3;
    reply[2..4].copy_from_slice(&7u16.to_be_bytes());
    reply[8..16].copy_from_slice(&request[24..32]);
    reply[16..24].copy_from_slice(&received.to_be_bytes());
    reply[24..32].copy_from_slice(&sent.to_be_bytes());
    Some(reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_audio_header_is_rtp_with_the_marker_on_the_first() {
        let mut packet = vec![9; 5];
        audio_header(true, 0x0102, 0x0304_0506, 0x0708_090A, &mut packet);
        assert_eq!(packet, [0x80, 0xE0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
        audio_header(false, 0, 0, 0, &mut packet);
        assert_eq!(packet[1], 0x60, "only the first is marked");
    }

    #[test]
    fn ntp_counts_from_1900() {
        let at = UNIX_EPOCH + Duration::from_millis(1500);
        assert_eq!(ntp(at) >> 32, NTP_FROM_UNIX + 1);
        assert_eq!(ntp(at) & 0xFFFF_FFFF, 1 << 31, "half a second");
    }

    /// The playing frame is the newest less a quarter second.
    #[test]
    fn a_sync_packet_says_what_plays_when() {
        let packet = sync_packet(true, 100_000, 0x0102_0304_0506_0708);
        assert_eq!(&packet[..4], &[0x90, 0xD4, 0, 7]);
        assert_eq!(u32::from_be_bytes(packet[4..8].try_into().unwrap()), 88_975);
        assert_eq!(&packet[8..16], &[1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(
            u32::from_be_bytes(packet[16..20].try_into().unwrap()),
            100_000
        );
        assert_eq!(sync_packet(false, 0, 0)[0], 0x80);
    }

    #[test]
    fn a_timing_request_is_answered_with_its_own_send_time() {
        let mut request = [0u8; 32];
        request[0] = 0x80;
        request[1] = 0xD2;
        request[24..32].copy_from_slice(&[9, 8, 7, 6, 5, 4, 3, 2]);
        let reply = timing_reply(&request, 11, 12).expect("a request");
        assert_eq!(&reply[..4], &[0x80, 0xD3, 0, 7]);
        assert_eq!(&reply[8..16], &[9, 8, 7, 6, 5, 4, 3, 2]);
        assert_eq!(u64::from_be_bytes(reply[16..24].try_into().unwrap()), 11);
        assert_eq!(u64::from_be_bytes(reply[24..32].try_into().unwrap()), 12);
        assert!(timing_reply(&[0x80, 0xD4], 0, 0).is_none());
    }
}
