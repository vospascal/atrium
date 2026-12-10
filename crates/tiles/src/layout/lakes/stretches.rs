//! What each stretch of the rim a lake reaches is: where a river comes onto the
//! map, where the water leaves it, or nothing. A pure decision, tested by number.
//!
//! A river is a lot of water: tens of cubic metres a second, which no stream or
//! canal can take away (they carry a few tenths). So a river only runs through a
//! lake that has a way to put it down: the sea at a mouth, or a stretch of rim where it
//! leaves the map.
//!
//! - A lake with a mouth is fed by every stretch of rim it reaches.
//! - A lake with no mouth that reaches the rim in two places or more is a river across
//!   the map: the water leaves by one stretch, the nearest the sea as the crow flies when
//!   the map has a sea (the seed picks among ties, and when there is no sea), and comes in
//!   by the others.
//! - A lake with no mouth that reaches the rim once has no way to put a river down:
//!   the rim there is a bank, and what moves in it is only what the lines bring.

/// What a stretch of rim is to a lake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// A river comes onto the map here.
    Inlet,
    /// The water leaves the map here.
    Outlet,
    /// Nothing comes or goes here: it is a bank.
    Bank,
}

/// The role of each stretch, given how far each is from the sea as the crow flies
/// (infinity when the map has none), whether the lake has a mouth, and a hash
/// of the seed that picks among ties.
pub(super) fn roles(crow_distance: &[f64], has_mouth: bool, pick: u64) -> Vec<Role> {
    if has_mouth {
        return vec![Role::Inlet; crow_distance.len()];
    }
    if crow_distance.len() < 2 {
        return vec![Role::Bank; crow_distance.len()];
    }
    let mut roles = vec![Role::Inlet; crow_distance.len()];
    let nearest = crow_distance.iter().copied().fold(f64::INFINITY, f64::min);
    // With no sea every distance is infinite and they all tie.
    let tied: Vec<usize> = (0..crow_distance.len())
        .filter(|stretch| crow_distance[*stretch] <= nearest || !nearest.is_finite())
        .collect();
    roles[tied[(pick % tied.len() as u64) as usize]] = Role::Outlet;
    roles
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lake_with_a_mouth_is_fed_by_every_stretch_it_reaches() {
        assert_eq!(roles(&[10.0, 20.0], true, 3), [Role::Inlet, Role::Inlet]);
        assert_eq!(roles(&[10.0], true, 3), [Role::Inlet]);
        assert!(roles(&[], true, 3).is_empty());
    }

    #[test]
    fn a_lake_with_one_stretch_and_no_mouth_has_a_bank_there_not_a_river() {
        assert_eq!(roles(&[10.0], false, 3), [Role::Bank]);
    }

    #[test]
    fn a_river_across_the_map_leaves_by_the_stretch_nearest_the_sea_and_comes_in_by_the_others() {
        for pick in 0..20 {
            assert_eq!(
                roles(&[300.0, 40.0, 500.0], false, pick),
                [Role::Inlet, Role::Outlet, Role::Inlet]
            );
        }
    }

    #[test]
    fn with_no_sea_or_a_tie_the_seed_picks_the_outlet_and_exactly_one_stretch_is_it() {
        let mut outlets = std::collections::BTreeSet::new();
        for pick in 0..20 {
            let none = roles(&[f64::INFINITY; 3], false, pick);
            assert_eq!(none.iter().filter(|role| **role == Role::Outlet).count(), 1);
            outlets.insert(none.iter().position(|role| *role == Role::Outlet));
            let tied = roles(&[50.0, 50.0, 90.0], false, pick);
            assert_eq!(tied[2], Role::Inlet);
            assert_eq!(tied.iter().filter(|role| **role == Role::Outlet).count(), 1);
        }
        assert_eq!(outlets.len(), 3, "every stretch is picked by some seed");
    }
}
