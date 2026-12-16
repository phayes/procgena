//! Biome rules decide coverage. The Ecotopes still place all the copies.
use crate::{Biome, Ecotope, EcotopeError, EcotopePlacement, PlacementInput, biome_seed};
use glam::DVec2;
use procgena_core::{AddressPrefix, ChildKey, Ground, RegionId, child_seed};
use procgena_terrain::{Flags, Labels, Landform, Terrain};
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicU32, Ordering},
};

/// A local key identifies a use of an Ecotope, independently of its preset.
#[derive(Debug, Clone, PartialEq)]
pub struct EcotopeRule {
    pub key: ChildKey,
    pub ecotope: Ecotope,
    /// Empty matches any landform.
    pub landforms: Vec<Landform>,
    pub required: Flags,
    pub excluded: Flags,
    /// Fraction of the Ecotope's normal density on matching terrain.
    pub weight: f32,
    /// Preferred reach of a transition on each side of a boundary, in metres.
    pub blend_metres: f32,
}

impl EcotopeRule {
    pub(crate) fn validate(&self) -> Result<(), EcotopeError> {
        if self.required.intersects(self.excluded) {
            return Err(format!(
                "Conflicting required and excluded flags for {}",
                self.key
            ));
        }
        if !(0.0..=1.).contains(&self.weight)
            || !self.blend_metres.is_finite()
            || self.blend_metres < 0.
        {
            return Err(format!("Invalid weight or blend width for {}", self.key));
        }
        Ok(())
    }

    fn accepts(&self, form: Landform) -> bool {
        self.landforms.is_empty() || self.landforms.contains(&form)
    }

    pub fn matches(&self, labels: Labels) -> bool {
        self.accepts(labels.landform)
            && labels.flags.contains(self.required)
            && !labels.flags.intersects(self.excluded)
    }
}

#[derive(Clone, Copy)]
pub struct CoverageOffer<'a> {
    pub rule: &'a EcotopeRule,
    pub region: RegionId,
    seed: u32,
}

impl Biome {
    /// Offers can be collected across neighbouring regions before placement.
    pub fn offers(
        &self,
        world_seed: u32,
        region: RegionId,
    ) -> impl Iterator<Item = CoverageOffer<'_>> {
        let local = biome_seed(world_seed, region);
        self.ecotope_rules.iter().map(move |rule| CoverageOffer {
            region,
            rule,
            seed: child_seed(local, "biome.ecotope", &rule.key),
        })
    }
}

/// The wider request wins so that either neighbour can ask for a gradual edge.
/// The caller supplies a common signed distance field, including any edge noise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverageAgreement {
    reach: f32,
}

impl CoverageAgreement {
    pub fn negotiate(a: CoverageOffer<'_>, b: CoverageOffer<'_>) -> Result<Self, EcotopeError> {
        let widths = [a.rule.blend_metres, b.rule.blend_metres];
        if widths.iter().any(|w| !w.is_finite() || *w < 0.) {
            return Err("Blend widths must be finite and nonnegative".into());
        }
        Ok(Self {
            reach: widths[0].max(widths[1]),
        })
    }

    /// Positive inside this side. Reverse the distance for the other offer.
    /// The two shares sum to one before tag filtering and rule weights.
    pub fn share(self, distance: f64) -> f32 {
        if !distance.is_finite() {
            return 0.;
        }
        if distance == 0. {
            return 0.5;
        }
        if self.reach == 0. {
            return if distance > 0. { 1. } else { 0. };
        }
        let t = (0.5 + 0.5 * distance / f64::from(self.reach)).clamp(0., 1.);
        (t * t * (3. - 2. * t)) as f32
    }
}

