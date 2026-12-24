mod voxel_pass;
use super::{
    atlas::{self, Atlas},
    biome::Survey,
    terrain, voxels,
};
use bevy::math::Vec3;
use glam::Vec3Swizzles;
use procgena_gpu::{GpuMesh, Placement, Sprigs, Vertex};
use voxel_pass::Packets;
use wgpu::{util::DeviceExt, *};

// Fade in card shadows once the specimen diagonal covers this many
// screen pixels. Small cover still draws in the colour and pick passes.
pub(super) const SHADOW_PIXELS: f32 = 10.;
const LIGHT_HALF: f32 = 0.91;
const SHADOW_SIZE: u32 = 1536;
pub const FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;
pub(super) const DEPTH: TextureFormat = TextureFormat::Depth32Float;
/// The one-pixel target that reads back the clicked point on a flat floor.
const FLOOR_PICK: TextureFormat = TextureFormat::Rgba32Float;
/// The stage's shader for meshes.
pub(super) const STAGE_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/stage.wgsl"));
/// The stage's shader for impostors.
pub(super) const IMPOSTORS_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/impostors.wgsl"));
/// The stage's shader for a Biome's ground.
pub(super) const BIOME_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/biome.wgsl"));

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AssetLod {
    Direct,
    #[default]
    Reduced,
    Voxlets,
}

#[derive(Clone, Copy, PartialEq)]
pub struct View {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub pan: [f32; 2],
    pub sun: f32,
    pub power: f32,
    pub mode: usize,
    pub focus: u32,
    pub isolate: bool,
    pub paper: bool,
    pub grid: bool,
    pub landforms: bool,
    pub coverage: bool,
    /// Whether to colour the ground by the Biome supplying its cover.
    pub biomes: bool,
    /// Detail policy for placed specimens. Dense cover has its own path.
    pub asset_lod: AssetLod,
    /// Whether to draw a 1.75 m person silhouette on the ground for scale.
    pub figure: bool,
    /// Where the silhouette stands: ground X and Z in metres, in the same
    /// frame as the specimen or scene. `None` stands it beside the
    /// specimen or Ecotope, on the camera's right, or in a Biome on the
    /// ground at the centre of the view.
    pub figure_at: Option<[f32; 2]>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            yaw: 0.48,
            pitch: 0.32,
            zoom: 1.,
            pan: [0., 0.],
            sun: -0.49,
            power: 1.18,
            mode: 0,
            focus: 0,
            isolate: false,
            paper: false,
            grid: true,
            landforms: false,
            coverage: false,
            biomes: false,
            asset_lod: AssetLod::default(),
            figure: false,
            figure_at: None,
        }
    }
}

impl View {
    /// Whether the view shows a map with vegetation hidden.
    pub fn is_mapped(&self) -> bool {
        self.landforms || self.coverage || self.biomes
    }
}

fn direction(yaw: f32, pitch: f32) -> Vec3 {
    Vec3::new(
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        yaw.cos() * pitch.cos(),
    )
}

// Keep the layout in sync with Camera in shaders/camera.wesl. The matrices and
// lighting are common to every batch in a draw.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Camera {
    view: [[f32; 4]; 4],
    inverse_view: [[f32; 4]; 4],
    light: [[f32; 4]; 4],
    eye: [f32; 4],
    sun: [f32; 4],
    settings: [f32; 4],
    selection: [f32; 4],
    pattern_colour: [f32; 4],
    pattern: [f32; 4],
    surface: [f32; 4],
    stem: [f32; 4],
    entry: [f32; 4],
    lod: [f32; 4],
    tile: [f32; 4],
    figure: [f32; 4],
}

impl Camera {
    fn material(&mut self, m: &procgena_gpu::Materials) {
        self.selection[0] = m.cutoff;
        self.pattern_colour = m.pattern_colour;
        self.pattern = m.pattern;
        self.surface = [
            m.projection[0],
            m.projection[1],
            m.roughness.unwrap_or(0.7),
            m.metallic,
        ];
        self.stem = [
            m.stem_average[0],
            m.stem_average[1],
            m.stem_average[2],
            m.translucency,
        ];
    }
}

impl View {
    pub fn fit(&mut self) {
        self.zoom = 1.;
        self.pan = [0., 0.];
    }

    pub fn axes(self) -> [Vec3; 3] {
        let eye = direction(self.yaw, self.pitch);
        let right = Vec3::Y.cross(eye).normalize();
        [right, eye.cross(right), eye]
    }

    pub fn centre_on(&mut self, point: Vec3) {
        let [right, up, _] = self.axes();
        let scale = self.zoom / 0.72;
        self.pan = [-point.dot(right) * scale, point.dot(up) * scale];
    }

    pub fn zoom_at(&mut self, factor: f32, cursor: [f32; 2]) {
        let zoom = (self.zoom * factor).clamp(0.25, 2048.);
        for (offset, anchor) in self.pan.iter_mut().zip(cursor) {
            *offset = anchor + (*offset - anchor) * (zoom / self.zoom);
        }
        self.zoom = zoom;
    }

    fn uniform(self, [w, h]: [u32; 2], at: [f32; 2], frame: Frame<'_>) -> Camera {
        let (w, h) = (w as f32, h as f32);
        let eye = direction(self.yaw, self.pitch);
        let sun = direction(self.sun, 0.87);
        let half = 0.72 / self.zoom;
        let x = half * w / w.min(h);
        let y = half * h / w.min(h);
        let dx = self.pan[0] * half;
        let dy = self.pan[1] * half;
        let view = glam::camera::rh::proj::directx::orthographic(
            -x - dx,
            x - dx,
            -y + dy,
            y + dy,
            0.1,
            6.,
        ) * glam::camera::rh::view::look_at_mat4(eye * 3., Vec3::ZERO, Vec3::Y);
        let light = glam::camera::rh::proj::directx::orthographic(
            -LIGHT_HALF,
            LIGHT_HALF,
            -LIGHT_HALF,
            LIGHT_HALF,
            0.1,
            6.,
        ) * glam::camera::rh::view::look_at_mat4(sun * 3., Vec3::ZERO, Vec3::Y);
        // Fit the shadow map to the sampled terrain so the depth bias and
        // texel size shrink with the visible area without moving the eye.
        let light = if let Frame::Biome { centre, scale, .. } = frame {
            light
                * glam::Mat4::from_scale(Vec3::splat(scale.recip()))
                * glam::Mat4::from_translation(-centre)
        } else {
            light
        };
        Camera {
            view: view.to_cols_array_2d(),
            inverse_view: view.inverse().to_cols_array_2d(),
            light: light.to_cols_array_2d(),
            eye: eye.extend(f32::from(self.paper)).to_array(),
            sun: sun.extend(self.power).to_array(),
            settings: [w, h, self.mode as f32, f32::from(self.grid)],
            selection: [
                0.,
                self.focus as f32 * if self.isolate { -1. } else { 1. },
                at[0] * 2. - 1.,
                1. - at[1] * 2.,
            ],
            figure: match (self.figure, self.figure_at) {
                (false, _) => [0.; 4],
                (true, Some([x, z])) => [x, 0., z, 1.],
                (true, None) => [0., 0., 0., 2.],
            },
            ..bytemuck::Zeroable::zeroed()
        }
    }
}

