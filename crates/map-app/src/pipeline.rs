//! What the refresh thread does with a changed map: lay it out, cut its drawing
//! into the generator's pieces, compare their fingerprints with those of the
//! pieces already drawn (`plan.rs`), and draw only the ones that differ, handing
//! each over as it is done. The pieces are handed on with the page, so that the
//! detail of the chunks in view (`detail.rs`) is drawn from them on a thread of its own.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use atrium_tiles::{Ahead, Kept, LaidAhead, Layout, Piece, Pieces, StepTimes, TileMap};

use crate::extent::page_of;
use crate::geometry::MetreRect;
use crate::image::Image;
use crate::land::Land;
use crate::piece_draw::draw_chunks;
use crate::plan::{plan, Fingerprints};
use crate::sight::Sight;

/// How long the map took to lay out and to cut into pieces, step by step.
#[derive(Clone)]
pub struct LayoutTimes {
    pub layout: StepTimes,
    pub pieces: StepTimes,
}

impl LayoutTimes {
    /// Two lines that name every step of the layout and of the cutting with its time.
    pub fn steps(&self) -> String {
        format!(
            "layout steps: {}\npieces steps: {}",
            self.layout, self.pieces
        )
    }
}

/// How long drawing the chunks took: the time they were drawn in, and the time
/// the threads spent reading the pieces and drawing them, added up (on several
/// threads these are more than the time that passed). `water` is of the drawing the part
/// that drew the pictures of where the water is painted, and `land` is what making the land the
/// chunks lie on took (the ground, the plants' and the water's fields), beside the drawing.
#[derive(Clone, Copy, Default)]
pub struct DrawTimes {
    pub wall: Duration,
    pub reading: Duration,
    pub drawing: Duration,
    pub water: Duration,
    pub land: Duration,
    pub chunks: usize,
}

/// A chunk as the pipeline hands it over: its picture and levels, the picture of where its water is
/// painted if it has water, and the land it lies on.
pub struct Drawn {
    pub levels: Vec<Image>,
    pub water: Option<Vec<Image>>,
    pub land: Land,
}

fn milliseconds(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

impl std::fmt::Display for LayoutTimes {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "layout {:.0} ms, pieces {:.0} ms",
            milliseconds(self.layout.total()),
            milliseconds(self.pieces.total())
        )
    }
}

impl std::fmt::Display for DrawTimes {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{} chunks read and drawn in {:.0} ms (thread time: reading {:.0} ms, drawing {:.0} ms, of which the water's {:.0} ms, the land {:.0} ms)",
            self.chunks,
            milliseconds(self.wall),
            milliseconds(self.reading),
            milliseconds(self.drawing),
            milliseconds(self.water),
            milliseconds(self.land)
        )
    }
}

/// The map as laid out, before any chunk is drawn: what the window needs to
/// know to place and to expect them.
#[derive(Clone)]
pub struct Laid {
    /// The ground the page covers, for fitting the view.
    pub extent: MetreRect,
    /// Every piece the drawing has.
    pub on_page: BTreeSet<Piece>,
    /// The pieces themselves, of the map as it is.
    pub pieces: Arc<Pieces>,
    /// The ones that will be drawn, in the order they will be.
    pub draw: Vec<Piece>,
    pub times: LayoutTimes,
}

struct Newest {
    pieces: Arc<Pieces>,
}

/// A map's layout as it comes to the pipeline that cuts its pieces.
pub enum Laying {
    /// Made ahead (`Layouts`), while the pieces of the map before were still cut and drawn.
    Ahead(Box<LaidAhead>, StepTimes),
    /// Made by the pipeline itself, with all that it kept of the map before: every map of a program that does
    /// one thing at a time (the command line), and a map that differs from the one before only in its ways,
    /// whose layout is that one's ground with its heights, which are there only once its pieces are cut.
    Here,
}

/// The layouts of one map after another, each made with what the one before handed on and so without waiting
/// for the pieces of that one: on a thread of its own, the layout of the next edit is made while the pieces
/// of the last are cut and its chunks drawn (Pascal 2026-12-17: "when i press on it before its completely
/// rendered i feel does take a longer time"). The pipeline has to be given every one of them, in order.
pub struct Layouts {
    seed: u64,
    /// What the newest layout handed on.
    before: Option<Ahead>,
}

