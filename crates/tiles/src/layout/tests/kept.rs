//! What is kept of a layout for the next one: a relief taken with it is the relief taken whole.
//!
//! The heights are sampled again only where the surface differs from the one before
//! (`height::prints`). That rests on two things no compiler checks: that everything a height is
//! made of is noted, and that nothing reaches farther than the reach that is assumed. So every
//! kind of edit there is is made here, one after the other on the same map, each laid out with
//! what was kept of the one before, and each relief is held against the one taken of the whole
//! map: every sample, every height line and every number, to the bit.
//!
//! The same runs hold the lakes' flow and the sea's current, which a layout takes from the one
//! before when they are solved from the same (`lakes::Memo`, `Circulation::solve`): each is held
//! against the one of a layout made whole, to the bit, and some must have been taken and some solved,
//! or the runs would show nothing.

use crate::fixtures::started_layouts;
use crate::kinds::TileKind;
use crate::layout::{Layout, Relief};
use crate::lift::Lift;
use crate::parallel::in_parallel;
use crate::place::Place;
use crate::svg::Pieces;
use crate::TileMap;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Over every run of `each_is_the_whole`: the lake solves taken from the layout before, the sea's
/// currents taken, and the currents solved though there was one before.
static LAKE_SOLVES_TAKEN: AtomicUsize = AtomicUsize::new(0);
/// How many layouts were made ahead (`Layout::timed_ahead`).
static LAID_AHEAD: AtomicUsize = AtomicUsize::new(0);
static CURRENTS_TAKEN: AtomicUsize = AtomicUsize::new(0);
static CURRENTS_SOLVED_AGAIN: AtomicUsize = AtomicUsize::new(0);
/// And of the pieces cut after each edit with the pieces cut before it: how many there were and
/// how many took their text, how many had water and how many took its samples.
static PIECES: AtomicUsize = AtomicUsize::new(0);
static PIECES_TAKEN: AtomicUsize = AtomicUsize::new(0);
static WATERS: AtomicUsize = AtomicUsize::new(0);
static WATERS_TAKEN: AtomicUsize = AtomicUsize::new(0);
/// The cells of the plants' grids of the layouts made after another, and how many took their
/// drifts from it.
static DRIFT_CELLS: AtomicUsize = AtomicUsize::new(0);
static DRIFT_CELLS_TAKEN: AtomicUsize = AtomicUsize::new(0);
/// And of the shading those pieces were cut with: its runs of rows, and how many were taken.
static SHADING_RUNS: AtomicUsize = AtomicUsize::new(0);
/// And of the hexes the path's search measured the walking of after another layout: how many there
/// were and how many took theirs from it.
static WALKED_HEXES: AtomicUsize = AtomicUsize::new(0);
static WALKED_HEXES_TAKEN: AtomicUsize = AtomicUsize::new(0);
static SHADING_RUNS_TAKEN: AtomicUsize = AtomicUsize::new(0);

/// What of `cut` is not what it is in `whole`, the pieces of the same map cut with nothing before
/// them: the first piece that differs in anything it holds, and in what. `None` when they are the
/// same pieces, to the bit.
pub(super) fn difference(cut: &Pieces, whole: &Pieces) -> Option<String> {
    let (prints, prints_whole): (Vec<_>, Vec<_>) =
        (cut.fingerprints().collect(), whole.fingerprints().collect());
    if prints.len() != prints_whole.len() {
        return Some(format!(
            "{} pieces and not {}",
            prints.len(),
            prints_whole.len()
        ));
    }
    prints
        .iter()
        .zip(&prints_whole)
        .find_map(|((piece, print), (piece_whole, print_whole))| {
            let at = *piece;
            // heights as text: a height outside the map is NaN, which is not equal to itself
            let differs = if piece != piece_whole {
                "which piece it is"
            } else if cut.svg(at) != whole.svg(at) {
                "its drawing"
            } else if format!("{:?}", cut.heights(at)) != format!("{:?}", whole.heights(at)) {
                "its heights"
            } else if cut.grounds(at) != whole.grounds(at) {
                "its grounds"
            } else if cut.water(at) != whole.water(at) {
                "its water"
            } else if cut.trees(at) != whole.trees(at) || cut.reeds(at) != whole.reeds(at) {
                "its trees or reeds"
            } else if print != print_whole {
                "its fingerprint"
            } else {
                return None;
            };
            Some(format!(
                "the piece at column {}, row {} differs in {differs}",
                at.column(),
                at.row()
            ))
        })
}

