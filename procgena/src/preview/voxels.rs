//! Studio adapter for the Voxlets shaders. The meshes, alpha cutouts and
//! bounds stay on the device. Only the existing sizing callback runs on CPU.

use super::voxel_size::{SIDE, STRATA};
use glam::{Mat4, UVec3, Vec3, Vec4};
use procgena_gpu::GpuMesh;
use voxlets_core::{Fit, Grid};
use wgpu::{util::DeviceExt, *};

pub const BAKE: &str = include_str!(concat!(env!("OUT_DIR"), "/vox_bake.wgsl"));
pub const PACK: &str = include_str!(concat!(env!("OUT_DIR"), "/vox_pack.wgsl"));
pub const DRAW: &str = include_str!(concat!(env!("OUT_DIR"), "/vox_draw.wgsl"));
const LEVELS: u32 = 3;
const WIDTH: u32 = SIDE * STRATA;

// One directional record per possible cell, plus three words per brick.
// The allocation stays fixed when a reloaded cutout changes occupancy.
fn words(grid: Grid) -> u32 {
    grid.cells() / 64 * 3 + grid.cells() * Fit::Directional.stride() as u32
}

pub(super) fn levels() -> impl Iterator<Item = (Grid, u32)> {
    let mut start = 0;
    (0..LEVELS).map(move |level| {
        let side = SIDE >> level;
        let grid = Grid {
            lower: Vec3::ZERO,
            edge: 1. / side as f32,
            dims: UVec3::splat(side),
        };
        grid.validate().expect("aligned Voxlets mip");
        let offset = start;
        start += words(grid);
        (grid, offset)
    })
}

pub struct Field(pub Buffer);

impl Field {
    pub fn new(device: &Device) -> Self {
        let words: u64 = levels().map(|(grid, _)| u64::from(words(grid))).sum();
        Self(device.create_buffer(&BufferDescriptor {
            label: Some("Voxlets specimen"),
            size: words * 4,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        }))
    }
}

pub struct Baker {
    pub raster: RenderPipeline,
    pub rays: Buffer,
    pack: ComputePipeline,
    axes: Buffer,
    scratch: TextureView,
    levels: Vec<(u32, Buffer)>,
}

impl Baker {
    pub fn new(device: &Device, layout: &[Option<VertexBufferLayout<'_>>]) -> Self {
        let module = |source: &'static str| {
            device.create_shader_module(ShaderModuleDescriptor {
                label: Some("Voxlets GPU bake"),
                source: ShaderSource::Wgsl(source.into()),
            })
        };
        let raster = module(BAKE);
        let format = TextureFormat::Rgba8Unorm;
        Self {
            raster: device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("Voxlets ray columns"),
                layout: None,
                vertex: VertexState {
                    module: &raster,
                    entry_point: Some("sample_mesh"),
                    buffers: layout,
                    compilation_options: Default::default(),
                },
                fragment: Some(FragmentState {
                    module: &raster,
                    entry_point: Some("observe"),
                    targets: &[Some(format.into())],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            }),
            pack: device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some("Voxlets density and SGGX"),
                module: &module(PACK),
                layout: None,
                entry_point: Some("pack_field"),
                compilation_options: Default::default(),
                cache: None,
            }),
            rays: device.create_buffer(&BufferDescriptor {
                label: Some("Shared Voxlets ray scratch"),
                size: u64::from(3 * WIDTH * WIDTH * SIDE + LEVELS) * 4,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            scratch: super::render::attachment(device, [WIDTH; 2], format, 1),
            axes: super::ecotope::buffer(device, &[[0.; 16], [1.; 16], [2.; 16]]),
            levels: levels()
                .enumerate()
                .map(|(i, (grid, offset))| {
                    let side = grid.dims.x;
                    // voxlets_shaders::bake::Params, in unit cube coordinates.
                    let params = [
                        0u32,
                        0,
                        0,
                        grid.edge.to_bits(),
                        side,
                        side,
                        side,
                        offset,
                        grid.cells(),
                        STRATA << i,
                        i as u32,
                        Fit::Directional as u32,
                    ];
                    (
                        side / 4,
                        device.create_buffer_init(&util::BufferInitDescriptor {
                            label: Some("Voxlets mip"),
                            usage: BufferUsages::UNIFORM,
                            contents: bytemuck::cast_slice(&params),
                        }),
                    )
                })
                .collect(),
        }
    }

    pub fn bake(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        mesh: &GpuMesh,
        group: BindGroup,
        output: &Field,
    ) {
        encoder.clear_buffer(&self.rays, 0, None);
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Observe Voxlets coverage"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &self.scratch,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Discard,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.raster);
            pass.set_bind_group(0, &group, &[]);
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            if let Some(args) = &mesh.indirect {
                for i in 0..3 {
                    pass.set_vertex_buffer(
                        1,
                        self.axes.slice(i * super::render::Transforms::STRIDE..),
                    );
                    pass.draw_indirect(args, 0);
                }
            } else {
                pass.set_vertex_buffer(1, self.axes.slice(..));
                pass.draw(0..mesh.vertex_count, 0..3);
            }
        }
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor::default());
        pass.set_pipeline(&self.pack);
        for (n, params) in &self.levels {
            let group = device.create_bind_group(&BindGroupDescriptor {
                label: Some("Pack Voxlets mip"),
                layout: &self.pack.get_bind_group_layout(0),
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: params.as_entire_binding(),
                    },
                    BindGroupEntry {
                        binding: 10,
                        resource: self.rays.as_entire_binding(),
                    },
                    BindGroupEntry {
                        binding: 11,
                        resource: output.0.as_entire_binding(),
                    },
                ],
            });
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(*n, *n, *n);
        }
    }
}

/// Voxlets reconstructs local rays from Bevy's reverse-Z viewport. Studio
/// uses forward depth, including for sunlight. Picks use the original view.
pub fn view(device: &Device, clip: [[f32; 4]; 4], [w, h]: [u32; 2]) -> Buffer {
    let flip = Mat4::from_cols(Vec4::X, Vec4::Y, -Vec4::Z, Vec4::Z + Vec4::W);
    let clip = flip * Mat4::from_cols_array_2d(&clip);
    // scene.wesl View prefix, seven matrices then eye/exposure and viewport.
    let mut view = [[0f32; 4]; 30];
    view[..4].copy_from_slice(&clip.to_cols_array_2d());
    view[8..12].copy_from_slice(&clip.inverse().to_cols_array_2d());
    view[29] = [0., 0., w as f32, h as f32];
    device.create_buffer_init(&util::BufferInitDescriptor {
        label: Some("Voxlets view"),
        usage: BufferUsages::UNIFORM,
        contents: bytemuck::cast_slice(&view),
    })
}
