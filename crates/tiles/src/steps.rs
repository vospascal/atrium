//! How long each step of a making took: of a layout, of the cutting of its pieces. It is for a
//! person who asks where the time goes; nothing that is made depends on it.

use std::fmt;
use std::time::{Duration, Instant};

/// The steps of one making and how long each took, in the order they ran.
#[derive(Debug, Clone, Default)]
pub struct StepTimes {
    steps: Vec<(&'static str, Duration)>,
}

impl StepTimes {
    /// Each step's name and how long it took, in the order they ran.
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, Duration)> + '_ {
        self.steps.iter().copied()
    }

    /// All the steps together.
    pub fn total(&self) -> Duration {
        self.steps.iter().map(|(_, took)| *took).sum()
    }
}

/// The steps that took a tenth of a millisecond or more, as `links 3.1 ms, ground 5.0 ms`.
impl fmt::Display for StepTimes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown: Vec<String> = self
            .steps
            .iter()
            .filter(|(_, took)| took.as_micros() >= 100)
            .map(|(name, took)| format!("{name} {:.1} ms", took.as_secs_f64() * 1000.0))
            .collect();
        formatter.write_str(&shown.join(", "))
    }
}

/// Times the steps of one making: `step` names what was done since the step before it.
pub(crate) struct Clock {
    last: Instant,
    steps: Vec<(&'static str, Duration)>,
}

impl Clock {
    pub(crate) fn new() -> Clock {
        #[cfg(test)]
        crate::counted::started();
        Clock {
            last: Instant::now(),
            steps: Vec::new(),
        }
    }

    /// What ran since the clock was made, or since the step before, was `name`.
    pub(crate) fn step(&mut self, name: &'static str) {
        let now = Instant::now();
        self.steps.push((name, now - self.last));
        #[cfg(test)]
        crate::counted::noted(name);
        self.last = now;
    }

