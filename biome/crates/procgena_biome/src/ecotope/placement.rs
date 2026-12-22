//! Bounded GPU placement. Requests own cell corners, including at negative coordinates.
mod kept;

use super::*;
use crate::gpu::{Engine, Gathered, Inputs, LayerPlan, Order, Surface, Transitions, Uploads};
use glam::{Affine3A, Vec2};
pub use kept::{CopyGroup, GpuLayer, GpuPlacement};
use procgena_core::placement::{
    DEFAULT_SPACING_ROUNDS, Disc, FixedRect, Footprints, Lattice,
    lattice::{to_fixed, to_metres},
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
    specimens: u32,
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
    /// In a World, every region growing the same Ecotope under the same rule
    /// key gets the same specimens.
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
        child_seed(self.specimens, "ecotope.entry", key)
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
/// A later request for cover alone can keep clear of these unchanged points
/// without having to rebuild them. A request that also has solid layers fails.
#[derive(Default)]
pub struct CachedFootprints(BTreeMap<Rank, Vec<Disc>>);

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
    /// Whether there are no footprints.
    pub fn is_empty(&self) -> bool {
        self.0.values().all(Vec::is_empty)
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
            &[Source::alone(self, input)],
            |_| Some(input.ground),
            None,
            None,
            Surface::Flat,
            None,
        )
    }

    /// Place a standalone patch on the supplied surface at all levels.
    pub fn place(&self, input: &PlacementInput<'_>) -> Result<EcotopePlacement, EcotopeError> {
        evaluate(
            &[Source::alone(self, *input)],
            |_| Some(input.ground),
            None,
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
    let sources: Vec<_> = sources
        .iter()
        .map(|&(ecotope, input)| Source::alone(ecotope, input))
        .collect();
    evaluate(&sources, ground, None, None, Surface::Custom, None)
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

/// One Ecotope to place among others.
pub(crate) struct Source<'a> {
    pub ecotope: &'a Ecotope,
    pub input: PlacementInput<'a>,
    /// Picks the specimens its copies are drawn as. Sources with the same
    /// Ecotope and the same seed here share their specimens, wherever each
    /// places its copies.
    pub specimens: u32,
}

impl<'a> Source<'a> {
    /// An Ecotope whose input seed picks its specimens too.
    pub fn alone(ecotope: &'a Ecotope, input: PlacementInput<'a>) -> Self {
        Self {
            ecotope,
            input,
            specimens: input.seed,
        }
    }
}

/// The order layers are placed in: by priority, then by address.
type Rank = (Reverse<u32>, AddressPrefix);

/// How far around an area one layer has to be worked out, in fixed units.
struct Extent {
    /// Beyond the area, to settle every copy in it.
    grow: i64,
    /// The largest distance at which two of the layer's copies compete.
    reach: i64,
}

/// The sizes of one layer that decide how far its copies reach, in fixed
/// units.
struct Sizes {
    solid: bool,
    cell: i64,
    /// The largest radius of a copy, without the layer's clearance.
    radius: i64,
    /// The largest radius of a copy's footprint, with the clearance.
    footprint: i64,
    /// The largest distance at which two copies of the layer compete.
    reach: i64,
}

/// The largest radius the shader can give a copy, in fixed units. Follows its
/// `f32` rounding, so that no copy is wider.
pub(crate) fn widest_radius(entry: &Distribution) -> i64 {
    let [least, most] = entry.size;
    // Mixing two sizes can round to just above the larger one.
    let scale = if least == most { most } else { most.next_up() };
    (entry.radius * scale * 256. + 0.5).floor() as i64
}

impl Sizes {
    fn of(layer: &Layer) -> Self {
        let max = |f: fn(&Distribution) -> f32| {
            let sizes = layer.entries.values().map(|e| f(&e.placement));
            sizes.fold(0., f32::max)
        };
        let entries = layer.entries.values();
        let radius = entries.map(|e| widest_radius(&e.placement)).max();
        let radius = radius.unwrap_or(0);
        Self {
            solid: layer.algorithm == Algorithm::Points,
            cell: Lattice::new(layer.cell).cell_fixed(),
            radius,
            footprint: radius + to_fixed(layer.clearance.into()),
            reach: to_fixed(max(|p| p.spacing).into()).max(2 * radius),
        }
    }
}

/// The extents of `layers`, given in placement order, and how far beyond the
/// area the footprints of an earlier layer still matter.
///
/// Layers of one priority form a stage, and only the stages add up: however
/// many regions grow the same layer, they widen the margin once. Pass
/// `shared` to allow for solid layers of the same priorities that aren't
/// listed.
///
/// A higher stage needs to supply footprints for every lower candidate that
/// can affect a decision in the area, so this works backwards.
fn extents(layers: &[&Layer], shared: bool) -> (Vec<Extent>, i64) {
    let mut margin = 0;
    let mut extents = Vec::new();
    for stage in layers.chunk_by(|a, b| a.priority == b.priority).rev() {
        let sizes: Vec<_> = stage.iter().map(|layer| Sizes::of(layer)).collect();
        let solid = || sizes.iter().filter(|s| s.solid);

        // Cover needs the footprints around its own cells, including those of
        // the solid layers in its stage.
        for cover in sizes.iter().filter(|s| !s.solid) {
            margin = margin.max(cover.cell);
        }

        // A solid copy that matters can lose its place to a copy of another
        // layer in the stage, so those have to be known further out.
        let contested = if shared || solid().count() > 1 {
            solid()
                .map(|s| margin + s.footprint + s.cell + s.radius)
                .max()
                .unwrap_or(0)
        } else {
            0
        };
        let supplied = margin.max(contested);
        for s in sizes.iter().rev() {
            let needed = if s.solid { supplied + s.footprint } else { 0 };
            let grow = needed + s.reach * i64::from(DEFAULT_SPACING_ROUNDS) + s.cell;
            extents.push(Extent {
                grow,
                reach: s.reach,
            });
            margin = margin.max(grow + s.radius);
        }
    }
    extents.reverse();
    (extents, margin)
}

/// More than the largest footprint a valid layer can have, in metres: a
/// copy's radius and the layer's clearance, at most 32 m each. No cell is
/// wider either.
const LARGEST_FOOTPRINT: f64 = 65.;

/// How far beyond an area, in metres, a copy can still decide what stands
/// inside it. `layers` are the valid layers known to grow there. The distance
/// allows for one more layer of any kind, so if no region outside it is
/// missing from the list, none matters.
pub(crate) fn halo<'l>(layers: impl Iterator<Item = &'l Layer>) -> f64 {
    let mut order: Vec<_> = layers.collect();
    order.sort_by_key(|layer| Reverse(layer.priority));
    let (_, margin) = extents(&order, true);
    to_metres(margin) + LARGEST_FOOTPRINT
}

