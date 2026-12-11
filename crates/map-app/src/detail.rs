//! Detail: the chunks drawn again from their pieces at the resolution the screen needs of
//! them. Every chunk has a picture of 128 pixels for its 128 m (`chunks.rs`), one to the metre,
//! which is as sharp as the screen is when a map of a few kilometres is in view and soft when
//! it is not. Each chunk in sight that needs more gets a picture of its own at 256, 512, 1024,
//! 2048 or 4096 pixels (two to thirty-two to the metre), the nearest first, and the chunk is
//! drawn from it: how sharp a chunk is held follows how far the camera is from it. The picture
//! has the same shape as the chunk's: a gutter of 4 m of the neighbours' ground round it, and
//! levels down to where the gutter is one pixel.
//!
//! The pictures up to 512 take a few milliseconds each and are asked for at once, so a camera
//! on the move does not show a chunk at a pixel to the metre for longer than that; the sharper
//! ones wait until the camera has rested (`REST`).
//!
//! What is held is one picture per chunk, the sharpest that has been drawn, so
//! a camera that zooms out keeps what it has (the GPU picks a smaller level of
//! it) and one that zooms in replaces it. Pictures are 100 MB at the largest,
//! so the total is limited (`BUDGET_BYTES`) and the one that was wanted least
//! recently goes first. This is all decided here, without a GPU or threads;
//! drawing is `piece_draw.rs`'s and holding the pictures is the renderer's.

use std::collections::BTreeMap;
use std::time::Duration;

use atrium_tiles::Piece;

use crate::camera::Camera;
use crate::chunks::{ground, CHUNK_PIXELS};

/// The sides, in pixels of the chunk itself, that a picture can have, sharpest
/// last. The chunk of the page (128, `chunks.rs`) is not among them: it is drawn
/// for every chunk, and these are drawn for the ones in view that need more.
pub const LEVELS: [u32; 5] = [256, 512, 1024, 2048, 4096];

/// The sharpest picture that is asked for while the camera moves: one of 512 is drawn in some
/// 6 ms of one thread, one of 1024 in four times that.
pub const AT_ONCE: u32 = 512;

/// How long the camera stays as it is before pictures sharper than `AT_ONCE` are asked for.
pub const REST: Duration = Duration::from_millis(250);

/// The GPU memory the pictures may take together, mip levels counted, the pictures of where
/// the water is painted included: a gigabyte, which is eight chunks of the largest size with water or two
/// hundred of the smallest without.
pub const BUDGET_BYTES: u64 = 1 << 30;

/// A picture a little softer than the screen is not worth drawing again: the one
/// below is used while the screen needs no more than this much more than it has.
const TOLERANCE: f64 = 1.2;

/// A picture of a chunk that is wanted, and how far from the camera the nearest
/// ground of the chunk in sight is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Want {
    pub piece: Piece,
    pub level: u32,
    pub depth: f64,
}

/// The pixels to the metre of a picture of this level.
pub fn pixels_per_metre(level: u32) -> f64 {
    f64::from(level) / Piece::SIDE
}

/// The gutter of a picture of this level, in pixels: 4 m of ground, so that
/// every level has the same ground and the same share of it.
pub fn gutter_pixels(level: u32) -> u32 {
    level / 32
}

/// The side of the picture of this level, its gutter round it.
pub fn picture_pixels(level: u32) -> u32 {
    level + 2 * gutter_pixels(level)
}

/// How many levels the picture has: the gutter is `level / 32` pixels wide in the
/// first and one in the last, and below that no pixel is left to read across.
pub fn mip_levels(level: u32) -> usize {
    (gutter_pixels(level).trailing_zeros() + 1) as usize
}

/// What a picture of this level takes of the GPU's memory, all its levels.
pub fn bytes(level: u32) -> u64 {
    (0..mip_levels(level))
        .map(|mip| u64::from(picture_pixels(level) >> mip).pow(2) * 4)
        .sum()
}

/// How many times fewer pixels to the metre the picture of where a chunk's water is painted has
/// than the chunk's picture it goes with (`water_picture.rs`): the shore is a line the chunk's
/// picture draws, and a weight a little softer than that is under it, at a quarter of the memory.
const WATER_COARSER: u32 = 2;

/// The level of the picture of where the water is painted that goes with a picture of `level`: the
/// chunk's own (128) has one of 64, the details of 256 to 4096 have 128 to 2048.
pub fn water_level(level: u32) -> u32 {
    level / WATER_COARSER
}

