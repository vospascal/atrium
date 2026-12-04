use std::collections::HashSet;

use realfft::RealFftPlanner;
use sofar::reader::{Filter, OpenOptions, Sofar};

use super::measured::measured_directions;
use super::onset::OnsetTools;
use super::triangulation::Triangulation;
use super::*;
use crate::pipeline::renderers::binaural::itd_delay::MINIMUM_DELAY_SAMPLES;

const SAMPLE_RATE: f32 = 48_000.0;

fn sofa_path() -> String {
    format!("{}/assets/hrtf/default.sofa", env!("CARGO_MANIFEST_DIR"))
}

fn open_sofa(sample_rate: f32) -> Sofar {
    OpenOptions::new()
        .sample_rate(sample_rate)
        .open(sofa_path())
        .expect("default.sofa must load")
}

fn loaded() -> (Sofar, AlignedHrirs) {
    let sofa = open_sofa(SAMPLE_RATE);
    let hrirs = AlignedHrirs::load(&sofa_path(), &sofa, SAMPLE_RATE, MINIMUM_DELAY_SAMPLES)
        .expect("default.sofa must load");
    (sofa, hrirs)
}

fn unit(azimuth_degrees: f32, elevation_degrees: f32) -> [f32; 3] {
    let (azimuth, elevation) = (azimuth_degrees.to_radians(), elevation_degrees.to_radians());
    [
        elevation.cos() * azimuth.cos(),
        elevation.cos() * azimuth.sin(),
        elevation.sin(),
    ]
}

fn angle_degrees(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] * b[0] + a[1] * b[1] + a[2] * b[2])
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

// ── Where the measurements are ───────────────────────────────────────

/// The shipped file lists 710 positions (Gardner and Martin's KEMAR set),
/// on rows of elevation from −40° to 90° in 10° steps; each row has the
/// azimuths of its own spacing: 56, 60, 72, 72, 72, 72, 72, 60, 56, 45, 36,
/// 24, 12 and 1 positions.
#[test]
fn the_shipped_file_lists_710_directions_on_kemars_rows() {
    let directions = measured_directions(&sofa_path()).unwrap();
    assert_eq!(directions.len(), 710);
    let mut per_row = std::collections::BTreeMap::new();
    for direction in &directions {
        assert!(
            (direction.iter().map(|value| value * value).sum::<f32>() - 1.0).abs() < 1e-5,
            "unit vectors"
        );
        let elevation = direction[2].asin().to_degrees();
        let row = (elevation / 10.0).round() * 10.0;
        assert!(
            (elevation - row).abs() < 0.1,
            "{elevation}° is not on a 10° row"
        );
        *per_row.entry(row as i32).or_insert(0usize) += 1;
    }
    let counts: Vec<usize> = per_row.values().copied().collect();
    assert_eq!(per_row.keys().copied().min(), Some(-40));
    assert_eq!(per_row.keys().copied().max(), Some(90));
    assert_eq!(
        counts,
        [56, 60, 72, 72, 72, 72, 72, 60, 56, 45, 36, 24, 12, 1]
    );
}

/// Every listed direction is a different measurement: asking the reader for
/// the nearest response at each gives 710 different responses.
#[test]
fn every_listed_direction_is_its_own_response() {
    let sofa = open_sofa(SAMPLE_RATE);
    let directions = measured_directions(&sofa_path()).unwrap();
    let mut filter = Filter::new(sofa.filter_len());
    let mut seen = HashSet::new();
    for direction in &directions {
        sofa.filter_nointerp(direction[0], direction[1], direction[2], &mut filter);
        let bits: Vec<u32> = filter
            .left
            .iter()
            .chain(filter.right.iter())
            .map(|sample| sample.to_bits())
            .collect();
        seen.insert(bits);
    }
    assert_eq!(seen.len(), 710);
}

// ── Finding an onset, moving a response ──────────────────────────────

/// A band-limited pulse: a Gaussian envelope of width `SIGMA` samples on a
/// carrier of 1 radian per sample (7.6 kHz at 48 kHz), peaking at sample
/// `peak`, fractional. Its envelope has one lobe, as a head's first arrival
/// has; its spectrum is down by 150 dB at Nyquist.
const SIGMA: f32 = 3.0;

