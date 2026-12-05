use std::collections::HashSet;

use realfft::RealFftPlanner;
use sofar::reader::{Filter, OpenOptions, Sofar};

use super::measured::measured_directions;
use super::split::MinimumPhase;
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

// ── Minimum phase and a delay ─────────────────────────────────────────

/// `response` delayed by `delay_samples`, any fraction, by a phase ramp:
/// exact for a band-limited response, the end wrapping round to the start.
fn delayed(response: &[f32], delay_samples: f32) -> Vec<f32> {
    let size = 4 * response.len().next_power_of_two();
    let mut planner = RealFftPlanner::<f64>::new();
    let forward = planner.plan_fft_forward(size);
    let inverse = planner.plan_fft_inverse(size);
    let mut time = forward.make_input_vec();
    for (slot, value) in time.iter_mut().zip(response) {
        *slot = *value as f64;
    }
    let mut spectrum = forward.make_output_vec();
    forward.process(&mut time, &mut spectrum).unwrap();
    for (bin, value) in spectrum.iter_mut().enumerate() {
        let phase = -2.0 * std::f64::consts::PI * bin as f64 * delay_samples as f64 / size as f64;
        *value *= realfft::num_complex::Complex::from_polar(1.0, phase);
    }
    spectrum[0].im = 0.0;
    spectrum[size / 2].im = 0.0;
    inverse.process(&mut spectrum, &mut time).unwrap();
    time[..response.len()]
        .iter()
        .map(|value| (*value / size as f64) as f32)
        .collect()
}

/// The measured response for `direction`, the left ear's.
fn measured_left(sofa: &Sofar, direction: [f32; 3]) -> Vec<f32> {
    let mut filter = Filter::new(sofa.filter_len());
    sofa.filter_nointerp(direction[0], direction[1], direction[2], &mut filter);
    filter.left.into_vec()
}

/// A minimum-phase response delayed by 20 to 23 samples in tenths: the
/// split finds that delay to a twentieth of a sample, and gives the
/// minimum-phase response back, its energy whole.
#[test]
fn the_split_finds_the_delay_of_a_minimum_phase_response() {
    let sofa = open_sofa(SAMPLE_RATE);
    let length = sofa.filter_len();
    let mut splitter = MinimumPhase::new(length, SAMPLE_RATE);
    let mut minimum = vec![0.0f32; length];
    splitter.split(&measured_left(&sofa, unit(30.0, 10.0)), &mut minimum);
    let energy = |response: &[f32]| response.iter().map(|sample| sample * sample).sum::<f32>();
    let mut again = vec![0.0f32; length];
    for tenth in 0..=30 {
        let delay = 20.0 + tenth as f32 / 10.0;
        let found = splitter.split(&delayed(&minimum, delay), &mut again);
        assert!(
            (found - delay).abs() < 0.05,
            "delayed by {delay}, found {found}"
        );
        let error: f32 = again
            .iter()
            .zip(&minimum)
            .map(|(a, b)| (a - b).powi(2))
            .sum();
        assert!(
            error < 1e-3 * energy(&minimum),
            "delayed by {delay}: {}",
            error / energy(&minimum)
        );
    }
}

/// A minimum-phase response has the measured magnitude: every third octave
/// from 1 to 16 kHz within a hundredth of a decibel, at measured directions
/// all round.
#[test]
fn the_minimum_phase_response_has_the_measured_magnitude() {
    let sofa = open_sofa(SAMPLE_RATE);
    let length = sofa.filter_len();
    let mut splitter = MinimumPhase::new(length, SAMPLE_RATE);
    let mut minimum = vec![0.0f32; length];
    for (azimuth, elevation) in [
        (0.0, 0.0),
        (90.0, 0.0),
        (270.0, 0.0),
        (135.0, -30.0),
        (60.0, 50.0),
    ] {
        let measured = measured_left(&sofa, unit(azimuth, elevation));
        splitter.split(&measured, &mut minimum);
        let (wanted, got) = (band_levels_db(&measured), band_levels_db(&minimum));
        for band in 0..13 {
            assert!(
                (wanted[band] - got[band]).abs() < 0.01,
                "{azimuth}°, {elevation}°, {} Hz: {:.3} against {:.3}",
                BAND_CENTRES_HZ[band],
                got[band],
                wanted[band]
            );
        }
    }
}

