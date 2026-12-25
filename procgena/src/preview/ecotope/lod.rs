//! Projected size alone selects placed asset detail. Only dense ground
//! cover goes through the existing card and mesh allocation.
use super::{
    Far, Group, Scene,
    solids::{Choice, Chosen, Sight},
};
use crate::preview::{
    eye::Eye,
    render::{AssetLod, Batch, Draw, SHADOW_PIXELS, Transforms, View},
};
use glam::{Vec2, Vec3};
use std::collections::BTreeMap;
use wgpu::{BufferDescriptor, BufferUsages, CommandEncoder, Device};

// Keep the pre-existing default for dense cover, isolated from assets.
const COVER_TRIANGLES: u32 = 1 << 20;
const COVER_DRAWS: u32 = 200;
const FADE_START: f32 = 16.;
const FADE_END: f32 = 22.;
// Below this size most leaflet curvature is subpixel. Keep whole crowns
// until the existing transition to a card, baked from the full specimen.
const FULL_DETAIL: f32 = 88.;

type Matrix = [f32; 16];

pub(super) fn scale(m: &Matrix) -> f32 {
    Vec3::from_slice(m).length()
}

#[derive(Clone, Copy)]
pub(super) struct Geometry {
    pub size: Vec3,
    pub triangles: u32,
    /// Radius in metres enclosing both the mesh and its card around the root at scale 1,
    /// including the offset into the ground.
    pub reach: f32,
    /// How far to lower a copy into the ground, in metres at scale 1.
    pub embed: f32,
}

impl Geometry {
    pub fn new(measured: procgena_gpu::Measured) -> Self {
        Self {
            embed: measured.embed,
            size: Vec3::from(measured.size()),
            triangles: measured.triangles,
            reach: card_reach(&measured),
        }
    }
}

/// The measured size of a simplified mesh. The default is for a specimen without one.
#[derive(Clone, Copy, Default)]
pub(super) struct Simplified {
    #[cfg(test)]
    pub triangles: u32,
    /// Radius in metres enclosing the mesh around its placement point at scale 1,
    /// including the offset into the ground.
    pub reach: f32,
}

impl Simplified {
    pub fn new(measured: procgena_gpu::Measured) -> Self {
        // Allow for the farthest box corner and the vertical shift after rotation.
        let corner = Vec3::from(measured.min)
            .abs()
            .max(Vec3::from(measured.max).abs());
        Self {
            #[cfg(test)]
            triangles: measured.triangles,
            reach: corner.length() + measured.embed.abs(),
        }
    }
}

/// Returns the centre of the measured mesh's card and the length of the card's sides, in
/// metres at scale 1. The card is a square that turns about its centre to face the camera.
// Keep in step with `centre_extent` in shaders/impostors.wesl.
pub(super) fn card(measured: &procgena_gpu::Measured) -> (Vec3, f32) {
    let (min, max) = (Vec3::from(measured.min), Vec3::from(measured.max));
    (0.5 * (min + max), ((max - min).length() * 1.04).max(0.0001))
}

/// Returns a radius in metres that encloses the measured mesh and its card around the
/// placement point at scale 1, including the offset into the ground.
fn card_reach(measured: &procgena_gpu::Measured) -> f32 {
    // The card's corners reach further from its centre than those of the mesh's box.
    let (centre, side) = card(measured);
    centre.length() + side * std::f32::consts::FRAC_1_SQRT_2 + measured.embed.abs()
}

struct CoverCandidate {
    group: usize,
    index: usize,
    pixels: f32,
    score: f32,
    triangles: u32,
    lower: bool,
    indirect: bool,
    /// Whether this instance fades to an impostor as it gets smaller on
    /// screen, even when its mesh fits within the triangle budget.
    fades: bool,
    weight: f32,
}

fn smooth(t: f32) -> f32 {
    let u = t.clamp(0., 1.);
    u * u * (3. - 2. * u)
}

fn size_weight(pixels: f32) -> f32 {
    smooth((pixels - FADE_START) / (FADE_END - FADE_START))
}