/// One layer to place, with the ground it is worked out over.
struct Step<'a> {
    prefix: AddressPrefix,
    key: &'a ChildKey,
    layer: &'a Layer,
    source: &'a Source<'a>,
    inputs: Inputs<'a>,
    index: usize,
    window: FixedRect,
    reach: i64,
    stride: i64,
}

impl Step<'_> {
    fn solid(&self) -> bool {
        self.layer.algorithm == Algorithm::Points
    }

    /// The seeds of the layer's spots and of its specimens.
    fn seeds(&self) -> [u32; 2] {
        [self.source.input.seed, self.source.specimens]
            .map(|seed| child_seed(seed, "ecotope.layer", self.key))
    }

    /// Plans placement around the first `seen` footprints in `above`.
    fn plan<'p>(
        &'p self,
        provider: Surface<'p>,
        (transitions, uploads): (&'p Transitions, &'p Uploads),
        above: &'p [Disc],
        seen: usize,
    ) -> LayerPlan<'p> {
        LayerPlan {
            key: self.key,
            layer: self.layer,
            input: &self.source.input,
            inputs: self.inputs,
            provider,
            index: self.index,
            seed: self.seeds()[0],
            prefix: self.prefix,
            above,
            seen,
            window: self.window,
            reach: self.reach,
            stride: self.stride,
            transitions,
            uploads,
        }
    }

    /// The layer with the copies and footprints found for it.
    fn placed(&self, instances: Vec<Instance>, footprints: Vec<Disc>) -> PlacedLayer {
        let [seed, specimens] = self.seeds();
        PlacedLayer {
            key: self.key.clone(),
            seed,
            specimens,
            prefix: self.prefix,
            settings: self.layer.clone(),
            instances: instances.into(),
            footprints: footprints.into(),
            window: self.window,
        }
    }

    /// Whether `old` is what placing this layer would give again on the same
    /// ground, under the same footprints.
    fn matches(&self, old: &PlacedLayer) -> bool {
        self.seeds() == [old.seed, old.specimens]
            && old.key == *self.key
            && old.prefix == self.prefix
            && old.settings == *self.layer
            && old.window == self.window
    }
}

