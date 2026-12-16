//! Mesh grounds use the shared GPU top-surface rasterizer to bake a heightmap
//! for `PlantGround::Mesh`.
//!
//! The bake is an `Image` in `Assets<Image>`, one height per texel in the
//! mesh's own units, so everything after it (packing, chunk bounds, upload,
//! sampling) is the heightmap path. It is baked again only when the mesh
//! asset, the field's size or the cell size changes: moving, turning or
//! scaling the field reuses it.

use std::collections::{HashMap, HashSet};

use bevy::asset::{AssetEvent, AssetId, Assets, Handle, RenderAssetUsages};
use bevy::ecs::message::MessageReader;
use bevy::ecs::prelude::*;
use bevy::image::Image;
use bevy::log::warn;
#[cfg(test)]
use bevy::math::Vec3;
use bevy::math::{UVec2, Vec2};
use bevy::mesh::{Indices, Mesh, MeshAccessError, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use procgena_plant::Compute;

use crate::api::{PlantCover, PlantGround};
use crate::covers::TablesDirty;

/// The height a baked ground has where the mesh does not reach: no blade
/// grows there. Twin of `HOLE` in `generate.wesl`.
pub(crate) const HOLE: f32 = -1e30;

/// Most texels along either side of a baked ground: 4096 by 4096 heights is
/// 64 MB, on the CPU and again on the GPU.
pub(crate) const MAX_TEXELS: u32 = 4096;

/// The baked ground of every field on a mesh.
#[derive(Resource, Debug, Default)]
pub(crate) struct MeshGrounds {
    baked: HashMap<Entity, Baked>,
}

impl MeshGrounds {
    /// The heightmap baked for the field `entity`, once there is one.
    pub(crate) fn image(&self, entity: Entity) -> Option<&Handle<Image>> {
        self.baked.get(&entity).map(|baked| &baked.image)
    }
}

#[derive(Debug)]
struct Baked {
    key: BakeKey,
    image: Handle<Image>,
}

/// What a bake depends on besides the contents of the mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
struct BakeKey {
    mesh: AssetId<Mesh>,
    size: Vec2,
    cell_size: f32,
}

/// Why a mesh could not be baked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BakeError {
    /// The rasterizer could not produce a complete field.
    Gpu(String),
    /// The mesh kept no CPU copy (its `RenderAssetUsages` has no
    /// `MAIN_WORLD`).
    Extracted,
    /// The mesh has no `Float32x3` positions.
    NoPositions,
    /// Not triangles.
    Topology(PrimitiveTopology),
}

impl std::fmt::Display for BakeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Gpu(error) => write!(f, "ground rasterization failed ({error})"),
            Self::Extracted => write!(
                f,
                "it kept no CPU copy; load or build it with RenderAssetUsages::MAIN_WORLD"
            ),
            Self::NoPositions => write!(f, "it has no Float32x3 positions"),
            Self::Topology(topology) => {
                write!(
                    f,
                    "it is a {topology:?}; only triangle lists and strips are baked"
                )
            }
        }
    }
}

/// Texels across a ground of `size` (metres before scale) at `cell_size`.
pub(crate) fn texels(size: Vec2, cell_size: f32) -> UVec2 {
    (size / cell_size.max(1e-3))
        .ceil()
        .as_uvec2()
        .clamp(UVec2::ONE, UVec2::splat(MAX_TEXELS))
}

/// The heights of `mesh` over a field of `size` centred on the mesh's origin,
/// `texels` across, laid out like a heightmap (first row at −Z): the highest
/// surface over each texel's centre, in the mesh's units, or [`HOLE`] where
/// the mesh does not reach.
#[cfg(test)]
pub(crate) fn bake(mesh: &Mesh, size: Vec2, texels: UVec2) -> Result<Vec<f32>, BakeError> {
    bake_with_compute(mesh, size, texels, None)
}

fn bake_with_compute(
    mesh: &Mesh,
    size: Vec2,
    texels: UVec2,
    gpu: Option<&Compute>,
) -> Result<Vec<f32>, BakeError> {
    let topology = mesh.primitive_topology();
    if !matches!(
        topology,
        PrimitiveTopology::TriangleList | PrimitiveTopology::TriangleStrip
    ) {
        return Err(BakeError::Topology(topology));
    }
    let positions = match mesh.try_attribute(Mesh::ATTRIBUTE_POSITION) {
        Ok(values) => values.as_float3().ok_or(BakeError::NoPositions)?,
        Err(MeshAccessError::ExtractedToRenderWorld) => return Err(BakeError::Extracted),
        Err(MeshAccessError::NotFound) => return Err(BakeError::NoPositions),
    };
    let widened;
    let indices = match mesh.try_indices_option() {
        Ok(Some(Indices::U32(indices))) => Some(indices.as_slice()),
        Ok(Some(Indices::U16(indices))) => {
            widened = indices.iter().copied().map(u32::from).collect::<Vec<_>>();
            Some(widened.as_slice())
        }
        Ok(None) => None,
        Err(_) => return Err(BakeError::Extracted),
    };
    let headless;
    let gpu = if let Some(gpu) = gpu {
        gpu
    } else {
        headless = Compute::headless().map_err(BakeError::Gpu)?;
        &headless
    };
    gpu.mesh_heights(
        positions,
        indices,
        topology == PrimitiveTopology::TriangleStrip,
        size.to_array(),
        texels.to_array(),
        HOLE,
    )
    .map_err(BakeError::Gpu)
}