fn pulse(length: usize, peak: f32) -> Vec<f32> {
    (0..length)
        .map(|index| {
            let distance = index as f32 - peak;
            (-distance * distance / (2.0 * SIGMA * SIGMA)).exp() * distance.cos()
        })
        .collect()
}

/// The onset follows a delay of any fraction: the same pulse delayed by
/// 0, 0.1, … 3 samples starts that much later, to a hundredth of a sample.
/// A threshold crossing of the rectified response, or of the sampled
/// envelope with linear interpolation, wanders by 0.05 to 0.1 with the
/// fraction.
#[test]
fn the_onset_follows_a_fractional_delay() {
    let mut tools = OnsetTools::new(256);
    let reference = tools.onset(&pulse(256, 60.0));
    for tenth in 0..=30 {
        let delay = tenth as f32 / 10.0;
        let onset = tools.onset(&pulse(256, 60.0 + delay));
        assert!(
            (onset - reference - delay).abs() < 0.01,
            "delayed by {delay}: onset moved {}",
            onset - reference
        );
    }
}

/// The onset is where the envelope reaches a tenth of its peak: for a
/// Gaussian envelope, σ·sqrt(2 ln 10) = 2.146 σ before the peak (to the
/// accuracy the Hilbert envelope of a pulse on a carrier has).
#[test]
fn the_onset_is_where_the_envelope_reaches_a_tenth_of_its_peak() {
    let mut tools = OnsetTools::new(256);
    let onset = tools.onset(&pulse(256, 60.0));
    let expected = 60.0 - SIGMA * (2.0 * 10f32.ln()).sqrt();
    assert!((onset - expected).abs() < 0.1, "onset {onset}, {expected}");
    assert_eq!(tools.onset(&vec![0.0; 256]), 0.0);
}

/// Delaying by a fraction of a sample and back is the identity, and a
/// delay moves the onset by as much, keeping the response's energy.
#[test]
fn a_response_delayed_by_a_fraction_keeps_its_shape_and_energy() {
    let mut tools = OnsetTools::new(256);
    let original = pulse(256, 60.0);
    let mut moved = vec![0.0; 256];
    tools.delayed(&original, 3.4, &mut moved);
    let mut expected = pulse(256, 63.4);
    for (sample, wanted) in moved.iter().zip(&mut expected) {
        assert!((sample - *wanted).abs() < 2e-3, "{sample} against {wanted}");
    }
    let energy = |response: &[f32]| response.iter().map(|sample| sample * sample).sum::<f32>();
    assert!((energy(&moved) / energy(&original) - 1.0).abs() < 1e-3);
    let mut back = vec![0.0; 256];
    tools.delayed(&moved, -3.4, &mut back);
    for (sample, wanted) in back.iter().zip(&original) {
        assert!((sample - wanted).abs() < 2e-3);
    }
}

// ── The aligned set ──────────────────────────────────────────────────

/// Every aligned response starts at the common sample, both ears.
#[test]
fn every_aligned_response_starts_at_the_common_sample() {
    let (_, hrirs) = loaded();
    let mut tools = OnsetTools::new(hrirs.filter_length);
    let span = hrirs.filter_length;
    // The measured responses; the pole's is a mean of aligned ones, whose
    // envelope starts a fraction of a sample off.
    let measured = measured_directions(&sofa_path()).unwrap().len();
    for (responses, name) in [(&hrirs.left, "left"), (&hrirs.right, "right")] {
        for (index, response) in responses.chunks_exact(span).take(measured).enumerate() {
            let onset = tools.onset(response);
            assert!(
                (onset - hrirs.common_onset_samples).abs() < 0.1,
                "{name} response {index}: starts at {onset}, not {}",
                hrirs.common_onset_samples
            );
        }
    }
}

