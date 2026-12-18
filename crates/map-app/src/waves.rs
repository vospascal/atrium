//! The physics of the water's moving surface, as numbers, made from the wind: the sea the wind
//! raises, the swell that comes in to the sea's beach and breaks, and the ripples the wind makes
//! on every water. The look of the water (`water.wgsl`) is made from these and from nothing else,
//! so a wave is as long, as high and as fast as the wind and the water it is on say, and is not
//! drawn at a size that looks well. Everything here is a pure function.
//!
//! The simplifications, each one chosen and none measured on a real beach:
//!
//! - The swell is one regular train of one period (the sea's peak period), on a beach that is a
//!   plane whose crests have turned parallel to the shore, so the crests lie along lines of equal
//!   depth and how far a wave is from breaking depends on the depth alone. A real sea is many
//!   trains of many periods; the regular train is what makes the rows. How much of the wave's
//!   height gets to a place past the land upwind of it is one factor (`shelter.rs`); the height a
//!   wave loses by coming in slantwise and turning (refraction) is not taken off: that needs the
//!   direction to the shore, which jumps where two coasts meet.
//!   The regular train is given the irregularity of a wind sea afterwards, crest by crest and stretch
//!   by stretch (`relative_height`, `crest_stretch`), so the rows are not rulers.
//! - The heights are the linear shoaling of the sea's wave from deep water; there is no bottom
//!   friction, and the breaking depth is the plain `BREAKER_INDEX` of the height at which a
//!   wave breaks (McCowan's 0.78).
//! - The sea's wave height and period are the fetch-limited growth relations of the Shore
//!   Protection Manual (1984), capped at the fully developed sea; there is no duration limit
//!   (the wind has blown for as long as it takes) and no limit by depth beyond breaking.
//! - The ripples are the same relations at the fetch the water has, with a growth that begins at
//!   a wind of about 1 m/s.

use std::f64::consts::PI;

/// Gravity, m/s².
pub const GRAVITY: f64 = 9.81;

/// The surface tension of water against air, N/m, at 20 degrees C, and its density, kg/m³.
const SURFACE_TENSION: f64 = 0.0728;
const WATER_DENSITY: f64 = 998.0;

/// How deep the generator's sea is at its deepest, in metres: its bed is flat there, 175 m from the
/// shore (`atrium-tiles`, `kinds/sea.rs`). A test reads it back from the start map of 30x26 at seed 1.
pub const SEA_FLOOR_METRES: f64 = 2.5;

/// How steeply the generator's sea bed rises to the shore where it is steepest, in metres of depth
/// per metre of ground: the beach face, 1 in 50 from the shore down to `BED_KNEE_METRES`. A test reads
/// it back from the start map of 30x26 at seed 1.
pub const BED_SLOPE: f64 = 0.02;

/// Where the generator's bed turns gentler, in metres of depth (75 m from the shore), and how steep it
/// is from there down to the floor: 1 in 100 (`atrium-tiles`, `kinds/sea.rs`). A test reads both back.
pub const BED_KNEE_METRES: f64 = 1.5;
pub const OUTER_BED_SLOPE: f64 = 0.01;

/// How deep the tables of a wave go, in metres. Deeper than this a wave is in deep water for every
/// sea the app makes but the fully developed gale (whose waves are higher than the depth they
/// would break in anyway), and the tables' last entry is read.
pub const TABLE_DEPTH_METRES: f64 = 12.0;

/// A beach: how steeply its bed falls away from the shore (metres of depth per metre of ground) down
/// to the depth `knee`, how steeply from there to the floor, and how deep the water gets where that
/// slope ends, in metres. The waves shoal and break on the slopes and go on as a plane wave over a
/// flat bed below them. A beach of one slope has its knee at its floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beach {
    pub slope: f64,
    pub knee: f64,
    pub outer_slope: f64,
    pub floor: f64,
}

impl Beach {
    /// How far from the shore the water is `depth` metres deep, in metres, along the beach.
    pub fn distance(self, depth: f64) -> f64 {
        let depth = depth.clamp(0.0, self.floor);
        let face = depth.min(self.knee);
        face / self.slope + (depth - face) / self.outer_slope
    }

    /// How deep the water is `distance` metres from the shore along the beach: the inverse of `distance`.
    pub fn depth(self, distance: f64) -> f64 {
        let distance = distance.max(0.0);
        let on_face = distance * self.slope;
        if on_face <= self.knee {
            on_face
        } else {
            let past = distance - self.knee / self.slope;
            (self.knee + past * self.outer_slope).min(self.floor)
        }
    }

    /// How long a wave of `period` seconds takes to get from where the water is `depth` metres deep to the
    /// shore, in seconds: the integral of dd over the speed and the slope. Water deeper than the floor is as
    /// far as the floor (a flat bed has no way to the shore in it). The shader reads this as a table and
    /// the phase of a wave of the beach is made from it, so it is **a function of the depth alone**: it
    /// is continuous wherever the depth is, which a phase made from a slope found on the way is not.
    pub fn travel_time(self, depth: f64, period: f64) -> f64 {
        let depth = depth.clamp(0.0, self.floor);
        let face = depth.min(self.knee);
        let on_face = travel_time_per_slope(face, period);
        on_face / self.slope + (travel_time_per_slope(depth, period) - on_face) / self.outer_slope
    }
}

/// The beach the generator makes: 1 in 50 down to 1.5 m, 1 in 100 from there to the floor of 2.5 m, 175 m from
/// the shore (`BED_SLOPE`, `BED_KNEE_METRES`, `OUTER_BED_SLOPE`, `SEA_FLOOR_METRES`).
pub const GENERATORS_BEACH: Beach = Beach {
    slope: BED_SLOPE,
    knee: BED_KNEE_METRES,
    outer_slope: OUTER_BED_SLOPE,
    floor: SEA_FLOOR_METRES,
};

/// A wave breaks where its height is this much of the depth under it: McCowan's criterion, the
/// one every coastal engineering text gives (0.78), found for a solitary wave on a flat bed and
/// used for any wave on a gentle beach.
pub const BREAKER_INDEX: f64 = 0.78;

/// How much of the wind's speed the water's surface is carried along at, the textbook 3 per cent
/// of it (wind-driven drift current): the marks on a lake drift with the wind, a little faster
/// than their own group speed says.
pub const WIND_CURRENT_FRACTION: f64 = 0.03;

/// How long the foam of a breaking wave lasts, in seconds (the e-folding time it thins away in):
/// Callaghan et al. (2012, *Observed variation in the decay time of oceanic whitecap foam*, JGR)
/// measured the effective decay time of 552 breaking waves at 1.4 to 4.8 s over their observation
/// periods (single waves 0.2 to 10 s); 3 s is the middle of that. The foam stays behind a crest as far as
/// the crest goes in that time, which on a beach is a good part of the wavelength.
pub const FOAM_LIFETIME_SECONDS: f64 = 3.0;

/// How long the foam the surf leaves behind lasts on the water, in seconds, while a current carries it:
/// the residual foam of the surf zone, which outlasts a whitecap's. Holman, Brodie and Spore (Coastal
/// Dynamics 2017) saw it go "on the time scale of several wave periods" and took 20 s as the time to
/// follow the nearshore circulation by it. It depends on the breaking, the temperature and what is in the
/// water; this is the round figure.
pub const RESIDUAL_FOAM_SECONDS: f64 = 20.0;

// --- the sea the wind raises ---

/// The wind speed the Shore Protection Manual's relations are in, U_A, from the wind at 10 m
/// above the water: U_A = 0.71 U^1.23 (SPM 1984, the wind-stress factor), both in m/s.
pub fn adjusted_wind(speed: f64) -> f64 {
    0.71 * speed.max(0.0).powf(1.23)
}

/// The fetch-limited growth of the SPM's parametric (JONSWAP-based) model, as numbers of
/// `gF/U_A²`: gH/U_A² = 0.0016 (gF/U_A²)^(1/2) and gT/U_A = 0.2857 (gF/U_A²)^(1/3). SPM 1984
/// equations 3-33 and 3-34; the worked example in the SPM (U_A = 34.5 m/s, fetch 10 km: 1.75 m
/// and 4.4 s; 100 km: 9.4 s) is a test.
const HEIGHT_COEFFICIENT: f64 = 0.0016;
const PERIOD_COEFFICIENT: f64 = 0.2857;

