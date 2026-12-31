use super::{
    atlas::{self, Atlas},
    biome::Survey,
    develop::{Developer, Exposure, LIGHT},
    eye::{self, Eye},
    hosts::SampleHost,
    lodlets::{Shot, Viewer},
    terrain,
};
use ::lodlets::ViewQuality;
use bevy::math::Vec3;
use glam::{DMat4, Mat4, Vec2, Vec3Swizzles, camera::rh::proj::directx::orthographic};
use procgena_gpu::{GpuMesh, Measured, Placement, Sprigs, Vertex};
use std::{
    collections::{BTreeSet, HashMap},
    ops::RangeInclusive,
    sync::Mutex,
};
use wgpu::{util::DeviceExt, *};

// Fade in card shadows once the specimen diagonal covers this many
// screen pixels. Small cover still draws in the colour and pick passes.
pub(super) const SHADOW_PIXELS: f32 = 10.;
const LIGHT_HALF: f32 = 0.91;
const SUN_PITCH: f32 = 0.87;
pub(super) const SHADOW_SIZE: u32 = 1536;
pub const FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;
pub(super) const DEPTH: TextureFormat = TextureFormat::Depth32Float;
/// The one-pixel target that reads back the clicked point on a flat floor.
const FLOOR_PICK: TextureFormat = TextureFormat::Rgba32Float;
/// The stage's shader for meshes.
pub(super) const STAGE_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/stage.wgsl"));
/// The stage's shader for impostors.
pub(super) const IMPOSTORS_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/impostors.wgsl"));
/// The stage's shader for a Biome's ground.
pub(super) const BIOME_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/biome.wgsl"));

/// How a Biome's placed assets change as they get smaller on screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AssetLod {
    /// Triangles that merge bit by bit, then voxels, seen in perspective. A
    /// drawing of single meshes takes this as [`Reduced`](Self::Reduced).
    #[default]
    Models,
    /// The full mesh, then a card.
    Direct,
    /// The full mesh, the simplified mesh if the asset has one, then a card.
    Reduced,
}

/// The names and settings of LODlets' presets, from the most detail to the least.
pub const PRESETS: [(&str, ViewQuality); 4] = [
    ("Max", ViewQuality::MAX),
    ("High", ViewQuality::HIGH),
    ("Medium", ViewQuality::MEDIUM),
    ("Low", ViewQuality::LOW),
];

/// Settings that draw models in the detail they have in `quality` from `times` as
/// far away. Shadow maps keep their own limits, but turn into voxels no later than
/// the camera's view does.
fn farther(quality: ViewQuality, times: f32) -> ViewQuality {
    // These are all sizes on the screen, where everything gets smaller in
    // proportion to its distance.
    ViewQuality {
        voxel_switch: quality.voxel_switch * times,
        far_switch: quality.far_switch * times,
        triangle_error: quality.triangle_error * times,
        voxel_size: quality.voxel_size * times,
        fade_out: quality.fade_out * times,
        ..quality
    }
}

/// How to draw with LODlets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LodletsView {
    pub quality: ViewQuality,
    /// Draws the middle of the view in the detail it has this many metres from
    /// the camera, and the rest as much coarser, without moving the camera. Must
    /// be above 0. `None` for the detail that suits the view.
    ///
    /// An Ecotope or Biome never gets finer than suits the view, so distances
    /// closer than the camera's change nothing there.
    pub distance: Option<f32>,
    /// Whether to colour everything by how it is drawn: triangles in orange and
    /// voxels in blue.
    pub paint: bool,
    /// View-only controls. The selected quality is the ceiling.
    pub budget: ::lodlets::budget::Budget,
    pub sky_occlusion: bool,
    pub voxel_shadows: bool,
}

impl Default for LodletsView {
    fn default() -> Self {
        Self {
            quality: ViewQuality::MAX,
            distance: None,
            paint: false,
            budget: Default::default(),
            sky_occlusion: false,
            voxel_shadows: false,
        }
    }
}

/// How the preview lights and colours what it shows. Must match `settings.z` in
/// `shaders/camera.wesl`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// As lifelike as possible: outdoors under a clear sky.
    #[default]
    Beautiful,
    /// Even white light on a plain background, to judge an asset by.
    Reference,
    /// A colour for each kind of part.
    Parts,
    /// The edges of all triangles.
    Wire,
}

impl Mode {
    /// Whether things keep their own colours.
    pub fn is_lit(self) -> bool {
        matches!(self, Self::Beautiful | Self::Reference)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct View {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub pan: [f32; 2],
    pub sun: f32,
    pub power: f32,
    pub mode: Mode,
    pub focus: u32,
    pub isolate: bool,
    pub paper: bool,
    pub grid: bool,
    pub landforms: bool,
    pub coverage: bool,
    /// Whether to colour the ground by the Biome supplying its cover.
    pub biomes: bool,
    /// Detail policy for placed specimens. Dense cover has its own path.
    pub asset_lod: AssetLod,
    /// How to draw the assets placed in an Ecotope, or in a Biome with
    /// [`AssetLod::Models`]. Dense cover ignores it.
    pub scene: LodletsView,
    /// Draws a single plant, stone or piece of dead wood with LODlets, once its
    /// model is ready. Plants with leaf cards and everything else ignore it.
    pub plant: Option<LodletsView>,
    /// Whether to draw a 1.75 m person silhouette on the ground for scale.
    pub figure: bool,
    /// Where the silhouette stands: ground X and Z in metres, in the same
    /// frame as the specimen or scene. `None` stands it beside the
    /// specimen or Ecotope, on the camera's right, or in a Biome on the
    /// ground at the centre of the view.
    pub figure_at: Option<[f32; 2]>,
    /// What a vine grows on. Other specimens ignore it.
    pub host: SampleHost,
}

impl Default for View {
    fn default() -> Self {
        Self {
            yaw: 0.48,
            pitch: 0.32,
            zoom: 1.,
            pan: [0., 0.],
            sun: -0.49,
            power: 1.18,
            mode: Mode::default(),
            focus: 0,
            isolate: false,
            paper: false,
            grid: true,
            landforms: false,
            coverage: false,
            biomes: false,
            asset_lod: AssetLod::default(),
            scene: LodletsView::default(),
            plant: None,
            figure: false,
            figure_at: None,
            host: SampleHost::default(),
        }
    }
}

impl View {
    /// Whether the view shows a map with vegetation hidden.
    pub fn is_mapped(&self) -> bool {
        self.landforms || self.coverage || self.biomes
    }
}

fn direction(yaw: f32, pitch: f32) -> Vec3 {
    Vec3::new(
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        yaw.cos() * pitch.cos(),
    )
}

// Keep the layout in sync with Camera in shaders/camera.wesl. The matrices and
// lighting are common to every batch in a draw.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct CameraUniform {
    view: [[f32; 4]; 4],
    inverse_view: [[f32; 4]; 4],
    light: [[f32; 4]; 4],
    eye: [f32; 4],
    sun: [f32; 4],
    settings: [f32; 4],
    selection: [f32; 4],
    pattern_colour: [f32; 4],
    pattern: [f32; 4],
    surface: [f32; 4],
    stem: [f32; 4],
    entry: [f32; 4],
    lod: [f32; 4],
    tile: [f32; 4],
    figure: [f32; 4],
    position: [f32; 4],
    lens: [f32; 4],
    cover: [f32; 4],
}

impl CameraUniform {
    /// What a [`Developer`] needs to know about a camera with parallel rays that
    /// looks along negative Z. `from_clip` is the matrix out of its clip space.
    pub fn parallel([w, h]: [u32; 2], mode: Mode, from_clip: Mat4) -> Self {
        Self {
            inverse_view: from_clip.to_cols_array_2d(),
            position: [0., 0., 1., 0.],
            settings: [w as f32, h as f32, f32::from(mode as u8), 0.],
            ..bytemuck::Zeroable::zeroed()
        }
    }

    fn material(&mut self, m: &procgena_gpu::Materials) {
        self.selection[0] = m.cutoff;
        self.pattern_colour = m.pattern_colour;
        self.pattern = m.pattern;
        self.surface = [
            m.projection[0],
            m.projection[1],
            m.roughness.unwrap_or(0.7),
            m.metallic,
        ];
        self.stem = [
            m.stem_average[0],
            m.stem_average[1],
            m.stem_average[2],
            m.translucency,
        ];
    }
}

impl View {
    /// How far the view of a Biome can zoom, where 1 fits everything in view.
    pub const BIOME_ZOOMS: RangeInclusive<f32> = 0.25..=2048.;

    pub fn fit(&mut self) {
        self.zoom = 1.;
        self.pan = [0., 0.];
    }

    pub fn axes(self) -> [Vec3; 3] {
        let eye = direction(self.yaw, self.pitch);
        let right = Vec3::Y.cross(eye).normalize();
        [right, eye.cross(right), eye]
    }

    pub fn centre_on(&mut self, point: Vec3) {
        let [right, up, _] = self.axes();
        let scale = self.zoom / 0.72;
        self.pan = [-point.dot(right) * scale, point.dot(up) * scale];
    }

