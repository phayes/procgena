//! Find the regions that contribute to the ground at a point in a World.
//!
//! Each region has a reference point called its *site*. The nearest site
//! determines which region a point belongs to. Near a border, neighbouring
//! regions also contribute. Each region's blend width sets how far its
//! influence extends beyond the border.
//!
//! Use [`candidates`] once for a circular area, then call [`weights`] for each
//! point in it. For a single point, use a radius of zero.
//!
//! For warped borders, call [`candidates_on_ground`] with ground coordinates.
//! Add [`Warp::displacement`] to each point before computing its weights.

use std::fmt;

use glam::{DMat2, DVec2, IVec2};

use crate::calibration::NOISE_SLOPE_MAX;
use crate::cover_map::CoverMap;
use crate::elevation::ElevationOptions;
use crate::field::{Band, Octave};
use crate::graph::{ROW, RegionGraph, RegionKey};
use crate::hash::{GRAPH_LOOKUP_WARP_X, GRAPH_LOOKUP_WARP_Z, derive_seed, seed_for};
use crate::noise::{LACUNARITY, gradient_noise_precise_value, octave_rotation};
use crate::options::TerrainOptions;
use crate::scale::WorldScale;
use crate::tin::TinTolerance;
use crate::warp::{BorderWarp, BorderWarpError};

/// Maximum distance to the nearest site on the regular lattice, expressed as a
/// fraction of the site spacing.
const LATTICE_GAP: f64 = 0.577_350_269_189_625_8;

/// Extra search distance in metres to allow for rounding.
const SLACK: f64 = 1.0e-3;

/// Upper bound on the absolute value of one layer of gradient noise.
const NOISE_BOUND: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// Rate of change of the two-region blend at the border. Divide by the larger
/// blend width in metres to get the rate per metre.
const BORDER_SLOPE: f64 = 0.9375;

/// Fraction of the warp amplitude added to searches to cover rounding
/// in the GPU's single-precision calculations.
const WARP_SLACK: f64 = 1.0e-5;

/// Weight of each successive octave relative to the previous one.
const WARP_GAIN: f64 = 0.5;

/// Supplies the region layout and terrain settings for a World's blended
/// ground.
///
/// Repeated calls with the same inputs must give the same results.
pub trait BlendSource {
    /// Returns the World's region layout and border warp settings.
    fn graph(&self) -> &RegionGraph;

    /// Returns the World seed. It overrides each terrain's default seed.
    fn seed(&self) -> u32;

    /// Returns the underlying elevation settings shared by all regions.
    fn elevation(&self) -> &ElevationOptions;

    /// Returns the terrain settings for region `key`, scaled to the World. The
    /// settings must pass [`TerrainOptions::validate`].
    ///
    /// # Errors
    ///
    /// Return an error if no terrain can be determined for `key`.
    fn terrain(&self, key: RegionKey) -> Result<TerrainOptions, String>;

    /// Returns an upper bound on
    /// [`EdgeOptions::blend`](crate::EdgeOptions::blend) across the World, in
    /// metres. It must be at least [`MIN_BLEND`](crate::MIN_BLEND).
    ///
    /// The default is infinity. A tighter bound can speed up sampling, but any
    /// wider blend will be limited to this value.
    fn max_blend(&self) -> f64 {
        f64::INFINITY
    }

    /// Returns how much the World stretches its landscape. Landforms are
    /// measured over distances and bends stretched the same way.
    fn scale(&self) -> WorldScale {
        WorldScale::default()
    }

    /// Returns how closely ground meshes must follow the World's ground. Build
    /// every mesh of one World with the same value so that neighbours meet.
    fn mesh_tolerance(&self) -> TinTolerance {
        TinTolerance::GENERAL
    }
}

/// How the plants, stones and other cover of one region mix with its
/// neighbours'. See [`CoverSource`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoverPatches {
    /// How far the region's cover reaches across its borders, in metres, at
    /// least [`MIN_BLEND`](crate::MIN_BLEND). Capped at half the graph's site
    /// spacing, like the ground's blend.
    pub width: f64,
    /// About how wide a patch of cover is where regions mix, in metres: 1
    /// to 4096.
    pub wavelength: f64,
}

/// Supplies cover settings and a cover map for a World.
///
/// Exactly one region supplies cover at each point. Near a border, a patch
/// from a neighbour can replace the region shown on the [`cover_map`](Self::cover_map).
pub trait CoverSource: BlendSource {
    /// Returns how region `key`'s cover mixes with its neighbours'.
    ///
    /// # Errors
    ///
    /// Return an error if nothing can be determined for `key`.
    fn cover(&self, key: RegionKey) -> Result<CoverPatches, String>;

    /// Returns the World limit on [`CoverPatches::width`] in metres.
    /// Wider patches have their reach capped at this distance.
    ///
    /// Keep the limit close to the largest reach in use. Each request reads
    /// this much extra map on all sides and can fail if the area is too large.
    fn max_cover(&self) -> f64;

    /// Returns the cover map before patch mixing. Build it from this World's
    /// [`graph`](BlendSource::graph).
    fn cover_map(&self) -> &CoverMap;
}

/// An error while finding [`candidates`] for an area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookupError<E> {
    /// The search extends beyond the graph's range of region keys or has
    /// non-finite bounds.
    OutOfRange,
    /// The blend width callback returned this error.
    Width(E),
}

impl<E: fmt::Display> fmt::Display for LookupError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfRange => f.write_str("the area lies beyond the regions the graph can name"),
            Self::Width(reason) => reason.fmt(f),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for LookupError<E> {}

/// A region that may affect the blend in the area passed to [`candidates`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate {
    /// Identifies the region in the graph.
    pub key: RegionKey,
    /// Position of the region's site in world coordinates (x, z), in metres.
    pub site: DVec2,
    /// Effective blend width in metres, after applying the width limits.
    pub width: f64,
}

/// The line of points equally distant from two sites. Distances are positive
/// on the first site's side and negative on the second's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bisector {
    /// Unit vector perpendicular to the line, pointing towards the first site.
    pub normal: DVec2,
    /// Signed distance from the chosen origin to the line, in metres.
    pub offset: f64,
}

impl Bisector {
    /// Constructs the line halfway between distinct sites `a` and `b`. Give
    /// both sites and `origin` in the same coordinate system, in metres.
    pub fn new(a: DVec2, b: DVec2, origin: DVec2) -> Self {
        let normal = (a - b).normalize();
        Self {
            normal,
            offset: (origin - 0.5 * (a + b)).dot(normal),
        }
    }

    /// Returns the signed distance to the line in metres. For a world point
    /// `p`, pass `p - origin` as `local`. The result is zero on the line.
    pub fn distance(&self, local: DVec2) -> f64 {
        self.normal.dot(local) + self.offset
    }
}