/// The fully developed sea: gH/U_A² = 0.2433 and gT/U_A = 8.134 (SPM 3-36, 3-37). Where the
/// growth meets them is at `gF/U_A²` of about 23,000, the same for both: 0.0016 sqrt(x) = 0.2433
/// gives 23,100 and 0.2857 x^(1/3) = 8.134 gives 23,080.
const FULLY_DEVELOPED_HEIGHT: f64 = 0.2433;
const FULLY_DEVELOPED_PERIOD: f64 = 8.134;

/// A sea of one wind and one fetch: its significant wave height and its peak period.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeaState {
    /// Significant wave height, m.
    pub height: f64,
    /// Period of the waves, s.
    pub period: f64,
}

/// The sea a wind of `speed` m/s at 10 m raises over `fetch_metres` of water, by the SPM (1984)
/// fetch-limited growth relations capped at the fully developed sea, with no duration limit. No
/// wind is no height, and a period of a second so that what is made from it stays finite.
pub fn sea_state(speed: f64, fetch_metres: f64) -> SeaState {
    let adjusted = adjusted_wind(speed);
    if adjusted <= 1e-9 || fetch_metres <= 0.0 {
        return SeaState {
            height: 0.0,
            period: 1.0,
        };
    }
    let scaled_fetch = GRAVITY * fetch_metres / (adjusted * adjusted);
    let height = (HEIGHT_COEFFICIENT * scaled_fetch.sqrt()).min(FULLY_DEVELOPED_HEIGHT);
    let period = (PERIOD_COEFFICIENT * scaled_fetch.cbrt()).min(FULLY_DEVELOPED_PERIOD);
    SeaState {
        height: height * adjusted * adjusted / GRAVITY,
        period: period * adjusted / GRAVITY,
    }
}

/// The root mean square slope of the sea's waves under a wind of `speed` m/s: Cox and Munk's (1954) clean
/// surface, a mean square slope of 0.003 + 5.12e-3 U (their wind at 12.5 m, taken here as at 10 m; their scatter
/// is about 0.004). What of the waves faces a light low over the sea, as a lighthouse's beam is
/// (`landmarks/lamp.rs`).
pub fn sea_slope(speed: f64) -> f64 {
    (0.003 + 5.12e-3 * speed.max(0.0)).sqrt()
}

/// The height of the swell a storm leaves on the Dutch coast on the day it passes, in metres, and its period in
/// seconds: by eye, within the one to two metres of the swell the days after a north-westerly storm bring, which
/// has crossed the North Sea from the storm and is longer than the wind's sea of a calm day.
pub const STORM_SWELL: SeaState = SeaState {
    height: 1.5,
    period: 8.0,
};

/// How many days the storm's swell takes to fall to half its height: by eye, between how fast it falls in the
/// North Sea as the storm's low moves away (over about 12 hours, Bell et al. 2017) and how long swell keeps its
/// energy over the open ocean (days, Ardhuin et al. 2009), as the southern North Sea is shallow and its bed takes
/// it. So the storm's swell is a metre and a half the day it passes, 0.4 m two days on and gone by a week.
pub const STORM_SWELL_HALVES_IN_DAYS: f64 = 1.0;

/// The swell a storm `days_since_storm` ago leaves: none on a map that does not say, and none from a week.
pub fn storm_swell(days_since_storm: Option<u32>) -> SeaState {
    let none = SeaState {
        height: 0.0,
        period: STORM_SWELL.period,
    };
    match days_since_storm {
        Some(days) if days < 7 => SeaState {
            height: STORM_SWELL.height * 0.5_f64.powf(f64::from(days) / STORM_SWELL_HALVES_IN_DAYS),
            ..STORM_SWELL
        },
        _ => none,
    }
}

/// The sea of the wind's waves `wind` and a swell `swell` together, as one: their energies added, so the
/// heights as the root of the sum of their squares, and the period of each weighed by its energy. The drawing
/// has one sea, which goes the wind's way.
pub fn with_swell(wind: SeaState, swell: SeaState) -> SeaState {
    let (wind_energy, swell_energy) = (wind.height * wind.height, swell.height * swell.height);
    let energy = wind_energy + swell_energy;
    if energy <= 0.0 {
        return wind;
    }
    SeaState {
        height: energy.sqrt(),
        period: (wind_energy * wind.period + swell_energy * swell.period) / energy,
    }
}

/// How far over open water a wind from each point of the compass has blown before it reaches the
/// Dutch coast, in metres, the fetch the sea of the map is raised over: eight points from north,
/// clockwise. These are my reading of the North Sea's shape, not computed from a chart (the SPM
/// wants radial fetches averaged over an arc; this is one number a direction):
///
/// - north: the open North Sea, about 600 km to the Norwegian Sea and Shetland;
/// - north east: some 300 km, to the German Bight and Jutland;
/// - east, south east: land, a few hundred metres is all the sea the map has to raise a wave over;
/// - south: the Southern Bight, which the Strait of Dover closes at about 100 km;
/// - south west: about 150 km, to the Kent coast and the Thames estuary;
/// - west: about 190 km, to the coast of East Anglia;
/// - north west: about 450 km, to Scotland's east coast.
///
/// A wind is strong enough to need more than 200 km to be fully developed only above 8 m/s, so
/// these numbers matter for the strong winds.
const COMPASS_FETCH_METRES: [f64; 8] = [
    600_000.0, 300_000.0, 300.0, 300.0, 100_000.0, 150_000.0, 190_000.0, 450_000.0,
];

/// The fetch of the sea for a wind from `from_degrees`: between the compass points' own, evenly
/// in the logarithm of the fetch, so the wind turning turns the sea gradually and a wind between
/// the sea and the land has a fetch between theirs.
pub fn sea_fetch(from_degrees: f64) -> f64 {
    let position = from_degrees.rem_euclid(360.0) / 45.0;
    let first = position.floor() as usize % 8;
    let second = (first + 1) % 8;
    let along = position - position.floor();
    let low = COMPASS_FETCH_METRES[first].ln();
    let high = COMPASS_FETCH_METRES[second].ln();
    (low + (high - low) * along).exp()
}

/// The direction something that comes from `degrees` of the compass (clockwise from north) goes
/// in, as east and north components of a unit vector.
pub fn towards(from_degrees: f64) -> [f64; 2] {
    let radians = from_degrees.to_radians();
    [-radians.sin(), -radians.cos()]
}

// --- waves in water of a depth ---

/// The wavelength of a wave of `period` seconds on deep water: g T² / 2π. About 1.56 T².
pub fn deep_wavelength(period: f64) -> f64 {
    GRAVITY * period * period / (2.0 * PI)
}

/// The wavelength of a wave of `period` seconds where the water is `depth` metres deep, by
/// Eckart's explicit form of the dispersion relation: L = L0 sqrt(tanh(2 pi d / L0)). It is
/// within 6 per cent of the exact relation at every depth (its error peaks at 5 per cent a little
/// shallower than half a deep wavelength), and exact at both ends: L0 in deep water and
/// T sqrt(g d) in shallow.
pub fn wavelength(depth: f64, period: f64) -> f64 {
    let deep = deep_wavelength(period);
    deep * (2.0 * PI * depth.max(0.0) / deep).tanh().sqrt()
}

/// How fast the crests of a wave of `period` seconds go in water `depth` metres deep, in m/s.
pub fn speed(depth: f64, period: f64) -> f64 {
    wavelength(depth, period) / period
}

/// How much of the wave's speed its energy goes at, n = (1 + 2kd / sinh 2kd) / 2: one half
/// in deep water, one in shallow.
fn group_fraction(depth: f64, period: f64) -> f64 {
    let wave_number = 2.0 * PI / wavelength(depth, period);
    let kd2 = 2.0 * wave_number * depth;
    if kd2 < 1e-9 {
        return 1.0;
    }
    0.5 * (1.0 + kd2 / kd2.sinh())
}

/// How much higher a wave of `period` seconds is in water `depth` metres deep than in deep
/// water, since the same energy goes through less depth: Green's law with the group speed in its
/// full form, K_s = sqrt(c_g0 / c_g), with c_g0 = g T / 4 pi.
pub fn shoaling_coefficient(depth: f64, period: f64) -> f64 {
    let deep_group = GRAVITY * period / (4.0 * PI);
    let here = group_fraction(depth, period) * speed(depth, period);
    (deep_group / here).sqrt()
}

