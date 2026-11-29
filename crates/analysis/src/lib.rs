//! One report for a recording or a render: level, colour, texture, events,
//! movement and space, each from a published definition, as numbers (`Report`, JSON
//! for the comparison tool), as a one-screen text (`summary`) and as a
//! picture (`picture`). Reports side by side, where the others differ from a
//! reference (`compare`, `comparison_summary`, `comparison_picture`). A long
//! recording cut into its takes, rests, types and bouts (`cut`,
//! `cut_summary`, `cut_picture`). The same measures on a stream, a column
//! every 50 ms while a scene plays (`Live`). And three tools for hearing
//! where two files differ: a file split into parts to listen to (`split`),
//! one file filtered to another's colour (`match_colour`), and what is heard
//! by psychoacoustic models (`heard`, in every calibrated report).
//!
//! Pure functions on samples: no engine type, no file. The measures cannot
//! depend on the engine they measure, and each is tested against a signal
//! whose answer is known by hand. The design record is the crate README.

mod analyse;
mod bands;
mod colour_match;
mod compare;
mod cut;
mod envelope;
mod foreground;
mod frequency_rows;
mod heard;
mod level;
mod live;
mod movement;
mod notes;
mod onsets;
mod over_time;
mod parts;
mod picture;
mod report;
mod short_time;
mod signal;
mod space;
mod spectrum;
mod statistics;
mod summary;
mod texture;
mod weighting;

#[cfg(test)]
mod test_signals;

pub use analyse::analyse;
pub use colour_match::{match_colour, BandGain, ColourMatch};
pub use compare::{
    band_loudness, compare, comparison_summary, parts_summary, AbsoluteLevels, BandDifference,
    BeatLists, ClassDifference, ColourDifferences, Compared, Comparison, Difference, Differences,
    EventDifferences, FileFacts, ForegroundDifferences, HeardBand, HeardDifferences,
    LevelDifferences, Moment, MovementDifferences, NoiseSwellDifferences, OctaveDifference,
    OctaveLeadDifference, OffsetDifference, OverTimeDifferences, PartialDifference,
    PartialsDifferences, PercentileDifference, Place, PulseDifferences, RateDifference, Ratio,
    SlowBandDifference, SlowDifferences, SpaceDifferences, StrikeDifferences, SwellDifferences,
    TextureClass, TextureDifferences,
};
pub use cut::{
    cut, cut_summary, BandSpread, BoutCriterion, Bouts, CriterionDecision, Cut, CutSettings,
    DetectionBand, DropReason, Dropped, Event, Gaps, LevelSeries, OneProcess, Process, Run, Take,
    Thresholds, TwoProcesses, TypeGroup, Types,
};
pub use heard::{bark_to_hertz, heard, Heard};
pub use level::power_while_sounding;
pub use live::{Column, Live};
pub use parts::{split, Part, PartName, SplitSettings};
pub use picture::{comparison_picture, cut_picture, picture};
pub use report::{
    BandLevel, Binaural, BinauralBand, BinauralBeat, Colour, Distribution, Events, Foreground,
    LeadingNote, Level, LevelUnit, Levels, ModulationCorrelation, Movement, NoiseSwell,
    NoiseSwells, OctaveLead, OverTime, Partial, PartialInteraural, Pulse, Report, Segment,
    SignalFacts, SlowBand, SlowMovement, Space, Spread, Strike, StrikeBeat, StrikePartial, Strikes,
    Subband, SubbandCorrelation, Swells, Texture, REPORT_VERSION,
};
pub use signal::{Settings, Signal};
pub use summary::summary;