/// Settles the solid `layers` of one priority, given in address order: a copy
/// gives way if it overlaps the footprint of any copy of an earlier layer,
/// even one that gives way itself.
fn settle(layers: &mut [PlacedLayer]) {
    let mut earlier = Footprints::new();
    for layer in layers {
        let clearance = to_fixed(layer.settings.clearance.into());
        let free = |footprint: &Disc| {
            !earlier.overlaps(&Disc {
                radius: footprint.radius - clearance,
                ..*footprint
            })
        };
        let instances: Vec<_> = layer
            .instances
            .iter()
            .filter(|c| free(&c.footprint))
            .cloned()
            .collect();
        let footprints: Vec<_> = layer
            .footprints
            .iter()
            .filter(|d| free(d))
            .copied()
            .collect();
        earlier.extend(layer.footprints.iter().copied());
        layer.instances = instances.into();
        layer.footprints = footprints.into();
    }
}

/// Checks that `area` is one that can be placed.
pub(crate) fn check_area(area: &PlacementArea) -> Result<(), EcotopeError> {
    if !area.centre.is_finite()
        || !area.size.is_finite()
        || area.size.min_element() <= 0.
        || area.size.max_element() > 8192.
        || area.centre.abs().max_element() > 50_000_000.
    {
        return Err("Invalid placement area".into());
    }
    Ok(())
}

/// Layers as [`evaluate_layers`] places them.
#[derive(Default)]
struct Evaluated {
    layers: Vec<PlacedLayer>,
    /// How many of the first layers are those of the previous placement.
    reused: usize,
    /// The copies of the other layers, if they stayed on the GPU. Those of
    /// cover are missing from `layers` then.
    gathered: Option<Vec<Gathered>>,
}

pub(crate) fn evaluate<'a>(
    sources: &[Source<'_>],
    ground: impl Fn(u8) -> Option<&'a dyn Ground>,
    previous: Option<&EcotopePlacement>,
    preview_budget: Option<u64>,
    provider: Surface<'_>,
    cached: Option<&CachedFootprints>,
) -> Result<EcotopePlacement, EcotopeError> {
    let previous: Vec<_> = previous.iter().flat_map(|p| &p.layers).collect();
    let evaluated = evaluate_layers(
        Engine::get,
        sources,
        ground,
        &previous,
        preview_budget,
        provider,
        cached,
        false,
    )?;
    Ok(EcotopePlacement {
        layers: evaluated.layers,
    })
}

