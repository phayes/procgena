//! Keeps a layer's copies on the GPU in one buffer, for renderers to draw.
use super::placement::{LayerPlan, STOPPED, Tile};
use super::*;
use crate::{Instance, PlacedLayer};
use bytemuck::{Pod, Zeroable};
use glam::{Affine3A, DVec2, Vec2};
use procgena_core::placement::{Disc, Fixed2};
use procgena_core::{CellId, ChildKey};

/// One copy on the GPU. Matches `Placed` in gather.wesl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Placed {
    axes: [[f32; 4]; 3],
    cell: [i32; 2],
    at: [i32; 2],
    gradient: [f32; 2],
    radius: f32,
    clearance: i32,
}

/// Matches `Tile` in gather.wesl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct TileView {
    offset: [i32; 2],
    shift: [f32; 2],
    copies: u32,
    groups: u32,
    pad: [u32; 2],
}

/// The size in bytes of one copy in a [`Gathered`] buffer.
pub(crate) const PLACED_SIZE: u64 = size_of::<Placed>() as u64;

/// A layer's copies in one buffer: those of each entry in key order, and of
/// each variant of an entry in turn.
#[derive(Clone, Debug)]
pub(crate) struct Gathered {
    /// `None` without any copies.
    pub buffer: Option<Buffer>,
    /// The number of copies of each group.
    pub counts: Vec<u32>,
    /// The GPU context that created this buffer.
    pub compute: Compute,
}

/// The fixed spot nearest the centre of an area, which positions are kept
/// from, and how far from the centre it is in metres.
fn anchor(centre: DVec2) -> (Fixed2, Vec2) {
    let anchor = Fixed2::from_world(centre);
    (anchor, anchor.relative_to(centre))
}

/// The copies of a request that are on their way to one buffer per layer.
pub(super) struct Gather {
    layers: Vec<Groups>,
    /// Tiles with copies that have been counted, and how many copies.
    tiles: Vec<(Tile, u32)>,
    /// What the tiles' copies take in memory, in bytes.
    pub held: u64,
}

/// The groups of one layer while its copies are counted.
struct Groups {
    firsts: Buffer,
    counter: Buffer,
    /// How many groups there are.
    len: u32,
    counts: Vec<u32>,
}

