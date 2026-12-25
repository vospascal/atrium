// Falling rain in the map's own frame (`falling.wgsl` is what a streak is). With a fog or a haze to see it through it is
// drawn over the frame instead, once the air is (`passes.wgsl`).

struct Streak {
    @builtin(position) clip: vec4<f32>,
    // across the streak from -1 to 1, and along it from its head, 0, to its tail, 1
    @location(0) place: vec2<f32>,
    @location(1) seen: f32,
}

// The rain whose drops are drawn, mm an hour: the mean, or a thunderstorm's, which may have to come yet.
fn rain_seen() -> f32 {
    return max(view.weather.y, STORM_RAIN * view.shower.storm.w);
}

@vertex
fn rain_streak(@builtin(vertex_index) index: u32, @builtin(instance_index) instance: u32) -> Streak {
    var falls: Falling;
    falls.eye = view.position.xyz;
    falls.forward = view.row_depth.xyz;
    falls.right = normalize(view.row_x.xyz);
    falls.up = normalize(view.row_y.xyz);
    falls.pixel = 1.0 / view.plants.x;
    falls.walking = view.weather.z > 0.5;
    falls.time = view.water.x;
    falls.wind = view.wind.yz * view.wind.x;
    falls.rain = rain_seen();
    falls.shower = view.shower;
    let corner = streak_corner(index, instance, falls);
    var streak: Streak;
    if (corner.seen <= 0.0) {
        // nothing: every corner in one place
        streak.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        return streak;
    }
    streak.clip = project(corner.point);
    streak.place = corner.place;
    streak.seen = corner.seen;
    return streak;
}

@fragment
fn rain_colour(streak: Streak) -> @location(0) vec4<f32> {
    return vec4<f32>(RAIN_COLOUR, streak.seen * streak_soft(streak.place));
}
