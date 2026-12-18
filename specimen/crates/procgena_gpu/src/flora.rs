//! Native growth on the device. Only a fixed-size recipe crosses the bus.
//! Capacities bound allocation; the compute passes own the live draw count.
use super::{Bounds, GpuMesh, Materials, Specimen, Vertex};
use procgena_flora::{FloraOptions, FloraRecipe, GameLevel, Settings, growth_settings};
use procgena_texture::TextureOptions;
use std::sync::OnceLock;
use wgpu::{util::DeviceExt, *};

mod plants;
mod woody;

pub(crate) const SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/flora.wgsl"));
pub(crate) const BOTANICAL: &str = include_str!(concat!(env!("OUT_DIR"), "/flora_plants.wgsl"));
const AXIS_BYTES: u64 = 145 * 16 + 5 * 16;

// Twice the least common multiple of the authored grid sizes. In these
// units every half-ring and half-segment boundary is an integer. The largest
// shader product is 144 * 2 * GRID_SCALE and fits in u32.
const GRID_SCALE: u32 = 5_765_760;
// Keep each control independent. For example, 24 and 72 can disagree
// on the side of a shared boundary after multiplication in f64.
const RING_SIZES: &[u32] = &[3, 4, 5, 6, 7, 8, 9, 10, 12, 14, 15, 16, 24, 26, 28, 64, 104];
const CURVE_SIZES: &[u32] = &[
    2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 13, 14, 15, 16, 18, 21, 22, 24, 72, 144,
];

fn resolution(value: f64, sizes: &[u32]) -> u32 {
    let ticks = (value * f64::from(GRID_SCALE)).floor() as u32;
    // At an exact boundary the f64 multiply above and the reference's
    // multiply by the nominal size can round in opposite directions.
    for &n in sizes {
        let gpu = (ticks * n + GRID_SCALE / 2) / GRID_SCALE;
        let reference = (value * f64::from(n)).round() as u32;
        if gpu < reference {
            return ticks + 1;
        }
        if gpu > reference {
            return ticks - 1;
        }
    }
    ticks
}

fn check_maps(o: &FloraOptions, bark: Option<&TextureOptions>, limit: u32) -> Result<(), String> {
    for (name, foliage) in [("bark", false), ("foliage", true)] {
        let n = crate::flora_maps::size(o, bark, foliage);
        if n < 8 || !n.is_power_of_two() || n > limit {
            return Err(format!(
                "Invalid flora {name} map size {n}. Expected a power of two from 8 to {limit}."
            ));
        }
    }
    Ok(())
}

struct Request {
    p: Settings,
    level: GameLevel,
    factor: f64,
    axes: u32,
    stride: u32,
    extra: u32,
    fern: bool,
    plant: bool,
    // Lower fern cards sample the same atlas as the full specimen.
    patch_atlas: bool,
}
impl Request {
    fn new(o: &FloraOptions, lower: bool) -> Result<Self, String> {
        let level = o.level(lower);
        let mut recipe = o.validated_recipe()?;
        if level != GameLevel::Full {
            recipe.detail = "balanced".into();
        }
        let plant = plants::supports(&recipe);
        let fern = plant || !recipe.planes.is_empty();
        let mut p = growth_settings(&recipe);
        if fern {
            p.recipe = recipe;
        }
        let extra = (p.shoots as f64 * p.buds).ceil() as u32;
        let stride = if fern { 0 } else { woody::stride(&p, extra) };
        let axes = if plant {
            plants::axes(&p)
        } else if fern {
            let abundance = match p.variant.as_str() {
                "lush" => 1.32,
                "sparse" => 0.55,
                _ => 1.,
            };
            if p.close {
                ((p.density * 21. * abundance + 1e-5).round() as u32).max(1)
            } else {
                4
            }
        } else {
            10 + woody::basal(&p) + p.branches as u32 * stride
        };
        let factor = match level {
            GameLevel::Full => 1.,
            GameLevel::Game => 0.12,
            GameLevel::Mobile => 0.028,
        };
        Ok(Self {
            p,
            level,
            factor,
            axes,
            stride,
            extra,
            fern,
            plant,
            patch_atlas: fern && o.recipe.detail == "closeup",
        })
    }