    pub(crate) fn done(self) -> StepTimes {
        StepTimes { steps: self.steps }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::counted;
    use crate::{Layout, Start, TileMap};

    /// A measurement, not a check: how long the start map, each step of its layout and each step of
    /// the cutting take as the map grows, seed 1, past the most hexes `Start::new` allows. Run it
    /// in release:
    /// `cargo test --release -p atrium-tiles -- --ignored --nocapture the_steps_of_a_start_map_as_it_grows`.
    /// It measures 780 to 25 thousand tiles (a minute). `ATRIUM_TILES_SIZES=224x224,316x316` before
    /// the command measures those sizes instead: 50 and 100 thousand tiles, minutes each. The most
    /// memory it held is what `/usr/bin/time -l` says of the test's own program. `made` is one number
    /// for all the pieces: the same before and after a change that should only be faster.
    ///
    /// `ATRIUM_TILES_MEMORY=1` before the command also says where the memory goes: for every step
    /// what it left held and the most that was held while it ran, and what the layout, the pieces
    /// and what is kept for the next layout hold when the rest is dropped. The counting slows the
    /// steps that run on every core, so the times of such a run are not the times.
    #[test]
    #[ignore = "a measurement: prints the time of every step for start maps of growing size"]
    fn the_steps_of_a_start_map_as_it_grows() {
        let asked = std::env::var("ATRIUM_TILES_SIZES").unwrap_or_default();
        let sizes: Vec<(usize, usize)> = if asked.is_empty() {
            vec![(30, 26), (70, 70), (100, 100), (158, 158)]
        } else {
            asked
                .split(',')
                .map(|size| {
                    let (columns, rows) = size.split_once('x').expect("a size is <columns>x<rows>");
                    (
                        columns.parse().expect("columns are a whole number"),
                        rows.parse().expect("rows are a whole number"),
                    )
                })
                .collect()
        };
        let memory = std::env::var("ATRIUM_TILES_MEMORY").is_ok_and(|asked| asked == "1");
        for (columns, rows) in sizes {
            let start = Start::past_the_most(columns, rows);
            if memory {
                counted::counting();
            }
            let started = Instant::now();
            let map = TileMap::started(&start, 1);
            let start_time = started.elapsed();
            let (layout, layout_steps) = Layout::timed(&map, 1);
            let (pieces, piece_steps) = layout.pieces_timed();
            let with_layout = counted::held();
            // One number for everything that was made: it changes if any piece's drawing, heights,
            // trees or water does, so a faster step can be seen to make the same bytes.
            let made = pieces.fingerprints().fold(0u64, |made, (piece, print)| {
                made.rotate_left(7)
                    ^ print
                    ^ ((piece.column() as u64) << 32)
                    ^ (piece.row() as u64 & 0xffff_ffff)
            });
            println!(
                "{columns}x{rows}, {} tiles, {} pieces, made {made:016x}: start map {:.0} ms, layout {:.0} ms, pieces {:.0} ms\n  layout steps: {layout_steps}\n  pieces steps: {piece_steps}",
                columns * rows,
                pieces.fingerprints().count(),
                start_time.as_secs_f64() * 1000.0,
                layout_steps.total().as_secs_f64() * 1000.0,
                piece_steps.total().as_secs_f64() * 1000.0,
            );
            if memory {
                let megabytes = |bytes: isize| bytes as f64 / 1e6;
                let steps = counted::steps();
                let most = steps.iter().map(|step| step.most).max().unwrap_or(0);
                let mut before = 0;
                let shown: Vec<String> = steps
                    .iter()
                    .map(|step| {
                        let left = step.held - before;
                        before = step.held;
                        format!(
                            "{} {:+.0} (most {:.0}, resident {:.0})",
                            step.name,
                            megabytes(left),
                            megabytes(step.most),
                            megabytes(step.resident)
                        )
                    })
                    .collect();
                let kept = layout.kept();
                let without_layout = counted::held();
                drop(kept);
                let without_kept = counted::held();
                drop(pieces);
                let without_pieces = counted::held();
                println!(
                    "  memory, MB: the most held {:.0} ({:.1} KB a tile); at the end the layout holds {:.0} (of which kept for the next {:.0}), the pieces {:.0}, the map {:.0}\n  each step, what it left, the most held while it ran and what the system had for the program after it: {}",
                    megabytes(most),
                    most as f64 / 1e3 / (columns * rows) as f64,
                    megabytes(with_layout - without_kept),
                    megabytes(without_layout - without_kept),
                    megabytes(without_kept - without_pieces),
                    megabytes(without_pieces),
                    shown.join(", ")
                );
            }
        }
    }

    #[test]
    fn the_steps_are_kept_in_order_and_add_up_and_a_step_of_no_time_is_not_shown() {
        let times = StepTimes {
            steps: vec![
                ("links", Duration::from_micros(3100)),
                ("ground", Duration::from_micros(40)),
                ("warp", Duration::from_millis(5)),
            ],
        };
        let names: Vec<&str> = times.iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["links", "ground", "warp"]);
        assert_eq!(times.total(), Duration::from_micros(8140));
        assert_eq!(times.to_string(), "links 3.1 ms, warp 5.0 ms");
    }

    #[test]
    fn a_clock_names_what_ran_since_the_step_before() {
        let mut clock = Clock::new();
        clock.step("first");
        std::thread::sleep(Duration::from_millis(2));
        clock.step("second");
        let times = clock.done();
        let steps: Vec<(&str, Duration)> = times.iter().collect();
        assert_eq!(steps.len(), 2);
        assert_eq!((steps[0].0, steps[1].0), ("first", "second"));
        assert!(steps[1].1 >= Duration::from_millis(2));
        assert!(steps[0].1 < steps[1].1);
    }