    /// Zooms in on a Biome by `factor`, as far as [`BIOME_ZOOMS`](Self::BIOME_ZOOMS)
    /// allows. What is at `cursor` stays there: an offset from the middle of the
    /// picture, in halves of its shorter side.
    pub fn zoom_at(&mut self, factor: f32, cursor: [f32; 2]) {
        let (least, most) = Self::BIOME_ZOOMS.into_inner();
        let zoom = (self.zoom * factor).clamp(least, most);
        for (offset, anchor) in self.pan.iter_mut().zip(cursor) {
            *offset = anchor + (*offset - anchor) * (zoom / self.zoom);
        }
        self.zoom = zoom;
    }

    /// Half the length of the view's shorter side, measured at the point it
    /// looks at. In stage units, like everything else here.
    pub(super) fn half(self) -> f32 {
        0.72 / self.zoom
    }

    /// The point that an Ecotope's camera looks at, in stage units.
    pub(super) fn focus(self) -> Vec3 {
        let [right, up, _] = self.axes();
        (up * self.pan[1] - right * self.pan[0]) * self.half()
    }

    /// The camera that draws the shadow map. Returns the matrix into its own
    /// space, then the one from there into clip space.
    ///
    /// The map covers a square around `origin`, about 1.8 times `scale` wide.
    pub(super) fn sunlight(self, scale: f32, origin: Vec3) -> (glam::DMat4, Mat4) {
        let eye = origin + 3. * scale * direction(self.sun, SUN_PITCH);
        let view = glam::dcamera::rh::view::look_at_mat4(
            eye.as_dvec3(),
            origin.as_dvec3(),
            glam::DVec3::Y,
        );
        // Swapping the near and far distances reverses the depth.
        let half = scale * LIGHT_HALF;
        let lens = orthographic(-half, half, -half, half, 6. * scale, 0.1 * scale);
        (view, lens)
    }

    /// The camera with parallel rays that shows a single specimen. Returns the
    /// matrix into its own space, then the one from there into clip space.
    ///
    /// The stage's origin is at `origin`, and one stage unit is `scale` long.
    fn parallel(self, size: [u32; 2], scale: f32, origin: Vec3) -> (DMat4, Mat4) {
        let eye = origin + 3. * scale * direction(self.yaw, self.pitch);
        let view = glam::dcamera::rh::view::look_at_mat4(
            eye.as_dvec3(),
            origin.as_dvec3(),
            glam::DVec3::Y,
        );
        let size = Vec2::from(size.map(|v| v as f32));
        let half = self.half() * scale;
        let Vec2 { x, y } = half * size / size.min_element();
        let [dx, dy] = self.pan.map(|pan| pan * half);
        // Swapping the near and far distances reverses the depth.
        let (far, near) = (6. * scale, 0.1 * scale);
        let lens = orthographic(-x - dx, x - dx, -y + dy, y + dy, far, near);
        (view, lens)
    }

    /// The matrix from stage units to clip space.
    fn stage(self, size: [u32; 2], eye: Option<Eye>) -> Mat4 {
        eye.map_or_else(
            || {
                let (view, lens) = self.parallel(size, 1., Vec3::ZERO);
                lens * view.as_mat4()
            },
            |eye| eye.stage(size),
        )
    }

    /// How `frame` asks to be drawn with LODlets.
    fn lodlets(self, frame: Frame<'_>) -> LodletsView {
        match (frame, self.plant) {
            (Frame::Plant { .. }, Some(plant)) => plant,
            _ => self.scene,
        }
    }

    /// How LODlets shows this view of `frame`.
    fn shot(self, size: [u32; 2], frame: Frame<'_>) -> Shot {
        let eye = frame.eye(self);
        let (origin, (scale, _)) = (frame.origin(), frame.lit());

        // Imitate another distance.
        let mut settings = self.lodlets(frame);
        if let Some(distance) = settings.distance {
            let own = eye.map_or_else(|| eye::distance(self, scale), |eye| eye.distance());
            // Whole scenes have too many triangles to show them all.
            let least = match frame {
                Frame::Ecotope | Frame::Biome { .. } => 1.,
                Frame::Specimen | Frame::Plant { .. } => 0.,
            };
            let factor = (distance / own).max(least);
            settings.quality = farther(settings.quality, factor);
            let floor = settings.budget.minimum.unwrap_or(ViewQuality::LOW);
            settings.budget.minimum = Some(farther(floor, factor));
        }
        if self.mode != Mode::Beautiful {
            settings.sky_occlusion = false;
            settings.voxel_shadows = false;
        }
        Shot {
            camera: match eye {
                Some(eye) => eye.camera(size, origin),
                None => self.parallel(size, scale, origin),
            },
            stage: self.stage(size, eye),
            settings,
        }
    }

    fn uniform(
        self,
        [w, h]: [u32; 2],
        at: [f32; 2],
        frame: Frame<'_>,
        sample: Sample,
    ) -> CameraUniform {
        let own = frame.eye(self);
        let eye = own.map_or(direction(self.yaw, self.pitch), |own| own.axes()[2]);
        let sun = direction(self.sun, SUN_PITCH);
        let view = self.stage([w, h], own);
        let distance = own.map_or(1., |own| own.distance() / own.width);
        let view = Mat4::from_translation(sample.shift.extend(0.)) * view;
        let position = own.map_or(eye.extend(0.), |own| (own.at / own.width).extend(1.));
        let (w, h) = (w as f32, h as f32);
        let (light, lens) = self.sunlight(1., Vec3::ZERO);
        let light = lens * light.as_mat4();
        // Fit the shadow map to the sampled terrain so the depth bias and
        // texel size shrink with the visible area without moving the eye.
        let light = if let Frame::Biome { centre, scale, .. } = frame {
            light * Mat4::from_scale(Vec3::splat(scale.recip())) * Mat4::from_translation(-centre)
        } else {
            light
        };
        CameraUniform {
            view: view.to_cols_array_2d(),
            inverse_view: view.as_dmat4().inverse().as_mat4().to_cols_array_2d(),
            position: position.to_array(),
            lens: [distance, sample.phase, 0., 0.],
            light: light.to_cols_array_2d(),
            eye: eye.extend(f32::from(self.paper)).to_array(),
            sun: sun.extend(self.power).to_array(),
            settings: [w, h, f32::from(self.mode as u8), f32::from(self.grid)],
            selection: [
                0.,
                self.focus as f32 * if self.isolate { -1. } else { 1. },
                at[0] * 2. - 1.,
                1. - at[1] * 2.,
            ],
            figure: match (self.figure, self.figure_at) {
                (false, _) => [0.; 4],
                (true, Some([x, z])) => [x, 0., z, 1.],
                (true, None) => [0., 0., 0., 2.],
            },
            ..bytemuck::Zeroable::zeroed()
        }
    }
}

/// Which part of every pixel a frame shows, for frames that get averaged. The
/// default is the middle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Sample {
    /// How far to move the picture, in clip space.
    pub shift: Vec2,
    /// Changes the patterns of partly covered pixels. From 0 to 1.
    pub phase: f32,
}

#[derive(Clone, Copy)]
pub struct Ground<'a> {
    pub terrain: &'a terrain::Scene,
    pub survey: &'a Survey,
    pub paint: &'a TextureView,
    /// Paints the ground outside the survey, and must cover the whole region if
    /// any of that is in view. See [`Frame::surround`].
    pub beyond: &'a TextureView,
    pub canopy: Option<&'a atlas::Canopy>,
    /// Whether to draw the borders between regions.
    pub borders: bool,
    pub pick_id: u32,
}

impl Ground<'_> {
    /// `cover` in shaders/camera.wesl: the centre and half the size in metres of
    /// the square in which cover is drawn one by one. The last value is 1 if the
    /// canopy tiles continue it outside.
    fn cover(&self) -> [f32; 4] {
        let survey = self.survey;
        let centre = (survey.centre - survey.region.centre).as_vec2();
        let continues = self.canopy.is_some() && survey.span < survey.region.span;
        let half = 0.5 * survey.span as f32;
        [centre.x, centre.y, half, f32::from(continues)]
    }
}

/// Converts a place from 0 to 1 across and down the picture to its offset from
/// the middle, right and down, as a share of half the picture's shorter side.
pub(super) fn screen(at: [f32; 2], size: [u32; 2]) -> Vec2 {
    let size = Vec2::from(size.map(|v| v as f32));
    (Vec2::from(at) * 2. - 1.) * size / size.min_element()
}

#[derive(Clone, Copy)]
pub enum Frame<'a> {
    Specimen,
    /// The same view of a single plant that LODlets draws. The first batch must
    /// be its mesh.
    Plant {
        /// The middle of the mesh, in metres.
        centre: Vec3,
        /// The longest side of the mesh, in metres.
        size: f32,
    },
    Ecotope,
    Biome {
        span: f32,
        centre: Vec3,
        scale: f32,
        ground: Option<Ground<'a>>,
        /// The perspective camera. Without one, the camera sees parallel rays.
        eye: Option<Eye>,
    },
}

impl Frame<'static> {
    /// The frame of a single plant whose mesh measures `own`.
    pub fn plant(own: &Measured) -> Self {
        let [low, high] = [own.min, own.max].map(Vec3::from);
        Self::Plant {
            centre: 0.5 * (low + high),
            size: (high - low).max_element(),
        }
    }
}

