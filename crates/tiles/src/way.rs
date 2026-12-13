//! A way: a path a person drew on the map, a line of points in world metres with a kind.
//!
//! A way belongs to the map (`TileMap::ways`), not to the layout: the map is what is kept, undone
//! and written as text, and the layout draws every way it holds as the generated path is drawn.
//! The points are kept as whole decimetres so that a map with ways stays `Eq` and the text form
//! (`way footpath 12.3,-30.5 18.2,-34.0`) reads back to the same map. A point is east and north in
//! metres, the frame of `Place::at`, which does not move when the map grows.

use std::fmt;

use crate::point::Point;
use crate::TilesError;

/// The word that starts the line of a way in the text form.
pub(crate) const WAY_WORD: &str = "way";

/// How far apart, in metres, the places of a way are looked at when it is checked against the map.
const SAMPLE_STEP: f64 = 1.0;

/// The most a point of a way may be from the origin, in metres: far past any map, and a whole number
/// of decimetres of it fits in an `i32`.
const MOST_METRES: f64 = 1.0e6;

/// How near two ends of ways are, in metres, to be one place where the ways join: an end snapped to
/// another (`path_snap` in the app) is that end to the decimetre the points are kept to.
const JOINED_WITHIN: f64 = 0.15;

/// A piece of a way shorter than this, in metres, is not kept when a part of the way is erased.
const SHORTEST_PIECE: f64 = 1.0;

/// What sort of path a way is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WayKind {
    /// A narrow path of dry earth, 1.4 m wide: the width of the path the generator makes.
    Footpath,
    /// A farm track, 3 m wide.
    Track,
}

impl WayKind {
    /// Every kind, in the order of the text words.
    pub const ALL: [WayKind; 2] = [WayKind::Footpath, WayKind::Track];

    /// How wide the way is drawn, in metres, without its edge.
    pub fn width(self) -> f64 {
        match self {
            WayKind::Footpath => 1.4,
            WayKind::Track => 3.0,
        }
    }

    /// A track's two ruts, where the wheels run, or `None` for a path trodden bare across its whole width.
    /// A farm track is two bare ruts with grass between them and along them (Pascal 2026-12-13): the
    /// wheels of a tractor are about 1.6 m apart, centre to centre, on tyres about half a metre wide.
    pub fn ruts(self) -> Option<Ruts> {
        match self {
            WayKind::Footpath => None,
            WayKind::Track => Some(Ruts {
                apart: 1.6,
                width: 0.5,
                edge: 0.12,
            }),
        }
    }

    /// The word that writes the kind in the text form: `footpath` or `track`.
    pub fn name(self) -> &'static str {
        match self {
            WayKind::Footpath => "footpath",
            WayKind::Track => "track",
        }
    }

    /// The kind written `name`, if there is one.
    pub fn from_name(name: &str) -> Option<WayKind> {
        WayKind::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// The two ruts of a track, either side of its line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ruts {
    /// How far apart the ruts' middles are, in metres.
    pub apart: f64,
    /// How wide each rut is, in metres, without its edge.
    pub width: f64,
    /// How wide the darker edge either side of a rut is drawn, in metres: thinner than a path's, as the
    /// edge of a rut is a lip of earth and not a worn verge. By eye.
    pub edge: f64,
}

/// A path drawn on the map: its kind and the points of its line, from one end to the other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Way {
    kind: WayKind,
    /// East and north in whole decimetres, at least two, no two in a row the same.
    points: Vec<(i32, i32)>,
}

impl Way {
    /// A way of `kind` through `points`, east and north in metres, rounded to 0.1 m. A point that
    /// is the same as the one before it, once rounded, is dropped. There must be at least two
    /// different points, and every one must be a number within a million metres of the origin.
    pub fn new(kind: WayKind, points: &[(f64, f64)]) -> Result<Way, TilesError> {
        let mut decimetres: Vec<(i32, i32)> = Vec::with_capacity(points.len());
        for (east, north) in points {
            if !(east.abs() <= MOST_METRES && north.abs() <= MOST_METRES) {
                return Err(TilesError::new(format!(
                    "the point {east},{north} is not a place on a map: write east and north in metres, within {MOST_METRES} m of the origin"
                )));
            }
            let point = ((east * 10.0).round() as i32, (north * 10.0).round() as i32);
            if decimetres.last() != Some(&point) {
                decimetres.push(point);
            }
        }
        if decimetres.len() < 2 {
            return Err(TilesError::new(
                "a way needs at least two points that are not the same place",
            ));
        }
        Ok(Way {
            kind,
            points: decimetres,
        })
    }

