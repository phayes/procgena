//! The `--time` mode: how long the GPU takes to draw many copies of one
//! subject at one step, at one size on screen.

use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

use bevy::asset::{LoadState, ReflectAsset, UntypedAssetId};
use bevy::camera::RenderTarget;
use bevy::math::{Affine3A, Mat3A};
use bevy::prelude::*;
use bevy::reflect::{PartialReflect, ReflectRef};
use bevy::render::render_resource::TextureFormat;
use procgena_core::chain::Step;
use procgena_core_bevy::instanced::{InstanceBatch, InstancedCopy, InstancedSlot, PartMesh};

use crate::geometry::{self, SCREEN_FOV};
use crate::gpu_timer::{Sample, TimerControl};
use crate::subjects::Subject;
use crate::{Forced, Lens, Placed};

/// The picture timed frames are drawn into: a 1440p screen.
pub const SCREEN: (u32, u32) = (2560, 1440);

/// The default sizes on screen in `--time` mode.
pub const SIZES: [f32; 5] = [0.04, 0.08, 0.18, 0.35, 0.5];

/// The most copies drawn at once, whatever the layout asks for.
pub const MAX_COPIES: usize = 1024;

/// Frames drawn before timing starts, after the copies or step change.
const WARM_UP_FRAMES: u32 = 20;

/// How long timing one measurement may take before the run fails.
const MEASURE_TIMEOUT: Duration = Duration::from_secs(300);

/// Where the timed copies are drawn: far enough from the subject's own copy
/// (near the World origin) that the timing camera never sees it.
const STAGE: Vec3 = Vec3::new(6000.0, 0.0, 0.0);

/// The column names of `--time` output, in order.
pub const COLUMNS: [&str; 17] = [
    "subject",
    "size",
    "layout",
    "step",
    "copies",
    "spacing",
    "distance",
    "triangles",
    "mesh_mib",
    "texture_mib",
    "shares",
    "gpu_ms",
    "gpu_p95_ms",
    "net_ms",
    "gap_ms",
    "wall_ms",
    "frames",
];

/// How the copies are spread over the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// A grid with gaps between copies, so few hide others.
    Spread,
    /// A tight grid with the copies at slightly different depths, so many
    /// hide parts of others, as in a forest.
    Dense,
}

impl Layout {
    /// Every layout, in the order they are timed.
    pub const ALL: [Self; 2] = [Self::Spread, Self::Dense];

    /// The layout's name in the output and on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Self::Spread => "spread",
            Self::Dense => "dense",
        }
    }

    /// The layout called `name`, if any.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.name() == name)
    }

    /// The distance between neighbouring copies' centres on screen, as a
    /// share of a copy's diameter on screen.
    fn spacing(self) -> f32 {
        match self {
            Self::Spread => 1.3,
            Self::Dense => 0.35,
        }
    }

    /// How far a copy may sit in front of or behind the others, as a share
    /// of its diameter.
    fn depth_jitter(self) -> f32 {
        match self {
            Self::Spread => 0.0,
            Self::Dense => 0.5,
        }
    }
}

/// Where one copy goes, seen from the camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// The unit direction from the camera to the copy's centre, in the
    /// camera's own space (−Z ahead, +Y up).
    pub direction: Vec3,
    /// How much further than the others the copy is, as a share of its
    /// diameter; negative is nearer.
    pub depth: f32,
    /// The copy's turn about its upright axis, in radians.
    pub yaw: f32,
}