    /// A measurement, not a check: what painting one tile of a start map changes, for the tile in
    /// the middle and sixteen spread over the map: how many pieces, how far from the tile, in
    /// which of a piece's four parts, and how far from the tile each part of the layout differs,
    /// which names what carried the change. Run it in release:
    /// `cargo test --release -p atrium-tiles -- --ignored --nocapture what_one_painted_tile_changes`.
    /// It measures 44 by 36 and 70 by 70 tiles (half a minute); `ATRIUM_TILES_SIZES` chooses the
    /// sizes, as above.
    #[test]
    #[ignore = "a measurement: prints which pieces one painted tile changes, how far away and why"]
    fn what_one_painted_tile_changes() {
        use std::collections::{BTreeMap, BTreeSet};

        use crate::point::Point;
        use crate::{Piece, Pieces, Place, TileKind};

        /// Beyond this from the tile a piece that changed is far: a tile is 29 m wide and a
        /// piece 128 m.
        const FAR: f64 = 150.0;

        /// The farthest from `tile` that a point is that only one of the two lists has, in
        /// metres; 0 when the lists have the same points.
        fn reach(tile: Point, old: Vec<Point>, new: Vec<Point>) -> f64 {
            let bits = |points: Vec<Point>| -> BTreeSet<(u64, u64)> {
                points
                    .iter()
                    .map(|point| (point.x.to_bits(), point.y.to_bits()))
                    .collect()
            };
            let (old, new) = (bits(old), bits(new));
            old.symmetric_difference(&new)
                .map(|(x, y)| Point::new(f64::from_bits(*x), f64::from_bits(*y)).distance(tile))
                .fold(0.0, f64::max)
        }

        /// The farthest from `tile` that a sample of the heights differs, in metres.
        fn reach_of_heights(tile: Point, old: &Layout, new: &Layout) -> f64 {
            let (old, new) = (&old.relief().samples, &new.relief().samples);
            if (old.columns(), old.rows()) != (new.columns(), new.rows()) {
                return f64::INFINITY;
            }
            let mut farthest = 0.0f64;
            for row in 0..old.rows() {
                for column in 0..old.columns() {
                    if old.grown(column, row).to_bits() != new.grown(column, row).to_bits() {
                        farthest = farthest.max(old.point(column, row).distance(tile));
                    }
                }
            }
            farthest
        }

        /// How a line of a piece's drawing is drawn: its attributes without its points.
        fn look(line: &str) -> String {
            match line.split_once("\" ") {
                Some((head, look)) if head.starts_with("<path d=") => {
                    look.chars().take(64).collect()
                }
                _ => line.chars().take(24).collect(),
            }
        }

        /// The looks of the lines only one of the two drawings of `piece` has.
        fn looks_that_differ(before: &Pieces, after: &Pieces, piece: Piece) -> BTreeSet<String> {
            let lines = |pieces: &Pieces| -> BTreeSet<String> {
                pieces
                    .svg(piece)
                    .unwrap_or_default()
                    .lines()
                    .map(str::to_owned)
                    .collect()
            };
            let (old, new) = (lines(before), lines(after));
            old.symmetric_difference(&new)
                .map(|line| look(line))
                .collect()
        }

        let asked = std::env::var("ATRIUM_TILES_SIZES").unwrap_or_else(|_| "44x36,70x70".into());
        for size in asked.split(',') {
            let (columns, rows) = size.split_once('x').expect("a size is <columns>x<rows>");
            let (columns, rows): (i32, i32) = (
                columns.parse().expect("columns are a whole number"),
                rows.parse().expect("rows are a whole number"),
            );
            let map = TileMap::started(&Start::past_the_most(columns as usize, rows as usize), 1);
            let laid_before = Layout::new(&map, 1);
            let before = laid_before.pieces();
            let prints: BTreeMap<Piece, u64> = before.fingerprints().collect();
            let mut far_looks: BTreeMap<String, usize> = BTreeMap::new();
            let mut counts = Vec::new();
            let places =
                std::iter::once(Place::new(rows / 2, columns / 2)).chain((0..16).map(|step| {
                    Place::new(
                        rows * (2 * (step / 4) + 1) / 8,
                        columns * (2 * (step % 4) + 1) / 8,
                    )
                }));
            for place in places {
                let was = map.kind(place).expect("a tile of the map");
                let to = if was == TileKind::Wood {
                    TileKind::Pasture
                } else {
                    TileKind::Wood
                };
                let (east, north) = place.centre();
                let tile = Point::new(east, north);
                let laid_after = Layout::new(&map.painted(place, to), 1);
                let after = laid_after.pieces();
                // How far a piece's square is from the tile's middle, in metres.
                let away = |piece: Piece| {
                    let (west, top) = piece.corner();
                    let across = (west - east).max(east - (west + Piece::SIDE)).max(0.0);
                    let up = (north - top).max((top - Piece::SIDE) - north).max(0.0);
                    across.hypot(up)
                };
                let changed: Vec<Piece> = after
                    .fingerprints()
                    .filter(|(piece, print)| prints.get(piece) != Some(print))
                    .map(|(piece, _)| piece)
                    .collect();
                let far: Vec<Piece> = changed
                    .iter()
                    .copied()
                    .filter(|piece| away(*piece) > FAR)
                    .collect();
                let farthest = changed.iter().map(|piece| away(*piece)).fold(0.0, f64::max);
                // Of the far pieces, how many have another drawing, and how many the same
                // drawing, heights and trees with only other water under it.
                let mut drawn_again = 0;
                let mut only_water = 0;
                for piece in &far {
                    let looks = looks_that_differ(&before, &after, *piece);
                    drawn_again += usize::from(!looks.is_empty());
                    only_water += usize::from(
                        looks.is_empty()
                            && before.trees(*piece) == after.trees(*piece)
                            && before.water(*piece) != after.water(*piece),
                    );
                    for look in looks {
                        *far_looks.entry(look).or_default() += 1;
                    }
                }
                let ends = |layout: &Layout| {
                    layout
                        .paths
                        .first()
                        .map(|path| (path.hexes[0], path.hexes[path.hexes.len() - 1]))
                };
                let hexes = |layout: &Layout| layout.paths.first().map(|path| path.hexes.clone());
                let path = if ends(&laid_before) != ends(&laid_after) {
                    "the path has other ends"
                } else if hexes(&laid_before) != hexes(&laid_after) {
                    "the path takes another way"
                } else {
                    "the path is the same"
                };
                println!(
                    "{size} row {:2} column {:2}, {was:?} to {to:?}: {:3} of {} pieces change, {:3} more than {FAR} m away ({drawn_again} drawn again, {only_water} with only other water), the farthest {farthest:4.0} m; {path}",
                    place.row(),
                    place.column(),
                    changed.len(),
                    prints.len(),
                    far.len(),
                );
                let both = |points: &dyn Fn(&Layout) -> Vec<Point>| {
                    reach(tile, points(&laid_before), points(&laid_after))
                };
                println!(
                    "    the layout differs to: borders {:.0} m, lines {:.0}, pools {:.0}, trees {:.0}, reeds {:.0}, path {:.0}, heights {:.0}, height lines {:.0}",
                    both(&|layout| layout.chains.iter().flat_map(|chain| chain.line.clone()).collect()),
                    both(&|layout| layout.lines.iter().flat_map(|line| line.points.clone()).collect()),
                    both(&|layout| {
                        layout
                            .ponds
                            .iter()
                            .chain(&layout.pools)
                            .flat_map(|pool| pool.outline.clone())
                            .collect()
                    }),
                    both(&|layout| layout.trees.iter().map(|tree| tree.point).collect()),
                    both(&|layout| layout.reeds.clone()),
                    both(&|layout| layout.paths.iter().flat_map(|path| path.line.clone()).collect()),
                    reach_of_heights(tile, &laid_before, &laid_after),
                    both(&|layout| {
                        layout
                            .relief()
                            .contours
                            .iter()
                            .flat_map(|contour| contour.points.clone())
                            .collect()
                    }),
                );
                counts.push(changed.len());
            }
            counts.sort_unstable();
            println!(
                "{size}: of {} tiles, the fewest pieces changed {}, the middle one {}, the most {}",
                counts.len(),
                counts[0],
                counts[counts.len() / 2],
                counts[counts.len() - 1]
            );
            let mut far_looks: Vec<(String, usize)> = far_looks.into_iter().collect();
            far_looks.sort_by(|one, other| other.1.cmp(&one.1));
            for (look, pieces) in far_looks.iter().take(8) {
                println!("  in {pieces:4} far pieces that were drawn again: {look}");
            }
        }
    }
}