/// The delays given back are what the lines need to make each ear start
/// when the measured response did: at a measured direction, the blend's
/// delay is the measured onset less the common one, and no earlier than the
/// least the lines can give.
#[test]
fn at_a_measured_direction_the_delay_is_the_measured_onset() {
    let (sofa, hrirs) = loaded();
    let mut tools = OnsetTools::new(hrirs.filter_length);
    let mut filter = Filter::new(hrirs.filter_length);
    let mut blended = BlendedHrir::new(hrirs.filter_length);
    for direction in measured_directions(&sofa_path()).unwrap() {
        sofa.filter_nointerp(direction[0], direction[1], direction[2], &mut filter);
        hrirs.fill(direction, &mut blended);
        let left = tools.onset(&filter.left) - hrirs.common_onset_samples;
        let right = tools.onset(&filter.right) - hrirs.common_onset_samples;
        assert!((blended.left_delay_samples - left).abs() < 1e-3);
        assert!((blended.right_delay_samples - right).abs() < 1e-3);
        assert!(blended.left_delay_samples >= MINIMUM_DELAY_SAMPLES - 1e-3);
        assert!(blended.right_delay_samples >= MINIMUM_DELAY_SAMPLES - 1e-3);
    }
}

// ── What the alignment is for: the treble a blend keeps ───────────────

const BAND_CENTRES_HZ: [f64; 13] = [
    1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0, 4000.0, 5000.0, 6300.0, 8000.0, 10_000.0,
    12_500.0, 16_000.0,
];
const ELEVATIONS_DEGREES: [f32; 7] = [-30.0, -15.0, 0.0, 15.0, 30.0, 45.0, 60.0];

/// The energy of `response` in each third octave of [`BAND_CENTRES_HZ`], dB.
fn band_levels_db(response: &[f32]) -> [f64; 13] {
    let size = 2048;
    let mut planner = RealFftPlanner::<f32>::new();
    let forward = planner.plan_fft_forward(size);
    let mut time = forward.make_input_vec();
    time[..response.len()].copy_from_slice(response);
    let mut spectrum = forward.make_output_vec();
    forward.process(&mut time, &mut spectrum).unwrap();
    let bin_hz = SAMPLE_RATE as f64 / size as f64;
    let half_band = 2f64.powf(1.0 / 6.0);
    BAND_CENTRES_HZ.map(|centre| {
        let lowest = (centre / half_band / bin_hz).ceil() as usize;
        let highest = (centre * half_band / bin_hz).floor() as usize;
        let energy: f64 = (lowest..=highest)
            .map(|bin| spectrum[bin].norm_sqr() as f64)
            .sum();
        10.0 * energy.log10()
    })
}

/// How much each third octave of `lookup`'s response differs from the
/// nearest measured response, over every degree of azimuth at each of seven
/// elevations and both ears: per elevation, the mean over those 720
/// responses in dB, and the worst loss at 8 kHz.
fn loss_against_nearest(
    sofa: &Sofar,
    mut lookup: impl FnMut(&Sofar, [f32; 3], &mut Filter),
) -> Vec<([f64; 13], f64)> {
    let mut nearest = Filter::new(sofa.filter_len());
    let mut looked_up = Filter::new(sofa.filter_len());
    ELEVATIONS_DEGREES
        .iter()
        .map(|&elevation| {
            let mut mean = [0.0f64; 13];
            let mut worst_at_8_khz = f64::INFINITY;
            for azimuth in 0..360 {
                let direction = unit(azimuth as f32, elevation);
                sofa.filter_nointerp(direction[0], direction[1], direction[2], &mut nearest);
                lookup(sofa, direction, &mut looked_up);
                for (measured, answered) in [
                    (&nearest.left, &looked_up.left),
                    (&nearest.right, &looked_up.right),
                ] {
                    let measured = band_levels_db(measured);
                    let answered = band_levels_db(answered);
                    for band in 0..13 {
                        mean[band] += (answered[band] - measured[band]) / 720.0;
                    }
                    worst_at_8_khz = worst_at_8_khz.min(answered[9] - measured[9]);
                }
            }
            (mean, worst_at_8_khz)
        })
        .collect()
}

fn print_losses(title: &str, losses: &[([f64; 13], f64)]) {
    eprintln!("{title}: mean dB against the nearest measured response");
    eprintln!("elev |   1k  1.25k 1.6k   2k  2.5k 3.15k   4k    5k  6.3k   8k   10k  12.5k  16k | worst 8k");
    for (elevation, (mean, worst)) in ELEVATIONS_DEGREES.iter().zip(losses) {
        let row: Vec<String> = mean.iter().map(|value| format!("{value:5.1}")).collect();
        eprintln!("{elevation:4} | {} | {worst:5.1}", row.join(" "));
    }
}

