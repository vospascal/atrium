//! What a frame costs and what it draws, as the stats panel shows it (key `I`, the `stats` tool):
//! the frames a second, the processor's time for each frame (making the draw list, recording and
//! submitting it), the GPU's time for the frame and for each of its passes, what is drawn, what is
//! held, and, when asked (shift-`I`, `stats {"parts": true}`), what each part of the frame costs by
//! leaving it out (`bench/profile.rs`). Pure: the window gives it the times.
//!
//! The GPU's pass times are its timestamps, and on this Mac the GPU overlaps passes: each is shown as what it
//! adds to the frame (`pass_timer::frame_times`), so they add up to the frame's own time, from the first
//! pass's start to the last one's end. What a part costs is the surer number (`bench::profile::says_passes`).

use std::time::Duration;

use serde::Serialize;

use crate::frame_rate::FrameRate;

/// The mean and the longest of some times, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Spread {
    pub mean_ms: f64,
    pub worst_ms: f64,
}

/// Times gathered until they are read, which starts them again.
#[derive(Debug, Default)]
pub struct Samples {
    sum: f64,
    worst: f64,
    count: u32,
}

impl Samples {
    pub fn add(&mut self, time: Duration) {
        let milliseconds = time.as_secs_f64() * 1000.0;
        self.sum += milliseconds;
        self.worst = self.worst.max(milliseconds);
        self.count += 1;
    }

    /// The mean and the longest since the last reading, if any came; then none.
    pub fn read(&mut self) -> Option<Spread> {
        let spread = (self.count > 0).then(|| Spread {
            mean_ms: self.sum / f64::from(self.count),
            worst_ms: self.worst,
        });
        *self = Samples::default();
        spread
    }
}

/// The processor's time for a frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Processor {
    /// Making the frame's draw list (`Screen::draws`).
    pub list: Spread,
    /// Recording the frame's commands and submitting them (`Renderer::draw`).
    pub record: Spread,
}

/// A time with its name, and the name of what it is a share of, if it is one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Named {
    pub name: String,
    pub ms: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub within: Option<String>,
}

impl Named {
    pub fn of(name: &str, time: Duration) -> Named {
        Named {
            name: name.to_string(),
            ms: time.as_secs_f64() * 1000.0,
            within: None,
        }
    }
}

/// The GPU's own time for a frame and for each of its passes, from its timestamps (`pass_timer.rs`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Gpu {
    /// From the start of the first pass to the end of the last.
    pub frame_ms: f64,
    pub passes: Vec<Named>,
}

/// What each part of a frame costs: the frame whole, and what leaving each part out saves
/// (`bench::profile::parts`), at the window's size. `rest_ms` is what is left: the sky, the panels,
/// the pins and what a frame costs with nothing in it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Parts {
    pub frame_ms: f64,
    pub parts: Vec<Named>,
    pub rest_ms: f64,
    pub size: (u32, u32),
}

impl Parts {
    /// From a profile's lines: the whole first, then one without each part.
    pub fn of(lines: &[crate::bench::profile::Line], size: (u32, u32)) -> Option<Parts> {
        let whole = lines.first()?.frame;
        let parts: Vec<Named> = lines[1..]
            .iter()
            .filter_map(|line| {
                let part = line.left_out?;
                Some(Named {
                    within: part.within().map(|whole| whole.name().to_string()),
                    ..Named::of(part.name(), whole.saturating_sub(line.frame))
                })
            })
            .collect();
        let frame_ms = whole.as_secs_f64() * 1000.0;
        // a share of another part is in that part's cost already
        let own: f64 = parts
            .iter()
            .filter(|part| part.within.is_none())
            .map(|part| part.ms)
            .sum();
        let rest_ms = (frame_ms - own).max(0.0);
        Some(Parts {
            frame_ms,
            parts,
            rest_ms,
            size,
        })
    }
}

/// A holder of the GPU's memory and how much it holds.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Held {
    pub name: String,
    pub mb: f64,
}

/// Everything the panel and the tool say.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stats {
    /// The window's frames over the last half second; none headless or at rest.
    pub frames: Option<FrameRate>,
    /// Whether the window's frames wait for the screen's refresh; none headless.
    pub vsync: Option<bool>,
    pub processor: Option<Processor>,
    pub gpu: Option<Gpu>,
    pub plants: crate::plants::Counted,
    pub trees: crate::tree_forms::Counted,
    /// What the renderer holds of the GPU's memory, the largest first.
    pub held: Vec<Held>,
    /// The last measure of what each part costs, if one was asked for.
    pub parts: Option<Parts>,
}

