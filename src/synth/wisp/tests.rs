use super::*;

const SAMPLE_RATE: f32 = 48_000.0;
/// One audio buffer of 480 frames at 48 kHz.
const BUFFER_SECONDS: f32 = 0.01;

fn wisp() -> WispSource {
    WispSource::new(Vec3::new(10.0, 20.0, 0.0), 7)
}

/// Fly for `seconds`, calling `visit` after every buffer.
fn fly(source: &mut WispSource, seconds: f32, mut visit: impl FnMut(&WispSource)) {
    let buffers = (seconds / BUFFER_SECONDS) as usize;
    for _ in 0..buffers {
        source.tick(BUFFER_SECONDS);
        visit(source);
    }
}

/// Dominant amplitude-modulation rate of a signal: the frequency between
/// 30 and 120 Hz (in 0.1 Hz steps) with the most energy in its rectified
/// envelope. A direct Fourier projection; an autocorrelation peak wandered
/// by ±1.5 Hz on the noise.
fn modulation_rate_hz(samples: &[f32]) -> f32 {
    let envelope: Vec<f32> = samples.iter().map(|x| x.abs()).collect();
    let mean = envelope.iter().sum::<f32>() / envelope.len() as f32;
    let mut best_rate = 0.0f32;
    let mut best_power = f32::MIN;
    for step in 300..=1200 {
        let rate = step as f32 * 0.1;
        let (mut real, mut imaginary) = (0.0f64, 0.0f64);
        for (index, value) in envelope.iter().enumerate() {
            let angle = (TAU * rate * index as f32 / SAMPLE_RATE) as f64;
            real += (value - mean) as f64 * angle.cos();
            imaginary += (value - mean) as f64 * angle.sin();
        }
        let power = (real * real + imaginary * imaginary) as f32;
        if power > best_power {
            best_power = power;
            best_rate = rate;
        }
    }
    best_rate
}

fn render(source: &mut WispSource, seconds: f32) -> Vec<f32> {
    (0..(seconds * SAMPLE_RATE) as usize)
        .map(|_| source.next_sample(SAMPLE_RATE))
        .collect()
}

#[test]
fn wing_rate_runs_from_hover_to_dart() {
    assert_eq!(wing_rate_hz(0.0), 48.0);
    assert_eq!(wing_rate_hz(1.0), 82.0);
    assert_eq!(wing_rate_hz(0.5), 65.0);
    // Out-of-range speeds are clamped, not extrapolated.
    assert_eq!(wing_rate_hz(-1.0), 48.0);
    assert_eq!(wing_rate_hz(3.0), 82.0);
}

/// The audible wing pulse really is at the wingbeat rate: 48 Hz hovering,
/// 82 Hz at full speed. Measured on the rendered signal, with the hum
/// off so only the wings remain.
#[test]
fn wing_pulse_matches_wingbeat_rate_at_hover_and_dart() {
    for (speed_fraction, expected_hz) in [(0.0, 48.0), (1.0, 82.0)] {
        let mut source = wisp();
        source.hum_gain = 0.0;
        source.speed_fraction = speed_fraction;
        let samples = render(&mut source, 2.0);
        let measured = modulation_rate_hz(&samples);
        assert!(
            (measured - expected_hz).abs() < 1.0,
            "speed {speed_fraction}: measured {measured:.1} Hz, expected {expected_hz} Hz"
        );
    }
}

/// A dart is brighter than a hover. Zero-crossing rate is a simple proxy
/// for where the energy sits: more crossings per second = brighter.
#[test]
fn wings_are_brighter_in_a_dart() {
    let crossings_per_second = |speed_fraction: f32| -> f32 {
        let mut source = wisp();
        source.hum_gain = 0.0;
        source.speed_fraction = speed_fraction;
        let samples = render(&mut source, 2.0);
        let crossings = samples
            .windows(2)
            .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
            .count();
        crossings as f32 / 2.0
    };
    let hover = crossings_per_second(0.0);
    let dart = crossings_per_second(1.0);
    eprintln!("wing brightness: hover {hover:.0} crossings/s, dart {dart:.0} crossings/s");
    assert!(
        dart > hover * 1.25,
        "dart ({dart:.0}/s) should be clearly brighter than hover ({hover:.0}/s)"
    );
}