/// Place all matching offers together. `share` returns continuous coverage
/// for each offer (e.g. [`CoverageAgreement::share`]). Interior rules may
/// overlap independently. The request's mask and hard exclusions still apply.
/// Supply labels, shares and surface samples over the padded query area.
pub fn place_coverage<'g>(
    offers: &[CoverageOffer<'_>],
    request: PlacementInput<'_>,
    labels: impl Fn(DVec2) -> Labels + Sync,
    share: impl Fn(&CoverageOffer<'_>, DVec2) -> f32 + Sync,
    ground: impl Fn(u8) -> Option<&'g dyn Ground>,
) -> Result<EcotopePlacement, EcotopeError> {
    place_weighted(
        offers,
        request,
        |_, o, p| {
            if o.rule.matches(labels(p)) {
                o.rule.weight * share(o, p).clamp(0., 1.)
            } else {
                0.
            }
        },
        ground,
        None,
    )
}

fn place_weighted<'g>(
    offers: &[CoverageOffer<'_>],
    request: PlacementInput<'_>,
    density: impl Fn(usize, &CoverageOffer<'_>, DVec2) -> f32 + Sync,
    ground: impl Fn(u8) -> Option<&'g dyn Ground>,
    preview_budget: Option<u64>,
) -> Result<EcotopePlacement, EcotopeError> {
    let mut seen = std::collections::BTreeSet::new();
    let mut masks = Vec::new();
    for (index, offer) in offers.iter().enumerate() {
        let rule = offer.rule;
        if !seen.insert((offer.region, rule.key.salt())) {
            return Err(format!("Duplicate Ecotope rule address for {}", rule.key));
        }
        rule.validate()?;
        let outer = request.mask;
        let density = &density;
        masks.push(move |p| {
            let mask = outer.map_or(1., |m| m.density(p).clamp(0., 1.));
            if mask == 0. || rule.weight == 0. {
                return 0.;
            }
            density(index, offer, p).clamp(0., rule.weight) * mask
        });
    }
    let sources = offers
        .iter()
        .zip(&masks)
        .map(|(offer, mask)| {
            let mut input = request.with_mask(mask);
            input.prefix = AddressPrefix {
                region: offer.region,
                ecotope: offer.rule.key.salt(),
                ..AddressPrefix::ALONE
            };
            input.seed = offer.seed;
            (&offer.rule.ecotope, input)
        })
        .collect::<Vec<_>>();
    crate::ecotope::evaluate(&sources, ground, None, preview_budget)
}

impl Biome {
    /// Preview a large area with a bounded subset of real candidate cells.
    /// Supply the per-rule densities (including weights) of [`Self::coverage_grid`]
    /// on the displayed surface. Use [`Self::place`] for exact local placement.
    pub fn preview_coverage(
        &self,
        region: RegionId,
        request: PlacementInput<'_>,
        budget: u64,
        density: impl Fn(usize, DVec2) -> f32 + Sync,
    ) -> Result<EcotopePlacement, EcotopeError> {
        let offers: Vec<_> = self.offers(request.seed, region).collect();
        place_weighted(
            &offers,
            request,
            |i, _, p| density(i, p),
            |_| Some(request.ground),
            Some(budget.clamp(64, 8_000_000)),
        )
    }

    /// Sample rule densities on a row-major grid of terrain labels for
    /// regional maps. Rows run along X, metres per grid interval are equal
    /// on both axes. The result follows the rule order. Transitions below
    /// grid resolution are represented by adjacent samples.
    pub fn coverage_grid(
        &self,
        labels: &[Labels],
        columns: usize,
        step: f64,
    ) -> Result<Vec<Vec<f32>>, EcotopeError> {
        if columns == 0
            || labels.is_empty()
            || !labels.len().is_multiple_of(columns)
            || !step.is_finite()
            || step <= 0.
        {
            return Err("Expected a rectangular label grid with positive spacing".into());
        }
        let offers: Vec<_> = self.offers(0, RegionId(0)).collect();
        offers
            .iter()
            .map(|&offer| {
                offer.rule.validate()?;
                let field = Transition::new(offer, &offers)?;
                Ok(field.grid(labels, columns, step))
            })
            .collect()
    }

    /// Place one region on its built Terrain. The Terrain supplies the World
    /// seed, region, labels and analytic ground at every placement level.
    /// The request supplies the area, external mask and existing footprints.
    /// Use [`place_coverage`] for custom surfaces or cross-region agreements.
    pub fn place(
        &self,
        terrain: &Terrain,
        request: PlacementInput<'_>,
    ) -> Result<EcotopePlacement, EcotopeError> {
        self.placer(terrain, None)?.place(request)
    }

    fn placer<'a>(
        &'a self,
        terrain: &'a Terrain,
        region: Option<&PlacementRegion>,
    ) -> Result<BiomePlacer<'a>, EcotopeError> {
        let offers: Vec<_> = self
            .offers(
                terrain.generator().options().default_seed,
                terrain.region().id,
            )
            .collect();
        let fields = offers
            .iter()
            .map(|&offer| {
                offer.rule.validate()?;
                let field = Transition::new(offer, &offers)?;
                let grid = region.and_then(|r| r.grid(&field));
                Ok::<_, String>((field, grid))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(BiomePlacer {
            terrain,
            offers,
            fields,
            features: terrain.features().next().is_some(),
        })
    }
}

/// A prepared set of coverage agreements and terrain samples. Copy
/// ownership and spacing are still resolved by each Ecotope request.
pub struct BiomePlacer<'a> {
    terrain: &'a Terrain,
    offers: Vec<CoverageOffer<'a>>,
    fields: Vec<(Transition<'a>, Option<NodeGrid>)>,
    features: bool,
}

impl BiomePlacer<'_> {
    /// Place a tile with its normal spacing halo, sharing only the
    /// camera-independent terrain classification with neighbouring tiles.
    pub fn place(&self, request: PlacementInput<'_>) -> Result<EcotopePlacement, EcotopeError> {
        let terrain = self.terrain;
        place_weighted(
            &self.offers,
            request,
            |index, offer, p| {
                if !terrain.region().boundary.contains(p) {
                    return 0.;
                }
                let rule = offer.rule;
                let (field, grid) = &self.fields[index];
                if rule.landforms.is_empty() && rule.required.is_empty() && rule.excluded.is_empty()
                {
                    return rule.weight;
                }
                if field.width == 0. {
                    return rule.weight * f32::from(rule.matches(terrain.annotate(p)));
                }
                // Flags are hard constraints, including in the transition band.
                if !rule.required.is_empty() || !rule.excluded.is_empty() {
                    let flags = if self.features {
                        terrain.annotate(p).flags
                    } else {
                        Flags::NONE
                    };
                    if !flags.contains(rule.required) || flags.intersects(rule.excluded) {
                        return 0.;
                    }
                }
                if let Some(grid) = grid
                    && let Some(weight) = grid.sample(field, terrain, p)
                {
                    return rule.weight * weight;
                }
                rule.weight * field.sample(p, |at| terrain.annotate(at).landform)
            },
            |_| Some(terrain),
            None,
        )
    }
}

/// Terrain labels shared by tiled placement requests. Keep this with the
/// built terrain while editing the Biome's rules. Only terrain and lattice
/// spacing affect these labels. Every placer recomputes its own agreements.
pub struct PlacementRegion {
    terrain: Terrain,
    extent: crate::PlacementArea,
    grids: Mutex<Vec<Arc<LabelGrid>>>,
}

impl PlacementRegion {
    /// `extent` bounds the shared cache. Outside it, placement samples the
    /// same field with the ordinary sparse cache.
    pub fn new(terrain: Terrain, extent: crate::PlacementArea) -> Self {
        Self {
            terrain,
            extent,
            grids: Mutex::default(),
        }
    }

    pub fn terrain(&self) -> &Terrain {
        &self.terrain
    }

    /// Resolve one set of rules for any number of parallel tile requests.
    pub fn placer<'a>(&'a self, biome: &'a Biome) -> Result<BiomePlacer<'a>, EcotopeError> {
        biome.placer(&self.terrain, Some(self))
    }

    fn grid(&self, field: &Transition<'_>) -> Option<NodeGrid> {
        if field.width <= 0.
            || field.rule.landforms.is_empty()
            || field.rule.ecotope.layers.is_empty()
        {
            return None;
        }
        let step = (field.width / 4.).max(0.125);
        let mut grids = self.grids.lock().unwrap();
        let labels = if let Some(i) = grids.iter().position(|g| g.step == step) {
            grids.remove(i)
        } else {
            Arc::new(LabelGrid::new(self.extent, step)?)
        };
        // Retain just the last two resolutions across slider changes.
        if grids.len() == 2 {
            grids.remove(0);
        }
        grids.push(labels.clone());
        drop(grids);
        Some(NodeGrid {
            blocks: (0..labels.blocks.len()).map(|_| OnceLock::new()).collect(),
            labels,
        })
    }
}

// Four spare nodes for the blend on either side, plus one corner for
// bilinear interpolation into the neighbour.
const BLOCK: i64 = 128;
const SIDE: usize = BLOCK as usize + 1;
const PITCH: usize = SIDE + 8;

struct LabelGrid {
    start: glam::I64Vec2,
    size: glam::I64Vec2,
    step: f64,
    blocks: Vec<OnceLock<Vec<Landform>>>,
}

impl LabelGrid {
    fn new(area: crate::PlacementArea, step: f64) -> Option<Self> {
        if !area.centre.is_finite()
            || !area.size.is_finite()
            || area.centre.abs().max_element() > 50_000_000.
            || area.size.min_element() <= 0.
            || area.size.max_element() > 8192.
        {
            return None;
        }
        let half = area.size.as_dvec2() * 0.5 + 64.;
        let metres = step * BLOCK as f64;
        let start = ((area.centre - half) / metres).floor().as_i64vec2();
        let size = ((area.centre + half) / metres).ceil().as_i64vec2() - start;
        let len = (size.x * size.y) as usize;
        if len > 80_000_000 / (PITCH * PITCH) {
            return None;
        }
        Some(Self {
            start,
            size,
            step,
            blocks: (0..len).map(|_| OnceLock::new()).collect(),
        })
    }
}

struct NodeGrid {
    labels: Arc<LabelGrid>,
    blocks: Vec<OnceLock<Weights>>,
}

enum Weights {
    Uniform(f32),
    Dense(Vec<f32>),
    Negotiated(Vec<AtomicU32>),
}

impl NodeGrid {
    fn sample(&self, field: &Transition<'_>, terrain: &Terrain, p: DVec2) -> Option<f32> {
        let grid = &self.labels;
        let xy = p / grid.step;
        let floor = xy.floor();
        let node = floor.as_i64vec2() - grid.start * BLOCK;
        if node.min_element() < 0 {
            return None;
        }
        let block = node / BLOCK;
        if !block.cmplt(grid.size).all() {
            return None;
        }
        let slot = (block.y * grid.size.x + block.x) as usize;
        let tags = grid.blocks[slot].get_or_init(|| {
            let start = (grid.start + block) * BLOCK - 4;
            terrain
                .label_grid(start, glam::UVec2::splat(PITCH as u32), grid.step)
                .into_iter()
                .map(|l| l.landform)
                .collect()
        });
        let weights = self.blocks[slot].get_or_init(|| Weights::new(field, tags, grid.step));
        if let Weights::Uniform(value) = weights {
            return Some(*value);
        }
        let local = node - block * BLOCK;
        Some(interpolate((xy - floor).as_vec2(), |x, z| {
            let pos = local + glam::I64Vec2::new(x, z);
            let i = pos.y as usize * SIDE + pos.x as usize;
            match weights {
                Weights::Uniform(value) => *value,
                Weights::Dense(data) => data[i],
                Weights::Negotiated(data) => {
                    // A racing miss can only compute the same weight twice.
                    let cached = f32::from_bits(data[i].load(Ordering::Relaxed));
                    if !cached.is_nan() {
                        return cached;
                    }
                    let weight = field.node(pos + 4, grid.step, |q| {
                        tags[q.y as usize * PITCH + q.x as usize]
                    });
                    data[i].store(weight.to_bits(), Ordering::Relaxed);
                    weight
                }
            }
        }))
    }
}

impl Weights {
    fn new(field: &Transition<'_>, tags: &[Landform], step: f64) -> Self {
        let inside = field.rule.accepts(tags[0]);
        if tags.iter().all(|&tag| field.rule.accepts(tag) == inside) {
            return Self::Uniform(f32::from(inside));
        }
        // When neighbours can widen a blend, the nearest opposite tag
        // need not give the strongest share. Keep the full negotiation.
        if field.width != f64::from(field.rule.blend_metres) {
            return Self::Negotiated(
                (0..SIDE * SIDE)
                    .map(|_| AtomicU32::new(f32::NAN.to_bits()))
                    .collect(),
            );
        }
        let edge = CoverageAgreement {
            reach: field.rule.blend_metres,
        };
        // Bounded squared Euclidean distance transform. For each row,
        // look up the nearest accepted and rejected offsets in a nine-bit
        // window. Then minimise dx² + dz² over the nine rows. A missing
        // match is five steps away and always outside the blend.
        const DISTANCES: [[u8; 2]; 512] = {
            let mut table = [[25; 2]; 512];
            let mut bits = 0;
            while bits < 512 {
                let mut x = 0_i32;
                while x < 9 {
                    let side = (bits >> x) & 1;
                    let d = (x - 4).pow(2) as u8;
                    if d < table[bits][side] {
                        table[bits][side] = d;
                    }
                    x += 1;
                }
                bits += 1;
            }
            table
        };
        let mut rows = Vec::with_capacity(SIDE * PITCH);
        for row in tags.as_chunks::<PITCH>().0 {
            let mut mask = 0usize;
            for (x, &tag) in row.iter().enumerate() {
                mask = (mask << 1 | usize::from(field.rule.accepts(tag))) & 511;
                if x >= 8 {
                    rows.push(DISTANCES[mask]);
                }
            }
        }
        let shares: [f32; 26] = std::array::from_fn(|d| {
            let distance = ((d as f64).sqrt() - 0.5) * step;
            if distance >= field.width || distance <= 0. {
                0.
            } else {
                edge.share(-distance)
            }
        });
        let mut values = Vec::with_capacity(SIDE * SIDE);
        for z in 0..SIDE {
            for x in 0..SIDE {
                let i = z * SIDE + x;
                let inside = rows[i + 4 * SIDE][1] == 0;
                let opposite = usize::from(!inside);
                let mut nearest = 25;
                for dz in 0..9 {
                    let dx2 = rows[i + dz * SIDE][opposite];
                    nearest = nearest.min(dx2 + (dz as i32 - 4).pow(2) as u8);
                }
                let w = shares[nearest as usize];
                values.push(if inside { 1. - w } else { w });
            }
        }
        Self::Dense(values)
    }
}

fn interpolate(fraction: glam::Vec2, mut at: impl FnMut(i64, i64) -> f32) -> f32 {
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(
        mix(at(0, 0), at(1, 0), fraction.x),
        mix(at(0, 1), at(1, 1), fraction.x),
        fraction.y,
    )
}

struct Transition<'a> {
    rule: &'a EcotopeRule,
    edges: Vec<(&'a EcotopeRule, CoverageAgreement)>,
    width: f64,
    cache: std::sync::Mutex<Nodes>,
}
#[derive(Default)]
struct Nodes {
    tags: std::collections::HashMap<glam::I64Vec2, Landform>,
    weights: std::collections::HashMap<glam::I64Vec2, f32>,
}

impl<'a> Transition<'a> {
    fn new(offer: CoverageOffer<'a>, offers: &[CoverageOffer<'a>]) -> Result<Self, String> {
        let rule = offer.rule;
        let mut width = rule.blend_metres;
        let mut edges = vec![];
        for &other in offers {
            // Only rules exchanging landforms have an edge to negotiate.
            if !rule.landforms.is_empty()
                && !other.rule.landforms.is_empty()
                && rule.landforms.iter().any(|&f| !other.rule.accepts(f))
                && other.rule.landforms.iter().any(|&f| !rule.accepts(f))
                && !rule.required.intersects(other.rule.excluded)
                && !other.rule.required.intersects(rule.excluded)
            {
                let edge = CoverageAgreement::negotiate(offer, other)?;
                width = width.max(edge.reach);
                edges.push((other.rule, edge));
            }
        }
        Ok(Self {
            rule,
            edges,
            width: f64::from(width),
            cache: Default::default(),
        })
    }

    fn agreement(&self, here: Landform, there: Landform, inside: bool) -> CoverageAgreement {
        let mut agreement = CoverageAgreement {
            reach: self.rule.blend_metres,
        };
        for &(other, edge) in &self.edges {
            if other.accepts(here) != inside && other.accepts(there) == inside {
                agreement.reach = agreement.reach.max(edge.reach);
            }
        }
        agreement
    }

    // The same offsets, distances and landform pairs repeat at every
    // grid point. Negotiate each pair once, then reuse its shares. The
    // per-site flags still gate the final density, including inside blends.
    fn grid(&self, labels: &[Labels], columns: usize, step: f64) -> Vec<f32> {
        let accepts = Landform::ALL.map(|form| self.rule.accepts(form));
        let mut taps = Vec::new();
        if self.width > 0.5 * step && !self.rule.landforms.is_empty() {
            let stride = (self.width / (4. * step)).ceil().clamp(1., 1_000_000.) as i64;
            let agreements = Landform::ALL.map(|here| {
                Landform::ALL.map(|there| self.agreement(here, there, accepts[here as usize]))
            });
            for dz in -4..=4 {
                for dx in -4..=4 {
                    let offset = glam::I64Vec2::new(dx, dz) * stride;
                    let distance = (offset.as_dvec2().length() - 0.5 * stride as f64) * step;
                    if distance >= self.width || distance <= 0. {
                        continue;
                    }
                    let shares = Landform::ALL.map(|here| {
                        Landform::ALL.map(|there| {
                            let (a, b) = (here as usize, there as usize);
                            if accepts[a] == accepts[b] {
                                0.
                            } else {
                                agreements[a][b].share(-distance)
                            }
                        })
                    });
                    taps.push((offset, shares));
                }
            }
        }
        let rows = labels.len() / columns;
        let mut result = Vec::with_capacity(labels.len());
        for (z, row) in labels.chunks_exact(columns).enumerate() {
            for (x, label) in row.iter().enumerate() {
                if !label.flags.contains(self.rule.required)
                    || label.flags.intersects(self.rule.excluded)
                {
                    result.push(0.);
                    continue;
                }
                let here = label.landform as usize;
                let mut penetration = 0f32;
                for (offset, shares) in &taps {
                    let col = (x as i64 + offset.x).clamp(0, columns as i64 - 1);
                    let row = (z as i64 + offset.y).clamp(0, rows as i64 - 1);
                    let there = labels[row as usize * columns + col as usize].landform as usize;
                    penetration = penetration.max(shares[here][there]);
                }
                let share = if accepts[here] {
                    1. - penetration
                } else {
                    penetration
                };
                result.push(self.rule.weight * share);
            }
        }
        result
    }

    fn node(
        &self,
        node: glam::I64Vec2,
        step: f64,
        mut tag: impl FnMut(glam::I64Vec2) -> Landform,
    ) -> f32 {
        let here = tag(node);
        let inside = self.rule.accepts(here);
        if self.width <= 0.5 * step || self.rule.landforms.is_empty() {
            return f32::from(inside);
        }
        let stride = (self.width / (4. * step)).ceil().clamp(1., 1_000_000.) as i64;
        let mut penetration = 0f32;
        for dz in -4..=4 {
            for dx in -4..=4 {
                let offset = glam::I64Vec2::new(dx, dz) * stride;
                let distance = (offset.as_dvec2().length() - 0.5 * stride as f64) * step;
                if distance >= self.width || distance <= 0. {
                    continue;
                }
                let there = tag(node + offset);
                if self.rule.accepts(there) == inside {
                    continue;
                }
                let agreement = self.agreement(here, there, inside);
                penetration = penetration.max(agreement.share(-distance));
            }
        }
        if inside {
            1. - penetration
        } else {
            penetration
        }
    }
    fn sample(&self, p: DVec2, label: impl Fn(DVec2) -> Landform) -> f32 {
        if self.rule.landforms.is_empty() {
            return 1.;
        }
        // Four samples per reach. Locate the edge halfway between the
        // nearest differently classified samples and interpolate at p.
        let step = (self.width / 4.).max(0.125);
        let grid = p / step;
        let origin = grid.floor();
        let fraction = (grid - origin).as_vec2();
        let mut cache = self.cache.lock().unwrap();
        // Sparse rules may visit widely separated parts of a large query.
        // Bound scratch memory independently of the number of candidates.
        if cache.tags.len() > 131_072 {
            cache.tags.clear();
        }
        if cache.weights.len() > 131_072 {
            cache.weights.clear();
        }
        let Nodes { tags, weights } = &mut *cache;
        let mut tag = |node: glam::I64Vec2| {
            *tags
                .entry(node)
                .or_insert_with(|| label(node.as_dvec2() * step))
        };
        let mut at = |x, y| {
            let node = origin.as_i64vec2() + glam::I64Vec2::new(x, y);
            *weights
                .entry(node)
                .or_insert_with(|| self.node(node, step, &mut tag))
        };
        interpolate(fraction, &mut at)
    }
}