impl<'a> Frame<'a> {
    /// Paints the ground outside a Biome's close window like that of `whole`, a
    /// frame of its entire region. Changes nothing else.
    pub fn surround(&mut self, whole: Frame<'a>) {
        if let Self::Biome {
            ground: Some(ground),
            ..
        } = self
            && let Self::Biome {
                ground: Some(whole),
                ..
            } = whole
        {
            ground.beyond = whole.paint;
        }
    }

    /// The perspective camera that shows the frame, or `None` for parallel rays.
    fn eye(self, view: View) -> Option<Eye> {
        match self {
            Self::Specimen | Self::Plant { .. } => None,
            Self::Ecotope => Some(Eye::free(view)),
            Self::Biome { eye, .. } => eye,
        }
    }

    /// The stage's origin in metres, from the point that objects count from.
    fn origin(self) -> Vec3 {
        match self {
            Self::Plant { centre, .. } => centre,
            // Objects stand on the ground, but the origin is higher up.
            Self::Ecotope => Vec3::Y * super::ecotope::FLAT_CENTRE,
            Self::Specimen | Self::Biome { .. } => Vec3::ZERO,
        }
    }

    /// Where the shadow map is: its scale and centre in metres, as
    /// [`View::sunlight`] takes them, from the origin of the stage.
    fn lit(self) -> (f32, Vec3) {
        match self {
            Self::Specimen => (1., Vec3::ZERO),
            Self::Plant { size, .. } => (size, Vec3::ZERO),
            Self::Ecotope => (super::ecotope::WIDTH, Vec3::ZERO),
            Self::Biome {
                span,
                centre,
                scale,
                ..
            } => (span * scale, span * centre),
        }
    }
}

/// Reads part of a buffer back once the submitted work is done.
#[cfg(test)]
fn read_words(
    device: &Device,
    queue: &Queue,
    buffer: &Buffer,
    bytes: std::ops::Range<u64>,
) -> Vec<u32> {
    let staging = device.create_buffer(&BufferDescriptor {
        label: None,
        size: bytes.end - bytes.start,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(buffer, bytes.start, &staging, 0, staging.size());
    queue.submit([encoder.finish()]);
    staging.map_async(MapMode::Read, .., |r| r.unwrap());
    device.poll(PollType::wait_indefinitely()).unwrap();
    let view = staging.get_mapped_range(..).unwrap();
    bytemuck::pod_collect_to_vec(&view)
}

/// A batch owns a handle to part of a buffer of transforms. A transform whose
/// last element is 0 isn't drawn.
#[derive(Clone)]
pub struct Transforms {
    buffer: Buffer,
    bytes: std::ops::Range<u64>,
    /// The indirect draw that holds how many of them to draw, and its offset
    /// in bytes. `None` draws them all.
    draw: Option<(Buffer, u64)>,
}

impl Transforms {
    pub const STRIDE: u64 = size_of::<[f32; 16]>() as u64;

    /// Every transform in part of `buffer`. `bytes` must start and end on whole
    /// transforms.
    pub fn range(buffer: &Buffer, bytes: std::ops::Range<u64>) -> Self {
        debug_assert!(bytes.start <= bytes.end && bytes.end <= buffer.size());
        debug_assert!(
            bytes.start.is_multiple_of(Self::STRIDE) && bytes.end.is_multiple_of(Self::STRIDE)
        );
        Self {
            buffer: buffer.clone(),
            bytes,
            draw: None,
        }
    }

    /// Transforms that hold for one frame, for a mesh. The GPU writes how
    /// many of the first ones to draw, and the mesh's vertices, in the
    /// indirect draw `offset` bytes into `draws`.
    pub fn counted(
        buffer: &Buffer,
        bytes: std::ops::Range<u64>,
        draws: &Buffer,
        offset: u64,
    ) -> Self {
        Self {
            draw: Some((draws.clone(), offset)),
            ..Self::range(buffer, bytes)
        }
    }

    /// The number of transforms, which is the most that can be drawn.
    pub fn count(&self) -> u32 {
        ((self.bytes.end - self.bytes.start) / Self::STRIDE) as u32
    }

    /// How many transforms are drawn. Submit the commands that write them
    /// first.
    #[cfg(test)]
    pub fn drawn(&self, device: &Device, queue: &Queue) -> u32 {
        match self.live_draw(device, queue) {
            Some([0, _]) => 0,
            Some([_, instances]) => instances,
            None if !self.buffer.usage().contains(BufferUsages::COPY_SRC) => self.count(),
            None => self.read(device, queue).len() as u32,
        }
    }

    /// The transforms that are drawn, read back from the GPU. Submit the
    /// commands that write them first.
    #[cfg(test)]
    pub fn read(&self, device: &Device, queue: &Queue) -> Vec<[f32; 16]> {
        let words = read_words(device, queue, &self.buffer, self.bytes.clone());
        let rows = words.as_chunks::<16>().0.iter();
        let mut rows: Vec<_> = rows.map(|m| m.map(f32::from_bits)).collect();
        match self.live_draw(device, queue) {
            Some([vertices, instances]) => {
                rows.truncate(if vertices == 0 { 0 } else { instances as usize });
                assert!(rows.iter().all(|m| m[15] != 0.), "a hidden copy is drawn");
            }
            None => rows.retain(|m| m[15] != 0.),
        }
        rows
    }

    /// How many vertices and instances the GPU chose to draw, or `None` if
    /// it draws every transform. Submit the commands that choose first.
    #[cfg(test)]
    pub fn live_draw(&self, device: &Device, queue: &Queue) -> Option<[u32; 2]> {
        let (draws, offset) = self.draw.as_ref()?;
        let words = read_words(device, queue, draws, *offset..*offset + 16);
        Some([words[0], words[1]])
    }

    fn slice_from(&self, first: u32) -> BufferSlice<'_> {
        self.buffer
            .slice(self.bytes.start + u64::from(first) * Self::STRIDE..self.bytes.end)
    }
}

impl From<Buffer> for Transforms {
    fn from(buffer: Buffer) -> Self {
        Self::range(&buffer, 0..buffer.size())
    }
}

#[derive(Clone, Copy)]
pub enum Draw<'a> {
    Mesh,
    /// Ground cover as cards, which a Biome's canopy tiles replace from far above.
    Card(&'a Atlas),
    /// Placed assets as cards, which stay visible at every distance.
    Asset(&'a Atlas),
}

impl<'a> Draw<'a> {
    fn card(self) -> Option<&'a Atlas> {
        match self {
            Self::Card(atlas) | Self::Asset(atlas) => Some(atlas),
            Self::Mesh => None,
        }
    }
}

pub struct Batch<'a> {
    /// One-based scene label, shared by all draws of a group. Zero
    /// leaves single-specimen part picking to the vertex shader.
    pub pick_id: u32,
    pub cast_shadow: bool,
    pub mesh: &'a GpuMesh,
    pub draw: Draw<'a>,
    pub transforms: Transforms,
}

impl Batch<'_> {
    /// Returns the sprigs for a mesh draw. When the GPU determines the tree count,
    /// use [`without_sprigs`](super::without_sprigs) before generating the mesh.
    fn sprigs(&self) -> Option<&Sprigs> {
        let sprigs = self.mesh.sprigs.as_ref();
        debug_assert!(sprigs.is_none() || self.transforms.draw.is_none());
        sprigs.filter(|_| matches!(self.draw, Draw::Mesh))
    }
}

pub struct Stage {
    /// By [`GroundMode`]. The colours are for a [`Target`].
    ground: [GroundPass; 3],
    /// The colours for a [`Viewer`].
    ground_averaged: GroundPass,
    identity: Buffer,
    baker: RenderPipeline,
    solids: std::sync::OnceLock<std::sync::Arc<super::ecotope::solids::Kernels>>,
    composite: RenderPipeline,
    views: Buffer,
    downsample: RenderPipeline,
    select_card: RenderPipeline,
    empty_bounds: Buffer,
    cast: RenderPipeline,
    cast_card: RenderPipeline,
    pick: RenderPipeline,
    pub(super) maps: super::maps::Maps,
    repeat: Sampler,
    floor_pick: RenderPipeline,
    /// For a [`Target`], then for a [`Viewer`].
    shading: [Shading; 2],
    /// For a [`Target`].
    developer: Developer,
    sprigs: SprigPipelines,
    shadow: TextureView,
    sampler: Sampler,
}

/// Pipelines that draw what the camera sees.
struct Shading {
    cards: RenderPipeline,
    floor: RenderPipeline,
    figure: RenderPipeline,
    meshes: RenderPipeline,
    sprigs: RenderPipeline,
}

/// Pipelines for casting the shadows of sprigs and picking them.
struct SprigPipelines {
    cast: RenderPipeline,
    pick: RenderPipeline,
}