/// The height of a wave that was `deep_height` metres high in deep water, in water `depth` metres
/// deep, after the shelter of the land upwind (`reached`: the share of the height that gets to the
/// place, `shelter.rs`; 1 in the open) and the shoaling: before it breaks. Not limited by the
/// depth: that is `breaking_depth`.
pub fn wave_height(depth: f64, deep_height: f64, period: f64, reached: f64) -> f64 {
    deep_height * reached * shoaling_coefficient(depth, period)
}

/// The depth at which such a wave breaks, in metres: where its height is `BREAKER_INDEX` of the
/// depth, which is the floor of the bed when it is broken there already (`bed_floor`, the deepest
/// water of the beach: **the real depth, never a constant of the sea**). Found by halving: the
/// height over the depth only grows as the water gets shallower.
pub fn breaking_depth(deep_height: f64, period: f64, reached: f64, bed_floor: f64) -> f64 {
    let broken =
        |depth: f64| wave_height(depth, deep_height, period, reached) >= BREAKER_INDEX * depth;
    if broken(bed_floor) {
        return bed_floor;
    }
    let (mut shallow, mut deep) = (1e-4, bed_floor);
    if !broken(shallow) {
        return 0.0;
    }
    for _ in 0..60 {
        let middle = 0.5 * (shallow + deep);
        if broken(middle) {
            shallow = middle;
        } else {
            deep = middle;
        }
    }
    0.5 * (shallow + deep)
}

/// How long a wave of `period` seconds takes to get from where the water is `depth` metres deep
/// to the shore, in seconds, up a beach that rises with a slope of 1 (a metre of depth in a metre
/// of ground): the integral of dd over the speed. On a beach of slope `m` it is this over `m`
/// (`Beach::travel_time`), which is what turns a depth into where in its cycle a wave is.
///
/// It is made by Simpson's rule in the variable u = sqrt(d / depth), in which the speed's own
/// square root goes away: the integrand is smooth to the shore.
pub fn travel_time_per_slope(depth: f64, period: f64) -> f64 {
    if depth <= 0.0 {
        return 0.0;
    }
    // dd = 2 depth u du, and the speed is sqrt(g depth u²) in shallow water: the integrand is finite at u = 0
    let integrand = |u: f64| {
        if u < 1e-6 {
            return 2.0 * (depth / GRAVITY).sqrt();
        }
        2.0 * depth * u / speed(depth * u * u, period)
    };
    let steps = 200;
    let width = 1.0 / f64::from(steps);
    let mut sum = integrand(0.0) + integrand(1.0);
    for step in 1..steps {
        let weight = if step % 2 == 1 { 4.0 } else { 2.0 };
        sum += weight * integrand(width * f64::from(step));
    }
    sum * width / 3.0
}

/// A table of something of a wave at `steps + 1` depths from the shore to `TABLE_DEPTH_METRES`,
/// evenly spaced in sqrt(depth), for a shader to read by interpolation.
fn depth_table(steps: usize, value: impl Fn(f64) -> f64) -> Vec<f64> {
    (0..=steps)
        .map(|step| {
            let u = step as f64 / steps as f64;
            value(TABLE_DEPTH_METRES * u * u)
        })
        .collect()
}

/// The travel time of waves of `period` at the depths of the table, up the generator's beach: the phase of a
/// wave of the surf is made from it and the depth alone.
pub fn travel_time_table(steps: usize, period: f64) -> Vec<f64> {
    depth_table(steps, |depth| GENERATORS_BEACH.travel_time(depth, period))
}

/// The wavelength at the same depths.
pub fn wavelength_table(steps: usize, period: f64) -> Vec<f64> {
    depth_table(steps, |depth| wavelength(depth, period))
}

/// The shoaling coefficient at the same depths; at the shore, where it is without end, that of
/// the last depth before it (a wave there is broken and is the depth's).
pub fn shoaling_table(steps: usize, period: f64) -> Vec<f64> {
    let mut table = depth_table(steps, |depth| shoaling_coefficient(depth.max(1e-4), period));
    table[0] = table[1];
    table
}

/// How many crests there are on the way from where a wave breaks to the shore, which is how many
/// surf lines show: the time the wave takes from the breaking depth to the shore over its period
/// (every crest inside the surf zone is broken, so this is the width of the zone over the local
/// wavelength, integrated). For the wave of the significant height; `relative_height` makes some
/// crests break earlier and some later than that.
pub fn surf_crests(deep_height: f64, period: f64, reached: f64, beach: Beach) -> f64 {
    let depth = breaking_depth(deep_height, period, reached, beach.floor);
    beach.travel_time(depth, period) / period
}

/// How far from the shore a wave breaks, in metres along the beach; a wave that breaks at the
/// floor breaks at the floor's foot, and the flat bed beyond it is surf as well.
pub fn breaking_distance(deep_height: f64, period: f64, reached: f64, beach: Beach) -> f64 {
    beach.distance(breaking_depth(deep_height, period, reached, beach.floor))
}

// --- a wind sea is not a regular train ---

/// How many waves the highest one is picked out of: the biggest of about a thousand waves, a
/// storm's worth, which is the most the crest-by-crest heights reach.
pub const WAVES_IN_A_STORM: f64 = 1000.0;

/// The height of a wave relative to the significant height, from a number `uniform` between 0
/// and 1 that belongs to that wave. The heights of a wind sea are Rayleigh distributed (Longuet-
/// Higgins 1952): the chance of a wave being higher than H is exp(-2 (H / Hs)²) with Hs the
/// significant height (the mean of the highest third), so H / Hs = sqrt(-ln(u) / 2). The highest is
/// kept at that of a thousand waves (1.86), since an unbounded tail would break a wave of 5 Hs.
/// The shader makes the same number itself, per crest, on the graphics card; this is the reference the
/// tests hold the formula and its figures to.
#[cfg(test)]
fn relative_height(uniform: f64) -> f64 {
    let least = 1.0 / WAVES_IN_A_STORM;
    (-0.5 * uniform.clamp(least, 1.0).ln()).sqrt()
}

/// The directional spread of a wind sea at its peak: the cos^2s(theta / 2) distribution with
/// s = 10, which Mitsuyasu et al. (1975) found for wind waves at the peak frequency and Goda
/// (2010, *Random Seas and Design of Maritime Structures*) recommends for wind waves (swell:
/// 25 and more). Its standard deviation is sqrt(2 / s) radians for large s: 0.447 rad, 25.6 degrees.
pub const DIRECTION_SPREAD_S: f64 = 10.0;

pub fn directional_spread_radians() -> f64 {
    (2.0 / DIRECTION_SPREAD_S).sqrt()
}

/// How far along a crest the heights of its waves are still alike, in metres: a crest is a few
/// directions' waves added together, and two points a distance y along it see them out of step by
/// k y sin(theta). With the directions spread by sigma the correlation along the crest is
/// exp(-(k y sigma)² / 2), which has fallen to e^-1/2 by y = 1 / (k sigma) = L / (2 pi sigma).
/// Snell's law keeps sin(theta) / c constant along a ray, so as the water shallows the spread narrows
/// as the speed c does while the wavenumber k grows as 1 / c: the product k sigma stays what it was in
/// deep water, and the length is that of the **deep water wavelength** whatever the depth, a number
/// of metres for a sea and not for a depth. A stretch of crest that breaks together is twice this long.
pub fn crest_stretch(period: f64) -> f64 {
    2.0 * deep_wavelength(period) / (2.0 * PI * directional_spread_radians())
}

/// What the sea of one wind does to a beach, for a report (`--timings` of a picture): the figures
/// the README quotes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surf {
    /// The sea the wind raises on its coast fetch.
    pub sea: SeaState,
    /// The depth the wave breaks at, in metres, and how far from the shore that is along the beach.
    pub breaking_depth: f64,
    pub breaking_distance: f64,
    /// How many crests there are between there and the shore.
    pub crests: f64,
}

/// The surf of a beach that is open to the sea (nothing upwind of it shelters it) under a wind of
/// `speed` m/s from `from_degrees`.
pub fn surf(speed: f64, from_degrees: f64, beach: Beach) -> Surf {
    let sea = sea_state(speed, sea_fetch(from_degrees));
    Surf {
        sea,
        breaking_depth: breaking_depth(sea.height, sea.period, 1.0, beach.floor),
        breaking_distance: breaking_distance(sea.height, sea.period, 1.0, beach),
        crests: surf_crests(sea.height, sea.period, 1.0, beach),
    }
}

// --- ripples ---