/// The mean difference from the nearest measured response, by third octave,
/// is the table in `docs/near-field-open-ends-plan.md` (section 3). On the
/// horizon and at ±30°, 45° and 60° the aligned blend is within half a
/// decibel of it everywhere from 1 kHz to 16 kHz, where `sofar`'s own blend
/// was 0.6 to 2.5 dB down on the horizon at 8 to 16 kHz and as much as 7.7 dB
/// at 45°. What is left is the genuine difference between directions.
///
/// ±15° are exactly halfway between two rows of measurements, 10° apart, and
/// "nearest" there is always the same one of the two. Those rows differ from
/// each other by 2.2 dB at 8 kHz on average (+10° to +20°; measured), so a
/// blend that is halfway between them lies 1.1 dB from the nearest, not
/// zero: that is a different direction, not a loss. The blend sits 0.6 dB
/// above the lower row, 0.5 dB short of the middle of the two.
#[test]
fn the_blend_keeps_the_treble_of_the_nearest_measured_response() {
    let (sofa, hrirs) = loaded();
    let mut blended = BlendedHrir::new(hrirs.filter_length);
    let aligned = loss_against_nearest(&sofa, |_, direction, filter| {
        hrirs.fill(direction, &mut blended);
        filter.left.copy_from_slice(&blended.left);
        filter.right.copy_from_slice(&blended.right);
    });
    print_losses("aligned blend", &aligned);
    for ((elevation, (mean, worst)), halfway_between_rows) in
        ELEVATIONS_DEGREES.iter().zip(&aligned).zip(
            ELEVATIONS_DEGREES
                .iter()
                .map(|elevation| elevation.abs() == 15.0),
        )
    {
        let tolerance = if halfway_between_rows { 2.0 } else { 0.5 };
        for (band, centre) in BAND_CENTRES_HZ.iter().enumerate() {
            assert!(
                mean[band].abs() <= tolerance,
                "{elevation}°, {centre} Hz: mean {:.2} dB",
                mean[band]
            );
        }
        // Nearest and blend are different directions, and one pinna notch
        // moved is a loss of several decibels in one third octave.
        assert!(*worst > -11.0, "{elevation}°: worst at 8 kHz {worst:.1} dB");
    }
}

/// The same measurement of `sofar`'s own blend, as it was found: at 45°
/// 3.0 to 7.7 dB down from 2 to 5 kHz. This is what the alignment replaces,
/// kept as a check that the measurement above can see it.
#[test]
fn the_measurement_sees_the_loss_of_the_readers_own_blend() {
    let sofa = open_sofa(SAMPLE_RATE);
    let reader = loss_against_nearest(&sofa, |sofa, direction, filter| {
        sofa.filter(direction[0], direction[1], direction[2], filter)
    });
    let at_45 = &reader[5].0;
    assert!(
        at_45[3] < -2.5 && at_45[4] < -3.5 && at_45[6] < -7.0,
        "{at_45:?}"
    );
    let horizon = &reader[2].0;
    assert!(horizon[9] < -0.5 && horizon[12] < -2.0, "{horizon:?}");
}

// ── The decision: which directions, how much each ────────────────────

/// A deterministic spread of `count` unit vectors (a Fibonacci lattice).
fn lattice(count: usize) -> Vec<[f32; 3]> {
    let golden_angle = std::f64::consts::PI * (3.0 - 5f64.sqrt());
    (0..count)
        .map(|point| {
            let up = 1.0 - (2.0 * point as f64 + 1.0) / count as f64;
            let across = (1.0 - up * up).sqrt();
            let azimuth = point as f64 * golden_angle;
            [
                (across * azimuth.cos()) as f32,
                (across * azimuth.sin()) as f32,
                up as f32,
            ]
        })
        .collect()
}

fn octahedron() -> Vec<[f32; 3]> {
    vec![
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
    ]
}