/// Ten minutes of flight stays inside the territory: within `range`
/// horizontally (plus overshoot and hover drift) and between the height
/// limits.
#[test]
fn flight_stays_inside_its_territory() {
    let mut source = wisp();
    let anchor = source.position;
    let margin = 0.6;
    let (range, min_height, max_height) = (source.range, source.min_height, source.max_height);
    fly(&mut source, 600.0, |wisp| {
        let offset = wisp.position() - anchor;
        let horizontal = (offset.x * offset.x + offset.y * offset.y).sqrt();
        assert!(horizontal <= range + margin, "strayed to {horizontal:.2} m");
        assert!(
            offset.z >= min_height - margin && offset.z <= max_height + margin,
            "height {:.2} m outside [{min_height}, {max_height}]",
            offset.z
        );
    });
}

/// The wisp never exceeds its top speed and never jumps: each buffer moves
/// it at most max_speed × dt.
#[test]
fn flight_is_continuous_and_speed_limited() {
    let mut source = wisp();
    let max_speed = source.max_speed;
    let mut previous = source.position();
    fly(&mut source, 300.0, |wisp| {
        let step = wisp.position().distance_to(previous);
        assert!(
            step <= max_speed * BUFFER_SECONDS + 1e-4,
            "moved {step:.4} m in one buffer"
        );
        assert!(wisp.speed() <= max_speed + 1e-4);
        previous = wisp.position();
    });
}

/// It both hovers and darts, and it covers its territory instead of
/// loitering in one corner.
#[test]
fn flight_alternates_hovering_and_darting_across_the_territory() {
    let mut source = wisp();
    let anchor = source.position;
    let mut hovering_buffers = 0usize;
    let mut darting_buffers = 0usize;
    let mut quadrants = [false; 4];
    let mut total = 0usize;
    let max_speed = source.max_speed;
    fly(&mut source, 300.0, |wisp| {
        total += 1;
        if wisp.speed() < 0.5 {
            hovering_buffers += 1;
        }
        if wisp.speed() > 0.5 * max_speed {
            darting_buffers += 1;
        }
        let offset = wisp.position() - anchor;
        let quadrant = (offset.x >= 0.0) as usize + 2 * (offset.y >= 0.0) as usize;
        quadrants[quadrant] = true;
    });
    let hovering = hovering_buffers as f32 / total as f32;
    let darting = darting_buffers as f32 / total as f32;
    assert!(
        hovering > 0.2,
        "hovered only {:.0}% of the time",
        hovering * 100.0
    );
    assert!(
        darting > 0.05,
        "darted only {:.0}% of the time",
        darting * 100.0
    );
    assert!(
        quadrants.iter().all(|seen| *seen),
        "quadrants visited: {quadrants:?}"
    );
}

/// The sound follows the flight: the speed the synth hears tracks the real
/// speed, reaching most of the way up in a dart and falling back in a hover.
#[test]
fn sound_speed_follows_flight_speed() {
    let mut source = wisp();
    let mut highest = 0.0f32;
    let mut lowest = 1.0f32;
    fly(&mut source, 120.0, |wisp| {
        highest = highest.max(wisp.speed_fraction);
        lowest = lowest.min(wisp.speed_fraction);
        assert!((0.0..=1.0).contains(&wisp.speed_fraction));
    });
    assert!(highest > 0.7, "never sounded like a dart: {highest:.2}");
    assert!(lowest < 0.1, "never sounded like a hover: {lowest:.2}");
}

/// Output stays inside ±1 and finite through a minute of real flight.
#[test]
fn output_is_bounded_while_flying() {
    let mut source = wisp();
    let mut peak = 0.0f32;
    let mut energy = 0.0f32;
    for _ in 0..6000 {
        source.tick(BUFFER_SECONDS);
        for _ in 0..480 {
            let sample = source.next_sample(SAMPLE_RATE);
            assert!(sample.is_finite());
            peak = peak.max(sample.abs());
            energy += sample * sample;
        }
    }
    assert!(peak <= 1.0, "peak {peak}");
    assert!(energy > 0.0, "wisp rendered silence");
}

#[test]
fn same_seed_gives_the_same_flight_and_sound() {
    let run = |seed: u64| -> (Vec3, f32) {
        let mut source = WispSource::new(Vec3::ZERO, seed);
        let mut sum = 0.0f32;
        for _ in 0..500 {
            source.tick(BUFFER_SECONDS);
            for _ in 0..480 {
                sum += source.next_sample(SAMPLE_RATE);
            }
        }
        (source.position(), sum)
    };
    let (position_a, sum_a) = run(11);
    let (position_b, sum_b) = run(11);
    let (position_c, _) = run(12);
    assert_eq!(position_a.x, position_b.x);
    assert_eq!(sum_a, sum_b);
    assert!(
        position_a.distance_to(position_c) > 1e-3,
        "seeds should differ"
    );
}

