//! Biome rules decide coverage. The Ecotopes still place all the copies.
use crate::CachedFootprints;
use crate::gpu::{self, Surface};
use crate::{Biome, Ecotope, EcotopeError, EcotopePlacement, PlacementInput, biome_seed};
use glam::DVec2;
use procgena_core::{AddressPrefix, ChildKey, Ground, RegionId, child_seed};
use procgena_terrain::{Flags, Labels, Landform, Terrain};
#[cfg(test)]
use std::sync::Mutex;

/// A local key identifies a use of an Ecotope, independently of its recipe.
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

    pub(crate) fn accepts(&self, form: Landform) -> bool {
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
    crate::ecotope::evaluate(
        &sources,
        ground,
        None,
        preview_budget,
        Surface::Custom,
        None,
    )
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
        let fields = transitions(&offers)?;
        gpu::coverage_grid(&fields, labels, columns, step)
    }

    /// Place one region on its built Terrain. The Terrain supplies the World
    /// seed and region. Compute samples its fields and labels at the sites.
    /// The request supplies the area, external mask and existing footprints.
    /// Use [`place_coverage`] for custom surfaces or cross-region agreements.
    pub fn place(
        &self,
        terrain: &Terrain,
        request: PlacementInput<'_>,
    ) -> Result<EcotopePlacement, EcotopeError> {
        self.placer(terrain)?.place(request)
    }

    fn placer<'a>(&'a self, terrain: &'a Terrain) -> Result<BiomePlacer<'a>, EcotopeError> {
        let offers: Vec<_> = self
            .offers(
                terrain.generator().options().default_seed,
                terrain.region().id,
            )
            .collect();
        let fields = transitions(&offers)?;
        Ok(BiomePlacer {
            terrain,
            offers,
            fields,
        })
    }
}

pub(crate) fn transitions<'a>(offers: &[CoverageOffer<'a>]) -> Result<Vec<Transition<'a>>, String> {
    offers
        .iter()
        .map(|&offer| {
            offer.rule.validate()?;
            Transition::new(offer, offers)
        })
        .collect()
}

/// Resolved rules and negotiated landform boundaries for parallel tile requests.
pub struct BiomePlacer<'a> {
    terrain: &'a Terrain,
    offers: Vec<CoverageOffer<'a>>,
    fields: Vec<Transition<'a>>,
}

pub(crate) fn place_resolved(
    offers: &[CoverageOffer<'_>],
    request: PlacementInput<'_>,
    surface: Surface<'_>,
    budget: Option<u64>,
    cached: Option<&CachedFootprints>,
) -> Result<EcotopePlacement, EcotopeError> {
    let sources = offers
        .iter()
        .map(|offer| {
            let mut input = request;
            input.prefix = AddressPrefix {
                region: offer.region,
                ecotope: offer.rule.key.salt(),
                ..AddressPrefix::ALONE
            };
            input.seed = offer.seed;
            (&offer.rule.ecotope, input)
        })
        .collect::<Vec<_>>();
    crate::ecotope::evaluate(
        &sources,
        |_| Some(request.ground),
        None,
        budget,
        surface,
        cached,
    )
}

impl BiomePlacer<'_> {
    /// Place real terrain samples and blend neighbours on the compute device.
    pub fn place(&self, request: PlacementInput<'_>) -> Result<EcotopePlacement, EcotopeError> {
        self.place_cached(request, None)
    }

    /// Include solid discs from a cache when placing a subset of the layers.
    pub fn place_cached(
        &self,
        request: PlacementInput<'_>,
        cached: Option<&CachedFootprints>,
    ) -> Result<EcotopePlacement, EcotopeError> {
        let request = PlacementInput {
            ground: self.terrain,
            ..request
        };
        place_resolved(
            &self.offers,
            request,
            Surface::Terrain(self.terrain, &self.fields),
            None,
            cached,
        )
    }
}

/// A built terrain shared by tiled placement requests. Native surveys are
/// evaluated in bounded GPU batches, including each rule's required halo.
pub struct PlacementRegion {
    terrain: Terrain,
}

impl PlacementRegion {
    pub fn new(terrain: Terrain, _extent: crate::PlacementArea) -> Self {
        Self { terrain }
    }
    pub fn terrain(&self) -> &Terrain {
        &self.terrain
    }
    pub fn placer<'a>(&'a self, biome: &'a Biome) -> Result<BiomePlacer<'a>, EcotopeError> {
        biome.placer(&self.terrain)
    }
}

#[cfg(test)]
fn interpolate(fraction: glam::Vec2, mut at: impl FnMut(i64, i64) -> f32) -> f32 {
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(
        mix(at(0, 0), at(1, 0), fraction.x),
        mix(at(0, 1), at(1, 1), fraction.x),
        fraction.y,
    )
}

pub(crate) struct Transition<'a> {
    pub(crate) rule: &'a EcotopeRule,
    edges: Vec<(&'a EcotopeRule, CoverageAgreement)>,
    pub(crate) width: f64,
    #[cfg(test)]
    cache: Mutex<Nodes>,
}
#[cfg(test)]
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
            #[cfg(test)]
            cache: Default::default(),
        })
    }

    pub(crate) fn agreement(
        &self,
        here: Landform,
        there: Landform,
        inside: bool,
    ) -> CoverageAgreement {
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

    #[cfg(test)]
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
    #[cfg(test)]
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
    let biome = &crate::BiomeRecipe::find(crate::library::test_library(), "pine_glade")
        .unwrap()
        .biome;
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
fn prepared_terrain_survives_a_rule_change_without_reusing_its_weights() {
    use procgena_terrain::{Boundary, Region};
    let recipe = crate::BiomeRecipe::find(crate::library::test_library(), "pine_glade").unwrap();
    let mut biome = recipe.biome.clone();
    let region = Region {
        id: RegionId(12),
        boundary: Boundary::Unbounded,
        edges: vec![],
        corners: vec![],
    };
    let terrain = biome.build(11, region, &[]).unwrap();
    let area = crate::PlacementArea::new(DVec2::new(-1., -2.), glam::Vec2::splat(32.));
    let cache = PlacementRegion::new(terrain, area);
    let request = PlacementInput::new(cache.terrain(), area, 11);
    let count = |b: &Biome| {
        cache
            .placer(b)
            .unwrap()
            .place(request)
            .unwrap()
            .layers()
            .iter()
            .map(|l| l.copies().len())
            .sum::<usize>()
    };
    assert!(count(&biome) > 0);
    for rule in &mut biome.ecotope_rules {
        rule.weight = 0.;
    }
    assert_eq!(count(&biome), 0);
}

#[test]
fn coverage_grid_matches_scalar_negotiation_at_edges_and_on_flagged_sites() {
    let mut biome = crate::BiomeRecipe::find(crate::library::test_library(), "rock_garden")
        .unwrap()
        .biome;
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