/// Lists the regions that may affect the blend within `radius` metres of
/// `centre`, sorted by region key. Pass a finite centre in world metres and a
/// finite, non-negative radius.
///
/// Supply each region's blend width in metres through `width`. The callback
/// may be called for regions absent from the result. Widths are capped at both
/// `max_width` and half the graph's site spacing. Use `f64::INFINITY` for
/// `max_width` if the largest width is unknown.
///
/// # Errors
///
/// Returns [`LookupError::OutOfRange`] if the search exceeds the graph's
/// coordinate range, or [`LookupError::Width`] if `width` fails.
///
/// # Panics
///
/// Panics if `radius` is negative or NaN, if `max_width` is zero, negative or
/// NaN, or if `width` returns zero, a negative value or NaN.
pub fn candidates<E>(
    graph: &RegionGraph,
    centre: DVec2,
    radius: f64,
    max_width: f64,
    mut width: impl FnMut(RegionKey) -> Result<f64, E>,
) -> Result<Vec<Candidate>, LookupError<E>> {
    assert!(radius >= 0.0, "the radius of the area must not be negative");
    assert!(max_width > 0.0, "the largest blend width must be positive");
    let max_width = max_width.min(0.5 * graph.options().size);
    let radius = padded(radius) + rounding(centre);

    // Use the nearest site as a reference for the search radius.
    let nearest = sites_within(graph, centre, widest_gap(graph))
        .ok_or(LookupError::OutOfRange)?
        .into_iter()
        .map(|(_, site)| site.distance(centre))
        .min_by(f64::total_cmp)
        .ok_or(LookupError::OutOfRange)?;

    // Bound the nearest site distance by both the widest gap and the
    // distance to the centre's nearest site plus the radius. Contributing
    // sites can be at most two blend widths farther away.
    let reach = radius + widest_gap(graph).min(nearest + radius) + 2.0 * max_width;
    let mut gathered = Vec::new();
    for (key, site) in sites_within(graph, centre, reach).ok_or(LookupError::OutOfRange)? {
        let width = width(key).map_err(LookupError::Width)?;
        assert!(width > 0.0, "the blend width of {key:?} must be positive");
        gathered.push(Candidate {
            key,
            site,
            width: width.min(max_width),
        });
    }
    gathered.sort_by(|a, b| {
        let near = |c: &Candidate| c.site.distance_squared(centre);
        near(a).total_cmp(&near(b))
    });

    // A region owns a point if its site is nearest. Rule it out as a possible
    // owner only if another site is closer everywhere in the disc.
    let past = |a: &Candidate, b: &Candidate| Bisector::new(a.site, b.site, centre).offset;
    let owners: Vec<Candidate> = gathered
        .iter()
        .filter(|o| {
            gathered
                .iter()
                .all(|k| k.key == o.key || past(o, k) + radius >= 0.0)
        })
        .copied()
        .collect();

    // Keep all possible owners and any region whose blend reaches into the
    // disc across its border with a possible owner. Some may end up with zero
    // weight throughout the disc.
    let mut kept: Vec<Candidate> = gathered
        .into_iter()
        .filter(|i| {
            owners
                .iter()
                .any(|o| o.key == i.key || past(i, o) + radius > -i.width)
        })
        .collect();
    kept.sort_by_key(|c| c.key);
    Ok(kept)
}

/// Returns each region's share of the blend at `q`, in the same order as
/// `sites`. The shares are non-negative and sum to one.
///
/// Pass the full list from [`candidates`] and a point `q` in that search area,
/// in world metres. Outside the area, weights may be incorrect or NaN.
pub fn weights(sites: &[Candidate], q: DVec2) -> Vec<f64> {
    let past = |a: usize, b: usize| Bisector::new(sites[a].site, sites[b].site, q).offset;

    // Start with the nearest site at full influence. Each nearer region
    // reduces a more distant region's influence as q moves beyond their
    // border. A region with no influence cannot reduce another's.
    let mut order: Vec<usize> = (0..sites.len()).collect();
    order.sort_by(|&a, &b| {
        let near = |i: usize| sites[i].site.distance_squared(q);
        near(a).total_cmp(&near(b)).then(a.cmp(&b))
    });
    let mut present = vec![0.0_f64; sites.len()];
    for (rank, &i) in order.iter().enumerate() {
        let gate: f64 = order[..rank]
            .iter()
            .map(|&j| {
                let step = smootherstep(1.0 + past(i, j) / sites[i].width);
                (1.0 - present[j]) + present[j] * step
            })
            .product();
        present[i] = gate.clamp(0.0, 1.0);
    }

    // Compare each region with every other one, scaling each neighbour's
    // effect by its influence. Normalise the resulting weights to sum to one.
    let raw: Vec<f64> = (0..sites.len())
        .map(|i| {
            if present[i] == 0.0 {
                return 0.0;
            }
            (0..sites.len())
                .filter(|&j| j != i && present[j] > 0.0)
                .map(|j| {
                    let standing = standing(past(i, j), sites[i].width, sites[j].width);
                    (1.0 - present[j]) + present[j] * standing.clamp(0.0, 1.0)
                })
                .product()
        })
        .collect();

    let total: f64 = raw.iter().sum();
    raw.into_iter().map(|w| w / total).collect()
}

/// Returns the region's share in a two-region blend. Pass the signed distance
/// from the border in metres, positive on this region's side, and both blend
/// widths in metres. The share rises from 0 at `-own` through ½ at the border
/// to 1 at `other`.
fn standing(past: f64, own: f64, other: f64) -> f64 {
    let widest = own.max(other);
    if past < 0.0 {
        falling(-past / own, BORDER_SLOPE * own / widest)
    } else {
        1.0 - falling(past / other, BORDER_SLOPE * other / widest)
    }
}

/// Returns the share beyond the border, where `u` is distance divided by the
/// region's blend width. The share starts at ½, falls at an initial rate of
/// `slope` per width and levels off at zero from `u = 1` onwards.
fn falling(u: f64, slope: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    (1.0 - u).powi(3) * (0.5 + (1.5 - slope) * u + (3.0 - 3.0 * slope) * u * u)
}

/// Returns an upper bound on the number of regions [`candidates`] can list
/// anywhere in `graph`. Pass the same non-negative `radius` and positive
/// `max_width`, in metres, as for the search. The actual list may be much
/// shorter.
pub fn most_candidates(graph: &RegionGraph, radius: f64, max_width: f64) -> f64 {
    let size = graph.options().size;
    let max_width = max_width.min(0.5 * size);

    // Count the lattice rows and columns that could supply sites to the
    // largest search, allowing for sites displaced towards the disc.
    let reach = padded(radius) + widest_gap(graph) + 2.0 * max_width;
    let span = 2.0 * (reach + site_drift(graph));
    let rows = (span / (ROW * size)).floor() + 1.0;
    let columns = (span / size).floor() + 1.0;
    rows * columns
}

/// Lists regions that can affect the ground within `radius` metres of
/// `centre` after applying `warp`. Use finite ground coordinates in metres
/// and a finite, non-negative radius. Widths and ordering follow [`candidates`].
///
/// For each ground point `p`, evaluate [`weights`] at `p + warp.displacement(p)`.
///
/// # Errors
///
/// As with [`candidates`], the search can exceed the graph's range or
/// the width callback can fail.
///
/// # Panics
///
/// Panics on a negative or NaN radius or a nonpositive or NaN width
/// (including `max_width`), as in [`candidates`].
pub fn candidates_on_ground<E>(
    graph: &RegionGraph,
    warp: &Warp,
    centre: DVec2,
    radius: f64,
    max_width: f64,
    width: impl FnMut(RegionKey) -> Result<f64, E>,
) -> Result<Vec<Candidate>, LookupError<E>> {
    assert!(radius >= 0.0, "the radius of the area must not be negative");
    if !within_range(graph, centre) {
        return Err(LookupError::OutOfRange);
    }

    // Use whichever centre gives the smaller safe search radius.
    let (radius, moved) = warp.widened(radius);
    let centre = if moved {
        centre + warp.displacement(centre)
    } else {
        centre
    };
    candidates(graph, centre, radius, max_width, width)
}

/// Bounds the length of [`candidates_on_ground`] at any centre in `graph`
/// for the given `warp`, `radius` and `max_width`. The bound can be loose.
pub fn most_on_ground(graph: &RegionGraph, warp: &Warp, radius: f64, max_width: f64) -> f64 {
    most_candidates(graph, warp.widened(radius).0, max_width)
}

/// Checks whether `p` is in range for warp noise. This includes every
/// point in the region graph.
fn within_range(graph: &RegionGraph, p: DVec2) -> bool {
    let limit = f64::from(i32::MAX) * graph.options().size;
    p.x.abs() <= limit && p.y.abs() <= limit
}

