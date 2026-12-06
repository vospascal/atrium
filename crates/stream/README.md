# atrium-stream

Atrium's sound to receivers on the network, AirPlay and Google Cast, whichever device is
behind them: a receiver, a speaker, a TV box. Built so far:

- **Finding receivers** and deciding, from what each announces, **which channel layouts it can
  be sent**: a music input stereo, a video input any layout AC-3 carries (mono to 5.1).
  `atrium-cli receivers` and the app's Play on list them (the session crate's
  `network_receivers`).
- **Stereo to an AirPlay 2 receiver** (`Stream`): `atrium-cli play <scene> --receiver denon`
  (Ctrl+C ends it with a goodbye to the receiver), and from the app's Play on (the session's
  `output.listen`). First heard on a Denon
  AVR-X2800H on 2026-12-05.
- **Now playing**: the scene's title, by "Atrium", with Atrium's icon, for the receiver's
  screen (`NowPlaying::by_atrium`). To a music input as AirPlay text and a JPEG before RECORD;
  in a live stream as ID3 title and artist in every segment (no picture). Built 2026-12-05, not
  yet seen on the Denon or the Apple TV.
- **A receiver asked by its address** (`receiver_at`): `GET /info` on its AirPlay port, for a
  network where it is not heard. `atrium-cli receivers --at 192.168.1.3`; the app's Play on →
  Add by address. Built 2026-12-05, not yet asked of a real receiver.
- **A live Dolby Digital stream served as HLS** (`LiveStream`): any player that fetches HLS
  can play it. Nothing in it knows about AirPlay, so a Cast device can use it as it is.
- **Surround to an Apple TV** (`SurroundStream`): a live stream the Apple TV plays and hands on
  over HDMI. `atrium-cli pair "Living Room"` once (it shows a PIN), then
  `atrium-cli play <scene> --receiver "Living Room"` plays the scene in its own speaker
  layout. First heard on 2026-12-05: meadow birds in 5.1, Apple TV HD on tvOS 26.6 into the
  Denon. Pairings are kept by `Pairings`, one owner-only file per receiver.

```text
src/
  lib.rs           facade: receivers(), receiver_at(), Stream, LiveStream, SurroundStream, Pairing, Playback
  api.rs           Receiver, Protocol, Route (how it takes sound); Layout is atrium-ac3's
  pairings.rs      lasting pairings kept on disk, one owner-only file per receiver
  announcement.rs  one announced service, resolved: what any browser hands on
  browse.rs        listening to the network (mdns-sd): the one impure part
  airplay.rs       AirPlay receivers from `_airplay._tcp` and `_raop._tcp`
  cast.rs          Cast receivers from `_googlecast._tcp`
  live/            a live AC-3 stream as HLS, for any player: private behind `LiveStream`
    mod.rs         encode, pack, hold the writer to real time
    segments.rs    packed-audio segments (timestamp, title) and the live playlist (pure)
    server.rs      the playlist and segments over HTTP, byte ranges answered
  sender/          AirPlay 2, private behind `Stream`, `Pairing` and `Playback`
    mod.rs         stereo: pair (transient, or verify a kept pairing), SETUP session and stream, RECORD, packets
    now_playing.rs the title and artist as DMAP, and the artwork's type, for the receiver's screen
    info.rs        a receiver asked directly (`GET /info`), turned into an announcement
    session.rs     the session both routes open: timing, the event connection answered
    video.rs       a video input: lasting pairing, then a URL queued on its play queue
    homekit.rs     lasting pair-setup (M5/M6, Ed25519) and pair-verify (X25519)
    pairing.rs     pair-setup's SRP part (SHA-512; transient PIN 3939), TLV8
    secure.rs      the encrypted control and event connections, sealed audio packets
    plist.rs       binary property lists, as far as the set-up and `/info` need (dates left unread)
    alac.rs        Apple Lossless frames, uncompressed
    rtsp.rs        requests and replies on the control connection
    packets.rs     audio header, sync packet, timing answer
```

## The plan

1. **Find receivers and their layouts.** Done.
2. Stereo to AirPlay's music input (done, heard on the Denon), then to Cast.
3. A Dolby Digital (AC-3) encoder of our own, from the public ATSC A/52 specification, for
   every layout AC-3 carries (mono to 5.1). No FFmpeg, no GPL or LGPL. Done: `crates/ac3`,
   checked against Apple's decoder.
4. Surround to video inputs: the stream served from Atrium, fetched and played by the box, its
   channels handed on over HDMI. Done for the Apple TV, from the CLI (heard 2026-12-05).
5. Surround from the app: Play on a paired Apple TV plays the listening setup's layout (the
   session's `output.listen`), and 2.1 travels as AC-3 2/0 + LFE. Pairing is done from Play on.
   Heard from the app on 2026-12-05. Then the engine's 4.1 layout, and Cast video.

## Decisions that look wrong and are right

