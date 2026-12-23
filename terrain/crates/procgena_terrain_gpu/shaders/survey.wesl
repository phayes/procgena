// A survey that skips landforms writes this value to Survey.landform. It
// matches AreaSample::UNLABELLED.
public const UNLABELLED = 0xffffffffu;
// One surveyed position. Matches AreaSample in field/planned.rs.
public struct Survey {
    height: f32,
    elevation: f32,
    gradient: vec2f,
    landform: u32,
    flags: u32,
    water: f32,
    road: f32,
    // Key of the region whose cover takes this position.
    region: vec2i,
}