/// Returns the region whose site is closest to `q`, in world metres.
/// Takes a lookup point; for a point on the ground, use [`region_on_ground`].
/// Returns `None` if `q` is non-finite or the search exceeds the graph's range.
pub fn owner(graph: &RegionGraph, q: DVec2) -> Option<RegionKey> {
    sites_within(graph, q, widest_gap(graph))?
        .into_iter()
        .min_by(|a, b| {
            let near = |site: DVec2| site.distance_squared(q);
            near(a.1).total_cmp(&near(b.1)).then(a.0.cmp(&b.0))
        })
        .map(|(key, _)| key)
}

/// Returns the region holding the ground point `p`, in world metres, with
/// borders curved by `warp`. This is the region a map shows at `p`.
/// Returns `None` if `p` is non-finite or lies beyond the graph's range.
pub fn region_on_ground(graph: &RegionGraph, warp: &Warp, p: DVec2) -> Option<RegionKey> {
    within_range(graph, p)
        .then(|| owner(graph, p + warp.displacement(p)))
        .flatten()
}

/// One stretch of a region's border, shared with a single neighbour.
#[derive(Debug, Clone, PartialEq)]
pub struct Side {
    /// The region across the border.
    pub neighbour: RegionKey,
    /// Border points from one corner to the next, in world metres (x, z).
    pub line: Vec<DVec2>,
}

/// Traces a region's border for drawing a map or estimating its area.
/// The sides form a closed loop, with each side ending where the next begins.
///
/// Use the World's [`Warp`] to follow the same curves as the terrain. `spacing`
/// sets the maximum gap in metres between samples before the border bends.
/// Smaller gaps capture finer curves. If the warp folds the border back on
/// itself, the outline may be inaccurate.
///
/// Returns `None` if the search for neighbours exceeds the graph's range.
///
/// # Panics
///
/// Panics if `spacing` is zero, negative or NaN.
pub fn outline(
    graph: &RegionGraph,
    warp: &Warp,
    key: RegionKey,
    spacing: f64,
) -> Option<Vec<Side>> {
    assert!(spacing > 0.0, "the spacing of the points must be positive");
    let site = graph.site(key);
    let mut others = sites_within(graph, site, 2.0 * widest_gap(graph))?;
    others.retain(|(other, _)| *other != key);

    // Start with a square centred on the site and large enough to contain the
    // region. Each corner records the neighbour across the side that starts there.
    let far = 4.0 * graph.options().size;
    let mut corners: Vec<(DVec2, Option<RegionKey>)> =
        [(-far, -far), (far, -far), (far, far), (-far, far)]
            .map(|(x, z)| (DVec2::new(x, z), None))
            .to_vec();

    // For each nearby site, remove the part of the polygon closer to that site.
    for (other, other_site) in others {
        let line = Bisector::new(site, other_site, site);
        let mut cut = Vec::with_capacity(corners.len() + 1);
        for (i, &(from, across)) in corners.iter().enumerate() {
            let to = corners[(i + 1) % corners.len()].0;
            let (a, b) = (line.distance(from), line.distance(to));
            if a >= 0.0 {
                cut.push((from, across));
            }
            if (a >= 0.0) != (b >= 0.0) {
                let crossing = from.lerp(to, a / (a - b));
                cut.push((crossing, if a >= 0.0 { Some(other) } else { across }));
            }
        }
        corners = cut;
    }

    // Sample each straight side, then map the samples back to the ground.
    let sides = corners
        .iter()
        .enumerate()
        .filter_map(|(i, &(from, across))| {
            let to = corners[(i + 1) % corners.len()].0;
            let pieces = (from.distance(to) / spacing).ceil().max(1.0) as u32;
            let line = (0..=pieces)
                .map(|k| warp.undo(site + from.lerp(to, f64::from(k) / f64::from(pieces))))
                .collect();
            Some(Side {
                neighbour: across?,
                line,
            })
        });
    Some(sides.collect())
}

/// Enlarges the radius slightly to cover rounding at the edge of the disc.
fn padded(radius: f64) -> f64 {
    radius * (1.0 + 1.0e-6) + SLACK
}

/// Maximum rounding error in metres for positions and distances near `p`.
/// It becomes significant only billions of kilometres from the origin.
fn rounding(p: DVec2) -> f64 {
    8.0 * f64::EPSILON * p.abs().max_element()
}

/// Bounds the distance to the nearest site in metres, allowing for the largest
/// diagonal shift from a regular lattice point.
fn widest_gap(graph: &RegionGraph) -> f64 {
    let jitter = graph.site_jitter() * std::f64::consts::FRAC_1_SQRT_2;
    (LATTICE_GAP + jitter) * graph.options().size + SLACK
}

/// Bounds a site's shift along either axis in metres, including rounding to
/// the nearest millimetre.
fn site_drift(graph: &RegionGraph) -> f64 {
    0.5 * graph.site_jitter() * graph.options().size + SLACK
}

/// Returns each region key and site within `radius` metres of `centre`, or
/// `None` if the search bounds exceed the range of region keys.
fn sites_within(
    graph: &RegionGraph,
    centre: DVec2,
    radius: f64,
) -> Option<Vec<(RegionKey, DVec2)>> {
    let size = graph.options().size;
    let radius = radius + rounding(centre);
    let reach = radius + site_drift(graph);

    // Odd rows shift half a spacing to the right. Include one extra column on
    // the left when checking the range of keys.
    let row = ROW * size;
    let rows = (
        ((centre.y - reach) / row).ceil(),
        ((centre.y + reach) / row).floor(),
    );
    let columns = (
        ((centre.x - reach) / size).ceil() - 1.0,
        ((centre.x + reach) / size).floor(),
    );
    let named = f64::from(i32::MIN)..=f64::from(i32::MAX);
    if ![rows.0, rows.1, columns.0, columns.1]
        .iter()
        .all(|bound| named.contains(bound))
    {
        return None;
    }

    let mut sites = Vec::new();
    for z in rows.0 as i32..=rows.1 as i32 {
        let stagger = if z.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
        let first = ((centre.x - reach) / size - stagger).ceil() as i32;
        let last = ((centre.x + reach) / size - stagger).floor() as i32;
        for x in first..=last {
            let key = RegionKey(IVec2::new(x, z));
            let site = graph.site(key);
            if site.distance(centre) <= radius {
                sites.push((key, site));
            }
        }
    }
    Some(sites)
}

/// Fades smoothly from zero to one with zero slope and curvature at both ends.
/// Values outside that interval stay at the nearest endpoint.
fn smootherstep(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    (t * t * t * (t * (6.0 * t - 15.0) + 10.0)).clamp(0.0, 1.0)
}

/// Shifts region lookups to give borders an irregular shape.
///
/// Apply the shift only when finding the regions and their weights. Sample the
/// terrain itself at the original point so that hills stay in place. Large
/// shifts over short distances can split a region into separate patches.
#[derive(Debug, Clone)]
pub struct Warp {
    bands: [Band; 2],
    amplitude: f64,
    /// Longest wavelength of the border pattern, in metres.
    wavelength: f64,
    /// Maximum change in displacement per metre between points.
    slope: f64,
}