use crate::synth::test_support::{
    averaged_power_spectrum, band_density_db, mean, render as render_at, root_mean_square,
};

/// Amplitude of the sinusoidal component at `frequency_hz`, by direct
/// Fourier projection over a whole number of its periods.
fn amplitude_at(samples: &[f32], sample_rate: f32, frequency_hz: f32) -> f32 {
    let (mut real, mut imaginary) = (0.0_f64, 0.0_f64);
    for (index, &value) in samples.iter().enumerate() {
        let angle = (TAU * frequency_hz * index as f32 / sample_rate) as f64;
        real += value as f64 * angle.cos();
        imaginary += value as f64 * angle.sin();
    }
    (2.0 * (real * real + imaginary * imaginary).sqrt() / samples.len() as f64) as f32
}

/// Hum = sum over h = 2..5 of sin(h phase) / h, scaled by
/// hum_gain (0.4 + 0.6 speed): at rest each harmonic has amplitude
/// 0.18 * 0.4 / h and the fundamental is absent. Frequencies are exact
/// multiples of the 48 Hz wingbeat.
#[test]
fn hum_is_harmonics_two_to_five_of_the_wingbeat_with_one_over_h_amplitude() {
    for sample_rate in [44_100.0_f32, 48_000.0, 96_000.0] {
        let mut source = wisp();
        source.wing_gain = 0.0;
        let samples = render_at(2.0, sample_rate, |rate| source.next_sample(rate));
        for harmonic in 2..=5 {
            let expected = 0.18 * 0.4 / harmonic as f32;
            let measured = amplitude_at(&samples, sample_rate, 48.0 * harmonic as f32);
            assert!(
                (measured - expected).abs() < 0.0015,
                "{sample_rate} Hz, harmonic {harmonic}: {measured:.4}, expected {expected:.4}"
            );
        }
        assert!(
            amplitude_at(&samples, sample_rate, 48.0) < 0.001,
            "fundamental present"
        );
        assert!(
            amplitude_at(&samples, sample_rate, 72.0) < 0.001,
            "inharmonic energy"
        );
    }
}

/// Phase advances 2 pi f / sample_rate per sample and wraps into
/// [0, 2 pi) without drifting: 4800 samples at 48 Hz / 48 kHz is exactly
/// 4.8 radians x ... = 48 full cycles ... check the residual phase.
#[test]
fn wing_phase_advances_by_two_pi_f_over_rate_and_wraps() {
    for sample_rate in [44_100.0_f32, 48_000.0, 96_000.0] {
        let mut source = wisp();
        source.speed_fraction = 0.0;
        let samples = 10_000usize;
        for _ in 0..samples {
            source.next_sample(sample_rate);
            assert!((0.0..TAU).contains(&source.wing_phase));
        }
        let expected = (TAU as f64 * 48.0 * samples as f64 / sample_rate as f64) % TAU as f64;
        let difference = (source.wing_phase as f64 - expected).abs();
        let difference = difference.min(TAU as f64 - difference);
        assert!(
            difference < 0.02,
            "{sample_rate} Hz: phase {} vs {expected}",
            source.wing_phase
        );
    }
}

/// Power of the rectified envelope at `rate_hz` (Fourier projection).
fn envelope_power(samples: &[f32], sample_rate: f32, rate_hz: f32) -> f64 {
    let envelope: Vec<f32> = samples.iter().map(|value| value.abs()).collect();
    let level = envelope.iter().sum::<f32>() / envelope.len() as f32;
    let centred: Vec<f32> = envelope.iter().map(|value| value - level).collect();
    let amplitude = amplitude_at(&centred, sample_rate, rate_hz) as f64;
    amplitude * amplitude
}

/// The wing pulse sits at the wingbeat rate at every host rate: 48 Hz
/// hovering, 82 Hz in a dart, and not at neighbouring frequencies.
#[test]
fn wing_pulse_rate_is_independent_of_sample_rate() {
    for sample_rate in [44_100.0_f32, 96_000.0] {
        for (speed_fraction, expected_hz) in [(0.0, 48.0), (1.0, 82.0)] {
            let mut source = wisp();
            source.hum_gain = 0.0;
            source.speed_fraction = speed_fraction;
            let samples = render_at(1.0, sample_rate, |rate| source.next_sample(rate));
            let at_rate = envelope_power(&samples, sample_rate, expected_hz);
            for neighbour in [expected_hz - 9.0, expected_hz + 9.0] {
                assert!(
                    at_rate > 8.0 * envelope_power(&samples, sample_rate, neighbour),
                    "{sample_rate} Hz, speed {speed_fraction}: pulse not at {expected_hz} Hz"
                );
            }
        }
    }
}