/// The copies of one layout at `share` of the screen's height, on a grid
/// centred on the [`SCREEN`], and the grid's spacing in pixels.
///
/// The layout's own spacing is kept. Without `count`, the grid fills the
/// screen, or, when that would take more than [`MAX_COPIES`], a block of
/// that many in the middle of it. With `count`, exactly that many copies
/// are placed in the middle, on a tighter grid only if the screen cannot
/// hold them at the layout's spacing.
pub fn spots(layout: Layout, share: f32, count: Option<usize>) -> (Vec<Spot>, f32) {
    let (width, height) = (SCREEN.0 as f32, SCREEN.1 as f32);
    let diameter = share * geometry::SCREEN_HEIGHT;

    // The spacing: the layout's own, tightened only if the screen can't
    // hold `count` at it.
    let fits = |spacing: f32| {
        let cols = ((width / spacing).floor() as usize).max(1);
        let rows = ((height / spacing).floor() as usize).max(1);
        (cols, rows)
    };
    let mut spacing = layout.spacing() * diameter;
    if let Some(c) = count {
        while fits(spacing).0 * fits(spacing).1 < c {
            spacing *= 0.97;
        }
    }

    // The block of the grid that is drawn: as many copies as wanted, in
    // about the screen's shape.
    let (most_cols, most_rows) = fits(spacing);
    let wanted = count.unwrap_or(MAX_COPIES.min(most_cols * most_rows));
    let shape = most_cols as f32 / most_rows as f32;
    let cols = ((wanted as f32 * shape).sqrt().ceil() as usize).clamp(1, most_cols);
    let rows = wanted.div_ceil(cols).min(most_rows);

    // Grid points centred on the screen, row by row from the top.
    let focal = geometry::focal_pixels();
    let mut spots = Vec::new();
    for row in 0..rows {
        for col in 0..cols {
            let x = (col as f32 - (cols - 1) as f32 * 0.5) * spacing;
            let y = (row as f32 - (rows - 1) as f32 * 0.5) * spacing;
            let i = (row * cols + col) as u32;
            spots.push(Spot {
                direction: Vec3::new(x / focal, -y / focal, -1.0).normalize(),
                depth: layout.depth_jitter() * (unit_hash(i, 1) - 0.5),
                yaw: unit_hash(i, 2) * std::f32::consts::TAU,
            });
        }
    }
    spots.truncate(wanted);
    (spots, spacing)
}

/// A number from 0 to 1 that depends only on `i` and `salt`.
fn unit_hash(i: u32, salt: u32) -> f32 {
    let mut h = i.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// The median and 95th percentile of `values`, by nearest rank; `None` when
/// empty.
pub fn median_p95(values: &[f64]) -> Option<(f64, f64)> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let rank = |p: f64| sorted[((sorted.len() as f64 * p).ceil() as usize).max(1) - 1];
    Some((rank(0.5), rank(0.95)))
}

/// The gaps between the ends of consecutive frames, in milliseconds.
pub fn gaps(samples: &[Sample]) -> Vec<f64> {
    samples
        .windows(2)
        .filter(|w| w[1].frame == w[0].frame + 1)
        .map(|w| (w[1].end_ns - w[0].end_ns) * 1e-6)
        .collect()
}

/// What `--time` measures, from the command line.
pub struct TimeOptions {
    pub layouts: Vec<Layout>,
    /// Copies per measurement instead of each layout's own count.
    pub copies: Option<usize>,
    /// Frames timed per measurement, in each of the two ways.
    pub frames: usize,
}

/// One step's meshes and textures, as drawn.
#[derive(Clone, Debug, Default)]
struct Footprint {
    /// Triangles in one copy.
    triangles: u64,
    /// Bytes of the vertex and index buffers, each counted once, by key.
    meshes: HashMap<u64, u64>,
    /// Bytes of each texture, by image.
    textures: HashMap<UntypedAssetId, u64>,
    /// Whether some material's textures could not be read.
    unknown_textures: bool,
}

/// One thing to time.
#[derive(Clone, Copy, Debug)]
struct Measure {
    size: f32,
    layout: Layout,
    /// `None` times the empty frame: the same camera, no copies.
    step: Option<Step>,
}

/// Where a measurement is.
enum Stage {
    SetUp,
    WarmUp(u32),
    /// Timing with the CPU waiting for each frame.
    Waiting {
        generation: u64,
        since: Instant,
        walls: Vec<f64>,
        last: Instant,
    },
    /// Timing with frames running freely.
    Free {
        generation: u64,
        since: Instant,
        waited: Vec<Sample>,
        walls: Vec<f64>,
    },
}