/// Stable sorting breaks ties in placement order. Fade both at the size
/// threshold and just above the first excluded priority. A small change
/// in camera angle can then exchange two candidates while both look like
/// impostors. Charge the full mesh even when only part of it is visible.
/// `budget` limits the total number of triangles in the selected meshes.
fn allocate_cover(candidates: &mut [CoverCandidate], budget: u32) {
    candidates.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut remaining = budget;
    let mut indirect = COVER_DRAWS;
    let mut cutoff = 0.;
    let mut stone_cutoff = 0.;
    for c in candidates.iter_mut() {
        if c.indirect && indirect == 0 {
            if stone_cutoff == 0. {
                stone_cutoff = c.score;
            }
            continue;
        }
        if c.triangles > remaining {
            cutoff = c.score;
            break;
        }
        remaining -= c.triangles;
        indirect -= u32::from(c.indirect);
        c.weight = if c.fades { size_weight(c.pixels) } else { 1. };
    }
    for c in candidates {
        let edge = if c.indirect {
            cutoff.max(stone_cutoff)
        } else {
            cutoff
        };
        if edge > 0. {
            c.weight *= smooth((c.score - edge) / (0.04 * edge));
        }
    }
}

#[derive(Default)]
pub(super) struct Split {
    pub far: Vec<Matrix>,
    pub meshes: Vec<Matrix>,
    pub lower: Vec<Matrix>,
}

/// Which copies of a scene to list.
#[derive(Clone, Copy)]
pub(super) struct Wanted {
    /// Dense ground cover.
    pub cover: bool,
    /// Placed assets, such as trees and stones.
    pub assets: bool,
    /// Whether those include the ones whose models are ready.
    pub modelled: bool,
}

/// The lower mesh is optional. A specimen without one takes the same
/// direct route in both automatic modes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Route {
    Direct,
    Reduced,
}

impl Route {
    fn new(mode: AssetLod, has_lower: bool) -> Self {
        match mode {
            AssetLod::Models | AssetLod::Reduced if has_lower => Self::Reduced,
            _ => Self::Direct,
        }
    }

    pub fn start(self) -> f32 {
        match self {
            Self::Direct => 96.,
            Self::Reduced => 56.,
        }
    }
}

impl Split {
    // Keep in step with `choose` in shaders/solids.wesl.
    pub fn asset(&mut self, mut m: Matrix, pixels: f32, route: Route) {
        if route == Route::Reduced && pixels > 176. {
            let full = smooth((pixels - 176.) / 64.);
            if full < 1. {
                m[3] = -full;
                self.lower.push(m);
            }
            if full > 0. {
                m[3] = if full < 1. { full } else { 0. };
                self.meshes.push(m);
            }
            return;
        }
        let weight = smooth((pixels - route.start()) / 32.);
        self.push(m, weight, route == Route::Reduced);
    }

    fn push(&mut self, mut m: Matrix, weight: f32, lower: bool) {
        // Only the uploaded copy uses the unused bottom row of the affine
        // transform. Zero means a single draw with no transition test.
        if weight > 0. && weight < 1. {
            m[3] = weight;
        }
        if weight < 1. {
            self.far.push(m);
        }
        if weight > 0. {
            if lower {
                self.lower.push(m);
            } else {
                self.meshes.push(m);
            }
        }
    }
}

impl Group {
    /// Returns a batch that draws every instance in this group at distant detail.
    /// Pass the group's zero-based `index` in the scene for picking. `most`
    /// takes the reach of the largest copy, and returns how many pixels a metre
    /// of it can cover, which decides whether the group casts shadows.
    fn batch(&self, index: usize, most: impl Fn(f32) -> f32) -> Batch<'_> {
        let casts = |geo: Geometry| {
            let pixels = most(geo.reach * self.max_scale);
            geo.size.length() * self.max_scale * pixels >= SHADOW_PIXELS
        };
        let geometry = self.variant.geometry.get().copied().flatten();
        Batch {
            cast_shadow: geometry.is_some_and(casts),
            pick_id: index as u32 + 1,
            mesh: &self.variant.mesh,
            transforms: self.transforms.clone(),
            draw: self.variant.far.draw(),
        }
    }
}