#[test]
fn negotiated_landform_field_crosses_a_straight_edge() {
    let biome = &crate::BiomePreset::named("pine_glade").unwrap().biome;
    let offers: Vec<_> = biome.offers(1, RegionId(1)).collect();
    let field = |key: &str| {
        Transition::new(
            *offers.iter().find(|o| o.rule.key.as_str() == key).unwrap(),
            &offers,
        )
        .unwrap()
    };
    let left = field("glade");
    let right = field("pines");
    let sample = |field: &Transition<'_>, x: f64| {
        field.sample(DVec2::new(x, 0.), |p| {
            if p.x < -0.5 {
                Landform::Plain
            } else {
                Landform::Slope
            }
        })
    };
    // The edge is at x = -0.5. Both sides use the pines' four-metre
    // reach. At x = -3 the meadow has t = 0.8125 in the cubic ramp.
    assert_eq!(sample(&left, -6.), 1.);
    assert_eq!(sample(&right, -6.), 0.);
    assert!((sample(&left, -3.) - 0.90771484).abs() < 1e-6);
    assert_eq!(sample(&left, -0.5), 0.5);
    assert_eq!(sample(&right, -0.5), 0.5);
    for x in [-3.7, -1.25, 0.3, 2.7, 6.] {
        assert!((sample(&left, x) + sample(&right, x) - 1.).abs() < 1e-6);
    }
}

