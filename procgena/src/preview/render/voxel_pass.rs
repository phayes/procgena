//! Camera-only Biome traversal. The compute pass projects all instances,
//! traces the four MSAA thresholds together, then writes linear colours
//! for the stage to resolve in its existing multisampled attachment.
//! Each sample has its own depth winner. The direct draw stays available
//! for device limits and tile-list overflow.
use super::{Batch, Camera, DEPTH, Draw, FORMAT, Transforms};
use wgpu::{util::DeviceExt, *};

pub(super) struct Packets {
    #[cfg(test)]
    pub(super) force_overflow: bool,
    bin: ComputePipeline,
    reserve: ComputePipeline,
    fill: ComputePipeline,
    prefix: Traversal,
    blocks: Traversal,
    pub(super) show: RenderPipeline,
    fallback: Buffer,
    scratch: Option<PacketBuffers>,
}

// Keep the sorter and its depth-skip rule paired. Only the blocks
// variant can discard an entire suffix at a time.
struct Traversal {
    order: ComputePipeline,
    trace: ComputePipeline,
}

// Eight vec4s in the shader's Placed record.
const PLACED_BYTES: u64 = 8 * 16;

struct PacketBuffers {
    size: [u32; 2],
    bins: Buffer,
    clear_bytes: u64,
    scene: Buffer,
    blocks: Buffer,
    fields: Vec<Buffer>,
    samples: TextureView,
}

impl Packets {
    pub(super) fn bins(&self, tiled: bool) -> &Buffer {
        if tiled {
            &self.scratch.as_ref().unwrap().bins
        } else {
            &self.fallback
        }
    }

    pub(super) fn invalidate(&mut self) {
        if let Some(s) = &mut self.scratch {
            s.fields.clear();
        }
    }