impl Scene {
    /// Count actual geometry draws for diagnostics, including transitions.
    /// Submit the commands of the batches first.
    #[cfg(test)]
    pub(in crate::preview) fn mesh_counts(
        &self,
        device: &Device,
        queue: &wgpu::Queue,
        batches: &[Batch<'_>],
    ) -> (u64, u64) {
        let mut meshes = 0;
        let mut triangles = 0;
        for batch in batches {
            let v = &self.groups[batch.pick_id as usize - 1].variant;
            let lower = v
                .lower
                .as_ref()
                .is_some_and(|m| std::ptr::eq(batch.mesh, m));
            assert!(lower || std::ptr::eq(batch.mesh, &v.mesh));
            if !matches!(batch.draw, Draw::Mesh) {
                continue;
            }
            let copies = u64::from(batch.transforms.drawn(device, queue));
            meshes += copies;
            triangles += copies
                * u64::from(match batch.transforms.live_draw(device, queue) {
                    Some([vertices, _]) => vertices / 3,
                    None if lower => v.lower_size.get().unwrap().unwrap().triangles,
                    None => v.geometry.get().unwrap().unwrap().triangles,
                });
        }
        (meshes, triangles)
    }

    /// Returns meshes and cards for the `wanted` copies in view. Pass the
    /// perspective camera, or `None` for the parallel rays of `view`.
    pub(super) fn instance_batches(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        (view, eye): (View, Option<Eye>),
        size: [u32; 2],
        wanted: Wanted,
    ) -> Vec<Batch<'_>> {
        // A model can become ready at any time, so check only once.
        let is_ready = |g: &Group| g.variant.model.get().is_some_and(|m| m.ready().is_some());
        let is_wanted = |g: &Group| match g.variant.far {
            Far::Cover(_) => wanted.cover,
            Far::Asset(_) => wanted.assets && (wanted.modelled || !is_ready(g)),
        };
        let left_out: Vec<bool> = self.groups.iter().map(|g| !is_wanted(g)).collect();

        // Measure visibility from the centre of each preview. The Biome
        // camera aims at the origin and the flat Ecotope camera aims above
        // the ground. Only regional cover uses the card size fade.
        let (span, centre, fades) = match self.region() {
            Some(region) => (region.span as f32, Vec3::ZERO, true),
            None => (super::WIDTH, Vec3::Y * super::FLAT_CENTRE, false),
        };
        // In perspective, these pixels per metre hold for the point that the
        // camera looks at.
        let viewport = size[0].min(size[1]).max(1) as f32;
        let (ppm, axes) = match eye {
            Some(eye) => (eye.pixels(size) / eye.distance(), eye.axes()),
            None => (viewport * view.zoom / (1.44 * span), view.axes()),
        };
        let [right, up, back] = axes;
        let half = viewport / (2. * ppm);
        let pan = match eye {
            Some(_) => Vec2::ZERO,
            None => Vec2::from_array(view.pan) * half,
        };
        let edge = Vec2::new(size[0] as f32, size[1] as f32) / (2. * ppm);
        // Returns where the root of a copy is in the view, and how much larger
        // things look there. `None` if all of it is behind the camera.
        let seen = |framed: Vec3, reach: f32| {
            let from = framed - eye.map_or(Vec3::ZERO, |eye| eye.at);
            let p = Vec2::new(from.dot(right), -from.dot(up)) + pan;
            let Some(eye) = eye else {
                return Some((p, 1.));
            };
            // Measure copies around the camera as if they were in front of it.
            let (ahead, distance) = (-from.dot(back), eye.distance());
            let larger = distance / ahead.max(0.02 * distance);
            (ahead > -reach).then_some((p * larger, larger))
        };
        // Returns the most pixels that a metre of a copy can cover anywhere.
        let ground = eye.map(|eye| {
            let nearest = self.survey().map_or(0., |survey| survey.nearest(eye.at));
            (nearest, eye.distance() * eye.stretch(size))
        });
        let most = |reach: f32| match ground {
            Some((nearest, distance)) => ppm * distance / (nearest - reach).max(0.02 * distance),
            None => ppm,
        };
        let mut candidates = Vec::new();
        let mut choices = Vec::new();
        let mut splits = Vec::with_capacity(self.groups.len());
        for (group, g) in self.groups.iter().enumerate() {
            if left_out[group] {
                splits.push(None);
                continue;
            }
            let route = match g.variant.far {
                Far::Cover(_) => None,
                Far::Asset(_) => Some(Route::new(view.asset_lod, g.variant.simplified().is_some())),
            };
            let geometry = g.variant.geometry.get().copied().flatten();
            let Some(geo) = geometry.filter(|s| {
                let ppm = most(s.reach * g.max_scale);
                let pixels = s.size.max_element() * g.max_scale * ppm;
                match route {
                    Some(route) => pixels > route.start(),
                    None => (!fades || pixels > FADE_START) && s.triangles <= COVER_TRIANGLES,
                }
            }) else {
                // Reuse the resident instance buffer for small and pending
                // specimens. In the overview this skips every per-copy scan.
                splits.push(None);
                continue;
            };
            let nominal = geo.size.max_element() * ppm;
            let diagonal = geo.size.length();
            // The GPU picks the level of each solid copy.
            if let (Some(rows), Some(route)) = (&g.rows, route) {
                let lower = g.variant.simplified();
                choices.push((
                    group,
                    Choice {
                        rows: rows.clone(),
                        pixels: nominal,
                        diagonal,
                        start: route.start(),
                        mesh: &g.variant.mesh,
                        lower: lower.filter(|_| route == Route::Reduced),
                    },
                ));
                splits.push(None);
                continue;
            }
            let mut split = Split::default();
            for (index, m) in g.placements.iter().enumerate() {
                let root = Vec3::from_slice(&m[12..]);
                let scale = scale(m);
                let Some((p, larger)) = seen(root - centre, diagonal * scale) else {
                    continue;
                };
                // Leave room for the entire specimen beyond each viewport edge.
                if p.abs().cmpgt(edge + diagonal * scale * larger).any() {
                    continue;
                }
                let pixels = nominal * scale * larger;
                if let Some(route) = route {
                    split.asset(*m, pixels, route);
                    continue;
                }
                if fades && pixels <= FADE_START {
                    split.far.push(*m);
                    continue;
                }
                // Stagger the change across copies with a camera-independent hash.
                let threshold = FULL_DETAIL
                    + 24.
                        * (procgena_core::hash::unit_float(procgena_core::hash::pcg2(
                            root.x.to_bits(),
                            root.z.to_bits(),
                        )) - 0.5);
                let lower = g.variant.simplified().filter(|_| pixels < threshold);
                candidates.push(CoverCandidate {
                    group,
                    index,
                    pixels,
                    // Enter the ranking continuously, so a copy that just
                    // crosses 16 px cannot displace a more visible mesh.
                    score: pixels * if fades { size_weight(pixels) } else { 1. }
                        / (1. + 0.35 * (p / half).length_squared()),
                    triangles: lower.map_or(geo.triangles, |mesh| mesh.vertex_count / 3),
                    lower: lower.is_some(),
                    indirect: g.variant.mesh.indirect.is_some(),
                    fades,
                    weight: 0.,
                });
            }
            splits.push(Some(split));
        }
        let sight = Sight {
            eye: eye.map_or([0.; 4], |eye| eye.at.extend(eye.distance()).to_array()),
            right: right.extend(pan.x).to_array(),
            up: up.extend(pan.y).to_array(),
            edge: edge.to_array(),
        };
        let (chosen, choices): (Vec<_>, Vec<_>) = choices.into_iter().unzip();
        let solids = self
            .solids
            .iter()
            .flat_map(|s| s.choose(device, encoder, sight, &choices));
        let mut chosen: BTreeMap<usize, Chosen> = chosen.into_iter().zip(solids).collect();
        allocate_cover(&mut candidates, COVER_TRIANGLES);
        for c in candidates {
            let m = self.groups[c.group].placements[c.index];
            splits[c.group].as_mut().unwrap().push(m, c.weight, c.lower);
        }
        // Only the groups that went through LOD selection need an upload.
        // Copy each run directly into its final slice, with no staging Vec.
        let count: usize = splits
            .iter()
            .flatten()
            .map(|s| s.far.len() + s.meshes.len() + s.lower.len())
            .sum();
        let packed = (count > 0).then(|| {
            device.create_buffer(&BufferDescriptor {
                label: Some("Biome LOD transforms"),
                size: count as u64 * Transforms::STRIDE,
                usage: BufferUsages::VERTEX | BufferUsages::STORAGE,
                mapped_at_creation: true,
            })
        });
        let mut mapped = packed.as_ref().map(|b| b.get_mapped_range_mut(..).unwrap());
        let mut start = 0;
        let mut batches = Vec::with_capacity(self.groups.len());
        for (i, (g, split)) in self.groups.iter().zip(splits).enumerate() {
            if left_out[i] {
                continue;
            }
            if let Some(Chosen { far, lower, full }) = chosen.remove(&i) {
                let v = &g.variant;
                let simplified = lower.zip(v.lower.as_ref());
                let draws = [
                    Some((far, v.far.draw(), &v.mesh)),
                    simplified.map(|(copies, mesh)| (copies, Draw::Mesh, mesh)),
                    Some((full, Draw::Mesh, &v.mesh)),
                ];
                let draws = draws.into_iter().flatten();
                batches.extend(draws.map(|(transforms, draw, mesh)| Batch {
                    mesh,
                    cast_shadow: true,
                    pick_id: i as u32 + 1,
                    transforms,
                    draw,
                }));
                continue;
            }
            let Some(split) = split else {
                batches.push(g.batch(i, most));
                continue;
            };
            for (copies, draw, mesh) in [
                (split.far, g.variant.far.draw(), &g.variant.mesh),
                (
                    split.lower,
                    Draw::Mesh,
                    g.variant.lower.as_ref().unwrap_or(&g.variant.mesh),
                ),
                (split.meshes, Draw::Mesh, &g.variant.mesh),
            ] {
                if !copies.is_empty() {
                    let data = bytemuck::cast_slice(&copies);
                    let end = start + data.len();
                    mapped
                        .as_mut()
                        .unwrap()
                        .slice(start..end)
                        .copy_from_slice(data);
                    batches.push(Batch {
                        mesh,
                        cast_shadow: true,
                        pick_id: i as u32 + 1,
                        transforms: Transforms::range(
                            packed.as_ref().unwrap(),
                            start as u64..end as u64,
                        ),
                        draw,
                    });
                    start = end;
                }
            }
        }
        drop(mapped);
        if let Some(packed) = packed {
            packed.unmap();
        }
        batches
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_transitions_are_complementary_and_do_not_change_placement() {
        let m = glam::Mat4::from_translation(Vec3::new(3., 2., 1.)).to_cols_array();
        for (route, px, counts) in [
            (Route::Direct, 96., [1, 0, 0]),
            (Route::Direct, 112., [1, 0, 1]),
            (Route::Direct, 128., [0, 0, 1]),
            (Route::Reduced, 56., [1, 0, 0]),
            (Route::Reduced, 72., [1, 1, 0]),
            (Route::Reduced, 88., [0, 1, 0]),
            (Route::Reduced, 208., [0, 1, 1]),
            (Route::Reduced, 240., [0, 0, 1]),
        ] {
            let mut split = Split::default();
            split.asset(m, px, route);
            assert_eq!(
                [split.far.len(), split.lower.len(), split.meshes.len()],
                counts
            );
            let fade = if counts.iter().sum::<usize>() == 2 {
                0.5
            } else {
                0.
            };
            for copy in split.far.iter().chain(&split.lower).chain(&split.meshes) {
                assert_eq!(copy[3].abs(), fade);
                assert_eq!(copy[4..], m[4..]);
            }
            if px == 208. {
                assert_eq!(split.lower[0][3], -split.meshes[0][3]);
            }
        }
    }

    #[test]
    fn assets_are_independent_of_other_draws_and_of_cover() {
        assert_eq!(Route::new(AssetLod::Reduced, false), Route::Direct);
        let mut split = Split::default();
        for _ in 0..5000 {
            split.asset(glam::Mat4::IDENTITY.to_cols_array(), 300., Route::Reduced);
        }
        assert_eq!(split.meshes.len(), 5000);
        assert!(split.far.is_empty() && split.lower.is_empty());
    }

    fn candidate(group: usize, score: f32, triangles: u32) -> CoverCandidate {
        CoverCandidate {
            group,
            index: 0,
            pixels: 40.,
            score,
            triangles,
            lower: false,
            indirect: false,
            fades: true,
            weight: 0.,
        }
    }

    #[test]
    fn cover_budget_spans_groups_and_charges_transition_geometry() {
        let mut list = [
            candidate(0, 20., 250_000),
            candidate(1, 35., 250_000),
            candidate(2, 20.4, 250_000),
        ];
        allocate_cover(&mut list, 600_000);
        assert_eq!(list.each_ref().map(|c| c.group), [1, 2, 0]);
        assert_eq!(list[0].weight, 1.);
        assert!((list[1].weight - 0.5).abs() < 0.001);
        assert_eq!(list[2].weight, 0.);
    }

    #[test]
    fn size_band_splits_only_the_transitioning_copy() {
        let mut list = [16., 19., 22.].map(|pixels| CoverCandidate {
            pixels,
            ..candidate(1, pixels, 300)
        });
        allocate_cover(&mut list, 1 << 20);
        let mut split = Split::default();
        for c in list {
            let m = glam::Mat4::from_translation(Vec3::X * c.pixels).to_cols_array();
            split.push(m, c.weight, c.lower);
        }
        assert_eq!(
            split.far.iter().map(|m| (m[12], m[3])).collect::<Vec<_>>(),
            [(19., 0.5), (16., 0.)]
        );
        assert_eq!(
            split
                .meshes
                .iter()
                .map(|m| (m[12], m[3]))
                .collect::<Vec<_>>(),
            [(22., 0.), (19., 0.5)]
        );
    }

    #[test]
    fn cover_indirect_draw_limit_leaves_room_for_other_meshes() {
        let mut list = (0..201)
            .map(|i| CoverCandidate {
                indirect: true,
                ..candidate(i % 3, 260. - i as f32, 300)
            })
            .collect::<Vec<_>>();
        list.push(candidate(3, 27., 20_000));
        allocate_cover(&mut list, 1 << 20);
        assert_eq!(
            list.iter().filter(|c| c.indirect && c.weight > 0.).count(),
            200
        );
        assert_eq!(list[200].weight, 0.);
        assert_eq!(list[201].weight, 1.);
    }

    #[test]
    fn a_smaller_budget_draws_fewer_meshes_within_it() {
        // Twenty equal copies of 100,000 triangles, ranked by score.
        let list = || {
            (0..20)
                .map(|i| candidate(i, 100. - i as f32, 100_000))
                .collect::<Vec<_>>()
        };
        let meshes = |budget: u32| {
            let mut list = list();
            allocate_cover(&mut list, budget);
            let drawn: Vec<_> = list.iter().filter(|c| c.weight > 0.).collect();
            let triangles: u32 = drawn.iter().map(|c| c.triangles).sum();
            assert!(triangles <= budget);
            drawn.len()
        };
        assert_eq!(meshes(1 << 21), 20);
        assert_eq!(meshes(1 << 20), 10);
        assert_eq!(meshes(1 << 18), 2);
    }

    #[test]
    fn without_fading_a_small_copy_within_budget_is_a_mesh() {
        let mut list = [CoverCandidate {
            pixels: 4.,
            fades: false,
            ..candidate(0, 4., 300)
        }];
        allocate_cover(&mut list, 1 << 20);
        assert_eq!(list[0].weight, 1.);
        let mut faded = [CoverCandidate {
            pixels: 4.,
            ..candidate(0, 4., 300)
        }];
        allocate_cover(&mut faded, 1 << 20);
        assert_eq!(faded[0].weight, 0.);
    }
}
