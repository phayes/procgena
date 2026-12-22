//! GPU resources shared by every view: the field and chunk tables, the scene
//! buffer (masks, heightmaps, then placed crowns), the blue-noise tile, the gust texture, the shared index
//! buffer and the per-frame uniform. Uploaded only when the fields change.

use std::sync::Arc;

use bevy::asset::Handle;
use bevy::ecs::prelude::*;
use bevy::log::warn;
use bevy::math::{UVec4, Vec2};
use bevy::render::render_resource::binding_types::{
    sampler, storage_buffer_read_only_sized, storage_buffer_sized, texture_2d, uniform_buffer,
};
use bevy::render::render_resource::{
    AddressMode, BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
    Buffer, BufferDescriptor, BufferInitDescriptor, BufferUsages, FilterMode, PipelineCache,
    Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages, ShaderType, StorageBuffer,
    TextureSampleType, TextureView, UniformBuffer,
};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::view::{ViewUniform, ViewUniforms};
use bevy::shader::Shader;
use procgena_core_bevy::RenderCompute;
use procgena_plant::Compute;

use super::compute::ComputePass;
pub(crate) use super::extract::{ExtractedPlants, extract_cameras, extract_plants};
use super::fill::Filling;
use super::platform;
use super::view::{
    BUCKET_WORDS, CLASS_WORDS, MAX_BUCKETS, SHAPE_CLASSES, ViewUniformData, bucket_words,
    class_words,
};
use crate::PlantSettings;
use crate::covers::FieldTables;
use crate::edit::PatchList;
use crate::gpu_layout::{ChunkGpu, FieldGpu, MAX_BRANCHED_CLASSES, NO_MAP};
use crate::shader_model::{self, ShapeClass};
use crate::wind::PlantWindFrame;

/// The embedded shaders, loaded in the main app and handed to the render app.
#[derive(Resource, Debug, Clone)]
pub(crate) struct PlantShaders {
    pub main: Handle<Shader>,
    pub prepass: Handle<Shader>,
    pub shadow: Handle<Shader>,
    pub generate: Handle<Shader>,
    pub fill: Handle<Shader>,
    pub trample: Handle<Shader>,
}

/// Mirrors `Frame` in `common.wesl`.
#[derive(Debug, Clone, Copy, Default, ShaderType)]
pub(crate) struct FrameUniform {
    pub time: f32,
    pub previous_time: f32,
    pub chunk_size: f32,
    pub chunk_count: u32,
    pub lod_rows: UVec4,
}

/// Mirrors `Wind` in `wind.wesl`: [`PlantWindFrame`] as the shaders read it.
///
/// The public frame is plain data and this is its GPU layout, so a new wind
/// term in the shaders changes this struct, not the type every custom wind
/// source writes. Built once a frame, in `extract_plants` and for each
/// far-grass material.
#[derive(Debug, Clone, Copy, Default, PartialEq, ShaderType)]
pub(crate) struct WindUniform {
    pub direction: Vec2,
    pub strength: f32,
    pub gust_scale: f32,
    pub gust_offset: Vec2,
    pub previous_gust_offset: Vec2,
    pub sway: f32,
    pub sway_speed: f32,
    pub flutter: f32,
    pub gust_contrast: f32,
}

impl From<PlantWindFrame> for WindUniform {
    fn from(wind: PlantWindFrame) -> Self {
        Self {
            direction: wind.direction,
            strength: wind.strength,
            gust_scale: wind.gust_scale,
            gust_offset: wind.gust_offset,
            previous_gust_offset: wind.previous_gust_offset,
            sway: wind.sway,
            sway_speed: wind.sway_speed,
            flutter: wind.flutter,
            gust_contrast: wind.gust_contrast,
        }
    }
}

