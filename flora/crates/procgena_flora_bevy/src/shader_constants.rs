// Numbers that the Rust code and the WESL shaders must agree on. `build.rs`
// includes this file too, and gives each number to the shaders as
// `constants::<NAME>`.

/// Views along each side of an impostor atlas: `FRAMES` × `FRAMES` in all.
pub const FRAMES: u32 = 6;

/// Invocations in each workgroup of the split and sphere passes. Each
/// invocation handles one triangle, so a workgroup covers `3 * WORKGROUP`
/// vertices.
pub const WORKGROUP: u32 = 64;

/// The surfaces that a plant is split into, each with a material of its own:
/// bark, leaves and the wood of cut ends, in this order. Only plants whose
/// stems are cut have the last one.
pub const SURFACES: u32 = 3;

/// Words in each indexed indirect draw of a split mesh's draw buffer, which
/// holds one draw for each of the `SURFACES`.
pub const DRAW_WORDS: u32 = 5;

/// The word of a split mesh's draw buffer that holds the live count of
/// source vertices, after the draws.
pub const LIVE_COUNT: u32 = SURFACES * DRAW_WORDS;

/// Bake flag: the part's back faces are drawn, lit from behind.
pub const DOUBLE_SIDED: u32 = 1;

/// Bake flag: the part has a tangent-space normal map.
pub const NORMAL_MAP: u32 = 2;

/// Bake flag: the normal map stores only X and Y, and Z is derived from
/// them.
pub const TWO_COMPONENT: u32 = 4;
