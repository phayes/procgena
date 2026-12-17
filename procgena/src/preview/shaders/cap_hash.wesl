// The hash behind mushroom cap patterns. It must stay identical to `hash3`
// in procgena_mushroom_bevy's `src/shaders/mushroom_fragment.wesl`, or caps
// in Studio stop matching the game's.

/// Returns three repeatable random numbers from 0 to 1 for the grid cell
/// with whole-number corner `cell`.
fn hash3(cell: vec3<f32>) -> vec3<f32> {
    var p = vec3<u32>(vec3<i32>(cell) + vec3<i32>(4096));
    p = p * 1664525u + 1013904223u;
    p.x += p.y * p.z;
    p.y += p.z * p.x;
    p.z += p.x * p.y;
    p ^= p >> vec3<u32>(16u);
    p.x += p.y * p.z;
    p.y += p.z * p.x;
    p.z += p.x * p.y;
    return vec3<f32>(p >> vec3<u32>(8u)) / 16777216.0;
}
