//! The approved pictures: each scenario at each of its times, drawn headless at a small size
//! and kept in the repository (`bench/approved`). A picture that differs from its approved one
//! fails the check and writes the new picture and a picture of the difference beside it; approving
//! is one command with a reason, and the reason is kept in `bench/approved/LOG.md`.
//!
//! **An approved picture proves a look unchanged, not right**: it is the one that was looked at
//! and found good enough to keep, as the sound goldens are (`goldens/README.md`).

use std::path::{Path, PathBuf};

use crate::bench::scenario::Scenario;
use crate::bench::show::Show;
use crate::image::Image;

/// The size the approved pictures are drawn at: small, so that the repository does not grow by
/// megabytes (each is about 100 to 200 kB as a PNG).
pub const SIZE: (u32, u32) = (480, 300);

/// How far a channel of a pixel may be from the approved one and still be the same pixel, out of
/// 255. The GPU's arithmetic, the MSAA resolve and a driver's update move a pixel's colour by a few
/// levels and not more (on this Mac, the same scenario drawn twice is identical to the bit; between
/// machines I have no measurement, so this is a judgement, stated, and to be loosened by a measurement
/// and not by a failure that has not been understood).
pub const PIXEL_TOLERANCE: u8 = 6;

/// How large a share of the picture's pixels may be further off than `PIXEL_TOLERANCE`: a few pixels
/// along an edge that a rounding moved by one sample (1 in 1000 of 144,000 is 144 pixels). A look
/// that changed is a share of a picture: a streak is thousands.
pub const OFF_SHARE_TOLERATED: f64 = 0.001;

/// What two pictures of one size differ by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Comparison {
    /// Pixels with a channel further off than `PIXEL_TOLERANCE`.
    pub off: u64,
    /// The largest difference of any channel of any pixel.
    pub worst: u8,
    pub share: f64,
}

impl Comparison {
    pub fn passes(&self) -> bool {
        self.share <= OFF_SHARE_TOLERATED
    }
}

pub fn compare(approved: &Image, new: &Image) -> Result<Comparison, String> {
    if (approved.width, approved.height) != (new.width, new.height) {
        return Err(format!(
            "the approved picture is {}x{} and the new one {}x{}",
            approved.width, approved.height, new.width, new.height
        ));
    }
    let (mut off, mut worst) = (0u64, 0u8);
    for (one, other) in approved
        .pixels
        .chunks_exact(4)
        .zip(new.pixels.chunks_exact(4))
    {
        let largest = one
            .iter()
            .zip(other)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        worst = worst.max(largest);
        off += u64::from(largest > PIXEL_TOLERANCE);
    }
    Ok(Comparison {
        off,
        worst,
        share: off as f64 / (approved.pixels.len() / 4).max(1) as f64,
    })
}

/// A picture of where two pictures differ: the new picture dimmed, with every pixel that is
/// off in red and the others that differ at all brighter the more they do.
pub fn difference_picture(approved: &Image, new: &Image) -> Image {
    let mut pixels = Vec::with_capacity(new.pixels.len());
    for (one, other) in approved
        .pixels
        .chunks_exact(4)
        .zip(new.pixels.chunks_exact(4))
    {
        let largest = one
            .iter()
            .zip(other)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        if largest > PIXEL_TOLERANCE {
            pixels.extend([255, 0, 0, 255]);
        } else {
            let grey = (u16::from(other[0]) + u16::from(other[1]) + u16::from(other[2])) / 3;
            let dim = (grey / 3 + 120) as u8;
            let lift = (u16::from(largest) * 20).min(100) as u8;
            pixels.extend([dim.saturating_add(lift), dim, dim, 255]);
        }
    }
    Image {
        width: new.width,
        height: new.height,
        pixels,
    }
}

/// The file's name for a scenario at a time.
pub fn file_name(scenario: &str, seconds: f32) -> String {
    format!("{scenario}@{seconds}.png")
}

