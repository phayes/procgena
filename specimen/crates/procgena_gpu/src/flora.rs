//! Native growth on the device. Only a fixed-size recipe crosses the bus.
//! Capacities bound allocation; the compute passes own the live draw count.
use super::{Bounds, GpuMesh, Materials, Specimen, Vertex};
use procgena_flora::{FloraOptions, FloraRecipe, GameLevel, Settings, growth_settings};
use wgpu::{util::DeviceExt, *};

const SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/flora.wgsl"));
const AXIS_BYTES: u64 = 145 * 16 + 5 * 16;

// Twice the least common multiple of the authored grid sizes. In these
// units every half-ring and half-segment boundary is an integer. The largest
// shader product is 144 * 2 * GRID_SCALE and fits in u32.
const GRID_SCALE: u32 = 524_160;
// Keep each control independent. For example, 24 and 72 can disagree
// on the side of a shared boundary after multiplication in f64.
const RING_SIZES: &[u32] = &[3, 5, 7, 10, 16, 24, 28, 64, 104];
const CURVE_SIZES: &[u32] = &[3, 4, 6, 8, 10, 12, 16, 72, 144];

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

fn check_maps(o: &FloraOptions, limit: u32) -> Result<(), String> {
    for (name, foliage) in [("bark", false), ("foliage", true)] {
        let n = crate::flora_maps::size(o, foliage);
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
        let fern = !recipe.planes.is_empty();
        let mut p = growth_settings(&recipe);
        if fern {
            p.recipe = recipe;
        }
        let extra = (p.shoots as f64 * p.buds).ceil() as u32;
        let stride = if p.bush {
            2 + 6 * p.forks as u32
        } else {
            1 + p.forks as u32 * (1 + p.shoots as u32 + extra)
        };
        let axes = if fern {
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
            10 + p.branches as u32 * stride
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
            self.fern as u32,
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
            0,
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
        data.resize(data.len().next_multiple_of(4), 0);
        data
    }

    fn density(&self) -> f64 {
        let p = &self.p;
        if self.fern {
            return 0.;
        }
        p.density / p.leaf_spacing
            * p.spacing
            * if p.bush {
                17.
            } else if p.fir {
                9.
            } else {
                19.
            }
    }

    fn vertices(&self) -> [u32; 2] {
        let p = &self.p;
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
        let sprays = if p.bush {
            5
        } else {
            p.shoots as u64 + u64::from(self.extra)
        };
        let forks = p.forks as u64;
        let main = if p.bush {
            grid(1, 4, 5, 5) + grid(1, 10, 7, 5)
        } else {
            grid(1, 12, if p.close { 24 } else { 16 }, 5)
        };
        // Surface roots use fixed grids, independent of ring and path resolution.
        let roots = if p.bush {
            9 * grid(1, 8, 10, 0)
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
        let wood = grid(0, rows, cols, 0)
            + roots
            + p.branches as u64 * (main + forks * (grid(2, 6, 7, 0) + sprays * grid(3, 3, 3, 0)));
        let blades = |multiplier: f64| (1.25 * self.density() * multiplier + 0.0001).round() as u64;
        let per_fork = if p.bush {
            let bells = if p.shape == "bloom" && p.organ == "native" {
                60
            } else {
                0
            };
            5 * blades(1.26) + blades(0.97) + bells
        } else {
            sprays * blades(1.)
        };
        let leaves = p.branches as u64 * forks * per_fork;
        let foliage = if self.level == GameLevel::Full {
            leaves * if p.close { 24 } else { 12 }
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

pub struct Flora {
    layout: BindGroupLayout,
    kernels: [ComputePipeline; 9],
}
impl Flora {
    pub fn new(d: &Device) -> Self {
        let label = Some("Flora growth");
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label,
            source: ShaderSource::Wgsl(SOURCE.into()),
        });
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
        let kernels = [
            "start_tree",
            "grow_crown",
            "count_sprays",
            "rings",
            "unfold",
            "integrate",
            "grow_fern",
            "shade_canopy",
            "trunk_cache",
        ]
        .map(|name| {
            d.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(name),
                module: &module,
                entry_point: Some(name),
                layout: Some(&pipeline_layout),
                compilation_options: Default::default(),
                cache: None,
            })
        });
        Self { layout, kernels }
    }

    pub fn encode(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        spec: &Specimen,
        lower: bool,
    ) -> Result<GpuMesh, String> {
        let o = spec.options::<FloraRecipe>()?;
        let r = Request::new(&o, lower)?;
        check_maps(&o, d.limits().max_texture_dimension_2d)?;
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
            + if !r.fern && !r.p.bush && r.p.surface_roots > 0. {
                5
            } else {
                0
            };
        let args = buffer(
            16 + u64::from(slots) * 64,
            U::STORAGE | U::INDIRECT | U::COPY_SRC,
        );
        let paint = crate::flora_maps::settings(d, &o, false);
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
                pass.set_pipeline(&self.kernels[i]);
                pass.dispatch_workgroups(n, 1, 1);
            };
            if r.fern {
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
            run(7, count.div_ceil(64));
        }
        let key = serde_json::to_string(&o).map_err(|e| e.to_string())?;
        let materials = Materials {
            roughness: Some(r.p.roughness as f32),
            translucency: r.p.transmission as f32,
            // Negative projection scale marks tangent-space flora maps.
            projection: [-1., 0.],
            surface: (wood > 0).then(|| format!("flora/bark/{key}")),
            leaf: (leaves > 0).then(|| format!("flora/leaf/{key}")),
            cutoff: 0.43,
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
        let mut o = FloraRecipe::tg_english_oak_full().flora.clone();
        o.recipe.resolution = 512;
        o.recipe.bark_resolution = 1024;
        assert!(check_maps(&o, 1024).is_ok());
        assert!(check_maps(&o, 512).unwrap_err().contains("bark"));
        o.recipe.resolution = 2048;
        assert!(check_maps(&o, 1024).unwrap_err().contains("foliage"));
    }
}
