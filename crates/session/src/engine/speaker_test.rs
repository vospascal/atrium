//! The speaker test's call: a blackbird, cut and prepared once per process
//! (`atrium::engine::scene::prepare_call`) and handed to every scene built,
//! so clicking a speaker costs the audio thread no decoding.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use atrium::engine::scene::{prepare_call, SpeakerTest};

/// The recording the call is cut from: a blackbird's song, mellow and
/// recognisable from any speaker. Relative to the working directory, as
/// every sound a scene names is.
const CALL_RECORDING: &str = "assets/birds/merel/merel-zang_1.mp3";

/// A speaker test with the call in it. Without the recording (a session run
/// from elsewhere) the full-range speakers get a soft pulse instead.
pub(crate) fn speaker_test() -> SpeakerTest {
    static CALL: OnceLock<(Arc<[f32]>, f32)> = OnceLock::new();
    let (call, rate) =
        CALL.get_or_init(
            || match atrium::audio::decode::decode_file(Path::new(CALL_RECORDING)) {
                Ok(recording) => {
                    let rate = recording.sample_rate as f32;
                    (Arc::from(prepare_call(&recording.samples, rate)), rate)
                }
                Err(error) => {
                    eprintln!("atrium: no call for the speaker test ({CALL_RECORDING}): {error}");
                    (Arc::from(Vec::new()), 48_000.0)
                }
            },
        );
    SpeakerTest::new(call.clone(), *rate)
}