/// Locations and lengths of mesh index ranges for drawing plants.
///
/// Entry `3c + l` selects shape class `c` at detail level `l`. Shadow entry `c`
/// selects that branched class's near-detail geometry with simpler leaves.
/// Values are packed four per vector. The WESL twin is `common::ShapeTable`.
#[derive(Debug, Clone, Copy, Default, ShaderType)]
struct ShapeTable {
    index_count: [UVec4; BUCKET_WORDS],
    first_index: [UVec4; BUCKET_WORDS],
    shadow_index_count: [UVec4; CLASS_WORDS],
    shadow_first_index: [UVec4; CLASS_WORDS],
}

/// Bind group layouts, shared by the pipelines and the bind groups.
#[derive(Resource, Debug, Clone)]
pub(crate) struct PlantLayouts {
    /// Group 0 of the compute passes: everything shared by the views.
    pub shared: BindGroupLayoutDescriptor,
    /// Group 1 of `cull` and `generate`: the view's buffers they fill.
    pub generate_view: BindGroupLayoutDescriptor,
    /// Group 1 of `size_dispatch` and `write_draw_args`: the counters and the
    /// draw arguments made from them.
    pub args_view: BindGroupLayoutDescriptor,
    /// Group 1 of the trample passes: the trample cells and interactors.
    pub trample_view: BindGroupLayoutDescriptor,
    /// Group 2 of `size_dispatch`: the view's indirect dispatch arguments.
    pub dispatch: BindGroupLayoutDescriptor,
    /// Group 2 of every grass draw: one view's instances.
    pub draw: BindGroupLayoutDescriptor,
    /// Group 0 of the shadow pass: the light view's uniform.
    pub shadow_view: BindGroupLayoutDescriptor,
    /// Group 1 of the shadow pass, empty so the grass group stays at 2.
    pub empty: BindGroupLayoutDescriptor,
}

impl PlantLayouts {
    pub(crate) fn new() -> Self {
        let read = || storage_buffer_read_only_sized(false, None);
        let read_write = || storage_buffer_sized(false, None);
        let shared = BindGroupLayoutDescriptor::new(
            "plant_shared",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::COMPUTE,
                (
                    uniform_buffer::<FrameUniform>(false),
                    read(),
                    read(),
                    // The scene: masks, heightmaps, then placed crowns.
                    read(),
                    read(),
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                    uniform_buffer::<ShapeTable>(false),
                    read(),
                    // The tuft table.
                    read(),
                    uniform_buffer::<WindUniform>(false),
                ),
            ),
        );
        // A view's compute buffers, split by the passes that use them: each
        // storage buffer in a pipeline's layout counts against the device's
        // limit per shader stage, used by the entry point or not. The binding
        // numbers match `generate.wesl` and `trample.wesl`: 0 = view uniform,
        // 1 = visible slices, 2 = bucket table, 3 = instances, 4 = draw arguments,
        // 5 = trample cells, 6 = interactors.
        let view = || (0, uniform_buffer::<ViewUniformData>(false));
        let generate_view = BindGroupLayoutDescriptor::new(
            "plant_generate_view",
            &BindGroupLayoutEntries::with_indices(
                ShaderStages::COMPUTE,
                (
                    view(),
                    (1, read_write()),
                    (2, read_write()),
                    (3, read_write()),
                    (5, read_write()),
                ),
            ),
        );
        let args_view = BindGroupLayoutDescriptor::new(
            "plant_args_view",
            &BindGroupLayoutEntries::with_indices(
                ShaderStages::COMPUTE,
                (view(), (2, read_write()), (4, read_write())),
            ),
        );
        let trample_view = BindGroupLayoutDescriptor::new(
            "plant_trample_view",
            &BindGroupLayoutEntries::with_indices(
                ShaderStages::COMPUTE,
                (view(), (5, read_write()), (6, read_write())),
            ),
        );
        let dispatch = BindGroupLayoutDescriptor::new(
            "plant_dispatch",
            &BindGroupLayoutEntries::single(ShaderStages::COMPUTE, read_write()),
        );
        let draw = BindGroupLayoutDescriptor::new(
            "plant_draw",
            // Vertex only, but for the view: the blade's look is worked out
            // per vertex, and the fragment shaders read only the view. A
            // fragment-stage storage buffer would add to Bevy's own there.
            &BindGroupLayoutEntries::sequential(
                ShaderStages::VERTEX,
                (
                    uniform_buffer::<FrameUniform>(false),
                    uniform_buffer::<ViewUniformData>(false)
                        .visibility(ShaderStages::VERTEX_FRAGMENT),
                    read(),
                    read(),
                    // The noise the colour patches come from.
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                    uniform_buffer::<WindUniform>(false),
                    // Lets the vertex shader locate each bucket in the instance buffer.
                    read(),
                ),
            ),
        );
        let shadow_view = BindGroupLayoutDescriptor::new(
            "plant_shadow_view",
            &BindGroupLayoutEntries::single(
                ShaderStages::VERTEX,
                uniform_buffer::<ViewUniform>(true),
            ),
        );
        let empty = BindGroupLayoutDescriptor::new("plant_empty", &[]);
        Self {
            shared,
            generate_view,
            args_view,
            trample_view,
            dispatch,
            draw,
            shadow_view,
            empty,
        }
    }

    /// The layouts of the compute pipeline for `pass`. `run_generate` binds
    /// the view group that matches.
    pub(crate) fn compute(&self, pass: ComputePass) -> Vec<BindGroupLayoutDescriptor> {
        let view = match pass {
            ComputePass::TrampleDecay | ComputePass::TrampleStamp => &self.trample_view,
            ComputePass::PlanBuckets | ComputePass::SizeDispatch | ComputePass::WriteDrawArgs => {
                &self.args_view
            }
            ComputePass::Cull | ComputePass::Generate => &self.generate_view,
        };
        let mut layout = vec![self.shared.clone(), view.clone()];
        if pass == ComputePass::SizeDispatch {
            layout.push(self.dispatch.clone());
        }
        layout
    }
}

