// Gives the shared triangle tree (`package::shared::triangle_tree`) its buffer: the words of a
// vine that is growing.

import package::vine_common::arena;

/// Returns the word at offset `at`.
fn tree_word(at: u32) -> u32 {
    return arena[at];
}

/// Writes `word` at offset `at`.
fn set_tree_word(at: u32, word: u32) {
    arena[at] = word;
}