/// What a chunk's picture of `level` takes with the picture of its water if it has water.
pub fn cost(level: u32, watery: bool) -> u64 {
    bytes(level) + if watery { bytes(water_level(level)) } else { 0 }
}

/// The level a screen that needs `pixels_per_metre` wants: the smallest that is
/// not much softer than the screen, the largest there is if none is sharp
/// enough, and none if the chunk of the page is enough.
pub fn level_for(needed: f64) -> Option<u32> {
    let enough = |level: u32| pixels_per_metre(level) * TOLERANCE >= needed;
    if enough(CHUNK_PIXELS) {
        return None;
    }
    Some(
        LEVELS
            .into_iter()
            .find(|level| enough(*level))
            .unwrap_or(LEVELS[LEVELS.len() - 1]),
    )
}

/// The pictures the camera wants, of the `shown` chunks that are in sight, the
/// nearest first.
pub fn wanted(camera: &Camera, shown: &[Piece]) -> Vec<Want> {
    let sight = camera.sight();
    let mut wants: Vec<Want> = shown
        .iter()
        .filter_map(|piece| {
            let depth = camera.nearest_depth(&sight, ground(*piece))?;
            let level = level_for(camera.pixels_per_metre_at(depth))?;
            Some(Want {
                piece: *piece,
                level,
                depth,
            })
        })
        .collect();
    wants.sort_by(|a, b| a.depth.total_cmp(&b.depth).then(a.piece.cmp(&b.piece)));
    wants
}

#[derive(Debug, Clone, Copy)]
struct Held {
    level: u32,
    /// Whether the chunk has water, whose picture is held with it.
    watery: bool,
    /// When it was last wanted or arrived: a count of wants and arrivals.
    used: u64,
}

/// What is held, what is on its way and when to ask for more.
#[derive(Debug, Default)]
pub struct Detail {
    held: BTreeMap<Piece, Held>,
    asked: BTreeMap<Piece, u32>,
    clock: u64,
    watched: Option<Camera>,
    changed_at: Duration,
}

#[derive(Debug, PartialEq)]
pub enum Next {
    Nothing,
    /// Look again at this time (since the app started).
    WakeAt(Duration),
    /// Draw these pictures, nearest first: all that are wanted now and not held. What was
    /// asked for before and is not among them is not wanted any more.
    Ask(Vec<Want>),
}

impl Detail {
    /// What to do now that the camera is `camera` over the `shown` chunks and it is `now`; `watery` says
    /// which chunks have water, whose picture is drawn and held with theirs.
    pub fn poll(
        &mut self,
        camera: &Camera,
        shown: &[Piece],
        now: Duration,
        watery: impl Fn(Piece) -> bool,
    ) -> Next {
        if self.watched != Some(*camera) {
            self.watched = Some(*camera);
            self.changed_at = now;
        }
        let ready_at = self.changed_at + REST;
        let rested = now >= ready_at;
        let wants = wanted(camera, shown);
        let mut missing = Vec::new();
        let mut news = false;
        let mut waiting = false;
        let mut planned = 0;
        for want in &wants {
            let held = self.held.get(&want.piece).map(|held| held.level);
            let level = held.map_or(want.level, |held| held.max(want.level));
            planned += cost(level, watery(want.piece));
            if planned > BUDGET_BYTES {
                // the nearest chunks have the budget; the rest keep what they have
                break;
            }
            self.clock += 1;
            if let Some(held) = self.held.get_mut(&want.piece) {
                held.used = self.clock;
            }
            // a camera on the move is given no more than what is quick to draw
            let level = if rested {
                want.level
            } else {
                want.level.min(AT_ONCE)
            };
            waiting |= level < want.level && held.is_none_or(|held| held < want.level);
            if held.is_none_or(|held| held < level) {
                missing.push(Want { level, ..*want });
                news |= self
                    .asked
                    .get(&want.piece)
                    .is_none_or(|asked| *asked < level);
            }
        }
        if !news {
            return if waiting {
                Next::WakeAt(ready_at)
            } else {
                Next::Nothing
            };
        }
        self.asked = missing
            .iter()
            .map(|want| (want.piece, want.level))
            .collect();
        Next::Ask(missing)
    }