/// The shared GPU buffers.
#[derive(Resource)]
pub(crate) struct PlantShared {
    pub frame: UniformBuffer<FrameUniform>,
    pub wind: UniformBuffer<WindUniform>,
    pub fields: StorageBuffer<Vec<FieldGpu>>,
    chunks: StorageBuffer<Vec<ChunkGpu>>,
    /// Every mask, then every heightmap as `f32` bits, then placed roots, and
    /// last the copies that `filling` sorts: one storage binding for all, so
    /// `generate` stays within 10 storage buffers.
    pub scene: Buffer,
    /// Copies in GPU buffers that are still to be sorted into `scene`.
    pub filling: Filling,
    tile: Buffer,
    clumps: Buffer,
    tufts: Buffer,
    shapes: UniformBuffer<ShapeTable>,
    /// Shared index buffer containing every mesh class and detail level consecutively.
    pub indices: Buffer,
    /// Blade row counts used to build `indices`, cached to detect mesh changes.
    blade_rows: [u32; 3],
    shape_classes: Arc<Vec<ShapeClass>>,
    pub gust_view: TextureView,
    pub gust_sampler: Sampler,
    uploaded_version: u64,
    uploaded_structure: u64,
    /// Words in the mask buffer, which edits may write into.
    mask_words: usize,
    /// Chunks in the table; zero means no grass anywhere.
    pub chunk_count: u32,
}

impl PlantShared {
    /// Number of branched classes in the index buffer and available for drawing.
    pub(crate) fn branched_classes(&self) -> usize {
        self.shape_classes.len().min(MAX_BRANCHED_CLASSES)
    }
}

/// Bind groups shared by every view, rebuilt when their buffers might move.
#[derive(Resource, Default)]
pub(crate) struct PlantSharedBindGroups {
    pub compute: Option<BindGroup>,
    pub shadow_view: Option<BindGroup>,
    pub empty: Option<BindGroup>,
}

