// Shared by the specimen generator and Ecotope's already-placed copies.
// XZ is in local metres. Facing is in turns from +Z towards +X.
struct Crown {
    offset: vec2f,
    seed: u32,
    facing: f32,
}

fn crown_hash(x: u32) -> u32 {
    let state = x * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn crown_unit(seed: u32) -> f32 {
    return f32(crown_hash(seed) >> 8u) * (1.0 / 16777216.0);
}

fn crown_seed(seed: u32, index: u32) -> u32 {
    return select(crown_hash((seed ^ 0x831a352du) ^ crown_hash(index)), seed, index == 0u);
}

// layout = root count, clump radius, tuft strength and tuft spacing.
fn crown_at(seed: u32, index: u32, config: vec4f) -> Crown {
    let tau = 6.28318530718f;
    let rotation = crown_unit(seed ^ 0x8a21u);
    let pull = config.z * (0.6 + 0.8 * crown_unit(seed ^ 0x56bfu));
    let radius = config.y * (1.0 - min(pull, 0.95))
        + config.z * min(config.w * 0.1, config.y * 0.4);
    let key = crown_seed(seed, index);
    let angle = tau * (rotation + 0.381966 * f32(index) + 0.10 * (crown_unit(key ^ 0xacedu) - 0.5));
    let direction = vec2f(cos(angle), sin(angle));
    let dist = select(radius * sqrt((f32(index) + crown_unit(key ^ 0x12aau)) / config.x), 0.0, config.x == 1.0);
    var facing = crown_unit(key ^ 0x66u);
    if dist > 0.0 && config.z > 0.0 {
        let away = mix(vec2f(cos(tau * facing), sin(tau * facing)), direction, min(1.5 * config.z, 1.0));
        facing = fract(atan2(away.y, away.x) / tau);
    }
    return Crown(direction.yx * dist, key, facing);
}