#[test]
fn bounded_distance_transform_matches_the_negotiated_stencil() {
    use glam::I64Vec2;
    let preset = crate::BiomePreset::named("pine_glade").unwrap();
    let offers: Vec<_> = preset.biome.offers(1, RegionId(1)).collect();
    let offer = |key: &str| *offers.iter().find(|o| o.rule.key.as_str() == key).unwrap();
    let field = Transition::new(offer("pines"), &offers).unwrap();
    let step = field.width / 4.;
    // Thin diagonal bands, isolated nodes, right-angle corners,
    // and both polarities along all four edges of the padded block.
    let tag = |p: I64Vec2| {
        if (p.x + 2 * p.y) % 29 == 0
            || ((p.x / 17) ^ (p.y / 23)) & 1 != 0
            || (p.x % 13 == 0 && p.y % 7 == 0)
        {
            Landform::Slope
        } else {
            Landform::Plain
        }
    };
    let tags: Vec<_> = (0..PITCH * PITCH)
        .map(|i| tag(I64Vec2::new((i % PITCH) as i64, (i / PITCH) as i64)))
        .collect();
    let Weights::Dense(values) = Weights::new(&field, &tags, step) else {
        panic!("expected a distance field")
    };
    for (i, &value) in values.iter().enumerate() {
        let p = I64Vec2::new((i % SIDE) as i64, (i / SIDE) as i64) + 4;
        assert_eq!(
            value.to_bits(),
            field.node(p, step, tag).to_bits(),
            "at {p}"
        );
    }
    let other = Transition::new(offer("glade"), &offers).unwrap();
    assert!(matches!(
        Weights::new(&other, &tags, step),
        Weights::Negotiated(_)
    ));
}