    pub(super) fn new(d: &Device, module: &ShaderModule) -> Self {
        let compute = |entry| {
            d.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(entry),
                layout: None,
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            #[cfg(test)]
            force_overflow: false,
            bin: compute("bin_copies"),
            reserve: compute("reserve_lists"),
            fill: compute("fill_lists"),
            prefix: Traversal {
                order: compute("order_tiles"),
                trace: compute("trace_tiles"),
            },
            blocks: Traversal {
                order: compute("order_blocks"),
                trace: compute("trace_blocks"),
            },
            show: d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("Voxlets samples"),
                layout: None,
                vertex: VertexState {
                    module,
                    entry_point: Some("samples_vertex"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(FragmentState {
                    module,
                    entry_point: Some("show_samples"),
                    targets: &[Some(FORMAT.into())],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(CompareFunction::Always),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: MultisampleState {
                    count: 4,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            }),
            fallback: d.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Use individual Voxlets"),
                usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
                contents: &1u32.to_ne_bytes(),
            }),
            scratch: None,
        }
    }

    pub(super) fn prepare(&mut self, d: &Device, size: [u32; 2], batches: &[Batch<'_>]) -> bool {
        let [w, h] = size;
        let limits = d.limits();
        let limit = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        let Some(allocation) = voxlets_core::tiles::Layout::Contiguous.camera(w, h, limit) else {
            return false;
        };
        let mut scene = 0;
        let mut fields = 0;
        for b in batches {
            if let Draw::Voxlets(field) = b.draw {
                if b.transforms.buffer.size() > limit {
                    return false;
                }
                scene += u64::from(b.transforms.count()) * PLACED_BYTES;
                fields += field.0.size();
            }
        }
        // The scatter dispatch covers every batch in a single pass.
        let workgroups = (scene / PLACED_BYTES).div_ceil(64);
        if scene == 0
            || scene.max(fields) > limit
            || workgroups > u64::from(limits.max_compute_workgroups_per_dimension)
        {
            return false;
        }
        if self
            .scratch
            .as_ref()
            .is_some_and(|s| s.size == size && s.blocks.size() >= fields && s.scene.size() >= scene)
        {
            return true;
        }
        let buffer = |label, size| {
            d.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        self.scratch = Some(PacketBuffers {
            size,
            bins: buffer("Voxlets tiles", allocation.bytes),
            clear_bytes: allocation.clear_bytes,
            scene: buffer("Voxlets scene", scene.next_multiple_of(1 << 20).min(limit)),
            blocks: buffer("Voxlets fields", fields),
            fields: vec![],
            samples: d
                .create_texture(&TextureDescriptor {
                    label: Some("Voxlets 4 samples"),
                    size: Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 4,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Rgba16Float,
                    usage: TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default()),
        });
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn run(
        &mut self,
        d: &Device,
        e: &mut CommandEncoder,
        batches: &[Batch<'_>],
        cameras: &Buffer,
        stride: u64,
        view: &Buffer,
        shadow: &TextureView,
        sampler: &Sampler,
        depth: &TextureView,
        order_blocks: bool,
    ) -> BindGroup {
        let traversal = if order_blocks {
            &self.blocks
        } else {
            &self.prefix
        };
        let s = self.scratch.as_mut().unwrap();
        let cam = |i: u64| BindGroupEntry {
            binding: 10,
            resource: BindingResource::Buffer(BufferBinding {
                buffer: cameras,
                offset: i * stride,
                size: BufferSize::new(size_of::<Camera>() as u64),
            }),
        };
        let group = |layout: BindGroupLayout, entries: &[BindGroupEntry<'_>]| {
            d.create_bind_group(&BindGroupDescriptor {
                label: Some("Voxlets shared samples"),
                layout: &layout,
                entries,
            })
        };
        e.clear_buffer(&s.bins, 0, Some(s.clear_bytes));
        #[cfg(test)]
        if self.force_overflow {
            e.copy_buffer_to_buffer(&self.fallback, 0, &s.bins, 0, 4);
        }
        let write_bins = BindGroupEntry {
            binding: 15,
            resource: s.bins.as_entire_binding(),
        };
        let scene = BindGroupEntry {
            binding: 18,
            resource: s.scene.as_entire_binding(),
        };
        let mut base = 0;
        let mut start = 0;
        let mut groups = vec![];
        for (i, b) in batches.iter().enumerate() {
            let Draw::Voxlets(field) = b.draw else {
                continue;
            };
            // All specimens share a fixed field stride. Recopy only from
            // the first changed slot. Rebaking invalidates even equal IDs.
            let slot = groups.len();
            if s.fields.get(slot) != Some(&field.0) {
                e.copy_buffer_to_buffer(&field.0, 0, &s.blocks, base, field.0.size());
                s.fields.truncate(slot);
                s.fields.push(field.0.clone());
            }
            let n = b.transforms.count();
            let params = [
                (b.transforms.bytes.start / Transforms::STRIDE) as u32,
                n,
                start,
                (base / 4) as u32,
            ];
            let u = d.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Voxlets batch"),
                usage: BufferUsages::UNIFORM,
                contents: bytemuck::cast_slice(&params),
            });
            groups.push((
                group(
                    self.bin.get_bind_group_layout(0),
                    &[
                        BindGroupEntry {
                            binding: 1,
                            resource: b.mesh.bounds.as_entire_binding(),
                        },
                        cam(i as u64),
                        BindGroupEntry {
                            binding: 13,
                            resource: b.transforms.buffer.as_entire_binding(),
                        },
                        BindGroupEntry {
                            binding: 14,
                            resource: u.as_entire_binding(),
                        },
                        write_bins.clone(),
                        BindGroupEntry {
                            binding: 16,
                            resource: s.scene.as_entire_binding(),
                        },
                    ],
                ),
                n,
            ));
            base += field.0.size();
            start += n;
        }
        s.fields.truncate(groups.len());
        let bins = BindGroupEntry {
            binding: 17,
            resource: s.bins.as_entire_binding(),
        };
        let reserve = group(
            self.reserve.get_bind_group_layout(0),
            &[cam(0), write_bins.clone()],
        );
        // The scene allocation is rounded up and can outlive a larger
        // survey. Limit arrayLength to this frame's submitted placements.
        let fill = group(
            self.fill.get_bind_group_layout(0),
            &[
                cam(0),
                write_bins.clone(),
                BindGroupEntry {
                    binding: 18,
                    resource: BindingResource::Buffer(BufferBinding {
                        buffer: &s.scene,
                        offset: 0,
                        size: BufferSize::new(u64::from(start) * PLACED_BYTES),
                    }),
                },
            ],
        );
        let order = group(
            traversal.order.get_bind_group_layout(0),
            &[cam(0), write_bins, scene.clone()],
        );
        let trace = group(
            traversal.trace.get_bind_group_layout(0),
            &[
                BindGroupEntry {
                    binding: 0,
                    resource: view.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::TextureView(shadow),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: s.blocks.as_entire_binding(),
                },
                cam(0),
                BindGroupEntry {
                    binding: 11,
                    resource: BindingResource::Sampler(sampler),
                },
                BindGroupEntry {
                    binding: 12,
                    resource: BindingResource::TextureView(depth),
                },
                bins.clone(),
                scene,
                BindGroupEntry {
                    binding: 19,
                    resource: BindingResource::TextureView(&s.samples),
                },
            ],
        );
        let mut pass = e.begin_compute_pass(&ComputePassDescriptor::default());
        pass.set_pipeline(&self.bin);
        for (g, n) in groups {
            pass.set_bind_group(0, &g, &[]);
            pass.dispatch_workgroups(n.div_ceil(64), 1, 1);
        }
        let [x, y] = s.size.map(|edge| edge.div_ceil(voxlets_core::tiles::TILE));
        pass.set_pipeline(&self.reserve);
        pass.set_bind_group(0, &reserve, &[]);
        pass.dispatch_workgroups(x.div_ceil(8), y.div_ceil(8), 1);
        pass.set_pipeline(&self.fill);
        pass.set_bind_group(0, &fill, &[]);
        pass.dispatch_workgroups(start.div_ceil(64), 1, 1);
        pass.set_pipeline(&traversal.order);
        pass.set_bind_group(0, &order, &[]);
        pass.dispatch_workgroups(x, y, 1);
        pass.set_pipeline(&traversal.trace);
        pass.set_bind_group(0, &trace, &[]);
        pass.dispatch_workgroups(x, y, 1);
        drop(pass);
        group(
            self.show.get_bind_group_layout(0),
            &[
                bins,
                BindGroupEntry {
                    binding: 20,
                    resource: BindingResource::TextureView(&s.samples),
                },
            ],
        )
    }
}