/// What a scene is drawn on.
enum Canvas<'a> {
    /// Four samples per pixel, all in one frame.
    Target(&'a Target),
    /// One sample per pixel, averaged with those of earlier frames. Draws the
    /// objects as well.
    Viewer(&'a mut Viewer),
}

/// Resources bound for each pass that draws this batch's sprigs.
struct SprigGroups {
    cast: Option<BindGroup>,
    shade: BindGroup,
    pick: Option<BindGroup>,
}

/// Size-dependent attachments are shared between draws of the same size.
pub struct Target {
    pub size: [u32; 2],
    pub(super) exposure: Exposure,
}

pub(super) fn attachment(
    device: &Device,
    [width, height]: [u32; 2],
    format: TextureFormat,
    sample_count: u32,
) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some("Studio attachment"),
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            format,
            mip_level_count: 1,
            sample_count,
            dimension: TextureDimension::D2,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default())
}

fn shadow_map(device: &Device) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some("Studio shadow depth"),
            size: Extent3d {
                width: SHADOW_SIZE,
                height: SHADOW_SIZE,
                depth_or_array_layers: 1,
            },
            format: DEPTH,
            dimension: TextureDimension::D2,
            mip_level_count: 1,
            sample_count: 1,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default())
}

impl Target {
    pub fn new(device: &Device, size: [u32; 2]) -> Self {
        Self {
            size,
            exposure: Exposure::new(device, size, 4),
        }
    }
}

impl Stage {
    pub fn new(device: &Device) -> Self {
        let module = |label, wgsl: &'static str| {
            device.create_shader_module(ShaderModuleDescriptor {
                label: Some(label),
                source: ShaderSource::Wgsl(wgsl.into()),
            })
        };
        let meshes = module("Studio meshes", STAGE_WGSL);
        let impostors = module("Studio impostors", IMPOSTORS_WGSL);
        let ground_module = module("Studio Biome ground", BIOME_WGSL);
        let buffers = [
            Some(VertexBufferLayout {
                array_stride: size_of::<Vertex>() as u64,
                step_mode: VertexStepMode::Vertex,
                attributes: &[
                    VertexAttribute {
                        format: VertexFormat::Float32x3,
                        offset: 0,
                        shader_location: 0,
                    },
                    VertexAttribute {
                        format: VertexFormat::Uint32,
                        offset: 12,
                        shader_location: 1,
                    },
                    VertexAttribute {
                        format: VertexFormat::Float32x3,
                        offset: 16,
                        shader_location: 2,
                    },
                    VertexAttribute {
                        format: VertexFormat::Float32x3,
                        offset: 32,
                        shader_location: 3,
                    },
                    VertexAttribute {
                        format: VertexFormat::Uint32,
                        offset: 44,
                        shader_location: 4,
                    },
                    VertexAttribute {
                        format: VertexFormat::Float32x2,
                        offset: 48,
                        shader_location: 5,
                    },
                    VertexAttribute {
                        format: VertexFormat::Uint32,
                        offset: 28,
                        shader_location: 6,
                    },
                    VertexAttribute {
                        format: VertexFormat::Uint32x2,
                        offset: 56,
                        shader_location: 11,
                    },
                ],
            }),
            Some(VertexBufferLayout {
                array_stride: 64,
                step_mode: VertexStepMode::Instance,
                attributes: &vertex_attr_array![7=>Float32x4,8=>Float32x4,9=>Float32x4,10=>Float32x4],
            }),
        ];
        // Each placement draws another sprig on the same tree. A zero stride keeps
        // the tree's position, orientation and scale fixed across those placements.
        let sprig_buffers = [
            buffers[0].clone(),
            buffers[1].clone().map(|layout| VertexBufferLayout {
                array_stride: 0,
                ..layout
            }),
            Some(VertexBufferLayout {
                array_stride: size_of::<Placement>() as u64,
                step_mode: VertexStepMode::Instance,
                attributes: &vertex_attr_array![12=>Float32x4,13=>Float32x4,14=>Float32x4,15=>Uint32x3],
            }),
        ];
        let make = |vertex: &str, fragment: Option<&str>, averaged: bool| {
            let floor = vertex == "stage";
            let figure = vertex == "figure_vertex";
            let floor_pick = fragment == Some("floor_pick");
            let ground = vertex.starts_with("ground_");
            let sprig = vertex.starts_with("sprig_");
            let pick = matches!(vertex, "pick_vertex" | "sprig_pick" | "card_selection")
                || fragment == Some("ground_pick");
            let tile = vertex == "tile_model";
            let bake = vertex == "bake_model" || tile;
            let card = tile || matches!(vertex, "card_model" | "card_selection" | "card_cast");
            let cast = matches!(vertex, "shadow_vertex" | "sprig_shadow" | "card_cast")
                || fragment == Some("ground_mask");
            let module = if ground {
                &ground_module
            } else if bake || card {
                &impostors
            } else {
                &meshes
            };
            let pair = [Some(FORMAT.into()), Some(atlas::DETAIL.into())];
            let single = |format: TextureFormat| [Some(format.into()), None];
            let light = LIGHT.map(|format| Some(format.into()));
            let targets = if pick {
                single(TextureFormat::R32Uint)
            } else if floor_pick {
                single(FLOOR_PICK)
            } else {
                light
            };
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(vertex),
                layout: None,
                vertex: VertexState {
                    module,
                    entry_point: Some(vertex),
                    buffers: if floor || ground || figure {
                        &[]
                    } else if card {
                        &buffers[1..]
                    } else if sprig {
                        &sprig_buffers
                    } else {
                        &buffers
                    },
                    compilation_options: Default::default(),
                },
                fragment: fragment.map(|name| FragmentState {
                    module,
                    entry_point: Some(name),
                    targets: if cast {
                        &[]
                    } else if bake {
                        &pair
                    } else if pick || floor_pick {
                        &targets[..1]
                    } else {
                        &targets
                    },
                    compilation_options: Default::default(),
                }),
                primitive: PrimitiveState {
                    topology: if card || figure {
                        PrimitiveTopology::TriangleStrip
                    } else {
                        PrimitiveTopology::TriangleList
                    },
                    ..Default::default()
                },
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(true),
                    // Depth is reversed: 1 is nearest, and 0 is infinitely far.
                    depth_compare: Some(CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: MultisampleState {
                    count: if pick || cast || tile || floor_pick || averaged {
                        1
                    } else {
                        4
                    },
                    alpha_to_coverage_enabled: !averaged && (vertex == "card_model" || figure),
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            })
        };
        let pipeline = |vertex, fragment| make(vertex, fragment, false);
        let shading = |averaged, [cards, figure]: [&str; 2]| Shading {
            cards: make("card_model", Some(cards), averaged),
            floor: make("stage", Some("backdrop"), averaged),
            figure: make("figure_vertex", Some(figure), averaged),
            meshes: make("model", Some("shade"), averaged),
            sprigs: make("sprig_model", Some("shade"), averaged),
        };
        let ground = |fragment, averaged| GroundPass {
            mesh: make("ground_mesh", Some(fragment), averaged),
            join: make("ground_join", Some(fragment), averaged),
            field: make("ground_field", Some(fragment), averaged),
            tiles: Default::default(),
        };
        Self {
            ground: ["ground_colour", "ground_mask", "ground_pick"]
                .map(|fragment| ground(fragment, false)),
            ground_averaged: ground("ground_colour", true),
            composite: pipeline("tile_model", Some("tile_pixel")),
            baker: pipeline("bake_model", Some("bake_pixel")),
            select_card: pipeline("card_selection", Some("pick_card")),
            downsample: atlas::downsample(device),
            views: super::ecotope::buffer(
                device,
                &(0..atlas::FRAMES.pow(2))
                    .map(|i| {
                        glam::Mat4::from_translation(Vec3::new(
                            (i % atlas::FRAMES) as f32,
                            (i / atlas::FRAMES) as f32,
                            0.,
                        ))
                        .to_cols_array()
                    })
                    .collect::<Vec<_>>(),
            ),
            identity: super::ecotope::buffer(device, &[glam::Mat4::IDENTITY.to_cols_array()]),
            empty_bounds: device.create_buffer(&BufferDescriptor {
                label: Some("Empty scene"),
                size: 32,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            }),
            solids: Default::default(),
            cast: pipeline("shadow_vertex", Some("mask")),
            cast_card: pipeline("card_cast", Some("card_mask")),
            pick: pipeline("pick_vertex", Some("id_at")),
            maps: Default::default(),
            repeat: device.create_sampler(&SamplerDescriptor {
                address_mode_u: AddressMode::Repeat,
                address_mode_v: AddressMode::Repeat,
                min_filter: FilterMode::Linear,
                mag_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::Linear,
                ..Default::default()
            }),
            floor_pick: pipeline("stage", Some("floor_pick")),
            shading: [
                shading(false, ["shade_card", "figure_pixel"]),
                shading(true, ["shade_card_dithered", "figure_dithered"]),
            ],
            developer: Developer::multisampled(device),
            sprigs: SprigPipelines {
                cast: pipeline("sprig_shadow", Some("mask")),
                pick: pipeline("sprig_pick", Some("id_at")),
            },
            shadow: shadow_map(device),
            sampler: device.create_sampler(&SamplerDescriptor {
                compare: Some(CompareFunction::GreaterEqual),
                min_filter: FilterMode::Linear,
                mag_filter: FilterMode::Linear,
                ..Default::default()
            }),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        queue: &Queue,
        device: &Device,
        encoder: &mut CommandEncoder,
        mesh: &GpuMesh,
        target: &Target,
        output: &TextureView,
        view: View,
        pick: Option<Pick>,
    ) {
        self.draw_batches(
            queue,
            device,
            encoder,
            &[Batch {
                cast_shadow: true,
                pick_id: 0,
                mesh,
                transforms: self.identity.clone().into(),
                draw: Draw::Mesh,
            }],
            target,
            output,
            view,
            pick,
            Frame::Specimen,
        );
    }