/// Creates every shared resource once the render device exists.
pub(crate) fn init_shared(
    mut commands: Commands,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    let rows = PlantSettings::HIGH.blade_rows;
    let (indices, table) = plant_indices(&device, rows, &[]);
    let mut shapes = UniformBuffer::from(table);
    shapes.write_buffer(&device, &queue);

    let tables = procgena_plant::tables::Tables::new(device.wgpu_device(), &queue);
    let tile = Buffer::from(tables.tile);
    let clumps = Buffer::from(tables.clumps);
    let tufts = Buffer::from(tables.tufts);
    let gust_view = TextureView::from(tables.gust);
    let gust_sampler = device.create_sampler(&SamplerDescriptor {
        label: Some("plant_gust_sampler"),
        address_mode_u: AddressMode::Repeat,
        address_mode_v: AddressMode::Repeat,
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        ..Default::default()
    });

    let mut shared = PlantShared {
        frame: UniformBuffer::default(),
        wind: UniformBuffer::default(),
        fields: StorageBuffer::default(),
        chunks: StorageBuffer::default(),
        scene: scene_buffer(&device, 1),
        filling: Filling::default(),
        tile,
        clumps,
        tufts,
        shapes,
        indices,
        blade_rows: rows,
        shape_classes: Arc::default(),
        gust_view,
        gust_sampler,
        uploaded_version: u64::MAX,
        uploaded_structure: u64::MAX,
        mask_words: 0,
        chunk_count: 0,
    };
    upload_tables(&mut shared, &FieldTables::default(), None, &device, &queue);
    commands.insert_resource(PlantLayouts::new());
    commands.insert_resource(shared);
}

/// A scene buffer with room for `words`, or for one that nothing indexes, as
/// storage bindings may not be empty.
fn scene_buffer(device: &RenderDevice, words: u64) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some("plant_scene"),
        size: words.max(1) * 4,
        // Tests read it back.
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST | BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}

/// Storage bindings may not be empty, so an empty table uploads one default
/// element that nothing ever indexes.
fn non_empty<T: Clone + Default>(items: &Arc<Vec<T>>) -> Vec<T> {
    if items.is_empty() {
        vec![T::default()]
    } else {
        items.as_ref().clone()
    }
}

