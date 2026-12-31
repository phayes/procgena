//! Negotiate a finite stencil for the authored transitions. A GPU lane
//! applies the matching landform pair and hard constraints at each sample.
use super::*;
use crate::{
    BlendedLand, EcotopePlacement, PlacementArea, PlacementInput,
    coverage::{Transition, place_resolved, transitions},
    land::offers,
};
use glam::{DVec2, Vec2};
use procgena_core::{FlatGround, RegionId};
use procgena_terrain::{Flags, Labels, Landform, RegionKey};
use procgena_terrain_gpu::{AreaSample, SAMPLE_BLOCK};

pub(super) fn flag_bits(flags: Flags) -> u32 {
    Flags::NAMED
        .iter()
        .enumerate()
        .fold(0, |v, (i, (flag, _))| {
            v | (u32::from(flags.contains(*flag)) << i)
        })
}

pub(super) fn accepted(field: &Transition<'_>) -> u32 {
    Landform::ALL.into_iter().fold(0, |v, f| {
        v | (u32::from(field.rule.accepts(f)) << (f as u32))
    })
}

#[derive(Clone, Copy)]
pub(super) struct Grid {
    pub size: [u32; 2],
    pub first: DVec2,
    pub step: f64,
}

/// Lists the neighbours that influence density near a landform boundary. Grid
/// points are `step` metres apart. Each offset is followed by the blend weight
/// for every pair of local and neighbouring landforms.
pub(super) fn stencil(field: &Transition<'_>, step: f64) -> Vec<u32> {
    let rule = field.rule;
    let mut taps = Vec::<u32>::new();
    if field.width <= 0.5 * step || rule.landforms.is_empty() {
        return taps;
    }
    let stride = (field.width / (4. * step)).ceil().clamp(1., 1_000_000.) as i32;
    let accepted = Landform::ALL.map(|f| rule.accepts(f));
    let agreements = Landform::ALL.map(|here| {
        Landform::ALL.map(|there| field.agreement(here, there, accepted[here as usize]))
    });
    for dz in -4..=4 {
        for dx in -4..=4 {
            let offset = glam::IVec2::new(dx, dz) * stride;
            let distance = (offset.as_dvec2().length() - 0.5 * f64::from(stride)) * step;
            if distance >= field.width || distance <= 0. {
                continue;
            }
            taps.extend(offset.as_uvec2().to_array());
            for (a, row) in agreements.iter().enumerate() {
                for (b, agreement) in row.iter().enumerate() {
                    let w = if accepted[a] == accepted[b] {
                        0.
                    } else {
                        agreement.share(-distance)
                    };
                    taps.push(w.to_bits());
                }
            }
        }
    }
    taps
}

impl Engine {
    /// Computes the rule’s placement density at each grid point using the
    /// ground `samples` and the [`stencil`] in `taps`.
    ///
    /// With `hard_constraints` off, only landforms and the rule’s weight affect
    /// density. A final value after the densities indicates whether the GPU
    /// wrote the samples (1) or left the buffer empty (0).
    pub(super) fn density(
        &self,
        encoder: &mut CommandEncoder,
        field: &Transition<'_>,
        taps: &[u32],
        samples: &Buffer,
        grid: Grid,
        hard_constraints: bool,
    ) -> Result<Buffer, String> {
        let rule = field.rule;
        let n = Landform::ALL.len();
        let count = taps.len() / (2 + n * n);
        let taps = if taps.is_empty() { &[0] } else { taps };
        let [width, height] = grid.size;
        let hard = |flags| {
            if hard_constraints {
                flag_bits(flags)
            } else {
                0
            }
        };
        let [x, z] = RegionKey::from_id(field.region).0.to_array();
        let settings = self.uniform(
            "Biome rule",
            &[
                width,
                height,
                accepted(field),
                hard(rule.required),
                hard(rule.excluded),
                count as u32,
                n as u32,
                rule.weight.to_bits(),
                x as u32,
                z as u32,
                u32::from(hard_constraints),
                0,
            ],
        );
        let stencil = self.upload("Coverage agreement stencil", taps)?;
        let values = u64::from(width) * u64::from(height) + u64::from(!hard_constraints);
        let weights = self.output("Negotiated Ecotope densities", 4 * values);
        let kernel = &self.k().coverage;
        let bind = self.bind(
            &kernel.get_bind_group_layout(0),
            &[&settings, samples, &stencil, &weights],
        );
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(kernel);
        pass.set_bind_group(0, &bind, &[]);
        pass.dispatch_workgroups((width * height).div_ceil(64), 1, 1);
        Ok(weights)
    }

