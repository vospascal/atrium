# atrium-stream

Atrium's sound to receivers on the network, AirPlay and Google Cast, whichever device is
behind them: a receiver, a speaker, a TV box. Built so far: **finding receivers** and deciding,
from what each announces, **which channel layouts it can be sent** (5.1, 4.1 or 2.0).
`atrium-cli receivers` and the app's Settings → Receivers list them (the session crate's
`network_receivers`). Nothing is sent yet.

```text
src/
  lib.rs           facade: receivers(listening) → Vec<Receiver>
  api.rs           Receiver, Protocol, Route (how it takes sound), Layout
  announcement.rs  one announced service, resolved: what any browser hands on
  browse.rs        listening to the network (mdns-sd): the one impure part
  airplay.rs       AirPlay receivers from `_airplay._tcp` and `_raop._tcp`
  cast.rs          Cast receivers from `_googlecast._tcp`
```

## The plan

1. **Find receivers and their layouts** (this).
2. Stereo to Cast, then to AirPlay's music input, checked on a real receiver.
3. A Dolby Digital (AC-3) encoder of our own, from the public ATSC A/52 specification: one
   encoder for 2.0, 4.1 (2/2 + LFE) and 5.1 (3/2 + LFE). No FFmpeg, no GPL or LGPL.
4. 4.1 and 5.1 to video inputs: the stream served from Atrium, fetched and played by the box,
   its channels handed on over HDMI.
5. The engine's 4.1 layout and a network receiver as an output; a picker in the Mac and
   iPhone app.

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
  - 9, audio;
  - 43 and 46, system and HomeKit pairing.
- **mdns-sd, not the system's Bonjour.** Chosen for one pure-Rust path on macOS and Linux, with
  nothing to install. Bonjour would have needed no crate and found the devices at once (it
  keeps a cache); mdns-sd asks afresh and hears them in about 1.1 to 1.5 s. Hence the 3 s
  default.
- **One device announces itself twice and is one receiver.** AirPlay devices announce
  `_airplay._tcp` and `_raop._tcp` (`<MAC>@<name>`); they are matched by MAC address. A speaker
  that announces only `_raop._tcp` is still found.

## Known gaps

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