    /// A way of `kind` through `points`, east and north in whole decimetres, as `decimetres` gives
    /// them: what a share code holds. Refused as `new` refuses.
    pub(crate) fn from_decimetres(
        kind: WayKind,
        points: Vec<(i32, i32)>,
    ) -> Result<Way, TilesError> {
        let most = (MOST_METRES * 10.0) as i32;
        if points
            .iter()
            .any(|(east, north)| east.abs() > most || north.abs() > most)
        {
            return Err(TilesError::new(format!(
                "a point of the way is not a place on a map: every point is within {MOST_METRES} m of the origin"
            )));
        }
        if points.len() < 2 || points.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(TilesError::new(
                "a way needs at least two points, and no two in a row at the same place",
            ));
        }
        Ok(Way { kind, points })
    }

    /// The points, east and north in whole decimetres, as the map keeps them.
    pub(crate) fn decimetres(&self) -> &[(i32, i32)] {
        &self.points
    }

    pub fn kind(&self) -> WayKind {
        self.kind
    }

    /// The points of the line, east and north in metres, from one end to the other.
    pub fn points(&self) -> Vec<(f64, f64)> {
        self.points
            .iter()
            .map(|(east, north)| (f64::from(*east) / 10.0, f64::from(*north) / 10.0))
            .collect()
    }

    /// The points of the line as the layout works with them.
    pub(crate) fn line(&self) -> Vec<Point> {
        self.points()
            .into_iter()
            .map(|(east, north)| Point::new(east, north))
            .collect()
    }

    /// The line's points and a point at every `SAMPLE_STEP` metres along each stretch: the places a
    /// way is checked against the map.
    pub(crate) fn sampled(&self) -> Vec<Point> {
        let line = self.line();
        let mut samples = vec![line[0]];
        for pair in line.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let steps = (from.distance(to) / SAMPLE_STEP).ceil() as usize;
            for step in 1..=steps {
                samples.push(from + (to - from) * (step as f64 / steps as f64));
            }
        }
        samples
    }

    /// This way and `other` as one, if they are of a kind and an end of one is where an end of the other
    /// is (within `JOINED_WITHIN`), with the corner where they meet smoothed as a path's line is: two
    /// paths drawn towards each other become one path that bends smoothly through where they met.
    /// The joined way runs from this way's far end, so this way's points come first unless it was
    /// joined at its start.
    pub(crate) fn joined(&self, other: &Way) -> Option<Way> {
        if self.kind != other.kind {
            return None;
        }
        let (mine, theirs) = (self.line(), other.line());
        let meet = |one: Point, two: Point| one.distance(two) <= JOINED_WITHIN;
        let (mine_first, mine_last) = (mine[0], mine[mine.len() - 1]);
        let (theirs_first, theirs_last) = (theirs[0], theirs[theirs.len() - 1]);
        let reversed = |line: &[Point]| line.iter().rev().copied().collect::<Vec<Point>>();
        let (first, second) = if meet(mine_last, theirs_first) {
            (mine.clone(), theirs)
        } else if meet(mine_last, theirs_last) {
            (mine.clone(), reversed(&theirs))
        } else if meet(mine_first, theirs_last) {
            (theirs, mine.clone())
        } else if meet(mine_first, theirs_first) {
            (reversed(&theirs), mine.clone())
        } else {
            return None;
        };
        let joint = first.len() - 1;
        let mut line = first;
        line.extend_from_slice(&second[1..]);
        let points: Vec<(f64, f64)> = crate::smoothing::smoothed_around(&line, joint)
            .into_iter()
            .map(|point| (point.x, point.y))
            .collect();
        Way::new(self.kind, &points).ok()
    }

    /// What is left of the way when everything within `radius` metres of `centre` is taken away:
    /// the way itself when none of it is that near, otherwise a piece for each stretch that
    /// remains, none shorter than `SHORTEST_PIECE`. Erasing from the middle leaves two.
    pub(crate) fn without_near(&self, centre: Point, radius: f64) -> Vec<Way> {
        let line = self.line();
        if radius.is_nan() || radius <= 0.0 || centre.distance_to_line(&line, false) > radius {
            return vec![self.clone()];
        }
        let mut runs: Vec<Vec<Point>> = Vec::new();
        let mut run: Vec<Point> = Vec::new();
        for pair in line.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let at = |along: f64| from + (to - from) * along;
            match inside_circle(from, to, centre, radius) {
                None => {
                    if run.is_empty() {
                        run.push(from);
                    }
                    run.push(to);
                }
                Some((enter, leave)) => {
                    if enter > 0.0 {
                        if run.is_empty() {
                            run.push(from);
                        }
                        run.push(at(enter));
                    }
                    if !run.is_empty() {
                        runs.push(std::mem::take(&mut run));
                    }
                    if leave < 1.0 {
                        run = vec![at(leave), to];
                    }
                }
            }
        }
        if !run.is_empty() {
            runs.push(run);
        }
        runs.into_iter()
            .filter(|run| {
                run.windows(2)
                    .map(|pair| pair[0].distance(pair[1]))
                    .sum::<f64>()
                    >= SHORTEST_PIECE
            })
            .filter_map(|run| {
                let points: Vec<(f64, f64)> = run.iter().map(|point| (point.x, point.y)).collect();
                Way::new(self.kind, &points).ok()
            })
            .collect()
    }

    /// The way from the line of the text form that starts with the word `way`, or what is wrong
    /// with it, as a message without the line's number.
    pub(crate) fn read(line: &str) -> Result<Way, String> {
        let mut words = line.split_whitespace();
        words.next();
        let kind_word = words.next().ok_or_else(|| way_form(line))?;
        let kind = WayKind::from_name(kind_word).ok_or_else(|| {
            format!(
                "`{kind_word}` is not a kind of way: the kinds are {}",
                WayKind::ALL.map(WayKind::name).join(" and ")
            )
        })?;
        let mut points = Vec::new();
        for word in words {
            let place = word
                .split_once(',')
                .and_then(|(east, north)| Some((east.parse::<f64>().ok()?, north.parse::<f64>().ok()?)))
                .ok_or_else(|| {
                    format!("`{word}` is not a point: write east and north in metres with a comma and no space, as in `12.3,-30.5`")
                })?;
            points.push(place);
        }
        Way::new(kind, &points).map_err(|error| error.to_string())
    }
}

