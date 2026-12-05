use super::*;

// ── Pre-delay from room geometry: the handoff ──────────────────────

/// The pre-delay at 48 kHz, in milliseconds, of a box `size` long.
fn pre_delay_ms(size: Vec3) -> f32 {
    let mut fdn = FdnReverbStage::new();
    fdn.compute_pre_delay(48000.0, Vec3::ZERO, size, 343.42);
    fdn.pre_delay_samples as f32 / 48.0
}

/// 10 m cube: the last first-order reflection is 10 m / 343.42 m/s =
/// 29.12 ms late, the shortest line 1249/48000 = 26.02 ms, so the
/// pre-delay is 3.10 ms (148 samples).
#[test]
fn pre_delay_10m_cube() {
    let actual = pre_delay_ms(Vec3::new(10.0, 10.0, 10.0));
    assert!((actual - 3.10).abs() < 0.03, "{actual:.2} ms");
}

/// The 6 × 4 × 3 m atrium's reflections end at 17.47 ms, before the
/// shortest line's 26.02 ms: no pre-delay, the tail as early as it can be.
#[test]
fn pre_delay_small_room() {
    assert_eq!(pre_delay_ms(Vec3::new(6.0, 4.0, 3.0)), 0.0);
}

/// A longer room hands over later: 20 m against 30 m long, 32.22 against
/// 61.34 ms.
#[test]
fn pre_delay_varies_with_room_size() {
    let shorter = pre_delay_ms(Vec3::new(20.0, 15.0, 10.0));
    let longer = pre_delay_ms(Vec3::new(30.0, 15.0, 10.0));
    assert!((shorter - 32.22).abs() < 0.03, "{shorter:.2} ms");
    assert!((longer - 61.34).abs() < 0.03, "{longer:.2} ms");
}

#[test]
fn pre_delay_degenerate_room_uses_fallback() {
    let mut fdn = FdnReverbStage::new();
    // No extent → the 20 ms fallback.
    fdn.compute_pre_delay(48000.0, Vec3::ZERO, Vec3::ZERO, 343.42);
    let expected_samples = (PRE_DELAY_FALLBACK_SECONDS * 48000.0) as usize;
    assert_eq!(
        fdn.pre_delay_samples, expected_samples,
        "degenerate room should use fallback pre-delay"
    );
}

// ── HF decay from materials (Phase 4B) ────────────────────────────

#[test]
fn hard_walls_rt60_ratio_near_unity() {
    // Hard walls have nearly uniform absorption across bands (0.02–0.05),
    // so RT60 at 500 Hz and 4 kHz should be similar (ratio near 1.0).
    let environment_min = Vec3::ZERO;
    let environment_max = Vec3::new(6.0, 4.0, 3.0);
    let (volume, _) = room_acoustics::room_geometry(environment_min, environment_max);
    let wall_areas = room_acoustics::wall_surface_areas(environment_min, environment_max);
    let atmosphere = AtmosphericParams::default();

    let rt60_low = room_acoustics::sabine_rt60_at_band(
        volume,
        &wall_areas,
        &TEST_ENVIRONMENT.wall_materials,
        &atmosphere,
        room_acoustics::MID_BAND_INDEX,
    );
    let rt60_high = room_acoustics::sabine_rt60_at_band(
        volume,
        &wall_areas,
        &TEST_ENVIRONMENT.wall_materials,
        &atmosphere,
        RT60_HIGH_BAND,
    );

    let ratio = rt60_high / rt60_low;
    // Hard walls: alpha at 500 Hz = 0.03, at 4 kHz = 0.05 + air absorption.
    // Ratio should be between 0.5 and 1.0 (close to 1 but air absorption pulls HF down).
    assert!(
        ratio > 0.4 && ratio < 1.0,
        "hard walls RT60 ratio should be near 1.0, got {ratio:.3} (low={rt60_low:.3}s, high={rt60_high:.3}s)"
    );
}

#[test]
fn carpet_walls_have_lower_hf_ratio() {
    // Carpet has much higher absorption at 4 kHz (0.40) vs 500 Hz (0.08),
    // so RT60_high / RT60_low should be significantly lower than hard walls.
    let environment_min = Vec3::ZERO;
    let environment_max = Vec3::new(6.0, 4.0, 3.0);
    let (volume, _) = room_acoustics::room_geometry(environment_min, environment_max);
    let wall_areas = room_acoustics::wall_surface_areas(environment_min, environment_max);
    let atmosphere = AtmosphericParams::default();

    let carpet_materials: [WallMaterial; 6] = std::array::from_fn(|_| WallMaterial::carpet());

    let rt60_low = room_acoustics::sabine_rt60_at_band(
        volume,
        &wall_areas,
        &carpet_materials,
        &atmosphere,
        room_acoustics::MID_BAND_INDEX,
    );
    let rt60_high = room_acoustics::sabine_rt60_at_band(
        volume,
        &wall_areas,
        &carpet_materials,
        &atmosphere,
        RT60_HIGH_BAND,
    );

    let ratio = rt60_high / rt60_low;
    assert!(
        ratio < 0.5,
        "carpet walls should have RT60_high/RT60_low < 0.5, got {ratio:.3} (low={rt60_low:.3}s, high={rt60_high:.3}s)"
    );
}