/// Everything a relief holds, as text that is the same only when the relief is, to the bit.
fn all_of(relief: &Relief) -> (Vec<u64>, String) {
    let samples = &relief.samples;
    let mut heights = Vec::with_capacity(samples.columns() * samples.rows());
    for row in 0..samples.rows() {
        for column in 0..samples.columns() {
            // What is outside the map and next to it has a height of its neighbours'.
            heights.push(
                samples.grown(column, row).to_bits() ^ u64::from(samples.is_inside(column, row)),
            );
        }
    }
    let rest = format!(
        "{:?} {:?} {:?} {:?} {:?}",
        relief.contours,
        relief.interval.to_bits(),
        relief.lowest.to_bits(),
        relief.highest.to_bits(),
        relief.deepest
    );
    (heights, rest)
}

/// Lays out each map of `maps` in turn with what was kept of the one before it (the first
/// with nothing), and holds its relief against the one of a layout that kept nothing; then cuts
/// its pieces with the pieces of the one before, and holds every piece against the pieces cut of
/// the whole layout. Gives, for each map after the first, how many cells were sampled and how
/// many there are.
fn each_is_the_whole(seed: u64, name: &str, maps: &[TileMap]) -> Vec<(usize, usize)> {
    let mut sampled = Vec::new();
    let mut kept: Option<crate::layout::Kept> = None;
    let mut earlier: Option<Pieces> = None;
    // what the layout before handed on, before anything was cut of it
    let mut handed_on: Option<crate::layout::Ahead> = None;
    for (step, map) in maps.iter().enumerate() {
        // two steps of three the layout is made ahead, as a program does that lays the next map out while the
        // pieces of the one before are still being cut; a map that differs only in its ways is not, and
        // what was handed on stays for the one after it
        let after = if step % 3 == 0 {
            let (after, _) = Layout::timed_after(map, seed, kept.as_mut());
            handed_on = Some(after.ahead());
            after
        } else {
            match Layout::timed_ahead(map, seed, handed_on.take()) {
                Ok((ahead, _)) => {
                    handed_on = Some(ahead.ahead());
                    LAID_AHEAD.fetch_add(1, Ordering::Relaxed);
                    ahead.after(kept.as_mut())
                }
                Err(before) => {
                    handed_on = Some(before);
                    Layout::timed_after(map, seed, kept.as_mut()).0
                }
            }
        };
        let whole = Layout::new(map, seed);
        let taken = after.relief_after(kept.as_ref());
        assert!(
            all_of(taken) == all_of(whole.relief()),
            "{name}, seed {seed}, step {step}: the relief taken after the one before is not the whole one ({:?} cells sampled)",
            taken.cells_sampled
        );
        // what walking each hex costs, each hex's taken from the layout before or measured
        let (walked_taken, walked) = after.walking.taken();
        assert!(
            after.walking.same_as(&whole.walking),
            "{name}, seed {seed}, step {step}: the walking measured after the one before is not the whole one ({walked_taken} of {walked} hexes taken)"
        );
        if step > 0 {
            WALKED_HEXES.fetch_add(walked, Ordering::Relaxed);
            WALKED_HEXES_TAKEN.fetch_add(walked_taken, Ordering::Relaxed);
        }
        // the lakes' flow, with whatever solves were taken from the layout before
        assert!(
            format!("{:?}", after.lakes) == format!("{:?}", whole.lakes),
            "{name}, seed {seed}, step {step}: the lakes laid out after the one before are not the whole ones ({} solves taken)",
            after.lake_solves_taken
        );
        LAKE_SOLVES_TAKEN.fetch_add(after.lake_solves_taken, Ordering::Relaxed);
        // the drifts of plants, each cell's taken from the layout before or laid
        let cells = |of: fn(&crate::layout::scatter::DriftCells) -> usize| -> usize {
            after.drift_cells.iter().map(of).sum()
        };
        assert!(
            after.drifts == whole.drifts
                && after.drift_cells.len() == whole.drift_cells.len()
                && after
                    .drift_cells
                    .iter()
                    .zip(&whole.drift_cells)
                    .all(|(after, whole)| after.same_as(whole)),
            "{name}, seed {seed}, step {step}: the drifts laid after the one before are not the whole ones ({} of {} cells taken)",
            cells(|cells| cells.taken),
            cells(|cells| cells.count())
        );
        if step > 0 {
            DRIFT_CELLS.fetch_add(cells(|cells| cells.count()), Ordering::Relaxed);
            DRIFT_CELLS_TAKEN.fetch_add(cells(|cells| cells.taken), Ordering::Relaxed);
        }
        // and the sea's current, taken from the layout before or solved
        let currents = after.currents_after(kept.as_ref());
        assert!(
            format!("{currents:?}") == format!("{:?}", whole.currents()),
            "{name}, seed {seed}, step {step}: the sea's current after the one before is not the whole one"
        );
        if let Some(kept) = kept.as_ref().filter(|_| currents.is_some()) {
            if after.currents_taken_from(kept) {
                CURRENTS_TAKEN.fetch_add(1, Ordering::Relaxed);
            } else {
                CURRENTS_SOLVED_AGAIN.fetch_add(1, Ordering::Relaxed);
            }
        }
        if step > 0 {
            sampled.push(taken.cells_sampled);
        }
        // the pieces: a piece takes its text from the piece before when the drawing gives it the
        // same, and the samples of its water when all they are read from is the same
        let (pieces, _) = after.pieces_timed_after(kept.as_ref(), earlier.as_ref());
        if let Some(differing) = difference(&pieces, &whole.pieces()) {
            panic!(
                "{name}, seed {seed}, step {step}: cut after the pieces before, {differing} from the piece cut whole ({} taken, {} with their water's samples)",
                pieces.taken, pieces.waters_taken
            );
        }
        if earlier.is_some() {
            let with_water = pieces
                .fingerprints()
                .filter(|(piece, _)| pieces.water(*piece).is_some())
                .count();
            PIECES.fetch_add(pieces.fingerprints().count(), Ordering::Relaxed);
            PIECES_TAKEN.fetch_add(pieces.taken, Ordering::Relaxed);
            WATERS.fetch_add(with_water, Ordering::Relaxed);
            WATERS_TAKEN.fetch_add(pieces.waters_taken, Ordering::Relaxed);
            let (taken, runs) = pieces.shading_runs_taken();
            SHADING_RUNS.fetch_add(runs, Ordering::Relaxed);
            SHADING_RUNS_TAKEN.fetch_add(taken, Ordering::Relaxed);
        }
        earlier = Some(pieces);
        kept = Some(after.kept());
    }
    sampled
}

