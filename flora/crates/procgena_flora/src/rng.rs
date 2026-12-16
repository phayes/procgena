//! Seeded random numbers that reproduce ProcThreeTree's `random(seed)` exactly.

/// The Mulberry32 generator. Equal seeds give equal sequences.
#[derive(Clone, Debug)]
pub(crate) struct Rng {
    state: u32,
}

impl Rng {
    pub(crate) fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    /// Returns the next 32-bit word.
    pub(crate) fn next_u32(&mut self) -> u32 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        t ^ (t >> 14)
    }

    /// Returns the next word scaled to `[0, 1)`.
    pub(crate) fn next_f64(&mut self) -> f64 {
        f64::from(self.next_u32()) / 4_294_967_296.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_javascript_words() {
        let mut rng = Rng::new(334);
        assert_eq!(rng.next_u32(), 2_257_275_044);
        assert_eq!(rng.next_u32(), 4_007_200_587);
    }

    #[test]
    fn floats_are_scaled_words() {
        let mut rng = Rng::new(334);
        assert_eq!(rng.next_f64(), 2_257_275_044.0 / 4_294_967_296.0);
        assert_eq!(rng.next_f64(), 4_007_200_587.0 / 4_294_967_296.0);
    }
}
