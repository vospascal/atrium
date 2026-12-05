use super::*;

/// The three scales of one gust, `seconds` of them at `sample_rate`.
fn play(gust: &mut SharedGust, sample_rate: f32, seconds: f32) -> Vec<GustLevel> {
    gust.retune(sample_rate);
    (0..(seconds * sample_rate) as usize)
        .map(|_| gust.next())
        .collect()
}

fn skewness(values: &[f64]) -> f64 {
    let count = values.len() as f64;
    let mean = values.iter().sum::<f64>() / count;
    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / count;
    let third = values.iter().map(|v| (v - mean).powi(3)).sum::<f64>() / count;
    third / variance.powf(1.5)
}

/// Every scale stays inside `0..1`, spends most of its time low with brief
/// peaks (positive skew), and rises faster than it falls (the skew of its
/// change from one instant to the next is positive: many small falls, a few
/// large rises).
#[test]
fn every_scale_is_bounded_and_skewed_with_a_quick_rise_and_a_slow_fall() {
    // 200 Hz keeps the 8 ms rise of the flutter at one and a half samples.
    let sample_rate = 200.0;
    let mut gust = SharedGust::new(1);
    let levels = play(&mut gust, sample_rate, 3_000.0);
    type Pick = fn(&GustLevel) -> f32;
    let scales: [(&str, Pick); 3] = [
        ("swell", |level| level.swell),
        ("ruffle", |level| level.ruffle),
        ("flutter", |level| level.flutter),
    ];
    for (name, pick) in scales {
        let values: Vec<f64> = levels.iter().map(|level| pick(level) as f64).collect();
        assert!(
            values.iter().all(|value| (0.0..1.0).contains(value)),
            "{name} leaves 0..1"
        );
        let skew = skewness(&values);
        assert!(skew > 0.25, "{name}: skewness {skew:.2}");
        let changes: Vec<f64> = values.windows(2).map(|pair| pair[1] - pair[0]).collect();
        let change_skew = skewness(&changes);
        assert!(
            change_skew > 0.0,
            "{name}: change skewness {change_skew:.2}"
        );
    }
}

/// The swell's gusts are seconds long: its level one second later is still
/// correlated with the level now, its flutter's is not.
#[test]
fn swells_last_seconds_and_flutter_does_not() {
    let sample_rate = 200.0;
    let mut gust = SharedGust::new(2);
    let levels = play(&mut gust, sample_rate, 3_000.0);
    let lag = sample_rate as usize;
    let autocorrelation = |pick: fn(&GustLevel) -> f32| {
        let values: Vec<f64> = levels.iter().map(|level| pick(level) as f64).collect();
        let count = values.len() - lag;
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64;
        (0..count)
            .map(|index| (values[index] - mean) * (values[index + lag] - mean))
            .sum::<f64>()
            / count as f64
            / variance
    };
    let swell = autocorrelation(|level| level.swell);
    let flutter = autocorrelation(|level| level.flutter);
    assert!(swell > 0.4, "swell at one second: {swell:.2}");
    assert!(flutter < 0.1, "flutter at one second: {flutter:.2}");
}

#[test]
fn same_seed_same_gust_and_a_clone_continues_identically() {
    let sample_rate = 1_000.0;
    let run = |gust: &mut SharedGust, seconds: f32| -> Vec<f32> {
        (0..(seconds * sample_rate) as usize)
            .map(|_| {
                let level = gust.next();
                level.swell + 3.0 * level.ruffle + 7.0 * level.flutter
            })
            .collect()
    };
    let mut first = SharedGust::new(5);
    let mut second = SharedGust::new(5);
    first.retune(sample_rate);
    second.retune(sample_rate);
    assert_eq!(run(&mut first, 20.0), run(&mut second, 20.0));
    let mut clone = first.clone();
    assert_eq!(run(&mut first, 20.0), run(&mut clone, 20.0));
    let mut other = SharedGust::new(6);
    other.retune(sample_rate);
    assert_ne!(run(&mut second, 5.0), run(&mut other, 5.0));
}