    /// Bake all views in one instanced draw. The indirect path
    /// issues one draw for each view, using the same GPU-generated mesh.
    pub fn bake(
        &mut self,
        queue: &Queue,
        device: &Device,
        encoder: &mut CommandEncoder,
        mesh: &GpuMesh,
    ) -> Atlas {
        // End at one texel per frame, preserving its integrated coverage.
        let atlas = Atlas::new(
            device,
            [atlas::VIEW * atlas::FRAMES; 2],
            atlas::VIEW.ilog2() + 1,
        );
        self.refresh(queue, device, encoder, mesh, &atlas);
        atlas
    }

    pub fn refresh(
        &mut self,
        queue: &Queue,
        device: &Device,
        encoder: &mut CommandEncoder,
        mesh: &GpuMesh,
        atlas: &Atlas,
    ) {
        let group = self.bake_group(queue, device, mesh);
        atlas.render(device, encoder, &self.downsample, 4, |pass| {
            pass.set_pipeline(&self.baker);
            pass.set_bind_group(0, &group, &[]);
            draw_mesh(
                pass,
                &Batch {
                    cast_shadow: false,
                    pick_id: 0,
                    mesh,
                    draw: Draw::Mesh,
                    transforms: self.views.clone().into(),
                },
            );
        });
    }