/// The whirr is a band-passed noise: highpass at 700 Hz, two lowpass
/// stages at 1.8 kHz (hover). Below 700 Hz it is a 6 dB/oct skirt. Were
/// the highpass left at its 48 kHz construction, at 96 kHz its corner
/// would silently become 1.4 kHz (measured before the fix: the 300-600 Hz
/// vs 2-3 kHz balance moved by 3.6 dB at a fixed wing speed).
#[test]
fn whirr_low_cut_is_sample_rate_independent() {
    let low_to_mid_db = |sample_rate: f32| {
        let mut source = wisp();
        source.hum_gain = 0.0;
        source.speed_fraction = 0.5;
        // Hold the wings steady: no pulse, just the band-passed noise.
        let mut samples = Vec::new();
        for _ in 0..(6.0 * sample_rate) as usize {
            source.wing_phase = std::f32::consts::PI; // cos = -1: pulse = 1
            samples.push(source.next_sample(sample_rate));
        }
        let spectrum = averaged_power_spectrum(&samples);
        band_density_db(&spectrum, sample_rate, 300.0, 600.0)
            - band_density_db(&spectrum, sample_rate, 2_000.0, 3_000.0)
    };
    let difference = (low_to_mid_db(96_000.0) - low_to_mid_db(48_000.0)).abs();
    assert!(
        difference < 1.5,
        "low-cut moved the 300-600 Hz balance by {difference:.1} dB"
    );
}

/// Same measurement at 48 kHz: the one-pole 700 Hz highpass and the
/// two-pole 1.8 kHz lowpass shape a band: strongest around 1-2.5 kHz,
/// about 7 dB down at 100-200 Hz and 20+ dB down at 8-12 kHz.
#[test]
fn whirr_is_a_band_peaking_in_the_low_kilohertz() {
    let mut source = wisp();
    source.hum_gain = 0.0;
    source.speed_fraction = 0.0;
    let mut samples = Vec::new();
    for _ in 0..(6.0 * SAMPLE_RATE) as usize {
        source.wing_phase = std::f32::consts::PI;
        samples.push(source.next_sample(SAMPLE_RATE));
    }
    let spectrum = averaged_power_spectrum(&samples);
    let low = band_density_db(&spectrum, SAMPLE_RATE, 100.0, 200.0);
    let peak_band = band_density_db(&spectrum, SAMPLE_RATE, 1_000.0, 2_500.0);
    let high = band_density_db(&spectrum, SAMPLE_RATE, 8_000.0, 12_000.0);
    assert!(peak_band > low + 5.0, "peak {peak_band:.1} vs low {low:.1}");
    assert!(
        peak_band > high + 15.0,
        "peak {peak_band:.1} vs high {high:.1}"
    );
}