    /// A picture of `level` of `piece` is held now, in the renderer. This says
    /// which pictures the renderer is to let go of: the smaller one of the same
    /// chunk, and the ones wanted longest ago while the total is over the budget.
    pub fn arrived(&mut self, piece: Piece, level: u32, watery: bool) -> Vec<Piece> {
        if self.asked.get(&piece).is_some_and(|asked| *asked <= level) {
            self.asked.remove(&piece);
        }
        self.clock += 1;
        self.held.insert(
            piece,
            Held {
                level,
                watery,
                used: self.clock,
            },
        );
        let mut total = self.total_bytes();
        let mut oldest_first: Vec<(u64, Piece)> = self
            .held
            .iter()
            .filter(|(held_piece, _)| **held_piece != piece)
            .map(|(held_piece, held)| (held.used, *held_piece))
            .collect();
        oldest_first.sort_unstable();
        let mut let_go = Vec::new();
        for (_, oldest) in oldest_first {
            if total <= BUDGET_BYTES {
                break;
            }
            if let Some(held) = self.held.remove(&oldest) {
                total -= cost(held.level, held.watery);
                let_go.push(oldest);
            }
        }
        let_go
    }

    /// The pictures of these chunks are of ground that has changed: they are no
    /// longer right, and nothing on its way is either.
    pub fn changed(&mut self, pieces: impl IntoIterator<Item = Piece>) -> Vec<Piece> {
        self.asked.clear();
        pieces
            .into_iter()
            .filter(|piece| self.held.remove(piece).is_some())
            .collect()
    }

    /// The level to draw a chunk from, if it has a picture of its own.
    pub fn level_of(&self, piece: Piece) -> Option<u32> {
        self.held.get(&piece).map(|held| held.level)
    }