    fn weights(
        &self,
        fields: &[Transition<'_>],
        samples: &Buffer,
        grid: Grid,
    ) -> Result<(Vec<Buffer>, Vec<Vec<f32>>), String> {
        let mut encoder = self.encoder();
        let weights = fields
            .iter()
            .map(|field| {
                let taps = stencil(field, grid.step);
                self.density(&mut encoder, field, &taps, samples, grid, true)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let buffers = weights.iter().collect::<Vec<_>>();
        let values = self
            .compute
            .read(encoder, &buffers)?
            .into_iter()
            .map(|v| bytemuck::pod_collect_to_vec(&v))
            .collect();
        Ok((weights, values))
    }
}

/// A square survey of a [`BlendedLand`], kept on the GPU. It holds the ground
/// and which region each sample's cover belongs to, and doesn't depend on
/// what the Biomes' rules grow there.
#[derive(Clone)]
pub struct SurveyGrid {
    gpu: Engine,
    pub(super) samples: Buffer,
    pub(super) grid: Grid,
    centre: DVec2,
    span: f64,
}

// Cached solid layers can be omitted when placing just the cover. The
// inputs that determine the density plane must remain unchanged.
#[derive(PartialEq)]
struct DensityRule {
    region: RegionId,
    key: procgena_core::ChildKey,
    landforms: Vec<Landform>,
    required: Flags,
    excluded: Flags,
    weight: f32,
    blend_metres: f32,
}
impl From<&crate::CoverageOffer<'_>> for DensityRule {
    fn from(offer: &crate::CoverageOffer<'_>) -> Self {
        let r = offer.rule;
        Self {
            region: offer.region,
            key: r.key.clone(),
            landforms: r.landforms.clone(),
            required: r.required,
            excluded: r.excluded,
            weight: r.weight,
            blend_metres: r.blend_metres,
        }
    }
}

/// How densely each Ecotope rule grows over a [`SurveyGrid`], as GPU
/// placement reads it.
pub struct SurveyCoverage {
    pub(super) survey: SurveyGrid,
    pub(super) weights: Vec<Buffer>,
    /// The density of every rule at each sample, along x first: the rules of
    /// the first region in the order of its Biome, then those of the next.
    pub densities: Vec<Vec<f32>>,
    regions: Vec<RegionKey>,
    rules: Vec<DensityRule>,
}

impl SurveyGrid {
    /// Sample a square survey with both endpoints included on each axis.
    pub fn sample(land: &BlendedLand, centre: DVec2, span: f64, side: u32) -> Result<Self, String> {
        if side < 2 || !span.is_finite() || span <= 0. || !centre.is_finite() {
            return Err("Invalid placement survey".into());
        }
        let gpu = Engine::get()?;
        let grid = Grid {
            size: [side, side],
            first: centre - span * 0.5,
            step: span / f64::from(side - 1),
        };
        let mut encoder = gpu.encoder();
        let terrain_gpu = gpu.terrain()?;
        let area = terrain_gpu.as_ref().as_ref().unwrap().sample_cover_area(
            &mut encoder,
            land,
            grid.first,
            grid.step,
            side,
            side,
        )?;
        gpu.compute.queue().submit([encoder.finish()]);
        Ok(Self {
            gpu,
            samples: area.samples().clone(),
            grid,
            centre,
            span,
        })
    }

    /// Pan a survey by `delta` whole samples to `centre`. Only a move by a
    /// multiple of [`SAMPLE_BLOCK`] on each axis reuses the overlapping
    /// samples; any other samples the whole area again. The result equals a
    /// new survey there, bit for bit, when the corner and spacing of the
    /// survey are multiples of 1/256 m. At other spacings its last bits can
    /// differ. `land` must have the ground and borders this survey was taken
    /// of.
    pub fn pan(
        &self,
        land: &BlendedLand,
        centre: DVec2,
        delta: glam::IVec2,
    ) -> Result<Self, String> {
        let side = self.grid.size[0];
        let step = self.grid.step;
        if !centre.is_finite()
            || (centre - self.centre - delta.as_dvec2() * step)
                .abs()
                .max_element()
                > 1e-6
            || delta.as_i64vec2().abs().max_element() >= i64::from(side)
            || delta % SAMPLE_BLOCK as i32 != glam::IVec2::ZERO
        {
            return Self::sample(land, centre, self.span, side);
        }
        let first = centre - self.span * 0.5;
        let gpu = &self.gpu;
        let mut encoder = gpu.encoder();
        let generator = gpu.terrain()?;
        let stride = u64::from(side);
        let bytes = size_of::<AreaSample>() as u64;
        let samples = gpu.output("Panned terrain survey", stride * stride * bytes);
        let [x, z] = (-delta).max(glam::IVec2::ZERO).as_uvec2().to_array();
        let [ox, oz] = delta.max(glam::IVec2::ZERO).as_uvec2().to_array();
        let width = side - x - ox;
        let rows = side - z - oz;
        let copy = |src: &Buffer,
                    start: u32,
                    pitch: u32,
                    x: u32,
                    z: u32,
                    w: u32,
                    h: u32,
                    encoder: &mut CommandEncoder| {
            for row in 0..h {
                encoder.copy_buffer_to_buffer(
                    src,
                    u64::from(start + row * pitch) * bytes,
                    &samples,
                    u64::from((z + row) * side + x) * bytes,
                    u64::from(w) * bytes,
                );
            }
        };
        copy(
            &self.samples,
            oz * side + ox,
            side,
            x,
            z,
            width,
            rows,
            &mut encoder,
        );
        for (a, b, w, h) in [
            (0, 0, side, z),
            (0, z + rows, side, oz),
            (0, z, x, rows),
            (x + width, z, ox, rows),
        ] {
            if w == 0 || h == 0 {
                continue;
            }
            // Start each strip on one of the whole survey's sample blocks, so
            // it rounds as a fresh survey would, and leave out the surplus.
            let (skip_x, skip_z) = (a % SAMPLE_BLOCK, b % SAMPLE_BLOCK);
            let corner = DVec2::new(f64::from(a - skip_x), f64::from(b - skip_z));
            let pitch = w + skip_x;
            let strip = generator.as_ref().as_ref().unwrap().sample_cover_area(
                &mut encoder,
                land,
                first + corner * step,
                step,
                pitch,
                h + skip_z,
            )?;
            let start = skip_z * pitch + skip_x;
            copy(strip.samples(), start, pitch, a, b, w, h, &mut encoder);
        }
        gpu.compute.queue().submit([encoder.finish()]);
        Ok(Self {
            centre,
            samples,
            grid: Grid { first, ..self.grid },
            ..self.clone()
        })
    }

    /// One read for the inspector, terrain colours and picking.
    pub fn read(&self) -> Result<Vec<AreaSample>, String> {
        let data = self
            .gpu
            .compute
            .read(self.gpu.encoder(), &[&self.samples])?;
        Ok(bytemuck::pod_collect_to_vec(&data[0]))
    }

    /// Work out how densely the rules of the Biomes in `regions` grow over
    /// the survey. Pass the regions its samples name; any left out are bare.
    /// `land` may have other rules than the one surveyed, but must have the
    /// same ground and borders.
    ///
    /// # Errors
    ///
    /// If a region's Biome or one of its rules is invalid.
    pub fn coverage(
        &self,
        land: &BlendedLand,
        regions: &[RegionKey],
    ) -> Result<SurveyCoverage, String> {
        let biomes = land.biomes_of(regions)?;
        let offers = offers(&biomes);
        let fields = transitions(&offers)?;
        // A survey of bare land has no densities to work out.
        let (weights, densities) = if fields.is_empty() {
            Default::default()
        } else {
            self.gpu.weights(&fields, &self.samples, self.grid)?
        };
        Ok(SurveyCoverage {
            survey: self.clone(),
            weights,
            densities,
            regions: regions.to_vec(),
            rules: offers.iter().map(DensityRule::from).collect(),
        })
    }
}

impl SurveyCoverage {
    pub fn grid(&self) -> &SurveyGrid {
        &self.survey
    }
    /// Place a nested subset of the copies on the original displayed survey
    /// triangles. The Biomes of `land` may leave out layers, but not change
    /// where their rules grow. `budget` is about how many candidates to try
    /// for each region, so that cover is as dense whether an area holds one
    /// region or several.
    pub fn preview(
        &self,
        land: &BlendedLand,
        budget: u64,
        cached: Option<&crate::CachedFootprints>,
    ) -> Result<EcotopePlacement, String> {
        let g = &self.survey;
        let biomes = land.biomes_of(&self.regions)?;
        let offers = offers(&biomes);
        if !self
            .rules
            .iter()
            .eq(&offers.iter().map(DensityRule::from).collect::<Vec<_>>())
            || !Engine::get()?.compute().is_same(g.gpu.compute())
        {
            return Err("Terrain survey belongs to different coverage rules or GPU".into());
        }
        let area = PlacementArea::new(g.centre, Vec2::splat(g.span as f32));
        let budget = budget.saturating_mul(self.regions.len() as u64);
        let request = PlacementInput::new(&FlatGround, area, land.seeds().world);
        place_resolved(
            &offers,
            PlacementInput {
                seeds: land.seeds(),
                ..request
            },
            Surface::Survey(self),
            Some(budget.clamp(64, 8_000_000)),
            cached,
        )
    }
}

pub(crate) fn coverage_grid(
    fields: &[Transition<'_>],
    labels: &[Labels],
    columns: usize,
    step: f64,
) -> Result<Vec<Vec<f32>>, String> {
    let gpu = Engine::get()?;
    if labels.len() as u64
        > u64::from(gpu.device().limits().max_compute_workgroups_per_dimension) * 64
    {
        return Err("Coverage grid exceeds the device dispatch limit".into());
    }
    let rows = labels.len() / columns;
    let data: Vec<_> = labels
        .iter()
        .map(|l| AreaSample {
            landform: l.landform as u32,
            flags: flag_bits(l.flags),
            ..AreaSample::zeroed()
        })
        .collect();
    let samples = gpu.upload("Terrain labels", &data)?;
    let grid = Grid {
        size: [columns as u32, rows as u32],
        first: DVec2::ZERO,
        step,
    };
    Ok(gpu.weights(fields, &samples, grid)?.1)
}
