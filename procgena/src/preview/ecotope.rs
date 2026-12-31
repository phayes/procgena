//! Ecotope and regional scenes share specimen identities and GPU meshes.
#[cfg(test)]
mod bench;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "chunk culling and far-field aggregation will read the index"
    )
)]
mod chunks;
mod lod;
pub(super) mod solids;
#[cfg(test)]
mod tests;

use super::Subject;
use super::atlas::{Atlas, Canopy};
use super::biome::{Biomes, Region, Survey, Window};
use super::eye::Eye;
use super::lodlets::{Model, Models, Placed};
use super::render::Transforms;
use super::render::{Batch, Draw, Frame, Ground, Stage, View};
use super::tiles::{Copies, Instances, Seating, Tiles};
use glam::{DVec2, Mat4, Vec2, Vec3};
use lod::Wanted;
use procgena_biome::{EcotopePlacement, PlacementArea};
use procgena_core::library::Library;
use procgena_gpu::{Generator, GpuMesh, Specimen};
use solids::Solids;
use std::{
    ops::Range,
    sync::{Arc, OnceLock},
};
use wgpu::{util::DeviceExt, *};

pub const WIDTH: f32 = 24.;

/// Height in metres above the ground of the point the camera aims at
/// in the flat Ecotope preview.
pub const FLAT_CENTRE: f32 = 5.;

/// Placement workers submit compute while the previous level draws.
pub(super) struct Prepared {
    survey: Option<Arc<Survey>>,
    sets: Vec<Instances>,
    seating: Seating,
    tiles: Option<Arc<Tiles>>,
}

impl Prepared {
    pub fn survey(&self) -> Option<&Arc<Survey>> {
        self.survey.as_ref()
    }

    /// Prepares an Ecotope on flat ground, or a Biome on its land. Pass the
    /// `region` last shown, if any: a Biome with the same ground reuses it.
    pub fn new(
        subject: &Subject,
        region: Option<Arc<Region>>,
        window: Window,
        thumbnail: bool,
    ) -> Result<Self, String> {
        if subject.spec.kind == crate::recipes::BIOME {
            let biomes = subject.biomes()?;
            let region = match region.filter(|r| r.suits(&biomes)) {
                Some(region) => region,
                None => Region::with_detail(&biomes, thumbnail)?,
            };
            let survey = Survey::sample(region, &biomes, window, thumbnail)?;
            Self::regional(&biomes, Arc::new(survey), thumbnail, None)
        } else {
            let eco = crate::recipes::ecotope(&subject.spec)?;
            let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(WIDTH));
            let placed = eco.place_flat(area, eco.default_seed, subject.base_seed)?;
            Ok(Self {
                sets: Self::unpack(&placed),
                seating: Seating::default(),
                survey: None,
                tiles: None,
            })
        }
    }

    pub fn regional(
        biomes: &Biomes,
        survey: Arc<Survey>,
        thumbnail: bool,
        tiles: Option<Arc<Tiles>>,
    ) -> Result<Self, String> {
        let (sets, seating) = if thumbnail {
            Default::default()
        } else if let Some(cache) = &tiles {
            cache.instances(biomes, &survey)?
        } else {
            (super::tiles::sampled(biomes, &survey)?, Seating::default())
        };
        Ok(Self {
            survey: Some(survey),
            sets,
            seating,
            tiles,
        })
    }

    fn unpack(placed: &EcotopePlacement) -> Vec<Instances> {
        let mut sets = Vec::new();
        for layer in placed.layers() {
            for (key, entry) in &layer.settings.entries {
                for slot in 0..entry.placement.variants {
                    let transforms = layer
                        .copies()
                        .iter()
                        .filter(|c| c.entry == *key && c.variant == slot)
                        .map(|c| Mat4::from(c.transform).to_cols_array())
                        .collect::<Vec<_>>();
                    if transforms.is_empty() {
                        continue;
                    }
                    let (seed, flora_id) = super::tiles::slot_identity(layer, key, slot);
                    let item = Specimen {
                        kind: entry.asset.kind(),
                        value: Arc::new(entry.asset.settings()),
                    }
                    .seeded(seed)
                    .with_base_seed(layer.base_seed());

                    sets.push(Instances {
                        cover: layer.settings.algorithm == procgena_biome::Algorithm::Cover,
                        flora_id,
                        item,
                        label: format!("{} / {key}", layer.key()),
                        copies: Copies::Listed(transforms),
                    });
                }
            }
        }
        sets
    }
}