#[test]
fn cached_terrain_survives_a_rule_change_without_reusing_its_weights() {
    use procgena_terrain::{Boundary, Region};
    let preset = crate::BiomePreset::named("pine_glade").unwrap();
    let mut biome = preset.biome.clone();
    let region = Region {
        id: RegionId(12),
        boundary: Boundary::Unbounded,
        edges: vec![],
        corners: vec![],
    };
    let terrain = biome.build(11, region, &[]).unwrap();
    let area = crate::PlacementArea::new(DVec2::new(-1., -2.), glam::Vec2::splat(32.));
    let cache = PlacementRegion::new(terrain, area);
    let samples = |biome: &Biome| {
        let placer = cache.placer(biome).unwrap();
        let mut result = Vec::new();
        for (field, grid) in &placer.fields {
            let grid = grid.as_ref().unwrap();
            for z in [-7.25, -0.125, 0., 0.25, 6.25] {
                for x in -20..20 {
                    let p = DVec2::new(f64::from(x) + 0.375, z);
                    let expected = field.sample(p, |q| cache.terrain().annotate(q).landform);
                    let got = grid.sample(field, cache.terrain(), p).unwrap();
                    assert_eq!(expected.to_bits(), got.to_bits(), "at {p}");
                    result.push(got);
                }
            }
        }
        result
    };
    let before = samples(&biome);
    for rule in &mut biome.ecotope_rules {
        rule.landforms = if rule.key.as_str() == "pines" {
            vec![Landform::Plain, Landform::Valley, Landform::Basin]
        } else {
            vec![Landform::Slope, Landform::Ridge, Landform::Peak]
        };
    }
    assert_ne!(before, samples(&biome));
}