- **No list of models: a receiver is judged by what it announces.** AirPlay's `features` mask
  and Cast's `ca` mask say whether a device has a video input. That decides the layouts:
  - A **music input** (AirPlay audio, a Cast speaker or group) takes two channels, whatever
    amplifier is behind it.
  - A **video input** (an Apple TV, a Cast device with a picture) plays a Dolby stream and
    hands its channels on over HDMI.

  A new device needs no change. It cost a wrong turn to learn: a Denon AVR-X2800H has AirPlay 2
  and HEOS but takes stereo over the network. The Apple TV HD on the same network takes 5.1.
- **A video input is offered 5.1 although it may be plugged into stereo.** Its announcement
  says what the box can play, not what it is plugged into. Whether a 5.1 stream comes out as
  5.1 is learnt only by playing it, and the layouts after the first are what to fall back to.
- **AirPlay bits are read only where two sources agree.** The open specification
  (openairplay.github.io/airplay-spec/features.html) and pyatv's `AirPlayFlags` disagree on
  bits 26, 30, 38 and 48. This crate reads only:
  - 0, video;
  - 4, HTTP live streams (named only by the specification);
  - 9, audio.
- **Whether a PIN is needed comes from the status flags, not the features.** pyatv's rule:
  `flags` (or `sf` on `_raop._tcp`) with 0x8, a PIN required, or 0x200, a pairing kept. The
  features' pairing bits (43, 46) were read first and said the Denon "asks to pair"; it takes
  transient pairing and its flags are 0x4. The Apple TV's are 0x100644 (0x200 set). A password
  (0x80, AirPlay 1) is not a PIN and is not handled.
- **mdns-sd, not the system's Bonjour.** Chosen for one pure-Rust path on macOS and Linux, with
  nothing to install. Bonjour would have needed no crate and found the devices at once (it
  keeps a cache); mdns-sd asks afresh and hears them in about 1.1 to 1.5 s. Hence the 3 s
  default.
- **One device announces itself twice and is one receiver.** AirPlay devices announce
  `_airplay._tcp` and `_raop._tcp` (`<MAC>@<name>`); they are matched by MAC address. A speaker
  that announces only `_raop._tcp` is still found.

- **AirPlay 2, not AirPlay 1, although AirPlay 1 is a quarter of the work.** The Denon
  refuses AirPlay 1's SETUP with 403. After transient pairing it still refuses it, with 520.
  It takes only AirPlay 2's binary-plist SETUP. A Python probe found this in five steps.
- **Apple Lossless, uncompressed, not plain PCM.** The Denon accepts PCM in SETUP
  (`ct` 1) and then plays ticks; plain samples in either byte order gave silence or ticks. The
  same samples in an uncompressed ALAC frame played the blackbird. It costs bandwidth
  (1.4 Mbit/s), not quality, and needs no encoder. Getting it wrong cost two listening rounds:
  `audioFormat` bit 18 is ALAC 44.1 kHz 16-bit stereo, not PCM.
- **The receiver's volume is never set.** The first probes set it, and the owner's level of
  50 was lost. Atrium's level is set by Atrium (`--full-scale`), the room's by its owner.
- **The user agent is an AirPlay sender's (`AirPlay/381.13`).** It is what the set-up the Denon
  accepted sent; receivers may judge a sender by it. The session SETUP's `ekey` and `eiv` are
  random and unused with `et` 0, kept because that set-up is the one heard.
- **A music input pairs afresh for every stream, and nothing is stored, unless it asks for a
  PIN.** Transient pairing needs nothing from the user and leaves nothing on the receiver. One
  whose flags ask for a PIN is paired once like an Apple TV (`Pairing`, the same pair-setup)
  and every stream begins with pair-verify (`video::verify`, shared). Built 2026-12-05 with no
  such speaker on the network: tried on none yet.
- **An Apple TV pairs once, with a PIN, and the pairing is kept.** It refuses transient
  pairing (470). A lasting HomeKit pairing (pair-setup M1–M6, then pair-verify on every
  connection) is what it takes; the file holds a secret seed, so it is written owner-only and
  `Credentials`' debug form leaves the seed out.
- **A URL is queued on the Apple TV's play queue, not sent to `POST /play`.** tvOS 18 and
  later accept `/play` with a 200 and do nothing; `/playback-info` answers 500 (pyatv and
  node-appletv-remote report the same). What works: a second SETUP with a remote-control
  stream (type 130), then `/command`s on it (`insertPlayQueueItem`, `setProperty`, `setRate`),
  each a plist nested in `params.data`. It cost an afternoon of `/play` variants to learn; the
  route was found in node-appletv-remote (MIT), read and not copied.
- **The event connection is encrypted and every request on it answered.** The receiver
  connects nothing itself: we open its event port, key it from the pairing (`Events-Salt`; our
  side writes with the "read" key, the names are the receiver's), and answer each request with
  200. Its playback state comes on it (`loading`, `paused`, `stopped`, an error).
- **A pause we did not ask for is answered with play.** An Apple TV that is asleep when an
  item is queued wakes, gets ready and pauses. Nothing in Atrium pauses, so a `paused` state is
  the receiver's own and `setRate` goes again. AirPlay alone wakes it (and it wakes the
  amplifier over HDMI); no amplifier command is needed. A live stream is never reported as
  `playing`: it stays `loading` while it plays, so the state is shown, not trusted.