struct Land {
    survey: Arc<Survey>,
    colours: [OnceLock<TextureView>; 4],
}

impl Land {
    fn paint(&self, d: &Device, q: &Queue, view: View) -> &TextureView {
        let layer = if view.biomes {
            3
        } else if view.landforms {
            2
        } else {
            usize::from(view.coverage)
        };
        self.colours[layer].get_or_init(|| {
            let side = self.survey.side();
            let pixels = if view.biomes {
                self.survey.paint_biomes()
            } else {
                self.survey.paint(view.coverage, view.landforms)
            };
            d.create_texture_with_data(
                q,
                &TextureDescriptor {
                    label: Some("Biome ground colours"),
                    size: Extent3d {
                        width: side,
                        height: side,
                        depth_or_array_layers: 1,
                    },
                    dimension: TextureDimension::D2,
                    format: super::render::FORMAT,
                    usage: TextureUsages::TEXTURE_BINDING,
                    mip_level_count: 1,
                    sample_count: 1,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                },
                util::TextureDataOrder::default(),
                bytemuck::cast_slice(&pixels),
            )
            .create_view(&Default::default())
        })
    }
}

/// What a specimen's copies are drawn as once they are small on screen.
enum Far {
    /// Cards for dense ground cover, which the canopy tiles can also hold.
    Cover(Atlas),
    /// Cards for a placed asset, such as a tree or a stone.
    Asset(Atlas),
}

impl Far {
    fn draw(&self) -> Draw<'_> {
        match self {
            Self::Cover(atlas) => Draw::Card(atlas),
            Self::Asset(atlas) => Draw::Asset(atlas),
        }
    }

    fn atlas(&self) -> &Atlas {
        match self {
            Self::Cover(atlas) | Self::Asset(atlas) => atlas,
        }
    }
}

struct Variant {
    flora_id: Option<procgena_core::SpecimenId>,
    item: Specimen,
    mesh: GpuMesh,
    lower: Option<GpuMesh>,
    far: Far,
    geometry: Arc<OnceLock<Option<lod::Geometry>>>,
    /// Radius in metres enclosing the simplified mesh around its root at scale 1.
    /// Unset while pending, `None` on failure and `Some(0.)` if there is no simplified mesh.
    lower_size: Arc<OnceLock<Option<lod::Simplified>>>,
    /// Draws the placed copies in place of the meshes and cards, once it is baked.
    /// Unset if nobody asked for it.
    model: OnceLock<Arc<Model>>,
}

impl Variant {
    /// Returns the simplified mesh once it is known to have something to draw.
    fn simplified(&self) -> Option<&GpuMesh> {
        let measured = self.lower_size.get().copied().flatten();
        self.lower.as_ref().filter(|_| measured.is_some())
    }
}

/// What is ready to draw for one group of copies.
#[derive(Clone, PartialEq)]
pub(super) struct Progress {
    /// Whether the full and the simplified mesh are measured.
    sizes: [bool; 2],
    /// Whether its model is still baking, and whether it is ready.
    model: Option<(bool, bool)>,
}

struct Group {
    variant: Arc<Variant>,
    /// The rows of the scene's solids that hold the copies, or `None` if they are listed.
    rows: Option<Range<u32>>,
    /// The listed copies.
    placements: Vec<[f32; 16]>,
    /// No copy has a larger scale.
    max_scale: f32,
    transforms: Transforms,
}

impl Group {
    /// The transform of every copy, given those of all of the scene's solids.
    /// The last element is 0 for a copy that isn't shown.
    fn copies<'a>(&'a self, seated: &'a [[f32; 16]]) -> &'a [[f32; 16]] {
        let rows = self.rows.as_ref();
        rows.map_or(&self.placements, |rows| {
            &seated[rows.start as usize..rows.end as usize]
        })
    }
}

pub(super) struct Scene {
    ground: Option<Arc<Land>>,
    pub subject: Subject,
    pub tiles: Option<Arc<Tiles>>,
    groups: Vec<Group>,
    /// How the solid copies are seated, and the copies themselves if there are any.
    seating: Seating,
    solids: Option<Solids>,
    canopy: Option<Canopy>,
    pub instances: usize,
    pub labels: Vec<String>,
}