fn upload_tables(
    shared: &mut PlantShared,
    tables: &FieldTables,
    compute: Option<&Compute>,
    device: &RenderDevice,
    queue: &RenderQueue,
) {
    shared.uploaded_version = tables.version;
    // The heightmaps follow the masks in the scene buffer, so on the GPU a
    // heightmap's offset counts the mask words before it too.
    let mask_words = tables.masks.len() as u32;
    let mut fields = non_empty(&tables.fields);
    for field in &mut fields {
        if field.placement.w != NO_MAP {
            field.placement.w += mask_words;
        }
    }
    shared.fields.set(fields);
    shared.fields.write_buffer(device, queue);
    // Showing or hiding a field changes its entries only; the chunks and the
    // images, most of the bytes, stay where they are.
    if shared.uploaded_structure == tables.structure_version {
        return;
    }
    shared.uploaded_structure = tables.structure_version;
    // A binding or a dispatch larger than the device allows is a validation
    // error that stops Bevy's renderer, so a scene that does not fit draws no
    // grass.
    let limits = device.limits();
    let limit = limits.max_storage_buffer_binding_size;
    let too_large = platform::scene_too_large(
        tables.masks.len(),
        tables.heights.len() + tables.roots.len() + tables.placed_words as usize,
        limit,
    );
    if let Some(bytes) = too_large {
        warn!(
            "procgena_plant: the masks, heights and placed roots of every PlantCover take {bytes} \
             bytes together, and a storage binding on this GPU holds {limit}; no grass is \
             drawn. Use fewer or smaller masks and heightmaps."
        );
    }
    let workgroups = limits.max_compute_workgroups_per_dimension;
    let too_many = platform::too_many_chunks(tables.chunks.len(), workgroups);
    if let Some(most) = too_many {
        warn!(
            "procgena_plant: every PlantCover together has {} chunks of 16 m, and this GPU can \
             handle {most}; no grass is drawn. Use fewer or smaller covers.",
            tables.chunks.len()
        );
    }
    if too_large.is_some() || too_many.is_some() {
        shared.chunk_count = 0;
        shared.mask_words = 0;
        shared.scene = scene_buffer(device, 1);
        shared.filling.set(&[], (0, 0), compute, device, queue);
        return;
    }
    shared.chunk_count = tables.chunks.len() as u32;
    let offset = tables.masks.len() + tables.heights.len();
    let mut chunks = non_empty(&tables.chunks);
    for chunk in &mut chunks {
        if chunk.ids.w != 0 {
            chunk.ids.w += offset as u32;
        }
    }
    shared.chunks.set(chunks);
    shared.chunks.write_buffer(device, queue);
    shared.mask_words = tables.masks.len();
    let mut scene = Vec::with_capacity(offset + tables.roots.len());
    scene.extend_from_slice(&tables.masks);
    scene.extend(tables.heights.iter().map(|height| height.to_bits()));
    scene.extend_from_slice(&tables.roots);
    // The copies in GPU buffers go after the rest, and are sorted there on the
    // GPU. Their headers, among the roots, count none until then.
    let words = scene.len() as u64 + u64::from(tables.placed_words);
    if shared.scene.size() < words * 4 {
        shared.scene = scene_buffer(device, words);
    }
    queue.write_buffer(&shared.scene, 0, bytemuck::cast_slice(&scene));
    let offsets = (offset as u32, scene.len() as u32);
    shared
        .filling
        .set(&tables.fills, offsets, compute, device, queue);
}

/// Writes the rows edits changed into the masks at the start of the scene
/// buffer, after the tables, so they win over masks the tables still hold from
/// before the edit.
fn write_mask_patches(shared: &PlantShared, patches: &PatchList, queue: &RenderQueue) {
    let mut words = patches.words.as_slice();
    for &(at, len) in &patches.runs {
        let (run, rest) = words.split_at(len as usize);
        words = rest;
        // The main world sends runs only for masks in these tables, so this
        // never fails; it keeps a bad run from being a GPU validation error.
        if (at + len) as usize <= shared.mask_words {
            let words = bytemuck::cast_slice(run);
            queue.write_buffer(&shared.scene, u64::from(at) * 4, words);
        }
    }
}

/// Builds the shared mesh index buffer and the ranges used to draw it.
///
/// Class 0 contains unbranched blades, using `rows` for each detail level.
/// Branched classes follow, then their separate near-detail shadow geometry.
fn plant_indices(
    device: &RenderDevice,
    rows: [u32; 3],
    classes: &[ShapeClass],
) -> (Buffer, ShapeTable) {
    let mut index_data: Vec<u32> = Vec::new();
    let mut index_count = [0; MAX_BUCKETS];
    let mut first_index = [0; MAX_BUCKETS];
    let mut add = |range: usize, indices: Vec<u32>| {
        first_index[range] = index_data.len() as u32;
        index_count[range] = indices.len() as u32;
        index_data.extend(indices);
    };
    for (lod, rows) in rows.iter().enumerate() {
        add(lod, shader_model::lod_indices(*rows));
    }
    let classes = &classes[..classes.len().min(MAX_BRANCHED_CLASSES)];
    for (at, class) in classes.iter().enumerate() {
        for lod in 0..3 {
            add(3 * (at + 1) + lod, class.indices(lod));
        }
    }

    // Store separate shadow ranges so near-detail plants can cast shadows
    // with one triangle per leaf while retaining every branch.
    let mut shadow_index_count = [0; SHAPE_CLASSES];
    let mut shadow_first_index = [0; SHAPE_CLASSES];
    for (at, class) in classes.iter().enumerate() {
        let indices = class.shadow_indices();
        shadow_first_index[at + 1] = index_data.len() as u32;
        shadow_index_count[at + 1] = indices.len() as u32;
        index_data.extend(indices);
    }
    let indices = device.create_buffer_with_data(&BufferInitDescriptor {
        label: Some("plant_indices"),
        contents: bytemuck::cast_slice(&index_data),
        usage: BufferUsages::INDEX,
    });
    (
        indices,
        ShapeTable {
            index_count: bucket_words(&index_count),
            first_index: bucket_words(&first_index),
            shadow_index_count: class_words(&shadow_index_count),
            shadow_first_index: class_words(&shadow_first_index),
        },
    )
}