/// `value` at the centre of every texel of a map `texels` across, over a
/// field of `size`, laid out like a heightmap (first row at −Z). The points
/// are in metres from the field's centre, along its X and Z.
pub(crate) fn sample<T>(size: Vec2, texels: UVec2, mut value: impl FnMut(Vec2) -> T) -> Vec<T> {
    let cell = size / texels.as_vec2();
    let mut values = Vec::with_capacity((texels.x * texels.y) as usize);
    for j in 0..texels.y {
        for i in 0..texels.x {
            let point = (Vec2::new(i as f32, j as f32) + 0.5) * cell - size * 0.5;
            values.push(value(point));
        }
    }
    values
}

/// `heights` as an image the heightmap path reads: one `R32Float` texel each,
/// kept on the CPU only.
pub(crate) fn heights_image(heights: &[f32], texels: UVec2) -> Image {
    Image::new(
        Extent3d {
            width: texels.x,
            height: texels.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        heights.iter().flat_map(|h| h.to_le_bytes()).collect(),
        TextureFormat::R32Float,
        RenderAssetUsages::MAIN_WORLD,
    )
}

/// Bakes the ground of every field on a mesh that has none yet, or whose
/// mesh, size or cell size changed, and drops the bakes of fields gone or no
/// longer on a mesh. A mesh that cannot be baked gets a ground of holes, so
/// its field draws nothing instead of holding every other field back, and one
/// warning.
pub(crate) fn bake_mesh_grounds(
    fields: Query<(Entity, &PlantCover)>,
    meshes: Res<Assets<Mesh>>,
    mut events: MessageReader<AssetEvent<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut grounds: ResMut<MeshGrounds>,
    mut dirty: ResMut<TablesDirty>,
    mut warned: Local<HashSet<Entity>>,
    device: Option<Res<RenderDevice>>,
    queue: Option<Res<RenderQueue>>,
    mut compute: Local<Option<Compute>>,
) {
    let changed: HashSet<AssetId<Mesh>> = events
        .read()
        .filter_map(|event| match event {
            AssetEvent::Added { id }
            | AssetEvent::Modified { id }
            | AssetEvent::LoadedWithDependencies { id } => Some(*id),
            AssetEvent::Removed { .. } | AssetEvent::Unused { .. } => None,
        })
        .collect();
    let before = grounds.baked.len();
    grounds.baked.retain(|entity, _| {
        fields
            .get(*entity)
            .is_ok_and(|(_, field)| matches!(field.ground, PlantGround::Mesh { .. }))
    });
    warned.retain(|entity| grounds.baked.contains_key(entity) || fields.contains(*entity));
    if grounds.baked.len() != before {
        dirty.mark_fields();
    }
    for (entity, field) in &fields {
        let PlantGround::Mesh { mesh, cell_size } = &field.ground else {
            continue;
        };
        let key = BakeKey {
            mesh: mesh.id(),
            size: field.size.abs(),
            cell_size: *cell_size,
        };
        let current = grounds
            .baked
            .get(&entity)
            .is_some_and(|baked| baked.key == key && !changed.contains(&key.mesh));
        if current {
            continue;
        }
        let Some(mesh) = meshes.get(mesh) else {
            continue;
        };
        let texels = texels(key.size, key.cell_size);
        let gpu = device.as_ref().zip(queue.as_ref()).map(|(device, queue)| {
            &*compute.get_or_insert_with(|| Compute::new(device.wgpu_device(), queue))
        });
        let heights = bake_with_compute(mesh, key.size, texels, gpu).unwrap_or_else(|error| {
            if warned.insert(entity) {
                warn!(
                    "procgena_plant: the mesh ground of the PlantCover {entity} cannot be baked: \
                     {error}. The field draws nothing."
                );
            }
            vec![HOLE; (texels.x * texels.y) as usize]
        });
        let image = images.add(heights_image(&heights, texels));
        grounds.baked.insert(entity, Baked { key, image });
        dirty.mark_fields();
    }
}

#[cfg(test)]
pub(crate) mod tests;
