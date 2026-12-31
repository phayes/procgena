//! Neighbouring areas often need the same placement densities near landform
//! boundaries. This cache groups grid points (nodes) into squares fixed to the
//! World so requests can reuse each square on the GPU.
use super::*;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Maximum number of cached squares. Each uses about 170 KB of GPU memory.
const MOST_KEPT: usize = 400;

fn most_kept() -> usize {
    #[cfg(test)]
    if let Some(kept) = tests::KEPT.get() {
        return kept;
    }
    MOST_KEPT
}

/// Rules can reuse densities on the same ground when these settings match.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct BlendRule {
    /// Distance between nodes in fixed-point units.
    pub step: i64,
    /// Bit mask of the landforms the rule accepts.
    pub accepted: u32,
    /// Exact bits of the rule’s floating-point weight.
    pub weight: u32,
    /// Neighbour offsets and blend weights in GPU format.
    pub stencil: Vec<u32>,
}

/// Rule number and square coordinates relative to the World’s origin.
type Key = (u32, [i64; 2]);

/// One square of densities. Hold the lock until the GPU commands are submitted
/// so concurrent requests only calculate the square once.
#[derive(Clone, Default)]
pub(super) struct Square(Arc<Mutex<Option<Buffer>>>);

impl Square {
    pub fn lock(&self) -> MutexGuard<'_, Option<Buffer>> {
        // A panic before submission leaves the slot empty and safe to retry.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Stores one World’s density squares on a single GPU at a time.
#[derive(Default)]
pub(crate) struct SharedBlends(Mutex<Squares>);

#[derive(Default)]
struct Squares {
    /// Identifies the device that owns the cached buffers.
    kernels: Option<Arc<Result<Kernels, String>>>,
    /// Rule numbers stay unique even after eviction. A request still using an
    /// old number can never pick up another rule’s densities.
    rules: HashMap<BlendRule, u32>,
    numbered: u32,
    /// Each cached square and the sequence number of its last use.
    known: HashMap<Key, (Square, u64)>,
    now: u64,
}

impl Squares {
    fn clear(&mut self) {
        self.rules.clear();
        self.known.clear();
    }
}

impl SharedBlends {
    fn squares(&self) -> MutexGuard<'_, Squares> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns the rule number for square lookups. Switching devices clears the
    /// cache because GPU buffers belong to their original device.
    pub(super) fn number(&self, gpu: &Engine, rule: BlendRule) -> u32 {
        let mut squares = self.squares();
        let same = |kernels| Arc::ptr_eq(kernels, &gpu.kernels);
        if !squares.kernels.as_ref().is_some_and(same) {
            squares.clear();
            squares.kernels = Some(gpu.kernels.clone());
        }
        let Squares {
            rules, numbered, ..
        } = &mut *squares;
        *rules.entry(rule).or_insert_with(|| {
            *numbered += 1;
            *numbered
        })
    }

    /// Finds the rule’s square at `at` or reserves an empty slot for it.
    pub(super) fn square(&self, rule: u32, at: [i64; 2]) -> Square {
        let mut squares = self.squares();
        squares.now += 1;
        let now = squares.now;
        let (square, used) = squares.known.entry((rule, at)).or_default();
        *used = now;
        let square = square.clone();

        // Remove the least recently used squares and forget a rule when its
        // last square goes.
        while squares.known.len() > most_kept().max(1) {
            let oldest = squares.known.iter().min_by_key(|(_, (_, used))| *used);
            let Some(oldest) = oldest.map(|(&key, _)| key) else {
                break;
            };
            squares.known.remove(&oldest);
            let (rule, _) = oldest;
            if !squares.known.keys().any(|&(r, _)| r == rule) {
                squares.rules.retain(|_, number| *number != rule);
            }
        }
        square
    }