- **HLS packed audio, not MPEG-TS or fragmented MP4.** Apple's HLS takes AC-3 frames as they
  are, each segment led by an ID3 tag with its start time
  (`com.apple.streaming.transportStreamTimestamp`). No container to write, nothing to demux.
- **One-second segments, six made before the player is told.** A live player starts three
  segments from the newest; with only three made it ran dry. Six give it room, at about six
  seconds behind the engine, which is no matter for a scene but rules out playing along live.
- **The server answers byte ranges.** Apple's player asks for ranges and stalls on a server
  that answers the whole file each time (Python's `http.server` does; it cost a run to see).
- **The encoder is optimised even in a debug build.** Unoptimised it runs slower than real
  time and the player runs dry. The desktop app builds the engine with the dev profile, so the
  workspace's `Cargo.toml` gives `atrium-ac3` and `atrium-stream` `opt-level = 3` there, as it
  does the engine.
- **Now playing is sent once, before RECORD, and a refusal is let go.** The stream matters, the
  title does not: a receiver that shows nothing may answer SET_PARAMETER with an error, and the
  stream goes on. It is not sent only to receivers whose `md` says they show text, although
  pyatv checks: `md` is in the `_raop._tcp` record, which a receiver found by `_airplay._tcp`
  is not built from, and both receivers here announce it. The text is the DMAP item pyatv
  sends (`mlit` holding `minm` and `asar`), its lengths in bytes: pyatv counts letters, which
  is wrong for "één". No progress (a live scene has no end) and no artwork yet.
- **The title is in every segment, not only the first.** A live player joins three segments
  from the newest and never fetches the first; each tag carrying it costs about 40 bytes a
  second.
- **`ATRIUM_AIRPLAY_DEBUG` prints the receiver's events and what the server served.** It was
  how every step above was found; a receiver that misbehaves next is read the same way.
- **Binary plists are written here.** The set-up uses six kinds of value; the format is a page.
  Encryption is not: it is RustCrypto's (`chacha20poly1305`, `hkdf`, `sha2`), with
  `num-bigint` for SRP.

## Known gaps

- **Only the Denon (music input) and one Apple TV HD on tvOS 26.6 (video input) have been
  tried.** A music input that wants a PIN is paired as above but untried; one that wants PTP
  timing instead of NTP is not handled, and its refusal is the error.
- **The engine renders 5.1, quad and stereo**, so a scene goes out as 5.1, 4.0 or 2.0. The
  other AC-3 layouts (4.1, 3.0, 2.1 and the rest) wait for engine layouts; one rear speaker
  (2/1, 3/1) has none.
- **Now playing on the Apple TV is a guess until it is seen.** The title rides in the stream
  as ID3 timed metadata (`TIT2`, `TPE1` after the timestamp in each segment's tag), which HLS
  players read from packed audio; whether tvOS shows it for an AirPlay URL is not known. If it
  does not, the next thing to try is metadata on the queue item, for which no source read
  gives the keys. The playlist's `#EXT-X-SESSION-DATA` (`com.apple.hls.title`) was not used:
  the HLS specification allows it only in a master playlist, and ours is a media playlist.
- **The artwork is Atrium's icon for every scene, and goes to a music input only.** A picture
  per scene waits for scenes to have one. In a live stream it would ride in every one-second
  segment (38 KB a second beside 56 KB of sound), so the Apple TV gets the title alone.
- **The Apple TV is not put to sleep when a stream stops.** Powering it off is not AirPlay:
  pyatv does it over MRP (Apple's media-remote protocol, protobuf messages, tunnelled over an
  AirPlay data stream on recent tvOS) or Companion (its own protocol and its own PIN pairing).
  Either is a protocol of its own to build, so it waits.
- **`GET /info` is pyatv's question, untried here.** The fields read (`name`, `model`,
  `deviceID`, `features`, `statusFlags`, the raw `txtAirPlay` record first) follow the open
  specification; a receiver that does not answer `/info` cannot be added by address.
- **Latency is about six seconds**: HLS's own. A low-latency route would be AirPlay's
  buffered audio stream with AC-3 in it, not tried.

- **The iPhone.** iOS lets an app listen to multicast itself only with Apple's multicast
  entitlement, which Apple grants on request. Without it, the iPhone app has to browse through
  the system (`NWBrowser`) and hand the announcements to this crate. `Announcement` is the seam
  for that, and it is crate-private until that consumer exists.
- **Sandboxes block it.** In a sandbox without multicast sockets (Claude Code's own) it hears
  nothing and says nobody answered. On macOS local network access belongs to the app a program
  is started from (Terminal, iTerm, Claude): until that app is allowed in System Settings →
  Privacy & Security → Local Network, nothing is heard, so `atrium-cli receivers` says so when
  it finds nobody. It cost a commit to learn: the binary that found both receivers from one
  process found none from a terminal hosted by another.
- **Cast's TXT keys beyond `fn`, `md`, `id` and `ca` are unread**, and their meanings were not
  found. Nothing has been tested against a real Cast device: none was on the first network.
