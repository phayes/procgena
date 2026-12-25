//! Submit the host's tagged surface verbatim. All face selection, sampling,
//! rejection and cluster projection stay in the compute passes.
use super::{Request, key};
use crate::rng::{ATTACHMENT_CLUSTER, ATTACHMENT_SITES};
use crate::{
    AttachmentOptions, MAX_SITES, MushroomBody, MushroomInstance, MushroomOptions, OptionsError,
};
use procgena_specimen::{Surface, gpu::Compute};
use wgpu::{Buffer, BufferUsages as U, CommandEncoder, ComputePipeline, Device, util::DeviceExt};

struct Scatter {
    sites: ComputePipeline,
    clusters: ComputePipeline,
    scatter: ComputePipeline,
    gather: ComputePipeline,
}

impl Scatter {
    fn new(device: &Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Mushroom attachment"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!(concat!(env!("OUT_DIR"), "/scatter.wgsl")).into(),
            ),
        });
        let pipeline = |name| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                module: &module,
                layout: None,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            sites: pipeline("sites"),
            clusters: pipeline("clusters"),
            scatter: pipeline("scatter"),
            gather: pipeline("gather"),
        }
    }
}

fn dispatch(
    d: &Device,
    encoder: &mut CommandEncoder,
    pipe: &ComputePipeline,
    args: &[(u32, &Buffer)],
    groups: [u32; 2],
) {
    let entries = args
        .iter()
        .map(|&(binding, buffer)| wgpu::BindGroupEntry {
            binding,
            resource: buffer.as_entire_binding(),
        })
        .collect::<Vec<_>>();
    let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Mushroom attachment"),
        layout: &pipe.get_bind_group_layout(0),
        entries: &entries,
    });
    let mut pass = encoder.begin_compute_pass(&Default::default());
    pass.set_pipeline(pipe);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(groups[0], groups[1], 1);
}

pub(crate) fn scatter(
    gpu: &Compute,
    surface: &Surface<'_>,
    bodies: &[MushroomBody],
    o: &MushroomOptions,
    a: &AttachmentOptions,
) -> Result<Vec<MushroomInstance>, OptionsError> {
    let d = gpu.device();
    let pipes = gpu.pipeline(Scatter::new);
    let limit = d
        .limits()
        .max_storage_buffer_binding_size
        .min(d.limits().max_buffer_size);
    let reserve = |words: u64| {
        if words * 16 > limit {
            return Err(OptionsError::Gpu(
                "Mushroom attachment exceeds device capacity".into(),
            ));
        }
        Ok(d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Mushroom scatter"),
            size: words * 16,
            usage: U::STORAGE | U::COPY_SRC | U::COPY_DST,
            mapped_at_creation: false,
        }))
    };
    let input = |bytes: &[u8]| {
        d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Mushroom host"),
            contents: bytes,
            usage: U::STORAGE,
        })
    };
    let triangles = surface.triangle_count() as u64;
    let positions = surface.positions().len() as u64;
    let size = (positions * 2 + triangles) * 12;
    if size > limit || triangles > (1 << 24) || positions > (1 << 24) {
        return Err(OptionsError::Gpu(
            "Mushroom host exceeds device capacity".into(),
        ));
    }
    let mut host = Vec::<u8>::with_capacity(size as usize);
    host.extend_from_slice(bytemuck::cast_slice(surface.positions()));
    host.extend_from_slice(bytemuck::cast_slice(surface.normals()));
    host.extend_from_slice(bytemuck::cast_slice(surface.indices()));
    let host = input(&host);
    let mut req = Request::pack(o, &o.game_level, bodies.len() as u32);
    req.controls[0][0] = f32::from_bits(a.default_seed);
    req.controls[15][2] = positions as f32;
    req.controls[15][3] = triangles as f32;
    for b in bodies {
        let mut centre = b.record[7];
        centre[3] = b.record[6][3];
        let mut apex = b.record[8];
        apex[3] = b.record[1][1];
        req.controls.extend([centre, apex]);
    }
    req.controls.extend([
        a.up.extend(a.max_slope).to_array(),
        [a.density, a.min_spacing, a.scale_min, a.scale_max],
        [
            key(ATTACHMENT_SITES),
            key(ATTACHMENT_CLUSTER),
            a.follow_surface,
            MAX_SITES as f32,
        ],
        [a.placement_for(o).embed, 0., 0., 0.],
    ]);
    let controls = input(bytemuck::cast_slice(&req.controls));
    let initial = reserve(1 + triangles + 65536 + u64::from(MAX_SITES) * 4)?;
    let mut encoder = d.create_command_encoder(&Default::default());
    dispatch(
        d,
        &mut encoder,
        &pipes.sites,
        &[(0, &controls), (1, &host), (2, &initial)],
        [1, 1],
    );
    let header = gpu
        .read_slices(encoder, &[(&initial, 0, 16)])
        .map_err(OptionsError::Gpu)?;
    let [_, sites, _, end] = bytemuck::pod_read_unaligned::<[f32; 4]>(&header[0]);
    let sites = sites as u32;
    if sites == 0 {
        return Ok(Vec::new());
    }
    let stems = o.cluster.stems;
    let slots = u64::from(sites) * u64::from(stems);
    if sites > MAX_SITES || end as u64 * 16 > initial.size() {
        return Err(OptionsError::Gpu("Invalid mushroom site range".into()));
    }
    let mut encoder = d.create_command_encoder(&Default::default());
    let state = if stems > 1 {
        let state = reserve(end as u64 + 5 * slots)?;
        encoder.copy_buffer_to_buffer(&initial, 0, &state, 0, end as u64 * 16);
        dispatch(
            d,
            &mut encoder,
            &pipes.clusters,
            &[(0, &controls), (2, &state)],
            [sites.div_ceil(64), 1],
        );
        state
    } else {
        initial
    };
    let output = reserve(3 * slots)?;
    dispatch(
        d,
        &mut encoder,
        &pipes.scatter,
        &[(0, &controls), (1, &host), (2, &state), (3, &output)],
        [sites, stems],
    );
    dispatch(
        d,
        &mut encoder,
        &pipes.gather,
        &[(0, &controls), (2, &state), (3, &output)],
        [1, 1],
    );
    let result = gpu
        .read_slices(encoder, &[(&state, 0, (1 + 3 * slots) * 16)])
        .map_err(OptionsError::Gpu)?;
    let rows = bytemuck::cast_slice::<_, [f32; 4]>(&result[0]);
    let live = rows[0][0] as usize;
    if live > slots as usize {
        return Err(OptionsError::Gpu(
            "Invalid mushroom attachment count".into(),
        ));
    }
    Ok(rows[1..]
        .as_chunks::<3>()
        .0
        .iter()
        .take(live)
        .map(|r| MushroomInstance {
            variant: r[2][0] as u32,
            translation: glam::Vec3::from_slice(&r[0]),
            rotation: glam::Quat::from_array(r[1]),
            scale: r[0][3],
        })
        .collect())
}