fn way_form(line: &str) -> String {
    format!("`{line}` is not a way: write `{WAY_WORD} <kind> <east>,<north> <east>,<north> ...`, as in `{WAY_WORD} footpath 12.3,-30.5 18.2,-34.0`")
}

impl fmt::Display for Way {
    /// The line of the text form: `way footpath 12.3,-30.5 18.2,-34.0`, with no end of line.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{WAY_WORD} {}", self.kind.name())?;
        for (east, north) in self.points() {
            write!(formatter, " {east:.1},{north:.1}")?;
        }
        Ok(())
    }
}

/// The part of the segment `from` to `to` that is inside the circle round `centre`, as the
/// fractions of the segment where it enters and leaves, or `None` when none of it is: the
/// segment is outside, or only touches the circle.
fn inside_circle(from: Point, to: Point, centre: Point, radius: f64) -> Option<(f64, f64)> {
    let along = to - from;
    let start = from - centre;
    let quadratic = along.x * along.x + along.y * along.y;
    if quadratic == 0.0 {
        return None;
    }
    let linear = 2.0 * (along.x * start.x + along.y * start.y);
    let constant = start.x * start.x + start.y * start.y - radius * radius;
    let discriminant = linear * linear - 4.0 * quadratic * constant;
    if discriminant <= 0.0 {
        return None;
    }
    let root = discriminant.sqrt();
    let enter = ((-linear - root) / (2.0 * quadratic)).max(0.0);
    let leave = ((-linear + root) / (2.0 * quadratic)).min(1.0);
    (enter < leave).then_some((enter, leave))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn footpath(points: &[(f64, f64)]) -> Way {
        Way::new(WayKind::Footpath, points).expect("a way")
    }

    #[test]
    fn a_way_keeps_whole_decimetres_and_drops_a_point_that_repeats_the_one_before() {
        let way = footpath(&[(0.04, 0.0), (0.0, 0.0), (12.34, -30.56), (12.3, -30.6)]);
        assert_eq!(way.points(), [(0.0, 0.0), (12.3, -30.6)]);
        assert_eq!(way.kind(), WayKind::Footpath);
    }

    #[test]
    fn a_way_needs_two_places_and_numbers() {
        for points in [
            vec![],
            vec![(1.0, 1.0)],
            vec![(1.0, 1.0), (1.01, 0.99)],
            vec![(0.0, 0.0), (f64::NAN, 1.0)],
            vec![(0.0, 0.0), (1.0, f64::INFINITY)],
            vec![(0.0, 0.0), (2.0e6, 1.0)],
        ] {
            assert!(Way::new(WayKind::Track, &points).is_err(), "{points:?}");
        }
    }

    #[test]
    fn a_kind_has_a_width_and_a_word_that_read_back() {
        assert_eq!(WayKind::Footpath.width(), 1.4);
        assert_eq!(WayKind::Track.width(), 3.0);
        for kind in WayKind::ALL {
            assert_eq!(WayKind::from_name(kind.name()), Some(kind));
        }
        assert_eq!(WayKind::from_name("road"), None);
    }

    #[test]
    fn a_way_is_written_and_read_as_its_line_of_text() {
        let way = Way::new(WayKind::Track, &[(12.3, -30.5), (18.2, -34.0), (-0.1, 0.0)]).unwrap();
        let text = way.to_string();
        assert_eq!(text, "way track 12.3,-30.5 18.2,-34.0 -0.1,0.0");
        assert_eq!(Way::read(&text).unwrap(), way);
    }

    #[test]
    fn a_line_that_is_not_a_way_says_what_is_wrong() {
        let message = Way::read("way").unwrap_err();
        assert!(message.contains("way <kind>"), "{message}");
        let message = Way::read("way road 1,2 3,4").unwrap_err();
        assert!(
            message.contains("`road` is not a kind of way")
                && message.contains("footpath and track"),
            "{message}"
        );
        let message = Way::read("way footpath 1,2 three").unwrap_err();
        assert!(message.contains("`three` is not a point"), "{message}");
        let message = Way::read("way footpath 1,2").unwrap_err();
        assert!(message.contains("at least two points"), "{message}");
    }

    #[test]
    fn a_way_is_sampled_every_metre_at_most_and_through_its_points() {
        let way = footpath(&[(0.0, 0.0), (10.0, 0.0), (10.0, 0.5)]);
        let samples = way.sampled();
        assert_eq!(samples.len(), 1 + 10 + 1);
        assert_eq!(samples[0], Point::new(0.0, 0.0));
        assert_eq!(samples[10], Point::new(10.0, 0.0));
        assert!(samples
            .windows(2)
            .all(|pair| pair[0].distance(pair[1]) <= 1.0 + 1e-9));
        assert_eq!(*samples.last().unwrap(), Point::new(10.0, 0.5));
    }

    #[test]
    fn erasing_from_the_middle_leaves_two_pieces_and_from_an_end_one() {
        let way = footpath(&[(0.0, 0.0), (100.0, 0.0)]);
        let middle = way.without_near(Point::new(50.0, 1.0), 5.0);
        let pieces: Vec<Vec<(f64, f64)>> = middle.iter().map(Way::points).collect();
        assert_eq!(pieces.len(), 2);
        assert_eq!(pieces[0].first(), Some(&(0.0, 0.0)));
        assert!((pieces[0].last().unwrap().0 - (50.0 - 24.0_f64.sqrt())).abs() < 0.06);
        assert!((pieces[1].first().unwrap().0 - (50.0 + 24.0_f64.sqrt())).abs() < 0.06);
        assert_eq!(pieces[1].last(), Some(&(100.0, 0.0)));

        let end = way.without_near(Point::new(0.0, 0.0), 10.0);
        assert_eq!(end.len(), 1);
        assert!((end[0].points()[0].0 - 10.0).abs() < 0.06);
        assert!(middle
            .iter()
            .chain(&end)
            .all(|piece| piece.kind() == WayKind::Footpath));
    }

    #[test]
    fn erasing_keeps_a_way_that_is_out_of_reach_and_drops_pieces_under_a_metre() {
        let way = footpath(&[(0.0, 0.0), (100.0, 0.0)]);
        assert_eq!(
            way.without_near(Point::new(50.0, 6.0), 5.0),
            std::slice::from_ref(&way)
        );
        // Touching the circle is not within it.
        assert_eq!(
            way.without_near(Point::new(50.0, 5.0), 5.0),
            std::slice::from_ref(&way)
        );
        assert_eq!(
            way.without_near(Point::new(50.0, 0.0), 0.0),
            std::slice::from_ref(&way)
        );
        // A stub of 0.5 m beside the erased part goes with it.
        let stub = way.without_near(Point::new(5.5, 0.0), 5.0);
        assert_eq!(stub.len(), 1);
        assert!(stub[0].points()[0].0 > 10.0);
        // All of it.
        assert!(way.without_near(Point::new(50.0, 0.0), 100.0).is_empty());
    }

    #[test]
    fn erasing_follows_a_bent_way_round_its_corners() {
        // An L: erased at the corner, the two arms stay.
        let way = footpath(&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0)]);
        let pieces = way.without_near(Point::new(20.0, 0.0), 3.0);
        assert_eq!(pieces.len(), 2);
        assert_eq!(
            pieces[0].points().last().map(|point| point.0.round()),
            Some(17.0)
        );
        assert_eq!(
            pieces[1].points().first().map(|point| point.1.round()),
            Some(3.0)
        );
    }
}