/// The timing of one subject.
pub struct Timing {
    pub subject: Subject,
    pub entity: Entity,
    copy: Placed,
    /// The subject's own slots and copy transform, copied for every timed
    /// copy.
    slot: InstancedSlot,
    linear: Mat3A,
    footprints: Option<HashMap<Step, Footprint>>,
    plan: Vec<Measure>,
    next: usize,
    stage: Stage,
    generation: u64,
    /// The batch the timed copies are drawn by.
    batch: Option<Entity>,
    /// How many copies it draws, and their spacing on screen in pixels.
    count: usize,
    spacing: f32,
    target: Option<Handle<Image>>,
    /// The empty frame's median GPU time.
    empty_ms: Option<f64>,
    pub started: Instant,
}

/// Marks the batch of timed copies, which the single-copy checks ignore.
#[derive(Component)]
pub struct Timed;

impl Timing {
    /// Plans the timing of `subject`, whose one copy is `copy`, drawn by
    /// `slot` with `linear` as its copy transform's rotation and scale.
    pub fn new(
        subject: Subject,
        entity: Entity,
        copy: Placed,
        slot: InstancedSlot,
        linear: Mat3A,
        sizes: &[f32],
        options: &TimeOptions,
    ) -> Self {
        let mut plan = vec![Measure {
            size: sizes[0],
            layout: options.layouts[0],
            step: None,
        }];
        for &size in sizes {
            for &layout in &options.layouts {
                for step in Step::ALL {
                    plan.push(Measure {
                        size,
                        layout,
                        step: Some(step),
                    });
                }
            }
        }
        Self {
            subject,
            entity,
            copy,
            slot,
            linear,
            footprints: None,
            plan,
            next: 0,
            stage: Stage::SetUp,
            generation: 0,
            batch: None,
            count: 0,
            spacing: 0.0,
            target: None,
            empty_ms: None,
            started: Instant::now(),
        }
    }

    /// Advances the timing by one frame. Returns true when every
    /// measurement is done and printed, after removing the timed copies.
    ///
    /// # Errors
    ///
    /// Returns a message when a measurement gets no timed frames in time.
    pub fn advance(&mut self, world: &mut World, options: &TimeOptions) -> Result<bool, String> {
        // The sizes of the subject's meshes and textures, once.
        if self.footprints.is_none() {
            let Some(footprints) = footprints(world, &self.slot) else {
                return Ok(false);
            };
            self.footprints = Some(footprints);
        }
        let Some(&measure) = self.plan.get(self.next) else {
            if let Some(batch) = self.batch.take() {
                world.despawn(batch);
            }
            return Ok(true);
        };
        let control = world.resource::<TimerControl>().clone();

        match &mut self.stage {
            Stage::SetUp => {
                self.set_up(world, measure, options);
                self.stage = Stage::WarmUp(0);
            }
            Stage::WarmUp(frames) => {
                *frames += 1;
                if *frames >= WARM_UP_FRAMES {
                    self.generation += 1;
                    control.start(self.generation, true);
                    self.stage = Stage::Waiting {
                        generation: self.generation,
                        since: Instant::now(),
                        walls: Vec::new(),
                        last: Instant::now(),
                    };
                }
            }
            Stage::Waiting {
                generation,
                since,
                walls,
                last,
            } => {
                walls.push(last.elapsed().as_secs_f64() * 1e3);
                *last = Instant::now();
                let waited = control.samples(*generation);
                if waited.len() >= options.frames {
                    let walls = std::mem::take(walls);
                    self.generation += 1;
                    control.start(self.generation, false);
                    self.stage = Stage::Free {
                        generation: self.generation,
                        since: Instant::now(),
                        waited,
                        walls,
                    };
                } else if since.elapsed() > MEASURE_TIMEOUT {
                    return Err(self.timeout(measure));
                }
            }
            Stage::Free {
                generation,
                since,
                waited,
                walls,
            } => {
                let free = control.samples(*generation);
                // One more frame than gaps are needed.
                if free.len() > options.frames {
                    control.stop();
                    control.clear();
                    let (waited, walls) = (std::mem::take(waited), std::mem::take(walls));
                    self.report(measure, &waited, &free, &walls);
                    self.next += 1;
                    self.stage = Stage::SetUp;
                } else if since.elapsed() > MEASURE_TIMEOUT {
                    return Err(self.timeout(measure));
                }
            }
        }
        Ok(false)
    }