pub(super) struct Upload<'a> {
    pub device: &'a Device,
    pub queue: &'a Queue,
    pub encoder: &'a mut CommandEncoder,
    pub generator: &'a Generator,
    pub stage: &'a mut Stage,
}

impl Scene {
    pub fn upload(
        gpu: Upload<'_>,
        subject: &Subject,
        previous: Option<&Scene>,
        data: Prepared,
    ) -> Result<Self, String> {
        let Upload {
            device,
            queue,
            encoder,
            generator,
            stage,
        } = gpu;
        let ground = data.survey.map(|survey| {
            // Population changes leave the survey colours intact.
            if let Some(land) = previous.and_then(|scene| scene.ground.as_ref())
                && Arc::ptr_eq(&land.survey, &survey)
            {
                return land.clone();
            }
            Arc::new(Land {
                survey,
                colours: Default::default(),
            })
        });
        // Seat the solid copies on the ground of this window.
        let solids = match (&data.tiles, &ground) {
            (Some(tiles), Some(land)) if data.seating.rows > 0 => Some(Solids::new(
                device,
                encoder,
                stage.solids(device),
                tiles,
                &data.seating,
                &land.survey,
            )?),
            _ => None,
        };
        let mut scene = Self {
            subject: subject.clone(),
            tiles: data.tiles,
            ground,
            groups: vec![],
            seating: data.seating,
            solids,
            canopy: None,
            instances: 0,
            labels: vec![],
        };
        for Instances {
            cover,
            flora_id,
            item,
            label,
            copies,
        } in data.sets
        {
            let regional = scene.ground.is_some();
            let cached = previous
                .into_iter()
                .flat_map(|s| &s.groups)
                .chain(&scene.groups)
                .map(|g| &g.variant)
                .find(|v| {
                    v.flora_id == flora_id
                        && v.item == item
                        && matches!(v.far, Far::Cover(_)) == cover
                });
            let variant = if let Some(v) = cached {
                v.clone()
            } else {
                // The GPU bakes from the full specimen once, independently
                // of the current zoom or the optional intermediate mesh.
                let library = stage.maps.library();
                let source = super::without_sprigs(if cover {
                    item.clone()
                } else {
                    super::viewed(&item)
                });
                let mesh = super::grow(generator, device, encoder, &source, library)?;
                let lower = super::grow_lower(generator, device, encoder, &source, library)?;
                let atlas = stage.bake(queue, device, encoder, &mesh);
                let far = if cover {
                    Far::Cover(atlas)
                } else {
                    Far::Asset(atlas)
                };
                stage.maps.check_paint()?;
                let geometry = Arc::new(OnceLock::new());
                let measured = geometry.clone();
                mesh.measure(device, encoder, move |result| {
                    let _ = measured.set(result.ok().map(lod::Geometry::new));
                });
                // The simplified mesh can extend beyond the full mesh. Measure both.
                let lower_size = Arc::new(OnceLock::new());
                match &lower {
                    Some(lower) => {
                        let measured = lower_size.clone();
                        lower.measure(device, encoder, move |result| {
                            let _ = measured.set(result.ok().map(lod::Simplified::new));
                        });
                    }
                    None => {
                        let _ = lower_size.set(Some(Default::default()));
                    }
                }
                Arc::new(Variant {
                    flora_id,
                    item,
                    mesh,
                    lower,
                    far,
                    geometry,
                    lower_size,
                    model: OnceLock::new(),
                })
            };
            scene.labels.push(label);
            let group = match copies {
                Copies::Seated {
                    rows,
                    shown,
                    max_scale,
                } => {
                    scene.instances += shown as usize;
                    let solids = scene.solids.as_ref().ok_or("Solid copies without ground")?;
                    Group {
                        variant,
                        max_scale,
                        transforms: solids.transforms(&rows),
                        placements: Vec::new(),
                        rows: Some(rows),
                    }
                }
                Copies::Listed(transforms) => {
                    scene.instances += transforms.len();
                    // Only dense cover is subsampled in the flat preview.
                    let placements = if !regional && cover {
                        let stride = transforms.len().div_ceil(30000);
                        transforms.into_iter().step_by(stride).collect()
                    } else {
                        transforms
                    };
                    Group {
                        variant,
                        max_scale: placements.iter().map(lod::scale).fold(0., f32::max),
                        transforms: buffer(device, &placements).into(),
                        placements,
                        rows: None,
                    }
                }
            };
            scene.groups.push(group);
        }
        if scene.window() == Window::default()
            && scene.tiles.is_some()
            && scene
                .groups
                .iter()
                .any(|g| matches!(g.variant.far, Far::Cover(_)))
            && let Some(region) = scene.region()
        {
            scene.canopy = Some(Canopy::new(device, region));
            scene.bake_tiles(device, encoder, stage);
        }
        if let Some(tile) = &scene.canopy {
            let cards: u64 = scene
                .groups
                .iter()
                .map(|g| g.variant.far.atlas().bytes())
                .sum();
            bevy::log::debug!(
                "Biome GPU atlases: {} specimen bytes, {} canopy bytes",
                cards,
                tile.atlas.bytes()
            );
        }
        Ok(scene)
    }

