// The size of an impostor atlas. `build.rs` includes this file too, and
// gives both numbers to the preview shaders as `constants::VIEW_TEXELS` and
// `constants::FRAMES`, so Rust and the shaders always agree.

/// Texels across each baked view at the atlas's finest level.
pub const VIEW: u32 = 64;
/// Views along each side of the atlas: `FRAMES` × `FRAMES` in all.
pub const FRAMES: u32 = 5;
