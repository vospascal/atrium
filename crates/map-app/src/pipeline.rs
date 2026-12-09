//! What the refresh thread does with a changed map: lay it out, cut its drawing
//! into the generator's pieces, compare their fingerprints with those of the
//! pieces already drawn (`plan.rs`), and draw only the ones that differ, handing
//! each over as it is done. It also draws the close picture (`close_picture.rs`)
//! from the same pieces.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use atrium_tiles::{Layout, Piece, Pieces, TileMap};

use crate::chunks::reaches;
use crate::close_picture::{ClosePictures, CloseTimes};
use crate::extent::page_of;
use crate::geometry::MetreRect;
use crate::image::Image;
use crate::piece_draw::draw_chunks;
use crate::plan::{plan, Fingerprints};
use crate::view::View;

/// How long the map took to lay out and to cut into pieces.
#[derive(Clone, Copy)]
pub struct LayoutTimes {
    pub layout: Duration,
    pub pieces: Duration,
}

/// How long drawing the chunks took: the time they were drawn in, and the time
/// the threads spent reading the pieces and drawing them, added up (on several
/// threads these are more than the time that passed).
#[derive(Clone, Copy, Default)]
pub struct DrawTimes {
    pub wall: Duration,
    pub reading: Duration,
    pub drawing: Duration,
    pub chunks: usize,
}

fn milliseconds(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

impl std::fmt::Display for LayoutTimes {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "layout {:.0} ms, pieces {:.0} ms",
            milliseconds(self.layout),
            milliseconds(self.pieces)
        )
    }
}

impl std::fmt::Display for DrawTimes {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{} chunks read and drawn in {:.0} ms (thread time: reading {:.0} ms, drawing {:.0} ms)",
            self.chunks,
            milliseconds(self.wall),
            milliseconds(self.reading),
            milliseconds(self.drawing)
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
    /// The ones that will be drawn, in the order they will be.
    pub draw: Vec<Piece>,
    /// The ones that were shown and are no longer in the drawing.
    pub dropped: Vec<Piece>,
    pub times: LayoutTimes,
}

struct Newest {
    revision: u64,
    pieces: Pieces,
    fingerprints: Fingerprints,
}

pub struct Pipeline {
    seed: u64,
    threads: usize,
    /// The pieces of the newest map laid out, which the close picture draws from.
    newest: Option<Newest>,
    /// The fingerprint of the piece each chunk handed over was drawn from.
    produced: Fingerprints,
    close: ClosePictures,
    /// The view the close picture was last asked for.
    close_view: Option<View>,
}

impl Pipeline {
    pub fn new(seed: u64, threads: usize) -> Pipeline {
        Pipeline {
            seed,
            threads,
            newest: None,
            produced: Fingerprints::new(),
            close: ClosePictures::default(),
            close_view: None,
        }
    }

    /// The pieces of the newest map laid out.
    pub fn pieces(&self) -> Option<&Pieces> {
        self.newest.as_ref().map(|newest| &newest.pieces)
    }

