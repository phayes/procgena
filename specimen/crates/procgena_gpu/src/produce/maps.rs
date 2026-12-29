//! Paints the maps of one fruit or vegetable: its skin with every mark on it, the grain of its
//! stalk, the veins of its leaves and the flesh on its cuts. After ProcThreeTree 2.31.0,
//! `nature/produce-texture.js` and `maps.js`; see `fruit/LICENSE-TreeGen`.

use super::{
    figure::{Figure, decimal},
    marks::{Srgb, Stamp, marks},
    parts::{Cells, cells, colour},
};
use crate::flora_maps::GpuMaps;
use crate::painting::{FINISH, Finisher, PAINT, canvas, download, view};
use bytemuck::{Pod, Zeroable};
use procgena_flora::Maps;
use procgena_fruit::{CutKind, ProduceForm, ProduceOptions};
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock, PoisonError},
};
use wgpu::{util::DeviceExt, *};

const SKINS: &str = include_str!(concat!(env!("OUT_DIR"), "/produce_skins.wgsl"));
const GARDEN: &str = include_str!(concat!(env!("OUT_DIR"), "/produce_skins_garden.wgsl"));
const MARKS: &str = include_str!(concat!(env!("OUT_DIR"), "/produce_marks.wgsl"));
const COAT: &str = include_str!(concat!(env!("OUT_DIR"), "/produce_coat.wgsl"));
const FLESH: &str = include_str!(concat!(env!("OUT_DIR"), "/produce_flesh.wgsl"));

/// The shaders that paint the maps.
pub(crate) const SHADERS: [&str; 6] = [SKINS, GARDEN, MARKS, COAT, FLESH, FINISH];

/// `Look` in `produce_paint.wesl`.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Look {
    base: [f32; 3],
    roughness: f32,
    accent: [f32; 3],
    dirt: f32,
    skin: [f32; 4],
    flesh: [f32; 4],
    size: f32,
    split: f32,
    pad: [f32; 2],
}

/// One kind of drawing: its shader and its two entry points.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Brush {
    source: &'static str,
    vertex: &'static str,
    fragment: &'static str,
}
impl Brush {
    const fn new(source: &'static str, fragment: &'static str) -> Self {
        Self {
            source,
            vertex: "cover",
            fragment,
        }
    }

    /// Paints the skin of `form`.
    fn skin(form: ProduceForm) -> Self {
        use ProduceForm as F;
        let fruit = |entry| Self::new(SKINS, entry);
        let garden = |entry| Self::new(GARDEN, entry);
        match form {
            F::Apple => fruit("apple"),
            F::Pear => fruit("pear"),
            F::Peach => fruit("peach"),
            F::Orange | F::Lemon | F::Lime => fruit("citrus"),
            F::BananaHand | F::BananaFinger => fruit("banana"),
            F::Pineapple => fruit("pineapple"),
            F::Mango => fruit("mango"),
            F::Avocado => fruit("avocado"),
            F::Coconut => fruit("coconut"),
            F::Pomegranate => fruit("pomegranate"),
            F::Strawberry => fruit("strawberry"),
            F::Watermelon => fruit("watermelon"),
            F::Pumpkin => fruit("pumpkin"),
            F::Butternut => fruit("butternut"),
            F::Tomato => fruit("tomato"),
            F::Aubergine => fruit("aubergine"),
            F::Pepper => fruit("pepper"),
            F::Cucumber => fruit("cucumber"),
            F::Courgette => fruit("courgette"),
            F::Maize => garden("maize"),
            F::Potato => garden("potato"),
            F::Carrot => garden("carrot"),
            F::Beetroot => garden("beetroot"),
            F::Onion => garden("onion"),
            F::Garlic => garden("garlic"),
            F::Cabbage => garden("cabbage"),
            F::Broccoli => garden("broccoli"),
            F::Kiwi => fruit("kiwi"),
            F::DragonFruit => fruit("dragon_fruit"),
            F::Lychee => fruit("lychee"),
            F::Fig => fruit("fig"),
            F::Grapes => fruit("grapes"),
            F::Chilli => fruit("chilli"),
            F::BeanPod => fruit("bean_pod"),
            F::Leek => garden("leek"),
            F::Mushroom => garden("mushroom"),
        }
    }