#[test]
fn coverage_grid_matches_scalar_negotiation_at_edges_and_on_flagged_sites() {
    let mut biome = crate::BiomePreset::named("rock_garden")
        .unwrap()
        .biome
        .clone();
    let rule = biome
        .ecotope_rules
        .iter_mut()
        .find(|r| r.key.as_str() == "grass")
        .unwrap();
    rule.required = Flags::WET;
    let offers: Vec<_> = biome.offers(0, RegionId(0)).collect();
    for (cols, rows) in [(1, 13), (17, 9), (28, 1)] {
        let labels: Vec<_> = (0..cols * rows)
            .map(|i| Labels {
                landform: Landform::ALL[(i * 7 + i / 9) % Landform::ALL.len()],
                flags: [
                    Flags::NONE,
                    Flags::ROAD,
                    Flags::WET,
                    Flags::UNDERWATER,
                    Flags::WET | Flags::ROAD,
                ][i % 5],
            })
            .collect();
        for step in [0.05, 0.4, 1., 2., 6.] {
            let grid = biome.coverage_grid(&labels, cols, step).unwrap();
            for (layer, &offer) in offers.iter().enumerate() {
                let rule = offer.rule;
                let field = Transition::new(offer, &offers).unwrap();
                for (i, label) in labels.iter().enumerate() {
                    let pos = glam::I64Vec2::new((i % cols) as i64, (i / cols) as i64);
                    let expected = if label.flags.contains(rule.required)
                        && !label.flags.intersects(rule.excluded)
                    {
                        rule.weight
                            * field.node(pos, step, |p| {
                                let x = p.x.clamp(0, cols as i64 - 1) as usize;
                                let z = p.y.clamp(0, rows as i64 - 1) as usize;
                                labels[z * cols + x].landform
                            })
                    } else {
                        0.
                    };
                    assert_eq!(
                        grid[layer][i], expected,
                        "{cols}x{rows} {pos:?} {} step {step}",
                        rule.key
                    );
                }
            }
        }
    }
}