impl Layouts {
    pub fn new(seed: u64) -> Layouts {
        Layouts { seed, before: None }
    }

    /// Lay out the maps that follow from `seed`. What the newest layout handed on belongs to a layout of
    /// the seed before, so it is dropped when the seed is another.
    pub fn set_seed(&mut self, seed: u64) {
        if seed != self.seed {
            self.seed = seed;
            self.before = None;
        }
    }

    /// The layout of `map`, for `Pipeline::rebuild_laid`.
    pub fn of(&mut self, map: &TileMap) -> Laying {
        match Layout::timed_ahead(map, self.seed, self.before.take()) {
            Ok((laid, steps)) => {
                self.before = Some(laid.ahead());
                Laying::Ahead(Box::new(laid), steps)
            }
            Err(before) => {
                self.before = Some(before);
                Laying::Here
            }
        }
    }
}

pub struct Pipeline {
    seed: u64,
    threads: usize,
    /// The pieces of the newest map laid out.
    newest: Option<Newest>,
    /// What is kept of the newest layout for the next one: after an edit the generator makes
    /// again only what the edit reaches (the heights, sampled every metre, and for a drawn way
    /// all but the paths and the scatter).
    kept: Option<Kept>,
    /// The fingerprint of the piece each chunk handed over was drawn from.
    produced: Fingerprints,
}

impl Pipeline {
    pub fn new(seed: u64, threads: usize) -> Pipeline {
        Pipeline {
            seed,
            threads,
            newest: None,
            kept: None,
            produced: Fingerprints::new(),
        }
    }

    /// Cut the maps that follow from `seed`. What is kept of the newest layout, and its pieces, belong to a
    /// layout of the seed before, so they are dropped when the seed is another. What each chunk handed over
    /// was drawn from stays: the plan drops the chunks of the map before by it as it does after any edit.
    pub fn set_seed(&mut self, seed: u64) {
        if seed != self.seed {
            self.seed = seed;
            self.kept = None;
            self.newest = None;
        }
    }

    /// The pieces of the newest map laid out.
    pub fn pieces(&self) -> Option<&Pieces> {
        self.newest.as_ref().map(|newest| newest.pieces.as_ref())
    }

    /// What the pipeline holds of the generator's, by holder, in bytes.
    pub fn held(&self) -> Vec<(&'static str, u64)> {
        vec![
            (
                "the generator's pieces",
                self.pieces().map_or(0, Pieces::held_bytes),
            ),
            (
                "kept for the next layout",
                self.kept.as_ref().map_or(0, Kept::held_bytes),
            ),
        ]
    }

    /// The map as of now. `visible` is the ground the window shows, whose
    /// pieces are drawn first. `laid_out` is called when the map is laid out and
    /// cut, before any chunk is drawn, and `deliver` with each chunk's levels, the picture of its water
    /// and its land (the heights of its ground, its trees and its water) as it is drawn.
    pub fn rebuild(
        &mut self,
        map: &TileMap,
        visible: Option<Sight>,
        laid_out: impl FnOnce(&Laid),
        deliver: impl FnMut(Piece, Drawn),
    ) -> Result<DrawTimes, String> {
        self.rebuild_laid(map, Laying::Here, visible, laid_out, deliver)
    }

