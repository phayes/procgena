// Gives the shared triangle tree (`package::shared::triangle_tree`) its
// buffer: the batch's arena.

import package::batch::arena;

/// Returns the arena word at offset `at`.
fn tree_word(at: u32) -> u32 {
    return arena[at];
}

/// Writes `word` to the arena at offset `at`.
fn set_tree_word(at: u32, word: u32) {
    arena[at] = word;
}
