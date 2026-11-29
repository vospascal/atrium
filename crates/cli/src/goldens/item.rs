//! One golden's render, made the way `atrium-cli run … --render` makes it,
//! then hashed and analysed.

use atrium_analysis::{analyse, Settings, Signal};

use super::compare::Measured;
use super::file::{Made, SampleFacts};
use super::measure::measure;
use super::sha256::hash_samples;

/// Render what `made` says and measure it: the same stepped session `run`
/// plays (`run::session::render`), its samples hashed as a float WAV would
/// hold them, and the analyser's numbers from the samples and the scene's
/// calibration, as `atrium-cli analyse` reads a render and its sidecar.
pub(super) fn render_and_measure(made: &Made) -> Result<Measured, String> {
    let settings = made.settings()?;
    let rendered = crate::run::session::render(&made.scene, &settings)
        .map_err(|error| format!("{}: {error}", made.scene))?;
    let channels = rendered.channels();
    let signal = Signal {
        interleaved: rendered.frames(),
        channels,
        sample_rate: rendered.sample_rate(),
        channel_names: rendered
            .channel_names()
            .into_iter()
            .map(str::to_owned)
            .collect(),
    };
    let report = analyse(
        &signal,
        &Settings {
            full_scale_db_spl: Some(rendered.full_scale_db_spl()),
        },
    );
    Ok(Measured {
        samples: SampleFacts {
            channels,
            frames: rendered.frames().len() / channels,
            sha256: hash_samples(rendered.frames()),
        },
        seed: rendered.seed(),
        numbers: measure(&report),
    })
}