    fn bake_tiles(&self, device: &Device, encoder: &mut CommandEncoder, stage: &Stage) {
        if let Some(canopy) = &self.canopy {
            let batches = self
                .groups
                .iter()
                .filter_map(|group| {
                    let Far::Cover(card) = &group.variant.far else {
                        return None;
                    };
                    Some(Batch {
                        cast_shadow: false,
                        pick_id: 0,
                        mesh: &group.variant.mesh,
                        transforms: group.transforms.clone(),
                        draw: Draw::Card(card),
                    })
                })
                .collect::<Vec<_>>();
            stage.composite(device, encoder, canopy, &batches);
        }
    }

    /// Whether a tree in the scene names a bark texture, which shapes its
    /// trunk: the scene must be grown again when that texture changes.
    fn names_bark(&self) -> bool {
        self.groups.iter().any(|group| {
            let item = &group.variant.item;
            item.kind == "flora"
                && item.value["bark_texture"]
                    .as_str()
                    .is_some_and(|s| !s.is_empty())
        })
    }

    /// Whether changing a project texture makes the scene out of date, so that it
    /// must be uploaded again. [`refresh_bakes`](Self::refresh_bakes) is enough
    /// for any other.
    pub fn keeps_textures(&self) -> bool {
        self.names_bark() || self.groups.iter().any(|g| g.variant.model.get().is_some())
    }

    pub fn refresh_bakes(
        &self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        stage: &mut Stage,
        refined: Option<&Self>,
    ) {
        // A specimen shared across layers and survey windows only needs
        // one set of observations when a material finishes loading.
        let mut seen = std::collections::HashSet::new();
        for scene in std::iter::once(self).chain(refined) {
            for group in &scene.groups {
                let variant = &group.variant;
                if !seen.insert(Arc::as_ptr(variant)) {
                    continue;
                }
                stage.refresh(queue, device, encoder, &variant.mesh, variant.far.atlas());
            }
            scene.bake_tiles(device, encoder, stage);
        }
    }

    pub fn survey(&self) -> Option<&Arc<Survey>> {
        self.ground.as_ref().map(|g| &g.survey)
    }