impl Warp {
    /// Creates a border warp with the World's [`BlendSource::seed`] and its
    /// graph's warp settings. Set the amplitude to zero for straight borders.
    ///
    /// # Errors
    ///
    /// Returns an error if [`BorderWarp::validate`] fails or the amplitude
    /// exceeds the range of `f32`.
    pub fn new(seed: u32, settings: &BorderWarp) -> Result<Self, BorderWarpError> {
        settings.validate()?;
        if !(settings.amplitude as f32).is_finite() {
            return Err(BorderWarpError::Amplitude(settings.amplitude));
        }
        let amount = (settings.amplitude * NOISE_BOUND) as f32;
        let band = |key: &str| {
            let seed = seed_for(seed, key);
            let mut octaves = Vec::new();
            let mut weight = 1.0;
            let mut frequency = 1.0;
            if settings.amplitude > 0.0 {
                for i in 0..settings.octaves {
                    octaves.push(Octave {
                        seed: derive_seed(seed, i),
                        weight: weight as f32,
                        transform: octave_rotation(i) * (frequency / settings.wavelength),
                    });
                    weight *= WARP_GAIN;
                    frequency *= LACUNARITY;
                }
            }
            // Limit each axis to the amplitude divided by √2, even when all
            // octaves peak together.
            let most: f64 = octaves.iter().map(|o| f64::from(o.weight)).sum();
            Band {
                octaves,
                normalization: (NOISE_BOUND * most.max(1.0)) as f32,
                amount,
            }
        };
        let bands = [band(GRAPH_LOOKUP_WARP_X), band(GRAPH_LOOKUP_WARP_Z)];

        // Combine slope bounds across detail levels and both axes.
        let [x, z] = bands.each_ref().map(|b| {
            let steepest: f64 = b
                .octaves
                .iter()
                .map(|o| f64::from(o.weight) * o.transform.length())
                .sum();
            f64::from(b.amount) / f64::from(b.normalization) * f64::from(NOISE_SLOPE_MAX) * steepest
        });
        Ok(Self {
            bands,
            amplitude: settings.amplitude,
            wavelength: settings.wavelength,
            slope: x.hypot(z),
        })
    }

    /// Returns a search radius in metres covering the warped ground disc.
    /// Use the warped centre if the flag is true and the original centre otherwise.
    fn widened(&self, radius: f64) -> (f64, bool) {
        let slack = WARP_SLACK * self.amplitude;
        let (near, far) = (radius * self.slope, self.amplitude);
        (radius + near.min(far) + slack, near < far)
    }

    /// Returns the maximum lookup displacement in metres.
    pub fn amplitude(&self) -> f64 {
        self.amplitude
    }

    /// Returns the noise bands for the x and z offsets, in that order. Both
    /// offsets are in metres.
    pub fn bands(&self) -> &[Band; 2] {
        &self.bands
    }

    /// Returns the (x, z) offset in metres at world point `p`. Use `p +
    /// warp.displacement(p)` as the lookup point.
    pub fn displacement(&self, p: DVec2) -> DVec2 {
        let along = |band: &Band| {
            let sum: f64 = band
                .octaves
                .iter()
                .map(|o| {
                    f64::from(o.weight)
                        * gradient_noise_precise_value(o.transform.rotate(p), o.seed)
                })
                .sum();
            f64::from(band.amount) * sum / f64::from(band.normalization)
        };
        DVec2::new(along(&self.bands[0]), along(&self.bands[1]))
    }

    /// Returns one ground point `p` such that `p + warp.displacement(p)`
    /// approximates `q`. Accuracy is within a millimetre for shifts up to a
    /// few kilometres within a billion kilometres of the origin. Larger shifts
    /// or distances can increase the error.
    ///
    /// Strong warps can map several points to `q`, so nearby inputs may
    /// return distant ground points.
    pub fn undo(&self, q: DVec2) -> DVec2 {
        // Repeated subtraction converges for gentle warps.
        let mut p = q;
        for _ in 0..64 {
            let next = q - self.displacement(p);
            let moved = next.distance(p);
            p = next;
            if moved < 1.0e-4 {
                return p;
            }
        }

        // Try grid points within the maximum displacement, best match first.
        let miss = |p: DVec2| p + self.displacement(p) - q;
        let step = self.wavelength / 32.0;
        let across = (self.amplitude / step).ceil() as i32;
        let mut starts: Vec<(f64, DVec2)> = (-across..=across)
            .flat_map(|z| (-across..=across).map(move |x| DVec2::new(x.into(), z.into())))
            .map(|cell| q + cell * step)
            .map(|p| (miss(p).length(), p))
            .collect();
        starts.sort_by(|a, b| a.0.total_cmp(&b.0));

        let mut best = starts[0];
        for &(_, start) in starts.iter().take(32) {
            let found = self.settle(start, miss);
            let off = miss(found).length();
            if off < best.0 {
                best = (off, found);
            }
            if off < 1.0e-4 {
                break;
            }
        }
        best.1
    }