// ── The aligned set ──────────────────────────────────────────────────

/// Every aligned response is silent before the common sample, which is a
/// whole one, and from it on is its minimum-phase response, its tail cut
/// short by no more than a ten-thousandth of its energy.
#[test]
fn every_aligned_response_starts_at_the_common_sample() {
    let (sofa, hrirs) = loaded();
    let span = hrirs.filter_length;
    let common = hrirs.common_onset_samples;
    assert_eq!(common.fract(), 0.0);
    let common = common as usize;
    let mut splitter = MinimumPhase::new(span, SAMPLE_RATE);
    let mut minimum = vec![0.0f32; span];
    let energy = |response: &[f32]| response.iter().map(|sample| sample * sample).sum::<f32>();
    let directions = measured_directions(&sofa_path()).unwrap();
    for (index, direction) in directions.iter().enumerate() {
        splitter.split(&measured_left(&sofa, *direction), &mut minimum);
        let aligned = &hrirs.left[index * span..][..span];
        assert!(aligned[..common].iter().all(|sample| *sample == 0.0));
        assert_eq!(&aligned[common..], &minimum[..span - common]);
        let lost = energy(&minimum[span - common..]) / energy(&minimum);
        assert!(lost < 1e-4, "response {index}: {lost} of its energy cut");
    }
}