    fn timeout(&self, measure: Measure) -> String {
        format!(
            "{}: no GPU timestamps came back within {} s for {measure:?}; the GPU may not \
             support timestamps",
            self.subject.name,
            MEASURE_TIMEOUT.as_secs()
        )
    }

    /// Points the camera, places the copies and holds them at the
    /// measurement's step.
    fn set_up(&mut self, world: &mut World, measure: Measure, options: &TimeOptions) {
        // The camera: a 1440p picture with a 45 degree view, looking along
        // −Z from the stage.
        let target = self
            .target
            .get_or_insert_with(|| {
                let image = Image::new_target_texture(
                    SCREEN.0,
                    SCREEN.1,
                    TextureFormat::Rgba8UnormSrgb,
                    None,
                );
                world.resource_mut::<Assets<Image>>().add(image)
            })
            .clone();
        world.resource::<TimerControl>().set_target(target.id());
        let camera = world
            .query_filtered::<Entity, With<Lens>>()
            .single(world)
            .expect("one camera");
        world.entity_mut(camera).insert((
            Transform::from_translation(STAGE),
            Projection::Perspective(PerspectiveProjection {
                fov: SCREEN_FOV,
                aspect_ratio: SCREEN.0 as f32 / SCREEN.1 as f32,
                near: 0.1,
                far: 100_000.0,
                ..default()
            }),
            RenderTarget::Image(target.into()),
        ));

        // The copies, around the camera at the distance of their size.
        let copies = match measure.step {
            None => Vec::new(),
            Some(_) => self.copies(measure, options.copies),
        };
        self.spacing = spots(measure.layout, measure.size, options.copies).1;
        self.count = copies.len();
        let batch = InstanceBatch {
            slots: [self.slot.clone()].into(),
            copies: copies.into(),
        };
        match self.batch {
            Some(entity) => {
                world.entity_mut(entity).insert(batch);
            }
            None => self.batch = Some(world.spawn((Timed, batch)).id()),
        }
        world.resource_mut::<Forced>().0 = measure.step.unwrap_or(Step::Game);
    }

    /// The copies of `measure`'s layout and size.
    fn copies(&self, measure: Measure, count: Option<usize>) -> Vec<InstancedCopy> {
        let size = self.copy.size;
        let distance = geometry::distance_for(size, measure.size);
        let (spots, _) = spots(measure.layout, measure.size, count);
        let centre = self.slot.bounds.0;
        spots
            .iter()
            .map(|spot| {
                let at = STAGE + spot.direction * (distance + spot.depth * size);
                let linear = Mat3A::from_rotation_y(spot.yaw) * self.linear;
                InstancedCopy {
                    slot: 0,
                    transform: Affine3A::from_mat3_translation(
                        linear.into(),
                        at - Vec3::from(linear * Vec3A::from(centre)),
                    ),
                    size,
                    wind_phase: 0.0,
                }
            })
            .collect()
    }

