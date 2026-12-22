// Matches procgena_terrain_gpu::AreaSample.
struct Sample {
    height: f32,
    elevation: f32,
    gradient: vec2f,
    landform: u32,
    flags: u32,
    water_distance: f32,
    road_distance: f32,
    region: vec2i,
}