/// What checking one picture found.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Same(Comparison),
    /// It differs: the new picture and the picture of the difference are written beside the approved one.
    Differs {
        comparison: Comparison,
        new: PathBuf,
        difference: PathBuf,
    },
    /// There is no approved picture yet.
    Missing {
        new: PathBuf,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Checked {
    pub scenario: String,
    pub seconds: f32,
    pub verdict: Verdict,
}

impl Checked {
    pub fn passes(&self) -> bool {
        matches!(self.verdict, Verdict::Same(_))
    }

    /// One line for the person: what was found and, if it failed, what to do.
    pub fn says(&self) -> String {
        let name = file_name(&self.scenario, self.seconds);
        match &self.verdict {
            Verdict::Same(comparison) => format!(
                "ok      {name}: {} pixels off by more than {PIXEL_TOLERANCE}, worst {}",
                comparison.off, comparison.worst
            ),
            Verdict::Differs {
                comparison,
                new,
                difference,
            } => format!(
                "FAILED  {name}: {} pixels ({:.3}%) are off by more than {PIXEL_TOLERANCE} (worst {}), more than the {:.1}% allowed.\n        the new picture: {}\n        where it differs: {}\n        if the new look is the one you want: atrium-map --bench-approve {} --reason \"why it is right\"",
                comparison.off,
                comparison.share * 100.0,
                comparison.worst,
                OFF_SHARE_TOLERATED * 100.0,
                new.display(),
                difference.display(),
                self.scenario
            ),
            Verdict::Missing { new } => format!(
                "FAILED  {name}: there is no approved picture; the new one is {}\n        if it is right: atrium-map --bench-approve {} --reason \"why it is right\"",
                new.display(),
                self.scenario
            ),
        }
    }
}

/// A picture of a scenario at one time, drawn and set beside the approved one.
pub struct Judged {
    pub seconds: f32,
    pub name: String,
    pub new: Image,
    /// The approved picture, if there is one.
    pub held: Option<Image>,
    /// What the two differ by, if there is an approved picture.
    pub comparison: Option<Comparison>,
}

/// Draws the scenario at each of its times and compares each with its approved picture in `approved`.
/// It writes nothing: `check` writes what a failure leaves, and the MCP tool `bench` writes nothing at all.
pub fn judge(show: &mut Show, scenario: &Scenario, approved: &Path) -> Result<Vec<Judged>, String> {
    show.resized(SIZE.0, SIZE.1, 1.0);
    show.load(scenario)?;
    let mut found = Vec::new();
    for &seconds in &scenario.times {
        let new = show.picture(seconds, scenario.wind)?;
        let name = file_name(&scenario.name, seconds);
        let path = approved.join(&name);
        let (held, comparison) = if path.exists() {
            let held = Image::read_png(&path)?;
            let comparison = compare(&held, &new)?;
            (Some(held), Some(comparison))
        } else {
            (None, None)
        };
        found.push(Judged {
            seconds,
            name,
            new,
            held,
            comparison,
        });
    }
    Ok(found)
}

/// Draws the scenario at each of its times and compares each with its approved picture in `approved`;
/// a picture that differs or is missing is written beside the approved one.
pub fn check(
    show: &mut Show,
    scenario: &Scenario,
    approved: &Path,
) -> Result<Vec<Checked>, String> {
    let mut found = Vec::new();
    for judged in judge(show, scenario, approved)? {
        let Judged {
            seconds,
            name,
            new,
            held,
            comparison,
        } = judged;
        let verdict = match (held, comparison) {
            (Some(_), Some(comparison)) if comparison.passes() => Verdict::Same(comparison),
            (Some(held), Some(comparison)) => {
                let beside =
                    |suffix: &str| approved.join(name.replace(".png", &format!(".{suffix}.png")));
                let (new_path, difference_path) = (beside("new"), beside("diff"));
                new.write_png(&new_path)?;
                difference_picture(&held, &new).write_png(&difference_path)?;
                Verdict::Differs {
                    comparison,
                    new: new_path,
                    difference: difference_path,
                }
            }
            _ => {
                let new_path = approved.join(name.replace(".png", ".new.png"));
                new.write_png(&new_path)?;
                Verdict::Missing { new: new_path }
            }
        };
        found.push(Checked {
            scenario: scenario.name.clone(),
            seconds,
            verdict,
        });
    }
    Ok(found)
}

/// Draws the scenario at each of its times and keeps the pictures as the approved ones, with the
/// reason in the log. Returns the files written.
pub fn approve(
    show: &mut Show,
    scenario: &Scenario,
    approved: &Path,
    reason: &str,
    today: &str,
) -> Result<Vec<PathBuf>, String> {
    if reason.trim().is_empty() {
        return Err("approving a picture wants a reason: --reason \"why it is right\"".into());
    }
    show.resized(SIZE.0, SIZE.1, 1.0);
    show.load(scenario)?;
    let mut written = Vec::new();
    for &seconds in &scenario.times {
        let new = show.picture(seconds, scenario.wind)?;
        let name = file_name(&scenario.name, seconds);
        let path = approved.join(&name);
        new.write_png(&path)?;
        // the pictures a failed check left beside it are done with
        for suffix in ["new", "diff"] {
            let _ = std::fs::remove_file(
                approved.join(name.replace(".png", &format!(".{suffix}.png"))),
            );
        }
        let log = approved.join("LOG.md");
        let mut text = std::fs::read_to_string(&log).unwrap_or_else(|_| {
            "# Approved pictures\n\nEach picture is the one that was looked at and kept. It proves the look is unchanged, not that it is right.\n\n".to_string()
        });
        text.push_str(&format!("- {today} `{name}`: {}\n", reason.trim()));
        std::fs::write(&log, text)
            .map_err(|why| format!("{} does not write: {why}", log.display()))?;
        written.push(path);
    }
    Ok(written)
}

/// The date of a Unix time in seconds, as `2026-12-10` (days since 1970 turned into a civil date).
pub fn iso_date(unix_seconds: u64) -> String {
    let days = (unix_seconds / 86_400) as i64 + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Today, from the clock.
pub fn today() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    iso_date(seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(width: u32, height: u32, grey: u8) -> Image {
        Image {
            width,
            height,
            pixels: [grey, grey, grey, 255].repeat((width * height) as usize),
        }
    }

    #[test]
    fn the_same_picture_and_one_a_few_levels_off_are_the_same_and_a_changed_look_is_not() {
        let held = flat(100, 100, 100);
        assert_eq!(compare(&held, &held).unwrap().off, 0);
        // every pixel off by the tolerance: still the same
        let near = flat(100, 100, 100 + PIXEL_TOLERANCE);
        let comparison = compare(&held, &near).unwrap();
        assert_eq!((comparison.off, comparison.worst), (0, PIXEL_TOLERANCE));
        assert!(comparison.passes());
        // one more level and every pixel is off
        let far = flat(100, 100, 100 + PIXEL_TOLERANCE + 1);
        assert_eq!(compare(&held, &far).unwrap().off, 10_000);
        assert!(!compare(&held, &far).unwrap().passes());
    }

    #[test]
    fn a_few_pixels_off_along_an_edge_pass_and_a_streak_does_not() {
        let held = flat(100, 100, 100);
        let mut few = held.clone();
        for pixel in few.pixels.chunks_exact_mut(4).take(10) {
            pixel[0] = 200;
        }
        let comparison = compare(&held, &few).unwrap();
        assert_eq!(comparison.off, 10);
        assert!(comparison.passes(), "10 of 10,000 is 0.1%");
        let mut streak = held.clone();
        for pixel in streak.pixels.chunks_exact_mut(4).take(200) {
            pixel[0] = 200;
        }
        assert!(!compare(&held, &streak).unwrap().passes());
    }

    #[test]
    fn pictures_of_two_sizes_are_an_error_and_not_a_pass() {
        assert!(compare(&flat(10, 10, 0), &flat(10, 11, 0))
            .unwrap_err()
            .contains("10x10"));
    }

    #[test]
    fn the_difference_picture_marks_the_pixels_that_are_off_in_red_and_only_those() {
        let held = flat(4, 1, 100);
        let mut new = held.clone();
        new.pixels[0] = 200;
        let difference = difference_picture(&held, &new);
        assert_eq!(&difference.pixels[0..4], &[255, 0, 0, 255]);
        assert_ne!(&difference.pixels[4..8], &[255, 0, 0, 255]);
    }

    #[test]
    fn a_file_is_named_for_its_scenario_and_time() {
        assert_eq!(file_name("sea", 0.0), "sea@0.png");
        assert_eq!(file_name("sea", 1.5), "sea@1.5.png");
    }

    #[test]
    fn the_date_of_a_unix_time_is_the_civil_date() {
        assert_eq!(iso_date(0), "1970-01-01");
        assert_eq!(iso_date(951_782_400), "2000-02-29");
        assert_eq!(iso_date(1_781_222_400), "2026-06-12");
        assert_eq!(iso_date(1_796_947_200), "2026-12-11");
    }
}