impl Gather {
    pub fn new(gpu: &Engine, layers: &[LayerPlan<'_>]) -> Result<Self, String> {
        let layers = layers.iter().map(|src| {
            let mut firsts = Vec::new();
            let mut len = 0;
            for entry in src.layer.entries.values() {
                if entry.placement.density > 0. {
                    firsts.push(len);
                }
                len += entry.placement.variants;
            }
            // Nothing grows without a single entry, but bindings need a size.
            firsts.resize(firsts.len().max(1), 0);
            Ok(Groups {
                firsts: gpu.upload("First group of each entry", &firsts)?,
                counter: gpu.output("Copies in each group", 4 * u64::from(len + 1)),
                len,
                counts: vec![0; len as usize],
            })
        });
        Ok(Self {
            layers: layers.collect::<Result<_, String>>()?,
            tiles: Vec::new(),
            held: 0,
        })
    }

    /// Counts the copies of settled `tiles` in `encoder`.
    pub fn count(&self, gpu: &Engine, encoder: &mut CommandEncoder, tiles: &mut [Tile]) {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        for tile in tiles {
            tile.passes += 1;
            let groups = &self.layers[tile.layer];
            let view = TileView {
                groups: groups.len,
                ..Zeroable::zeroed()
            };
            gpu.run(
                &mut pass,
                &gpu.k().count,
                &[
                    (0, &gpu.uniform("Counted tile", &view)),
                    (1, &groups.firsts),
                    (2, &tile.counts),
                    (3, &tile.records),
                    (4, &groups.counter),
                ],
                tile.room,
            );
        }
    }

    /// The counters of every layer, to read once `count` has run.
    pub fn counters(&self) -> impl Iterator<Item = (&Buffer, u64, u64)> {
        let counters = self.layers.iter().map(|l| &l.counter);
        counters.map(|c| (c, 0, c.size()))
    }

    /// Takes in what the counters hold after all tiles counted so far.
    pub fn set_counts(&mut self, read: Vec<Vec<u8>>) -> Result<(), String> {
        for (layer, bytes) in self.layers.iter_mut().zip(read) {
            let mut counts: Vec<u32> = bytemuck::pod_collect_to_vec(&bytes);
            if counts.pop() != Some(0) {
                return Err(STOPPED.into());
            }
            layer.counts = counts;
        }
        Ok(())
    }

    /// Keeps a counted tile with this many `copies`.
    pub fn keep(&mut self, tile: Tile, copies: u32) {
        if copies > 0 {
            self.held += tile.records.size();
            self.tiles.push((tile, copies));
        }
    }

    /// The tiles kept so far.
    pub fn into_tiles(self) -> Vec<(Tile, u32)> {
        self.tiles
    }

    /// Brings the copies of each layer together, around the area's `centre`.
    /// The commands are submitted before this returns, so later submissions
    /// can rely on the buffers.
    pub fn finish(self, gpu: &Engine, centre: DVec2) -> Result<Vec<Gathered>, String> {
        // Room for each layer, and where each of its groups starts.
        let mut gathered = Vec::new();
        let mut cursors = Vec::new();
        for layer in self.layers {
            let mut next = 0;
            let mut starts = Vec::new();
            for count in &layer.counts {
                starts.push(next);
                next += count;
            }
            let bytes = u64::from(next) * PLACED_SIZE;
            if bytes > gpu.most_bound() {
                return Err(TOO_MANY.into());
            }
            cursors.push(if next > 0 {
                Some((
                    layer.firsts,
                    gpu.upload("Next copy of each group", &starts)?,
                ))
            } else {
                None
            });
            gathered.push(Gathered {
                buffer: (next > 0).then(|| gpu.output("Copies of a layer", bytes)),
                counts: layer.counts,
                compute: gpu.compute().clone(),
            });
        }

        // Copies that gave way or stand outside the area stay behind.
        let mut encoder = gpu.encoder();
        let mut pass = encoder.begin_compute_pass(&Default::default());
        let (anchor, shift) = anchor(centre);
        for (tile, copies) in self.tiles {
            let (Some((firsts, cursor)), Some(placed)) =
                (&cursors[tile.layer], &gathered[tile.layer].buffer)
            else {
                continue;
            };
            let view = TileView {
                offset: super::placement::relative(tile.origin, anchor),
                shift: shift.to_array(),
                copies,
                ..Zeroable::zeroed()
            };
            gpu.run(
                &mut pass,
                &gpu.k().scatter,
                &[
                    (0, &gpu.uniform("Gathered tile", &view)),
                    (1, firsts),
                    (3, &tile.records),
                    (4, cursor),
                    (5, placed),
                ],
                copies,
            );
        }
        drop(pass);
        gpu.compute.queue().submit([encoder.finish()]);
        Ok(gathered)
    }
}

const TOO_MANY: &str = "A layer has more copies than fit one GPU buffer";

impl Engine {
    /// Uploads the copies of `layer`, which the host knows, as if they had
    /// been gathered around the area's `centre`.
    pub(crate) fn upload_copies(
        &self,
        layer: &PlacedLayer,
        centre: DVec2,
    ) -> Result<Gathered, String> {
        // The copies of each group, in the layer's order.
        let mut groups = Vec::new();
        let mut firsts = std::collections::BTreeMap::new();
        for (key, entry) in &layer.settings.entries {
            firsts.insert(key, groups.len());
            groups.resize_with(groups.len() + entry.placement.variants as usize, Vec::new);
        }
        let (anchor, _) = anchor(centre);
        for copy in layer.copies() {
            let [x, y, z] = [
                copy.transform.matrix3.x_axis,
                copy.transform.matrix3.y_axis,
                copy.transform.matrix3.z_axis,
            ];
            let at = copy.transform.translation;
            let cell = copy.address.cell;
            groups[firsts[&copy.entry] + copy.variant as usize].push(Placed {
                axes: [
                    [x.x, x.y, x.z, at.x],
                    [y.x, y.y, y.z, at.y],
                    [z.x, z.y, z.z, at.z],
                ],
                cell: [cell.x(), cell.z()],
                at: super::placement::relative(copy.footprint.centre, anchor),
                gradient: copy.ground_gradient.to_array(),
                radius: copy.radius,
                clearance: copy.footprint.radius as i32,
            });
        }

        let counts = groups.iter().map(|g| g.len() as u32).collect();
        let placed = groups.concat();
        if size_of_val(placed.as_slice()) as u64 > self.most_bound() {
            return Err(TOO_MANY.into());
        }
        let buffer = (!placed.is_empty()).then(|| {
            self.device()
                .create_buffer_init(&util::BufferInitDescriptor {
                    label: Some("Copies of a layer"),
                    contents: bytemuck::cast_slice(&placed),
                    usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
                })
        });
        Ok(Gathered {
            buffer,
            counts,
            compute: self.compute().clone(),
        })
    }
}

/// Reads the copies of each of `layers` from buffers made on `compute`, in
/// the order placement gives them. Waits for the GPU once.
pub(crate) fn read_copies(
    compute: &Compute,
    centre: DVec2,
    layers: &[(&PlacedLayer, &Gathered)],
) -> Result<Vec<Vec<Instance>>, String> {
    let slices: Vec<_> = layers
        .iter()
        .filter_map(|(_, g)| g.buffer.as_ref().map(|b| (b, 0, b.size())))
        .collect();
    let read = if slices.is_empty() {
        Vec::new()
    } else {
        let encoder = compute.device().create_command_encoder(&Default::default());
        compute.read_slices(encoder, &slices)?
    };
    let mut read = read.into_iter();

    let (anchor, _) = anchor(centre);
    let mut result = Vec::new();
    for (layer, gathered) in layers {
        let bytes = match gathered.buffer {
            Some(_) => read.next().ok_or(STOPPED)?,
            None => Vec::new(),
        };
        let mut placed = bytes
            .as_chunks::<{ size_of::<Placed>() }>()
            .0
            .iter()
            .map(|raw| bytemuck::pod_read_unaligned::<Placed>(raw));
        let entries = layer.settings.entries.iter();
        let groups = entries.flat_map(|(key, e)| (0..e.placement.variants).map(move |v| (key, v)));
        let mut copies = Vec::new();
        for ((key, variant), &count) in groups.zip(&gathered.counts) {
            for p in placed.by_ref().take(count as usize) {
                copies.push(instance(layer, key, variant, &p, (anchor, centre))?);
            }
        }

        // The GPU fills each group in any order.
        copies.sort_unstable_by_key(|c| (c.address.cell.z(), c.address.cell.x()));
        result.push(copies);
    }
    Ok(result)
}

fn instance(
    layer: &PlacedLayer,
    entry: &ChildKey,
    variant: u32,
    placed: &Placed,
    (anchor, area_centre): (Fixed2, DVec2),
) -> Result<Instance, String> {
    let [x, y, z] = placed.axes;
    // No copy has a size of zero, unlike what the GPU didn't get to.
    if [x, y, z].iter().all(|axis| axis[..3] == [0.; 3]) {
        return Err(STOPPED.into());
    }

    // Round the position once, from the exact spot. The GPU's own can differ
    // in the last digit.
    let centre = Fixed2::new(
        anchor.x + i64::from(placed.at[0]),
        anchor.z + i64::from(placed.at[1]),
    );
    let at = centre.relative_to(area_centre);
    let error = (at - Vec2::new(x[3], z[3])).abs();
    debug_assert!(error.cmple(at.abs() * 3e-7 + 1e-9).all());
    Ok(Instance {
        address: layer
            .prefix
            .copy(CellId::new(placed.cell[0], placed.cell[1]), 0),
        entry: entry.clone(),
        variant,
        transform: Affine3A::from_cols_array(&[
            x[0], x[1], x[2], y[0], y[1], y[2], z[0], z[1], z[2], at.x, y[3], at.y,
        ]),
        ground_gradient: Vec2::from_array(placed.gradient),
        radius: placed.radius,
        footprint: Disc {
            centre,
            radius: i64::from(placed.clearance),
        },
    })
}
