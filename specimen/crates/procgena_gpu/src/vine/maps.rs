//! Paints the maps of a vine: two leaves, a flower and a pale stem for each of its plants. After
//! ProcThreeTree 2.31.0, `hanging/texture.js`; see `flora/LICENSE-TreeGen`.

use super::shapes::margin;
use crate::flora_maps::GpuMaps;
use crate::painting::{Finisher, PAINT, canvas, cover, cover_pipeline, download};
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, vec2};
use procgena_flora::Maps;
use procgena_flora::vine::{VineOptions, VinePlant, VineTraits};
use std::sync::OnceLock;
use wgpu::{util::DeviceExt, *};

const PAINTER: &str = include_str!(concat!(env!("OUT_DIR"), "/vine_paint.wgsl"));

/// The shaders that paint the maps.
#[cfg(test)]
pub(super) const SHADERS: [&str; 2] = [PAINTER, crate::painting::FINISH];

/// The margin around each picture, as a share of its width.
pub(super) const MARGIN: f32 = 5.0 / 256.0;

/// The pictures along each side of the maps of a vine with this many plants, and the texels.
pub(super) const fn layout(plants: usize) -> (u32, u32) {
    match plants {
        0 | 1 => (2, 1024),
        2..=4 => (4, 1024),
        _ => (8, 2048),
    }
}

/// `Leaf` in `vine_paint.wesl`.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Leaf {
    base: [f32; 3],
    roughness: f32,
    vein: [f32; 3],
    rib: f32,
    margin: [f32; 4],
    patches: [f32; 4],
    streaks: [f32; 4],
    centre: [f32; 4],
    lines: [u32; 4],
}

/// `Line` in `vine_paint.wesl`.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Line {
    start: [f32; 2],
    way: [f32; 2],
    along: [f32; 2],
    wide: f32,
    length_squared: f32,
}
impl Line {
    /// Part of a vein `wide` at its start, from `along[0]` to `along[1]` of its length.
    fn new(from: Vec2, to: Vec2, wide: f32, along: [f32; 2]) -> Self {
        let way = to - from;
        Self {
            start: from.into(),
            way: way.into(),
            along,
            wide,
            length_squared: way.length_squared().max(1e-9),
        }
    }
}

/// Paints the maps of vines.
///
/// Keep one for each device and use it for every vine: it compiles its
/// shaders the first time that it paints.
#[derive(Default)]
pub struct Painter {
    pipeline: OnceLock<RenderPipeline>,
    finisher: Finisher,
}

impl Painter {
    /// Records the commands that paint the maps of the plants of `options`.
    /// They are square. The albedo and detail maps have all their smaller
    /// levels, the others have none. Every texel is opaque.
    ///
    /// # Errors
    ///
    /// Fails when `options` are invalid, or when the device doesn't support
    /// textures of this size.
    pub fn encode(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        options: &VineOptions,
    ) -> Result<GpuMaps, String> {
        options.validate()?;
        let plants: Vec<_> = options.mix.plants().map(|(plant, _)| plant).collect();
        let (side, size) = layout(plants.len());
        if size > d.limits().max_texture_dimension_2d {
            return Err(format!("Unsupported map size {size}"));
        }

        // The outline and the veins of each plant, then its flower.
        let mut lines = vec![];
        let leaves: Vec<_> = plants
            .iter()
            .flat_map(|plant| {
                let leaf = leaf(*plant, &mut lines);
                [leaf, flower(*plant, leaf, options.flower_colors.of(*plant))]
            })
            .collect();
        let buffer = |contents: &[u8], usage| {
            d.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Vine painter"),
                contents,
                usage,
            })
        };
        let atlas = [
            (size as f32).to_bits(),
            side,
            MARGIN.to_bits(),
            plants.len() as u32,
        ];
        let buffers = [
            buffer(bytemuck::cast_slice(&atlas), BufferUsages::UNIFORM),
            buffer(bytemuck::cast_slice(&leaves), BufferUsages::STORAGE),
            buffer(bytemuck::cast_slice(&lines), BufferUsages::STORAGE),
        ];
        let entries: [_; 3] = std::array::from_fn(|i| BindGroupEntry {
            binding: i as u32,
            resource: buffers[i].as_entire_binding(),
        });

        let pipeline = self.pipeline.get_or_init(|| {
            let module = d.create_shader_module(ShaderModuleDescriptor {
                label: Some("Vine painter"),
                source: ShaderSource::Wgsl(PAINTER.into()),
            });
            cover_pipeline(d, &module, "paint", &PAINT)
        });
        let painted = PAINT.map(|format| canvas(d, size, format));
        cover(d, e, pipeline, &painted.each_ref(), &entries);
        Ok(self.finisher.finish(d, e, size, &painted))
    }

    /// Paints and submits the maps of the vine `options`, and returns views
    /// of the albedo, detail and normal maps, in that order.
    ///
    /// # Errors
    ///
    /// As for [`encode`](Self::encode).
    pub fn paint(
        &self,
        d: &Device,
        q: &Queue,
        options: &VineOptions,
    ) -> Result<[TextureView; 3], String> {
        let mut encoder = d.create_command_encoder(&Default::default());
        let maps = self.encode(d, &mut encoder, options)?;
        q.submit([encoder.finish()]);
        let maps = [maps.albedo, maps.detail, maps.normal];
        Ok(maps.map(|map| map.create_view(&Default::default())))
    }

    /// Paints the maps of the vine `options` and reads them back, with the
    /// smaller levels of the albedo.
    ///
    /// # Errors
    ///
    /// As for [`encode`](Self::encode), and when the device is lost.
    pub fn readback(&self, d: &Device, q: &Queue, options: &VineOptions) -> Result<Maps, String> {
        let mut encoder = d.create_command_encoder(&Default::default());
        let maps = self.encode(d, &mut encoder, options)?;
        download(d, q, encoder, &maps)
    }
}