    /// Discards all squares after a failed request so later requests cannot
    /// reuse incomplete GPU results.
    pub(crate) fn clear(&self) {
        self.squares().clear();
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::{BiomeRecipe, BlendedLand, Instance, PlacementArea, PlacementInput};
    use glam::{DVec2, Vec2};
    use procgena_core::{FlatGround, WorldSeeds};
    use procgena_terrain::RegionGraph;
    use std::cell::Cell;
    use std::collections::HashSet;
    use std::sync::atomic::{AtomicBool, Ordering};

    thread_local! {
        /// Sets a cache limit for tests on this thread.
        pub static KEPT: Cell<Option<usize>> = const { Cell::new(None) };
    }

    /// Builds a World with the pine glade Biome in every region.
    fn glades() -> BlendedLand {
        let library = crate::library::test_library();
        let biome = BiomeRecipe::find(library, "pine_glade").unwrap().biome;
        let biome = Arc::new(biome);
        let graph = RegionGraph::new(Default::default(), 11).unwrap();
        let seeds = WorldSeeds {
            base: 11,
            world: 11,
        };
        BlendedLand::new(graph, seeds, Default::default(), move |_| Ok(biome.clone())).unwrap()
    }

    /// Returns instances grouped by layer for a small area centred on `x`.
    fn place(land: &BlendedLand, x: f64) -> Result<Vec<Vec<Instance>>, String> {
        let area = PlacementArea::new(DVec2::new(x, -20.), Vec2::splat(32.));
        let placed = land.place(PlacementInput::new(&FlatGround, area, 0))?;
        Ok(placed.layers().iter().map(|l| l.copies().into()).collect())
    }

    fn count(land: &BlendedLand) -> usize {
        land.blends().unwrap().squares().known.len()
    }

    #[test]
    fn squares_are_worked_out_again_once_they_are_let_go() {
        let land = glades();
        let shared = land.clone().with_shared_ground();
        let expected = [0., 600.].map(|x| place(&land, x).unwrap());
        assert!(
            expected
                .iter()
                .all(|layers| layers.iter().any(|l| !l.is_empty()))
        );

        // A one-square limit forces recalculation. Check that both limits give
        // the same instances as placement without sharing.
        for (kept, most) in [(Some(1), 1), (None, most_kept())] {
            KEPT.set(kept);
            for _ in 0..2 {
                assert_eq!([0., 600.].map(|x| place(&shared, x).unwrap()), expected);
                assert!((1..=most).contains(&count(&shared)));
                let rules = shared.blends().unwrap().squares().rules.len();
                assert!(rules <= count(&shared));
            }
            KEPT.set(None);
        }

        // Repeating the last request should leave the square count unchanged.
        let before = count(&shared);
        assert!(before > 2);
        place(&shared, 600.).unwrap();
        assert_eq!(count(&shared), before);
    }

    #[test]
    fn a_square_the_gpu_gave_up_on_fails_one_request_only() {
        let land = glades().with_shared_ground();
        let expected = place(&land, 0.).unwrap();

        // Simulate a GPU failure by replacing each result with an unwritten
        // buffer.
        let gpu = Engine::get().unwrap();
        for (square, _) in land.blends().unwrap().squares().known.values() {
            let mut density = square.lock();
            let bytes = density.as_ref().unwrap().size();
            *density = Some(gpu.output("Nothing", bytes));
        }
        assert_eq!(place(&land, 0.), Err(placement::STOPPED.into()));
        assert_eq!(count(&land), 0);
        assert_eq!(place(&land, 0.), Ok(expected));
    }

    #[test]
    fn a_square_may_reach_ground_that_cannot_be_surveyed() {
        let source = glades();
        for i in 0..50 {
            // Record which regions this area needs without sharing.
            let x = 40. * f64::from(i);
            let asked = Arc::new(Mutex::new(HashSet::new()));
            let (all, seen) = (source.clone(), asked.clone());
            let land = source.with_biomes(move |key| {
                seen.lock().unwrap().insert(key);
                all.biome(key)
            });
            let expected = place(&land, x).unwrap();

            // Reject lookups outside those regions. If a whole square reaches
            // farther, placement should still succeed for the requested area.
            let known = asked.lock().unwrap().clone();
            let refused = Arc::new(AtomicBool::new(false));
            let (all, missed) = (source.clone(), refused.clone());
            let land = source.with_biomes(move |key| {
                if known.contains(&key) {
                    return all.biome(key);
                }
                missed.store(true, Ordering::Relaxed);
                Err("No Biome there".into())
            });
            assert_eq!(place(&land.with_shared_ground(), x), Ok(expected));
            if refused.load(Ordering::Relaxed) {
                return;
            }
        }
        panic!("no square reached another region");
    }

    #[test]
    fn another_scale_or_other_biomes_share_nothing() {
        let land = glades().with_shared_ground();
        let source = glades();
        assert!(land.clone().blends().is_some());
        assert!(
            land.with_biomes(move |key| source.biome(key))
                .blends()
                .is_none()
        );
        assert!(land.with_scale(Default::default()).blends().is_none());
    }
}