    /// Prints one row of `--time` output.
    fn report(&mut self, measure: Measure, waited: &[Sample], free: &[Sample], walls: &[f64]) {
        let waited_ms: Vec<f64> = waited.iter().map(Sample::millis).collect();
        let (gpu, p95) = median_p95(&waited_ms).expect("timed frames");
        let gap = median_p95(&gaps(free)).map(|(m, _)| m);
        let wall = median_p95(walls).map(|(m, _)| m);
        let optional = |v: Option<f64>| v.map_or("-".to_owned(), |v| format!("{v:.3}"));

        let (step, copies, spacing, footprint) = match measure.step {
            None => {
                self.empty_ms = Some(gpu);
                ("empty", 0, None, None)
            }
            Some(step) => {
                let footprint = self.footprints.as_ref().and_then(|f| f.get(&step));
                (step_name(step), self.count, Some(self.spacing), footprint)
            }
        };
        let mib = |bytes: u64| format!("{:.2}", bytes as f64 / (1024.0 * 1024.0));
        let (triangles, mesh, texture) = match footprint {
            None => ("0".to_owned(), "0".to_owned(), "0".to_owned()),
            Some(f) => (
                (f.triangles * copies as u64).to_string(),
                mib(f.meshes.values().sum()),
                if f.unknown_textures {
                    "?".to_owned()
                } else {
                    mib(f.textures.values().sum())
                },
            ),
        };
        let shares = measure
            .step
            .and_then(|step| self.shares(step))
            .unwrap_or_else(|| "-".to_owned());
        let net = match (measure.step, self.empty_ms) {
            (Some(_), Some(empty)) => Some(gpu - empty),
            _ => None,
        };
        println!(
            "{}\t{}\t{}\t{step}\t{copies}\t{}\t{:.2}\t{triangles}\t{mesh}\t{texture}\t{shares}\t\
             {gpu:.3}\t{p95:.3}\t{}\t{}\t{}\t{}",
            self.subject.name,
            measure.size,
            if measure.step.is_some() {
                measure.layout.name()
            } else {
                "-"
            },
            spacing.map_or("-".to_owned(), |s| format!("{s:.0}")),
            geometry::distance_for(self.copy.size, measure.size),
            optional(net),
            optional(gap),
            optional(wall),
            waited.len(),
        );
    }

    /// The other steps that share a mesh buffer or a texture with `step`,
    /// joined with `+`, or `None` when none does.
    fn shares(&self, step: Step) -> Option<String> {
        let footprints = self.footprints.as_ref()?;
        let own = footprints.get(&step)?;
        let others: Vec<&str> = Step::ALL
            .into_iter()
            .filter(|&other| other != step)
            .filter(|other| {
                let theirs = &footprints[other];
                own.meshes.keys().any(|k| theirs.meshes.contains_key(k))
                    || own.textures.keys().any(|k| theirs.textures.contains_key(k))
            })
            .map(step_name)
            .collect();
        (!others.is_empty()).then(|| others.join("+"))
    }
}

/// The name of `step` in the output.
pub fn step_name(step: Step) -> &'static str {
    match step {
        Step::Game => "game",
        Step::Lower => "lower",
        Step::Impostor => "impostor",
    }
}

/// The meshes and textures `slot` draws at each step, or `None` while some
/// of its meshes are not yet measured.
fn footprints(world: &mut World, slot: &InstancedSlot) -> Option<HashMap<Step, Footprint>> {
    let control = world.resource::<TimerControl>().clone();
    let mut missing = Vec::new();
    let mut unreadable = BTreeSet::new();
    let mut found = HashMap::new();
    for step in Step::ALL {
        let mut footprint = Footprint::default();
        for part in slot.parts.iter().filter(|p| p.step == step) {
            // The mesh: an asset, or one another plugin keeps on the GPU.
            match &part.mesh {
                PartMesh::Mesh(handle) => {
                    let meshes = world.resource::<Assets<Mesh>>();
                    let mesh = meshes.get(handle)?;
                    let (indices, index_bytes) = match mesh.indices() {
                        Some(i) => (i.len() as u64, i.len() as u64 * index_size(i)),
                        None => (mesh.count_vertices() as u64, 0),
                    };
                    footprint.triangles += indices / 3;
                    let vertex_bytes = mesh.count_vertices() as u64 * mesh.get_vertex_size();
                    let key = asset_key(handle.id().untyped());
                    footprint.meshes.insert(key, vertex_bytes + index_bytes);
                }
                PartMesh::External(id) => match control.external(*id) {
                    Some(size) => {
                        footprint.triangles += size.indices / 3;
                        footprint.meshes.insert(size.buffers.0, size.vertex_buffer);
                        footprint.meshes.insert(size.buffers.1, size.index_buffer);
                    }
                    None => missing.push(*id),
                },
            }

            // The material's textures.
            match material_images(world, &part.material) {
                Ok(images) => {
                    for image in images {
                        if let Some(bytes) = image_bytes(world, image) {
                            footprint.textures.insert(image.untyped(), bytes);
                        }
                    }
                }
                Err(material) => {
                    unreadable.insert((step_name(step), material));
                    footprint.unknown_textures = true;
                }
            }
        }
        found.insert(step, footprint);
    }
    if !missing.is_empty() {
        control.request_external(missing);
        return None;
    }
    for (step, material) in unreadable {
        warn!("{step} textures are not counted: {material} cannot be read");
    }
    Some(found)
}