impl Stats {
    /// The panel's lines.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        match &self.frames {
            Some(frames) => lines.push(format!(
                "{:.0} fps   {:.1} ms a frame, worst {:.1}{}",
                frames.per_second,
                frames.mean_ms,
                frames.worst_ms,
                match self.vsync {
                    Some(true) => "   vsync (U: off)",
                    Some(false) => "   no vsync (U: on)",
                    None => "",
                }
            )),
            None => lines.push("at rest: no frames drawn just now".to_string()),
        }
        if let Some(processor) = &self.processor {
            lines.push(format!(
                "cpu   list {:.1} (worst {:.1})   record {:.1} (worst {:.1})",
                processor.list.mean_ms,
                processor.list.worst_ms,
                processor.record.mean_ms,
                processor.record.worst_ms
            ));
        }
        if let Some(gpu) = &self.gpu {
            lines.push(format!("gpu   frame {:.1} ms", gpu.frame_ms));
            // the passes two to a line; one that reads 0 drew into the frame's own target and is not timed
            let passes: Vec<String> = gpu
                .passes
                .iter()
                .filter(|pass| pass.ms > 0.0)
                .map(|pass| format!("{} {:.1}", pass.name.trim_start_matches("pass "), pass.ms))
                .collect();
            for pair in passes.chunks(2) {
                lines.push(format!("      {}", pair.join("   ")));
            }
        }
        let plants = &self.plants;
        lines.push(format!(
            "plants   {} tufts, {} far, {} blocks in {} chunks",
            millions(plants.tufts),
            millions(plants.as_triangles),
            plants.blocks,
            plants.chunks
        ));
        let trees = &self.trees;
        lines.push(format!(
            "trees   {} near ({} few leaves), {} far, {} hidden",
            trees.full, trees.few_leaves, trees.far, trees.hidden
        ));
        lines.push(format!(
            "        {} triangles, {} shadows of {} standing",
            millions(trees.triangles),
            trees.shadows,
            trees.standing
        ));
        let total: f64 = self.held.iter().map(|held| held.mb).sum();
        lines.push(format!("held   {total:.0} MB, the most by"));
        for held in self.held.iter().take(2) {
            lines.push(format!("      {} {:.0}", held.name, held.mb));
        }
        match &self.parts {
            Some(parts) => {
                lines.push(format!(
                    "parts at {}x{}: {:.1} ms a frame",
                    parts.size.0, parts.size.1, parts.frame_ms
                ));
                let named: Vec<String> = parts
                    .parts
                    .iter()
                    .map(|part| match &part.within {
                        Some(whole) => format!("({} {:.1} of {whole})", part.name, part.ms),
                        None => format!("{} {:.1}", part.name, part.ms),
                    })
                    .chain(std::iter::once(format!("the rest {:.1}", parts.rest_ms)))
                    .collect();
                for pair in named.chunks(2) {
                    lines.push(format!("      {}", pair.join("   ")));
                }
            }
            None => lines.push("shift-I: what each part costs".to_string()),
        }
        lines
    }
}

/// The window's readings while the panel is shown: each frame's times go in, and every half second
/// (`FrameCounter::EVERY`) they are read into what the panel says.
#[derive(Debug, Default)]
pub struct Keeper {
    pub shown: bool,
    list: Samples,
    record: Samples,
    gpu_frames: Samples,
    pub processor: Option<Processor>,
    pub gpu: Option<Gpu>,
    pub parts: Option<Parts>,
}

impl Keeper {
    /// A frame was drawn: its list took `list` and its recording `record`, and the GPU's times of
    /// some earlier frame came, if any did.
    pub fn frame(
        &mut self,
        list: Duration,
        record: Duration,
        gpu: Option<crate::pass_timer::FrameTimes>,
    ) {
        self.list.add(list);
        self.record.add(record);
        if let Some(times) = gpu {
            self.gpu_frames.add(times.frame);
            let mut reading = Gpu {
                frame_ms: times.frame.as_secs_f64() * 1000.0,
                passes: times
                    .passes
                    .iter()
                    .map(|(name, time)| Named::of(name, *time))
                    .collect(),
            };
            // the frame's time said is the half second's mean, once one is read
            if let Some(held) = &self.gpu {
                reading.frame_ms = held.frame_ms;
            }
            self.gpu = Some(reading);
        }
    }