    /// The map as of now. `visible` is the ground the window shows, whose
    /// pieces are drawn first. `laid_out` is called when the map is laid out and
    /// cut, before any chunk is drawn, and `deliver` with each chunk's levels as
    /// it is drawn.
    pub fn rebuild(
        &mut self,
        revision: u64,
        map: &TileMap,
        visible: Option<MetreRect>,
        laid_out: impl FnOnce(&Laid),
        mut deliver: impl FnMut(Piece, Vec<Image>),
    ) -> Result<DrawTimes, String> {
        let started = Instant::now();
        let layout = Layout::new(map, self.seed);
        let layout_time = started.elapsed();
        let started = Instant::now();
        let pieces = layout.pieces();
        let cutting = started.elapsed();
        let fingerprints: Fingerprints = pieces.fingerprints().collect();
        let extent = page_of(map);

        let plan = plan(&self.produced, &fingerprints, visible.unwrap_or(extent));
        for piece in &plan.dropped {
            self.produced.remove(piece);
        }
        laid_out(&Laid {
            extent,
            on_page: fingerprints.keys().copied().collect(),
            draw: plan.draw.clone(),
            dropped: plan.dropped,
            times: LayoutTimes {
                layout: layout_time,
                pieces: cutting,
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
            |piece, drawn| match drawn {
                Ok(drawn) => {
                    produced.insert(piece, fingerprints[&piece]);
                    times.reading += drawn.reading;
                    times.drawing += drawn.drawing;
                    times.chunks += 1;
                    deliver(piece, drawn.levels);
                }
                Err(why) => {
                    failure.get_or_insert(why);
                    stop.store(true, Ordering::Relaxed);
                }
            },
        );
        times.wall = started.elapsed();
        self.newest = Some(Newest {
            revision,
            pieces,
            fingerprints,
        });
        match failure {
            Some(why) => Err(why),
            None => Ok(times),
        }
    }

    /// The close picture of `view`, from the newest pieces, and the revision of
    /// the map they are of.
    pub fn close_picture(
        &mut self,
        view: &View,
    ) -> Result<Option<(u64, Image, CloseTimes)>, String> {
        let Some(newest) = &self.newest else {
            return Ok(None);
        };
        self.close_view = Some(*view);
        let (image, times) =
            self.close
                .draw(&newest.pieces, &newest.fingerprints, view, self.threads)?;
        Ok(Some((newest.revision, image, times)))
    }

    /// The view the last close picture was of, if the chunks `drawn` show some
    /// of its ground: the picture is of the drawing as it was and has to be
    /// drawn again.
    pub fn close_view_changed_by(&self, drawn: &[Piece], dropped: &[Piece]) -> Option<View> {
        let view = self.close_view?;
        reaches(view.visible(), drawn.iter().chain(dropped).copied()).then_some(view)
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
        let mut drawn = Vec::new();
        let mut dropped = Vec::new();
        let mut on_page = BTreeSet::new();
        pipeline
            .rebuild(
                0,
                map,
                None,
                |laid| {
                    dropped = laid.dropped.clone();
                    on_page = laid.on_page.clone();
                    assert_eq!(
                        laid.draw.iter().copied().collect::<BTreeSet<_>>().len(),
                        laid.draw.len()
                    );
                },
                |piece, levels| {
                    drawn.push(piece);
                    page.insert(piece, levels);
                },
            )
            .unwrap();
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
    fn a_map_that_did_not_change_draws_nothing() {
        let mut pipeline = Pipeline::new(SEED, 2);
        let mut page = Page::new();
        rebuild(&mut pipeline, &mut page, started_map());
        let (drawn, dropped) = rebuild(&mut pipeline, &mut page, started_map());
        assert!(drawn.is_empty() && dropped.is_empty());
    }

    #[test]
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

    #[test]
    fn the_close_view_is_changed_by_a_piece_it_shows_and_by_no_other() {
        let mut pipeline = Pipeline::new(SEED, 2);
        let mut page = Page::new();
        rebuild(&mut pipeline, &mut page, started_map());
        assert!(pipeline
            .close_view_changed_by(&[Piece::new(0, 0)], &[])
            .is_none());
        let area = crate::geometry::PixelRect {
            left: 0.0,
            top: 0.0,
            width: 640.0,
            height: 480.0,
        };
        let page_rect = MetreRect {
            west: -100.0,
            south: -600.0,
            east: 700.0,
            north: 100.0,
        };
        let view = View::centred(page_rect, area, 64.0, -64.0, 80.0);
        let (revision, _, times) = pipeline.close_picture(&view).unwrap().unwrap();
        assert_eq!(revision, 0);
        assert!(times.drawn > 0);
        assert_eq!(
            pipeline.close_view_changed_by(&[Piece::new(0, 0)], &[]),
            Some(view)
        );
        assert_eq!(
            pipeline.close_view_changed_by(&[], &[Piece::new(0, 0)]),
            Some(view)
        );
        assert!(pipeline
            .close_view_changed_by(&[Piece::new(3, 3)], &[])
            .is_none());
    }
}
