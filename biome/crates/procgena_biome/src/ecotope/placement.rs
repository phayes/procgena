//! Bounded reference placement. Requests own cell corners, including at negative coordinates.
use super::*;
use glam::{Affine3A, DVec2, Quat, Vec2, Vec3};
use procgena_core::placement::{
    DEFAULT_SPACING_ROUNDS, Disc, Fixed2, Footprints, Lattice, Rank, Spaced, keep_spaced,
    lattice::{self, to_fixed},
};
pub use procgena_core::placement::{Mask, PlacementArea, PlacementInput};
use procgena_core::{AddressPrefix, CopyAddress, Ground, child_seed};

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
            AssetOptions::Tree(o) => o.specimen_id(seed, slot).seed(),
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

pub(super) fn cell_metres(l: &Layer) -> f32 {
    Lattice::new(l.cell).cell_metres()
}

struct Site<'a> {
    disc: Disc,
    rank: Rank,
    spacing: i64,
    entry: &'a ChildKey,
    variant: u32,
    transform: Affine3A,
    ground_gradient: Vec2,
    radius: f32,
}
impl Spaced for Site<'_> {
    fn position(&self) -> Fixed2 {
        self.disc.centre
    }
    fn rank(&self) -> Rank {
        self.rank
    }
}

impl Ecotope {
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
        evaluate(&[(self, *input)], |_| Some(input.ground), previous, None)
    }
}