#[derive(Clone, Copy)]
pub struct Ground<'a> {
    pub terrain: &'a terrain::Scene,
    pub survey: &'a Survey,
    pub paint: &'a TextureView,
    pub canopy: Option<&'a atlas::Canopy>,
    /// Whether to draw the borders between regions.
    pub borders: bool,
    pub pick_id: u32,
}

#[derive(Clone, Copy)]
pub enum Frame<'a> {
    Specimen,
    Ecotope,
    Biome {
        span: f32,
        centre: Vec3,
        scale: f32,
        ground: Option<Ground<'a>>,
    },
}

/// Reads part of a buffer back once the submitted work is done.
#[cfg(test)]
fn read_words(
    device: &Device,
    queue: &Queue,
    buffer: &Buffer,
    bytes: std::ops::Range<u64>,
) -> Vec<u32> {
    let staging = device.create_buffer(&BufferDescriptor {
        label: None,
        size: bytes.end - bytes.start,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(buffer, bytes.start, &staging, 0, staging.size());
    queue.submit([encoder.finish()]);
    staging.map_async(MapMode::Read, .., |r| r.unwrap());
    device.poll(PollType::wait_indefinitely()).unwrap();
    let view = staging.get_mapped_range(..).unwrap();
    bytemuck::pod_collect_to_vec(&view)
}

/// A batch owns a handle to part of a buffer of transforms. A transform whose
/// last element is 0 isn't drawn.
#[derive(Clone)]
pub struct Transforms {
    buffer: Buffer,
    bytes: std::ops::Range<u64>,
    /// Whether the transforms stay the same from one frame to the next.
    resident: bool,
    /// The indirect draw that holds how many of them to draw, and its offset
    /// in bytes. `None` draws them all.
    draw: Option<(Buffer, u64)>,
}

impl Transforms {
    pub const STRIDE: u64 = size_of::<[f32; 16]>() as u64;

    /// Transforms that hold for one frame.
    pub fn range(buffer: &Buffer, bytes: std::ops::Range<u64>) -> Self {
        debug_assert!(bytes.start <= bytes.end && bytes.end <= buffer.size());
        debug_assert!(
            bytes.start.is_multiple_of(Self::STRIDE) && bytes.end.is_multiple_of(Self::STRIDE)
        );
        Self {
            buffer: buffer.clone(),
            bytes,
            resident: false,
            draw: None,
        }
    }

    /// Transforms that never change once the GPU has written them.
    pub fn resident(buffer: &Buffer, bytes: std::ops::Range<u64>) -> Self {
        Self {
            resident: true,
            ..Self::range(buffer, bytes)
        }
    }

    /// Transforms that hold for one frame, for a mesh. The GPU writes how
    /// many of the first ones to draw, and the mesh's vertices, in the
    /// indirect draw `offset` bytes into `draws`.
    pub fn counted(
        buffer: &Buffer,
        bytes: std::ops::Range<u64>,
        draws: &Buffer,
        offset: u64,
    ) -> Self {
        Self {
            draw: Some((draws.clone(), offset)),
            ..Self::range(buffer, bytes)
        }
    }

    /// The number of transforms, which is the most that can be drawn.
    pub fn count(&self) -> u32 {
        ((self.bytes.end - self.bytes.start) / Self::STRIDE) as u32
    }

    /// How many transforms are drawn. Submit the commands that write them
    /// first.
    #[cfg(test)]
    pub fn drawn(&self, device: &Device, queue: &Queue) -> u32 {
        match self.live_draw(device, queue) {
            Some([0, _]) => 0,
            Some([_, instances]) => instances,
            None if !self.buffer.usage().contains(BufferUsages::COPY_SRC) => self.count(),
            None => self.read(device, queue).len() as u32,
        }
    }

    /// The transforms that are drawn, read back from the GPU. Submit the
    /// commands that write them first.
    #[cfg(test)]
    pub fn read(&self, device: &Device, queue: &Queue) -> Vec<[f32; 16]> {
        let words = read_words(device, queue, &self.buffer, self.bytes.clone());
        let rows = words.as_chunks::<16>().0.iter();
        let mut rows: Vec<_> = rows.map(|m| m.map(f32::from_bits)).collect();
        match self.live_draw(device, queue) {
            Some([vertices, instances]) => {
                rows.truncate(if vertices == 0 { 0 } else { instances as usize });
                assert!(rows.iter().all(|m| m[15] != 0.), "a hidden copy is drawn");
            }
            None => rows.retain(|m| m[15] != 0.),
        }
        rows
    }

    /// How many vertices and instances the GPU chose to draw, or `None` if
    /// it draws every transform. Submit the commands that choose first.
    #[cfg(test)]
    pub fn live_draw(&self, device: &Device, queue: &Queue) -> Option<[u32; 2]> {
        let (draws, offset) = self.draw.as_ref()?;
        let words = read_words(device, queue, draws, *offset..*offset + 16);
        Some([words[0], words[1]])
    }

    fn slice_from(&self, first: u32) -> BufferSlice<'_> {
        self.buffer
            .slice(self.bytes.start + u64::from(first) * Self::STRIDE..self.bytes.end)
    }
}

impl From<Buffer> for Transforms {
    fn from(buffer: Buffer) -> Self {
        Self::resident(&buffer, 0..buffer.size())
    }
}

#[derive(Clone, Copy)]
pub enum Draw<'a> {
    Mesh,
    Card(&'a Atlas),
    Voxlets(&'a voxels::Field),
}

impl<'a> Draw<'a> {
    fn card(self) -> Option<&'a Atlas> {
        match self {
            Self::Card(atlas) => Some(atlas),
            _ => None,
        }
    }
}

pub struct Batch<'a> {
    /// One-based scene label, shared by all draws of a group. Zero
    /// leaves single-specimen part picking to the vertex shader.
    pub pick_id: u32,
    pub cast_shadow: bool,
    pub mesh: &'a GpuMesh,
    pub draw: Draw<'a>,
    pub transforms: Transforms,
}

#[derive(PartialEq)]
struct SunKey {
    light: [[f32; 4]; 4],
    span: f32,
    scale: f32,
    texels: f32,
    casters: Vec<Caster>,
}

/// A specimen's voxels and bounds, and the transforms of its copies.
type Caster = (Buffer, Buffer, Buffer, std::ops::Range<u64>);

impl Batch<'_> {
    /// Returns the sprigs for a mesh draw. When the GPU determines the tree count,
    /// use [`without_sprigs`](super::without_sprigs) before generating the mesh.
    fn sprigs(&self) -> Option<&Sprigs> {
        let sprigs = self.mesh.sprigs.as_ref();
        debug_assert!(sprigs.is_none() || self.transforms.draw.is_none());
        sprigs.filter(|_| matches!(self.draw, Draw::Mesh))
    }
    fn is_resident_caster(&self) -> bool {
        self.cast_shadow && matches!(self.draw, Draw::Voxlets(_)) && self.transforms.resident
    }
    fn resident_caster(&self) -> Option<Caster> {
        let Draw::Voxlets(field) = self.draw else {
            return None;
        };
        let t = &self.transforms;
        let bounds = &self.mesh.bounds;
        self.is_resident_caster().then(|| {
            (
                field.0.clone(),
                bounds.clone(),
                t.buffer.clone(),
                t.bytes.clone(),
            )
        })
    }
}

