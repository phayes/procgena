// Numbers that the Rust code and the WESL shaders must agree on. `build.rs`
// includes this file too, and gives each number to the shaders as
// `constants::<NAME>`.

/// Invocations in each workgroup of the row, column and measuring passes.
pub const LINE: u32 = 64;

/// Invocations in each workgroup of the coverage pass, one per alpha value.
pub const BINS: u32 = 256;

/// Marks a texel with no covered texel to take its values from.
pub const NONE: u32 = u32::MAX;