/// Evaluate participating Ecotopes together, with coverage masks supplied by the Biome.
/// Each input has its own region, Ecotope salt and seed. The ground lookup must
/// supply the requested canonical level, including the required margins.
pub fn place_layers<'a>(
    sources: &[(&Ecotope, PlacementInput<'_>)],
    ground: impl Fn(u8) -> Option<&'a dyn Ground>,
) -> Result<EcotopePlacement, EcotopeError> {
    evaluate(sources, ground, None, None)
}

/// Distant displays can sample one real lattice cell from each aligned
/// power-of-two block. Descending the same seeded quadtree retains the
/// parent's representative in its child, even across negative tile edges.
/// Unvisited candidates do not participate in the preview's spacing pass.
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
    for (ecotope, input) in sources {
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
            order.push((prefix, key, layer, input));
        }
    }
    order.sort_by_key(|(prefix, _, layer, _)| (std::cmp::Reverse(layer.priority), *prefix));

    // Work backwards. The higher layer needs to supply footprints for
    // every lower candidate that can affect a decision in the requested area.
    let mut margin = 0;
    let mut windows = vec![];
    let own = area.bounds();
    let mut budget = 8_000_000u64;
    for (_, _, layer, _) in order.iter().rev() {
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
    let mut above = Footprints::new();
    let mut layers = Vec::new();
    for ((prefix, key, layer, input), (window, reach, stride)) in
        order.into_iter().zip(windows.into_iter().rev())
    {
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
        let grid = Lattice::new(layer.cell);
        let entries: Vec<_> = layer
            .entries
            .iter()
            .filter(|(_, e)| e.placement.density > 0.)
            .map(|(k, e)| {
                (
                    k,
                    &e.placement,
                    child_seed(seed, "ecotope.entry", k),
                    e.instance_density(),
                )
            })
            .collect();
        let total: f32 = entries.iter().map(|(_, _, _, density)| density).sum();
        let chance = lattice::chance(f64::from(total * grid.cell_metres().powi(2)));
        let mut sites = Vec::new();
        if total > 0. {
            for cell in representatives(grid, window, seed, stride) {
                let h = grid.hash(seed, cell);
                let rank = lattice::rank(h);
                // Even full coverage cannot admit a higher rank.
                if rank >= chance {
                    continue;
                }
                let at = grid.position(h, cell);
                let local = input.local_density(at);
                if !lattice::dense_enough(rank, chance, local) {
                    continue;
                }
                let world = at.to_world();
                // Occupancy and species choice are independent draws. Each entry
                // gets its share of occupied cells before environmental filtering.
                let mut draw = lattice::unit(h, 0x74387) * total;
                let &(entry, p, stream, _) = entries
                    .iter()
                    .find(|(_, _, _, density)| {
                        draw -= density;
                        draw < 0.
                    })
                    .unwrap_or_else(|| entries.last().unwrap());
                let hash = grid.hash(stream, cell);
                if p.clustering > 0.
                    && lattice::unit(hash, 0x4352) < p.clustering
                    && patch(stream, world, p.patch_size) < 0.45
                {
                    continue;
                }
                let scale = p.size[0] + (p.size[1] - p.size[0]) * lattice::unit(hash, 0x532);
                let radius = p.radius * scale;
                let disc = Disc::new(world, radius);
                if above.overlaps(&disc) || input.exclude.is_some_and(|x| x.overlaps(&disc)) {
                    continue;
                }
                let sample = surface.sample(world);
                if !sample.height.is_finite()
                    || !sample.gradient.is_finite()
                    || sample.slope_degrees() > p.max_slope
                {
                    continue;
                }
                let pos = at.relative_to(area.centre);
                let mut rotation =
                    Quat::from_rotation_y(lattice::unit(hash, 0x903) * std::f32::consts::TAU);
                if p.lean > 0. {
                    let angle = lattice::unit(hash, 0x913) * std::f32::consts::TAU;
                    let axis = Vec3::new(angle.cos(), 0., angle.sin());
                    rotation = Quat::from_axis_angle(
                        axis,
                        lattice::unit(hash, 0x914) * p.lean.to_radians(),
                    ) * rotation;
                }
                if p.conform > 0. {
                    let tilt = Quat::from_rotation_arc(Vec3::Y, sample.normal());
                    rotation = Quat::IDENTITY.slerp(tilt, p.conform) * rotation;
                }
                let transform = Affine3A::from_scale_rotation_translation(
                    Vec3::splat(scale),
                    rotation,
                    Vec3::new(pos.x, sample.height - p.sink, pos.y),
                );
                sites.push(Site {
                    disc,
                    entry,
                    variant: hash % p.variants,
                    transform,
                    ground_gradient: sample.gradient,
                    radius,
                    spacing: to_fixed(p.spacing as f64),
                    rank: Rank {
                        tier: 0,
                        rank,
                        local,
                        cell,
                        index: 0,
                    },
                });
            }
        }
        let keep = keep_spaced(&sites, DEFAULT_SPACING_ROUNDS, reach, |a, b| {
            let spacing = i128::from(a.spacing.max(b.spacing));
            a.disc.overlaps(&b.disc)
                || a.position().distance_squared(b.position()) < spacing * spacing
        });
        let mut instances = Vec::new();
        let mut footprints = Vec::new();
        for (site, kept) in sites.into_iter().zip(keep) {
            if !kept {
                continue;
            }
            let cell = site.rank.cell;
            if layer.algorithm == Algorithm::Points {
                let mut disc = site.disc;
                disc.radius += to_fixed(layer.clearance as f64);
                above.insert(disc);
                footprints.push(disc);
            }
            if own.contains(grid.corner(cell)) {
                instances.push(Instance {
                    address: prefix.copy(cell, 0),
                    entry: site.entry.clone(),
                    variant: site.variant,
                    transform: site.transform,
                    ground_gradient: site.ground_gradient,
                    radius: site.radius,
                });
            }
        }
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

// Smooth keyed value noise at a metric scale, continuous across requests.
fn patch(seed: u32, at: DVec2, size: f32) -> f32 {
    let p = at / f64::from(size);
    let base = p.floor();
    let t = (p - base).as_vec2();
    let t = t * t * (3. - 2. * t);
    let sample = |x: i32, z: i32| {
        lattice::unit(
            procgena_core::hash::pcg2((base.x as i32 + x) as u32, (base.y as i32 + z) as u32),
            seed,
        )
    };
    let row = |z| sample(0, z) * (1. - t.x) + sample(1, z) * t.x;
    row(0) * (1. - t.y) + row(1) * t.y
}

#[test]
fn distant_lattice_samples_are_nested_and_do_not_move_with_the_camera() {
    use glam::Vec2;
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