/// Euler's formula for a triangulated sphere: 2n − 4 triangles for n
/// points. And the Delaunay property: no point is inside any triangle's
/// circumscribed cap, which on a sphere is every other point lying behind
/// the triangle's plane.
#[test]
fn the_tiling_of_scattered_points_is_a_delaunay_triangulation() {
    for count in [6, 25, 100, 400] {
        let points = lattice(count);
        let triangles = super::hull::sphere_triangles(&points);
        assert_eq!(triangles.len(), 2 * count - 4, "{count} points");
        for corners in triangles {
            let [a, b, c] = corners.map(|corner| points[corner].map(f64::from));
            let normal = [
                (b[1] - a[1]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[1] - a[1]),
                (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]),
                (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]),
            ];
            let length = normal.iter().map(|value| value * value).sum::<f64>().sqrt();
            let offset = (0..3).map(|axis| normal[axis] * a[axis]).sum::<f64>() / length;
            assert!(offset > 0.0, "a triangle faces away from the centre");
            for (index, point) in points.iter().enumerate() {
                if corners.contains(&index) {
                    continue;
                }
                let height = (0..3)
                    .map(|axis| normal[axis] * point[axis] as f64)
                    .sum::<f64>()
                    / length;
                assert!(height < offset + 1e-6, "point {index} is inside a cap");
            }
        }
    }
}

/// On the octahedron every face is the corner of three axes: a direction
/// along an axis counts for it alone; along an edge's middle, half and half
/// for its two ends; at a face's centre, a third each.
#[test]
fn at_a_vertex_one_halfway_a_half_each_at_a_faces_centre_a_third() {
    let tiling = Triangulation::of(&octahedron());
    let weight_of = |blend: triangulation::Blend, vertex: usize| {
        blend
            .corners
            .iter()
            .zip(blend.weights)
            .filter(|(corner, _)| **corner == vertex)
            .map(|(_, weight)| weight)
            .sum::<f32>()
    };
    for (index, vertex) in octahedron().into_iter().enumerate() {
        let blend = tiling.blend(vertex);
        assert!((weight_of(blend, index) - 1.0).abs() < 1e-5);
    }
    let blend = tiling.blend([1.0, 1.0, 0.0]);
    assert!((weight_of(blend, 0) - 0.5).abs() < 1e-5);
    assert!((weight_of(blend, 2) - 0.5).abs() < 1e-5);
    let blend = tiling.blend([1.0, 1.0, 1.0]);
    for vertex in [0, 2, 4] {
        assert!((weight_of(blend, vertex) - 1.0 / 3.0).abs() < 1e-5);
    }
}