    /// Paints the inside of `form`, or `None` for a heap, which can't be cut.
    fn flesh(form: ProduceForm) -> Option<Self> {
        use ProduceForm as F;
        let fragment = match form {
            F::Apple | F::Pear => "pome",
            F::Peach | F::Mango | F::Avocado | F::Lychee => "drupe",
            F::Orange | F::Lemon | F::Lime => "citrus",
            F::BananaFinger => "banana",
            F::Pineapple => "pineapple",
            F::Coconut => "coconut",
            F::Pomegranate => "pomegranate",
            F::Strawberry => "strawberry",
            F::Watermelon => "watermelon",
            F::Pumpkin | F::Butternut => "squash_flesh",
            F::Tomato => "tomato",
            F::Aubergine => "aubergine",
            F::Pepper => "pepper",
            F::Cucumber | F::Courgette => "gourd",
            F::Maize => "maize",
            F::Potato => "potato",
            F::Carrot => "carrot",
            F::Beetroot | F::Onion | F::Leek => "rings",
            F::Garlic => "garlic",
            F::Cabbage => "cabbage",
            F::Kiwi => "kiwi",
            F::DragonFruit => "dragon_fruit",
            F::Fig => "fig",
            F::Chilli => "chilli",
            F::BeanPod => "bean_pod",
            F::Mushroom => "mushroom",
            F::BananaHand | F::Broccoli | F::Grapes => return None,
        };
        Some(Self {
            source: FLESH,
            vertex: "cut_cover",
            fragment,
        })
    }
}

const STAMP: Brush = Brush {
    source: MARKS,
    vertex: "stamp",
    fragment: "mark",
};
const SKIN_COAT: Brush = Brush::new(COAT, "coat");
const STALK: Brush = Brush::new(COAT, "stalk");
const LEAF: Brush = Brush::new(COAT, "leaf");

/// Paints the maps of single pieces of fruit and vegetables.
///
/// Keep one for each device and use it for every piece: it compiles the
/// shaders of a form the first time that it paints one.
#[derive(Default)]
pub struct Painter {
    layouts: OnceLock<[BindGroupLayout; 2]>,
    pipelines: Mutex<HashMap<Brush, RenderPipeline>>,
    finisher: Finisher,
}

/// What one pass draws into, and where.
struct Canvas<'a> {
    targets: &'a [TextureView; 2],
    /// Left, top, width and height of the part that it may change.
    part: [u32; 4],
    /// Whether it keeps what is there already.
    keep: bool,
}

impl Painter {
    /// Records the commands that paint the maps of the piece `options`,
    /// which are [`texture_size`](ProduceOptions::texture_size) texels wide
    /// and high.
    ///
    /// The albedo and detail maps have all their smaller levels, the others
    /// have none. Every texel is opaque.
    ///
    /// # Errors
    ///
    /// Fails when `options` are invalid, or when the device doesn't support
    /// textures of this size.
    pub fn encode(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        options: &ProduceOptions,
    ) -> Result<GpuMaps, String> {
        options.validate().map_err(|e| e.to_string())?;
        let n = options.texture_size;
        if n > d.limits().max_texture_dimension_2d {
            return Err(format!("Unsupported map size {n}"));
        }
        let options = options.resolved();
        let figure = Figure::new(&options);
        let whole = options.cut.kind == CutKind::Whole;
        let cells = cells(options.form, !whole);
        let split = ((cells.skin[1] * 2.0 + cells.skin[3]) * f64::from(n)).round() as u32;
        let (shared, stamps) = self.inputs(d, &options, &figure, &cells, split);

        // The skin and the marks over it.
        let first = PAINT.map(|format| canvas(d, n, format));
        let paint = |e: &mut CommandEncoder,
                     brush,
                     targets: &[TextureView; 2],
                     part,
                     keep,
                     groups: &[&BindGroup],
                     draws| {
            let canvas = Canvas {
                targets,
                part,
                keep,
            };
            self.draw(d, e, brush, &canvas, groups, draws);
        };
        let skin = [0, 0, n, split];
        let groups = [&shared];
        paint(
            e,
            Brush::skin(options.form),
            &first,
            skin,
            false,
            &groups,
            [3, 1],
        );
        if stamps > 0 {
            paint(e, STAMP, &first, skin, true, &groups, [4, stamps]);
        }

        // Soil and shade over them, then the smaller parts beside the skin.
        let second = PAINT.map(|format| canvas(d, n, format));
        let painted = d.create_bind_group(&BindGroupDescriptor {
            label: Some("Painted skin"),
            layout: &self.layouts(d)[1],
            entries: &[view(0, &first[0]), view(1, &first[1])],
        });
        let coated = [&shared, &painted];
        paint(e, SKIN_COAT, &second, skin, false, &coated, [3, 1]);
        let wide = if whole { n / 2 } else { n / 4 };
        for (brush, left) in [(STALK, 0), (LEAF, wide)] {
            let part = [left, split, wide, n - split];
            paint(e, brush, &second, part, true, &coated, [3, 1]);
        }
        if let Some(flesh) = Brush::flesh(options.form).filter(|_| !whole) {
            paint(e, flesh, &second, [n / 2; 4], true, &groups, [3, 1]);
        }
        Ok(self.finisher.finish(d, e, n, &second))
    }