/// The wind speed below which there are no ripples, m/s at 10 m: a water under a lighter wind is
/// glassy. The threshold of the wind's making waves on clean water is some 1 m/s, which varies with
/// what is measured (Kahma and Donelan 1988 quote about 1.3 m/s at 10 m from theory and take their own
/// from the surface's slope, and a shear-flow instability calculation gives 0.9 m/s at 30 cm); the
/// Beaufort scale's force 1, "ripples", begins at 0.3. I take 1.0, and the ripples come in over
/// `ONSET_WIDTH_METRES_PER_SECOND` more.
pub const ONSET_METRES_PER_SECOND: f64 = 1.0;
pub const ONSET_WIDTH_METRES_PER_SECOND: f64 = 1.0;

/// The height of the wind's waves at which the water is covered by their marks, as far as the
/// look goes: five centimetres. A look's choice, not physics: the marks' density is the sea's
/// height over this, up to all of the water.
pub const RIPPLE_FULL_HEIGHT_METRES: f64 = 0.05;

/// The fetch that the ripples of a water are measured over, at most, in metres: how far the shader
/// looks upwind for a bank (a chunk of the map's field is 128 m). Ripples ride on whatever waves
/// there are, so this is the fetch of a lake or of a sea alike; the swell of the sea is its own.
pub const RIPPLE_REACH_METRES: f64 = 128.0;

/// How much the wind's ripples are there, from 0 (none: the water is glassy) to 1, by the wind's
/// speed alone.
pub fn ripple_onset(speed: f64) -> f64 {
    let along = ((speed - ONSET_METRES_PER_SECOND) / ONSET_WIDTH_METRES_PER_SECOND).clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}

/// The wavelength of a wave of `period` seconds on deep water with surface tension, by Newton's
/// method on w² = g k + (sigma / rho) k³: gravity alone below a few centimetres' wavelength is wrong.
pub fn capillary_gravity_wavelength(period: f64) -> f64 {
    let angular = 2.0 * PI / period;
    let mut wave_number = angular * angular / GRAVITY;
    for _ in 0..50 {
        let tension = SURFACE_TENSION / WATER_DENSITY;
        let value = GRAVITY * wave_number + tension * wave_number.powi(3) - angular * angular;
        let slope = GRAVITY + 3.0 * tension * wave_number * wave_number;
        wave_number -= value / slope;
    }
    2.0 * PI / wave_number
}

/// How fast a wave of the given wavelength (metres) goes on deep water with surface tension, in m/s:
/// c² = (g / k) (1 + sigma k² / (rho g)). Gravity gives the first term and tension the second;
/// the two are equal at 1.7 cm, where the speed is least.
pub fn ripple_phase_speed(wavelength: f64) -> f64 {
    let wave_number = 2.0 * PI / wavelength;
    let tension = SURFACE_TENSION * wave_number * wave_number / (WATER_DENSITY * GRAVITY);
    (GRAVITY / wave_number * (1.0 + tension)).sqrt()
}

/// How fast a group of ripples goes, which is how fast a mark made of a few of them goes, in m/s:
/// the phase speed times (1 + 3B) / (2 (1 + B)), B being the tension's share, one half of it for
/// gravity ripples.
pub fn ripple_group_speed(wavelength: f64) -> f64 {
    let wave_number = 2.0 * PI / wavelength;
    let tension = SURFACE_TENSION * wave_number * wave_number / (WATER_DENSITY * GRAVITY);
    ripple_phase_speed(wavelength) * (1.0 + 3.0 * tension) / (2.0 * (1.0 + tension))
}

/// The ripples a wind raises over a fetch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ripples {
    /// The wind sea's height here, m.
    pub height: f64,
    /// Their wavelength, m, and how fast their marks go through the water, m/s.
    pub wavelength: f64,
    pub group_speed: f64,
    /// How much of the water has marks, 0 to 1: nothing under the onset speed and nothing where
    /// the fetch is too short to raise a wave.
    pub cover: f64,
}

/// The ripples of a wind of `speed` m/s over `fetch_metres` of water: the SPM's wind sea at that
/// fetch, its wavelength by the capillary-gravity dispersion, and how much of the water it covers.
pub fn ripples(speed: f64, fetch_metres: f64) -> Ripples {
    let sea = sea_state(speed, fetch_metres);
    let wavelength = capillary_gravity_wavelength(sea.period);
    Ripples {
        height: sea.height,
        wavelength,
        group_speed: ripple_group_speed(wavelength),
        cover: ripple_onset(speed) * (sea.height / RIPPLE_FULL_HEIGHT_METRES).clamp(0.0, 1.0),
    }
}

/// `steps + 1` ripples at fetches evenly spaced in the logarithm from a metre to
/// `RIPPLE_REACH_METRES`, for a shader to read by interpolation; where a fetch is shorter than a
/// metre it has the first's.
pub fn ripple_table(speed: f64, steps: usize) -> Vec<Ripples> {
    (0..=steps)
        .map(|step| {
            let fetch = RIPPLE_REACH_METRES.powf(step as f64 / steps as f64);
            ripples(speed, fetch)
        })
        .collect()
}

// --- marks on moving water ---

/// The current, in m/s, at which the marks of a water follow it whatever the wind does: at less the
/// wind's drift has more and more of its say. Chosen: a tenth of a metre a second is a creep that
/// one reads as still (a river is 0.25 and more).
pub const FLOW_FOLLOWED_AT_METRES_PER_SECOND: f64 = 0.1;