    pub fn region(&self) -> Option<&Arc<Region>> {
        self.survey().map(|s| &s.region)
    }
    pub fn window(&self) -> Window {
        self.ground
            .as_ref()
            .map_or(Window::default(), |g| g.survey.window)
    }
    pub fn frame<'a>(
        &'a self,
        d: &Device,
        q: &Queue,
        view: View,
        terrain: Option<&'a super::terrain::Scene>,
    ) -> Frame<'a> {
        let Some(land) = &self.ground else {
            return Frame::Ecotope;
        };
        let survey = &land.survey;
        let span = survey.region.span as f32;
        Frame::Biome {
            span,
            centre: survey.midpoint() / span,
            scale: survey.span as f32 / span,
            ground: Some(Ground {
                terrain: terrain.expect("Biome terrain prepared before drawing"),
                survey,
                paint: land.paint(d, q, view),
                beyond: land.paint(d, q, view),
                // Follow cover borders, which can differ from terrain borders.
                borders: view.is_mapped() && !view.biomes,
                pick_id: self.groups.len() as u32 + 1,
                canopy: if view.is_mapped() || !view.mode.is_lit() {
                    None
                } else {
                    self.canopy.as_ref()
                },
            }),
            eye: None,
        }
    }

    /// Loads or bakes the models of all placed assets in the background. Dense
    /// ground cover has none.
    ///
    /// # Errors
    ///
    /// When the settings of an asset can't be read.
    pub fn request_models(&self, models: &mut Models, library: &Library) -> Result<(), String> {
        for group in &self.groups {
            let v = &group.variant;
            if matches!(v.far, Far::Asset(_)) && v.model.get().is_none() {
                let _ = v
                    .model
                    .set(models.request(library, &v.item, &v.mesh.materials)?);
            }
        }
        Ok(())
    }

    /// The transforms of the solid copies in the order of their rows, seated on
    /// the ground of `survey`.
    fn seated(&self, survey: Option<&Survey>) -> Vec<[f32; 16]> {
        let tiles = self.tiles.as_ref().zip(survey);
        tiles.map_or_else(Vec::new, |(tiles, survey)| {
            tiles.seated(&self.seating, survey)
        })
    }

    /// The copies whose models are ready to draw. Those of a Biome stand on the
    /// ground of `survey`, which must be of the same region.
    pub fn objects(&self, survey: Option<&Survey>) -> Vec<Placed> {
        let seated = self.seated(survey);
        let mut objects = Vec::new();
        for (group, pick_id) in self.groups.iter().zip(1..) {
            let v = &group.variant;
            let geometry = v.geometry.get().copied().flatten();
            let model = v.model.get().filter(|model| model.ready().is_some());
            let (Some(geometry), Some(model)) = (geometry, model) else {
                continue;
            };
            let copies = group.copies(&seated).iter().zip(0..);
            objects.extend(copies.filter(|(m, _)| m[15] != 0.).map(|(m, copy)| {
                let mut transform = Mat4::from_cols_array(m);
                transform.w_axis.y -= geometry.embed * transform.y_axis.truncate().length();
                Placed {
                    model: model.clone(),
                    pick_id,
                    copy,
                    transform,
                }
            }));
        }
        objects
    }

    /// How many models are still baking, and why others failed.
    pub fn bakes(&self) -> (usize, Vec<&str>) {
        // Groups can share a model.
        let mut models: Vec<_> = self
            .groups
            .iter()
            .filter_map(|g| g.variant.model.get())
            .collect();
        models.sort_by_key(|model| Arc::as_ptr(model));
        models.dedup_by_key(|model| Arc::as_ptr(model));
        let pending = models.iter().filter(|model| model.is_pending()).count();
        let failed = models.iter().filter_map(|model| model.error()).collect();
        (pending, failed)
    }

    /// What is ready to draw. While the view and the subject stay the same, the
    /// scene looks different only after this changes.
    pub fn progress(&self) -> Vec<Progress> {
        let progress = |group: &Group| {
            let v = &group.variant;
            Progress {
                sizes: [v.geometry.get().is_some(), v.lower_size.get().is_some()],
                model: v.model.get().map(|m| (m.is_pending(), m.ready().is_some())),
            }
        };
        self.groups.iter().map(progress).collect()
    }

    pub fn measuring(&self) -> bool {
        self.groups
            .iter()
            .any(|g| g.variant.geometry.get().is_none() || g.variant.lower_size.get().is_none())
    }

    /// Returns what to draw of the scene for one frame, with commands in `encoder` that must
    /// run before the draws. The batches of one call hold until the next.
    pub fn batches(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        view: View,
        size: [u32; 2],
    ) -> Vec<Batch<'_>> {
        if view.is_mapped() {
            return Vec::new();
        }
        let wanted = Wanted {
            cover: true,
            assets: true,
            modelled: true,
        };
        self.instance_batches(device, encoder, self.sight(view), size, wanted)
    }

    /// The view with its perspective camera, which only an Ecotope has here. A
    /// Biome has one in a [`Panorama`].
    fn sight(&self, view: View) -> (View, Option<Eye>) {
        (view, self.ground.is_none().then(|| Eye::free(view)))
    }

    /// The same without the copies whose models are ready, which
    /// [`objects`](Self::objects) returns. Call this first, or a copy whose
    /// model becomes ready in between is missing from both.
    pub fn batches_without_models(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        view: View,
        size: [u32; 2],
    ) -> Vec<Batch<'_>> {
        let wanted = Wanted {
            cover: true,
            assets: true,
            modelled: false,
        };
        self.instance_batches(device, encoder, self.sight(view), size, wanted)
    }
}

/// A Biome in perspective, with models for its placed assets.
///
/// The assets and the canopy come from a scene of the whole region, which can
/// be in view up to the horizon. The other scene adds separate cover and finer
/// ground around the point that the camera looks at.
#[derive(Clone, Copy)]
pub(super) struct Panorama<'a> {
    pub region: &'a Scene,
    /// Can be the same scene.
    pub close: &'a Scene,
    pub eye: Eye,
}