    /// The memory the pictures take, in bytes.
    pub fn total_bytes(&self) -> u64 {
        self.held
            .values()
            .map(|held| cost(held.level, held.watery))
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{MetreRect, PixelRect};

    fn page() -> MetreRect {
        MetreRect {
            west: -600.0,
            south: -600.0,
            east: 600.0,
            north: 600.0,
        }
    }

    fn area() -> PixelRect {
        PixelRect {
            left: 220.0,
            top: 0.0,
            width: 1200.0,
            height: 800.0,
        }
    }

    fn camera(across: f64, tilt: f64) -> Camera {
        Camera::centred(page(), area(), (64.0, -64.0), across, tilt, 0.0)
    }

    /// Every chunk of the page.
    fn shown() -> Vec<Piece> {
        crate::chunks::touching(page()).into_iter().collect()
    }

    /// No chunk has water in it.
    fn dry(_: Piece) -> bool {
        false
    }

    fn at(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn a_watery_chunks_picture_costs_a_quarter_more_for_where_its_water_is_painted() {
        for level in LEVELS {
            assert_eq!(cost(level, false), bytes(level));
            let extra = cost(level, true) - cost(level, false);
            assert_eq!(extra, bytes(level / 2));
            // a quarter of the pixels and the same mip chain: a quarter of the bytes, give or take
            // the rounding of the chain's last levels
            let quarter = bytes(level) as f64 / 4.0;
            assert!((extra as f64 - quarter).abs() < quarter * 0.02, "{level}");
        }
    }

    #[test]
    fn a_picture_of_a_level_has_the_chunks_shape_whatever_the_level() {
        assert_eq!(picture_pixels(CHUNK_PIXELS), crate::chunks::PICTURE_PIXELS);
        assert_eq!(gutter_pixels(CHUNK_PIXELS), crate::chunks::GUTTER);
        assert_eq!(mip_levels(CHUNK_PIXELS), crate::chunks::LEVELS);
        for level in LEVELS {
            // 4 m of ground at the level's own scale, and the last level's gutter is one pixel
            assert_eq!(
                f64::from(gutter_pixels(level)) / pixels_per_metre(level),
                4.0
            );
            let last = picture_pixels(level) >> (mip_levels(level) - 1);
            assert_eq!(last, 34, "{level}");
            assert_eq!(gutter_pixels(level) >> (mip_levels(level) - 1), 1);
        }
    }

    #[test]
    fn a_picture_takes_its_levels_and_four_bytes_a_pixel() {
        // 4352 squared, and a third as much again for the smaller levels
        let top = 4352u64 * 4352 * 4;
        assert!(bytes(4096) > top && bytes(4096) < top * 4 / 3 + 1);
        assert!(bytes(1024) < bytes(2048) && bytes(2048) < bytes(4096));
        assert!(bytes(4096) < 110 << 20);
        assert!(BUDGET_BYTES / bytes(4096) >= 9);
    }

    #[test]
    fn the_level_is_the_smallest_that_is_nearly_as_sharp_as_the_screen() {
        // the chunk of the page has 1 pixel to the metre
        assert_eq!(level_for(0.5), None);
        assert_eq!(level_for(1.2), None);
        assert_eq!(level_for(1.3), Some(256));
        assert_eq!(level_for(2.4), Some(256));
        assert_eq!(level_for(2.5), Some(512));
        assert_eq!(level_for(4.8), Some(512));
        assert_eq!(level_for(5.0), Some(1024));
        assert_eq!(level_for(9.6), Some(1024));
        assert_eq!(level_for(10.0), Some(2048));
        assert_eq!(level_for(19.2), Some(2048));
        assert_eq!(level_for(20.0), Some(4096));
        // the most the screen goes to is 48 to the metre, and the largest picture is 32
        assert_eq!(level_for(48.0), Some(4096));
    }

    #[test]
    fn a_far_view_wants_no_pictures_and_a_close_view_wants_the_chunks_it_shows() {
        assert!(wanted(&camera(1200.0, 0.0), &shown()).is_empty());
        // 100 m across 1200 px: 12 to the metre
        let wants = wanted(&camera(100.0, 0.0), &shown());
        assert!(!wants.is_empty() && wants.len() <= 4, "{}", wants.len());
        assert!(wants.iter().all(|want| want.level == 2048));
    }

    #[test]
    fn the_nearest_chunks_are_wanted_first_and_further_ones_with_less() {
        let camera = camera(150.0, 60.0);
        let wants = wanted(&camera, &shown());
        assert!(wants.len() >= 2, "{wants:?}");
        for pair in wants.windows(2) {
            assert!(pair[0].depth <= pair[1].depth);
            // being further never needs more
            assert!(pair[0].level >= pair[1].level);
        }
        assert!(wants.first().unwrap().level > wants.last().unwrap().level);
    }

    #[test]
    fn a_chunk_that_is_not_shown_is_not_wanted_and_one_out_of_sight_neither() {
        let camera = camera(100.0, 0.0);
        let everything = wanted(&camera, &shown());
        let few: Vec<Piece> = everything.iter().map(|want| want.piece).take(1).collect();
        assert_eq!(wanted(&camera, &few).len(), 1);
        assert!(wanted(&camera, &[Piece::new(3, 3)]).is_empty());
    }

    #[test]
    fn the_quick_pictures_are_asked_for_at_once_and_the_sharper_ones_when_the_camera_has_rested() {
        let mut detail = Detail::default();
        let camera = camera(100.0, 0.0);
        let chunks = shown();
        // 12 to the metre wants 2048: on the move it is given 512, which is quick to draw
        let quick: Vec<Want> = wanted(&camera, &chunks)
            .into_iter()
            .map(|want| Want {
                level: AT_ONCE,
                ..want
            })
            .collect();
        assert_eq!(
            detail.poll(&camera, &chunks, at(1000), dry),
            Next::Ask(quick)
        );
        assert_eq!(
            detail.poll(&camera, &chunks, at(1200), dry),
            Next::WakeAt(at(1250))
        );
        let Next::Ask(asked) = detail.poll(&camera, &chunks, at(1250), dry) else {
            panic!("it has rested");
        };
        assert_eq!(asked, wanted(&camera, &chunks));
        assert_eq!(detail.poll(&camera, &chunks, at(1300), dry), Next::Nothing);
    }

    #[test]
    fn a_camera_that_moves_starts_the_wait_again() {
        let mut detail = Detail::default();
        let chunks = shown();
        let first = camera(100.0, 0.0);
        detail.poll(&first, &chunks, at(0), dry);
        let mut moved = first;
        moved.pan_by_pixels(10.0, 0.0);
        assert_eq!(
            detail.poll(&moved, &chunks, at(200), dry),
            Next::WakeAt(at(450))
        );
    }

    #[test]
    fn a_picture_that_has_arrived_is_not_asked_for_again_and_a_sharper_one_replaces_it() {
        let mut detail = Detail::default();
        let chunks = shown();
        let near = camera(100.0, 0.0);
        detail.poll(&near, &chunks, at(0), dry);
        let Next::Ask(asked) = detail.poll(&near, &chunks, at(300), dry) else {
            panic!("asked");
        };
        for want in &asked {
            assert!(detail.arrived(want.piece, want.level, false).is_empty());
        }
        assert_eq!(detail.poll(&near, &chunks, at(400), dry), Next::Nothing);
        assert_eq!(detail.level_of(asked[0].piece), Some(2048));
        // zooming out wants less than is held: nothing is asked, and nothing let go
        let out = camera(160.0, 0.0);
        detail.poll(&out, &chunks, at(500), dry);
        if let Next::Ask(more) = detail.poll(&out, &chunks, at(800), dry) {
            // chunks that came into view, and none of those that have a picture
            assert!(more
                .iter()
                .all(|want| detail.level_of(want.piece).is_none()));
        }
        assert_eq!(detail.level_of(asked[0].piece), Some(2048));
        // zooming in wants more: only for the chunks that need it
        let closer = camera(40.0, 0.0);
        detail.poll(&closer, &chunks, at(900), dry);
        let Next::Ask(sharper) = detail.poll(&closer, &chunks, at(1200), dry) else {
            panic!("sharper");
        };
        assert!(sharper.iter().all(|want| want.level == 4096));
    }

    #[test]
    fn pictures_of_changed_ground_go_and_what_was_on_its_way_is_asked_for_again() {
        let mut detail = Detail::default();
        let chunks = shown();
        let near = camera(100.0, 0.0);
        detail.poll(&near, &chunks, at(0), dry);
        let Next::Ask(asked) = detail.poll(&near, &chunks, at(300), dry) else {
            panic!("asked");
        };
        let first = asked[0];
        detail.arrived(first.piece, first.level, false);
        assert_eq!(detail.poll(&near, &chunks, at(400), dry), Next::Nothing);
        let gone = detail.changed([first.piece, Piece::new(9, 9)]);
        assert_eq!(gone, [first.piece]);
        assert_eq!(detail.level_of(first.piece), None);
        let Next::Ask(again) = detail.poll(&near, &chunks, at(500), dry) else {
            panic!("asked again");
        };
        assert_eq!(again.len(), asked.len());
    }

    #[test]
    fn the_pictures_wanted_longest_ago_go_first_when_the_budget_is_over() {
        let mut detail = Detail::default();
        let per_picture = bytes(4096);
        let fit = (BUDGET_BYTES / per_picture) as i32;
        // fill the budget with pictures of chunks along a row, the first the oldest
        for column in 0..fit {
            assert!(detail
                .arrived(Piece::new(column, 0), 4096, false)
                .is_empty());
        }
        assert_eq!(detail.total_bytes(), per_picture * fit as u64);
        let let_go = detail.arrived(Piece::new(100, 0), 4096, false);
        assert_eq!(let_go, [Piece::new(0, 0)]);
        assert!(detail.total_bytes() <= BUDGET_BYTES);
        assert_eq!(detail.level_of(Piece::new(0, 0)), None);
        assert_eq!(detail.level_of(Piece::new(100, 0)), Some(4096));
    }

    #[test]
    fn a_picture_that_is_wanted_again_is_kept_over_one_that_is_not() {
        let mut detail = Detail::default();
        let fit = (BUDGET_BYTES / bytes(4096)) as i32;
        for column in 0..fit {
            detail.arrived(Piece::new(column, 0), 4096, false);
        }
        // the oldest is wanted again by a camera that looks at it
        let chunk = Piece::new(0, 0);
        let (east, north) = ground(chunk).centre();
        let looking = Camera::centred(page(), area(), (east, north), 30.0, 0.0, 0.0);
        let chunks = [chunk];
        detail.poll(&looking, &chunks, at(0), dry);
        let let_go = detail.arrived(Piece::new(100, 0), 4096, false);
        assert_eq!(let_go, [Piece::new(1, 0)]);
        assert_eq!(detail.level_of(chunk), Some(4096));
    }

    #[test]
    fn the_nearest_chunks_have_the_budget_when_a_view_wants_more_than_fits() {
        // a view so close and wide that more chunks want 4096 than fit
        let wide = PixelRect {
            left: 0.0,
            top: 0.0,
            width: 20_000.0,
            height: 20_000.0,
        };
        let huge = MetreRect {
            west: -3000.0,
            south: -3000.0,
            east: 3000.0,
            north: 3000.0,
        };
        let camera = Camera::centred(huge, wide, (64.0, -64.0), 700.0, 0.0, 0.0);
        let chunks: Vec<Piece> = crate::chunks::touching(huge).into_iter().collect();
        let wants = wanted(&camera, &chunks);
        assert!(wants.len() as u64 * bytes(wants[0].level) > BUDGET_BYTES);
        let mut detail = Detail::default();
        detail.poll(&camera, &chunks, at(0), dry);
        let Next::Ask(asked) = detail.poll(&camera, &chunks, at(300), dry) else {
            panic!("asked");
        };
        let total: u64 = asked.iter().map(|want| bytes(want.level)).sum();
        assert!(total <= BUDGET_BYTES);
        assert!(asked.len() < wants.len());
        // and they are the nearest of the wants
        assert_eq!(asked, wants[..asked.len()]);
    }
}