    /// Half a second is over: the processor's times and the GPU's frame are its means.
    pub fn read(&mut self) {
        if let (Some(list), Some(record)) = (self.list.read(), self.record.read()) {
            self.processor = Some(Processor { list, record });
        }
        if let (Some(spread), Some(gpu)) = (self.gpu_frames.read(), self.gpu.as_mut()) {
            gpu.frame_ms = spread.mean_ms;
        }
    }
}

/// What `held` holds, in MB, the largest first (`Renderer::held`, in bytes).
pub fn held(held: &[(&'static str, u64)]) -> Vec<Held> {
    let mut holders: Vec<Held> = held
        .iter()
        .map(|(name, bytes)| Held {
            name: (*name).to_string(),
            mb: *bytes as f64 / 1.0e6,
        })
        .collect();
    holders.sort_by(|one, other| other.mb.total_cmp(&one.mb));
    holders
}

/// A count in millions, or as it is under ten thousand.
fn millions(count: u64) -> String {
    if count < 10_000 {
        count.to_string()
    } else {
        format!("{:.2} M", count as f64 / 1.0e6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::profile::{Line, Part};

    fn milliseconds(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    #[test]
    fn samples_give_their_mean_and_worst_once_and_then_start_again() {
        let mut samples = Samples::default();
        assert_eq!(samples.read(), None);
        for value in [2, 4, 9] {
            samples.add(milliseconds(value));
        }
        assert_eq!(
            samples.read(),
            Some(Spread {
                mean_ms: 5.0,
                worst_ms: 9.0
            })
        );
        assert_eq!(samples.read(), None);
    }

    #[test]
    fn a_part_costs_what_leaving_it_out_saves_and_the_rest_is_what_no_part_holds() {
        let lines = [
            Line {
                left_out: None,
                frame: milliseconds(12),
            },
            Line {
                left_out: Some(Part::Plants),
                frame: milliseconds(8),
            },
            Line {
                left_out: Some(Part::Ground),
                frame: milliseconds(6),
            },
            Line {
                left_out: Some(Part::Water),
                frame: milliseconds(10),
            },
        ];
        let parts = Parts::of(&lines, (100, 50)).expect("a whole frame");
        assert_eq!(parts.frame_ms, 12.0);
        let water = Named {
            within: Some("the ground".into()),
            ..Named::of("water", milliseconds(2))
        };
        assert_eq!(
            parts.parts,
            vec![
                Named::of("plants", milliseconds(4)),
                Named::of("the ground", milliseconds(6)),
                water
            ]
        );
        // the water is the ground's, so the rest is what neither plants nor the ground hold
        assert_eq!(parts.rest_ms, 2.0);
        assert_eq!(Parts::of(&[], (1, 1)), None);
    }

    #[test]
    fn the_panel_says_the_frames_the_gpu_what_is_drawn_and_how_to_measure_the_parts() {
        let stats = Stats {
            vsync: Some(false),
            frames: Some(FrameRate {
                per_second: 60.0,
                mean_ms: 16.7,
                worst_ms: 20.0,
                frames: 30,
            }),
            processor: None,
            gpu: Some(Gpu {
                frame_ms: 11.0,
                passes: vec![
                    Named::of("frame", milliseconds(7)),
                    Named::of("over the frame", Duration::ZERO),
                ],
            }),
            plants: crate::plants::Counted {
                chunks: 2,
                blocks: 9,
                tufts: 1_250_000,
                as_triangles: 1_000_000,
            },
            trees: crate::tree_forms::Counted::default(),
            held: held(&[
                ("meshes", 27_000_000),
                ("trees", 13_000_000),
                ("water", 21_000_000),
            ]),
            parts: None,
        };
        let lines = stats.lines();
        assert_eq!(
            lines[0],
            "60 fps   16.7 ms a frame, worst 20.0   no vsync (U: on)"
        );
        assert!(lines.contains(&"gpu   frame 11.0 ms".to_string()));
        // a pass that reads 0 is not said
        assert!(lines.contains(&"      frame 7.0".to_string()));
        assert!(lines
            .iter()
            .any(|line| line.starts_with("plants   1.25 M tufts, 1.00 M far")));
        assert!(lines.contains(&"held   61 MB, the most by".to_string()));
        assert!(lines.contains(&"      water 21".to_string()));
        assert_eq!(
            lines.last().map(String::as_str),
            Some("shift-I: what each part costs")
        );
    }
}
