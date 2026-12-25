// The air near the ground as the weather has it (`weather::AirWords`), which every shader of the map and the passes
// over the frame are given: what fog and dew are to be drawn from. Nothing draws them yet.

struct Air {
    // how far one sees near the ground, in metres
    visibility: f32,
    // how high the fog stands over the ground, in metres: 0 with none
    fog_depth: f32,
    // what the fog takes out of the light a metre: 0 with none
    fog_extinction: f32,
    // the dew on the grass, in mm of water
    dew: f32,
    // the air's temperature, in degrees Celsius
    @size(16) temperature: f32,
}