pub struct Stage {
    ground: [GroundPass; 3],
    identity: Buffer,
    baker: RenderPipeline,
    voxels: voxels::Baker,
    solids: std::sync::OnceLock<std::sync::Arc<super::ecotope::solids::Kernels>>,
    volume: RenderPipeline,
    packets: Packets,
    cast_volume: RenderPipeline,
    select_volume: RenderPipeline,
    composite: RenderPipeline,
    views: Buffer,
    downsample: RenderPipeline,
    cards: RenderPipeline,
    select_card: RenderPipeline,
    empty_bounds: Buffer,
    cast: RenderPipeline,
    cast_card: RenderPipeline,
    pick: RenderPipeline,
    pub(super) maps: super::maps::Maps,
    repeat: Sampler,
    floor: RenderPipeline,
    floor_pick: RenderPipeline,
    figure: RenderPipeline,
    shade: RenderPipeline,
    sprigs: SprigPipelines,
    shadow: TextureView,
    shadow_cache: Option<(SunKey, TextureView)>,
    #[cfg(test)]
    pub(super) shadow_rate: Option<f32>,
    sampler: Sampler,
}

/// Pipelines for casting sprig shadows, shading the leaves and twigs, and picking them.
struct SprigPipelines {
    cast: RenderPipeline,
    shade: RenderPipeline,
    pick: RenderPipeline,
}

/// Resources bound for each pass that draws this batch's sprigs.
struct SprigGroups {
    cast: Option<BindGroup>,
    shade: BindGroup,
    pick: Option<BindGroup>,
}

/// Size-dependent attachments are shared between draws of the same size.
pub struct Target {
    pub size: [u32; 2],
    pub(super) depth: TextureView,
    pub(super) colour: TextureView,
}

pub(super) fn attachment(
    device: &Device,
    [width, height]: [u32; 2],
    format: TextureFormat,
    sample_count: u32,
) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some("Studio attachment"),
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            format,
            mip_level_count: 1,
            sample_count,
            dimension: TextureDimension::D2,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn shadow_map(device: &Device, copy: TextureUsages) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some("Studio shadow depth"),
            size: Extent3d {
                width: SHADOW_SIZE,
                height: SHADOW_SIZE,
                depth_or_array_layers: 1,
            },
            format: DEPTH,
            dimension: TextureDimension::D2,
            mip_level_count: 1,
            sample_count: 1,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | copy,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

impl Target {
    pub fn new(device: &Device, size: [u32; 2]) -> Self {
        Self {
            size,
            depth: attachment(device, size, DEPTH, 4),
            colour: attachment(device, size, FORMAT, 4),
        }
    }
}

