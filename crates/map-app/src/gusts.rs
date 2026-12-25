//! The gusts of the wind at a place and a moment: the field everything drawn stands in (`gust_in` in
//! `wind.wgsl`), in the same arithmetic, so that a gust is heard as it goes over the grass. The figures are in
//! the README, "The wind over the land".

use crate::carried::Carried;

/// `GUST_TRAVEL`, `GUST_SIZE`, `GUST_BEND` and `GUST_LULL` of `wind.wgsl`; a test holds them to it.
const TRAVEL: f32 = 0.8;
const SIZE: [f32; 2] = [24.0, 130.0];
const BEND: f32 = 14.0;
const LULL: f64 = 0.55;
/// The gustiness (`Quantity::Gustiness`) the drawing's lull and peak are of: its `GUST_PEAK`.
const DRAWN_GUSTINESS: f64 = 1.5;

/// The distances round a listener the wind is heard from, in metres, and how many bearings of each. The ground
/// from one distance to twice it gives as much sound as the next such ring, so rings evenly apart in their
/// logarithm weigh the same.
const RINGS: [f64; 6] = [2.0, 4.4, 9.6, 21.0, 46.0, 100.0];
const BEARINGS: u32 = 6;
/// What the sound of plants grows with, as a power of the wind: between the grass's 2.3 and the wood's 3.0 that
/// `atrium-earshot` has.
const HEARD_POWER: f64 = 2.5;

/// `crop_hash`.
fn hash(column: i32, row: i32) -> f32 {
    let mut value =
        (column as u32).wrapping_mul(1_597_334_677) ^ (row as u32).wrapping_mul(3_812_015_801);
    value = value.wrapping_mul(2_654_435_769);
    value ^= value >> 15;
    (value >> 8) as f32 / 16_777_216.0
}

/// `crop_noise`: smooth, from -1 to 1.
fn noise(at: [f32; 2]) -> f32 {
    let [column, row] = at.map(|part| part.floor() as i32);
    let [along, up] = at.map(|part| {
        let within = part - part.floor();
        within * within * (3.0 - 2.0 * within)
    });
    let mix = |from: f32, to: f32, share: f32| from + (to - from) * share;
    let south = mix(hash(column, row), hash(column + 1, row), along);
    let north = mix(hash(column, row + 1), hash(column + 1, row + 1), along);
    2.0 * mix(south, north, up) - 1.0
}

/// How hard it blows at `place`, metres east and north, at `seconds` of the world: 0 in a lull, 1 in the heart of
/// a gust (`gust_in`).
pub fn gust_at(carried: &Carried, seconds: f64, place: [f64; 2]) -> f32 {
    let [_, way_east, way_north, gone] = carried.wind_words(seconds);
    let shift = carried.words(seconds).shift;
    let [east, north] = place.map(|part| part as f32);
    let along = east * way_east + north * way_north - shift[0] - TRAVEL * gone;
    let across = north * way_east - east * way_north - shift[1];
    let front = along
        + 0.5
            * BEND
            * ((0.055 * across + 1.3).sin() + (0.023 * across + 0.012 * along + 4.1).sin());
    let large = noise([front / SIZE[0], across / SIZE[1]]);
    let later = front + 0.25 * gone;
    let small = noise([
        (0.95 * later - 0.3 * across) / (0.6 * SIZE[0]) + 31.0,
        (0.3 * later + 0.95 * across) / (0.45 * SIZE[1]) + 31.0,
    ]);
    (0.5 + 0.65 * (large + 0.3 * small)).clamp(0.0, 1.0)
}

/// The share of the mean wind that blows in a gust of `gust` (0 to 1). The heart of a gust is the weather's
/// `gustiness`, and the deeper the lulls the harder the gusts: those drawn at the drawing's, none in an even wind.
fn blows(gustiness: f64, gust: f32) -> f64 {
    let lull = LULL.powf((gustiness - 1.0) / (DRAWN_GUSTINESS - 1.0));
    lull + (gustiness - lull) * f64::from(gust)
}

