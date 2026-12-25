//! How wet the rain makes the land, and how it dries.

/// The rain, in mm an hour, up to which it is as light as rain gets, and from which it is a downpour.
const DRIZZLE_MILLIMETRES_PER_HOUR: f64 = 0.5;
const DOWNPOUR_MILLIMETRES_PER_HOUR: f64 = 30.0;
/// How wet drizzle makes the land of what a downpour does: it dries nearly as fast as it falls. By eye.
const DRIZZLE_WETNESS: f64 = 0.3;
/// The water a surface holds before it is as dark as it gets, in mm: porous surfaces darken at a few tenths of
/// a millimetre. By eye.
pub(super) const FILM_MILLIMETRES: f64 = 0.4;
/// How fast a wet surface dries in the open, in mm an hour: of the order of a temperate day's evaporation (some
/// millimetres a day), so wet ground is dry again in about two hours. By eye.
const DRYING_MILLIMETRES_PER_HOUR: f64 = 0.2;

/// Where `rain` mm an hour lies from drizzle (0) to a downpour (1), by the logarithm: each doubling of the
/// rain is one step.
pub(super) fn heaviness(rain: f64) -> f64 {
    let whole = (DOWNPOUR_MILLIMETRES_PER_HOUR / DRIZZLE_MILLIMETRES_PER_HOUR).ln();
    ((rain / DRIZZLE_MILLIMETRES_PER_HOUR).ln() / whole).clamp(0.0, 1.0)
}

/// How wet the land is when `rain` has fallen long.
pub(super) fn settled(rain: f64) -> f64 {
    if rain <= 0.0 {
        0.0
    } else {
        DRIZZLE_WETNESS + (1.0 - DRIZZLE_WETNESS) * heaviness(rain)
    }
}

/// How wet land that is `wetness` wet is `hours` later under `rain`: it fills with water while it rains, faster
/// the harder it rains, as far as that rain wets it, and dries while it is wetter than that.
pub(super) fn after(wetness: f64, rain: f64, hours: f64) -> f64 {
    let hours = hours.max(0.0);
    let settled = settled(rain);
    if wetness < settled {
        settled - (settled - wetness) * (-rain * hours / FILM_MILLIMETRES).exp()
    } else {
        (wetness - DRYING_MILLIMETRES_PER_HOUR * hours / FILM_MILLIMETRES).max(settled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_land_gets_wet_in_rain_and_dries_after_it() {
        // a minute or two of a downpour darken it most of the way
        assert!(after(0.0, 30.0, 0.03) > 0.8);
        let halves = after(after(0.0, 30.0, 0.005), 30.0, 0.005);
        assert!((halves - after(0.0, 30.0, 0.01)).abs() < 1e-12);
        assert!((after(1.0, 0.0, 1.0) - 0.5).abs() < 1e-9);
        assert_eq!(after(1.0, 0.0, 3.0), 0.0);
        // after a downpour drizzle lets the land dry to what drizzle keeps wet
        assert_eq!(after(1.0, 0.5, 10.0), settled(0.5));
    }
}