/// Targets are uniform over the disc's area (radius = range sqrt(u)) and
/// uniform in height: E[r^2] = range^2 / 2, E[height] = mid height.
#[test]
fn new_targets_are_uniform_over_the_territory() {
    let mut source = wisp();
    let draws = 40_000;
    let (mut radius_squared, mut height_sum, mut x_sum, mut y_sum) =
        (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for _ in 0..draws {
        source.choose_target();
        let target = source.target;
        let horizontal = (target.x * target.x + target.y * target.y) as f64;
        assert!(horizontal.sqrt() <= source.range as f64 + 1e-4);
        assert!(target.z >= source.min_height && target.z <= source.max_height);
        radius_squared += horizontal;
        height_sum += target.z as f64;
        x_sum += target.x as f64;
        y_sum += target.y as f64;
    }
    let draws = draws as f64;
    let expected_radius_squared = (source.range as f64).powi(2) / 2.0;
    assert!((radius_squared / draws / expected_radius_squared - 1.0).abs() < 0.03);
    assert!(
        (height_sum / draws - 1.8).abs() < 0.03,
        "mean height {}",
        height_sum / draws
    );
    assert!(
        (x_sum / draws).abs() < 0.08 && (y_sum / draws).abs() < 0.08,
        "targets lean to one side"
    );
}

/// Semi-implicit Euler: velocity is updated first, then the offset moves
/// by the new velocity x dt, exactly.
#[test]
fn position_integrates_velocity_exactly_each_tick() {
    let mut source = wisp();
    for _ in 0..2_000 {
        let before = source.offset;
        source.tick(BUFFER_SECONDS);
        let moved = source.offset - before;
        let expected = source.velocity * BUFFER_SECONDS;
        assert!(moved.distance_to(expected) < 1e-5);
    }
}

/// From rest a far target pulls with k d = 14 x 6 = 84 m/s^2 against
/// damping 6.5 v: the uncapped terminal speed is 12.9 m/s, so the 7 m/s cap
/// is what limits a dart, and the dart saturates exactly at the cap.
#[test]
fn dart_speed_saturates_at_max_speed() {
    let mut source = wisp();
    source.offset = Vec3::new(0.0, 0.0, 1.2);
    source.target = Vec3::new(6.0, 0.0, 1.2);
    source.hover_remaining = 1.0e9;
    let mut fastest = 0.0_f32;
    for _ in 0..200 {
        source.tick(BUFFER_SECONDS);
        fastest = fastest.max(source.speed());
    }
    assert!(
        (fastest - source.max_speed).abs() < 1e-3,
        "top speed {fastest}"
    );
}

/// Arrival: damping ratio zeta = 6.5 / (2 sqrt 14) = 0.87, so the spring
/// is slightly under-damped and overshoots by only exp(-pi zeta /
/// sqrt(1 - zeta^2)) = 0.4 % of the move (no visible bounce).
#[test]
fn spring_is_slightly_underdamped() {
    let zeta = SPRING_DAMPING / (2.0 * SPRING_STIFFNESS.sqrt());
    assert!((zeta - 0.868).abs() < 0.001);
    assert!(zeta < 1.0 && zeta > 0.8);
    let overshoot = (-std::f32::consts::PI * zeta / (1.0 - zeta * zeta).sqrt()).exp();
    assert!((overshoot - 0.0041).abs() < 0.0005, "overshoot {overshoot}");
}

/// After a settling move the wisp ends up within the hover drift
/// (0.12 m x sqrt 3) of its target whatever the control rate.
#[test]
fn settled_position_does_not_depend_on_the_tick_rate() {
    let settle = |dt: f32| {
        let mut source = wisp();
        source.offset = Vec3::new(0.0, 0.0, 1.2);
        source.target = Vec3::new(3.0, -2.0, 2.0);
        source.hover_remaining = 1.0e9;
        for _ in 0..(4.0 / dt) as usize {
            source.tick(dt);
        }
        source.offset
    };
    let reference = settle(0.005);
    for dt in [0.01, 0.02, 0.05] {
        let offset = settle(dt);
        assert!(
            offset.distance_to(reference) < 0.25,
            "dt {dt}: {offset:?} vs {reference:?}"
        );
        assert!(offset.distance_to(Vec3::new(3.0, -2.0, 2.0)) < 0.4);
    }
}

/// Every hover lasts hover_time_min..max seconds (the countdown only runs
/// while within the arrival distance), so the interval between new targets
/// is at least the shortest hover.
#[test]
fn hovers_last_at_least_the_minimum_hover_time() {
    let mut source = wisp();
    let mut last_target = source.target;
    let mut last_change = 0.0_f32;
    let mut clock = 0.0_f32;
    let mut intervals = Vec::new();
    for _ in 0..(300.0 / BUFFER_SECONDS) as usize {
        source.tick(BUFFER_SECONDS);
        clock += BUFFER_SECONDS;
        if source.target.distance_to(last_target) > 1e-6 {
            intervals.push(clock - last_change);
            last_change = clock;
            last_target = source.target;
        }
    }
    assert!(
        intervals.len() > 30,
        "only {} darts in 300 s",
        intervals.len()
    );
    let shortest = intervals.iter().cloned().fold(f32::MAX, f32::min);
    assert!(
        shortest >= source.hover_time_min - 0.02,
        "shortest {shortest}"
    );
    let mean_interval = intervals.iter().sum::<f32>() / intervals.len() as f32;
    // 1.9 s mean hover plus travel.
    assert!((2.0..6.0).contains(&mean_interval), "mean {mean_interval}");
}

#[test]
fn tick_ignores_non_positive_time_steps_and_survives_huge_ones() {
    let mut source = wisp();
    let before = (source.offset, source.velocity);
    source.tick(0.0);
    source.tick(-1.0);
    assert_eq!((source.offset, source.velocity), before);
    for _ in 0..400 {
        source.tick(0.25);
        assert!(source.offset.x.is_finite() && source.speed() <= source.max_speed + 1e-3);
    }
    let anchor = source.position;
    assert!((source.position() - anchor - source.motion_offset()).length() < 1e-6);
}

#[test]
fn rms_is_roughly_stable_across_sample_rates() {
    let rms = |sample_rate: f32| {
        let mut source = wisp();
        source.speed_fraction = 0.3;
        let samples = render_at(4.0, sample_rate, |rate| source.next_sample(rate));
        (root_mean_square(&samples), mean(&samples))
    };
    let (low, _) = rms(48_000.0);
    let (high, dc) = rms(96_000.0);
    // Measured 1.00 (it read 0.86 before the wing noise kept its density
    // per Hz and the highpass was retuned).
    assert!(
        (0.7..1.3).contains(&(high / low)),
        "RMS ratio {}",
        high / low
    );
    assert!(dc.abs() < 0.01);
}

/// What changes while it flies reaches it: its top speed and how long it
/// hovers, each kept in range, and master gain 0 silences it.
#[test]
fn its_speed_hovering_and_gain_change_while_it_flies() {
    use atrium_core::commands::SynthParam;
    use atrium_core::source::SoundSource;
    let mut wisp = WispSource::new(Vec3::ZERO, 5);
    wisp.set_synth_param(SynthParam::MaxSpeed, 2.0);
    wisp.set_synth_param(SynthParam::HoverTimeMin, 0.2);
    wisp.set_synth_param(SynthParam::HoverTimeMax, 0.1);
    assert_eq!(
        (wisp.max_speed, wisp.hover_time_min, wisp.hover_time_max),
        (2.0, 0.2, 0.2),
        "the longest hover is never shorter than the shortest"
    );
    for _ in 0..240_000 {
        wisp.next_sample(48_000.0);
        wisp.tick(1.0 / 48_000.0);
        assert!(
            wisp.speed() <= 2.0 + 1e-3,
            "it flies faster than it was told"
        );
    }
    wisp.set_synth_param(SynthParam::MasterGain, 0.0);
    let energy: f32 = (0..9_600).map(|_| wisp.next_sample(48_000.0).powi(2)).sum();
    assert_eq!(energy, 0.0);
}

/// Anchored at a listener's feet with a small territory and a column it
/// keeps clear (`sources/creatures/wisp-close.yaml`), the wisp spends most of
/// its time inside 1.2 m of the ears, where the near-field correction is in
/// the signal, never closer than its inner radius allows, and now and then
/// flies out past 2 m, so near and far can be heard against each other.
#[test]
fn a_close_wisp_stays_near_the_head_and_sometimes_leaves() {
    let mut source = WispSource::new(Vec3::new(0.0, 0.0, 0.0), 1);
    source.range = 0.9;
    source.inner_range = 0.25;
    source.far_range = 3.0;
    source.far_chance = 0.15;
    source.min_height = 0.9;
    source.max_height = 1.6;
    source.max_speed = 1.2;
    source.hover_time_min = 1.0;
    source.hover_time_max = 4.0;
    let ears = Vec3::new(0.0, 0.0, 1.2);
    let (mut buffers, mut near, mut far) = (0usize, 0usize, 0usize);
    let mut closest = f32::INFINITY;
    let mut closest_horizontal = f32::INFINITY;
    fly(&mut source, 1800.0, |wisp| {
        let offset = wisp.position() - ears;
        let distance = offset.length();
        buffers += 1;
        if distance < 1.2 {
            near += 1;
        }
        if distance > 2.0 {
            far += 1;
        }
        closest = closest.min(distance);
        closest_horizontal =
            closest_horizontal.min((offset.x * offset.x + offset.y * offset.y).sqrt());
    });
    let near_share = near as f32 / buffers as f32;
    let far_share = far as f32 / buffers as f32;
    eprintln!(
        "close wisp, 30 min: inside 1.2 m {:.0} %, past 2 m {:.0} %, closest {closest:.2} m (horizontal {closest_horizontal:.2} m)",
        near_share * 100.0,
        far_share * 100.0
    );
    assert!(
        near_share > 0.6,
        "inside 1.2 m only {:.0} %",
        near_share * 100.0
    );
    assert!(far_share > 0.03, "past 2 m only {:.1} %", far_share * 100.0);
    assert!(
        closest_horizontal >= 0.25 - 1e-4,
        "came within {closest_horizontal:.3} m of the axis"
    );
}