/// The share of the mean wind that is heard round `place` at `seconds` of the world: that of a wind the same
/// everywhere which would sound as loud as the gusts and lulls about the listener do together.
pub fn heard_round(carried: &Carried, seconds: f64, place: [f64; 2], gustiness: f64) -> f64 {
    let sum: f64 = RINGS
        .into_iter()
        .enumerate()
        .flat_map(|(ring, metres)| {
            (0..BEARINGS).map(move |bearing| {
                // each ring turned a little against the one before
                let turned = f64::from(bearing) + 0.38 * ring as f64;
                let (sine, cosine) =
                    (turned * std::f64::consts::TAU / f64::from(BEARINGS)).sin_cos();
                [place[0] + metres * sine, place[1] + metres * cosine]
            })
        })
        .map(|at| blows(gustiness, gust_at(carried, seconds, at)).powf(HEARD_POWER))
        .sum();
    (sum / (RINGS.len() as f64 * f64::from(BEARINGS))).powf(1.0 / HEARD_POWER)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wind::Wind;

    fn blowing(speed: f64) -> Carried {
        Carried::since_the_start(Wind::new(speed, 240.0).unwrap(), None)
    }

    /// Two minutes of what is heard at a place, ten times a second.
    fn heard(speed: f64, gustiness: f64) -> Vec<f64> {
        let carried = blowing(speed);
        (0..1200)
            .map(|tick| heard_round(&carried, 0.1 * f64::from(tick), [310.0, -240.0], gustiness))
            .collect()
    }

    fn range(values: &[f64]) -> (f64, f64) {
        values
            .iter()
            .fold((f64::MAX, f64::MIN), |(least, most), value| {
                (least.min(*value), most.max(*value))
            })
    }

    #[test]
    fn the_figures_are_the_shader_s() {
        let shader = include_str!("wind.wgsl");
        for line in [
            format!("const GUST_TRAVEL: f32 = {TRAVEL:?};"),
            format!(
                "const GUST_SIZE: vec2<f32> = vec2<f32>({:?}, {:?});",
                SIZE[0], SIZE[1]
            ),
            format!("const GUST_BEND: f32 = {BEND:?};"),
            format!("const GUST_LULL: f32 = {LULL:?};"),
            format!("const GUST_PEAK: f32 = {DRAWN_GUSTINESS:?};"),
        ] {
            assert!(shader.contains(&line), "wind.wgsl has not `{line}`");
        }
    }

    #[test]
    fn a_gust_is_from_the_lull_to_the_weather_s_gustiness() {
        for gustiness in [1.0, 1.3, 1.5, 2.0, 3.0] {
            assert!((blows(gustiness, 1.0) - gustiness).abs() < 1e-12);
            assert!(blows(gustiness, 0.0) > 0.0);
        }
        assert_eq!((blows(1.0, 0.0), blows(1.5, 0.0)), (1.0, LULL));
    }

    /// The gusts travel with the wind at `TRAVEL` of it: what blows here is what blew upwind a while ago, but for
    /// the small patches that go slower.
    #[test]
    fn a_gust_comes_down_the_wind() {
        let carried = blowing(8.0);
        let [east, north] = carried.wind().towards();
        let (mut same, mut elsewhere) = (0.0, 0.0);
        for step in 0..400 {
            let place = [f64::from(step) * 71.0, f64::from(step) * -43.0];
            let after = 3.0;
            let gone = 8.0 * f64::from(TRAVEL) * after;
            let down = [place[0] + east * gone, place[1] + north * gone];
            let before = gust_at(&carried, 100.0, place);
            same += (gust_at(&carried, 100.0 + after, down) - before).abs();
            elsewhere += (gust_at(&carried, 100.0 + after, place) - before).abs();
        }
        assert!(same < 0.5 * elsewhere, "{same} {elsewhere}");
    }

    #[test]
    fn an_even_wind_is_even_and_a_gustier_one_moves_more_and_over_seconds() {
        assert!(heard(8.0, 1.0)
            .iter()
            .all(|share| (share - 1.0).abs() < 1e-9));
        let mut moved = 0.0;
        for gustiness in [1.25, 1.5, 2.0] {
            let shares = heard(8.0, gustiness);
            let (least, most) = range(&shares);
            println!("gustiness {gustiness}: {least:.2} to {most:.2} of the wind");
            assert!(most / least > 1.1 && most / least > moved, "{least} {most}");
            assert!(most <= gustiness);
            moved = most / least;
            let step = shares
                .windows(2)
                .map(|pair| (pair[1] / pair[0]).log10().abs())
                .fold(0.0, f64::max);
            assert!(25.0 * step < 1.0, "{} dB in a tenth", 25.0 * step);
        }
        // in a calm the gusts stand still, as they do in the drawing
        let (least, most) = range(&heard(0.0, 1.5));
        assert_eq!(least, most);
    }

    /// The field asked of the GPU, from `wind.wgsl` itself, at a thousand places after changes of wind.
    #[test]
    #[ignore = "needs a GPU"]
    fn the_field_heard_is_the_field_drawn() {
        use wgpu::util::DeviceExt;
        if !crate::gpu::adapter_or_loud_skip() {
            return;
        }
        let gpu = crate::gpu::Gpu::new(&wgpu::Instance::default(), None).unwrap();
        let carried = blowing(8.0)
            .changed(Wind::new(6.0, 251.0).unwrap(), None, 40.0, [300.0, -200.0])
            .changed(Wind::new(11.0, 203.0).unwrap(), None, 95.0, [500.0, -100.0]);
        let seconds = 130.0;
        let places: Vec<[f32; 4]> = (0..1000_u16)
            .map(|at| [f32::from(at) * 3.7, -f32::from(at % 97) * 11.3, 0.0, 0.0])
            .collect();
        let [speed, east, north, gone] = carried.wind_words(seconds);
        let shift = carried.words(seconds).shift;
        let source = format!(
            "{}\n@group(0) @binding(0) var<storage, read_write> places: array<vec4<f32>>;\n\
             @compute @workgroup_size(1) fn ask(@builtin(global_invocation_id) id: vec3<u32>) {{\n\
             places[id.x].z = gust_in(vec4<f32>({speed:?}, {east:?}, {north:?}, {gone:?}), \
             vec2<f32>({:?}, {:?}), places[id.x].xy);\n}}\n",
            include_str!("wind.wgsl"),
            shift[0],
            shift[1]
        );
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &shader,
            entry_point: Some("ask"),
            compilation_options: Default::default(),
            cache: None,
        });
        let held = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&places),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        });
        let read = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: held.size(),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: held.as_entire_binding(),
            }],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(places.len() as u32, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&held, 0, &read, 0, held.size());
        gpu.queue.submit([encoder.finish()]);
        read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let answered: Vec<[f32; 4]> =
            bytemuck::cast_slice(&read.slice(..).get_mapped_range().unwrap()).to_vec();
        let mut worst = 0.0_f32;
        for [east, north, drawn, _] in answered {
            let heard = gust_at(&carried, seconds, [f64::from(east), f64::from(north)]);
            worst = worst.max((heard - drawn).abs());
        }
        println!("off the drawn field by at most {worst}");
        assert!(worst < 0.01, "{worst}");
    }
}
