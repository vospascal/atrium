//! The channel layouts AC-3 carries: one, two or three front speakers,
//! none, one or two surrounds, with or without a subwoofer (LFE). Fourteen
//! in all, from mono to 5.1.
//!
//! Samples come interleaved in the order WAV files and Atrium's engine use:
//! L, R, C, LFE, then the surround (S) or surrounds (Ls, Rs), with what the
//! layout lacks left out. Mono is C alone.

use std::fmt;
use std::str::FromStr;

/// The front speakers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Front {
    /// C alone.
    Centre,
    /// L and R.
    Pair,
    /// L, C and R.
    PairAndCentre,
}

/// The surround speakers behind or beside the listener.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Surround {
    None,
    /// One, behind (S).
    Single,
    /// A pair (Ls, Rs).
    Pair,
}

/// A channel layout: which speakers carry a channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Layout {
    pub front: Front,
    pub surround: Surround,
    /// A subwoofer channel (LFE), band-limited to 120 Hz by the encoder's
    /// caller.
    pub lfe: bool,
}

impl Layout {
    /// L, R.
    pub const STEREO: Layout = Layout::new(Front::Pair, Surround::None, false);
    /// L, R, LFE, Ls, Rs.
    pub const FOUR_ONE: Layout = Layout::new(Front::Pair, Surround::Pair, true);
    /// L, R, C, LFE, Ls, Rs.
    pub const FIVE_ONE: Layout = Layout::new(Front::PairAndCentre, Surround::Pair, true);

    /// Every layout AC-3 carries, the fewest channels first.
    pub const ALL: [Layout; 14] = {
        use Front::{Centre, Pair, PairAndCentre};
        use Surround::{None, Pair as Two, Single};
        [
            Layout::new(Centre, None, false),
            Layout::new(Centre, None, true),
            Layout::new(Pair, None, false),
            Layout::new(Pair, None, true),
            Layout::new(PairAndCentre, None, false),
            Layout::new(Pair, Single, false),
            Layout::new(PairAndCentre, None, true),
            Layout::new(Pair, Single, true),
            Layout::new(Pair, Two, false),
            Layout::new(PairAndCentre, Single, false),
            Layout::new(Pair, Two, true),
            Layout::new(PairAndCentre, Single, true),
            Layout::new(PairAndCentre, Two, false),
            Layout::new(PairAndCentre, Two, true),
        ]
    };

    pub const fn new(front: Front, surround: Surround, lfe: bool) -> Self {
        Self {
            front,
            surround,
            lfe,
        }
    }

    /// Interleaved channels.
    pub const fn channels(self) -> usize {
        let front = match self.front {
            Front::Centre => 1,
            Front::Pair => 2,
            Front::PairAndCentre => 3,
        };
        let surround = match self.surround {
            Surround::None => 0,
            Surround::Single => 1,
            Surround::Pair => 2,
        };
        front + surround + self.lfe as usize
    }

    /// Whether AC-3 has a coding mode for it: a lone centre takes no
    /// surrounds (AC-3's 1/0 mode has none).
    pub const fn is_coded(self) -> bool {
        !matches!(self.front, Front::Centre) || matches!(self.surround, Surround::None)
    }

    /// AC-3's coding mode (`acmod`, §5.4.2.3), the input channel of each
    /// full-band channel in AC-3's order (L, C, R, then the surrounds),
    /// and the LFE's input channel.
    pub(crate) fn arrangement(self) -> (u32, Vec<usize>, Option<usize>) {
        // Input positions: the layout's channels in L R C LFE S|Ls Rs
        // order, with absent ones left out.
        let has_pair = !matches!(self.front, Front::Centre);
        let has_centre = !matches!(self.front, Front::Pair);
        let mut position = 0;
        let mut next = |present: bool| {
            present.then(|| {
                position += 1;
                position - 1
            })
        };
        let left = next(has_pair);
        let right = next(has_pair);
        let centre = next(has_centre);
        let lfe = next(self.lfe);
        let surrounds: Vec<usize> = (0..match self.surround {
            Surround::None => 0,
            Surround::Single => 1,
            Surround::Pair => 2,
        })
            .filter_map(|_| next(true))
            .collect();
        let full_band: Vec<usize> = [left, centre, right]
            .into_iter()
            .flatten()
            .chain(surrounds)
            .collect();
        let coding_mode = match (self.front, self.surround) {
            (Front::Centre, _) => 1,
            (Front::Pair, Surround::None) => 2,
            (Front::PairAndCentre, Surround::None) => 3,
            (Front::Pair, Surround::Single) => 4,
            (Front::PairAndCentre, Surround::Single) => 5,
            (Front::Pair, Surround::Pair) => 6,
            (Front::PairAndCentre, Surround::Pair) => 7,
        };
        (coding_mode, full_band, lfe)
    }
}