    // Match Settings in flora_common.wesl. Vectors begin at a 16-byte boundary.
    fn words(&self) -> Vec<u32> {
        let p = &self.p;
        let arrangement = match p.arrangement.as_str() {
            "alternate" => 1,
            "opposite" => 2,
            "whorled" => 3,
            "spiral" => 4,
            _ => 0,
        };
        let mut data = vec![
            p.seed,
            p.branches as u32,
            p.forks as u32,
            p.shoots as u32,
            self.axes,
            self.stride,
            self.level as u32,
            (p.close || self.patch_atlas) as u32,
            p.bush as u32,
            p.fir as u32,
            p.conifer() as u32,
            p.native_fir() as u32,
            p.narrow as u32,
            (p.habit == "windswept") as u32,
            (p.shape == "bloom") as u32,
            (p.organ == "native") as u32,
            (p.organ == "none") as u32,
            (p.variant == "sparse") as u32,
            arrangement,
            p.whorl_size as u32,
            (p.bark_type == "ringed") as u32,
            matches!(p.bark_type.as_str(), "paper" | "ringed") as u32,
            self.fern as u32 + self.plant as u32,
            self.extra,
        ];
        let bits = |v: f64| (v as f32).to_bits();
        data.extend(
            [
                p.height,
                p.radius,
                p.spread,
                p.lean,
                p.flare,
                p.bend,
                p.twist,
                p.lift,
                p.trunk_noise,
                p.trunk_noise_scale,
                p.trunk_smooth,
                p.tip_radius,
                p.droop,
                p.start,
                p.irregularity,
                p.density,
                p.width(),
                p.leaf_spacing,
                p.leaf_size,
                p.spacing,
                p.shoot_length,
                p.variation,
                p.leaf_fold,
                p.leaf_cup,
                p.leaf_twist,
                p.leaf_curl,
                p.lateral,
                p.buds,
            ]
            .map(bits),
        );
        data.extend([
            resolution(p.ring_res, RING_SIZES),
            resolution(p.curve_res, CURVE_SIZES),
        ]);
        data.extend(
            [
                p.bark_scale,
                p.twig_smooth,
                p.bark_transition,
                p.weathering,
                self.factor,
                0.,
            ]
            .map(bits),
        );
        for colour in [p.leaf_colour, p.tip_colour, p.young] {
            data.extend(colour.extend(0.).to_array().map(bits));
        }
        // The scalar after young occupies the fourth lane of that vector.
        data.pop();
        data.extend(
            [
                p.surface_roots,
                p.groove_scale,
                p.groove_depth,
                p.grain_lean,
                p.scars,
            ]
            .map(bits),
        );
        data.extend([
            (p.bark_type == "scaly") as u32,
            bits(p.frond_width),
            bits(p.frond_arch),
            bits(p.unfurl),
            match p.variant.as_str() {
                "sparse" => 1,
                "lush" => 2,
                "dry" => 3,
                "unfurling" => 4,
                _ => 0,
            },
            u32::from(p.tip_radius > 0.027),
            u32::from(p.grounded()),
            match p.planes.as_str() {
                "hash" => 4,
                "flat" => 1,
                "cross" => 2,
                _ => 3,
            },
        ]);
        // A one-ulp change at a half-integer spray count would advance all
        // subsequent draws. Supply both halves of the three density scales.
        let base = self.density();
        for value in [
            base,
            base * if p.variant == "sparse" {
                0.43 * 1.26
            } else {
                1.26
            },
            base * 0.97,
        ] {
            let hi = value as f32;
            data.extend([hi.to_bits(), bits(value - f64::from(hi))]);
        }
        // The plant block starts on a vec4 boundary.
        data.resize(92, 0);
        data.extend(if self.plant {
            plants::words(p)
        } else {
            [0; 32]
        });
        woody::pack(p, &mut data);
        data.resize(data.len().next_multiple_of(4), 0);
        data
    }

    fn density(&self) -> f64 {
        let p = &self.p;
        if self.fern {
            return 0.;
        }
        woody::density(p)
    }

