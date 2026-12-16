//! Allocate detail across the whole view. A placement always has an
//! impostor when it cannot be drawn as geometry.
use super::{Group, Scene};
use crate::preview::render::{Batch, SHADOW_PIXELS, Transforms, View};
use glam::{Vec2, Vec3};
use wgpu::{BufferDescriptor, BufferUsages, Device};

const VERTICES: u32 = 2_000_000;
// Stone and flora issue one indirect draw per copy, even for a very small mesh.
const INDIRECT_DRAWS: u32 = 200;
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
    pub vertices: u32,
}

struct Candidate {
    group: usize,
    index: usize,
    pixels: f32,
    score: f32,
    vertices: u32,
    lower: bool,
    indirect: bool,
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
fn allocate(candidates: &mut [Candidate]) {
    candidates.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut remaining = VERTICES;
    let mut indirect = INDIRECT_DRAWS;
    let mut cutoff = 0.;
    let mut stone_cutoff = 0.;
    for c in candidates.iter_mut() {
        if c.indirect && indirect == 0 {
            if stone_cutoff == 0. {
                stone_cutoff = c.score;
            }
            continue;
        }
        if c.vertices > remaining {
            cutoff = c.score;
            break;
        }
        remaining -= c.vertices;
        indirect -= u32::from(c.indirect);
        c.weight = size_weight(c.pixels);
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
struct Split {
    cards: Vec<Matrix>,
    meshes: Vec<Matrix>,
    lower: Vec<Matrix>,
}

impl Split {
    fn push(&mut self, mut m: Matrix, weight: f32, lower: bool) {
        // Only the uploaded copy uses the unused bottom row of the affine
        // transform. Zero means a single draw with no transition test.
        if weight > 0. && weight < 1. {
            m[3] = weight;
        }
        if weight < 1. {
            self.cards.push(m);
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
    fn batch(&self, index: usize, ppm: f32) -> Batch<'_> {
        let variant = &self.variant;
        let use_lower = variant.cards.is_none()
            && variant
                .geometry
                .get()
                .copied()
                .flatten()
                .is_none_or(|geo| geo.size.max_element() * self.max_scale * ppm < FULL_DETAIL);
        Batch {
            cast_shadow: self.variant.cards.is_none()
                || self
                    .variant
                    .geometry
                    .get()
                    .copied()
                    .flatten()
                    .is_some_and(|geo| geo.size.length() * self.max_scale * ppm >= SHADOW_PIXELS),
            pick_id: index as u32 + 1,
            mesh: variant
                .lower
                .as_ref()
                .filter(|_| use_lower)
                .unwrap_or(&variant.mesh),
            transforms: self.transforms.clone().into(),
            card: self.variant.cards.as_ref(),
        }
    }
}

impl Scene {
    #[cfg(test)]
    pub(in crate::preview) fn check_budget(&self, batches: &[Batch<'_>]) -> (u64, u64) {
        let mut meshes = 0;
        let mut vertices = 0;
        let mut indirect = 0;
        for batch in batches {
            let v = &self.groups[batch.pick_id as usize - 1].variant;
            let lower = v
                .lower
                .as_ref()
                .is_some_and(|m| std::ptr::eq(batch.mesh, m));
            assert!(lower || std::ptr::eq(batch.mesh, &v.mesh));
            if batch.card.is_some() {
                continue;
            }
            let copies = u64::from(batch.transforms.count());
            meshes += copies;
            vertices += copies
                * u64::from(if lower {
                    batch.mesh.vertex_count
                } else {
                    v.geometry.get().unwrap().unwrap().vertices
                });
            if batch.mesh.indirect.is_some() {
                indirect += copies;
            }
        }
        assert!(vertices <= u64::from(VERTICES));
        assert!(indirect <= u64::from(INDIRECT_DRAWS));
        (meshes, vertices)
    }
    pub(super) fn instance_batches(
        &self,
        device: &Device,
        view: View,
        size: [u32; 2],
    ) -> Vec<Batch<'_>> {
        let viewport = size[0].min(size[1]).max(1) as f32;
        let Some(region) = self.region() else {
            let ppm = viewport * view.zoom / (1.44 * super::WIDTH);
            return self
                .groups
                .iter()
                .enumerate()
                .map(|(i, g)| g.batch(i, ppm))
                .collect();
        };
        let half = region.span as f32 * 0.72 / view.zoom;
        let ppm = viewport / (2. * half);
        let [right, up, _] = view.axes();
        let pan = Vec2::from_array(view.pan) * half;
        let edge = Vec2::new(size[0] as f32, size[1] as f32) / (2. * ppm);
        let mut candidates = Vec::new();
        let mut splits = Vec::with_capacity(self.groups.len());
        for (group, g) in self.groups.iter().enumerate() {
            let geometry = g.variant.geometry.get().copied().flatten();
            let Some(geo) = geometry.filter(|s| {
                s.size.max_element() * g.max_scale * ppm > FADE_START && s.vertices <= VERTICES
            }) else {
                // Reuse the resident instance buffer for small and pending
                // specimens. In the overview this skips every per-copy scan.
                splits.push(None);
                continue;
            };
            let mut split = Split::default();
            let nominal = geo.size.max_element() * ppm;
            let diagonal = geo.size.length();
            for (index, m) in g.placements.iter().enumerate() {
                let root = Vec3::from_slice(&m[12..]);
                let p = Vec2::new(root.dot(right), -root.dot(up)) + pan;
                let scale = scale(m);
                // Leave room for the entire specimen beyond each viewport edge.
                if p.abs().cmpgt(edge + diagonal * scale).any() {
                    continue;
                }
                let pixels = nominal * scale;
                if pixels <= FADE_START {
                    split.cards.push(*m);
                    continue;
                }
                // Stagger the change across copies with a camera-independent hash.
                let threshold = FULL_DETAIL
                    + 24.
                        * (procgena_core::hash::unit_float(procgena_core::hash::pcg2(
                            root.x.to_bits(),
                            root.z.to_bits(),
                        )) - 0.5);
                let lower = g.variant.lower.as_ref().filter(|_| pixels < threshold);
                candidates.push(Candidate {
                    group,
                    index,
                    pixels,
                    // Enter the ranking continuously, so a copy that just
                    // crosses 16 px cannot displace a more visible mesh.
                    score: pixels * size_weight(pixels) / (1. + 0.35 * (p / half).length_squared()),
                    vertices: lower.map_or(geo.vertices, |mesh| mesh.vertex_count),
                    lower: lower.is_some(),
                    indirect: g.variant.mesh.indirect.is_some(),
                    weight: 0.,
                });
            }
            splits.push(Some(split));
        }
        allocate(&mut candidates);
        for c in candidates {
            let m = self.groups[c.group].placements[c.index];
            splits[c.group].as_mut().unwrap().push(m, c.weight, c.lower);
        }
        // Only the groups that went through LOD selection need an upload.
        // Copy each run directly into its final slice, with no staging Vec.
        let count: usize = splits
            .iter()
            .flatten()
            .map(|s| s.cards.len() + s.meshes.len() + s.lower.len())
            .sum();
        let packed = (count > 0).then(|| {
            device.create_buffer(&BufferDescriptor {
                label: Some("Biome LOD transforms"),
                size: count as u64 * Transforms::STRIDE,
                usage: BufferUsages::VERTEX,
                mapped_at_creation: true,
            })
        });
        let mut mapped = packed.as_ref().map(|b| b.get_mapped_range_mut(..).unwrap());
        let mut start = 0;
        let mut batches = Vec::with_capacity(self.groups.len());
        for (i, (g, split)) in self.groups.iter().zip(splits).enumerate() {
            let Some(split) = split else {
                batches.push(g.batch(i, ppm));
                continue;
            };
            let card = g.variant.cards.as_ref();
            for (copies, card, mesh) in [
                (split.cards, card, &g.variant.mesh),
                (
                    split.lower,
                    None,
                    g.variant.lower.as_ref().unwrap_or(&g.variant.mesh),
                ),
                (split.meshes, None, &g.variant.mesh),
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
                        card,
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

    fn candidate(group: usize, score: f32, vertices: u32) -> Candidate {
        Candidate {
            group,
            index: 0,
            pixels: 40.,
            score,
            vertices,
            lower: false,
            indirect: false,
            weight: 0.,
        }
    }

    #[test]
    fn budget_spans_groups_and_charges_transition_geometry() {
        let mut list = [
            candidate(0, 20., 750_000),
            candidate(1, 35., 750_000),
            candidate(2, 20.4, 750_000),
        ];
        allocate(&mut list);
        assert_eq!(list.each_ref().map(|c| c.group), [1, 2, 0]);
        assert_eq!(list[0].weight, 1.);
        assert!((list[1].weight - 0.5).abs() < 0.001);
        assert_eq!(list[2].weight, 0.);
    }

    #[test]
    fn size_band_splits_only_the_transitioning_copy() {
        let mut list = [16., 19., 22.].map(|pixels| Candidate {
            pixels,
            ..candidate(1, pixels, 300)
        });
        allocate(&mut list);
        let mut split = Split::default();
        for c in list {
            let m = glam::Mat4::from_translation(Vec3::X * c.pixels).to_cols_array();
            split.push(m, c.weight, c.lower);
        }
        assert_eq!(
            split
                .cards
                .iter()
                .map(|m| (m[12], m[3]))
                .collect::<Vec<_>>(),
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
    fn indirect_draw_limit_leaves_room_for_other_meshes() {
        let mut list = (0..201)
            .map(|i| Candidate {
                indirect: true,
                ..candidate(i % 3, 260. - i as f32, 300)
            })
            .collect::<Vec<_>>();
        list.push(candidate(3, 27., 60_000));
        allocate(&mut list);
        assert_eq!(
            list.iter().filter(|c| c.indirect && c.weight > 0.).count(),
            200
        );
        assert_eq!(list[200].weight, 0.);
        assert_eq!(list[201].weight, 1.);
    }
}