impl<'a> Panorama<'a> {
    /// Returns what to draw besides the [objects](Self::objects), with commands
    /// in `encoder` that must run before the draws. The batches of one call hold
    /// until the next. List the objects afterwards, or a copy whose model becomes
    /// ready in between is missing from both.
    ///
    /// With `pick`, a point from 0 to 1 across and down the picture, also returns
    /// the meshes of the objects that could be there.
    pub fn batches(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        view: View,
        size: [u32; 2],
        pick: Option<[f32; 2]>,
    ) -> Vec<Batch<'a>> {
        if view.is_mapped() {
            return Vec::new();
        }
        let sight = (view, Some(self.eye));
        let assets = Wanted {
            cover: false,
            assets: true,
            modelled: false,
        };
        let cover = Wanted {
            cover: true,
            assets: false,
            modelled: false,
        };

        // Clicks need every group to have a number of its own.
        let (region, close) = (self.region, self.close);
        let mut batches = region.instance_batches(device, encoder, sight, size, assets);
        let first = region.groups.len() as u32;
        let cover = close.instance_batches(device, encoder, sight, size, cover);
        batches.extend(cover.into_iter().map(|batch| Batch {
            pick_id: batch.pick_id + first,
            ..batch
        }));
        if let Some(at) = pick {
            let ray = self.eye.ray(super::render::screen(at, size));
            batches.extend(self.along(device, ray));
        }
        batches
    }

    /// The meshes of the objects whose bounds a ray from the camera meets.
    fn along(&self, device: &Device, ray: Vec3) -> Vec<Batch<'a>> {
        let seated = self.region.seated(self.survey());
        let groups = self.region.groups.iter().zip(1..);
        let hits = groups.filter_map(|(group, pick_id)| {
            let variant = &group.variant;
            variant.model.get()?.ready()?;
            let reach = variant.geometry.get().copied().flatten()?.reach;
            let is_near = |m: &&[f32; 16]| {
                let from = Vec3::from_slice(&m[12..]) - self.eye.at;
                let closest = ray * from.dot(ray).max(0.);
                m[15] != 0. && from.distance(closest) <= reach * lod::scale(m)
            };
            let copies = group.copies(&seated).iter().filter(is_near);
            let copies: Vec<_> = copies.copied().collect();
            (!copies.is_empty()).then(|| Batch {
                pick_id,
                cast_shadow: false,
                mesh: &variant.mesh,
                draw: Draw::Mesh,
                transforms: buffer(device, &copies).into(),
            })
        });
        hits.collect()
    }

    /// The ground that everything stands on.
    pub fn survey(&self) -> Option<&'a Survey> {
        self.close.survey().map(|survey| &**survey)
    }

    /// The placed assets of the whole region whose models are ready to draw.
    pub fn objects(&self) -> Vec<Placed> {
        self.region.objects(self.survey())
    }

    /// What each number that a click returns stands for, from 1. The ground
    /// comes last and isn't listed.
    pub fn labels(&self) -> Vec<String> {
        [&self.region.labels[..], &self.close.labels].concat()
    }

    /// # Panics
    ///
    /// If the scenes have no ground, or `terrain` is `None`.
    pub fn frame(
        &self,
        d: &Device,
        q: &Queue,
        view: View,
        terrain: Option<&'a super::terrain::Scene>,
    ) -> Frame<'a> {
        let whole = self.region.frame(d, q, view, terrain);
        let mut frame = self.close.frame(d, q, view, terrain);
        let Frame::Biome {
            ground: Some(ground),
            eye,
            ..
        } = &mut frame
        else {
            panic!("a panorama without ground");
        };
        *eye = Some(self.eye);
        ground.pick_id += self.region.groups.len() as u32;
        if let Frame::Biome {
            ground: Some(whole),
            ..
        } = whole
        {
            (ground.beyond, ground.canopy) = (whole.paint, whole.canopy);
        }
        frame
    }
}

pub fn buffer(device: &Device, transforms: &[[f32; 16]]) -> Buffer {
    device.create_buffer_init(&util::BufferInitDescriptor {
        label: Some("Instance transforms"),
        usage: BufferUsages::VERTEX | BufferUsages::STORAGE,
        contents: bytemuck::cast_slice(transforms),
    })
}