    fn vertices(&self) -> [u32; 2] {
        let p = &self.p;
        if self.plant {
            return [0, plants::vertices(p, self.level, self.axes)];
        }
        if self.fern {
            return [
                0,
                if p.close {
                    // One stem, a curled tip, and at most 33 pinna pairs.
                    self.axes
                        .saturating_mul((28 * 5 + 38 * 6 + 66 * 10 * 2) * 6)
                } else {
                    4 * 6
                },
            ];
        }
        let grid = |level: usize, rows: u64, cols: u64, extra: u64| {
            if level == 3 && self.level == GameLevel::Mobile {
                return 0;
            }
            let step = self.factor.sqrt();
            let rows = ((rows as f64 * p.curve_res).round() as u64).max(2) + extra;
            let cols = ((cols as f64 * p.ring_res).round() as u64).max(3);
            let h = ((rows as f64 * step).round() as u64)
                .max([9, 3, 1, 1][level])
                .min(rows);
            let w = ((cols as f64 * step).round() as u64)
                .max([8, 5, 3, 3][level])
                .min(cols);
            h * w * 6 + if p.tip_radius > 0.027 { 3 * w } else { 0 }
        };
        let (rows, cols) = match (p.bush, p.close) {
            (true, true) => (16, 28),
            (true, false) => (8, 16),
            (false, true) => (144, 104),
            (false, false) => (72, 64),
        };
        // Surface roots use fixed grids, independent of ring and path resolution.
        let roots = if !p.grounded() {
            let anchors = if woody::cane(p) {
                0
            } else if p.palm {
                5
            } else {
                9
            };
            anchors * grid(1, 8, 10, 0)
        } else if p.surface_roots > 0. {
            let (h, w) = match (self.level, p.close) {
                (GameLevel::Full, true) => (24, 16),
                (GameLevel::Full, false) => (16, 12),
                _ => (6, 4),
            };
            (9 * h * w + 5 * 8 * 8) * 6
        } else {
            9 * 8 * 10 * 6
        };
        let branches = p.branches as u64;
        let forks = p.forks as u64;
        let sprays = p.shoots as u64 + u64::from(self.extra);
        let blades = |multiplier: f64| (1.25 * self.density() * multiplier + 0.0001).round() as u64;
        let shoots = |rows, cols| grid(3, rows, cols, 0);
        let branch = |rows, cols| grid(2, rows, cols, 0);
        let main = |rows, cols| grid(1, rows, cols, 5);
        let rosette = u64::from(woody::rosette(p));
        let fracture = main(8, 10) + 4 * branch(3, 4);
        // Each alternative covers one main limb, including all of its
        // possible shoots. Sparse axes and unopened buds reserve no draws.
        let (per_limb, blades_per_limb) = if p.palm {
            (main(22, 7), 2 * u64::from(woody::frond_pairs(p)).max(1))
        } else if p.bush || woody::cane(p) {
            let count = if woody::cane(p) {
                7
            } else {
                u64::from(woody::shrub_shoots(p))
            };
            let bells = u64::from(woody::shrub_flowers(p));
            let flowers = bells
                * if matches!(woody::shrub_bloom(p),1..=3|15..=18|23) {
                    2
                } else {
                    count
                };
            let kids = if woody::cane(p) {
                branch(6, 6) + count * shoots(4, 4)
            } else {
                branch(6, 5) + count * shoots(3, 3)
            };
            (
                main(4, 5) + main(10, 8) + forks * kids,
                if woody::cane(p) {
                    (forks * (1 + count) + 1) * (2 + (p.density * 13.).round() as u64).max(16)
                } else {
                    forks * (count * blades(1.26) + blades(0.97) + flowers)
                },
            )
        } else if p.habit == "pollarded" {
            (
                main(9, 12) + 6 * (branch(7, 6) + 4 * shoots(4, 4)),
                6 * (blades(2.44) + 4 * blades(0.93)),
            )
        } else {
            match p.species.as_str() {
                "Cabbage Tree" | "Joshua Tree" => {
                    (main(9, 9) + forks * branch(6, 7), (forks + 1) * rosette)
                }
                "Quiver Tree" => (15 * main(5, 7), 8 * rosette),
                "Dragon's Blood Tree" => {
                    (main(9, 10) + 4 * forks * branch(4, 6), 2 * forks * rosette)
                }
                "Monkey Puzzle" => (
                    main(21, 8) + forks * branch(8, 5),
                    ((21 + 8 * forks) as f64 * 8. * p.density * p.spacing).ceil() as u64
                        + 1
                        + forks,
                ),
                "Norfolk Island Pine" => (
                    main(15, 8) + 2 * forks * branch(5, 4),
                    2 * forks * blades(1.15),
                ),
                "Paraná Pine" => (
                    main(15, 8) + 2 * forks * (branch(5, 4) + 3 * shoots(3, 3)),
                    6 * forks * blades(1.).max((18. * p.density * p.spacing).ceil() as u64),
                ),
                "Monterey Cypress" => (
                    main(16, 26) + forks * (branch(8, 8) + 9 * shoots(4, 3)),
                    9 * forks * blades(1.14),
                ),
                _ => {
                    let rows = if p.branching == "continuation" {
                        6
                    } else if woody::hanging(p) || p.species == "Silver Birch" {
                        8
                    } else {
                        3
                    };
                    let branches = main(12, if p.close { 24 } else { 16 })
                        + forks
                            * (branch(6, 7)
                                + sprays * shoots(rows, 3)
                                + u64::from(woody::spines(p)) * shoots(2, 4));
                    let aerial = match p.species.as_str() {
                        "Indian Banyan" => 4 * main(10, 8),
                        "Loop-root Mangrove" => branch(12, 7),
                        _ => 0,
                    };
                    let flowers = u64::from(woody::tree_flowers(p));
                    let organs = match woody::organ(p) {
                        4 => {
                            let blooms = |stations: u64| {
                                (p.density * stations as f64 * 1.43).round() as u64 * 6
                            };
                            blooms(13)
                                + forks
                                    * (blooms(7) + sprays * blooms(if rows > 3 { 9 } else { 4 }))
                        }
                        5 => forks * (1 + sprays.div_ceil(2)) * flowers,
                        10 => 0,
                        _ => forks * sprays * flowers,
                    };
                    let blades_per_shoot = if p.branching == "continuation" {
                        10
                    } else if woody::trumpet(p) {
                        (6. * p.density * p.spacing).ceil() as u64
                    } else {
                        blades(woody::spray(p))
                    };
                    (
                        branches + aerial,
                        forks * sprays * blades_per_shoot + organs,
                    )
                }
            }
        };
        // Additional stems use an independent 24 by 16 grid and the
        // trunk's minimum detail, without a second surface cache.
        let stems = p.stems.saturating_sub(1);
        let basal = u64::from(stems) * grid(0, 24, 16, 0)
            + u64::from(woody::basal(p) - stems)
                * if matches!(p.species.as_str(), "Grey Mangrove" | "Black Mangrove")
                    && p.habit != "uprooted"
                {
                    // Two leaders, all other auxiliary axes are short pencil roots.
                    branch(4, 5) + (main(15, 12) * 2).div_ceil(172)
                } else {
                    main(24, 16)
                };
        let wood = grid(0, rows, cols, 0)
            + woody::peel_vertices(p)
            + roots
            + basal
            + branches * per_limb.max(fracture);
        let leaves = branches * blades_per_limb
            + if matches!(p.species.as_str(), "Joshua Tree" | "Cabbage Tree")
                && p.habit != "pollarded"
            {
                rosette
            } else {
                0
            };
        let foliage = if p.host["settings"]["shape"] == "pleated" && p.shape == "pleated" {
            let (ribs, rows) = match (self.level, p.close) {
                (GameLevel::Full, true) => (96, 8),
                (GameLevel::Full, false) => (48, 5),
                (GameLevel::Game, _) => (16, 3),
                (GameLevel::Mobile, _) => (8, 2),
            };
            branches * ribs * rows * 6
        } else if self.level == GameLevel::Full || p.branching == "continuation" {
            leaves
                * if p.uses_card() {
                    6
                } else if p.close {
                    24
                } else {
                    12
                }
        } else {
            ((leaves as f64 * 1.3 * self.factor.powf(0.65)).ceil() as u64 + 32) * 6
        };
        [wood, foliage].map(|v| u32::try_from(v).unwrap_or(u32::MAX))
    }
}

