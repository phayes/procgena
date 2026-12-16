//! Bounded GPU placement. Requests own cell corners, including at negative coordinates.
use super::*;
use crate::gpu::{Engine, LayerPlan, Surface};
use glam::{Affine3A, Vec2};
use procgena_core::placement::{
    DEFAULT_SPACING_ROUNDS, Disc, Footprints, Lattice, lattice::to_fixed,
};
pub use procgena_core::placement::{Mask, PlacementArea, PlacementInput};
use procgena_core::{AddressPrefix, CopyAddress, Ground, child_seed};
use std::cmp::Reverse;

#[derive(Clone, Debug, PartialEq)]
pub struct Instance {
    pub address: CopyAddress,
    pub entry: ChildKey,
    pub variant: u32,
    pub transform: Affine3A,
    /// Height change per metre in world X and Z. Distributed roots can
    /// follow the local ground plane while their stems remain upright.
    pub ground_gradient: Vec2,
    pub radius: f32,
    /// Fixed world disc with this layer's clearance, for caching solid tiles.
    pub footprint: Disc,
}

#[derive(Debug, Clone)]
pub struct PlacedLayer {
    key: ChildKey,
    seed: u32,
    pub prefix: AddressPrefix,
    pub settings: Layer,
    instances: Arc<[Instance]>,
    footprints: Arc<[Disc]>,
    window: procgena_core::placement::FixedRect,
}

impl PlacedLayer {
    pub fn key(&self) -> &ChildKey {
        &self.key
    }
    pub fn priority(&self) -> u32 {
        self.settings.priority
    }
    pub fn seed(&self) -> u32 {
        self.seed
    }
    pub fn copies(&self) -> &[Instance] {
        &self.instances
    }
    pub fn footprints(&self) -> &[Disc] {
        &self.footprints
    }
    pub fn asset(&self, instance: &Instance) -> &Asset {
        &self.settings.entries[&instance.entry].asset
    }
    /// Derive a stable seed for each specimen independently of its placement.
    pub fn variant_seed(&self, key: &ChildKey, slot: u32) -> u32 {
        let seed = self.specimen_seed(key);
        use procgena_core::SpecimenId;
        match self.settings.entries[key].asset.options() {
            AssetOptions::Flora(o) => o.specimen_id(seed, slot).seed(),
            AssetOptions::Stone(o) => o.variant_id(seed, slot, 0.).seed(),
            AssetOptions::Deadwood(o) => SpecimenId::new(seed, o.pool_id(), slot).seed(),
            AssetOptions::Mushroom(o) => SpecimenId::new(seed, o.pool(), slot).seed(),
            AssetOptions::Plant(_) if slot == 0 => seed,
            AssetOptions::Plant(_) => procgena_core::hash::pcg2(seed, slot),
        }
    }
    pub fn specimen_seed(&self, key: &ChildKey) -> u32 {
        child_seed(self.seed, "ecotope.entry", key)
    }
}

#[derive(Debug, Clone)]
pub struct EcotopePlacement {
    layers: Vec<PlacedLayer>,
}
impl EcotopePlacement {
    pub fn layers(&self) -> &[PlacedLayer] {
        &self.layers
    }
    pub fn get(&self, key: &str) -> Option<&PlacedLayer> {
        self.layers.iter().find(|l| l.key.as_str() == key)
    }
}

/// Owned solid discs from already committed tiles, in normal placement order.
/// A later preview can thin cover against these unchanged points without
/// having to rebuild all of the higher-priority layers.
#[derive(Default)]
pub struct CachedFootprints(BTreeMap<(Reverse<u32>, AddressPrefix), Vec<Disc>>);

impl CachedFootprints {
    pub fn from_placement(placed: &EcotopePlacement) -> Self {
        let mut result = Self::default();
        for layer in placed
            .layers()
            .iter()
            .filter(|l| l.settings.algorithm == Algorithm::Points)
        {
            result.0.insert(
                (Reverse(layer.priority()), layer.prefix),
                layer
                    .copies()
                    .iter()
                    .map(|c| c.footprint)
                    .filter(|d| d.radius > 0)
                    .collect(),
            );
        }
        result
    }
    pub fn include(&mut self, tile: &Self) {
        for (&key, discs) in &tile.0 {
            self.0.entry(key).or_default().extend_from_slice(discs);
        }
    }
}

pub(super) fn cell_metres(l: &Layer) -> f32 {
    Lattice::new(l.cell).cell_metres()
}