impl Stage {
    pub fn new(device: &Device) -> Self {
        let module = |label, wgsl: &'static str| {
            device.create_shader_module(ShaderModuleDescriptor {
                label: Some(label),
                source: ShaderSource::Wgsl(wgsl.into()),
            })
        };
        let meshes = module("Studio meshes", STAGE_WGSL);
        let impostors = module("Studio impostors", IMPOSTORS_WGSL);
        let volumes = module("Studio Voxlets", voxels::DRAW);
        let ground_module = module("Studio Biome ground", BIOME_WGSL);
        let buffers = [
            Some(VertexBufferLayout {
                array_stride: size_of::<Vertex>() as u64,
                step_mode: VertexStepMode::Vertex,
                attributes: &[
                    VertexAttribute {
                        format: VertexFormat::Float32x3,
                        offset: 0,
                        shader_location: 0,
                    },
                    VertexAttribute {
                        format: VertexFormat::Uint32,
                        offset: 12,
                        shader_location: 1,
                    },
                    VertexAttribute {
                        format: VertexFormat::Float32x3,
                        offset: 16,
                        shader_location: 2,
                    },
                    VertexAttribute {
                        format: VertexFormat::Float32x3,
                        offset: 32,
                        shader_location: 3,
                    },
                    VertexAttribute {
                        format: VertexFormat::Uint32,
                        offset: 44,
                        shader_location: 4,
                    },
                    VertexAttribute {
                        format: VertexFormat::Float32x2,
                        offset: 48,
                        shader_location: 5,
                    },
                    VertexAttribute {
                        format: VertexFormat::Uint32,
                        offset: 28,
                        shader_location: 6,
                    },
                    VertexAttribute {
                        format: VertexFormat::Uint32x2,
                        offset: 56,
                        shader_location: 11,
                    },
                ],
            }),
            Some(VertexBufferLayout {
                array_stride: 64,
                step_mode: VertexStepMode::Instance,
                attributes: &vertex_attr_array![7=>Float32x4,8=>Float32x4,9=>Float32x4,10=>Float32x4],
            }),
        ];
        // Each placement draws another sprig on the same tree. A zero stride keeps
        // the tree's position, orientation and scale fixed across those placements.
        let sprig_buffers = [
            buffers[0].clone(),
            buffers[1].clone().map(|layout| VertexBufferLayout {
                array_stride: 0,
                ..layout
            }),
            Some(VertexBufferLayout {
                array_stride: size_of::<Placement>() as u64,
                step_mode: VertexStepMode::Instance,
                attributes: &vertex_attr_array![12=>Float32x4,13=>Float32x4,14=>Float32x4,15=>Uint32x3],
            }),
        ];
        let pipeline = |vertex: &str, fragment: Option<&str>| {
            let floor = vertex == "stage";
            let figure = vertex == "figure_vertex";
            let floor_pick = fragment == Some("floor_pick");
            let ground = vertex.starts_with("ground_");
            let sprig = vertex.starts_with("sprig_");
            let pick = matches!(
                vertex,
                "pick_vertex" | "sprig_pick" | "card_selection" | "vox_selection"
            ) || fragment == Some("ground_pick");
            let tile = vertex == "tile_model";
            let bake = vertex == "bake_model" || tile;
            let card = tile || matches!(vertex, "card_model" | "card_selection" | "card_cast");
            let cast = matches!(
                vertex,
                "shadow_vertex" | "sprig_shadow" | "card_cast" | "vox_cast"
            ) || fragment == Some("ground_mask");
            let volume = vertex.starts_with("vox_");
            let module = if volume {
                &volumes
            } else if ground {
                &ground_module
            } else if bake || card {
                &impostors
            } else {
                &meshes
            };
            let pair = [Some(FORMAT.into()), Some(atlas::DETAIL.into())];
            let targets = [Some(
                if pick {
                    TextureFormat::R32Uint
                } else if floor_pick {
                    FLOOR_PICK
                } else {
                    FORMAT
                }
                .into(),
            )];
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(vertex),
                layout: None,
                vertex: VertexState {
                    module,
                    entry_point: Some(vertex),
                    buffers: if floor || ground || figure {
                        &[]
                    } else if card || volume {
                        &buffers[1..]
                    } else if sprig {
                        &sprig_buffers
                    } else {
                        &buffers
                    },
                    compilation_options: Default::default(),
                },
                fragment: fragment.map(|name| FragmentState {
                    module,
                    entry_point: Some(name),
                    targets: if cast {
                        &[]
                    } else if bake {
                        &pair
                    } else {
                        &targets
                    },
                    compilation_options: Default::default(),
                }),
                primitive: PrimitiveState {
                    topology: if card || volume || figure {
                        PrimitiveTopology::TriangleStrip
                    } else {
                        PrimitiveTopology::TriangleList
                    },
                    ..Default::default()
                },
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(!floor),
                    depth_compare: Some(CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: MultisampleState {
                    count: if pick || cast || tile || floor_pick {
                        1
                    } else {
                        4
                    },
                    alpha_to_coverage_enabled: vertex == "card_model" || figure,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            ground: ["ground_colour", "ground_mask", "ground_pick"].map(|fragment| GroundPass {
                mesh: pipeline("ground_mesh", Some(fragment)),
                join: pipeline("ground_join", Some(fragment)),
                field: pipeline("ground_field", Some(fragment)),
            }),
            voxels: voxels::Baker::new(device, &buffers),
            packets: Packets::new(device, &volumes),
            volume: pipeline("vox_model", Some("vox_shade")),
            cast_volume: pipeline("vox_cast", Some("vox_mask")),
            select_volume: pipeline("vox_selection", Some("vox_pick")),
            composite: pipeline("tile_model", Some("tile_pixel")),
            baker: pipeline("bake_model", Some("bake_pixel")),
            cards: pipeline("card_model", Some("shade_card")),
            select_card: pipeline("card_selection", Some("pick_card")),
            downsample: atlas::downsample(device),
            views: super::ecotope::buffer(
                device,
                &(0..atlas::FRAMES.pow(2))
                    .map(|i| {
                        glam::Mat4::from_translation(Vec3::new(
                            (i % atlas::FRAMES) as f32,
                            (i / atlas::FRAMES) as f32,
                            0.,
                        ))
                        .to_cols_array()
                    })
                    .collect::<Vec<_>>(),
            ),
            identity: super::ecotope::buffer(device, &[glam::Mat4::IDENTITY.to_cols_array()]),
            empty_bounds: device.create_buffer(&BufferDescriptor {
                label: Some("Empty scene"),
                size: 32,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            }),
            solids: Default::default(),
            cast: pipeline("shadow_vertex", Some("mask")),
            cast_card: pipeline("card_cast", Some("card_mask")),
            pick: pipeline("pick_vertex", Some("id_at")),
            maps: Default::default(),
            repeat: device.create_sampler(&SamplerDescriptor {
                address_mode_u: AddressMode::Repeat,
                address_mode_v: AddressMode::Repeat,
                min_filter: FilterMode::Linear,
                mag_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::Linear,
                ..Default::default()
            }),
            floor: pipeline("stage", Some("backdrop")),
            floor_pick: pipeline("stage", Some("floor_pick")),
            figure: pipeline("figure_vertex", Some("figure_pixel")),
            shade: pipeline("model", Some("shade")),
            sprigs: SprigPipelines {
                cast: pipeline("sprig_shadow", Some("mask")),
                shade: pipeline("sprig_model", Some("shade")),
                pick: pipeline("sprig_pick", Some("id_at")),
            },
            shadow: shadow_map(device, TextureUsages::COPY_DST | TextureUsages::COPY_SRC),
            shadow_cache: None,
            #[cfg(test)]
            shadow_rate: None,
            sampler: device.create_sampler(&SamplerDescriptor {
                compare: Some(CompareFunction::LessEqual),
                min_filter: FilterMode::Linear,
                mag_filter: FilterMode::Linear,
                ..Default::default()
            }),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        queue: &Queue,
        device: &Device,
        encoder: &mut CommandEncoder,
        mesh: &GpuMesh,
        target: &Target,
        output: &TextureView,
        view: View,
        pick: Option<Pick>,
    ) {
        self.draw_batches(
            queue,
            device,
            encoder,
            &[Batch {
                cast_shadow: true,
                pick_id: 0,
                mesh,
                transforms: self.identity.clone().into(),
                draw: Draw::Mesh,
            }],
            target,
            output,
            view,
            pick,
            Frame::Specimen,
        );
    }

    /// Bake all views in one instanced draw. The indirect path
    /// issues one draw for each view, using the same GPU-generated mesh.
    pub fn bake(
        &mut self,
        queue: &Queue,
        device: &Device,
        encoder: &mut CommandEncoder,
        mesh: &GpuMesh,
    ) -> Atlas {
        // End at one texel per frame, preserving its integrated coverage.
        let atlas = Atlas::new(
            device,
            [atlas::VIEW * atlas::FRAMES; 2],
            atlas::VIEW.ilog2() + 1,
        );
        self.refresh(queue, device, encoder, mesh, &atlas);
        atlas
    }

    pub fn refresh(
        &mut self,
        queue: &Queue,
        device: &Device,
        encoder: &mut CommandEncoder,
        mesh: &GpuMesh,
        atlas: &Atlas,
    ) {
        let group = self.bake_group(queue, device, mesh, false);
        atlas.render(device, encoder, &self.downsample, 4, |pass| {
            pass.set_pipeline(&self.baker);
            pass.set_bind_group(0, &group, &[]);
            draw_mesh(
                pass,
                &Batch {
                    cast_shadow: false,
                    pick_id: 0,
                    mesh,
                    draw: Draw::Mesh,
                    transforms: self.views.clone().into(),
                },
            );
        });
    }

    fn bake_group(
        &mut self,
        queue: &Queue,
        device: &Device,
        mesh: &GpuMesh,
        volume: bool,
    ) -> BindGroup {
        let maps = &mesh.materials;
        let mut camera = View::default().uniform([atlas::VIEW; 2], [0.; 2], Frame::Specimen);
        camera.material(maps);
        let camera = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Specimen materials"),
            usage: BufferUsages::UNIFORM,
            contents: bytemuck::bytes_of(&camera),
        });
        let base = self.maps.get(device, queue, maps.surface.as_deref());
        let bark_detail = self.maps.detail(maps.surface.as_deref(), &base);
        let leaf = self.maps.get(device, queue, maps.leaf.as_deref());
        let leaf_detail = self.maps.detail(maps.leaf.as_deref(), &leaf);
        let other = self.maps.get(device, queue, maps.secondary.as_deref());
        let mut entries = vec![
            BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            },
            BindGroupEntry {
                binding: 1,
                resource: mesh.bounds.as_entire_binding(),
            },
            BindGroupEntry {
                binding: 4,
                resource: BindingResource::TextureView(&base),
            },
            BindGroupEntry {
                binding: 5,
                resource: BindingResource::TextureView(&leaf),
            },
            BindGroupEntry {
                binding: 6,
                resource: BindingResource::TextureView(&other),
            },
            BindGroupEntry {
                binding: 7,
                resource: BindingResource::Sampler(&self.repeat),
            },
            BindGroupEntry {
                binding: 8,
                resource: BindingResource::TextureView(&bark_detail),
            },
            BindGroupEntry {
                binding: 9,
                resource: BindingResource::TextureView(&leaf_detail),
            },
        ];
        let pipeline = if volume {
            entries.push(BindGroupEntry {
                binding: 10,
                resource: self.voxels.rays.as_entire_binding(),
            });
            &self.voxels.raster
        } else {
            &self.baker
        };
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("Specimen bake"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        })
    }

    pub fn voxelize(
        &mut self,
        queue: &Queue,
        device: &Device,
        encoder: &mut CommandEncoder,
        mesh: &GpuMesh,
        field: &voxels::Field,
    ) {
        let group = self.bake_group(queue, device, mesh, true);
        self.voxels.bake(device, encoder, mesh, group, field);
        // A painted specimen can change occupancy without changing handles.
        self.shadow_cache = None;
        self.packets.invalidate();
    }

    /// Render the cover layers into the same top-down coverage buffer.
    /// The depth test selects the uppermost specimen across Ecotope edges.
    pub fn composite(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        canopy: &atlas::Canopy,
        batches: &[Batch<'_>],
    ) {
        let mut camera = View::default().uniform([1, 1], [0.; 2], Frame::Specimen);
        camera.material(&Default::default());
        camera.lod[0] = canopy.grid[3];
        camera.tile = canopy.grid;
        let camera = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("World tiles"),
            usage: BufferUsages::UNIFORM,
            contents: bytemuck::bytes_of(&camera),
        });
        let layout = self.composite.get_bind_group_layout(0);
        canopy
            .atlas
            .render(device, encoder, &self.downsample, 1, |pass| {
                pass.set_pipeline(&self.composite);
                for batch in batches {
                    let Some(card) = batch.draw.card() else {
                        continue;
                    };
                    let group = device.create_bind_group(&BindGroupDescriptor {
                        label: Some("Canopy source"),
                        layout: &layout,
                        entries: &[
                            BindGroupEntry {
                                binding: 0,
                                resource: camera.as_entire_binding(),
                            },
                            BindGroupEntry {
                                binding: 1,
                                resource: batch.mesh.bounds.as_entire_binding(),
                            },
                            BindGroupEntry {
                                binding: 5,
                                resource: BindingResource::TextureView(&card.colour),
                            },
                            BindGroupEntry {
                                binding: 6,
                                resource: BindingResource::TextureView(&card.detail),
                            },
                            BindGroupEntry {
                                binding: 7,
                                resource: BindingResource::Sampler(&self.repeat),
                            },
                        ],
                    });
                    pass.set_bind_group(0, &group, &[]);
                    draw_mesh(pass, batch);
                }
            });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_batches(
        &mut self,
        queue: &Queue,
        device: &Device,
        encoder: &mut CommandEncoder,
        batches: &[Batch<'_>],
        target: &Target,
        output: &TextureView,
        view: View,
        pick: Option<Pick>,
        frame: Frame<'_>,
    ) {
        // Use each view's pixels per metre to size impostors separately
        // on screen and in the shadow map.
        let scene = match frame {
            Frame::Biome { span, scale, .. } => Some((span, scale)),
            Frame::Ecotope => Some((super::ecotope::WIDTH, 1.)),
            Frame::Specimen => None,
        };
        let (pixels, shadow_texels) = scene.map_or((0., 0.), |(span, scale)| {
            (
                target.size[0].min(target.size[1]) as f32 * view.zoom / (1.44 * span),
                self.shadow.texture().width() as f32 / (2. * LIGHT_HALF * span * scale),
            )
        });
        let ground = match frame {
            Frame::Biome { ground, .. } => ground,
            _ => None,
        };
        let canopy = ground.and_then(|g| g.canopy);
        let fraction = canopy.map_or(0., |c| c.fraction(pixels, view.pitch));
        let fallback = procgena_gpu::Materials::default();
        // The floor still needs a camera in an empty Ecotope. Bind only
        // one aligned record at a time, even when the full buffer exceeds
        // the maximum size of a uniform binding.
        let count = batches.len().max(1);
        let bytes = size_of::<Camera>() as u64;
        let stride =
            bytes.next_multiple_of(device.limits().min_uniform_buffer_offset_alignment.into());
        let cameras = device.create_buffer(&BufferDescriptor {
            label: Some("Studio cameras"),
            size: stride * (count as u64 - 1) + bytes,
            usage: BufferUsages::UNIFORM,
            mapped_at_creation: true,
        });
        let mut mapped = cameras.get_mapped_range_mut(..).unwrap();
        let mut camera = view.uniform(target.size, pick.as_ref().map_or([0.; 2], |p| p.at), frame);
        match frame {
            Frame::Specimen => {}
            Frame::Ecotope => camera.entry[3] = super::ecotope::WIDTH,
            Frame::Biome { scale, span, .. } => {
                camera.entry[1] = scale;
                camera.entry[3] = span;
                // Stand the figure on the surveyed terrain. Without a
                // click it stands at the centre of the view.
                camera.figure = match ground {
                    Some(land) if view.figure => {
                        let xz = view.figure_at.map_or_else(
                            || (land.survey.hit(view, glam::Vec2::ZERO) * span).xz(),
                            glam::Vec2::from,
                        );
                        land.survey.ground_at(xz).extend(1.).to_array()
                    }
                    _ => [0.; 4],
                };
            }
        }
        // A Biome's click lands on its terrain, found on the CPU. The flat
        // floors are found on the GPU in the pick pass below.
        let biome_click = match (frame, &pick) {
            (Frame::Biome { span, .. }, Some(pick)) => ground.map(|land| {
                let [w, h] = target.size.map(|v| v as f32);
                let screen =
                    (glam::Vec2::from(pick.at) * 2. - 1.) * glam::Vec2::new(w, h) / w.min(h);
                (land.survey.hit(view, screen) * span).xz().to_array()
            }),
            _ => None,
        };
        let voxel_texels = shadow_texels;
        #[cfg(test)]
        let voxel_texels = self.shadow_rate.unwrap_or(voxel_texels);
        camera.lod = [pixels, fraction, shadow_texels, SHADOW_PIXELS];
        camera.tile = canopy.map_or([0.; 4], |c| c.grid);
        let views = batches
            .iter()
            .any(|b| matches!(b.draw, Draw::Voxlets(_)))
            .then(|| {
                [
                    voxels::view(device, camera.view, target.size),
                    voxels::view(device, camera.light, [self.shadow.texture().width(); 2]),
                ]
            });
        let tiled = ground.is_some()
            && views.is_some()
            && self.packets.prepare(device, target.size, batches);
        let bins = self.packets.bins(tiled);
        let mut groups = Vec::with_capacity(count);
        let mut sprig_groups = Vec::with_capacity(count);
        // The figure and the floor readback use the first camera record.
        let mut figure_group = None;
        let mut floor_pick_group = None;
        for i in 0..count {
            let mesh = batches.get(i).map(|b| b.mesh);
            let maps = mesh.map_or(&fallback, |m| &m.materials);
            let base = self.maps.get(device, queue, maps.surface.as_deref());
            let bark_detail = self.maps.detail(maps.surface.as_deref(), &base);
            let draw = batches.get(i).map_or(Draw::Mesh, |b| b.draw);
            camera.lod[2] = if matches!(draw, Draw::Voxlets(_)) {
                voxel_texels
            } else {
                shadow_texels
            };
            let card = draw.card();
            let leaf = card
                .map(|a| a.colour.clone())
                .unwrap_or_else(|| self.maps.get(device, queue, maps.leaf.as_deref()));
            let leaf_detail = self.maps.detail(maps.leaf.as_deref(), &leaf);
            let other = card
                .map(|a| a.detail.clone())
                .unwrap_or_else(|| self.maps.get(device, queue, maps.secondary.as_deref()));
            camera.material(maps);
            camera.entry[0] = batches.get(i).map_or(0., |b| b.pick_id as f32);
            camera.entry[2] = f32::from(!matches!(draw, Draw::Mesh));
            let offset = i as u64 * stride;
            mapped
                .slice(offset as usize..(offset + bytes) as usize)
                .copy_from_slice(bytemuck::bytes_of(&camera));
            let entries = [
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::Buffer(BufferBinding {
                        buffer: &cameras,
                        offset,
                        size: BufferSize::new(bytes),
                    }),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: mesh
                        .map_or(&self.empty_bounds, |m| &m.bounds)
                        .as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::TextureView(&self.shadow),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: BindingResource::Sampler(&self.sampler),
                },
                BindGroupEntry {
                    binding: 4,
                    resource: BindingResource::TextureView(&base),
                },
                BindGroupEntry {
                    binding: 5,
                    resource: BindingResource::TextureView(&leaf),
                },
                BindGroupEntry {
                    binding: 6,
                    resource: BindingResource::TextureView(&other),
                },
                BindGroupEntry {
                    binding: 7,
                    resource: BindingResource::Sampler(&self.repeat),
                },
                BindGroupEntry {
                    binding: 8,
                    resource: BindingResource::TextureView(&bark_detail),
                },
                BindGroupEntry {
                    binding: 9,
                    resource: BindingResource::TextureView(&leaf_detail),
                },
            ];
            let group = |pipeline: &RenderPipeline, bindings: &[usize]| {
                device.create_bind_group(&BindGroupDescriptor {
                    label: Some("Studio scene"),
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &bindings
                        .iter()
                        .map(|i| entries[*i].clone())
                        .collect::<Vec<_>>(),
                })
            };
            let volume_group =
                |pipeline: &RenderPipeline, field: &voxels::Field, light: bool, shade: bool| {
                    let view = &views.as_ref().unwrap()[usize::from(light)];
                    let mut bindings = vec![
                        BindGroupEntry {
                            binding: 0,
                            resource: view.as_entire_binding(),
                        },
                        entries[1].clone(),
                        BindGroupEntry {
                            binding: 3,
                            resource: field.0.as_entire_binding(),
                        },
                        BindGroupEntry {
                            binding: 10,
                            resource: entries[0].resource.clone(),
                        },
                    ];
                    if shade {
                        bindings.push(BindGroupEntry {
                            binding: 17,
                            resource: bins.as_entire_binding(),
                        });
                        bindings.push(entries[2].clone());
                        bindings.push(BindGroupEntry {
                            binding: 11,
                            resource: entries[3].resource.clone(),
                        });
                    }
                    device.create_bind_group(&BindGroupDescriptor {
                        label: Some("Studio Voxlets"),
                        layout: &pipeline.get_bind_group_layout(0),
                        entries: &bindings,
                    })
                };
            groups.push((
                if !batches.get(i).is_some_and(|b| b.cast_shadow) {
                    None
                } else if let Draw::Voxlets(field) = draw {
                    Some(volume_group(&self.cast_volume, field, true, false))
                } else if card.is_none() {
                    Some(group(&self.cast, &[0, 1, 5, 7]))
                } else if pixels >= 1. {
                    Some(group(&self.cast_card, &[0, 1, 5, 6, 7]))
                } else {
                    None
                },
                if let Draw::Voxlets(field) = draw {
                    volume_group(&self.volume, field, false, true)
                } else if card.is_some() {
                    group(&self.cards, &[0, 1, 2, 3, 5, 6, 7])
                } else {
                    group(&self.shade, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9])
                },
                pick.as_ref().map(|_| {
                    if let Draw::Voxlets(field) = draw {
                        volume_group(&self.select_volume, field, false, false)
                    } else if card.is_some() {
                        group(&self.select_card, &[0, 1, 5, 6, 7])
                    } else {
                        group(&self.pick, &[0, 1, 5, 7])
                    }
                }),
                (i == 0).then(|| group(&self.floor, &[0, 1, 2, 3])),
            ));
            sprig_groups.push(batches.get(i).filter(|b| b.sprigs().is_some()).map(|b| {
                let pipelines = &self.sprigs;
                SprigGroups {
                    cast: b.cast_shadow.then(|| group(&pipelines.cast, &[0, 1, 5, 7])),
                    shade: group(&pipelines.shade, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]),
                    pick: pick
                        .is_some()
                        .then(|| group(&pipelines.pick, &[0, 1, 5, 7])),
                }
            }));
            if i == 0 {
                figure_group = Some(group(&self.figure, &[0, 1]));
                floor_pick_group = Some(group(&self.floor_pick, &[0, 1]));
            }
        }
        drop(mapped);
        cameras.unmap();
        let draw_ground = |pass: &mut RenderPass<'_>, kind: GroundMode| {
            let Some(land) = ground else { return };
            let entries = [
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::Buffer(BufferBinding {
                        buffer: &cameras,
                        offset: 0,
                        size: BufferSize::new(bytes),
                    }),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::TextureView(&self.shadow),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: BindingResource::Sampler(&self.sampler),
                },
                BindGroupEntry {
                    binding: 4,
                    resource: BindingResource::TextureView(land.paint),
                },
                BindGroupEntry {
                    binding: 5,
                    resource: BindingResource::TextureView(
                        canopy.map_or(land.paint, |c| &c.atlas.colour),
                    ),
                },
                BindGroupEntry {
                    binding: 6,
                    resource: BindingResource::TextureView(
                        canopy.map_or(land.paint, |c| &c.atlas.detail),
                    ),
                },
                BindGroupEntry {
                    binding: 7,
                    resource: BindingResource::Sampler(&self.repeat),
                },
            ];
            let material = if kind == GroundMode::Colour {
                &entries[..]
            } else {
                &entries[..1]
            };
            self.ground[kind as usize].draw(device, pass, kind, land, material);
        };
        fn depth(view: &TextureView) -> RenderPassDepthStencilAttachment<'_> {
            RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }
        }
        if let Some(pick) = pick {
            let color = device.create_texture(&TextureDescriptor {
                label: Some("Part at cursor"),
                size: Extent3d::default(),
                dimension: TextureDimension::D2,
                format: TextureFormat::R32Uint,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
                mip_level_count: 1,
                sample_count: 1,
                view_formats: &[],
            });
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Pick visible part"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &color.create_view(&Default::default()),
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(depth(&attachment(device, [1, 1], DEPTH, 1))),
                ..Default::default()
            });
            draw_ground(&mut pass, GroundMode::Pick);
            for (batch, bindings) in batches.iter().zip(&groups) {
                pass.set_pipeline(match batch.draw {
                    Draw::Card(_) => &self.select_card,
                    Draw::Voxlets(_) => &self.select_volume,
                    Draw::Mesh => &self.pick,
                });
                pass.set_bind_group(0, bindings.2.as_ref().unwrap(), &[]);
                draw_mesh(&mut pass, batch);
            }
            for (batch, groups) in batches.iter().zip(&sprig_groups) {
                let group = groups.as_ref().and_then(|g| g.pick.as_ref());
                draw_sprigs(&mut pass, batch, &self.sprigs.pick, group);
            }
            drop(pass);
            // The ID and the floor point each read back into a buffer of
            // their own. The pick reports once both have arrived.
            let flat = !matches!(frame, Frame::Biome { .. });
            let join = std::sync::Arc::new(std::sync::Mutex::new(PickJoin {
                id: None,
                ground: (!flat).then_some(biome_click),
                done: Some(pick.done),
            }));
            let readback = |label, size| {
                device.create_buffer(&BufferDescriptor {
                    label: Some(label),
                    size,
                    usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            };
            if flat {
                let floor = device.create_texture(&TextureDescriptor {
                    label: Some("Floor at cursor"),
                    size: Extent3d::default(),
                    dimension: TextureDimension::D2,
                    format: FLOOR_PICK,
                    usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
                    mip_level_count: 1,
                    sample_count: 1,
                    view_formats: &[],
                });
                let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                    label: Some("Pick floor point"),
                    color_attachments: &[Some(RenderPassColorAttachment {
                        view: &floor.create_view(&Default::default()),
                        depth_slice: None,
                        resolve_target: None,
                        ops: Operations {
                            load: LoadOp::Clear(Color::TRANSPARENT),
                            store: StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(depth(&attachment(device, [1, 1], DEPTH, 1))),
                    ..Default::default()
                });
                pass.set_pipeline(&self.floor_pick);
                pass.set_bind_group(0, floor_pick_group.as_ref().unwrap(), &[]);
                pass.draw(0..3, 0..1);
                drop(pass);
                let point = readback("Floor point", 16);
                encoder.copy_texture_to_buffer(
                    floor.as_image_copy(),
                    TexelCopyBufferInfo {
                        buffer: &point,
                        layout: Default::default(),
                    },
                    Extent3d::default(),
                );
                let join = join.clone();
                encoder.map_buffer_on_submit(&point.clone(), MapMode::Read, .., move |result| {
                    if result.is_ok()
                        && let Ok(bytes) = point.get_mapped_range(..)
                    {
                        let floor: [f32; 4] = bytemuck::pod_read_unaligned(&bytes[..]);
                        let mut join = join.lock().unwrap();
                        join.ground = Some((floor[2] > 0.).then_some([floor[0], floor[1]]));
                        join.finish();
                    }
                });
            }
            let word = readback("Part ID", 4);
            encoder.copy_texture_to_buffer(
                color.as_image_copy(),
                TexelCopyBufferInfo {
                    buffer: &word,
                    layout: Default::default(),
                },
                Extent3d::default(),
            );
            encoder.map_buffer_on_submit(&word.clone(), MapMode::Read, .., move |result| {
                if result.is_ok()
                    && let Ok(bytes) = word.get_mapped_range(..)
                {
                    let mut join = join.lock().unwrap();
                    join.id = Some(u32::from_ne_bytes(bytes[..4].try_into().unwrap()));
                    join.finish();
                }
            });
        }
        // Place resident voxel casters in a light-space layer. A camera
        // pan can reuse it. Moving LOD boundaries, meshes, cover and
        // terrain still contribute to the final depth every frame.
        let key = SunKey {
            light: camera.light,
            span: camera.entry[3],
            scale: camera.entry[1],
            texels: voxel_texels,
            casters: batches.iter().filter_map(Batch::resident_caster).collect(),
        };
        let mut shadow_depth = depth(&self.shadow);
        if key.casters.is_empty() {
            self.shadow_cache = None;
        } else {
            if self
                .shadow_cache
                .as_ref()
                .is_none_or(|(old, _)| old != &key)
            {
                let layer = self
                    .shadow_cache
                    .take()
                    .map(|(_, v)| v)
                    .unwrap_or_else(|| shadow_map(device, TextureUsages::COPY_SRC));
                let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                    label: Some("Resident voxel shadows"),
                    depth_stencil_attachment: Some(depth(&layer)),
                    ..Default::default()
                });
                pass.set_pipeline(&self.cast_volume);
                for (b, g) in batches.iter().zip(&groups) {
                    if b.is_resident_caster() {
                        pass.set_bind_group(0, g.0.as_ref().unwrap(), &[]);
                        draw_mesh(&mut pass, b);
                    }
                }
                drop(pass);
                self.shadow_cache = Some((key, layer));
            }
            let layer = &self.shadow_cache.as_ref().unwrap().1;
            encoder.copy_texture_to_texture(
                layer.texture().as_image_copy(),
                self.shadow.texture().as_image_copy(),
                self.shadow.texture().size(),
            );
            shadow_depth.depth_ops.as_mut().unwrap().load = LoadOp::Load;
        }
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Cast shadows"),
                depth_stencil_attachment: Some(shadow_depth),
                ..Default::default()
            });
            draw_ground(&mut pass, GroundMode::Shadow);
            for (batch, bindings) in batches.iter().zip(&groups) {
                if batch.is_resident_caster() {
                    continue;
                }
                let Some(group) = &bindings.0 else { continue };
                pass.set_pipeline(match batch.draw {
                    Draw::Card(_) => &self.cast_card,
                    Draw::Voxlets(_) => &self.cast_volume,
                    Draw::Mesh => &self.cast,
                });
                pass.set_bind_group(0, group, &[]);
                draw_mesh(&mut pass, batch);
            }
            for (batch, groups) in batches.iter().zip(&sprig_groups) {
                let group = groups.as_ref().and_then(|g| g.cast.as_ref());
                draw_sprigs(&mut pass, batch, &self.sprigs.cast, group);
            }
        }
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Specimen stage"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &target.colour,
                depth_slice: None,
                resolve_target: views.is_none().then_some(output),
                ops: Operations {
                    load: LoadOp::Clear(Color::TRANSPARENT),
                    store: if views.is_some() {
                        StoreOp::Store
                    } else {
                        StoreOp::Discard
                    },
                },
            })],
            depth_stencil_attachment: Some(depth(&target.depth)),
            ..Default::default()
        });
        pass.set_pipeline(&self.floor);
        pass.set_bind_group(0, groups[0].3.as_ref().unwrap(), &[]);
        pass.draw(0..3, 0..1);
        draw_ground(&mut pass, GroundMode::Colour);
        for (batch, bindings) in batches.iter().zip(&groups) {
            if fraction == 1. && batch.draw.card().is_some() {
                continue;
            }
            pass.set_pipeline(match batch.draw {
                Draw::Card(_) => &self.cards,
                Draw::Voxlets(_) => continue,
                Draw::Mesh => &self.shade,
            });
            pass.set_bind_group(0, &bindings.1, &[]);
            draw_mesh(&mut pass, batch);
        }
        for (batch, groups) in batches.iter().zip(&sprig_groups) {
            let group = groups.as_ref().map(|g| &g.shade);
            draw_sprigs(&mut pass, batch, &self.sprigs.shade, group);
        }
        // The figure is depth tested, so nearer specimens hide it.
        if camera.figure[3] > 0. {
            pass.set_pipeline(&self.figure);
            pass.set_bind_group(0, figure_group.as_ref().unwrap(), &[]);
            pass.draw(0..4, 0..1);
        }
        drop(pass);
        if views.is_none() {
            return;
        }
        let samples = tiled.then(|| {
            // In a regional overview, ordering every block costs more
            // than it saves. Sort all blocks when less than half of the
            // region fits across the shorter viewport edge.
            let short_edge = target.size[0].min(target.size[1]) as f32;
            let order_blocks = pixels * camera.entry[3] > 2. * short_edge;
            self.packets.run(
                device,
                encoder,
                batches,
                &cameras,
                stride,
                &views.as_ref().unwrap()[0],
                &self.shadow,
                &self.sampler,
                &target.depth,
                order_blocks,
            )
        });
        // Reuse the opaque depth attachment for hardware-tested overflow
        // draws. Tiled hits already tested all four depths in compute.
        let mut existing = depth(&target.depth);
        existing.depth_ops = Some(Operations {
            load: LoadOp::Load,
            store: StoreOp::Discard,
        });
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Voxlets against opaque depth"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &target.colour,
                depth_slice: None,
                resolve_target: Some(output),
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(existing),
            ..Default::default()
        });
        if let Some(group) = &samples {
            pass.set_pipeline(&self.packets.show);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
        pass.set_pipeline(&self.volume);
        for (batch, bindings) in batches.iter().zip(&groups) {
            if matches!(batch.draw, Draw::Voxlets(_)) {
                pass.set_bind_group(0, &bindings.1, &[]);
                draw_mesh(&mut pass, batch);
            }
        }
    }
}

