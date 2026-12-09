//! A drag over the map applies the tool to every tile the pointer passes. The
//! pointer is reported at points some pixels apart, and a quick drag jumps
//! over tiles between two reports, so the way between them is walked.

use atrium_tiles::Place;

/// The places under the straight way from one point to another, in metres,
/// first to last, each once in a row.
pub fn places_along(from: (f64, f64), to: (f64, f64)) -> Vec<Place> {
    let length = (to.0 - from.0).hypot(to.1 - from.1);
    let steps = (length / sample_distance()).ceil().max(1.0) as usize;
    let mut places: Vec<Place> = Vec::new();
    for step in 0..=steps {
        let fraction = step as f64 / steps as f64;
        let place = Place::at(
            from.0 + (to.0 - from.0) * fraction,
            from.1 + (to.1 - from.1) * fraction,
        );
        if places.last() != Some(&place) {
            places.push(place);
        }
    }
    places
}

/// Half a hex's radius: a straight line through a hex is at least a radius
/// long inside it unless it only clips a corner, so no hex is stepped over.
fn sample_distance() -> f64 {
    let (centre_east, centre_north) = Place::new(0, 0).centre();
    let (corner_east, corner_north) = Place::new(0, 0).corners()[0];
    (corner_east - centre_east).hypot(corner_north - centre_north) / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_its_own_place() {
        let centre = Place::new(3, 4).centre();
        assert_eq!(places_along(centre, centre), [Place::new(3, 4)]);
    }

    #[test]
    fn a_walk_east_along_a_row_passes_every_place_of_it_once() {
        let from = Place::new(2, 1).centre();
        let to = Place::new(2, 9).centre();
        let expected: Vec<Place> = (1..=9).map(|column| Place::new(2, column)).collect();
        assert_eq!(places_along(from, to), expected);
    }

    #[test]
    fn a_long_jump_misses_no_place_that_the_line_goes_through() {
        let from = Place::new(0, 0).centre();
        let to = Place::new(8, 3).centre();
        let places = places_along(from, to);
        assert_eq!(places.first(), Some(&Place::new(0, 0)));
        assert_eq!(places.last(), Some(&Place::new(8, 3)));
        // every place on the way is next to the one before it
        for pair in places.windows(2) {
            let (a, b) = (pair[0].centre(), pair[1].centre());
            let spacing = Place::new(0, 1).centre().0 - Place::new(0, 0).centre().0;
            assert!((a.0 - b.0).hypot(a.1 - b.1) < spacing * 1.01, "{pair:?}");
        }
    }
}
