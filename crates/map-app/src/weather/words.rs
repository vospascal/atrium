//! The air as the shaders are given it (`Air` in `air.wgsl`): what fog and dew are drawn from.

use bytemuck::{Pod, Zeroable};

use super::Weather;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default, Pod, Zeroable)]
pub struct AirWords {
    /// How far one sees near the ground, in metres.
    pub visibility: f32,
    /// How high the fog stands over the ground, in metres: 0 with none.
    pub fog_depth: f32,
    /// What the fog takes out of the light a metre: 0 with none.
    pub fog_extinction: f32,
    /// The dew on the grass, in mm of water.
    pub dew: f32,
    /// The air's temperature, in degrees Celsius.
    pub temperature: f32,
    /// To the next whole `vec4`, as a uniform's struct ends.
    pub padding: [f32; 3],
}

impl AirWords {
    pub fn of(weather: &Weather) -> AirWords {
        AirWords {
            visibility: weather.visibility() as f32,
            fog_depth: weather.fog_depth() as f32,
            fog_extinction: weather.fog_extinction() as f32,
            dew: weather.dew() as f32,
            temperature: weather.temperature() as f32,
            padding: [0.0; 3],
        }
    }
}