/// A key for a mesh asset that cannot clash with a buffer key in practice.
fn asset_key(id: UntypedAssetId) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut hasher);
    hasher.finish()
}

/// Bytes per index.
fn index_size(indices: &bevy::mesh::Indices) -> u64 {
    match indices {
        bevy::mesh::Indices::U16(_) => 2,
        bevy::mesh::Indices::U32(_) => 4,
    }
}

/// Returns `true` when no textures are waiting to load or still loading at any
/// detail level in `slot`. Failed loads and materials the app cannot inspect do
/// not delay the comparison.
pub fn textures_loaded(world: &World, slot: &InstancedSlot) -> bool {
    let server = world.resource::<AssetServer>();
    slot.parts
        .iter()
        .filter_map(|part| material_images(world, &part.material).ok())
        .flatten()
        .all(|image| {
            !matches!(
                server.get_load_state(image),
                Some(LoadState::NotLoaded | LoadState::Loading)
            )
        })
}

/// The images a material uses, found by walking its fields.
///
/// # Errors
///
/// Returns the material's type name (or `"an unregistered material"`) when
/// its asset reflection is not registered or the material is not loaded.
fn material_images(world: &World, material: &UntypedHandle) -> Result<Vec<AssetId<Image>>, String> {
    let registry = world.resource::<AppTypeRegistry>().read();
    let registration = registry
        .get(material.type_id())
        .ok_or_else(|| "an unregistered material".to_owned())?;
    let name = || registration.type_info().type_path().to_owned();
    let reflect_asset = registration.data::<ReflectAsset>().ok_or_else(name)?;
    let value = reflect_asset.get(world, material.id()).ok_or_else(name)?;
    let mut images = BTreeSet::new();
    walk(value.as_partial_reflect(), &mut images);
    Ok(images.into_iter().collect())
}

/// Adds every image handle inside `value` to `images`.
fn walk(value: &dyn PartialReflect, images: &mut BTreeSet<AssetId<Image>>) {
    if let Some(handle) = value.try_downcast_ref::<Handle<Image>>() {
        images.insert(handle.id());
        return;
    }
    match value.reflect_ref() {
        ReflectRef::Struct(s) => s.iter_fields().for_each(|(_, f)| walk(f, images)),
        ReflectRef::TupleStruct(s) => s.iter_fields().for_each(|f| walk(f, images)),
        ReflectRef::Tuple(t) => t.iter_fields().for_each(|f| walk(f, images)),
        ReflectRef::List(l) => l.iter().for_each(|f| walk(f, images)),
        ReflectRef::Array(a) => a.iter().for_each(|f| walk(f, images)),
        ReflectRef::Enum(e) => e.iter_fields().for_each(|f| walk(f.value(), images)),
        _ => {}
    }
}