/// Uploads rebuilt tables and this frame's uniform.
pub(crate) fn prepare_shared(
    mut shared: ResMut<PlantShared>,
    extracted: Res<ExtractedPlants>,
    compute: Option<Res<RenderCompute>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    shared.filling.read_ground();
    if extracted.tables.version != shared.uploaded_version {
        let compute = compute.as_ref().map(|compute| -> &Compute { compute });
        upload_tables(&mut shared, &extracted.tables, compute, &device, &queue);
    }
    write_mask_patches(&shared, &extracted.mask_patches, &queue);
    // Rebuild meshes only when blade row counts or the active branched classes change.
    let classes = &extracted.tables.shape_classes;
    if extracted.settings.blade_rows != shared.blade_rows || **classes != *shared.shape_classes {
        let (indices, table) = plant_indices(&device, extracted.settings.blade_rows, classes);
        shared.indices = indices;
        shared.blade_rows = extracted.settings.blade_rows;
        shared.shape_classes = classes.clone();
        shared.shapes.set(table);
        shared.shapes.write_buffer(&device, &queue);
    }
    shared.frame.set(extracted.frame);
    shared.frame.write_buffer(&device, &queue);
    shared.wind.set(extracted.wind);
    shared.wind.write_buffer(&device, &queue);
}

/// Rebuilds the shared bind groups. Cheap, and a write can reallocate the
/// uniform and storage buffers, so this runs every frame.
pub(crate) fn prepare_shared_bind_groups(
    mut groups: ResMut<PlantSharedBindGroups>,
    shared: Res<PlantShared>,
    layouts: Res<PlantLayouts>,
    pipeline_cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    view_uniforms: Res<ViewUniforms>,
) {
    let bindings = (
        shared.frame.binding(),
        shared.fields.binding(),
        shared.chunks.binding(),
        shared.shapes.binding(),
        shared.wind.binding(),
    );
    if let (Some(frame), Some(fields), Some(chunks), Some(shapes), Some(wind)) = bindings {
        groups.compute = Some(device.create_bind_group(
            "plant_shared",
            &pipeline_cache.get_bind_group_layout(&layouts.shared),
            &BindGroupEntries::sequential((
                frame,
                fields,
                chunks,
                shared.scene.as_entire_binding(),
                shared.tile.as_entire_binding(),
                &shared.gust_view,
                &shared.gust_sampler,
                shapes,
                shared.clumps.as_entire_binding(),
                shared.tufts.as_entire_binding(),
                wind,
            )),
        ));
    }
    if groups.empty.is_none() {
        groups.empty = Some(device.create_bind_group(
            "plant_empty",
            &pipeline_cache.get_bind_group_layout(&layouts.empty),
            &[],
        ));
    }
    groups.shadow_view = view_uniforms.uniforms.binding().map(|view| {
        device.create_bind_group(
            "plant_shadow_view",
            &pipeline_cache.get_bind_group_layout(&layouts.shadow_view),
            &BindGroupEntries::single(view),
        )
    });
}
