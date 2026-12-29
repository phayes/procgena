//! A search tree over triangles, built and searched in shaders, for asset
//! generators that grow on the surface of another object. It answers where a
//! ray hits the surface, and which point of the surface is closest.
//!
//! The tree is a WESL module without bindings of its own. To use it, give
//! [`TRIANGLE_TREE_WESL`] to the WESL compiler as
//! `package::shared::triangle_tree`, or mount the folder that holds it
//! (`shaders` in this crate) at `package::shared`. It imports a module
//! `package::tree_words` that you write, with these two functions over the
//! buffer that holds your trees:
//!
//! ```wgsl
//! fn tree_word(at: u32) -> u32 { return arena[at]; }
//! fn set_tree_word(at: u32, word: u32) { arena[at] = word; }
//! ```
//!
//! The opening comment of the module lists the steps that build a tree. Sort
//! its triangles with a [`Sorter`](super::sort::Sorter).

/// The shader module of the tree.
pub const TRIANGLE_TREE_WESL: &str = include_str!("../../shaders/triangle_tree.wesl");

/// Words of the buffer that each inner node takes (`NODE_WORDS` in
/// `triangle_tree.wesl`). A tree has fewer inner nodes than triangles.
pub const NODE_WORDS: u32 = 16;

/// How many low bits of a triangle's Morton code to sort by.
pub const MORTON_BITS: u32 = 30;

/// How many passes of `fit_node` finish every node of a tree of up to
/// `triangles` triangles.
pub const fn fit_passes(triangles: u32) -> u32 {
    // Triangles with equal codes are told apart by the bits of their position in the sorted list.
    let last = if triangles > 2 { triangles - 1 } else { 1 };
    MORTON_BITS + (u32::BITS - last.leading_zeros()) + 1
}