/// A colour in sRGB from 0 to 1.
fn srgb(hex: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| (hex >> shift & 255) as f32 / 255.0)
}

/// What the leaves of `plant` look like. Adds the lines of its outline and veins to `lines`.
fn leaf(plant: VinePlant, lines: &mut Vec<Line>) -> Leaf {
    let traits = plant.traits();
    let optional = |hex: Option<u32>| {
        let [r, g, b] = srgb(hex.unwrap_or(0));
        [r, g, b, if hex.is_some() { 1.0 } else { 0.0 }]
    };

    // Once around, down the right side and up the left.
    let right = margin(traits);
    let left = right.iter().rev().skip(1).map(|p| vec2(-p.x, p.y));
    let outline: Vec<_> = right.iter().copied().chain(left).collect();
    let first = lines.len() as u32;
    lines.extend(
        outline
            .windows(2)
            .map(|w| Line::new(w[0], w[1], 0.0, [0.0; 2])),
    );

    let (main, side) = veins(traits, &outline);
    let main_at = lines.len() as u32;
    lines.extend(main);
    let side_at = lines.len() as u32;
    lines.extend(side);
    Leaf {
        base: srgb(traits.leaf),
        roughness: traits.roughness,
        vein: srgb(traits.vein),
        rib: traits.rib,
        margin: optional(traits.margin),
        patches: optional(traits.patch),
        streaks: optional(traits.splash),
        centre: [0.0; 4],
        lines: [first, main_at, side_at, lines.len() as u32],
    }
}

/// What the flowers of `plant` look like, whose leaves look like `leaf`. Bracts are leaves in the
/// colour of the flower.
fn flower(plant: VinePlant, leaf: Leaf, colour: Option<u32>) -> Leaf {
    let (Some(own), Some(colour)) = (plant.traits().flower, colour) else {
        return leaf;
    };
    let base = srgb(colour);
    let dark = base.map(|c| c * 0.72);
    let [r, g, b] = own.eye.map_or(dark, srgb);
    Leaf {
        base,
        roughness: 0.7,
        vein: dark,
        rib: 0.55,
        centre: [r, g, b, super::form(own.form) as f32],
        ..leaf
    }
}

/// The main veins, from the stalk to each lobe, and the side veins, which leave them at an angle
/// and curve towards the tip.
fn veins(traits: &VineTraits, outline: &[Vec2]) -> (Vec<Line>, Vec<Line>) {
    let corners = traits.outline;
    let base = vec2(0.0, corners[corners.len() - 1][1]);
    let tip = vec2(0.0, corners[0][1]);
    let lobes = traits
        .lobes
        .iter()
        .flat_map(|[x, y]| [vec2(-x, *y), vec2(*x, *y)]);
    let mut main = vec![];
    let mut side = vec![];
    for lobe in std::iter::once(tip).chain(lobes) {
        let to = lobe * vec2(0.97, 0.985);
        let way = (to - base).normalize();
        let bow = 0.05 * if lobe.x == 0.0 { 0.0 } else { lobe.x.signum() };
        let path = |t: f32| {
            base.lerp(to, t) + bow * (std::f32::consts::PI * t).sin() * vec2(way.y, -way.x)
        };
        main.extend((0..8u8).map(|i| {
            let [a, b] = [i, i + 1].map(|i| f32::from(i) / 8.0);
            Line::new(path(a), path(b), 0.009, [a, b])
        }));
        for i in 0..traits.ribs {
            for turn in [-1.0, 1.0] {
                let t = 0.12 + 0.72 * (i as f32 + 0.125 * turn + 0.35) / traits.ribs as f32;
                let mut p = path(t);
                let mut angle = way.x.atan2(way.y) + turn * (0.95 - 0.15 * t);
                for k in 0..9u8 {
                    let next = p + 0.05 * vec2(angle.sin(), angle.cos());
                    if !contains(outline, next) {
                        break;
                    }
                    let along = [k, k + 1].map(|k| f32::from(k) / 9.0);
                    side.push(Line::new(p, next, 0.0035, along));
                    p = next;
                    angle -= turn * 0.055;
                }
            }
        }
    }
    (main, side)
}

/// Whether `p` is inside a closed outline.
fn contains(outline: &[Vec2], p: Vec2) -> bool {
    outline.windows(2).fold(false, |within, w| {
        let [a, b] = [w[0], w[1]];
        let crosses =
            (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x;
        within != crosses
    })
}