    fn bake_group(&mut self, queue: &Queue, device: &Device, mesh: &GpuMesh) -> BindGroup {
        let maps = &mesh.materials;
        let size = [atlas::VIEW; 2];
        let view = View::default();
        let mut camera = view.uniform(size, [0.; 2], Frame::Specimen, Sample::default());
        camera.material(maps);
        let camera = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Specimen materials"),
            usage: BufferUsages::UNIFORM,
            contents: bytemuck::bytes_of(&camera),
        });
        let base = self.maps.get(device, queue, maps.surface.as_deref());
        let bark_detail = self.maps.detail(maps.surface.as_deref(), &base);
        let leaf = self.maps.get(device, queue, maps.leaf.as_deref());
        let leaf_detail = self.maps.detail(maps.leaf.as_deref(), &leaf);
        let other = self.maps.get(device, queue, maps.secondary.as_deref());
        let other_detail = self.maps.detail(maps.secondary.as_deref(), &other);
        let entries = [
            BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            },
            BindGroupEntry {
                binding: 1,
                resource: mesh.bounds.as_entire_binding(),
            },
            BindGroupEntry {
                binding: 4,
                resource: BindingResource::TextureView(&base),
            },
            BindGroupEntry {
                binding: 5,
                resource: BindingResource::TextureView(&leaf),
            },
            BindGroupEntry {
                binding: 6,
                resource: BindingResource::TextureView(&other),
            },
            BindGroupEntry {
                binding: 7,
                resource: BindingResource::Sampler(&self.repeat),
            },
            BindGroupEntry {
                binding: 8,
                resource: BindingResource::TextureView(&bark_detail),
            },
            BindGroupEntry {
                binding: 9,
                resource: BindingResource::TextureView(&leaf_detail),
            },
            BindGroupEntry {
                binding: 10,
                resource: BindingResource::TextureView(&other_detail),
            },
        ];
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("Specimen bake"),
            layout: &self.baker.get_bind_group_layout(0),
            entries: &entries,
        })
    }

    /// Render the cover layers into the same top-down coverage buffer.
    /// The depth test selects the uppermost specimen across Ecotope edges.
    pub fn composite(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        canopy: &atlas::Canopy,
        batches: &[Batch<'_>],
    ) {
        let view = View::default();
        let mut camera = view.uniform([1, 1], [0.; 2], Frame::Specimen, Sample::default());
        camera.material(&Default::default());
        camera.lod[0] = canopy.grid[3];
        camera.tile = canopy.grid;
        let camera = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("World tiles"),
            usage: BufferUsages::UNIFORM,
            contents: bytemuck::bytes_of(&camera),
        });
        let layout = self.composite.get_bind_group_layout(0);
        canopy
            .atlas
            .render(device, encoder, &self.downsample, 1, |pass| {
                pass.set_pipeline(&self.composite);
                for batch in batches {
                    let Some(card) = batch.draw.card() else {
                        continue;
                    };
                    let group = device.create_bind_group(&BindGroupDescriptor {
                        label: Some("Canopy source"),
                        layout: &layout,
                        entries: &[
                            BindGroupEntry {
                                binding: 0,
                                resource: camera.as_entire_binding(),
                            },
                            BindGroupEntry {
                                binding: 1,
                                resource: batch.mesh.bounds.as_entire_binding(),
                            },
                            BindGroupEntry {
                                binding: 5,
                                resource: BindingResource::TextureView(&card.colour),
                            },
                            BindGroupEntry {
                                binding: 6,
                                resource: BindingResource::TextureView(&card.detail),
                            },
                            BindGroupEntry {
                                binding: 7,
                                resource: BindingResource::Sampler(&self.repeat),
                            },
                        ],
                    });
                    pass.set_bind_group(0, &group, &[]);
                    draw_mesh(pass, batch);
                }
            });
    }

    /// Draws a scene in a single frame, without LODlets models.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_batches(
        &mut self,
        queue: &Queue,
        device: &Device,
        encoder: &mut CommandEncoder,
        batches: &[Batch<'_>],
        target: &Target,
        output: &TextureView,
        view: View,
        pick: Option<Pick>,
        frame: Frame<'_>,
    ) {
        let canvas = Canvas::Target(target);
        self.draw_on(
            (device, queue),
            encoder,
            batches,
            (canvas, output),
            view,
            pick,
            frame,
        )
        .expect("a target draws no models");
    }

    /// Draws the next frame of a scene or plant with its LODlets models, and
    /// averages it with earlier ones. Call this again until [`Viewer::settled`]
    /// for a smooth picture.
    ///
    /// A batch whose group also has objects in `viewer` only serves to pick them.
    ///
    /// # Errors
    ///
    /// When there are more objects than the device can draw.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_scene(
        &mut self,
        gpu: (&Device, &Queue),
        encoder: &mut CommandEncoder,
        batches: &[Batch<'_>],
        viewer: &mut Viewer,
        output: &TextureView,
        view: View,
        pick: Option<Pick>,
        frame: Frame<'_>,
    ) -> Result<(), String> {
        let canvas = (Canvas::Viewer(viewer), output);
        self.draw_on(gpu, encoder, batches, canvas, view, pick, frame)
    }

    /// Draws the next frame of a single plant whose model is in `viewer`, as
    /// [`draw_scene`](Self::draw_scene) does. The picture is framed and lit as
    /// [`draw`](Self::draw) would, but always in its own colours and without focus
    /// on a part. `frame` must describe `mesh`, which only serves
    /// to pick its parts.
    ///
    /// # Errors
    ///
    /// When there are more objects than the device can draw.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_plant(
        &mut self,
        gpu: (&Device, &Queue),
        encoder: &mut CommandEncoder,
        mesh: &GpuMesh,
        viewer: &mut Viewer,
        output: &TextureView,
        view: View,
        pick: Option<Pick>,
        frame: Frame<'_>,
    ) -> Result<(), String> {
        let batches = [Batch {
            cast_shadow: false,
            pick_id: 0,
            mesh,
            transforms: self.identity.clone().into(),
            draw: Draw::Mesh,
        }];
        // A model has no separate parts to leave out, so any part can be picked. It
        // has no colours or wires for them either.
        let mode = Some(view.mode).filter(|mode| mode.is_lit());
        let view = View {
            mode: mode.unwrap_or_default(),
            focus: 0,
            isolate: false,
            ..view
        };
        self.draw_scene(gpu, encoder, &batches, viewer, output, view, pick, frame)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_on(
        &mut self,
        (device, queue): (&Device, &Queue),
        encoder: &mut CommandEncoder,
        batches: &[Batch<'_>],
        (mut canvas, output): (Canvas<'_>, &TextureView),
        view: View,
        pick: Option<Pick>,
        frame: Frame<'_>,
    ) -> Result<(), String> {
        let (size, sample) = match &mut canvas {
            Canvas::Target(target) => (target.size, Sample::default()),
            Canvas::Viewer(viewer) => (viewer.size(), viewer.advance((view, frame.eye(view)))),
        };
        let shading = &self.shading[usize::from(matches!(canvas, Canvas::Viewer(..)))];
        // Models replace the batches of the same group, except for picking.
        let modelled: BTreeSet<u32> = match &canvas {
            Canvas::Target(_) => BTreeSet::new(),
            Canvas::Viewer(viewer) => viewer.pick_ids().clone(),
        };
        let shown = |batch: &Batch<'_>| !modelled.contains(&batch.pick_id);
        // Use each view's pixels per metre to size impostors separately
        // on screen and in the shadow map.
        let eye = frame.eye(view);
        let pixels = match (frame, eye) {
            (_, Some(eye)) => eye.pixels(size) / eye.distance(),
            (Frame::Biome { span, .. }, None) => {
                size[0].min(size[1]) as f32 * view.zoom / (1.44 * span)
            }
            _ => 0.,
        };
        let shadow_texels = match frame {
            Frame::Specimen | Frame::Plant { .. } => 0.,
            _ => self.shadow.texture().width() as f32 / (2. * LIGHT_HALF * frame.lit().0),
        };
        let ground = match frame {
            Frame::Biome { ground, .. } => ground,
            _ => None,
        };
        // Skip cover that the canopy tiles replace everywhere in the view.
        let canopy = ground.and_then(|g| g.canopy);
        let replaced = ground.zip(canopy).is_some_and(|(land, canopy)| {
            let (pixels, pitch) = match eye {
                Some(eye) => {
                    let largest = eye.stretch(size) / land.survey.nearest(eye.at);
                    (eye.pixels(size) * largest, eye.lowest_pitch(size))
                }
                None => (pixels, view.pitch),
            };
            canopy.fraction(pixels, pitch) == 1.
        });
        let fallback = procgena_gpu::Materials::default();
        // The floor still needs a camera in an empty Ecotope. Bind only
        // one aligned record at a time, even when the full buffer exceeds
        // the maximum size of a uniform binding. The last record is for a
        // Biome's ground, which the batches' own settings must not change.
        let count = batches.len().max(1);
        let bytes = size_of::<CameraUniform>() as u64;
        let stride =
            bytes.next_multiple_of(device.limits().min_uniform_buffer_offset_alignment.into());
        let ground_record = stride * count as u64;
        let cameras = device.create_buffer(&BufferDescriptor {
            label: Some("Studio cameras"),
            size: ground_record + bytes,
            usage: BufferUsages::UNIFORM,
            mapped_at_creation: true,
        });
        let mut mapped = cameras.get_mapped_range_mut(..).unwrap();
        let at = pick.as_ref().map_or([0.; 2], |p| p.at);
        let mut camera = view.uniform(size, at, frame, sample);
        match frame {
            Frame::Specimen | Frame::Plant { .. } => {}
            Frame::Ecotope => camera.entry[3] = super::ecotope::WIDTH,
            Frame::Biome { scale, span, .. } => {
                camera.entry[1] = scale;
                camera.entry[3] = span;
                // Stand the figure on the surveyed terrain. Without a
                // click it stands at the centre of the view.
                camera.figure = match ground {
                    Some(land) if view.figure => {
                        let middle = || match eye {
                            Some(eye) => eye.focus.xz(),
                            None => (land.survey.hit(view, Vec2::ZERO) * span).xz(),
                        };
                        let xz = view.figure_at.map_or_else(middle, Vec2::from);
                        land.survey.ground_at(xz).extend(1.).to_array()
                    }
                    _ => [0.; 4],
                };
            }
        }
        // A Biome's click lands on its terrain, found on the CPU. The flat
        // floors are found on the GPU in the pick pass below.
        let biome_click = match (frame, &pick) {
            (Frame::Biome { span, .. }, Some(pick)) => ground.and_then(|land| {
                let screen = screen(pick.at, size);
                let point = match eye {
                    Some(eye) => land.survey.along(eye.at, eye.ray(screen))?,
                    None => land.survey.hit(view, screen) * span,
                };
                Some(point.xz().to_array())
            }),
            _ => None,
        };
        let has_canopy = f32::from(canopy.is_some());
        camera.lod = [pixels, has_canopy, shadow_texels, SHADOW_PIXELS];
        camera.tile = canopy.map_or([0.; 4], |c| c.grid);
        camera.cover = ground.map_or([0.; 4], |land| land.cover());
        mapped
            .slice(ground_record as usize..)
            .copy_from_slice(bytemuck::bytes_of(&camera));
        let mut groups = Vec::with_capacity(count);
        let mut sprig_groups = Vec::with_capacity(count);
        // The figure and the floor readback use the first camera record.
        let mut figure_group = None;
        let mut floor_pick_group = None;
        let mut light_group = None;
        for i in 0..count {
            let mesh = batches.get(i).map(|b| b.mesh);
            let maps = mesh.map_or(&fallback, |m| &m.materials);
            let base = self.maps.get(device, queue, maps.surface.as_deref());
            let bark_detail = self.maps.detail(maps.surface.as_deref(), &base);
            let draw = batches.get(i).map_or(Draw::Mesh, |b| b.draw);
            // The canopy tiles hold only ground cover, so other cards never fade into them.
            camera.lod[1] = if matches!(draw, Draw::Asset(_)) {
                0.
            } else {
                has_canopy
            };
            let card = draw.card();
            let leaf = card
                .map(|a| a.colour.clone())
                .unwrap_or_else(|| self.maps.get(device, queue, maps.leaf.as_deref()));
            let leaf_detail = self.maps.detail(maps.leaf.as_deref(), &leaf);
            let other = card
                .map(|a| a.detail.clone())
                .unwrap_or_else(|| self.maps.get(device, queue, maps.secondary.as_deref()));
            let other_detail = self.maps.detail(maps.secondary.as_deref(), &other);
            camera.material(maps);
            camera.entry[0] = batches.get(i).map_or(0., |b| b.pick_id as f32);
            camera.entry[2] = f32::from(!matches!(draw, Draw::Mesh));
            let offset = i as u64 * stride;
            mapped
                .slice(offset as usize..(offset + bytes) as usize)
                .copy_from_slice(bytemuck::bytes_of(&camera));
            let entries = [
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::Buffer(BufferBinding {
                        buffer: &cameras,
                        offset,
                        size: BufferSize::new(bytes),
                    }),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: mesh
                        .map_or(&self.empty_bounds, |m| &m.bounds)
                        .as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::TextureView(&self.shadow),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: BindingResource::Sampler(&self.sampler),
                },
                BindGroupEntry {
                    binding: 4,
                    resource: BindingResource::TextureView(&base),
                },
                BindGroupEntry {
                    binding: 5,
                    resource: BindingResource::TextureView(&leaf),
                },
                BindGroupEntry {
                    binding: 6,
                    resource: BindingResource::TextureView(&other),
                },
                BindGroupEntry {
                    binding: 7,
                    resource: BindingResource::Sampler(&self.repeat),
                },
                BindGroupEntry {
                    binding: 8,
                    resource: BindingResource::TextureView(&bark_detail),
                },
                BindGroupEntry {
                    binding: 9,
                    resource: BindingResource::TextureView(&leaf_detail),
                },
                BindGroupEntry {
                    binding: 10,
                    resource: BindingResource::TextureView(&other_detail),
                },
            ];
            let group = |pipeline: &RenderPipeline, bindings: &[usize]| {
                device.create_bind_group(&BindGroupDescriptor {
                    label: Some("Studio scene"),
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &bindings
                        .iter()
                        .map(|i| entries[*i].clone())
                        .collect::<Vec<_>>(),
                })
            };
            groups.push((
                if !batches.get(i).is_some_and(|b| b.cast_shadow && shown(b)) {
                    None
                } else if card.is_none() {
                    Some(group(&self.cast, &[0, 1, 5, 7]))
                } else if pixels >= 1. {
                    Some(group(&self.cast_card, &[0, 1, 5, 6, 7]))
                } else {
                    None
                },
                if card.is_some() {
                    group(&shading.cards, &[0, 1, 2, 3, 5, 6, 7])
                } else {
                    group(&shading.meshes, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10])
                },
                pick.as_ref().map(|_| {
                    if card.is_some() {
                        group(&self.select_card, &[0, 1, 5, 6, 7])
                    } else {
                        group(&self.pick, &[0, 1, 5, 7])
                    }
                }),
                (i == 0).then(|| group(&shading.floor, &[0, 1, 2, 3])),
            ));
            sprig_groups.push(batches.get(i).filter(|b| b.sprigs().is_some()).map(|b| {
                let pipelines = &self.sprigs;
                SprigGroups {
                    cast: (b.cast_shadow && shown(b))
                        .then(|| group(&pipelines.cast, &[0, 1, 5, 7])),
                    shade: group(&shading.sprigs, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]),
                    pick: pick
                        .is_some()
                        .then(|| group(&pipelines.pick, &[0, 1, 5, 7])),
                }
            }));
            if i == 0 {
                figure_group = Some(group(&shading.figure, &[0, 1]));
                floor_pick_group = Some(group(&self.floor_pick, &[0, 1]));
                if let Canvas::Viewer(viewer) = &canvas {
                    light_group = Some(group(viewer.lighting(), &[0, 2, 3]));
                }
            }
        }
        drop(mapped);
        cameras.unmap();
        let averaged = matches!(canvas, Canvas::Viewer(..));
        let draw_ground = |pass: &mut RenderPass<'_>, kind: GroundMode| {
            let Some(land) = ground else { return };
            let entries = [
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::Buffer(BufferBinding {
                        buffer: &cameras,
                        offset: ground_record,
                        size: BufferSize::new(bytes),
                    }),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::TextureView(&self.shadow),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: BindingResource::Sampler(&self.sampler),
                },
                BindGroupEntry {
                    binding: 4,
                    resource: BindingResource::TextureView(land.paint),
                },
                BindGroupEntry {
                    binding: 5,
                    resource: BindingResource::TextureView(
                        canopy.map_or(land.paint, |c| &c.atlas.colour),
                    ),
                },
                BindGroupEntry {
                    binding: 6,
                    resource: BindingResource::TextureView(
                        canopy.map_or(land.paint, |c| &c.atlas.detail),
                    ),
                },
                BindGroupEntry {
                    binding: 7,
                    resource: BindingResource::Sampler(&self.repeat),
                },
                BindGroupEntry {
                    binding: 10,
                    resource: BindingResource::TextureView(land.beyond),
                },
            ];
            let material = if kind == GroundMode::Colour {
                &entries[..]
            } else {
                &entries[..1]
            };
            let passes = match (kind, averaged) {
                (GroundMode::Colour, true) => &self.ground_averaged,
                _ => &self.ground[kind as usize],
            };
            passes.draw(device, pass, kind, land, material);
        };
        fn depth(view: &TextureView) -> RenderPassDepthStencilAttachment<'_> {
            RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(0.),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }
        }
        if let Some(pick) = pick {
            let color = device.create_texture(&TextureDescriptor {
                label: Some("Part at cursor"),
                size: Extent3d::default(),
                dimension: TextureDimension::D2,
                format: TextureFormat::R32Uint,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
                mip_level_count: 1,
                sample_count: 1,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Pick visible part"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &color.create_view(&Default::default()),
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(depth(&attachment(device, [1, 1], DEPTH, 1))),
                ..Default::default()
            });
            draw_ground(&mut pass, GroundMode::Pick);
            for (batch, bindings) in batches.iter().zip(&groups) {
                pass.set_pipeline(match batch.draw {
                    Draw::Card(_) | Draw::Asset(_) => &self.select_card,
                    Draw::Mesh => &self.pick,
                });
                pass.set_bind_group(0, bindings.2.as_ref().unwrap(), &[]);
                draw_mesh(&mut pass, batch);
            }
            for (batch, groups) in batches.iter().zip(&sprig_groups) {
                let group = groups.as_ref().and_then(|g| g.pick.as_ref());
                draw_sprigs(&mut pass, batch, &self.sprigs.pick, group);
            }
            drop(pass);
            // The ID and the floor point each read back into a buffer of
            // their own. The pick reports once both have arrived.
            let flat = !matches!(frame, Frame::Biome { .. });
            let join = std::sync::Arc::new(std::sync::Mutex::new(PickJoin {
                id: None,
                ground: (!flat).then_some(biome_click),
                done: Some(pick.done),
            }));
            let readback = |label, size| {
                device.create_buffer(&BufferDescriptor {
                    label: Some(label),
                    size,
                    usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            };
            if flat {
                let floor = device.create_texture(&TextureDescriptor {
                    label: Some("Floor at cursor"),
                    size: Extent3d::default(),
                    dimension: TextureDimension::D2,
                    format: FLOOR_PICK,
                    usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
                    mip_level_count: 1,
                    sample_count: 1,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                });
                let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                    label: Some("Pick floor point"),
                    color_attachments: &[Some(RenderPassColorAttachment {
                        view: &floor.create_view(&Default::default()),
                        depth_slice: None,
                        resolve_target: None,
                        ops: Operations {
                            load: LoadOp::Clear(Color::TRANSPARENT),
                            store: StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(depth(&attachment(device, [1, 1], DEPTH, 1))),
                    ..Default::default()
                });
                pass.set_pipeline(&self.floor_pick);
                pass.set_bind_group(0, floor_pick_group.as_ref().unwrap(), &[]);
                pass.draw(0..3, 0..1);
                drop(pass);
                let point = readback("Floor point", 16);
                encoder.copy_texture_to_buffer(
                    floor.as_image_copy(),
                    TexelCopyBufferInfo {
                        buffer: &point,
                        layout: Default::default(),
                    },
                    Extent3d::default(),
                );
                let join = join.clone();
                encoder.map_buffer_on_submit(&point.clone(), MapMode::Read, .., move |result| {
                    if result.is_ok()
                        && let Ok(bytes) = point.get_mapped_range(..)
                    {
                        let floor: [f32; 4] = bytemuck::pod_read_unaligned(&bytes[..]);
                        let mut join = join.lock().unwrap();
                        join.ground = Some((floor[2] > 0.).then_some([floor[0], floor[1]]));
                        join.finish();
                    }
                });
            }
            let word = readback("Part ID", 4);
            encoder.copy_texture_to_buffer(
                color.as_image_copy(),
                TexelCopyBufferInfo {
                    buffer: &word,
                    layout: Default::default(),
                },
                Extent3d::default(),
            );
            encoder.map_buffer_on_submit(&word.clone(), MapMode::Read, .., move |result| {
                if result.is_ok()
                    && let Ok(bytes) = word.get_mapped_range(..)
                {
                    let mut join = join.lock().unwrap();
                    join.id = Some(u32::from_ne_bytes(bytes[..4].try_into().unwrap()));
                    join.finish();
                }
            });
        }
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Cast shadows"),
                depth_stencil_attachment: Some(depth(&self.shadow)),
                ..Default::default()
            });
            draw_ground(&mut pass, GroundMode::Shadow);
            for (batch, bindings) in batches.iter().zip(&groups) {
                let Some(group) = &bindings.0 else { continue };
                pass.set_pipeline(match batch.draw {
                    Draw::Card(_) | Draw::Asset(_) => &self.cast_card,
                    Draw::Mesh => &self.cast,
                });
                pass.set_bind_group(0, group, &[]);
                draw_mesh(&mut pass, batch);
            }
            for (batch, groups) in batches.iter().zip(&sprig_groups) {
                let group = groups.as_ref().and_then(|g| g.cast.as_ref());
                draw_sprigs(&mut pass, batch, &self.sprigs.cast, group);
            }
        }
        // Draw and light the models, whose shadows also fall on what follows.
        let mut pass = match &mut canvas {
            Canvas::Target(target) => encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Specimen stage"),
                color_attachments: &target
                    .exposure
                    .targets([LoadOp::Clear(Color::TRANSPARENT); 2]),
                depth_stencil_attachment: Some(depth(&target.exposure.depth)),
                ..Default::default()
            }),
            Canvas::Viewer(viewer) => {
                let gpu = (device, queue);
                let (scale, centre) = frame.lit();
                let sun = view.sunlight(scale, frame.origin() + centre);
                let shot = view.shot(size, frame);
                let shadow = (sun, &self.shadow);
                viewer.record(gpu, encoder, (shot, sample), shadow)?;
                viewer.begin(device, encoder, light_group.as_ref().unwrap())
            }
        };
        pass.set_pipeline(&shading.floor);
        pass.set_bind_group(0, groups[0].3.as_ref().unwrap(), &[]);
        pass.draw(0..3, 0..1);
        draw_ground(&mut pass, GroundMode::Colour);
        for (batch, bindings) in batches.iter().zip(&groups) {
            if !shown(batch) || replaced && matches!(batch.draw, Draw::Card(_)) {
                continue;
            }
            pass.set_pipeline(match batch.draw {
                Draw::Card(_) | Draw::Asset(_) => &shading.cards,
                Draw::Mesh => &shading.meshes,
            });
            pass.set_bind_group(0, &bindings.1, &[]);
            draw_mesh(&mut pass, batch);
        }
        for (batch, groups) in batches.iter().zip(&sprig_groups) {
            let group = groups.as_ref().filter(|_| shown(batch)).map(|g| &g.shade);
            draw_sprigs(&mut pass, batch, &shading.sprigs, group);
        }
        // The figure is depth tested, so nearer specimens hide it.
        if camera.figure[3] > 0. {
            pass.set_pipeline(&shading.figure);
            pass.set_bind_group(0, figure_group.as_ref().unwrap(), &[]);
            pass.draw(0..4, 0..1);
        }
        drop(pass);

        // Turn the light into a picture.
        let camera = BufferBinding {
            buffer: &cameras,
            offset: 0,
            size: BufferSize::new(bytes),
        };
        match canvas {
            Canvas::Target(target) => {
                let exposure = &target.exposure;
                self.developer
                    .record(device, encoder, camera, view.mode, exposure, output);
            }
            Canvas::Viewer(viewer) => {
                viewer.develop(device, encoder, camera, view.mode);
                viewer.finish(device, encoder, sample, output);
            }
        }
        Ok(())
    }
}