/// Upper vertex capacities for bark and foliage and a conservative local
/// sphere for instancing before device-generated bounds are available.
pub fn flora_limits(o: &FloraOptions, lower: bool) -> ([u32; 2], [f32; 3], f32) {
    let Ok(req) = Request::new(o, lower) else {
        return ([0, 0], [0.; 3], 0.);
    };
    let h = req.p.height as f32;
    (
        req.vertices(),
        [0., h * 0.5, 0.],
        h * (1.5 + req.p.lean.abs() as f32 + req.p.spread as f32),
    )
}

const ENTRIES: [&str; 28] = [
    "start_tree",
    "grow_crown",
    "count_sprays",
    "rings",
    "unfold",
    "integrate",
    "grow_fern",
    "shade_canopy",
    "trunk_cache",
    "finish_plants",
    "grow_meadow",
    "grow_flowers",
    "grow_crops",
    "grow_ferns",
    "grow_cactus",
    "grow_succulent",
    "grow_bamboo",
    "grow_tropical",
    "grow_moss",
    "grow_ground",
    "grow_plantation",
    "grow_carnivore",
    "grow_water",
    "grow_water",
    "grow_climber",
    "grow_berries",
    "grow_epiphyte",
    "grow_marsh",
];
// The two water families share an entry point. Indices after the
// finishing pass are the botanical family codes from plants::family.
const FINISH_PLANTS: usize = 9;
pub struct Flora {
    layout: BindGroupLayout,
    pipeline_layout: PipelineLayout,
    modules: [OnceLock<ShaderModule>; 2],
    kernels: [OnceLock<ComputePipeline>; ENTRIES.len()],
}
impl Flora {
    pub fn new(d: &Device) -> Self {
        let label = Some("Flora growth");
        let entries: [_; 8] = std::array::from_fn(|i| BindGroupLayoutEntry {
            binding: i as u32,
            visibility: ShaderStages::COMPUTE,
            ty: BindingType::Buffer {
                ty: BufferBindingType::Storage {
                    read_only: i == 0 || i == 6,
                },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        });
        let layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label,
            entries: &entries,
        });
        let pipeline_layout = d.create_pipeline_layout(&PipelineLayoutDescriptor {
            label,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        Self {
            layout,
            pipeline_layout,
            modules: Default::default(),
            kernels: Default::default(),
        }
    }

    fn pipeline(&self, d: &Device, i: usize) -> &ComputePipeline {
        self.kernels[i].get_or_init(|| {
            let plants = i >= FINISH_PLANTS;
            let module = self.modules[plants as usize].get_or_init(|| {
                let source = if plants { BOTANICAL } else { SOURCE };
                d.create_shader_module(ShaderModuleDescriptor {
                    label: Some("Flora growth"),
                    source: ShaderSource::Wgsl(source.into()),
                })
            });
            d.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(ENTRIES[i]),
                module,
                entry_point: Some(ENTRIES[i]),
                layout: Some(&self.pipeline_layout),
                compilation_options: Default::default(),
                cache: None,
            })
        })
    }

    /// Records the commands that grow the plant in `spec`, at its lower
    /// level when `lower` is set. `bark` is the texture that the plant's
    /// `bark_texture` names, which shapes the trunk's relief and sets the
    /// bark map's size; with `None` the species bark does.
    pub fn encode(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        spec: &Specimen,
        bark: Option<&TextureOptions>,
        lower: bool,
    ) -> Result<GpuMesh, String> {
        let o = spec.options::<FloraRecipe>()?;
        let r = Request::new(&o, lower)?;
        check_maps(&o, bark, d.limits().max_texture_dimension_2d)?;
        let [wood, leaves] = r.vertices();
        let count = wood.saturating_add(leaves);
        let bytes = u64::from(count) * size_of::<Vertex>() as u64;
        let axis_bytes = if r.fern {
            AXIS_BYTES
        } else {
            AXIS_BYTES * u64::from(r.axes)
        };
        let samples = if r.fern {
            64
        } else {
            64 * (1 + (104. * r.p.ring_res).ceil().max(3.) as u64)
                * (1 + (144. * r.p.curve_res).ceil().max(2.) as u64)
        };
        let l = d.limits();
        if r.axes > 65530
            || count == 0
            || bytes.max(axis_bytes).max(samples)
                > l.max_storage_buffer_binding_size.min(l.max_buffer_size)
            || count.div_ceil(64).max(r.axes) > l.max_compute_workgroups_per_dimension
        {
            return Err(format!(
                "Flora needs {count} vertices. Reduce the mesh detail or density."
            ));
        }
        use BufferUsages as U;
        let buffer = |size, usage| {
            d.create_buffer(&BufferDescriptor {
                label: Some("Flora"),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let params = d.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Growth recipe"),
            contents: bytemuck::cast_slice(&r.words()),
            usage: U::STORAGE,
        });
        let axes = buffer(axis_bytes, U::STORAGE);
        let density = buffer(48 * 48 * 48 * 4, U::STORAGE);
        let vertices = buffer(bytes, U::STORAGE | U::VERTEX | U::COPY_SRC);
        let bounds = Bounds::default().buffer(d);
        // The draw command and the specimen's rig share a storage binding.
        let slots = 1
            + r.axes
            + if !r.fern && r.p.grounded() && r.p.surface_roots > 0. {
                5
            } else {
                0
            };
        let args = buffer(
            16 + u64::from(slots) * 64,
            U::STORAGE | U::INDIRECT | U::COPY_SRC,
        );
        let paint = crate::flora_maps::settings(d, &o, bark, false);
        let trunk = buffer(samples, U::STORAGE);
        let resources = [
            &params, &axes, &vertices, &bounds, &args, &density, &paint, &trunk,
        ];
        let entries: [_; 8] = std::array::from_fn(|i| BindGroupEntry {
            binding: i as u32,
            resource: resources[i].as_entire_binding(),
        });
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: Some("Flora growth"),
            layout: &self.layout,
            entries: &entries,
        });
        {
            let mut pass = e.begin_compute_pass(&Default::default());
            pass.set_bind_group(0, &group, &[]);
            let mut run = |i: usize, n: u32| {
                pass.set_pipeline(self.pipeline(d, i));
                pass.dispatch_workgroups(n, 1, 1);
            };
            if r.plant {
                let info = procgena_flora::profile(&r.p.species).expect("validated plant profile");
                let family = plants::family(info) as usize;
                run(FINISH_PLANTS + family, r.axes);
            } else if r.fern {
                run(6, r.axes);
            } else {
                run(0, 1);
                run(1, r.p.branches as u32);
                run(2, 1);
                run(8, 1);
                run(3, r.axes);
                run(4, r.axes.div_ceil(32));
                run(5, 1);
            }
            run(if r.plant { FINISH_PLANTS } else { 7 }, count.div_ceil(64));
        }
        let key = serde_json::to_string(&o).map_err(|e| e.to_string())?;
        let materials = Materials {
            roughness: Some(r.p.roughness as f32),
            translucency: r.p.transmission as f32,
            // Negative projection scale marks tangent-space flora maps.
            projection: [-1., 0.],
            surface: (wood > 0).then(|| {
                if o.bark_texture.is_empty() {
                    format!("flora/bark/{key}")
                } else {
                    format!("texture/{}", o.bark_texture)
                }
            }),
            leaf: (leaves > 0).then(|| {
                if r.p.uses_card() {
                    format!("tree/leaves/{}-color-bc7.ktx2", r.p.leaf_card)
                } else {
                    format!("flora/leaf/{key}")
                }
            }),
            cutoff: if r.p.uses_card() { 0.5 } else { 0.43 },
            ..Default::default()
        };
        Ok(GpuMesh {
            vertices,
            vertex_count: count,
            indirect: Some(args),
            bounds,
            materials,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_rounding_matches_reference_across_half_steps() {
        for sizes in [RING_SIZES, CURVE_SIZES] {
            for &n in sizes {
                for k in 0..2 * n {
                    let tie = (f64::from(k) + 0.5) / f64::from(n);
                    for value in [tie.next_down(), tie, tie.next_up()] {
                        let ticks = resolution(value, sizes);
                        for &base in sizes {
                            assert_eq!(
                                (ticks * base + GRID_SCALE / 2) / GRID_SCALE,
                                (f64::from(base) * value).round() as u32,
                                "base {base}, resolution {value}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn map_limits_apply_to_both_materials() {
        let mut o = crate::test_library::flora("tg_english_oak_full")
            .flora
            .clone();
        o.recipe.resolution = 512;
        o.recipe.bark_resolution = 1024;
        assert!(check_maps(&o, None, 1024).is_ok());
        assert!(check_maps(&o, None, 512).unwrap_err().contains("bark"));
        o.recipe.resolution = 2048;
        assert!(check_maps(&o, None, 1024).unwrap_err().contains("foliage"));
    }
}