type PickDone = Box<dyn FnOnce(u32, Option<[f32; 2]>) + Send>;

// The two halves of a pick's result, which arrive separately.
struct PickJoin {
    id: Option<u32>,
    // `Some` once known, holding the ground point or `None` for a miss.
    ground: Option<Option<[f32; 2]>>,
    done: Option<PickDone>,
}

impl PickJoin {
    // Reports the result once both halves have arrived.
    fn finish(&mut self) {
        if let (Some(id), Some(ground)) = (self.id, self.ground)
            && let Some(done) = self.done.take()
        {
            done(id, ground);
        }
    }
}

/// A request to find what the preview shows at one point.
pub struct Pick {
    /// The point, from 0 to 1 across and down the preview.
    pub at: [f32; 2],
    /// Receives the ID of what is at `at` (0 for nothing) and the ground
    /// there as X and Z in metres, in the frame [`View::figure_at`] uses.
    /// The ground is `None` where the click misses it, such as on a flat
    /// floor seen from below.
    pub done: PickDone,
}
fn draw_mesh(pass: &mut RenderPass<'_>, batch: &Batch<'_>) {
    let count = batch.transforms.count();
    if count == 0 {
        return;
    }
    if !matches!(batch.draw, Draw::Mesh) {
        pass.set_vertex_buffer(0, batch.transforms.slice_from(0));
        pass.draw(0..4, 0..count);
        return;
    }
    let mesh = batch.mesh;
    pass.set_vertex_buffer(0, mesh.vertices.slice(..));
    if let Some((draws, offset)) = &batch.transforms.draw {
        pass.set_vertex_buffer(1, batch.transforms.slice_from(0));
        pass.draw_indirect(draws, *offset);
    } else if let Some(args) = &mesh.indirect {
        // Each GPU mesher supplies a single-instance indirect draw.
        for i in 0..count {
            pass.set_vertex_buffer(1, batch.transforms.slice_from(i));
            pass.draw_indirect(args, 0);
        }
    } else {
        pass.set_vertex_buffer(1, batch.transforms.slice_from(0));
        pass.draw(0..mesh.vertex_count, 0..count);
    }
}