impl Ecotope {
    /// Place on a plane at height zero without a host ground callback.
    pub fn place_flat(
        &self,
        area: PlacementArea,
        seed: u32,
    ) -> Result<EcotopePlacement, EcotopeError> {
        let input = PlacementInput::new(&procgena_core::FlatGround, area, seed);
        evaluate(
            &[(self, input)],
            |_| Some(input.ground),
            None,
            None,
            Surface::Flat,
            None,
        )
    }

    /// Place a standalone patch on the supplied surface at all levels.
    pub fn place(&self, input: &PlacementInput<'_>) -> Result<EcotopePlacement, EcotopeError> {
        self.place_reusing(input, None)
    }
    /// Reuse a prefix only when the caller retained the same surface, masks and area.
    pub fn place_reusing(
        &self,
        input: &PlacementInput<'_>,
        previous: Option<&EcotopePlacement>,
    ) -> Result<EcotopePlacement, EcotopeError> {
        evaluate(
            &[(self, *input)],
            |_| Some(input.ground),
            previous,
            None,
            Surface::Custom,
            None,
        )
    }
}

/// Evaluate participating Ecotopes together, with coverage masks supplied by the Biome.
/// Each input has its own region, Ecotope salt and seed. The ground lookup must
/// supply the requested canonical level, including the required margins.
pub fn place_layers<'a>(
    sources: &[(&Ecotope, PlacementInput<'_>)],
    ground: impl Fn(u8) -> Option<&'a dyn Ground>,
) -> Result<EcotopePlacement, EcotopeError> {
    evaluate(sources, ground, None, None, Surface::Custom, None)
}

/// Distant displays can sample one real lattice cell from each aligned
/// power-of-two block. Descending the same seeded quadtree retains the
/// parent's representative in its child, even across negative tile edges.
/// Unvisited candidates do not participate in the preview's spacing pass.
#[cfg(test)]
fn representatives(
    grid: Lattice,
    window: procgena_core::placement::FixedRect,
    seed: u32,
    stride: i64,
) -> impl Iterator<Item = procgena_core::CellId> {
    use procgena_core::CellId;
    let blocks = Lattice::from_fixed(grid.cell_fixed() * stride);
    blocks
        .cells_in(window.grow(grid.cell_fixed() * (stride - 1)))
        .filter_map(move |block| {
            if stride == 1 {
                // cells_in already checks the exact half-open window.
                return Some(block);
            }
            let mut x = i64::from(block.x()) * stride;
            let mut z = i64::from(block.z()) * stride;
            let mut half = stride / 2;
            while half > 0 {
                let hash = grid.hash(seed ^ half as u32, CellId::new(x as i32, z as i32));
                if hash & 1 != 0 {
                    x += half;
                }
                if hash & 2 != 0 {
                    z += half;
                }
                half /= 2;
            }
            let cell = CellId::new(x as i32, z as i32);
            window.contains(grid.corner(cell)).then_some(cell)
        })
}

pub(crate) fn evaluate<'a>(
    sources: &[(&Ecotope, PlacementInput<'_>)],
    ground: impl Fn(u8) -> Option<&'a dyn Ground>,
    mut previous: Option<&EcotopePlacement>,
    preview_budget: Option<u64>,
    provider: Surface<'_>,
    cached: Option<&CachedFootprints>,
) -> Result<EcotopePlacement, EcotopeError> {
    let Some((_, first)) = sources.first() else {
        return Ok(EcotopePlacement { layers: vec![] });
    };
    let area = first.area;
    if !area.centre.is_finite()
        || !area.size.is_finite()
        || area.size.min_element() <= 0.
        || area.size.max_element() > 8192.
        || area.centre.abs().max_element() > 50_000_000.
    {
        return Err("Invalid placement area".into());
    }
    let mut order = Vec::new();
    let mut seen = BTreeSet::new();
    for (index, (ecotope, input)) in sources.iter().enumerate() {
        ecotope.validate()?;
        if input.area != area {
            return Err("Coverage requests must share an area".into());
        }
        for (key, layer) in &ecotope.layers {
            let prefix = AddressPrefix {
                layer: key.salt(),
                ..input.prefix
            };
            if !seen.insert(prefix) {
                return Err("Duplicate placement address prefix".into());
            }
            order.push((prefix, key, layer, input, index));
        }
    }
    order.sort_by_key(|(prefix, _, layer, _, _)| (std::cmp::Reverse(layer.priority), *prefix));

    // Work backwards. The higher layer needs to supply footprints for
    // every lower candidate that can affect a decision in the requested area.
    let mut margin = 0;
    let mut windows = vec![];
    let own = area.bounds();
    let mut budget = 8_000_000u64;
    for (_, _, layer, _, _) in order.iter().rev() {
        let grid = Lattice::new(layer.cell);
        let max = |f: fn(&Distribution) -> f32| {
            layer
                .entries
                .values()
                .map(|e| f(&e.placement))
                .fold(0., f32::max)
        };
        let radius = to_fixed(max(|p| p.radius * p.size[1]) as f64);
        let reach = to_fixed(max(|p| p.spacing) as f64).max(radius * 2);
        let needed = if layer.algorithm == Algorithm::Cover {
            0
        } else {
            margin + radius + to_fixed(layer.clearance as f64)
        };
        let grow = needed + reach * i64::from(DEFAULT_SPACING_ROUNDS) + grid.cell_fixed();
        let window = own.grow(grow);
        let mut stride = 1i64;
        if let Some(target) = preview_budget {
            let limit = (target / order.len() as u64).max(64);
            let limit = if layer.algorithm == Algorithm::Cover {
                limit.min(180_000)
            } else {
                limit
            };
            while grid.count_in(window) / (stride * stride) as u64 > limit {
                stride *= 2;
            }
        }
        budget = budget
            .checked_sub(grid.count_in(window).div_ceil((stride * stride) as u64))
            .ok_or(
                "Placement exceeds the candidate budget. Increase cell size or reduce the area",
            )?;
        windows.push((window, reach, stride));
        margin = margin.max(grow + radius);
    }
    let gpu = Engine::get()?;
    let mut above = Footprints::new();
    let mut committed = cached.into_iter().flat_map(|x| x.0.iter()).peekable();
    let mut layers = Vec::new();
    for ((prefix, key, layer, input, index), (window, reach, stride)) in
        order.into_iter().zip(windows.into_iter().rev())
    {
        while let Some((_, discs)) =
            committed.next_if(|(k, _)| **k < (Reverse(layer.priority), prefix))
        {
            above.extend(discs.iter().copied());
        }
        let surface = ground(layer.placement_level)
            .ok_or_else(|| format!("{key}: missing ground level {}", layer.placement_level))?;
        let seed = child_seed(input.seed, "ecotope.layer", key);
        if let Some(old) = previous.and_then(|p| p.layers.get(layers.len()))
            && old.seed == seed
            && old.key == *key
            && old.prefix == prefix
            && old.settings == *layer
            && old.window == window
        {
            above.extend(old.footprints.iter().copied());
            layers.push(old.clone());
            continue;
        }
        previous = None;
        let plan = LayerPlan {
            layer,
            input,
            surface,
            provider,
            index,
            seed,
            prefix,
            above: &above,
            window,
            reach,
            stride,
        };
        let (instances, footprints) = gpu.place(plan).map_err(|e| format!("{key}: {e}"))?;
        above.extend(footprints.iter().copied());
        layers.push(PlacedLayer {
            key: key.clone(),
            seed,
            prefix,
            settings: layer.clone(),
            instances: instances.into(),
            footprints: footprints.into(),
            window,
        });
    }
    Ok(EcotopePlacement { layers })
}

#[test]
fn distant_lattice_samples_are_nested_and_do_not_move_with_the_camera() {
    use glam::{DVec2, Vec2};
    use std::collections::BTreeSet;
    let grid = Lattice::new(0.25);
    let window = PlacementArea::new(DVec2::ZERO, Vec2::splat(16.)).bounds();
    let cells = |stride| representatives(grid, window, 91, stride).collect::<BTreeSet<_>>();
    assert_eq!(cells(1), grid.cells_in(window).collect());
    assert_eq!(cells(8).len(), 64);
    assert!(cells(8).is_subset(&cells(4)));
    assert!(cells(4).is_subset(&cells(2)));
    let shifted = PlacementArea::new(DVec2::new(-0.4, 2.2), Vec2::splat(9.)).bounds();
    let expected: Vec<_> = cells(4)
        .into_iter()
        .filter(|&c| shifted.contains(grid.corner(c)))
        .collect();
    assert!(!expected.is_empty());
    assert_eq!(
        representatives(grid, shifted, 91, 4).collect::<BTreeSet<_>>(),
        expected.into_iter().collect()
    );
}