/// The start map of `columns` by `rows` at `seed`.
fn start(columns: usize, rows: usize, seed: u64) -> &'static TileMap {
    &started_layouts()
        .iter()
        .find(|started| (started.columns, started.rows, started.seed) == (columns, rows, seed))
        .expect("a start map of the fixtures")
        .map
}

#[test]
fn the_same_map_again_samples_nothing_and_a_tile_inland_samples_a_part() {
    let map = start(30, 26, 1);
    let place = (0..26)
        .flat_map(|row| (0..30).map(move |column| Place::new(row, column)))
        .filter(|place| map.kind(*place) == Some(TileKind::Pasture))
        .min_by_key(|place| (place.row() - 13).abs() + (place.column() - 15).abs())
        .expect("a pasture");
    let wood = map.painted(place, TileKind::Wood);
    let sampled = each_is_the_whole(1, "again", &[map.clone(), map.clone(), wood, map.clone()]);
    let (again, cells) = sampled[0];
    assert_eq!(again, 0, "the same map samples nothing");
    // 30 by 26 tiles are 15 by 11 cells or so; one tile is sampled again with what is within
    // reach of it, which is not the whole map. The pasture nearest the middle is on the river's bank,
    // and the water it adds runs down every channel it carves to the sea (`height/drainage.rs`),
    // which are sampled again with it: 113 of the 165 cells (measured; was within 7 in 10).
    for (painted, _) in &sampled[1..] {
        assert!(
            *painted >= 1 && *painted * 10 <= cells * 8,
            "{painted} of {cells}"
        );
    }
}