    /// Uses Newton's method to reduce `miss` near `p`, shortening steps
    /// when needed.
    fn settle(&self, mut p: DVec2, miss: impl Fn(DVec2) -> DVec2) -> DVec2 {
        const PROBE: f64 = 0.01;
        let mut off = miss(p);
        for _ in 0..40 {
            // Estimate the rate of change of `miss` along each axis.
            let along =
                |axis: DVec2| (miss(p + axis * PROBE) - miss(p - axis * PROBE)) / (2.0 * PROBE);
            let slopes = DMat2::from_cols(along(DVec2::X), along(DVec2::Y));
            let full = slopes.inverse() * off;
            if !full.is_finite() {
                break;
            }

            // Halve the step until the error decreases.
            let better = (0..12)
                .map(|n| p - full * 0.5_f64.powi(n))
                .map(|next| (next, miss(next)))
                .find(|(_, left)| left.length() < off.length());
            let Some(next) = better else { break };
            (p, off) = next;
            if off.length() < 1.0e-4 {
                break;
            }
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use procgena_core::Rng;

    use super::*;
    use crate::graph::{MAX_JITTER, RegionGraphOptions};

    /// Test widths in metres, from the minimum to half the default spacing.
    const WIDTHS: [f64; 5] = [1.0, 60.0, 150.0, 400.0, 1000.0];

    fn graph(jitter: f64, seed: u32) -> RegionGraph {
        RegionGraph::new(
            RegionGraphOptions {
                jitter,
                ..RegionGraphOptions::default()
            },
            seed,
        )
        .unwrap()
    }

    /// Assigns each region a repeatable blend width in metres.
    fn width_of(key: RegionKey) -> f64 {
        WIDTHS[(key.0.x * 7 + key.0.y * 13).rem_euclid(WIDTHS.len() as i32) as usize]
    }

    fn uniform(rng: &mut Rng, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * f64::from(rng.next_f32())
    }

    /// Samples uniformly over the disc of radius `radius` around `centre`.
    fn point_in(rng: &mut Rng, centre: DVec2, radius: f64) -> DVec2 {
        let angle = uniform(rng, 0.0, std::f64::consts::TAU);
        centre + DVec2::from_angle(angle) * (radius * uniform(rng, 0.0, 1.0).sqrt())
    }

    /// Lists candidates for a test disc using a width function that cannot
    /// fail.
    fn list_of(
        graph: &RegionGraph,
        centre: DVec2,
        radius: f64,
        max_width: f64,
        width: impl Fn(RegionKey) -> f64,
    ) -> Vec<Candidate> {
        candidates(graph, centre, radius, max_width, |key| {
            Ok::<_, std::convert::Infallible>(width(key))
        })
        .unwrap()
    }

    /// Builds a reference list without filtering candidates. Include six extra
    /// site spacings around the disc and evaluate every site's weight.
    fn every_site(graph: &RegionGraph, centre: DVec2, radius: f64) -> Vec<Candidate> {
        let size = graph.options().size;
        sites_within(graph, centre, radius + 6.0 * size)
            .unwrap()
            .into_iter()
            .map(|(key, site)| Candidate {
                key,
                site,
                width: width_of(key).min(0.5 * size),
            })
            .collect()
    }

    /// Creates a candidate with its site at (`x`, `z`). Give the coordinates
    /// and blend width in metres.
    fn placed(key: i32, x: f64, z: f64, width: f64) -> Candidate {
        Candidate {
            key: RegionKey(IVec2::new(key, 0)),
            site: DVec2::new(x, z),
            width,
        }
    }

    fn weight_of(sites: &[Candidate], weights: &[f64], key: RegionKey) -> f64 {
        sites
            .iter()
            .position(|s| s.key == key)
            .map_or(0.0, |i| weights[i])
    }

    #[test]
    fn a_list_gives_the_same_weights_as_every_site() {
        let mut rng = Rng::new(11);
        for jitter in [0.0, 0.6, MAX_JITTER] {
            let graph = graph(jitter, 5);
            for _ in 0..150 {
                let centre = DVec2::new(
                    uniform(&mut rng, -9000.0, 9000.0),
                    uniform(&mut rng, -9000.0, 9000.0),
                );
                let radius = uniform(&mut rng, 0.0, 700.0);
                let listed = list_of(&graph, centre, radius, 1000.0, width_of);
                let all = every_site(&graph, centre, radius);
                for _ in 0..12 {
                    let q = point_in(&mut rng, centre, radius);
                    let (some, every) = (weights(&listed, q), weights(&all, q));
                    for (site, &expected) in all.iter().zip(&every) {
                        let found = weight_of(&listed, &some, site.key);
                        assert!(
                            (found - expected).abs() < 1e-12,
                            "{:?} at {q}: {found} from the list, {expected} from every site",
                            site.key
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_disc_deep_inside_a_region_lists_that_region_alone() {
        let graph = graph(0.0, 1);
        let key = RegionKey(IVec2::new(2, -4));
        let listed = list_of(&graph, graph.site(key), 100.0, 150.0, |_| 150.0);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].key, key);
        assert_eq!(weights(&listed, graph.site(key)), [1.0]);
    }

    #[test]
    fn widths_are_cut_to_the_widest_and_to_half_the_spacing() {
        let graph = graph(0.6, 1);
        let p = DVec2::new(300.0, 200.0);
        let listed = list_of(&graph, p, 50.0, 1.0e9, |_| 5000.0);
        assert!(listed.len() > 1);
        assert!(listed.iter().all(|c| c.width == 1000.0));
        let listed = list_of(&graph, p, 50.0, 200.0, |_| 5000.0);
        assert!(listed.iter().all(|c| c.width == 200.0));
        // A width below both limits should stay at 30 m.
        let listed = list_of(&graph, p, 50.0, 200.0, |_| 30.0);
        assert!(listed.iter().all(|c| c.width == 30.0));
    }

    #[test]
    fn no_disc_lists_more_than_the_most_it_can() {
        let mut rng = Rng::new(17);
        for jitter in [0.0, 0.6, MAX_JITTER] {
            let graph = graph(jitter, 3);
            for (radius, max_width) in [(0.0, 150.0), (400.0, 1000.0), (1500.0, 1.0e9)] {
                let most = most_candidates(&graph, radius, max_width);
                // Even before filtering, the largest search radius should
                // give no more sites than the bound allows.
                let reach = padded(radius) + widest_gap(&graph) + 2.0 * max_width.min(1000.0);
                let mut fullest: usize = 0;
                for _ in 0..200 {
                    let centre = DVec2::new(
                        uniform(&mut rng, -9000.0, 9000.0),
                        uniform(&mut rng, -9000.0, 9000.0),
                    );
                    let searched = sites_within(&graph, centre, reach).unwrap().len();
                    let listed = list_of(&graph, centre, radius, max_width, width_of).len();
                    assert!(listed <= searched && searched as f64 <= most);
                    fullest = fullest.max(searched);
                }
                // Compare the bound with the busiest disc we found.
                assert!(most < 3.0 * fullest as f64 + 12.0, "{most} for {fullest}");
            }
        }
    }

    #[test]
    #[should_panic(expected = "must be positive")]
    fn a_width_of_zero_is_refused() {
        list_of(&graph(0.6, 1), DVec2::ZERO, 10.0, 100.0, |_| 0.0);
    }

    #[test]
    #[should_panic(expected = "largest blend width must be positive")]
    fn a_widest_width_of_zero_is_refused() {
        list_of(&graph(0.6, 1), DVec2::ZERO, 10.0, 0.0, |_| 100.0);
    }

    #[test]
    #[should_panic(expected = "largest blend width must be positive")]
    fn a_widest_width_that_is_not_a_number_is_refused() {
        list_of(&graph(0.6, 1), DVec2::ZERO, 10.0, f64::NAN, |_| 100.0);
    }

    #[test]
    #[should_panic(expected = "radius of the area must not be negative")]
    fn a_negative_radius_is_refused() {
        list_of(&graph(0.6, 1), DVec2::ZERO, -1.0, 100.0, |_| 100.0);
    }

    #[test]
    fn an_unknown_width_and_a_disc_out_of_range_are_errors() {
        let graph = graph(0.6, 1);
        let unknown = candidates(&graph, DVec2::ZERO, 10.0, 100.0, |key| {
            Err::<f64, _>(format!("no width for {key:?}"))
        });
        assert!(matches!(unknown, Err(LookupError::Width(reason)) if reason.contains("no width")));

        // A centre outside the graph or with a non-finite coordinate should
        // give the same range error.
        let known = |_| Ok::<_, std::convert::Infallible>(100.0);
        for centre in [
            DVec2::new(1.0e13, 0.0),
            DVec2::new(0.0, -1.0e13),
            DVec2::new(f64::NAN, 0.0),
            DVec2::new(0.0, f64::INFINITY),
        ] {
            assert_eq!(
                candidates(&graph, centre, 10.0, 100.0, known),
                Err(LookupError::OutOfRange),
                "{centre}"
            );
        }
        // The search should still succeed eight columns from the limit.
        let edge = DVec2::new(2000.0 * f64::from(i32::MAX - 8), 0.0);
        assert!(
            !candidates(&graph, edge, 10.0, 100.0, known)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_third_region_leaves_no_crease_on_a_border() {
        // Give the three regions different widths and raise the third well
        // above the other two.
        let sites = [
            placed(0, 120.0, -80.0, 150.0),
            placed(1, 1800.0, 150.0, 400.0),
            placed(2, 1240.0, 1420.0, 250.0),
        ];
        let height = |q: DVec2| -> f64 {
            let w = weights(&sites, q);
            40.0 * w[0] - 25.0 * w[1] + 300.0 * w[2]
        };

        // Measure the slope a millimetre either side of the line halfway
        // between the first two sites, where the third region affects the
        // height.
        let border = Bisector::new(sites[0].site, sites[1].site, DVec2::ZERO);
        let on_border = -border.normal * border.offset;
        let mut checked = 0;
        for along in (0..2000).map(|k| f64::from(k) - 1000.0) {
            let q = on_border + border.normal.perp() * along;
            let w = weights(&sites, q);
            if !(0.05..0.6).contains(&w[2]) {
                continue;
            }
            let h = 1.0e-3;
            let before = (height(q) - height(q - border.normal * h)) / h;
            let after = (height(q + border.normal * h) - height(q)) / h;
            assert!(
                (before - after).abs() < 1.0e-3,
                "{along} m along the border the slope is {before} on one side and {after} on the other"
            );
            checked += 1;
        }
        assert!(
            checked > 100,
            "only {checked} points had a third region's share"
        );
    }

    #[test]
    fn two_regions_share_their_border_equally() {
        let mut rng = Rng::new(3);
        let graph = graph(MAX_JITTER, 9);
        let mut checked = 0;
        for _ in 0..20_000 {
            let p = DVec2::new(
                uniform(&mut rng, -8000.0, 8000.0),
                uniform(&mut rng, -8000.0, 8000.0),
            );
            let all = every_site(&graph, p, 0.0);
            let mut near: Vec<&Candidate> = all.iter().collect();
            near.sort_by(|a, b| a.site.distance(p).total_cmp(&b.site.distance(p)));
            let (a, b) = (near[0], near[1]);

            // Move to the line halfway between the two sites. Skip points
            // that another region's blend could reach from either side.
            let line = Bisector::new(a.site, b.site, p);
            let q = p - line.normal * line.offset;
            let out_of_reach = |c: &Candidate| {
                [a, b]
                    .iter()
                    .all(|owner| Bisector::new(c.site, owner.site, q).offset <= -c.width)
            };
            if !all
                .iter()
                .all(|c| c.key == a.key || c.key == b.key || out_of_reach(c))
            {
                continue;
            }

            // Unequal widths should still give a 50/50 split on the border.
            let w = weights(&all, q);
            let (wa, wb) = (weight_of(&all, &w, a.key), weight_of(&all, &w, b.key));
            assert!(
                (wa - 0.5).abs() < 1e-12 && (wb - 0.5).abs() < 1e-12,
                "{wa} and {wb} on a border at {q}"
            );
            checked += 1;
        }
        assert!(
            checked > 2000,
            "only {checked} borders were out of others' reach"
        );
    }

    #[test]
    fn every_region_with_a_share_is_counted() {
        // The fourth region's blend is wide enough to reach this point near
        // the first two regions' border. Check that rounding preserves its
        // small share.
        let sites = [
            placed(0, 0.0, 0.0, 150.0),
            placed(1, 2000.0, 0.0, 150.0),
            placed(2, 2000.0, 1000.0, 400.0),
            placed(3, 0.0, 1300.0, 1000.0),
        ];
        let w = weights(&sites, DVec2::new(999.875, 0.0));
        assert!(w.iter().all(|&w| (0.0..=1.0).contains(&w)));
        assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        assert!((0.005..0.012).contains(&w[3]), "the fourth has {}", w[3]);
    }

    #[test]
    fn a_border_has_no_flat_spot() {
        // Compare equal widths with increasingly uneven pairs.
        for (near, far) in [(150.0, 150.0), (100.0, 400.0), (30.0, 900.0)] {
            let sites = [placed(0, 0.0, 0.0, near), placed(1, 2000.0, 0.0, far)];

            // Follow the second region's share from 0% to 100% across the
            // strip. Each region's width sets how far it reaches into the
            // other.
            let steps = 20_000;
            let shares: Vec<f64> = (0..=steps)
                .map(|k| {
                    let x = 1000.0 - far + (far + near) * f64::from(k) / f64::from(steps);
                    weights(&sites, DVec2::new(x, 0.0))[1]
                })
                .collect();
            assert_eq!(shares[0], 0.0);
            assert_eq!(shares[steps as usize], 1.0);
            assert!(shares.windows(2).all(|pair| pair[1] >= pair[0]));

            // Check for a 50/50 split at the border. Less than 6% of the
            // strip should fall between 48% and 52%.
            let on_border = weights(&sites, DVec2::new(1000.0, 0.0))[1];
            assert!((on_border - 0.5).abs() < 1e-12, "{on_border} on the border");
            let lingering = shares.iter().filter(|s| (0.48..=0.52).contains(*s)).count();
            assert!(
                f64::from(lingering as u32) < 0.06 * f64::from(steps),
                "{lingering} of {steps} steps are within two points of a half"
            );
        }
    }

    #[test]
    fn regions_with_no_share_change_nothing() {
        let mut rng = Rng::new(31);
        let graph = graph(MAX_JITTER, 6);
        let mut checked = 0;
        for _ in 0..4000 {
            let q = DVec2::new(
                uniform(&mut rng, -8000.0, 8000.0),
                uniform(&mut rng, -8000.0, 8000.0),
            );
            let all = every_site(&graph, q, 0.0);
            let w = weights(&all, q);

            // Removing all regions with zero weight should leave every other
            // weight bit for bit unchanged.
            let sharing: Vec<Candidate> = all
                .iter()
                .zip(&w)
                .filter(|(_, w)| **w > 0.0)
                .map(|(c, _)| *c)
                .collect();
            let alone = weights(&sharing, q);
            for (site, share) in sharing.iter().zip(&alone) {
                assert_eq!(*share, weight_of(&all, &w, site.key));
            }
            checked += usize::from(sharing.len() > 1);
        }
        assert!(checked > 500, "only {checked} points were in a blend");
    }

    #[test]
    fn weights_are_shares_and_interiors_are_pure() {
        let mut rng = Rng::new(21);
        let graph = graph(MAX_JITTER, 2);
        let mut pure = 0;
        for _ in 0..20_000 {
            let q = DVec2::new(
                uniform(&mut rng, -8000.0, 8000.0),
                uniform(&mut rng, -8000.0, 8000.0),
            );
            let all = every_site(&graph, q, 0.0);
            let w = weights(&all, q);
            assert!(w.iter().all(|&w| (0.0..=1.0).contains(&w)));
            assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-12);

            // Beyond all neighbouring blends, the nearest region must have
            // exactly unit weight.
            let owner = all
                .iter()
                .min_by(|a, b| a.site.distance(q).total_cmp(&b.site.distance(q)))
                .unwrap();
            let clear = all.iter().all(|k| {
                k.key == owner.key || Bisector::new(owner.site, k.site, q).offset >= k.width
            });
            if clear {
                pure += 1;
                for (site, &w) in all.iter().zip(&w) {
                    assert_eq!(w, if site.key == owner.key { 1.0 } else { 0.0 });
                }
            }
        }
        assert!(pure > 1000, "only {pure} points were inside a region");
    }

    /// Finds the largest change between consecutive slopes along random lines
    /// sampled every `step` metres. Each region has a constant height.
    fn largest_slope_change(step: f64) -> f64 {
        const HALF: f64 = 600.0;
        let mut rng = Rng::new(8);
        let graph = graph(MAX_JITTER, 4);
        let height = |key: RegionKey| 300.0 * f64::from((key.0.x * 5 + key.0.y * 3).rem_euclid(4));
        let width = |key: RegionKey| width_of(key).max(60.0);
        let mut worst: f64 = 0.0;
        for _ in 0..30 {
            let centre = DVec2::new(
                uniform(&mut rng, -6000.0, 6000.0),
                uniform(&mut rng, -6000.0, 6000.0),
            );
            let along = DVec2::from_angle(uniform(&mut rng, 0.0, std::f64::consts::TAU));
            let listed = list_of(&graph, centre, HALF, 1000.0, width);
            let heights: Vec<f64> = (0..(2.0 * HALF / step) as usize)
                .map(|k| {
                    let q = centre + along * (step * k as f64 - HALF);
                    let w = weights(&listed, q);
                    listed.iter().zip(&w).map(|(s, w)| w * height(s.key)).sum()
                })
                .collect();
            assert!(heights.iter().all(|h: &f64| h.is_finite()));
            let slopes: Vec<f64> = heights.windows(2).map(|h| (h[1] - h[0]) / step).collect();
            for pair in slopes.windows(2) {
                worst = worst.max((pair[1] - pair[0]).abs());
            }
        }
        worst
    }

    #[test]
    fn a_blend_has_no_creases() {
        // On smooth ground, a smaller step should reduce the largest change in
        // slope. A sharp crease would persist.
        let (coarse, fine) = (largest_slope_change(0.5), largest_slope_change(0.125));
        assert!(coarse > 0.0);
        assert!(
            fine < 0.3 * coarse,
            "the slope changes by {coarse} over 0.5 m and still by {fine} over 0.125 m"
        );
    }

    #[test]
    fn a_bisector_measures_from_its_origin() {
        let (a, b) = (DVec2::new(100.0, 40.0), DVec2::new(-300.0, 240.0));
        let origin = DVec2::new(5000.0, -7000.0);
        let line = Bisector::new(a, b, origin);
        assert!((line.normal.length() - 1.0).abs() < 1e-12);
        // The midpoint has distance zero. The sites have equal and opposite
        // signed distances.
        let half = 0.5 * a.distance(b);
        assert!(line.distance(0.5 * (a + b) - origin).abs() < 1e-9);
        assert!((line.distance(a - origin) - half).abs() < 1e-9);
        assert!((line.distance(b - origin) + half).abs() < 1e-9);
        // Swapping the sites reverses the sign.
        let other = Bisector::new(b, a, origin);
        assert!((other.distance(a - origin) + half).abs() < 1e-9);
    }

    #[test]
    fn the_warp_stays_within_its_amplitude() {
        // Exercise a large amplitude for this wavelength.
        let settings = BorderWarp {
            amplitude: 80.0,
            wavelength: 500.0,
            ..BorderWarp::default()
        };
        let warp = Warp::new(7, &settings).unwrap();
        assert_eq!(warp.amplitude(), 80.0);
        let mut rng = Rng::new(1);
        let mut most: f64 = 0.0;
        for _ in 0..200_000 {
            let p = DVec2::new(
                uniform(&mut rng, -1.0e6, 1.0e6),
                uniform(&mut rng, -1.0e6, 1.0e6),
            );
            most = most.max(warp.displacement(p).length());
        }
        assert!(most <= 80.0, "moved a point by {most} m");
        // Check that some offsets exceed a quarter of the amplitude.
        assert!(most > 20.0, "never moved a point by more than {most} m");
    }

    #[test]
    fn a_world_gives_the_blend_its_regions_and_their_terrains() {
        use crate::{Elevation, RegionId, WorldTerrain, WorldTerrainOptions};

        // Vary the width by column in even rows so we can identify the
        // region. Give odd rows an invalid width of 0.5 m.
        let source = |region: RegionId, _: DVec2, _: &Elevation| {
            let mut options = TerrainOptions {
                default_seed: 99,
                ..TerrainOptions::default()
            };
            let key = RegionKey::from_id(region).0;
            options.edges.blend = if key.y.rem_euclid(2) == 0 {
                100.0 + key.x as f32
            } else {
                0.5
            };
            options
        };
        let mut options = WorldTerrainOptions {
            seed: 7,
            ..WorldTerrainOptions::default()
        };
        options.elevation.tilt = DVec2::new(0.001, -0.002);
        let world = WorldTerrain::new(options.clone(), std::sync::Arc::new(source)).unwrap();
        let blend: &dyn BlendSource = &world;

        // Check the World seed, elevation and default site positions.
        assert_eq!(blend.seed(), 7);
        assert_eq!(blend.elevation(), &options.elevation);
        assert_ne!(blend.elevation(), &ElevationOptions::default());
        let key = RegionKey(IVec2::new(3, -2));
        let jittered = RegionGraph::new(options.regions, 7).unwrap();
        assert_eq!(blend.graph().site(key), jittered.site(key));

        // With lattice regions enabled, the blend should use sites that stay
        // closer to the regular grid.
        let on_lattice = WorldTerrain::new(options.clone(), std::sync::Arc::new(source))
            .unwrap()
            .with_lattice_regions();
        let lattice = RegionGraph::lattice(options.regions, 7).unwrap();
        assert_eq!(BlendSource::graph(&on_lattice).site(key), lattice.site(key));
        assert_ne!(lattice.site(key), jittered.site(key));

        // Keep each region's width, override its seed and report invalid
        // widths.
        let terrain = blend.terrain(key).unwrap();
        assert_eq!(terrain.edges.blend, 103.0);
        assert_eq!(terrain.default_seed, 7);
        let beside = blend.terrain(RegionKey(IVec2::new(-4, -2))).unwrap();
        assert_eq!(beside.edges.blend, 96.0);
        let invalid = blend.terrain(RegionKey(IVec2::new(3, -1))).unwrap_err();
        assert!(invalid.contains("edges.blend"), "{invalid}");
    }

    #[test]
    fn the_warp_is_repeatable_smooth_and_off_at_zero() {
        let settings = BorderWarp {
            amplitude: 50.0,
            wavelength: 400.0,
            ..BorderWarp::default()
        };
        let warp = |seed, settings: &BorderWarp| Warp::new(seed, settings).unwrap();
        let (warp, same, other, off) = (
            warp(3, &settings),
            warp(3, &settings),
            warp(4, &settings),
            warp(
                3,
                &BorderWarp {
                    amplitude: 0.0,
                    ..settings
                },
            ),
        );
        let p = DVec2::new(1234.5, -987.25);
        assert_eq!(warp.displacement(p), same.displacement(p));
        assert_ne!(warp.displacement(p), other.displacement(p));
        // Check that the two offsets differ at this point.
        let d = warp.displacement(p);
        assert_ne!(d.x, d.y);
        // A millimetre shift along each axis should barely change the offset.
        let near = warp.displacement(p + DVec2::splat(0.001));
        assert!(near.distance(d) < 0.01);

        assert_eq!(off.displacement(p), DVec2::ZERO);
        assert!(off.bands().iter().all(|b| b.octaves.is_empty()));
    }

    #[test]
    fn an_outline_follows_the_border_on_the_ground() {
        for (jitter, seed) in [(0.0, 1), (0.6, 5), (MAX_JITTER, 9)] {
            let graph = graph(jitter, seed);
            let warp = Warp::new(seed, &graph.options().warp).unwrap();
            for key in [IVec2::ZERO, IVec2::new(-3, 7)].map(RegionKey) {
                let sides = outline(&graph, &warp, key, 25.0).unwrap();
                assert!(sides.len() >= 3);
                for (i, side) in sides.iter().enumerate() {
                    // Each side must meet the next, including the last and first.
                    let next = &sides[(i + 1) % sides.len()];
                    assert!(side.line.last().unwrap().distance(next.line[0]) < 1.0e-3);

                    for &p in &side.line {
                        // At a border, both sites must be equally far from
                        // the lookup point, with no other site closer.
                        let q = p + warp.displacement(p);
                        let own = graph.site(key).distance(q);
                        let across = graph.site(side.neighbour).distance(q);
                        assert!((own - across).abs() < 0.01, "{own} and {across}");
                        let nearest = graph.site(owner(&graph, q).unwrap()).distance(q);
                        assert!(own - nearest < 0.01, "{own} but {nearest} is nearer");
                    }
                }
            }
        }
    }

    #[test]
    fn both_regions_on_a_border_trace_the_same_line() {
        let graph = graph(0.6, 5);
        let warp = Warp::new(5, &graph.options().warp).unwrap();
        let key = RegionKey(IVec2::ZERO);
        for side in outline(&graph, &warp, key, 25.0).unwrap() {
            let back = outline(&graph, &warp, side.neighbour, 25.0).unwrap();
            let theirs = back.iter().find(|s| s.neighbour == key).unwrap();
            assert_eq!(side.line.len(), theirs.line.len());
            // The two regions trace their shared border in opposite directions.
            for (a, b) in side.line.iter().zip(theirs.line.iter().rev()) {
                assert!(a.distance(*b) < 0.01, "{a} and {b}");
            }
        }
    }

    #[test]
    fn lattice_regions_always_have_their_six_neighbours() {
        let options = RegionGraphOptions {
            jitter: MAX_JITTER,
            ..RegionGraphOptions::default()
        };
        let mut shortest = f64::INFINITY;
        for seed in 0..40 {
            let graph = RegionGraph::lattice(options, seed).unwrap();
            let warp = Warp::new(seed, &options.warp).unwrap();
            for corner in [IVec2::splat(-8), IVec2::new(299_990, -300_010)] {
                for key in (0..256).map(|i| RegionKey(corner + IVec2::new(i % 16, i / 16))) {
                    let sides = outline(&graph, &warp, key, f64::INFINITY).unwrap();
                    let mut beside: Vec<RegionKey> = sides.iter().map(|s| s.neighbour).collect();
                    beside.sort_unstable();
                    assert_eq!(beside, key.lattice_neighbours(), "seed {seed}, {key:?}");
                    for side in &sides {
                        shortest = shortest.min(side.line[0].distance(side.line[1]));
                    }
                }
            }
        }
        // Some borders must be short, or the sites never came close to the
        // limit.
        assert!(shortest < 0.2 * options.size, "shortest side {shortest} m");
    }

    #[test]
    fn a_region_out_of_reach_has_no_owner_or_outline() {
        let graph = graph(0.6, 5);
        let warp = Warp::new(5, &graph.options().warp).unwrap();
        for q in [DVec2::splat(1.0e15), DVec2::splat(f64::NAN)] {
            assert_eq!(owner(&graph, q), None);
        }
        let edge = RegionKey(IVec2::splat(i32::MAX));
        assert_eq!(outline(&graph, &warp, edge, 25.0), None);
    }

    #[test]
    fn warp_settings_that_cannot_be_used_are_refused() {
        // The 510 m amplitude exceeds the 500 m wavelength.
        let steep = BorderWarp {
            amplitude: 510.0,
            wavelength: 500.0,
            ..BorderWarp::default()
        };
        assert!(matches!(
            Warp::new(1, &steep),
            Err(BorderWarpError::TooSteep { .. })
        ));
        // The ratio is valid, but the amplitude itself exceeds the range of
        // f32.
        let vast = BorderWarp {
            amplitude: 1.0e40,
            wavelength: 1.0e42,
            ..BorderWarp::default()
        };
        vast.validate().unwrap();
        assert_eq!(
            Warp::new(1, &vast).err(),
            Some(BorderWarpError::Amplitude(1.0e40))
        );
    }

    /// Includes the default warp and strong warps that fold borders back
    /// on themselves, up to the allowed maximum.
    fn warps() -> [Warp; 5] {
        [
            (50.0, 400.0, 2),
            (800.0, 2000.0, 4),
            (1600.0, 2400.0, 4),
            (2400.0, 2400.0, 4),
            (3000.0, 3000.0, 6),
        ]
        .map(|(amplitude, wavelength, octaves)| {
            let settings = BorderWarp {
                amplitude,
                wavelength,
                octaves,
            };
            Warp::new(5, &settings).unwrap()
        })
    }

    #[test]
    fn a_shift_never_changes_faster_than_its_slope() {
        let mut rng = Rng::new(4);
        for warp in warps() {
            let mut steepest: f64 = 0.0;
            for _ in 0..200_000 {
                let mut at = |reach: f64| uniform(&mut rng, -reach, reach);
                let p = DVec2::new(at(1.0e5), at(1.0e5));
                let q = p + DVec2::new(at(5.0), at(5.0));
                let change = warp.displacement(p).distance(warp.displacement(q));
                steepest = steepest.max(change / p.distance(q));
            }
            assert!(steepest <= warp.slope, "{steepest} over {}", warp.slope);
            assert!(steepest > 0.2 * warp.slope, "{steepest} of {}", warp.slope);
        }
    }

    #[test]
    fn a_search_on_the_ground_finds_every_region_with_a_share() {
        let mut rng = Rng::new(8);
        let width = |key| Ok::<_, ()>(width_of(key));
        for warp in warps() {
            for jitter in [0.25, MAX_JITTER] {
                let graph = graph(jitter, 5);
                let (mut near_borders, mut shorter) = (0, 0);
                for i in 0..400 {
                    let mut at = |reach: f64| uniform(&mut rng, -reach, reach);
                    let centre = DVec2::new(at(5.0e4), at(5.0e4));
                    let radius = [0.0, 5.0, 45.0, 360.0, 1500.0][i % 5];
                    let found =
                        candidates_on_ground(&graph, &warp, centre, radius, 1000.0, width).unwrap();
                    let most = most_on_ground(&graph, &warp, radius, 1000.0);
                    assert!(found.len() as f64 <= most);

                    // Compare a deliberately broad reference search with
                    // the search widened to account for the warp.
                    let reach = radius + warp.amplitude();
                    let mut all: Vec<_> = sites_within(&graph, centre, reach + 5000.0)
                        .unwrap()
                        .into_iter()
                        .map(|(key, site)| Candidate {
                            key,
                            site,
                            width: width_of(key),
                        })
                        .collect();
                    all.sort_by_key(|c| c.key);
                    let wide = candidates(&graph, centre, reach, 1000.0, width).unwrap();
                    shorter += usize::from(found.len() < wide.len());

                    // Require bitwise identical weights and include the owner.
                    for _ in 0..8 {
                        let turn = DVec2::from_angle(at(std::f64::consts::PI));
                        let p = centre + turn * (radius * at(1.0).abs().sqrt());
                        let q = p + warp.displacement(p);
                        let shares = |sites: &[Candidate]| {
                            let weights = weights(sites, q).into_iter().map(f64::to_bits);
                            let keys = sites.iter().map(|c| c.key);
                            let mut shares: Vec<_> = keys.zip(weights).collect();
                            shares.retain(|&(_, bits)| f64::from_bits(bits) > 0.0);
                            shares
                        };
                        let expected = shares(&all);
                        assert_eq!(
                            shares(&found),
                            expected,
                            "at {p}, {radius} m around {centre}"
                        );
                        let owner = region_on_ground(&graph, &warp, p).unwrap();
                        assert!(found.iter().any(|c| c.key == owner));
                        near_borders += usize::from(expected.len() > 1);
                    }
                }
                assert!(near_borders > 500, "{near_borders} points on a blend");
                assert!(shorter > 0, "the search never left a region out");
            }
        }
    }

    #[test]
    fn rounding_far_from_the_origin_loses_no_region() {
        let options = RegionGraphOptions {
            size: 50_000.0,
            jitter: 0.0,
            ..RegionGraphOptions::default()
        };
        let graph = RegionGraph::new(options, 5).unwrap();
        let mut rng = Rng::new(9);
        for _ in 0..2000 {
            // At this distant three-way corner, the nearest sites are
            // as far away as the graph allows.
            let row = 2.0 * (uniform(&mut rng, 0.0, 9.0e8)).floor();
            let corner = DVec2::new(25_000.0, (row + 1.0 / 3.0) * ROW * 50_000.0);
            assert!(owner(&graph, corner).is_some(), "{corner}");
            let found = candidates(&graph, corner, 0.0, 1.0, |_| Ok::<_, ()>(1.0)).unwrap();
            assert_eq!(found.len(), 3, "{corner}");
        }
    }

    #[test]
    fn a_search_on_the_ground_out_of_range_is_an_error() {
        let graph = graph(0.6, 5);
        for warp in warps() {
            for centre in [DVec2::splat(1.0e300), DVec2::splat(f64::NAN)] {
                let found =
                    candidates_on_ground(&graph, &warp, centre, 5.0, 300.0, |_| Ok::<_, ()>(300.0));
                assert_eq!(found, Err(LookupError::OutOfRange));
            }
        }
    }

    #[test]
    fn undoing_a_shift_finds_a_point_that_makes_it() {
        let mut rng = Rng::new(6);
        for warp in warps() {
            for _ in 0..300 {
                let q = DVec2::new(
                    uniform(&mut rng, -1.0e5, 1.0e5),
                    uniform(&mut rng, -1.0e5, 1.0e5),
                );
                let p = warp.undo(q);
                let off = (p + warp.displacement(p)).distance(q);
                assert!(off < 1.0e-3, "{off} m off at {q}");
            }
        }
    }
}