    /// Paints and submits the maps of the piece `options`, and returns views
    /// of the albedo, detail and normal maps, in that order.
    ///
    /// # Errors
    ///
    /// As for [`encode`](Self::encode).
    pub fn paint(
        &self,
        d: &Device,
        q: &Queue,
        options: &ProduceOptions,
    ) -> Result<[TextureView; 3], String> {
        let mut encoder = d.create_command_encoder(&Default::default());
        let maps = self.encode(d, &mut encoder, options)?;
        q.submit([encoder.finish()]);
        let maps = [maps.albedo, maps.detail, maps.normal];
        Ok(maps.map(|map| map.create_view(&Default::default())))
    }

    /// Paints the maps of the piece `options` and reads them back, with the
    /// smaller levels of the albedo.
    ///
    /// # Errors
    ///
    /// As for [`encode`](Self::encode), and when the device is lost.
    pub fn readback(
        &self,
        d: &Device,
        q: &Queue,
        options: &ProduceOptions,
    ) -> Result<Maps, String> {
        let mut encoder = d.create_command_encoder(&Default::default());
        let maps = self.encode(d, &mut encoder, options)?;
        download(d, q, encoder, &maps)
    }

    /// The settings that every brush reads, and the number of marks.
    fn inputs(
        &self,
        d: &Device,
        options: &ProduceOptions,
        figure: &Figure,
        cells: &Cells,
        split: u32,
    ) -> (BindGroup, u32) {
        let n = options.texture_size;
        let single = |x: [f64; 4]| x.map(|x| x as f32);
        let [base, accent] = [options.color, options.accent].map(srgb);
        let look = Look {
            base: base.map(|x| x as f32),
            roughness: options.roughness,
            accent: accent.map(|x| x as f32),
            dirt: decimal(options.dirt) as f32,
            skin: single(cells.skin),
            flesh: single(cells.flesh),
            size: n as f32,
            split: split as f32,
            pad: [0.0; 2],
        };
        let linear = |c| colour(c).map(|x| x as f32);
        let words = figure.words(
            linear(options.color),
            linear(options.accent),
            options.height,
        );

        // A binding can't be empty, so a skin without marks gets one that is never drawn.
        let mut stamps = marks(figure, base, accent, cells.skin, n);
        let count = stamps.len() as u32;
        if stamps.is_empty() {
            stamps.push(Stamp::zeroed());
        }
        let buffer = |contents: &[u8], usage| {
            d.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Produce painter"),
                contents,
                usage,
            })
        };
        let buffers = [
            buffer(bytemuck::cast_slice(&words), BufferUsages::STORAGE),
            buffer(bytemuck::bytes_of(&look), BufferUsages::UNIFORM),
            buffer(bytemuck::cast_slice(&stamps), BufferUsages::STORAGE),
        ];
        let entries: [_; 3] = std::array::from_fn(|i| BindGroupEntry {
            binding: i as u32,
            resource: buffers[i].as_entire_binding(),
        });
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: Some("Produce painter"),
            layout: &self.layouts(d)[0],
            entries: &entries,
        });
        (group, count)
    }

    /// The layouts of the settings and of a painted skin.
    fn layouts(&self, d: &Device) -> &[BindGroupLayout; 2] {
        self.layouts.get_or_init(|| {
            let layout = |entries: &[BindGroupLayoutEntry]| {
                d.create_bind_group_layout(&BindGroupLayoutDescriptor {
                    label: Some("Produce painter"),
                    entries,
                })
            };
            let entry = |binding, ty| BindGroupLayoutEntry {
                binding,
                visibility: ShaderStages::VERTEX_FRAGMENT,
                ty,
                count: None,
            };
            let buffer = |ty| BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            };
            let storage = buffer(BufferBindingType::Storage { read_only: true });
            let paint = BindingType::Texture {
                sample_type: TextureSampleType::Float { filterable: false },
                view_dimension: TextureViewDimension::D2,
                multisampled: false,
            };
            [
                layout(&[
                    entry(0, storage),
                    entry(1, buffer(BufferBindingType::Uniform)),
                    entry(2, storage),
                ]),
                layout(&[entry(0, paint), entry(1, paint)]),
            ]
        })
    }

    /// The compiled `brush`.
    fn pipeline(&self, d: &Device, brush: Brush) -> RenderPipeline {
        let mut pipelines = self
            .pipelines
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let make = || {
            let module = d.create_shader_module(ShaderModuleDescriptor {
                label: Some(brush.fragment),
                source: ShaderSource::Wgsl(brush.source.into()),
            });

            let layouts = self.layouts(d).each_ref().map(Some);
            let used = if brush.source == COAT { 2 } else { 1 };
            let layout = d.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some(brush.fragment),
                bind_group_layouts: &layouts[..used],
                ..Default::default()
            });

            // Marks lie over the colour and add to the relief.
            let blends = [
                BlendState::PREMULTIPLIED_ALPHA_BLENDING,
                BlendState {
                    color: ADD,
                    alpha: ADD,
                },
            ];
            let targets: [_; 2] = std::array::from_fn(|i| {
                Some(ColorTargetState {
                    format: PAINT[i],
                    blend: (brush == STAMP).then(|| blends[i]),
                    write_mask: ColorWrites::ALL,
                })
            });
            let strip = PrimitiveTopology::TriangleStrip;
            d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(brush.fragment),
                layout: Some(&layout),
                vertex: VertexState {
                    module: &module,
                    entry_point: Some(brush.vertex),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: PrimitiveState {
                    topology: strip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some(brush.fragment),
                    compilation_options: Default::default(),
                    targets: &targets,
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        pipelines.entry(brush).or_insert_with(make).clone()
    }

    /// Draws with `brush` in a pass of its own. `draws` is the number of corners and of copies.
    fn draw(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        brush: Brush,
        canvas: &Canvas,
        groups: &[&BindGroup],
        draws: [u32; 2],
    ) {
        let pipeline = self.pipeline(d, brush);
        let load = if canvas.keep {
            LoadOp::Load
        } else {
            LoadOp::Clear(Color::BLACK)
        };
        let attachments: Vec<_> = canvas
            .targets
            .iter()
            .map(|view| {
                Some(RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load,
                        store: StoreOp::Store,
                    },
                })
            })
            .collect();
        let mut pass = e.begin_render_pass(&RenderPassDescriptor {
            label: Some(brush.fragment),
            color_attachments: &attachments,
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        for (i, group) in groups.iter().enumerate() {
            pass.set_bind_group(i as u32, *group, &[]);
        }
        let [x, y, wide, high] = canvas.part;
        pass.set_scissor_rect(x, y, wide, high);
        let [corners, copies] = draws;
        pass.draw(0..corners, 0..copies);
    }
}

const ADD: BlendComponent = BlendComponent {
    src_factor: BlendFactor::One,
    dst_factor: BlendFactor::One,
    operation: BlendOperation::Add,
};

fn srgb(hex: u32) -> Srgb {
    [16, 8, 0].map(|shift| f64::from(hex >> shift & 255) / 255.0)
}