/// Places the layers of `sources`, except for the first ones that match those
/// of `previous`. With `keep`, their copies stay on the GPU where possible.
#[allow(clippy::too_many_arguments)]
fn evaluate_layers<'a>(
    gpu: impl FnOnce() -> Result<Engine, String>,
    sources: &[Source<'_>],
    ground: impl Fn(u8) -> Option<&'a dyn Ground>,
    previous: &[&PlacedLayer],
    preview_budget: Option<u64>,
    provider: Surface<'_>,
    cached: Option<&CachedFootprints>,
    keep: bool,
) -> Result<Evaluated, EcotopeError> {
    let Some(first) = sources.first() else {
        return Ok(Evaluated::default());
    };
    let area = first.input.area;
    check_area(&area)?;
    let mut order = Vec::new();
    let mut seen = BTreeSet::new();
    for (index, source) in sources.iter().enumerate() {
        source.ecotope.validate()?;
        if source.input.area != area {
            return Err("Coverage requests must share an area".into());
        }
        for (key, layer) in &source.ecotope.layers {
            let prefix = AddressPrefix {
                layer: key.salt(),
                ..source.input.prefix
            };
            if !seen.insert(prefix) {
                return Err("Duplicate placement address prefix".into());
            }
            order.push((prefix, key, layer, source, index));
        }
    }
    order.sort_by_key(|(prefix, _, layer, _, _)| (Reverse(layer.priority), *prefix));
    if cached.is_some() && order.iter().any(|o| o.2.algorithm == Algorithm::Points) {
        return Err("Cached footprints can only thin cover".into());
    }

    // Each layer's window, with fewer candidates in a preview.
    let sorted: Vec<_> = order.iter().map(|(_, _, layer, _, _)| *layer).collect();
    let (extents, _) = extents(&sorted, false);
    let gpu = gpu()?;
    let mut steps = vec![];
    let own = area.bounds();
    let mut budget = 8_000_000u64;
    let layers_in_all = order.len() as u64;
    for ((prefix, key, layer, source, index), extent) in order.into_iter().zip(extents) {
        let grid = Lattice::new(layer.cell);
        let window = own.grow(extent.grow);
        let mut stride = 1i64;
        if let Some(target) = preview_budget {
            let limit = (target / layers_in_all).max(64);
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
        let level = layer.placement_level;
        let surface =
            ground(level).ok_or_else(|| format!("{key}: missing ground level {level}"))?;
        steps.push(Step {
            prefix,
            key,
            layer,
            source,
            inputs: Inputs::new(provider, surface, source.input.mask, gpu.most_bound()),
            index,
            window,
            reach: extent.reach,
            stride,
        });
    }

    // Layers that blend landforms over the same width share their ground.
    let mut transitions = Transitions::default();
    for step in &steps {
        let block = Lattice::new(step.layer.cell).cell_fixed() * step.stride;
        transitions.include(provider, step.index, step.window, block);
    }

    let shared = (&transitions, &Uploads::default());
    // Each layer's `seen` count tells it how many discs to avoid from the
    // start of `above`. In ordered placement, layers also avoid earlier
    // footprints in this group. Retry in stages if they exceed the budget.
    let place = |steps: &[&Step<'_>], above: &[Disc], seen: &[usize], order: Order| {
        let plans = steps
            .iter()
            .zip(seen)
            .map(|(step, &seen)| step.plan(provider, shared, above, seen))
            .collect::<Vec<_>>();
        let placed = gpu.place(&plans, order)?.map(|placed| {
            let layers = placed.copies.into_iter().zip(steps);
            let layers = layers
                .map(|((instances, footprints), step)| step.placed(instances, footprints))
                .collect::<Vec<_>>();
            (layers, placed.gathered)
        });
        Ok::<_, EcotopeError>(placed)
    };
    let place_each = |steps: &[&Step<'_>], above: &[Disc], seen: &[usize]| {
        let placed = place(steps, above, seen, Order::Alone)?;
        let (layers, _) = placed.ok_or_else(|| EcotopeError::from("Layers were not placed"))?;
        Ok::<_, EcotopeError>(layers)
    };

    // Cached footprints let us place all cover at once. Each cover layer
    // avoids only the solid layers that come before it in placement order.
    if let Some(cached) = cached {
        let mut ranks = cached.0.iter().peekable();
        let mut above: Vec<Disc> = Vec::new();
        let mut seen = Vec::new();
        for step in &steps {
            let rank = (Reverse(step.layer.priority), step.prefix);
            while let Some((_, discs)) = ranks.next_if(|(k, _)| **k < rank) {
                above.extend(discs);
            }
            seen.push(above.len());
        }
        return Ok(Evaluated {
            layers: place_each(&steps.iter().collect::<Vec<_>>(), &above, &seen)?,
            ..Default::default()
        });
    }

    let place_alone = |steps: &[&Step<'_>], above: &[Disc]| {
        place_each(steps, above, &vec![above.len(); steps.len()])
    };
    let mut reused = 0;
    let mut gathered = None;
    let mut above: Vec<Disc> = Vec::new();
    let mut layers: Vec<PlacedLayer> = Vec::new();

    // Ask the CPU for ground and mask samples one priority group at a time.
    let mut staged = steps.iter().any(|step| step.inputs.asks());
    for stage in steps.chunk_by(|a, b| a.layer.priority == b.layer.priority) {
        // Layers that share a priority are settled together, so only one with
        // a priority of its own can be used again.
        if let [step] = stage
            && layers.len() == reused
            && let Some(&old) = previous.get(reused)
            && step.matches(old)
        {
            above.extend(old.footprints.iter().copied());
            layers.push(old.clone());
            reused += 1;
            continue;
        }

        // Everything else can be placed at once, without waiting for the
        // footprints of one stage before the next.
        if !staged {
            let rest: Vec<_> = steps[layers.len()..].iter().collect();
            let order = if keep { Order::Kept } else { Order::Settled };
            let seen = vec![above.len(); rest.len()];
            if let Some((placed, kept)) = place(&rest, &above, &seen, order)? {
                layers.extend(placed);
                gathered = kept;
                break;
            }
            staged = true;
        }

        // Place the solid layers against the higher priorities alone.
        let steps: Vec<_> = stage.iter().filter(|step| step.solid()).collect();
        let mut solid = place_alone(&steps, &above)?;
        settle(&mut solid);

        // Then the cover, clear of what is left of the solid layers before it.
        // Cover with nothing solid in between is placed together.
        let mut solid = solid.into_iter();
        let mut cover: Vec<&Step<'_>> = Vec::new();
        for step in stage {
            if step.solid() {
                layers.extend(place_alone(&cover, &above)?);
                cover.clear();
                let placed = solid.next().ok_or("A solid layer was not placed")?;
                above.extend(placed.footprints.iter().copied());
                layers.push(placed);
            } else {
                cover.push(step);
            }
        }
        layers.extend(place_alone(&cover, &above)?);
    }
    Ok(Evaluated {
        layers,
        reused,
        gathered,
    })
}

#[test]
fn the_widest_radius_rounds_as_the_shader_does() {
    let widest = |radius: f32, size: [f32; 2]| {
        widest_radius(&Distribution {
            radius,
            size,
            ..serde_json::from_str(r#"{"density": 1}"#).unwrap()
        })
    };
    // Radii of whole units stay exact.
    for units in [0_u8, 1, 255] {
        assert_eq!(widest(f32::from(units) / 256., [1.; 2]), i64::from(units));
    }
    assert_eq!(widest(2., [0.5, 1.]), 512);
    // Half a unit rounds up, as does the float just below it: adding ½ to it
    // rounds to 1.
    let half = 0.5 / 256.;
    assert_eq!(widest(half, [1.; 2]), 1);
    assert_eq!(widest(half.next_down(), [1.; 2]), 1);
    assert_eq!(widest(half * 0.999, [1.; 2]), 0);
}

#[test]
fn regions_sharing_a_layer_widen_the_margin_once() {
    use procgena_core::library::{Library, assets_dir};
    let mut library = Library::new();
    crate::register(&mut library);
    library.load_assets(&assets_dir()).unwrap();
    let ecotope = |name: &str| {
        let recipe: Arc<EcotopeRecipe> = library.resolve(name).unwrap();
        recipe.ecotope.clone()
    };
    let mut stones = ecotope("boulder_field");
    for layer in stones.layers.values_mut() {
        layer.clearance = 0.5;
        for entry in layer.entries.values_mut() {
            entry.placement.radius = 1.;
        }
    }
    let meadow = ecotope("meadow");
    let margin = |regions: usize| {
        let layers = std::iter::repeat_n([&stones, &meadow], regions).flatten();
        halo(layers.flat_map(|e| e.layers.values()))
    };
    for regions in [2, 9, 54, 885] {
        assert_eq!(margin(regions), margin(1));
    }
    assert!(margin(1) < 300.);

    // The windows of the layers don't widen either, past the first pair.
    let widest = |regions: usize| {
        let mut layers: Vec<_> = std::iter::repeat_n(&stones, regions)
            .flat_map(|e| e.layers.values())
            .collect();
        layers.sort_by_key(|l| Reverse(l.priority));
        extents(&layers, false).0.iter().map(|e| e.grow).max()
    };
    assert_eq!(widest(2), widest(885));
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