/// Draws the sprigs on each tree in the batch. Skips the pass if the batch has
/// no sprigs or the caller supplies no bind group.
fn draw_sprigs(
    pass: &mut RenderPass<'_>,
    batch: &Batch<'_>,
    pipeline: &RenderPipeline,
    group: Option<&BindGroup>,
) {
    let (Some(sprigs), Some(group)) = (batch.sprigs(), group) else {
        return;
    };
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    for tree in 0..batch.transforms.count() {
        pass.set_vertex_buffer(1, batch.transforms.slice_from(tree));
        sprigs.draw(pass, 2);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum GroundMode {
    Colour,
    Shadow,
    Pick,
}

struct GroundPass {
    mesh: RenderPipeline,
    join: RenderPipeline,
    field: RenderPipeline,
}

impl GroundPass {
    fn draw(
        &self,
        d: &Device,
        pass: &mut RenderPass<'_>,
        kind: GroundMode,
        land: Ground<'_>,
        material: &[BindGroupEntry<'_>],
    ) {
        let scene = land.terrain;
        let survey = land.survey;
        let anchor = survey.region.anchor();
        let centre = (survey.centre - survey.region.centre).as_vec2();
        let mut materials: [Option<BindGroup>; 3] = Default::default();
        scene.tiles(kind == GroundMode::Shadow, false, |tile| {
            let (pipeline, slot) = if tile.indirect.is_some() {
                (&self.mesh, 0)
            } else if tile.join.is_some() {
                (&self.join, 1)
            } else {
                (&self.field, 2)
            };
            let group = materials[slot].get_or_insert_with(|| {
                d.create_bind_group(&BindGroupDescriptor {
                    label: Some("Biome material"),
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: material,
                })
            });
            let origin = tile.key.min_corner().as_vec2();
            let [side, start, scale] = tile.join.unwrap_or_default();
            let params = [
                [
                    origin.x,
                    origin.y,
                    tile.key.size() as f32,
                    scene.half.x * 2.,
                ],
                [side, start, scale, kind as u32 as f32],
                anchor.extend(land.pick_id as f32).to_array(),
                [
                    centre.x,
                    centre.y,
                    survey.span as f32,
                    0.5 * survey.region.span as f32,
                ],
                [
                    scene.centre.x,
                    scene.centre.y,
                    scene.half.max_element(),
                    f32::from(land.borders),
                ],
            ];
            let uniform = d.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Biome tile"),
                contents: bytemuck::cast_slice(&params),
                usage: BufferUsages::UNIFORM,
            });
            let mut entries = vec![BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }];
            // Only the visible ground shows borders.
            if kind == GroundMode::Colour {
                entries.push(BindGroupEntry {
                    binding: 7,
                    resource: scene.outlines.as_entire_binding(),
                });
            }
            // The provisional height range only serves Terrain's altitude palette.
            entries.extend(
                tile.buffers
                    .into_iter()
                    .filter(|(binding, _)| *binding != 12)
                    .map(|(binding, b)| BindGroupEntry {
                        binding,
                        resource: b.as_entire_binding(),
                    }),
            );
            let geometry = d.create_bind_group(&BindGroupDescriptor {
                label: Some("Biome terrain"),
                layout: &pipeline.get_bind_group_layout(1),
                entries: &entries,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &*group, &[]);
            pass.set_bind_group(1, &geometry, &[]);
            tile.draw(pass);
        });
    }
}

impl Stage {
    /// The pipelines that prepare a Biome's solid copies. Pass the stage's
    /// own device.
    pub(super) fn solids(
        &self,
        device: &Device,
    ) -> std::sync::Arc<super::ecotope::solids::Kernels> {
        let new = || std::sync::Arc::new(super::ecotope::solids::Kernels::new(device));
        self.solids.get_or_init(new).clone()
    }
}

#[cfg(test)]
impl Stage {
    pub(super) fn sun_texels(span: f32) -> f32 {
        SHADOW_SIZE as f32 / (2. * LIGHT_HALF * span)
    }
    pub(super) fn shadow_miss(&mut self) {
        self.shadow_cache = None;
    }
    pub(super) fn force_overflow(&mut self, yes: bool) {
        self.packets.force_overflow = yes;
    }
    pub(super) fn shadow_depth(&self) -> &Texture {
        self.shadow.texture()
    }
}
