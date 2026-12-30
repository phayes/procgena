//! Finds out whether the models of one plant's twigs, leaves, flowers and fruit suit another.
use super::sprigs::Pass;

/// The words of a plant's growth settings and of its foliage's paint settings that none of the
/// passes in [`Pass::MODELS`] read, as ranges that include their start and not their end. A
/// change to any other word needs new models.
///
/// A test compares these with the shaders. If it fails, copy the ranges that it prints.
pub(crate) const UNREAD: [&[[usize; 2]]; 2] = [
    &[
        [0, 8],
        [9, 16],
        [17, 18],
        [20, 24],
        [27, 30],
        [31, 35],
        [37, 40],
        [41, 42],
        [43, 45],
        [51, 52],
        [54, 57],
        [63, 64],
        [67, 68],
        [71, 84],
        [85, 86],
        [87, 417],
        [418, 425],
        [426, 430],
        [431, 466],
        [473, 507],
        [508, 575],
        [577, 578],
        [579, 586],
        [588, 590],
        [591, 602],
        [603, 611],
        [612, 622],
        [623, 634],
        [635, 645],
        [646, 664],
        [666, 668],
        [671, 737],
        [752, 768],
        [769, 772],
    ],
    &[
        [1, 5],
        [6, 20],
        [21, 22],
        [25, 43],
        [44, 47],
        [48, 68],
        [73, 74],
        [77, 80],
        [94, 95],
        [102, 103],
        [104, 108],
        [109, 110],
        [111, 115],
        [116, 120],
        [133, 134],
        [136, 138],
        [147, 150],
        [151, 152],
        [172, 173],
        [174, 175],
        [190, 192],
        [202, 203],
        [226, 227],
        [231, 233],
        [239, 242],
        [245, 246],
        [248, 328],
    ],
];

/// The names of the entry points that build models.
#[cfg(test)]
pub(crate) fn entries() -> Vec<&'static str> {
    Pass::MODELS.map(Pass::entry).to_vec()
}

/// Everything that a plant's models depend on. Plants with equal keys have identical models.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ModelKey {
    words: Vec<u32>,
    // The settings of flower heads, clusters of fruit and a shrub's heads, for plants with any.
    extras: Vec<Vec<u32>>,
    passes: Vec<Pass>,
    kinds: u32,
    bytes: u64,
}

impl ModelKey {
    /// The key for a plant with these growth settings and foliage paint settings. `passes`
    /// build its `kinds` models, which take up `bytes` in all, and read `extras` too.
    pub(super) fn new(
        growth: &[u32],
        paint: &[u32],
        extras: Vec<Vec<u32>>,
        passes: Vec<Pass>,
        kinds: u32,
        bytes: u64,
    ) -> Self {
        let mut words = vec![];
        for (all, unread) in [growth, paint].into_iter().zip(UNREAD) {
            let mut start = 0;
            for &[from, to] in unread {
                words.extend_from_slice(&all[start..from]);
                start = to;
            }
            words.extend_from_slice(&all[start.min(all.len())..]);
        }
        Self {
            words,
            extras,
            passes,
            kinds,
            bytes,
        }
    }
}