type PickDone = Box<dyn FnOnce(u32, Option<[f32; 2]>) + Send>;

// The two halves of a pick's result, which arrive separately.
struct PickJoin {
    id: Option<u32>,
    // `Some` once known, holding the ground point or `None` for a miss.
    ground: Option<Option<[f32; 2]>>,
    done: Option<PickDone>,
}

impl PickJoin {
    // Reports the result once both halves have arrived.
    fn finish(&mut self) {
        if let (Some(id), Some(ground)) = (self.id, self.ground)
            && let Some(done) = self.done.take()
        {
            done(id, ground);
        }
    }
}

/// A request to find what the preview shows at one point.
pub struct Pick {
    /// The point, from 0 to 1 across and down the preview.
    pub at: [f32; 2],
    /// Receives the ID of what is at `at` (0 for nothing) and the ground
    /// there as X and Z in metres, in the frame [`View::figure_at`] uses.
    /// The ground is `None` where the click misses it, such as on a flat
    /// floor seen from below.
    pub done: PickDone,
}
fn draw_mesh(pass: &mut RenderPass<'_>, batch: &Batch<'_>) {
    let count = batch.transforms.count();
    if count == 0 {
        return;
    }
    if !matches!(batch.draw, Draw::Mesh) {
        pass.set_vertex_buffer(0, batch.transforms.slice_from(0));
        pass.draw(0..4, 0..count);
        return;
    }
    let mesh = batch.mesh;
    pass.set_vertex_buffer(0, mesh.vertices.slice(..));
    if let Some((draws, offset)) = &batch.transforms.draw {
        pass.set_vertex_buffer(1, batch.transforms.slice_from(0));
        pass.draw_indirect(draws, *offset);
    } else if let Some(args) = &mesh.indirect {
        // Each GPU mesher supplies a single-instance indirect draw.
        for i in 0..count {
            pass.set_vertex_buffer(1, batch.transforms.slice_from(i));
            pass.draw_indirect(args, 0);
        }
    } else {
        pass.set_vertex_buffer(1, batch.transforms.slice_from(0));
        pass.draw(0..mesh.vertex_count, 0..count);
    }
}