/// The usual name: "5.1", "4.0" (two fronts, two surrounds), "3.0" (L C
/// R), and Dolby's front/surround form where no usual name is unambiguous
/// ("2/1", "3/1.1").
impl fmt::Display for Layout {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let subwoofer = if self.lfe { 1 } else { 0 };
        match self.surround {
            Surround::Single => {
                let front = if matches!(self.front, Front::Pair) {
                    2
                } else {
                    3
                };
                write!(formatter, "{front}/1")?;
                if self.lfe {
                    formatter.write_str(".1")?;
                }
                Ok(())
            }
            _ => write!(formatter, "{}.{subwoofer}", self.channels() - subwoofer),
        }
    }
}

/// A layout that is not one AC-3 carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownLayout(pub String);

impl fmt::Display for UnknownLayout {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<String> = Layout::ALL.iter().map(Layout::to_string).collect();
        write!(
            formatter,
            "`{}` is not a layout; one of {}",
            self.0,
            names.join(", ")
        )
    }
}

impl std::error::Error for UnknownLayout {}

/// Any name [`Display`](fmt::Display) gives, and "mono" and "stereo".
impl FromStr for Layout {
    type Err = UnknownLayout;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let wanted = match text.trim().to_ascii_lowercase().as_str() {
            "mono" => "1.0".to_owned(),
            "stereo" => "2.0".to_owned(),
            other => other.to_owned(),
        };
        Layout::ALL
            .into_iter()
            .find(|layout| layout.to_string() == wanted)
            .ok_or_else(|| UnknownLayout(text.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layout_has_its_own_name_and_reads_back() {
        let names: Vec<String> = Layout::ALL.iter().map(Layout::to_string).collect();
        assert_eq!(
            names,
            [
                "1.0", "1.1", "2.0", "2.1", "3.0", "2/1", "3.1", "2/1.1", "4.0", "3/1", "4.1",
                "3/1.1", "5.0", "5.1"
            ]
        );
        for layout in Layout::ALL {
            assert_eq!(layout.to_string().parse(), Ok(layout));
            assert!(layout.is_coded());
        }
        assert_eq!("stereo".parse(), Ok(Layout::STEREO));
        assert!("7.1".parse::<Layout>().is_err());
    }

    /// AC-3 orders the fronts L C R and the surrounds after; the input
    /// comes L R C LFE then the surrounds.
    #[test]
    fn channels_are_arranged_in_ac3_order() {
        assert_eq!(
            Layout::FIVE_ONE.arrangement(),
            (7, vec![0, 2, 1, 4, 5], Some(3))
        );
        assert_eq!(
            Layout::FOUR_ONE.arrangement(),
            (6, vec![0, 1, 3, 4], Some(2))
        );
        assert_eq!(Layout::STEREO.arrangement(), (2, vec![0, 1], None));
        let mono = Layout::new(Front::Centre, Surround::None, false);
        assert_eq!(mono.arrangement(), (1, vec![0], None));
        let three_one_one = Layout::new(Front::PairAndCentre, Surround::Single, true);
        assert_eq!(three_one_one.arrangement(), (5, vec![0, 2, 1, 4], Some(3)));
        let two_one = Layout::new(Front::Pair, Surround::Single, false);
        assert_eq!(two_one.arrangement(), (4, vec![0, 1, 2], None));
    }

    #[test]
    fn a_lone_centre_takes_no_surrounds() {
        assert!(!Layout::new(Front::Centre, Surround::Pair, false).is_coded());
        assert_eq!(Layout::ALL.len(), 14);
    }

    #[test]
    fn the_named_layouts_keep_their_order() {
        assert_eq!(Layout::FIVE_ONE.channels(), 6);
        assert_eq!(Layout::FOUR_ONE.channels(), 5);
    }
}