/// The same on the shipped set: a measured direction counts for itself
/// alone; midway between two neighbours on a row, half and half; a direction
/// anywhere is reproduced by its blend (the weights are the barycentric
/// ones: the corners' weighted sum points back at the direction).
#[test]
fn on_the_shipped_set_the_weights_are_one_half_and_barycentric() {
    let (_, hrirs) = loaded();
    let measured = measured_directions(&sofa_path()).unwrap();
    for (index, direction) in measured.iter().enumerate() {
        let blend = hrirs.triangulation.blend(*direction);
        let own: f32 = blend
            .corners
            .iter()
            .zip(blend.weights)
            .filter(|(corner, _)| **corner == index)
            .map(|(_, weight)| weight)
            .sum();
        assert!((own - 1.0).abs() < 1e-4, "direction {index}: weight {own}");
    }

    // Two neighbours on the horizon, 5° apart: the middle is half each.
    let near = |azimuth: f32, elevation: f32| {
        let wanted = unit(azimuth, elevation);
        measured
            .iter()
            .position(|direction| angle_degrees(*direction, wanted) < 0.1)
            .expect("a measured direction")
    };
    let (first, second) = (near(40.0, 0.0), near(45.0, 0.0));
    let middle = unit(42.5, 0.0);
    let blend = hrirs.triangulation.blend(middle);
    let weights: Vec<(usize, f32)> = blend
        .corners
        .iter()
        .copied()
        .zip(blend.weights)
        .filter(|(_, weight)| *weight > 1e-4)
        .collect();
    assert_eq!(weights.len(), 2, "{weights:?}");
    for (corner, weight) in weights {
        assert!([first, second].contains(&corner));
        assert!((weight - 0.5).abs() < 1e-3, "{weight}");
    }

    // Linear precision, everywhere.
    // The vertices: the measured directions, then the nadir the set lacks.
    let mut all = measured.clone();
    all.push([0.0, 0.0, -1.0]);
    assert_eq!(hrirs.left_onsets.len(), all.len());
    for query in lattice(3000) {
        let blend = hrirs.triangulation.blend(query);
        let mut sum = [0.0f32; 3];
        for (corner, weight) in blend.corners.iter().zip(blend.weights) {
            for axis in 0..3 {
                sum[axis] += weight * all[*corner][axis];
            }
        }
        assert!((blend.weights.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        assert!(blend.weights.iter().all(|weight| *weight >= 0.0));
        // The weighted sum is the query scaled; its direction is the query's.
        let length = sum.iter().map(|value| value * value).sum::<f32>().sqrt();
        let sum = sum.map(|value| value / length);
        assert!(
            angle_degrees(sum, query) < 0.05,
            "{query:?}: {} degrees off, {blend:?}",
            angle_degrees(sum, query)
        );
    }
}

/// A direction moving at 0.05° a step along a parallel and a meridian: no
/// weight jumps. Across a triangle edge the two triangles agree on the
/// weights, so the largest step is the slope of the thinnest triangle times
/// the step, well under 0.1; a lookup that chose its neighbours by "nearest
/// three" would jump by a third or more.
#[test]
fn the_weights_change_continuously_with_direction() {
    let (_, hrirs) = loaded();
    let largest_step = |direction_at: &dyn Fn(f32) -> [f32; 3], steps: usize| {
        let mut largest = 0.0f32;
        let mut previous = hrirs.triangulation.blend(direction_at(0.0));
        let weight_for = |blend: &triangulation::Blend, corner: usize| {
            blend
                .corners
                .iter()
                .zip(blend.weights)
                .filter(|(candidate, _)| **candidate == corner)
                .map(|(_, weight)| weight)
                .sum::<f32>()
        };
        for step in 1..=steps {
            let blend = hrirs.triangulation.blend(direction_at(step as f32 * 0.05));
            let corners: HashSet<usize> = blend
                .corners
                .iter()
                .chain(&previous.corners)
                .copied()
                .collect();
            for corner in corners {
                largest =
                    largest.max((weight_for(&blend, corner) - weight_for(&previous, corner)).abs());
            }
            previous = blend;
        }
        largest
    };
    for elevation in [0.0, 15.0, 45.0, 72.5, -35.0, -55.0] {
        let step = largest_step(&|degrees| unit(degrees, elevation), 7200);
        assert!(step < 0.1, "parallel at {elevation}°: step {step}");
    }
    for azimuth in [0.0, 17.0, 90.0, 133.0, 250.0] {
        let step = largest_step(&|degrees| unit(azimuth, degrees - 90.0), 3600);
        assert!(step < 0.1, "meridian at {azimuth}°: step {step}");
    }
}

/// Below the lowest measured row there is nothing to blend from, and the
/// pole is given the mean of that row: straight down the ears hear alike,
/// in time and in level (the head is left-right symmetric), and straight up,
/// which is measured, is the measured response.
#[test]
fn straight_down_is_the_mean_of_the_lowest_ring_and_symmetric() {
    let (sofa, hrirs) = loaded();
    let mut blended = BlendedHrir::new(hrirs.filter_length);
    hrirs.fill([0.0, 0.0, -1.0], &mut blended);
    assert!(
        (blended.left_delay_samples - blended.right_delay_samples).abs() < 0.5,
        "{} against {}",
        blended.left_delay_samples,
        blended.right_delay_samples
    );
    let energy = |response: &[f32]| response.iter().map(|sample| sample * sample).sum::<f32>();
    let difference_db = 10.0 * (energy(&blended.left) / energy(&blended.right)).log10();
    assert!(difference_db.abs() < 0.5, "{difference_db} dB");

    let mut measured = Filter::new(sofa.filter_len());
    sofa.filter_nointerp(0.0, 0.0, 1.0, &mut measured);
    hrirs.fill([0.0, 0.0, 1.0], &mut blended);
    let mut tools = OnsetTools::new(hrirs.filter_length);
    let onset = tools.onset(&measured.left) - hrirs.common_onset_samples;
    assert!((blended.left_delay_samples - onset).abs() < 1e-3);
}

/// The ears' time difference on the horizon at the side: the delays the
/// lookup hands the lines differ by the measured responses' onset
/// difference, 0.61 ms for this head by the envelope's tenth of its peak
/// (the waveforms' cross-correlation puts it at 0.73 ms, the contralateral
/// response being smoothed by the head's shadow; both are in the rendered
/// output, one as the delay, the other in the responses).
#[test]
fn at_the_side_the_ears_differ_by_the_measured_onset_difference() {
    let (sofa, hrirs) = loaded();
    let mut tools = OnsetTools::new(hrirs.filter_length);
    let mut measured = Filter::new(sofa.filter_len());
    sofa.filter_nointerp(0.0, 1.0, 0.0, &mut measured);
    let measured_difference = tools.onset(&measured.right) - tools.onset(&measured.left);
    let mut blended = BlendedHrir::new(hrirs.filter_length);
    hrirs.fill([0.0, 1.0, 0.0], &mut blended);
    let difference = blended.right_delay_samples - blended.left_delay_samples;
    assert!((difference - measured_difference).abs() < 1e-3);
    let milliseconds = difference / SAMPLE_RATE * 1000.0;
    assert!((0.55..0.75).contains(&milliseconds), "{milliseconds:.3} ms");
}

/// Every delay the lookup can ask of the lines is one they can give, at the
/// rates a device runs at.
#[test]
fn every_delay_asked_of_the_lines_is_one_they_can_give() {
    use crate::pipeline::renderers::binaural::itd_delay::MAXIMUM_DELAY_SAMPLES;
    for sample_rate in [44_100.0, 48_000.0, 96_000.0] {
        let sofa = open_sofa(sample_rate);
        let hrirs =
            AlignedHrirs::load(&sofa_path(), &sofa, sample_rate, MINIMUM_DELAY_SAMPLES).unwrap();
        let mut blended = BlendedHrir::new(hrirs.filter_length);
        let (mut smallest, mut largest) = (f32::INFINITY, 0.0f32);
        for query in lattice(2000) {
            hrirs.fill(query, &mut blended);
            for delay in [blended.left_delay_samples, blended.right_delay_samples] {
                smallest = smallest.min(delay);
                largest = largest.max(delay);
            }
        }
        assert!(
            smallest >= MINIMUM_DELAY_SAMPLES - 0.01,
            "{sample_rate}: {smallest}"
        );
        assert!(largest <= MAXIMUM_DELAY_SAMPLES, "{sample_rate}: {largest}");
    }
}

// ── Each ear's own direction ─────────────────────────────────────────

/// With directions for the ears, each ear's response is the one for its
/// own direction and the onsets stay the centre's; without, the lookup is
/// the plain one, bit for bit.
#[test]
fn each_ear_takes_its_response_from_its_own_direction_and_the_onsets_from_the_centres() {
    let (_, hrirs) = loaded();
    let length = hrirs.filter_length();
    let (mut centre, mut left_ear, mut right_ear) = (
        BlendedHrir::new(length),
        BlendedHrir::new(length),
        BlendedHrir::new(length),
    );
    let (mut blended, mut scratch) = (BlendedHrir::new(length), BlendedHrir::new(length));

    // Ears looking from somewhere other than the centre's 30° to the left.
    let direction = unit(30.0, 0.0);
    let ears = EarDirections {
        left: unit(48.0, 7.0),
        right: unit(12.0, -3.0),
    };
    hrirs.fill(direction, &mut centre);
    hrirs.fill(ears.left, &mut left_ear);
    hrirs.fill(ears.right, &mut right_ear);
    hrirs.fill_for_ears(direction, Some(ears), &mut blended, &mut scratch);
    assert_eq!(blended.left, left_ear.left);
    assert_eq!(blended.right, right_ear.right);
    assert_ne!(blended.left, centre.left);
    assert_ne!(blended.right, centre.right);
    assert_eq!(blended.left_delay_samples, centre.left_delay_samples);
    assert_eq!(blended.right_delay_samples, centre.right_delay_samples);

    hrirs.fill_for_ears(direction, None, &mut blended, &mut scratch);
    assert_eq!(blended.left, centre.left);
    assert_eq!(blended.right, centre.right);
    assert_eq!(blended.left_delay_samples, centre.left_delay_samples);
    assert_eq!(blended.right_delay_samples, centre.right_delay_samples);
}
