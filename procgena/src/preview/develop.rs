//! Turns the light of a scene into the colours of the picture. The Beautiful view
//! darkens places that see little of the sky, compresses bright light as film
//! does, and darkens the corners. Others keep every colour as it is.
use super::render::{CameraUniform, DEPTH, FORMAT, Mode, attachment};
use wgpu::*;

/// Both targets of `Lit` in `shaders/shading.wesl`: the light from the sun, then
/// that from the sky, which surroundings can block.
pub const LIGHT: [TextureFormat; 2] = [TextureFormat::Rgba16Float; 2];
/// The share of the sky that each pixel sees.
const SHARE: TextureFormat = TextureFormat::R8Unorm;
/// The LODlets pass adds sky and sun occlusion to the green and blue channels.
pub(super) const VISIBILITY: TextureFormat = TextureFormat::Rgba8Unorm;

const OCCLUSION_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/occlusion.wgsl"));
const DEVELOP_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/develop.wgsl"));
/// The shaders that turn the light of a [`Target`](super::Target) into a picture.
pub const TARGET_WGSL: [&str; 2] = [
    include_str!(concat!(env!("OUT_DIR"), "/occlusion_multisampled.wgsl")),
    include_str!(concat!(env!("OUT_DIR"), "/develop_multisampled.wgsl")),
];

/// Where a scene is lit, with everything as large as the picture.
pub struct Exposure {
    pub direct: TextureView,
    pub ambient: TextureView,
    /// Depth is reversed: 1 is nearest, and 0 is where nothing is.
    pub depth: TextureView,
    pub(super) share: TextureView,
}

impl Exposure {
    pub fn new(device: &Device, size: [u32; 2], samples: u32) -> Self {
        let depth = attachment(device, size, DEPTH, samples);
        Self::with_depth(device, size, samples, depth)
    }

    /// The same around a depth texture of this size and number of samples.
    pub fn with_depth(device: &Device, size: [u32; 2], samples: u32, depth: TextureView) -> Self {
        Self {
            direct: attachment(device, size, LIGHT[0], samples),
            ambient: attachment(device, size, LIGHT[1], samples),
            depth,
            share: attachment(
                device,
                size,
                if samples == 1 { VISIBILITY } else { SHARE },
                1,
            ),
        }
    }

    /// Both targets of a pass that draws light, which start with `load`.
    pub fn targets(&self, load: [LoadOp<Color>; 2]) -> [Option<RenderPassColorAttachment<'_>>; 2] {
        let [direct, ambient] = load;
        [
            Some(onto(&self.direct, direct)),
            Some(onto(&self.ambient, ambient)),
        ]
    }
}

/// Develops pictures from an [`Exposure`].
pub struct Developer {
    occlusion: RenderPipeline,
    develop: RenderPipeline,
}

impl Developer {
    /// For four samples per pixel, and pictures in [`FORMAT`].
    pub fn multisampled(device: &Device) -> Self {
        let [occlusion, develop] = TARGET_WGSL;
        Self::with(device, [occlusion, develop], FORMAT, SHARE)
    }

    /// For one sample per pixel, and pictures in `format`.
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        Self::with(device, [OCCLUSION_WGSL, DEVELOP_WGSL], format, VISIBILITY)
    }

    fn with(
        device: &Device,
        wgsl: [&'static str; 2],
        format: TextureFormat,
        share: TextureFormat,
    ) -> Self {
        let [occlusion, develop] = wgsl;
        Self {
            occlusion: whole_view(device, occlusion, "occlusion", &[share], None),
            develop: whole_view(device, develop, "develop", &[format], None),
        }
    }

    /// Writes the picture to `output`. `camera` holds the [`CameraUniform`] that
    /// the scene was drawn with, and `mode` is its mode.
    pub fn record(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        camera: BufferBinding<'_>,
        mode: Mode,
        exposure: &Exposure,
        output: &TextureView,
    ) {
        self.record_with((device, encoder), camera, mode, exposure, output, |_| {});
    }

    /// Add world-space occlusion beside the screen-space estimate before
    /// developing the picture. Both estimates use the same depth buffer.
    pub fn record_with(
        &self,
        (device, encoder): (&Device, &mut CommandEncoder),
        camera: BufferBinding<'_>,
        mode: Mode,
        exposure: &Exposure,
        output: &TextureView,
        visibility: impl FnOnce(&mut CommandEncoder),
    ) {
        debug_assert_eq!(
            camera.size.map(BufferSize::get),
            Some(size_of::<CameraUniform>() as u64)
        );
        let run = |encoder: &mut CommandEncoder,
                   label,
                   pipeline: &RenderPipeline,
                   inputs: &[&TextureView],
                   output| {
            let camera = [BindingResource::Buffer(camera.clone())].into_iter();
            let camera = bind(device, &pipeline.get_bind_group_layout(0), camera);
            let inputs = inputs.iter().map(|view| BindingResource::TextureView(view));
            let inputs = bind(device, &pipeline.get_bind_group_layout(1), inputs);
            let clear = LoadOp::Clear(Color::TRANSPARENT);
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(onto(output, clear))],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &camera, &[]);
            pass.set_bind_group(1, &inputs, &[]);
            pass.draw(0..3, 0..1);
        };

        // Only the Beautiful view reads the shares.
        let Exposure {
            direct,
            ambient,
            depth,
            share,
        } = exposure;
        if mode == Mode::Beautiful {
            run(encoder, "Find open sky", &self.occlusion, &[depth], share);
            visibility(encoder);
        }
        let light = [direct, ambient, share];
        run(encoder, "Develop picture", &self.develop, &light, output);
    }
}

/// A target that a pass draws to and keeps.
pub fn onto(view: &TextureView, load: LoadOp<Color>) -> RenderPassColorAttachment<'_> {
    RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: Operations {
            load,
            store: StoreOp::Store,
        },
    }
}

/// Binds the resources to 0, 1 and so on.
pub fn bind<'a>(
    device: &Device,
    layout: &BindGroupLayout,
    resources: impl Iterator<Item = BindingResource<'a>>,
) -> BindGroup {
    let entries = (0..).zip(resources);
    let entries = entries.map(|(binding, resource)| BindGroupEntry { binding, resource });
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("Studio scene"),
        layout,
        entries: &entries.collect::<Vec<_>>(),
    })
}

/// A pipeline that runs a pixel shader once for every pixel.
pub fn whole_view(
    device: &Device,
    source: &'static str,
    fragment: &str,
    formats: &[TextureFormat],
    depth_stencil: Option<DepthStencilState>,
) -> RenderPipeline {
    let module = &device.create_shader_module(ShaderModuleDescriptor {
        label: Some(fragment),
        source: ShaderSource::Wgsl(source.into()),
    });
    let targets = formats.iter().map(|&format| Some(format.into()));
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(fragment),
        layout: None,
        vertex: VertexState {
            module,
            entry_point: Some("whole_view"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(FragmentState {
            module,
            entry_point: Some(fragment),
            targets: &targets.collect::<Vec<_>>(),
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}