#[test]
fn fdn_init_uses_material_derived_damping() {
    // Verify that FDN init produces different damping for different materials.
    let environment_min = Vec3::ZERO;
    let environment_max = Vec3::new(6.0, 4.0, 3.0);

    let hard_environment =
        Environment::uniform(environment_min, environment_max, WallMaterial::HARD_WALL);
    let carpet_environment =
        Environment::uniform(environment_min, environment_max, WallMaterial::carpet());

    let layout = SpeakerLayout::new(&[], None, 2);
    let listener = Listener::new(Vec3::new(3.0, 2.0, 0.0), 0.0);

    let mut fdn_hard = FdnReverbStage::new();
    let ctx_hard = MixContext {
        listener: &listener,
        layout: &layout,
        sample_rate: 48000.0,
        channels: 2,
        environment: &hard_environment,
        master_gain: 1.0,
        render_channels: 2,
        reverb_input: None,
        measurement_mode: false,
    };
    fdn_hard.init(&ctx_hard);

    let mut fdn_carpet = FdnReverbStage::new();
    let ctx_carpet = MixContext {
        listener: &listener,
        layout: &layout,
        sample_rate: 48000.0,
        channels: 2,
        environment: &carpet_environment,
        master_gain: 1.0,
        render_channels: 2,
        reverb_input: None,
        measurement_mode: false,
    };
    fdn_carpet.init(&ctx_carpet);

    // Hard walls should have higher output normalization (less damping, more buildup)
    // than carpet walls (more damping, less buildup).
    assert!(
        fdn_hard.output_normalization < fdn_carpet.output_normalization,
        "hard walls should have lower output_norm (more energy buildup) than carpet: hard={}, carpet={}",
        fdn_hard.output_normalization, fdn_carpet.output_normalization
    );
}

/// The FDN initialised in `environment`, with `rt60_override`.
fn initialised(environment: &Environment, rt60_override: Option<f32>) -> FdnReverbStage {
    let layout = SpeakerLayout::new(&[], None, 2);
    let listener = Listener::new(environment.centre(), 0.0);
    let mut fdn = FdnReverbStage::with_config(FdnConfig {
        rt60_seconds: rt60_override,
        ..FdnConfig::default()
    });
    fdn.init(&MixContext {
        listener: &listener,
        layout: &layout,
        sample_rate: 48000.0,
        channels: 2,
        environment,
        master_gain: 1.0,
        render_channels: 2,
        reverb_input: None,
        measurement_mode: false,
    });
    fdn
}

/// The RT60 each line's filter gives at `frequency_hz`, from its per-pass
/// gain: inverting Jot's 10^(−3·delay/RT60).
fn line_rt60(fdn: &FdnReverbStage, line: usize, frequency_hz: f64) -> f64 {
    let gain = fdn.damping[line].gain(std::f64::consts::TAU * frequency_hz / 48_000.0);
    let delay_seconds = fdn.delays[line] as f64 / 48_000.0;
    -3.0 * delay_seconds / gain.log10()
}

/// Glass walls absorb bass (α 0.35 at 125 Hz, 0.18 at 500 Hz) and stone
/// does not (0.02, 0.03): in the atrium's 14 × 10 × 9 m box, glass walls
/// and roof over a stone floor, every line's bass decays in Sabine's 125 Hz
/// RT60 and its mids in the 500 Hz one, the bass the shorter; all stone,
/// the bass is the longer. With the atrium's own 1.6 s override the mids
/// take 1.6 s and the bass keeps the materials' ratio.
#[test]
fn glass_loses_its_bass_faster_than_stone() {
    let (low, high) = (Vec3::ZERO, Vec3::new(14.0, 10.0, 9.0));
    let mut glass = Environment::uniform(low, high, WallMaterial::glass());
    glass.wall_materials[crate::pipeline::environment::FLOOR_WALL_INDEX] = WallMaterial::stone();
    let stone = Environment::uniform(low, high, WallMaterial::stone());
    let sabine = |environment: &Environment, band: usize| {
        let (volume, _) = room_acoustics::room_geometry(environment.min, environment.max);
        f64::from(room_acoustics::sabine_rt60_at_band(
            volume,
            &room_acoustics::wall_surface_areas(environment.min, environment.max),
            &environment.wall_materials,
            &environment.atmosphere,
            band,
        ))
    };
    for (environment, bass_shorter) in [(&glass, true), (&stone, false)] {
        let bass = sabine(environment, RT60_BASS_BAND);
        let mids = sabine(environment, room_acoustics::MID_BAND_INDEX);
        assert_eq!(
            bass < mids,
            bass_shorter,
            "Sabine: bass {bass:.2} s, mids {mids:.2} s"
        );
        eprintln!(
            "Sabine: bass {bass:.3} s, mids {mids:.3} s, ratio {:.3}",
            bass / mids
        );
        let fdn = initialised(environment, None);
        let overridden = initialised(environment, Some(1.6));
        for line in 0..NUM_LINES {
            assert!((line_rt60(&fdn, line, 125.0) - bass).abs() < 1e-3 * bass);
            assert!((line_rt60(&fdn, line, 500.0) - mids).abs() < 1e-3 * mids);
            assert!((line_rt60(&overridden, line, 500.0) - 1.6).abs() < 2e-3);
            let wanted_bass = 1.6 * bass / mids;
            assert!(
                (line_rt60(&overridden, line, 125.0) - wanted_bass).abs() < 2e-3 * wanted_bass,
                "line {line}: bass {} s, wanted {wanted_bass} s",
                line_rt60(&overridden, line, 125.0)
            );
        }
    }
}