/// The GPU bytes of `image`, mip levels and layers included, or `None` if it
/// is not loaded.
fn image_bytes(world: &World, image: AssetId<Image>) -> Option<u64> {
    let image = world.resource::<Assets<Image>>().get(image)?;
    let descriptor = &image.texture_descriptor;
    let format = descriptor.format;
    let block = u64::from(format.block_copy_size(None).unwrap_or(4));
    let (block_w, block_h) = format.block_dimensions();
    let layers = u64::from(descriptor.size.depth_or_array_layers);
    let mut bytes = 0;
    for level in 0..descriptor.mip_level_count {
        let width = (descriptor.size.width >> level).max(1);
        let height = (descriptor.size.height >> level).max(1);
        let blocks = u64::from(width.div_ceil(block_w)) * u64::from(height.div_ceil(block_h));
        bytes += blocks * block * layers;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(direction: Vec3) -> Vec2 {
        let f = geometry::focal_pixels();
        Vec2::new(
            SCREEN.0 as f32 * 0.5 + f * direction.x / -direction.z,
            SCREEN.1 as f32 * 0.5 - f * direction.y / -direction.z,
        )
    }

    #[test]
    fn spread_copies_lie_apart_and_inside_the_screen() {
        for share in SIZES {
            let (spots, spacing) = spots(Layout::Spread, share, None);
            let diameter = share * geometry::SCREEN_HEIGHT;
            assert!(!spots.is_empty() && spots.len() <= MAX_COPIES);
            assert!(spacing >= diameter, "{share}: {spacing} < {diameter}");
            for spot in &spots {
                let p = pixel(spot.direction);
                assert!(
                    p.x >= diameter * 0.5 - 1.0 && p.x <= SCREEN.0 as f32 - diameter * 0.5 + 1.0
                );
                assert!(
                    p.y >= diameter * 0.5 - 1.0 && p.y <= SCREEN.1 as f32 - diameter * 0.5 + 1.0
                );
                assert_eq!(spot.depth, 0.0);
            }
        }
    }

    #[test]
    fn dense_copies_overlap_and_stay_under_the_limit() {
        for share in SIZES {
            let (dense, spacing) = spots(Layout::Dense, share, None);
            let diameter = share * geometry::SCREEN_HEIGHT;
            assert!(dense.len() <= MAX_COPIES);
            assert!(dense.len() >= spots(Layout::Spread, share, None).0.len());
            assert!(spacing < diameter * 0.5, "{share}: {spacing} vs {diameter}");
            assert!(dense.iter().all(|s| s.depth.abs() <= 0.25));
        }
    }

    #[test]
    fn a_count_places_exactly_that_many() {
        for count in [1, 7, 100, 333, 2000] {
            for layout in Layout::ALL {
                let (spots, _) = spots(layout, 0.18, Some(count));
                assert_eq!(spots.len(), count);
            }
        }
        // A few copies keep the layout's spacing, in the middle of the screen.
        let (spots, spacing) = spots(Layout::Dense, 0.04, Some(4));
        assert_eq!(
            spacing,
            Layout::Dense.spacing() * (0.04 * geometry::SCREEN_HEIGHT)
        );
        let middle = Vec2::new(SCREEN.0 as f32, SCREEN.1 as f32) * 0.5;
        assert!(
            spots
                .iter()
                .all(|s| pixel(s.direction).distance(middle) < spacing * 2.0)
        );
    }

    #[test]
    fn spots_point_ahead_at_unit_length() {
        let (spots, _) = spots(Layout::Dense, 0.08, None);
        for spot in spots {
            assert!((spot.direction.length() - 1.0).abs() < 1e-5);
            assert!(spot.direction.z < 0.0);
            assert!((0.0..std::f32::consts::TAU).contains(&spot.yaw));
        }
    }

    #[test]
    fn percentiles_by_nearest_rank() {
        let values: Vec<f64> = (1..=100).map(f64::from).collect();
        assert_eq!(median_p95(&values), Some((50.0, 95.0)));
        assert_eq!(median_p95(&[]), None);
        assert_eq!(median_p95(&[3.0]), Some((3.0, 3.0)));
    }

    #[test]
    fn gaps_skip_missing_frames() {
        let sample = |frame, end_ms: f64| Sample {
            frame,
            start_ns: 0.0,
            end_ns: end_ms * 1e6,
        };
        let samples = [
            sample(1, 10.0),
            sample(2, 14.0),
            sample(4, 30.0),
            sample(5, 33.0),
        ];
        let found = gaps(&samples);
        assert_eq!(found.len(), 2);
        assert!((found[0] - 4.0).abs() < 1e-9 && (found[1] - 3.0).abs() < 1e-9);
    }
}