#[test]
fn the_pieces_cut_after_an_earlier_layout_are_the_pieces_cut_whole() {
    let map = start(30, 26, 1);
    let before = Layout::new(map, 1);
    before.pieces();
    let kept = before.kept();
    let lake = map.painted(Place::new(13, 15), TileKind::Lake);
    let (after, _) = Layout::new(&lake, 1).pieces_timed_after(Some(&kept), None);
    let whole = Layout::new(&lake, 1).pieces();
    let prints = after.fingerprints().collect::<Vec<_>>();
    assert!(!prints.is_empty());
    assert_eq!(prints, whole.fingerprints().collect::<Vec<_>>());
}

#[test]
fn every_kind_of_edit_laid_out_after_the_one_before_gives_the_whole_relief_lakes_current_and_pieces(
) {
    // Each case is a run of maps, every one an edit of the one before it.
    let mut cases: Vec<(u64, String, Vec<TileMap>)> = Vec::new();
    for seed in [1, 2] {
        let map = start(30, 26, seed);
        // Every kind, one after the other on one tile in the middle of the land: the first line
        // and the last, the first open water beside another and the last, a pond, a dike.
        for (row, column) in [(13, 15), (6, 22)] {
            let place = Place::new(row, column);
            let mut maps = vec![map.clone()];
            for kind in TileKind::ALL {
                maps.push(maps[maps.len() - 1].painted(place, kind));
            }
            cases.push((
                seed,
                format!("every kind at row {row}, column {column}"),
                maps,
            ));
        }
        // Tiles spread over the map, the sea and its shore among them, each to wood and the
        // next to sea, on the map the one before left.
        let mut maps = vec![map.clone()];
        for step in 0..16 {
            let place = Place::new(26 * (2 * (step / 4) + 1) / 8, 30 * (2 * (step % 4) + 1) / 8);
            let kind = if step % 2 == 0 {
                TileKind::Wood
            } else {
                TileKind::Sea
            };
            maps.push(maps[maps.len() - 1].painted(place, kind));
        }
        cases.push((seed, "sixteen tiles spread over the map".to_owned(), maps));
        // A line that grows a tile at a time and then changes make; a lake that grows beside it.
        let mut maps = vec![map.clone()];
        for column in 8..15 {
            maps.push(maps[maps.len() - 1].painted(Place::new(10, column), TileKind::Ditch));
        }
        for column in 8..15 {
            maps.push(maps[maps.len() - 1].painted(Place::new(10, column), TileKind::Stream));
        }
        for column in 15..18 {
            maps.push(maps[maps.len() - 1].painted(Place::new(10, column), TileKind::Lake));
        }
        cases.push((seed, "a line that grows".to_owned(), maps));
        // Raised and lowered tiles, where the map lets a tile be: a hill, a hollow, level again.
        let mut maps = vec![map.clone()];
        for (row, column) in [(13, 15), (12, 15), (7, 20), (18, 9)] {
            for lift in [Some(Lift::Raised), Some(Lift::Lowered), None] {
                if let Ok(marked) = maps[maps.len() - 1].marked(Place::new(row, column), lift) {
                    maps.push(marked);
                }
            }
        }
        cases.push((seed, "raised and lowered".to_owned(), maps));
        // Chalk lowered at the sea, which slips: the strip grows a tile at a time along the shore and a row
        // deeper, a tile is raised and levelled again (`height/ledges.rs`, whose tiles are noted for what they
        // carry out over the ground beside them).
        let level = TileMap::parse(&super::ledges::coast(2, 2).replace("ch-", "ch")).unwrap();
        let mut maps = vec![level];
        for (row, column) in [
            (3, 8),
            (3, 9),
            (3, 10),
            (4, 9),
            (4, 10),
            (3, 11),
            (4, 8),
            (4, 11),
        ] {
            maps.push(
                maps[maps.len() - 1]
                    .marked(Place::new(row, column), Some(Lift::Lowered))
                    .unwrap(),
            );
        }
        for lift in [Some(Lift::Raised), None] {
            maps.push(
                maps[maps.len() - 1]
                    .marked(Place::new(3, 10), lift)
                    .unwrap(),
            );
        }
        cases.push((seed, "a landslip coast".to_owned(), maps));
        // The rim: a tile taken out of it and one inside, and tiles added past it on every side,
        // which moves the bounds.
        let mut maps = vec![map.clone()];
        for (row, column) in [(0, 10), (13, 15), (25, 29)] {
            if let Ok(erased) = maps[maps.len() - 1].erased(Place::new(row, column)) {
                maps.push(erased);
            }
        }
        for (row, column) in [(-1, 10), (8, -1), (26, 12), (9, 30), (13, 15)] {
            maps.push(maps[maps.len() - 1].painted(Place::new(row, column), TileKind::Heath));
        }
        cases.push((seed, "the rim".to_owned(), maps));
        // The days since a storm, which shape the beach's bar and muis and no tile: each stage, a tile
        // painted at one, and the say taken away again.
        let mut maps = vec![map.clone()];
        for days in [Some(0), Some(3), Some(8), Some(20), Some(45)] {
            maps.push(maps[maps.len() - 1].with_days_since_storm(days));
        }
        maps.push(maps[maps.len() - 1].painted(Place::new(13, 15), TileKind::Wood));
        maps.push(maps[maps.len() - 1].with_days_since_storm(None));
        cases.push((seed, "the days since a storm".to_owned(), maps));
    }
    let checked = in_parallel(&cases, |(seed, name, maps)| {
        each_is_the_whole(*seed, name, maps)
    });
    // Not every step may have sampled everything: then nothing was kept and nothing was shown.
    let (steps, partly) = checked
        .iter()
        .flatten()
        .fold((0, 0), |(steps, partly), (sampled, cells)| {
            (steps + 1, partly + usize::from(sampled < cells))
        });
    eprintln!("{partly} of {steps} edits sampled a part of the map and not all of it");
    assert!(steps >= 150 && partly * 2 >= steps, "{partly} of {steps}");
    // and the lakes and the sea's current were both taken and solved: the runs held both ways
    let (lakes, taken, again) = (
        LAKE_SOLVES_TAKEN.load(Ordering::Relaxed),
        CURRENTS_TAKEN.load(Ordering::Relaxed),
        CURRENTS_SOLVED_AGAIN.load(Ordering::Relaxed),
    );
    eprintln!(
        "{lakes} lake solves taken from the layout before; the sea's current taken {taken} times and solved again {again} times"
    );
    assert!(
        lakes > 0 && taken > 0 && again > 0,
        "{lakes}, {taken}, {again}"
    );
    // and of the pieces some took their text and some were written, and so with the water's samples
    let [pieces, texts, waters, samples] =
        [&PIECES, &PIECES_TAKEN, &WATERS, &WATERS_TAKEN].map(|count| count.load(Ordering::Relaxed));
    eprintln!(
        "{texts} of {pieces} pieces took their text from the pieces before; {samples} of {waters} with water took its samples"
    );
    assert!(
        texts > 0 && texts < pieces && samples > 0 && samples < waters,
        "{texts} of {pieces}, {samples} of {waters}"
    );
    // and of the drifts' cells some took theirs and some were laid
    let (cells, taken) = (
        DRIFT_CELLS.load(Ordering::Relaxed),
        DRIFT_CELLS_TAKEN.load(Ordering::Relaxed),
    );
    eprintln!(
        "{taken} of {cells} cells of the plants' grids took their drifts from the layout before"
    );
    assert!(taken > 0 && taken < cells, "{taken} of {cells}");
    // and of the shading some runs of rows were taken and some were shaded
    let (runs, taken) = (
        SHADING_RUNS.load(Ordering::Relaxed),
        SHADING_RUNS_TAKEN.load(Ordering::Relaxed),
    );
    eprintln!("{taken} of {runs} runs of rows of the shading were taken from the pieces before");
    assert!(taken > 0 && taken < runs, "{taken} of {runs}");
    // and of the hexes the path walks some took what walking them costs and some were measured
    let (hexes, taken) = (
        WALKED_HEXES.load(Ordering::Relaxed),
        WALKED_HEXES_TAKEN.load(Ordering::Relaxed),
    );
    eprintln!("{taken} of {hexes} hexes took what walking them costs from the layout before");
    assert!(taken > 0 && taken < hexes, "{taken} of {hexes}");
    // and of the layouts some were made ahead of the pieces before them
    let ahead = LAID_AHEAD.load(Ordering::Relaxed);
    eprintln!("{ahead} layouts were made ahead");
    assert!(ahead > 0);
}