/// How fast the marks of a water go, east and north, in m/s, from the water's `flow`, the speed
/// `wave` the ripples go through the water at (their group velocity, along the wind) and the
/// surface current the wind drives, `wind_current`.
///
/// The sum of the three is what the physics says. But a river that has marks going up it reads as
/// running the wrong way, which is what was seen: so as the current grows the part of the wind's
/// drift (the wave's and the surface current's together) that goes against the current is taken
/// out, smoothly, from nothing at a still water to all of it at
/// `FLOW_FOLLOWED_AT_METRES_PER_SECOND`. The wind still carries the marks across and along the
/// current. Where the current is stronger than the wind's drift the sum goes with it anyway; the
/// rule is for the rest, a slow river under a strong wind.
///
/// This is the rule as numbers, to test; the shader has it again in WGSL (`mark_velocity` in
/// `water.wgsl`) with the same constant. The two are kept equal by reading, not by a test.
#[cfg(test)]
pub fn mark_velocity(flow: [f64; 2], wave: [f64; 2], wind_current: [f64; 2]) -> [f64; 2] {
    let drift = [wave[0] + wind_current[0], wave[1] + wind_current[1]];
    let speed = flow[0].hypot(flow[1]);
    if speed < 1e-9 {
        return drift;
    }
    let along = [flow[0] / speed, flow[1] / speed];
    let against = (drift[0] * along[0] + drift[1] * along[1]).min(0.0);
    let follows = (speed / FLOW_FOLLOWED_AT_METRES_PER_SECOND).clamp(0.0, 1.0);
    let follows = follows * follows * (3.0 - 2.0 * follows);
    [
        flow[0] + drift[0] - follows * against * along[0],
        flow[1] + drift[1] - follows * against * along[1],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exact dispersion relation, w² = g k tanh(k d), for a period and a depth, by Newton's
    /// method on the wave number.
    fn exact_wavelength(depth: f64, period: f64) -> f64 {
        let angular = 2.0 * PI / period;
        let mut wave_number = angular * angular / GRAVITY;
        for _ in 0..100 {
            let value = GRAVITY * wave_number * (wave_number * depth).tanh() - angular * angular;
            let slope = GRAVITY * (wave_number * depth).tanh()
                + GRAVITY * wave_number * depth / (wave_number * depth).cosh().powi(2);
            wave_number -= value / slope;
        }
        2.0 * PI / wave_number
    }

    /// The wind at 10 m that has the given adjusted wind speed.
    fn wind_with_adjusted(adjusted: f64) -> f64 {
        (adjusted / 0.71).powf(1.0 / 1.23)
    }

    #[test]
    fn the_spm_worked_example_comes_out_as_the_manual_has_it() {
        // SPM 1984 chapter 3, example 4: U_A = 34.5 m/s, 3 hours of wind. Fetch 10 km: Hmo 1.75 m and
        // Tp 4.4 s; fetch 100 km: Tp 9.4 s. (The manual's numbers, read off its page as printed.)
        let wind = wind_with_adjusted(34.5);
        assert!((adjusted_wind(wind) - 34.5).abs() < 1e-9);
        let short = sea_state(wind, 10_000.0);
        assert!((short.height - 1.75).abs() < 0.02, "{}", short.height);
        assert!((short.period - 4.4).abs() < 0.05, "{}", short.period);
        let long = sea_state(wind, 100_000.0);
        assert!((long.period - 9.4).abs() < 0.1, "{}", long.period);
    }

    #[test]
    fn the_growth_meets_the_fully_developed_sea_where_both_say_it_does() {
        // 0.0016 sqrt(x) = 0.2433 and 0.2857 x^(1/3) = 8.134 are the same x, 23,100
        let by_height = (FULLY_DEVELOPED_HEIGHT / HEIGHT_COEFFICIENT).powi(2);
        let by_period = (FULLY_DEVELOPED_PERIOD / PERIOD_COEFFICIENT).powi(3);
        assert!(
            (by_height / by_period - 1.0).abs() < 0.01,
            "{by_height} {by_period}"
        );
        // and past it a longer fetch adds nothing
        let wind = 8.0;
        let enough = sea_state(wind, 1.0e6);
        let more = sea_state(wind, 1.0e7);
        assert_eq!(enough, more);
        let adjusted = adjusted_wind(wind);
        assert!(
            (enough.height - FULLY_DEVELOPED_HEIGHT * adjusted * adjusted / GRAVITY).abs() < 1e-9
        );
    }

    #[test]
    fn the_rough_figures_of_a_wind_sea_come_out() {
        // 4 m/s over a big fetch: a few decimetres and about three seconds
        let calm = sea_state(4.0, 190_000.0);
        assert!((calm.height - 0.38).abs() < 0.02, "{}", calm.height);
        assert!((calm.period - 3.2).abs() < 0.2, "{}", calm.period);
        // 10 m/s over 100 km: roughly 2 m and 6 to 7 s
        let fresh = sea_state(10.0, 100_000.0);
        assert!(fresh.height > 1.8 && fresh.height < 2.1, "{}", fresh.height);
        assert!(fresh.period > 6.3 && fresh.period < 6.9, "{}", fresh.period);
        // a lake of 128 m in the same 4 m/s: two centimetres and half a second
        let lake = sea_state(4.0, 128.0);
        assert!((lake.height - 0.0225).abs() < 0.003, "{}", lake.height);
        assert!((lake.period - 0.5).abs() < 0.05, "{}", lake.period);
    }

    #[test]
    fn more_wind_and_more_fetch_make_a_higher_longer_sea_and_none_makes_none() {
        for fetch in [10.0, 1_000.0, 100_000.0] {
            let calm = sea_state(0.0, fetch);
            assert_eq!(calm.height, 0.0);
            assert!(calm.period.is_finite() && calm.period > 0.0);
            let mut last = sea_state(1.0, fetch);
            for wind in [2.0, 4.0, 8.0, 12.0, 17.0] {
                let now = sea_state(wind, fetch);
                assert!(now.height > last.height && now.period > last.period);
                last = now;
            }
        }
        let mut last = 0.0;
        for fetch in [1.0, 10.0, 100.0, 1_000.0, 1.0e4, 1.0e5] {
            let height = sea_state(10.0, fetch).height;
            assert!(height > last);
            last = height;
        }
    }

    #[test]
    fn the_sea_of_the_coast_has_the_fetch_of_its_compass_point_and_between_them_the_mean_of_the_logs(
    ) {
        assert!((sea_fetch(0.0) - 600_000.0).abs() < 1.0);
        assert!((sea_fetch(225.0) - 150_000.0).abs() < 1.0);
        assert!((sea_fetch(270.0) - 190_000.0).abs() < 1.0);
        assert!((sea_fetch(90.0) - 300.0).abs() < 1e-6, "off the land");
        assert!((sea_fetch(360.0) - sea_fetch(0.0)).abs() < 1e-6);
        let between = sea_fetch(247.5);
        assert!((between - (150_000.0f64 * 190_000.0).sqrt()).abs() < 1.0);
        // the wind from the land makes no sea worth the name, from the open sea the most there is
        assert!(sea_fetch(90.0) < 1_000.0 && sea_fetch(0.0) > 100_000.0);
    }

    #[test]
    fn the_deep_water_wavelength_of_a_five_second_wave_is_the_textbook_39_metres() {
        assert!((deep_wavelength(5.0) - 1.56 * 25.0).abs() < 0.2);
        assert!((deep_wavelength(5.0) - 39.03).abs() < 0.01);
        assert!((deep_wavelength(10.0) - 156.1).abs() < 0.1);
    }

    #[test]
    fn a_wave_in_shallow_water_goes_at_the_square_root_of_g_d() {
        for depth in [0.02f64, 0.1, 0.3] {
            let shallow = GRAVITY.sqrt() * depth.sqrt();
            let found = speed(depth, 5.0);
            assert!(
                (found / shallow - 1.0).abs() < 0.03,
                "{depth} m: {found} against {shallow}"
            );
        }
        // the wavelength there is T sqrt(g d)
        assert!((wavelength(0.1, 5.0) - 5.0 * (GRAVITY * 0.1).sqrt()).abs() < 0.15);
    }

    #[test]
    fn eckarts_wavelength_is_within_six_per_cent_of_the_exact_relation_at_every_depth_and_period() {
        for period in [1.0, 3.2, 5.0, 8.0] {
            for depth in [0.05, 0.2, 0.5, 1.0, 2.5, 6.0, 20.0, 100.0] {
                let eckart = wavelength(depth, period);
                let exact = exact_wavelength(depth, period);
                assert!(
                    (eckart / exact - 1.0).abs() < 0.06,
                    "{period} s, {depth} m: {eckart} against {exact}"
                );
            }
        }
        assert!((wavelength(2.5, 5.0) - 24.1).abs() < 0.5);
        assert!((wavelength(1.0, 5.0) - 15.6).abs() < 0.5);
    }

    #[test]
    fn a_wave_gets_slower_and_shorter_as_the_water_gets_shallower() {
        let depths = [2.5, 2.0, 1.5, 1.0, 0.5, 0.2, 0.05];
        for period in [1.0, 3.2, 8.0] {
            for pair in depths.windows(2) {
                assert!(speed(pair[1], period) < speed(pair[0], period));
                assert!(wavelength(pair[1], period) < wavelength(pair[0], period));
            }
        }
    }

    #[test]
    fn a_wave_grows_as_it_shoals_from_the_height_it_has_in_deep_water() {
        // deep water: no change at all
        assert!((shoaling_coefficient(1000.0, 5.0) - 1.0).abs() < 1e-9);
        // a wave first gets a little lower, to 0.91 of its deep height where the depth is about
        // a sixth of the deep wavelength, as the textbook curve does, and then rises
        let lowest = (1..400)
            .map(|step| shoaling_coefficient(f64::from(step) * 0.1, 5.0))
            .fold(f64::MAX, f64::min);
        assert!(lowest > 0.88 && lowest < 0.95, "{lowest}");
        let depths = [2.0, 1.5, 1.0, 0.5, 0.2];
        for pair in depths.windows(2) {
            assert!(shoaling_coefficient(pair[1], 5.0) > shoaling_coefficient(pair[0], 5.0));
        }
        // in shallow water the height goes as the depth to the minus a quarter: Green's law
        let ratio = shoaling_coefficient(0.04, 5.0) / shoaling_coefficient(0.16, 5.0);
        assert!((ratio - 2.0f64.sqrt()).abs() < 0.08, "{ratio}");
        // the height it comes to is the deep one times what the land upwind lets through and the shoaling
        let height = wave_height(1.0, 0.4, 5.0, 0.5);
        assert!((height - 0.4 * 0.5 * shoaling_coefficient(1.0, 5.0)).abs() < 1e-12);
    }

    #[test]
    fn the_breaking_depth_is_where_the_height_is_78_per_cent_of_the_depth() {
        let (height, period) = (0.38, 3.2);
        let depth = breaking_depth(height, period, 1.0, SEA_FLOOR_METRES);
        assert!(depth > 0.0 && depth < SEA_FLOOR_METRES);
        assert!((wave_height(depth, height, period, 1.0) / depth - BREAKER_INDEX).abs() < 1e-6);
        // deeper than that it does not break, shallower it does
        assert!(wave_height(depth * 1.2, height, period, 1.0) < BREAKER_INDEX * depth * 1.2);
        assert!(wave_height(depth * 0.8, height, period, 1.0) > BREAKER_INDEX * depth * 0.8);
        // the textbook case: a one metre wave breaks in 1.28 m of water
        assert!((1.0 / BREAKER_INDEX - 1.282).abs() < 0.001);
    }

    #[test]
    fn a_bigger_wave_breaks_farther_out_and_only_the_floor_of_the_bed_stops_it() {
        let mut last = 0.0;
        for height in [0.05, 0.1, 0.2, 0.4, 0.8, 1.2] {
            let depth = breaking_depth(height, 4.0, 1.0, SEA_FLOOR_METRES);
            assert!(depth >= last, "{height} m: {depth}");
            last = depth;
        }
        // a wave too high for a shelf breaks on it, and the same wave on a deeper bed breaks deeper:
        // nothing here knows a floor of 2.5 m but the bed it is given
        assert_eq!(
            breaking_depth(3.0, 8.0, 1.0, SEA_FLOOR_METRES),
            SEA_FLOOR_METRES
        );
        assert!(breaking_depth(3.0, 8.0, 1.0, 6.0) > 3.5);
        assert!(breaking_depth(3.0, 8.0, 1.0, 6.0) < 6.0);
        assert_eq!(
            breaking_depth(3.0, 8.0, 1.0, 12.0),
            breaking_depth(3.0, 8.0, 1.0, 6.0)
        );
        // a wave that does not get in has no breaker, however high it was
        assert_eq!(breaking_depth(3.0, 8.0, 0.0, SEA_FLOOR_METRES), 0.0);
        // the distance is along the beach
        let depth = breaking_depth(0.38, 3.2, 1.0, SEA_FLOOR_METRES);
        assert!(
            (breaking_distance(0.38, 3.2, 1.0, GENERATORS_BEACH) - depth / BED_SLOPE).abs() < 1e-12
        );
    }

    /// A beach of one slope: its knee is its floor.
    fn one_slope(slope: f64, floor: f64) -> Beach {
        Beach {
            slope,
            knee: floor,
            outer_slope: slope,
            floor,
        }
    }

    #[test]
    fn the_travel_time_to_the_shore_is_the_integral_of_one_over_the_speed_and_the_slope() {
        // in water so shallow that its speed is sqrt(g d), the time up a slope m is 2 sqrt(d / g) / m
        let depth = 0.04;
        let shallow = 2.0 * (depth / GRAVITY).sqrt() / BED_SLOPE;
        let time = GENERATORS_BEACH.travel_time(depth, 5.0);
        assert!(
            (time / shallow - 1.0).abs() < 0.03,
            "{time} against {shallow}"
        );
        assert_eq!(GENERATORS_BEACH.travel_time(0.0, 5.0), 0.0);
        // it grows with the depth up to the floor and no more: a flat bed has no way to the shore in it
        let mut last = 0.0;
        for step in 1..=25 {
            let time = GENERATORS_BEACH.travel_time(f64::from(step) * 0.1, 5.0);
            assert!(time > last);
            last = time;
        }
        assert_eq!(GENERATORS_BEACH.travel_time(9.0, 5.0), last);
        // from the generator's floor a 5 s wave takes about 62 s to the shore, in shallow water (c = sqrt(g d)):
        // 2 sqrt(1.5 / g) / 0.02 = 39 s up the 75 m of the face and (2 sqrt(2.5 / g) - 2 sqrt(1.5 / g)) / 0.01 = 23 s
        // up the 100 m beyond it
        assert!(last > 58.0 && last < 66.0, "{last}");
        // it is the sum of the two stretches: the face's own time and the outer stretch's, each by its slope
        let at_knee = travel_time_per_slope(BED_KNEE_METRES, 5.0) / BED_SLOPE;
        assert!((GENERATORS_BEACH.travel_time(BED_KNEE_METRES, 5.0) - at_knee).abs() < 1e-9);
        let outer = (travel_time_per_slope(SEA_FLOOR_METRES, 5.0)
            - travel_time_per_slope(BED_KNEE_METRES, 5.0))
            / OUTER_BED_SLOPE;
        assert!((last - at_knee - outer).abs() < 1e-9);
        // a gentler beach takes the wave longer, in proportion: one slope of 1 in 100 takes twice 1 in 50
        let ratio =
            one_slope(0.01, 2.0).travel_time(2.0, 5.0) / one_slope(0.02, 2.0).travel_time(2.0, 5.0);
        assert!((ratio - 2.0).abs() < 1e-9, "{ratio}");
        // the distance to the shore is the profile's own: 75 m to 1.5 m, 175 m to 2.5 m, no farther below that
        assert!((GENERATORS_BEACH.distance(1.5) - 75.0).abs() < 1e-9);
        for metres in [0.0, 10.0, 75.0, 120.0, 175.0] {
            assert!(
                (GENERATORS_BEACH.distance(GENERATORS_BEACH.depth(metres)) - metres).abs() < 1e-9
            );
        }
        assert_eq!(GENERATORS_BEACH.depth(1000.0), SEA_FLOOR_METRES);
        assert!((GENERATORS_BEACH.distance(2.5) - 175.0).abs() < 1e-9);
        assert_eq!(GENERATORS_BEACH.distance(7.0), 175.0);
    }

    #[test]
    fn the_tables_are_the_functions_at_depths_evenly_spaced_in_the_square_root() {
        let period = 4.3;
        let table = travel_time_table(64, period);
        assert_eq!(table.len(), 65);
        assert_eq!(table[0], 0.0);
        for step in [1usize, 16, 33, 64] {
            let u = step as f64 / 64.0;
            assert!(
                (table[step] - GENERATORS_BEACH.travel_time(TABLE_DEPTH_METRES * u * u, period))
                    .abs()
                    < 1e-9
            );
        }
        let lengths = wavelength_table(64, period);
        assert!((lengths[64] - wavelength(TABLE_DEPTH_METRES, period)).abs() < 1e-9);
        assert!(lengths[0] < 0.01);
        let heights = shoaling_table(64, period);
        assert!((heights[64] - shoaling_coefficient(TABLE_DEPTH_METRES, period)).abs() < 1e-9);
        assert!(heights
            .iter()
            .all(|value| value.is_finite() && *value > 0.0));
        assert_eq!(heights[0], heights[1]);
    }

    /// The textbook case the hand figures below are for: one slope of 1 in 50, to 6 m. (It is not the generator's
    /// bed any more: that has two slopes, `GENERATORS_BEACH`.)
    const BEACH_1_IN_50: Beach = Beach {
        slope: 0.02,
        knee: 6.0,
        outer_slope: 0.02,
        floor: 6.0,
    };

    fn crests_from_the_south_west(speed: f64, beach: Beach) -> (SeaState, f64, f64) {
        let surf = surf(speed, 225.0, beach);
        (surf.sea, surf.breaking_depth, surf.crests)
    }

    /// How many foam lines the surf zone carries: every crest inside it is broken, so the lines
    /// are the zone's width over the local wavelength. Each figure is also done by hand below.
    #[test]
    fn the_foam_lines_of_a_beach_for_each_wind_from_the_south_west() {
        let mut lines = vec![];
        for (name, beach) in [
            ("1 in 50 to 6 m", BEACH_1_IN_50),
            ("the generator's", GENERATORS_BEACH),
        ] {
            for speed in [0.0, 4.0, 6.0, 8.0, 12.0] {
                let (sea, depth, crests) = crests_from_the_south_west(speed, beach);
                lines.push(format!(
                    "{name} at {speed:>4} m/s: H {:.2} m, T {:.1} s, breaks in {:.2} m, {:.0} m out, {:.1} lines",
                    sea.height,
                    sea.period,
                    depth,
                    beach.distance(depth),
                    crests
                ));
            }
        }
        println!("{}", lines.join("\n"));

        // no wind, no wave, no foam
        assert_eq!(crests_from_the_south_west(0.0, BEACH_1_IN_50).2, 0.0);
        assert_eq!(crests_from_the_south_west(0.0, GENERATORS_BEACH).2, 0.0);

        // by hand, 8 m/s: U_A = 0.71 * 8^1.23 = 9.2 m/s; the fetch of the south west is 150 km, so
        // gF/U_A² = 17,400 and H = 0.0016 sqrt(17,400) U_A²/g = 1.82 m, T = 0.2857 (17,400)^(1/3) U_A/g = 6.9 s.
        // That breaks where H K_s = 0.78 d: a wave that long has grown again in water that shallow, K_s is about
        // 1.08 at 2.5 m, so d = 1.82 * 1.08 / 0.78 = 2.5 m (2.3 with K_s = 1), which on 1 in 50 is 126 m from
        // the shore. In water that shallow c = sqrt(g d), so the time to the shore is 2 sqrt(d / g) / m =
        // 2 * 0.507 / 0.02 = 51 s, which is 7.3 periods: 7 crests, and the wavelength falls from 34 m at the break
        // to 10 m at the shore. This is a beach open to the sea, with nothing taken off for the land upwind
        // (`shelter.rs`) or for the wave's turning as it comes in slantwise. (A rule of thumb
        // of "zone over 20 to 30 m" gives 4 to 5; the wavelength of the lines near the shore is the short one.)
        let (sea, depth, crests) = crests_from_the_south_west(8.0, BEACH_1_IN_50);
        assert!((sea.height - 1.82).abs() < 0.03 && (sea.period - 6.9).abs() < 0.2);
        assert!((depth - 2.52).abs() < 0.05, "{depth}");
        assert!((crests - 7.3).abs() < 0.2, "{crests}");
        // 4 m/s: 0.38 m and 3.2 s break in 0.53 m, 26 m out; 2 sqrt(0.53 / g) / 0.02 = 23 s is 7.2 periods of 3.2 s.
        // The count hardly changes with the wind: the depth it breaks in grows as the height and the
        // height as the period squared, so the root of the depth grows as the period and the period cancels.
        // The number of lines is a property of the beach's slope: about 0.35 / slope, 7 on 1 in 50.
        let (sea, depth, crests) = crests_from_the_south_west(4.0, BEACH_1_IN_50);
        assert!((sea.height - 0.38).abs() < 0.02 && (sea.period - 3.2).abs() < 0.1);
        assert!((depth - 0.53).abs() < 0.03, "{depth}");
        assert!((crests - 7.2).abs() < 0.2, "{crests}");
        // 12 m/s is higher, breaks farther out and has more lines still, and a bigger wind never fewer
        let mut last = 0.0;
        for speed in [2.0, 4.0, 6.0, 8.0, 10.0, 12.0] {
            let (_, _, crests) = crests_from_the_south_west(speed, BEACH_1_IN_50);
            assert!(crests >= last * 0.7, "{speed} m/s: {crests} after {last}");
            last = last.max(crests);
        }
        let (sea, depth, _) = crests_from_the_south_west(12.0, BEACH_1_IN_50);
        assert!(sea.height > 2.5);
        // **nothing breaks in 6 m of water**: the wave of 12 m/s breaks in 4.0 m, two metres short of it
        assert!((depth - 4.03).abs() < 0.1, "{depth}");

        // THE GENERATOR'S BED has two slopes, so its number of lines is not 0.35 / slope for one slope. At 4 m/s
        // the wave (0.38 m, 3.2 s) breaks in 0.53 m, on the face, 26 m out, and the face is all of its surf zone: the
        // count is that of 1 in 50, 7.2 lines. The face is 1.5 m deep and 75 m wide.
        let (_, depth, crests) = crests_from_the_south_west(4.0, GENERATORS_BEACH);
        assert!(depth < BED_KNEE_METRES, "{depth}");
        let one_slope = crests_from_the_south_west(4.0, BEACH_1_IN_50).2;
        assert!(
            (crests - one_slope).abs() < 1e-9,
            "{crests} against {one_slope}"
        );
        // 8 m/s (1.81 m, 6.9 s) would break in 2.52 m, a hair more than the floor's 2.5 m: on an open beach **the
        // whole shelf breaks already**, from the floor's foot 175 m out, and the surf zone is the face's lines and
        // what the 1 in 100 stretch adds: 8.9 lines (the one slope of 1 in 50 has 7.3). Behind a headland, where
        // less of the height gets in, it breaks nearer the shore (`a_sheltered_beach_breaks_nearer_the_shore`).
        let (_, depth, crests) = crests_from_the_south_west(8.0, GENERATORS_BEACH);
        assert_eq!(depth, SEA_FLOOR_METRES);
        assert!((crests - 8.9).abs() < 0.2, "{crests}");
        assert!((GENERATORS_BEACH.distance(depth) - 175.0).abs() < 1.0);
        // 12 m/s (3.0 m, 8.2 s): the wave is higher than the floor allows and **the whole shelf breaks**, from the
        // floor's foot 175 m out as well, and the count is 7.6 lines: fewer than at 8 m/s over the same shelf,
        // because the waves are 8 s ones and longer
        let (sea, depth, crests) = crests_from_the_south_west(12.0, GENERATORS_BEACH);
        assert!(sea.height > 2.5);
        assert_eq!(depth, SEA_FLOOR_METRES);
        assert!((crests - 7.6).abs() < 0.2, "{crests}");
        // a wind from the land has no waves to break at the shore at all
        let off = sea_state(8.0, sea_fetch(90.0));
        assert!(off.height < 0.1, "{}", off.height);
    }

    /// What the shelter map's share does at the shore: a beach that half of the sea's height gets to breaks in
    /// shallower water and nearer the shore than an open one, and one that none gets to does not break at all.
    #[test]
    fn a_sheltered_beach_breaks_nearer_the_shore() {
        let sea = sea_state(8.0, sea_fetch(225.0));
        let open = breaking_distance(sea.height, sea.period, 1.0, GENERATORS_BEACH);
        let half = breaking_distance(sea.height, sea.period, 0.5, GENERATORS_BEACH);
        let none = breaking_distance(sea.height, sea.period, 0.0, GENERATORS_BEACH);
        assert!((open - 175.0).abs() < 1.0, "{open}");
        // half of 1.81 m is 0.9 m, which the shoaling of a 6.9 s wave makes 1.1 m in 1.4 m of water (K_s =
        // sqrt(c_deep / 2 sqrt(g d)) = 1.2), where it breaks: on the face of 1 in 50, 71 m out
        assert!((half - 71.0).abs() < 2.0, "{half}");
        assert_eq!(none, 0.0);
    }

    #[test]
    fn the_heights_of_a_wind_sea_are_rayleigh_distributed_about_the_significant_height() {
        // n waves with uniform draws spread evenly: the mean of the highest third is Hs, the mean is 0.626 Hs
        let count = 100_000;
        let mut heights: Vec<f64> = (0..count)
            .map(|index| relative_height((f64::from(index) + 0.5) / f64::from(count)))
            .collect();
        heights.sort_by(f64::total_cmp);
        let mean = heights.iter().sum::<f64>() / f64::from(count);
        let top_third = &heights[heights.len() * 2 / 3..];
        let highest_third = top_third.iter().sum::<f64>() / top_third.len() as f64;
        assert!((mean - 0.6267).abs() < 0.01, "{mean}");
        assert!((highest_third - 1.0).abs() < 0.02, "{highest_third}");
        // the chance of a wave higher than H is exp(-2 (H / Hs)^2): one in e at H = 0.707 Hs
        let above = heights
            .iter()
            .filter(|height| **height > 0.5f64.sqrt())
            .count();
        assert!((above as f64 / f64::from(count) - (-1.0f64).exp()).abs() < 0.005);
        // the highest of a thousand is 1.86 Hs and never more
        assert!((heights[heights.len() - 1] - 1.858).abs() < 0.01);
        assert_eq!(relative_height(0.0), relative_height(0.001));
        assert_eq!(relative_height(1.0), 0.0);
    }

    #[test]
    fn a_crest_is_a_few_directions_long_and_so_a_stretch_of_it_is_some_metres_for_a_sea() {
        // the spread of cos^20(theta / 2), found by integrating, is the sqrt(2 / s) of the large s
        let steps = 20_000;
        let (mut weight, mut second) = (0.0, 0.0);
        for step in 0..steps {
            let angle = -PI + 2.0 * PI * (f64::from(step) + 0.5) / f64::from(steps);
            let share = (angle / 2.0).cos().powf(2.0 * DIRECTION_SPREAD_S);
            weight += share;
            second += share * angle * angle;
        }
        let measured = (second / weight).sqrt();
        assert!(
            (measured / directional_spread_radians() - 1.0).abs() < 0.06,
            "{measured}"
        );
        assert!((directional_spread_radians().to_degrees() - 25.6).abs() < 0.1);
        // 8 m/s (T 6.9 s, 75 m long in deep water): crests alike over 27 m, a stretch of 53 m
        let sea = sea_state(8.0, sea_fetch(225.0));
        let stretch = crest_stretch(sea.period);
        assert!(stretch > 45.0 && stretch < 60.0, "{stretch}");
        // and shorter for a shorter sea: in proportion to the period squared
        assert!((crest_stretch(3.0) / crest_stretch(6.0) - 0.25).abs() < 1e-9);
    }

    #[test]
    fn ripples_are_slowest_at_a_centimetre_and_seven_millimetres_and_that_speed_is_23_cm_a_second()
    {
        // the textbook minimum of the phase speed of a capillary-gravity wave, 0.23 m/s at 1.7 cm
        let (mut slowest, mut at) = (f64::MAX, 0.0);
        let mut length = 0.003;
        while length < 0.2 {
            let speed = ripple_phase_speed(length);
            if speed < slowest {
                (slowest, at) = (speed, length);
            }
            length += 0.0001;
        }
        assert!((slowest - 0.23).abs() < 0.005, "{slowest}");
        assert!((at - 0.017).abs() < 0.002, "{at}");
    }

    #[test]
    fn a_half_metre_ripple_goes_at_88_centimetres_a_second_and_its_marks_at_half_that() {
        let wavelength = 0.5;
        // gravity alone: sqrt(g L / 2 pi)
        let gravity_only = (GRAVITY * wavelength / (2.0 * PI)).sqrt();
        assert!((ripple_phase_speed(wavelength) / gravity_only - 1.0).abs() < 0.002);
        assert!((ripple_phase_speed(wavelength) - 0.88).abs() < 0.01);
        assert!(
            (ripple_group_speed(wavelength) / ripple_phase_speed(wavelength) - 0.5).abs() < 0.01
        );
    }

    #[test]
    fn the_capillary_gravity_wavelength_of_a_period_goes_back_to_the_period() {
        for period in [0.1, 0.2, 0.5, 1.0, 3.0] {
            let wavelength = capillary_gravity_wavelength(period);
            let found = wavelength / ripple_phase_speed(wavelength);
            assert!((found / period - 1.0).abs() < 1e-6, "{period}: {found}");
        }
        // long waves are gravity waves
        assert!((capillary_gravity_wavelength(3.0) / deep_wavelength(3.0) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn the_water_is_glassy_below_a_metre_a_second_and_the_ripples_come_in_by_two() {
        assert_eq!(ripple_onset(0.0), 0.0);
        assert_eq!(ripple_onset(1.0), 0.0);
        assert_eq!(ripples(0.9, 128.0).cover, 0.0);
        assert_eq!(ripple_onset(2.0), 1.0);
        let mut last = 0.0;
        for step in 0..=20 {
            let onset = ripple_onset(1.0 + f64::from(step) * 0.05);
            assert!(onset >= last);
            last = onset;
        }
    }

    #[test]
    fn a_small_water_has_fewer_and_shorter_ripples_than_a_big_one_in_the_same_wind() {
        let lake = ripples(4.0, RIPPLE_REACH_METRES);
        let pond = ripples(4.0, 10.0);
        let ditch = ripples(4.0, 1.0);
        assert!(lake.cover > pond.cover && pond.cover > ditch.cover);
        assert!(lake.wavelength > pond.wavelength && pond.wavelength > ditch.wavelength);
        assert!(lake.height > pond.height);
        // a lake at 4 m/s has ripples of 3 to 5 decimetres, which is the length the look had before
        // the wind was a state
        assert!(
            lake.wavelength > 0.3 && lake.wavelength < 0.5,
            "{}",
            lake.wavelength
        );
        // a ditch a metre wide has none worth drawing: its cover is a few per cent
        assert!(ditch.cover < 0.1, "{}", ditch.cover);
        // a stronger wind makes more and longer ripples on the same water
        let strong = ripples(10.0, RIPPLE_REACH_METRES);
        assert!(strong.cover >= lake.cover && strong.wavelength > lake.wavelength);
        assert!(strong.group_speed > lake.group_speed);
    }

    #[test]
    fn the_ripple_table_runs_from_a_metre_to_the_reach_of_the_water() {
        let table = ripple_table(4.0, 16);
        assert_eq!(table.len(), 17);
        assert_eq!(table[0], ripples(4.0, 1.0));
        assert!((table[16].height - ripples(4.0, RIPPLE_REACH_METRES).height).abs() < 1e-12);
        // the middle is the geometric mean of the ends
        assert!((table[8].height - ripples(4.0, RIPPLE_REACH_METRES.sqrt()).height).abs() < 1e-12);
    }

    #[test]
    fn a_wind_from_the_south_west_blows_to_the_north_east_and_one_from_the_west_goes_east() {
        let wind = towards(225.0);
        assert!((wind[0] - 0.5f64.sqrt()).abs() < 1e-12 && (wind[1] - 0.5f64.sqrt()).abs() < 1e-12);
        let swell = towards(270.0);
        assert!((swell[0] - 1.0).abs() < 1e-12 && swell[1].abs() < 1e-12);
        // from the north goes south, from the east goes west
        assert!((towards(0.0)[1] + 1.0).abs() < 1e-12);
        assert!((towards(90.0)[0] + 1.0).abs() < 1e-12);
    }

    // --- the rule for marks on moving water ---

    fn along(velocity: [f64; 2], flow: [f64; 2]) -> f64 {
        let speed = flow[0].hypot(flow[1]);
        (velocity[0] * flow[0] + velocity[1] * flow[1]) / speed
    }

    #[test]
    fn marks_on_still_water_go_with_the_wind_alone() {
        let velocity = mark_velocity([0.0, 0.0], [0.3, 0.3], [0.05, 0.05]);
        assert_eq!(velocity, [0.35, 0.35]);
    }

    #[test]
    fn marks_on_a_current_with_no_wind_go_at_the_speed_of_the_current() {
        let velocity = mark_velocity([-0.25, 0.1], [0.0, 0.0], [0.0, 0.0]);
        assert_eq!(velocity, [-0.25, 0.1]);
    }

    #[test]
    fn marks_never_read_as_running_against_a_current_of_a_tenth_of_a_metre_a_second_or_more() {
        // every direction of the wind's drift against every direction of the flow, weak and strong
        for flow_speed in [0.1, 0.25, 0.5, 1.0, 1.7] {
            for flow_angle in 0..16 {
                let angle = f64::from(flow_angle) * PI / 8.0;
                let flow = [flow_speed * angle.cos(), flow_speed * angle.sin()];
                for drift_speed in [0.0, 0.1, 0.4, 0.8, 1.5] {
                    for drift_angle in 0..32 {
                        let turn = f64::from(drift_angle) * PI / 16.0;
                        let drift = [drift_speed * turn.cos(), drift_speed * turn.sin()];
                        let velocity = mark_velocity(flow, drift, [0.0, 0.0]);
                        assert!(
                            along(velocity, flow) >= flow_speed - 1e-9,
                            "flow {flow_speed} at {flow_angle}, drift {drift_speed} at {drift_angle}: {}",
                            along(velocity, flow)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_wind_still_carries_marks_across_and_along_a_current_but_not_back_up_it() {
        let flow = [-0.5, 0.0];
        // a wind that drifts north and a little east: the marks go across the river and with it
        let across = mark_velocity(flow, [0.1, 0.3], [0.0, 0.0]);
        assert!((across[1] - 0.3).abs() < 1e-12, "across stays");
        assert!(
            (across[0] - (-0.5)).abs() < 1e-12,
            "the part against it is taken out"
        );
        // a wind that drifts the way the water goes adds to it
        let with = mark_velocity(flow, [-0.3, 0.0], [0.0, 0.0]);
        assert!((with[0] + 0.8).abs() < 1e-12);
    }

    #[test]
    fn the_rule_changes_smoothly_with_the_current_from_still_water_to_a_river() {
        let drift = [0.4, 0.0];
        let mut last = mark_velocity([-1e-6, 0.0], drift, [0.0, 0.0]);
        // still water: the drift, as the physics says
        assert!((last[0] - 0.4).abs() < 1e-5);
        for step in 1..=400 {
            let speed = f64::from(step) * 0.001;
            let now = mark_velocity([-speed, 0.0], drift, [0.0, 0.0]);
            assert!(
                (now[0] - last[0]).abs() < 0.0125 && (now[1] - last[1]).abs() < 0.0125,
                "{speed}: {last:?} {now:?}"
            );
            last = now;
        }
        // from a tenth on it goes down the river at its own speed
        assert!((last[0] + 0.4).abs() < 1e-9);
    }

    #[test]
    fn the_wind_current_is_three_per_cent_of_the_wind() {
        assert_eq!(WIND_CURRENT_FRACTION, 0.03);
        let velocity = mark_velocity([0.0, 0.0], [0.0, 0.0], [0.03 * 10.0, 0.0]);
        assert!((velocity[0] - 0.3).abs() < 1e-12);
    }
}