/// Draws the sprigs on each tree in the batch. Skips the pass if the batch has
/// no sprigs or the caller supplies no bind group.
fn draw_sprigs(
    pass: &mut RenderPass<'_>,
    batch: &Batch<'_>,
    pipeline: &RenderPipeline,
    group: Option<&BindGroup>,
) {
    let (Some(sprigs), Some(group)) = (batch.sprigs(), group) else {
        return;
    };
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    for tree in 0..batch.transforms.count() {
        pass.set_vertex_buffer(1, batch.transforms.slice_from(tree));
        sprigs.draw(pass, 2);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum GroundMode {
    Colour,
    Shadow,
    Pick,
}

struct GroundPass {
    mesh: RenderPipeline,
    join: RenderPipeline,
    field: RenderPipeline,
    /// The tiles of the last draw, which the next one mostly draws again.
    tiles: Mutex<HashMap<GroundTile, BindGroup>>,
}

/// What the bind group of a tile is made from.
#[derive(PartialEq, Eq, Hash)]
struct GroundTile {
    /// The bits of `GroundTile` in shaders/biome.wesl.
    params: [[u32; 4]; 5],
    geometry: [Buffer; 2],
    outlines: Buffer,
}

impl GroundPass {
    #[expect(
        clippy::mutable_key_type,
        reason = "a buffer's hash only depends on which buffer it is"
    )]
    fn draw(
        &self,
        d: &Device,
        pass: &mut RenderPass<'_>,
        kind: GroundMode,
        land: Ground<'_>,
        material: &[BindGroupEntry<'_>],
    ) {
        let scene = land.terrain;
        let survey = land.survey;
        let anchor = survey.region.anchor();
        let centre = (survey.centre - survey.region.centre).as_vec2();
        let mut materials: [Option<BindGroup>; 3] = Default::default();
        let mut last = self.tiles.lock().unwrap();
        let mut drawn = HashMap::with_capacity(last.len());
        scene.tiles(kind == GroundMode::Shadow, false, |tile| {
            let (pipeline, slot) = if tile.indirect.is_some() {
                (&self.mesh, 0)
            } else if tile.join.is_some() {
                (&self.join, 1)
            } else {
                (&self.field, 2)
            };
            let group = materials[slot].get_or_insert_with(|| {
                d.create_bind_group(&BindGroupDescriptor {
                    label: Some("Biome material"),
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: material,
                })
            });
            let origin = tile.key.min_corner().as_vec2();
            let [side, start, scale] = tile.join.unwrap_or_default();
            let params = [
                [
                    origin.x,
                    origin.y,
                    tile.key.size() as f32,
                    scene.half.x * 2.,
                ],
                [side, start, scale, kind as u32 as f32],
                anchor.extend(land.pick_id as f32).to_array(),
                [
                    centre.x,
                    centre.y,
                    survey.span as f32,
                    0.5 * survey.region.span as f32,
                ],
                [
                    scene.centre.x,
                    scene.centre.y,
                    scene.half.max_element(),
                    f32::from(land.borders),
                ],
            ];
            let make = || {
                let uniform = d.create_buffer_init(&util::BufferInitDescriptor {
                    label: Some("Biome tile"),
                    contents: bytemuck::cast_slice(&params),
                    usage: BufferUsages::UNIFORM,
                });
                let mut entries = vec![BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                }];
                // Only the visible ground shows borders.
                if kind == GroundMode::Colour {
                    entries.push(BindGroupEntry {
                        binding: 7,
                        resource: scene.outlines.as_entire_binding(),
                    });
                }
                // The provisional height range only serves Terrain's altitude palette.
                let buffers = tile.buffers.into_iter();
                let buffers = buffers.filter(|(binding, _)| *binding != 12);
                entries.extend(buffers.map(|(binding, b)| BindGroupEntry {
                    binding,
                    resource: b.as_entire_binding(),
                }));
                d.create_bind_group(&BindGroupDescriptor {
                    label: Some("Biome terrain"),
                    layout: &pipeline.get_bind_group_layout(1),
                    entries: &entries,
                })
            };

            // Making a bind group takes far longer than drawing with it.
            let own = GroundTile {
                params: params.map(|row| row.map(f32::to_bits)),
                geometry: tile.buffers.map(|(_, buffer)| buffer.clone()),
                outlines: scene.outlines.clone(),
            };
            let geometry = last.remove(&own).unwrap_or_else(make);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &*group, &[]);
            pass.set_bind_group(1, &geometry, &[]);
            tile.draw(pass);
            drawn.insert(own, geometry);
        });
        *last = drawn;
    }
}

impl Stage {
    /// The pipelines that prepare a Biome's solid copies. Pass the stage's
    /// own device.
    pub(super) fn solids(
        &self,
        device: &Device,
    ) -> std::sync::Arc<super::ecotope::solids::Kernels> {
        let new = || std::sync::Arc::new(super::ecotope::solids::Kernels::new(device));
        self.solids.get_or_init(new).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_distance_changes_detail_but_not_the_camera() {
        let (size, length) = ([1280, 720], 12.);
        let frame = Frame::Plant {
            centre: Vec3::new(0.5, 6., -0.25),
            size: length,
        };
        let shot = |distance| {
            let view = View {
                yaw: 0.7,
                pan: [0.1, -0.2],
                zoom: 1.5,
                plant: Some(LodletsView {
                    quality: ViewQuality::MEDIUM,
                    distance,
                    ..Default::default()
                }),
                ..Default::default()
            };
            (eye::distance(view, length), view.shot(size, frame))
        };

        // The distance of the view itself changes nothing.
        let (own, usual) = shot(None);
        assert_eq!(usual.settings.quality, ViewQuality::MEDIUM);
        assert_eq!(shot(Some(own)).1.settings.quality, usual.settings.quality);

        // From ten times as far away, everything may be ten times as coarse.
        let (_, far) = shot(Some(10. * own));
        assert_eq!((far.camera, far.stage), (usual.camera, usual.stage));
        let ratio = |value: fn(&ViewQuality) -> f32| {
            value(&far.settings.quality) / value(&usual.settings.quality)
        };
        assert!((ratio(|own| own.voxel_switch) - 10.).abs() < 1e-3);
        assert!((ratio(|own| own.voxel_size) - 10.).abs() < 1e-3);
        assert!((ratio(|own| own.triangle_error) - 10.).abs() < 1e-3);
        assert_eq!(ratio(|own| own.shadow_voxel_size), 1.);
    }

    #[test]
    fn a_distance_only_makes_scenes_coarser() {
        let eye = Eye::free(View::default());
        let biome = Frame::Biome {
            span: 500.,
            centre: Vec3::ZERO,
            scale: 1.,
            ground: None,
            eye: Some(Eye {
                at: 3. * eye.at,
                focus: 3. * eye.focus,
                width: 500.,
            }),
        };
        for (frame, own) in [
            (Frame::Ecotope, eye.distance()),
            (biome, 3. * eye.distance()),
        ] {
            let shot = |distance| {
                let mut view = View::default();
                view.scene.distance = distance;
                view.shot([1280, 720], frame)
            };
            let usual = shot(None);
            assert_eq!(usual.settings.quality, ViewQuality::MAX);
            assert_eq!(
                shot(Some(0.1 * own)).settings.quality,
                usual.settings.quality
            );
            let far = shot(Some(10. * own));
            assert_eq!((far.camera, far.stage), (usual.camera, usual.stage));
            assert!(
                (far.settings.quality.voxel_size / usual.settings.quality.voxel_size - 10.).abs()
                    < 1e-3
            );
        }
    }
}