/// The delays given back are what the lines need to make each ear's
/// minimum-phase response sit where it lines up with the measured one: at a
/// measured direction, the blend's delay is that lag less the common onset,
/// and no earlier than the least the lines can give.
#[test]
fn at_a_measured_direction_the_delay_is_where_the_minimum_phase_response_lines_up() {
    let (sofa, hrirs) = loaded();
    let mut splitter = MinimumPhase::new(hrirs.filter_length, SAMPLE_RATE);
    let mut minimum = vec![0.0f32; hrirs.filter_length];
    let mut filter = Filter::new(hrirs.filter_length);
    let mut blended = BlendedHrir::new(hrirs.filter_length);
    for direction in measured_directions(&sofa_path()).unwrap() {
        sofa.filter_nointerp(direction[0], direction[1], direction[2], &mut filter);
        hrirs.fill(direction, &mut blended);
        let left = splitter.split(&filter.left, &mut minimum) - hrirs.common_onset_samples;
        let right = splitter.split(&filter.right, &mut minimum) - hrirs.common_onset_samples;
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
        // moved is a loss of several decibels in one third octave. Measured
        // −5.4 dB at worst (−15°); blending the measured waveforms instead
        // of their minimum-phase versions dug −10.8 at +15°.
        assert!(*worst > -6.0, "{elevation}°: worst at 8 kHz {worst:.1} dB");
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
    let mut minimum = vec![0.0f32; hrirs.filter_length];
    let lag =
        MinimumPhase::new(hrirs.filter_length, SAMPLE_RATE).split(&measured.left, &mut minimum);
    assert!((blended.left_delay_samples - (lag - hrirs.common_onset_samples)).abs() < 1e-3);
}

/// Where the cross-correlation of `later` with `earlier` peaks, in samples,
/// between samples by the parabola through the peak.
fn correlation_lag(earlier: &[f32], later: &[f32], largest: usize) -> f32 {
    let correlation: Vec<f32> = (0..=largest)
        .map(|lag| earlier.iter().zip(&later[lag..]).map(|(a, b)| a * b).sum())
        .collect();
    let peak = (0..correlation.len())
        .max_by(|a, b| correlation[*a].total_cmp(&correlation[*b]))
        .unwrap();
    if peak == 0 || peak == largest {
        return peak as f32;
    }
    let (before, at, after) = (
        correlation[peak - 1],
        correlation[peak],
        correlation[peak + 1],
    );
    peak as f32 + 0.5 * (before - after) / (before - 2.0 * at + after)
}

/// The ears' time difference at the side is close to the measured one by
/// cross-correlation, 34.7 samples (0.72 ms) for this head, the ear in
/// shadow hearing the low frequencies later than its first sound. Each
/// ear's delay is where its own minimum-phase response lines up with its
/// measured one: 32.6 samples apart, 43 µs short, under the 90 µs that is
/// just noticeable (BBC WHP254). The first onsets the delays were before
/// came to 29.4, 110 µs short.
#[test]
fn at_the_side_the_ears_differ_by_the_measured_time_difference() {
    let (sofa, hrirs) = loaded();
    let mut measured = Filter::new(sofa.filter_len());
    sofa.filter_nointerp(0.0, 1.0, 0.0, &mut measured);
    let measured_difference = correlation_lag(&measured.left, &measured.right, 60);
    let mut blended = BlendedHrir::new(hrirs.filter_length);
    hrirs.fill([0.0, 1.0, 0.0], &mut blended);
    let difference = blended.right_delay_samples - blended.left_delay_samples;
    assert!(
        ((difference - measured_difference) / SAMPLE_RATE).abs() < 90e-6,
        "{difference} samples against the measured {measured_difference}"
    );
    let milliseconds = difference / SAMPLE_RATE * 1000.0;
    assert!((0.65..0.8).contains(&milliseconds), "{milliseconds:.3} ms");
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

// ── Leave one row out: what a blend between rows should have been ─────

/// Grid of the fine spectra: 1/24 octave from 2 to 16 kHz.
const FINE_STEPS: usize = 73;

/// `response`'s level on the 1/24-octave grid from 2 kHz, each point the
/// mean power over its own 1/24 octave, dB.
fn fine_levels_db(response: &[f32]) -> Vec<f64> {
    let size = 4096;
    let mut planner = RealFftPlanner::<f32>::new();
    let forward = planner.plan_fft_forward(size);
    let mut time = forward.make_input_vec();
    time[..response.len()].copy_from_slice(response);
    let mut spectrum = forward.make_output_vec();
    forward.process(&mut time, &mut spectrum).unwrap();
    let bin_hz = SAMPLE_RATE as f64 / size as f64;
    let half = 2f64.powf(1.0 / 48.0);
    (0..FINE_STEPS)
        .map(|step| {
            let centre = 2000.0 * 2f64.powf(step as f64 / 24.0);
            let lowest = (centre / half / bin_hz).round() as usize;
            let highest = ((centre * half / bin_hz).round() as usize).max(lowest);
            let power: f64 = (lowest..=highest)
                .map(|bin| spectrum[bin].norm_sqr() as f64)
                .sum::<f64>()
                / (highest - lowest + 1) as f64;
            10.0 * power.max(1e-20).log10()
        })
        .collect()
}

fn rms_difference(a: &[f64], b: &[f64]) -> f64 {
    (a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f64>() / a.len() as f64).sqrt()
}

/// With one row of the shipped set left out, its directions answered from
/// the rows either side (20° apart, twice the set's spacing): the blend of
/// minimum-phase responses comes closer to what was measured there than the
/// blend of the measured responses moved to a common start, on average and
/// at worst. RMS dB over 2–16 kHz on a 1/24-octave grid, both ears.
///
/// Measured: minimum phase 2.07 dB on average over the rows and 6.26 at
/// worst; the measured waveforms moved to where their minimum-phase
/// responses start 2.60 and 7.96. Moved instead to their first onsets, as
/// the set was aligned before, they came to 2.24 and 7.98. Summing two measured
/// responses cancels where their pinna reflections meet out of phase, which
/// digs notches neither direction has; minimum-phase responses sum much as
/// their magnitudes do (blending the log magnitudes themselves came within
/// 0.1 dB of them, and warping the spectra to move the notches did no
/// better).
#[test]
fn minimum_phase_blends_come_closer_to_a_left_out_row() {
    let (sofa, hrirs) = loaded();
    let directions = measured_directions(&sofa_path()).unwrap();
    let span = hrirs.filter_length;
    let mut splitter = MinimumPhase::new(span, SAMPLE_RATE);
    let mut minimum = vec![0.0f32; span];
    let mut filter = Filter::new(span);
    // The measured responses, each moved to start where its minimum-phase
    // one does: the waveforms aligned as well as they can be.
    let mut measured_aligned: [Vec<f32>; 2] = [Vec::new(), Vec::new()];
    let mut truths: [Vec<Vec<f64>>; 2] = [Vec::new(), Vec::new()];
    for direction in &directions {
        sofa.filter_nointerp(direction[0], direction[1], direction[2], &mut filter);
        for (ear, response) in [&filter.left, &filter.right].into_iter().enumerate() {
            let lag = splitter.split(response, &mut minimum);
            measured_aligned[ear].extend(delayed(response, hrirs.common_onset_samples - lag));
            truths[ear].push(fine_levels_db(response));
        }
    }
    // The pole below, which nothing measured, is the loaded set's for both.
    let pole = directions.len() * span;
    measured_aligned[0].extend_from_slice(&hrirs.left[pole..][..span]);
    measured_aligned[1].extend_from_slice(&hrirs.right[pole..][..span]);
    let elevation_of =
        |direction: &[f32; 3]| direction[2].clamp(-1.0, 1.0).asin().to_degrees().round() as i32;
    let mut means = [0.0f64; 2];
    let mut worst = [0.0f64; 2];
    let rows = [-30, -20, -10, 0, 10, 20, 30, 40, 50, 60];
    for left_out in rows {
        let kept: Vec<usize> = (0..directions.len())
            .filter(|&index| elevation_of(&directions[index]) != left_out)
            .collect();
        let mut kept_directions: Vec<[f32; 3]> =
            kept.iter().map(|&index| directions[index]).collect();
        kept_directions.push([0.0, 0.0, -1.0]);
        let triangulation = Triangulation::of(&kept_directions);
        let (mut totals, mut count) = ([0.0f64; 2], 0);
        for (index, direction) in directions.iter().enumerate() {
            if elevation_of(direction) != left_out {
                continue;
            }
            let blend = triangulation.blend(*direction);
            for ear in 0..2 {
                let candidates = [
                    &measured_aligned[ear],
                    if ear == 0 { &hrirs.left } else { &hrirs.right },
                ];
                for (method, responses) in candidates.into_iter().enumerate() {
                    let mut sum = vec![0.0f32; span];
                    for (corner, weight) in blend.corners.iter().zip(blend.weights) {
                        let source = kept.get(*corner).copied().unwrap_or(directions.len());
                        for (total, value) in
                            sum.iter_mut().zip(&responses[source * span..][..span])
                        {
                            *total += weight * value;
                        }
                    }
                    let error = rms_difference(&fine_levels_db(&sum), &truths[ear][index]);
                    totals[method] += error;
                    worst[method] = worst[method].max(error);
                }
                count += 1;
            }
        }
        eprintln!(
            "row {left_out:3}: measured waveforms {:.2} dB, minimum phase {:.2} dB",
            totals[0] / count as f64,
            totals[1] / count as f64
        );
        for method in 0..2 {
            means[method] += totals[method] / count as f64 / rows.len() as f64;
        }
    }
    eprintln!(
        "mean {:.2} against {:.2}; worst {:.2} against {:.2}",
        means[0], means[1], worst[0], worst[1]
    );
    assert!(
        means[1] < means[0] - 0.1,
        "mean {:.2} against {:.2}",
        means[1],
        means[0]
    );
    assert!(
        worst[1] < worst[0] - 1.0,
        "worst {:.2} against {:.2}",
        worst[1],
        worst[0]
    );
}
