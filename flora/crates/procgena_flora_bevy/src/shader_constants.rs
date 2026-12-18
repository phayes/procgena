// Numbers that the Rust code and the WESL shaders must agree on. `build.rs`
// includes this file too, and gives each number to the shaders as
// `constants::<NAME>`.

/// Invocations in each workgroup of the split pass. Each invocation handles
/// one triangle, so a workgroup covers `3 * WORKGROUP` vertices.
pub const WORKGROUP: u32 = 64;

/// Words in each indexed indirect draw of a split mesh's draw buffer. The
/// wood draw comes first, then the leaf draw.
pub const DRAW_WORDS: u32 = 5;

/// The word of a split mesh's draw buffer that holds the live count of
/// source vertices, after the two draws.
pub const LIVE_COUNT: u32 = 2 * DRAW_WORDS;

/// Bake flag: the part's back faces are drawn, lit from behind.
pub const DOUBLE_SIDED: u32 = 1;

/// Bake flag: the part has a tangent-space normal map.
pub const NORMAL_MAP: u32 = 2;

/// Bake flag: the normal map stores only X and Y, and Z is derived from
/// them.
pub const TWO_COMPONENT: u32 = 4;

/// Bake flag: the part has an occlusion, roughness and metallic map, read
/// from its red, green and blue channels.
pub const ORM_MAP: u32 = 8;