    /// As `rebuild`, of a map whose layout comes as `laying` says.
    pub fn rebuild_laid(
        &mut self,
        map: &TileMap,
        laying: Laying,
        visible: Option<Sight>,
        laid_out: impl FnOnce(&Laid),
        mut deliver: impl FnMut(Piece, Drawn),
    ) -> Result<DrawTimes, String> {
        let (layout, layout_steps) = match laying {
            Laying::Ahead(laid, steps) => (laid.after(self.kept.as_mut()), steps),
            Laying::Here => Layout::timed_after(map, self.seed, self.kept.as_mut()),
        };
        let (pieces, piece_steps) = layout.pieces_timed_after(self.kept.as_ref(), self.pieces());
        self.kept = Some(layout.kept());
        let pieces = Arc::new(pieces);
        let fingerprints: Fingerprints = pieces.fingerprints().collect();
        let extent = page_of(map);

        let plan = plan(
            &self.produced,
            &fingerprints,
            &visible.unwrap_or_else(|| Sight::of_rect(extent)),
        );
        for piece in &plan.dropped {
            self.produced.remove(piece);
        }
        laid_out(&Laid {
            extent,
            on_page: fingerprints.keys().copied().collect(),
            pieces: Arc::clone(&pieces),
            draw: plan.draw.clone(),
            times: LayoutTimes {
                layout: layout_steps,
                pieces: piece_steps,
            },
        });

        let started = Instant::now();
        let mut times = DrawTimes::default();
        let mut failure = None;
        let stop = AtomicBool::new(false);
        let produced = &mut self.produced;
        draw_chunks(
            &pieces,
            &plan.draw,
            self.threads,
            &stop,
            // the land of a chunk is its piece's alone and most of a chunk's time: made on the thread that
            // draws it, not by this one, one chunk after the other (2.33 s of the 2.34 s that 270 chunks took)
            |piece| {
                let started = Instant::now();
                (Land::of(&pieces, piece), started.elapsed())
            },
            |piece, drawn| match drawn {
                Ok((drawn, (land, land_time))) => {
                    let Some(land) = land else {
                        failure.get_or_insert(format!(
                            "the drawing has no heights for the piece at column {}, row {}",
                            piece.column(),
                            piece.row()
                        ));
                        stop.store(true, Ordering::Relaxed);
                        return;
                    };
                    produced.insert(piece, fingerprints[&piece]);
                    times.reading += drawn.reading;
                    times.drawing += drawn.drawing;
                    times.water += drawn.water_drawing;
                    times.land += land_time;
                    times.chunks += 1;
                    deliver(
                        piece,
                        Drawn {
                            levels: drawn.levels,
                            water: drawn.water,
                            land,
                        },
                    );
                }
                Err(why) => {
                    failure.get_or_insert(why);
                    stop.store(true, Ordering::Relaxed);
                }
            },
        );
        times.wall = started.elapsed();
        self.newest = Some(Newest { pieces });
        match failure {
            Some(why) => Err(why),
            None => Ok(times),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{started_map, SEED};
    use crate::piece_draw::draw_chunk;
    use atrium_tiles::{Place, TileKind};
    use std::collections::BTreeMap;

    type Page = BTreeMap<Piece, Vec<Image>>;

    /// What the window would have after this rebuild: the chunks drawn go in,
    /// the pieces dropped go out. Returns what was drawn and dropped.
    fn rebuild(
        pipeline: &mut Pipeline,
        page: &mut Page,
        map: &TileMap,
    ) -> (Vec<Piece>, Vec<Piece>) {
        rebuild_laid(pipeline, page, map, Laying::Here)
    }

    /// As `rebuild`, of a map whose layout comes as `laying` says.
    fn rebuild_laid(
        pipeline: &mut Pipeline,
        page: &mut Page,
        map: &TileMap,
        laying: Laying,
    ) -> (Vec<Piece>, Vec<Piece>) {
        let mut drawn = Vec::new();
        let mut on_page = BTreeSet::new();
        pipeline
            .rebuild_laid(
                map,
                laying,
                None,
                |laid| {
                    on_page = laid.on_page.clone();
                    assert_eq!(
                        laid.draw.iter().copied().collect::<BTreeSet<_>>().len(),
                        laid.draw.len()
                    );
                },
                |piece, chunk| {
                    drawn.push(piece);
                    page.insert(piece, chunk.levels);
                },
            )
            .unwrap();
        // the chunks the window holds of pieces the drawing no longer has go
        let dropped: Vec<Piece> = page
            .keys()
            .filter(|piece| !on_page.contains(piece))
            .copied()
            .collect();
        for piece in &dropped {
            page.remove(piece);
        }
        assert_eq!(
            page.keys().copied().collect::<BTreeSet<_>>(),
            on_page,
            "the page holds a chunk for every piece the drawing has and no other"
        );
        (drawn, dropped)
    }

    /// Every chunk of the page against its piece drawn afresh: the claim of `--patched`.
    fn assert_every_chunk_is_its_piece_drawn_afresh(pipeline: &Pipeline, page: &Page) {
        let pieces = pipeline.pieces().unwrap();
        for (piece, levels) in page {
            let fresh = draw_chunk(pieces, *piece).unwrap();
            assert_eq!(levels, &fresh.levels, "{piece:?}");
        }
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_first_rebuild_draws_every_piece_once() {
        let mut pipeline = Pipeline::new(SEED, 2);
        let mut page = Page::new();
        let (drawn, dropped) = rebuild(&mut pipeline, &mut page, started_map());
        assert_eq!(drawn.len(), page.len());
        assert!(dropped.is_empty());
        assert!(drawn.len() > 4);
        assert_every_chunk_is_its_piece_drawn_afresh(&pipeline, &page);
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_rebuild_after_another_seed_is_a_fresh_pipeline_of_that_seed() {
        let mut pipeline = Pipeline::new(SEED, 2);
        let mut page = Page::new();
        rebuild(&mut pipeline, &mut page, started_map());
        let before: Vec<_> = pipeline.pieces().unwrap().fingerprints().collect();
        pipeline.set_seed(SEED + 1);
        rebuild(&mut pipeline, &mut page, started_map());
        let mut fresh = Pipeline::new(SEED + 1, 2);
        rebuild(&mut fresh, &mut Page::new(), started_map());
        let after: Vec<_> = pipeline.pieces().unwrap().fingerprints().collect();
        let fresh: Vec<_> = fresh.pieces().unwrap().fingerprints().collect();
        assert_ne!(
            after, before,
            "another seed lays the same map out differently"
        );
        assert_eq!(
            after, fresh,
            "the pieces and fingerprints are those of a pipeline made with the new seed"
        );
        assert_every_chunk_is_its_piece_drawn_afresh(&pipeline, &page);
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_map_that_did_not_change_draws_nothing() {
        let mut pipeline = Pipeline::new(SEED, 2);
        let mut page = Page::new();
        rebuild(&mut pipeline, &mut page, started_map());
        let (drawn, dropped) = rebuild(&mut pipeline, &mut page, started_map());
        assert!(drawn.is_empty() && dropped.is_empty());
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn one_tile_changed_draws_a_few_pieces_and_the_page_is_exactly_a_fresh_drawing() {
        let mut pipeline = Pipeline::new(SEED, 2);
        let mut page = Page::new();
        let (first, _) = rebuild(&mut pipeline, &mut page, started_map());
        let painted = started_map().painted(Place::new(8, 10), TileKind::Wood);
        let (drawn, dropped) = rebuild(&mut pipeline, &mut page, &painted);
        assert!(
            !drawn.is_empty() && drawn.len() < first.len(),
            "{} of {}",
            drawn.len(),
            first.len()
        );
        assert!(dropped.is_empty());
        assert_every_chunk_is_its_piece_drawn_afresh(&pipeline, &page);
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn maps_laid_out_ahead_give_the_pieces_of_a_layout_made_whole_and_a_way_is_laid_on_the_kept_ground(
    ) {
        // a tile, a way on that map, a tile on the map with the way, the way's map again without the tile
        let painted = started_map().painted(Place::new(8, 10), TileKind::Wood);
        let with_way = (0..20)
            .flat_map(|row| (0..20).map(move |column| Place::new(row, column).centre()))
            .find_map(|(east, north)| {
                let way = atrium_tiles::Way::new(
                    atrium_tiles::WayKind::Footpath,
                    &[(east - 6.0, north), (east + 6.0, north)],
                )
                .ok()?;
                painted.with_way(way).ok()
            })
            .expect("somewhere a footpath can be drawn");
        let again = with_way.painted(Place::new(5, 5), TileKind::Heath);
        let maps = [started_map(), &painted, &with_way, &again, &with_way];
        let mut layouts = Layouts::new(SEED);
        let mut pipeline = Pipeline::new(SEED, 2);
        let mut page = Page::new();
        let mut ahead = Vec::new();
        for map in maps {
            // the layout is made before the pieces of the map before are asked for anything more
            let laying = layouts.of(map);
            ahead.push(matches!(laying, Laying::Ahead(..)));
            rebuild_laid(&mut pipeline, &mut page, map, laying);
            let whole = Layout::new(map, SEED).pieces();
            assert!(
                pipeline
                    .pieces()
                    .unwrap()
                    .fingerprints()
                    .eq(whole.fingerprints()),
                "the pieces of map {} are those of its layout made whole",
                ahead.len()
            );
            assert_every_chunk_is_its_piece_drawn_afresh(&pipeline, &page);
        }
        assert_eq!(
            ahead,
            [true, true, false, true, true],
            "only the map that differs in its ways alone is laid on the ground kept"
        );
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_tile_added_north_and_west_of_the_map_adds_chunks_and_leaves_the_rest() {
        let mut pipeline = Pipeline::new(SEED, 2);
        let mut page = Page::new();
        rebuild(&mut pipeline, &mut page, started_map());
        let before: BTreeSet<Piece> = page.keys().copied().collect();
        let grown = started_map().painted(Place::new(-6, -6), TileKind::Wood);
        let (drawn, dropped) = rebuild(&mut pipeline, &mut page, &grown);
        assert!(dropped.is_empty());
        assert!(
            drawn.iter().any(|piece| !before.contains(piece)),
            "a tile far north and west reaches into a piece there was none of"
        );
        assert!(page.len() > before.len());
        assert_every_chunk_is_its_piece_drawn_afresh(&pipeline, &page);
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_tile_taken_away_from_the_edge_can_drop_a_chunk_and_changes_no_other() {
        let mut pipeline = Pipeline::new(SEED, 2);
        let mut page = Page::new();
        let grown = started_map().painted(Place::new(-6, -6), TileKind::Wood);
        rebuild(&mut pipeline, &mut page, &grown);
        let with = page.len();
        let (_, dropped) = rebuild(&mut pipeline, &mut page, started_map());
        assert!(!dropped.is_empty());
        assert_eq!(page.len(), with - dropped.len());
        assert_every_chunk_is_its_piece_drawn_afresh(&pipeline, &page);
    }

    /// Every kind alone, and a few tiles together: the generator lays out and cuts them, and each
    /// piece draws a chunk with something on it.
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_one_tile_map_and_a_few_tile_maps_lay_out_cut_and_draw() {
        let kinds = [
            "pa", "me", "ha", "da", "cr", "bu", "or", "wo", "ca", "he", "bo", "sa", "ma", "la",
            "se", "po", "st", "di", "cn", "dk", "wi",
        ];
        let few = [
            "pa wo",
            "pa wo he\n.. la pa",
            "la la\n la la\n  pa",
            "pa .. pa\n",
        ];
        let maps: Vec<String> = kinds
            .iter()
            .map(|kind| kind.to_string())
            .chain(few.iter().map(|text| text.to_string()))
            .collect();
        for text in maps {
            let map = TileMap::parse(&text).unwrap_or_else(|why| panic!("{text:?}: {why}"));
            let mut pipeline = Pipeline::new(SEED, 2);
            let mut page = Page::new();
            let (drawn, _) = rebuild(&mut pipeline, &mut page, &map);
            assert!(!drawn.is_empty(), "{text:?}");
            assert_eq!(drawn.len(), page.len(), "{text:?}");
            for levels in page.values() {
                let side = crate::chunks::PICTURE_PIXELS;
                assert_eq!((levels[0].width, levels[0].height), (side, side));
                assert_eq!(levels.len(), crate::chunks::LEVELS);
            }
            let on_ground = page
                .values()
                .any(|levels| levels[0].pixels.chunks(4).any(|pixel| pixel[3] > 0));
            assert!(on_ground, "a map of {text:?} draws something");
            // and the page it covers is the tile or tiles and the margin
            let extent = page_of(&map);
            assert!(extent.width() > 12.0 && extent.height() > 12.0, "{text:?}");
        }
    }

    /// A map that grows tile by tile from one, as a person's does: every step lays out, cuts
    /// and draws, and what the first tile's pieces drew stays drawn the same.
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_map_grown_from_one_tile_draws_at_every_step() {
        let mut map = TileMap::parse("pa").unwrap();
        let mut pipeline = Pipeline::new(SEED, 2);
        let mut page = Page::new();
        rebuild(&mut pipeline, &mut page, &map);
        for place in crate::spots::of(&map).into_iter().collect::<Vec<_>>() {
            map = map.painted(place, TileKind::Wood);
            rebuild(&mut pipeline, &mut page, &map);
            assert_every_chunk_is_its_piece_drawn_afresh(&pipeline, &page);
        }
        for place in crate::spots::of(&map)
            .into_iter()
            .take(4)
            .collect::<Vec<_>>()
        {
            map = map.painted(place, TileKind::Heath);
            rebuild(&mut pipeline, &mut page, &map);
        }
        assert!(crate::extent::tiles(&map).len() > 10);
    }
}
