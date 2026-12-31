//! The render world owns geometry. The UI keeps only recipes and Bevy images.

mod atlas;
mod biome;
pub(crate) use biome::rule_colour;
mod develop;
mod ecotope;
mod export;
mod eye;
pub use eye::distance;
mod hosts;
pub use hosts::SampleHost;
mod lodlets;
mod maps;
mod render;
mod repaint;
use repaint::Repaint;
mod saved;
use saved::save_when_drawn;
pub use saved::{PICTURE, Previews, SavedPicture};
mod terrain;
mod tiles;
pub(crate) use terrain::{TRIANGLE_CAP, TerrainMode, TerrainStats, TerrainView};
#[cfg(test)]
mod tests;

use crate::recipes::{BIOME, ECOTOPE, RecipeId, TERRAIN, VINE};
use ::lodlets::budget::{Memory, Timing};
use bevy::prelude::*;
use bevy::render::{
    Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems,
    render_asset::RenderAssets,
    renderer::{RenderDevice, RenderQueue},
    texture::GpuImage,
};
use bevy_egui::{EguiTextureHandle, EguiUserTextures, egui::TextureId};
use lodlets::{Model, Placed, Viewer};
use procgena_core::DEFAULT_BASE_SEED;
use procgena_core::library::Library;
use procgena_gpu::{Generator, GpuMesh, Measured, Specimen};
use procgena_terrain::BorderWarp;
pub use render::{AssetLod, LodletsView, Mode, PRESETS, View};
use render::{Stage, Target};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Instant,
};

pub struct PreviewPlugin;
impl Plugin for PreviewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup);
        app.sub_app_mut(RenderApp)
            .add_systems(RenderStartup, init)
            .add_systems(ExtractSchedule, extract)
            .add_systems(Render, draw.in_set(RenderSystems::PrepareResources));
    }
}

#[derive(Clone)]
pub struct Picture {
    pub(crate) handle: Handle<Image>,
    pub texture: TextureId,
    pub specimen: Specimen,
    /// The base seed it is drawn with. Fixed for a picture.
    base_seed: u32,
    /// Where the picture is kept on disk, for a library picture of saved
    /// settings.
    saved: Option<Arc<SavedPicture>>,
    source: Source,
}

/// Where a picture's pixels come from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    /// Drawn on the GPU, then saved if the picture has a file.
    Draw,
    /// Being read from its file; drawn instead if that fails.
    Loading,
    /// Read from its file.
    File,
}

impl Picture {
    fn new(
        images: &mut Assets<Image>,
        textures: &mut EguiUserTextures,
        size: u32,
        specimen: Specimen,
    ) -> Self {
        let mut image = Image::new_target_texture(size, size, render::FORMAT, None);
        // This is a render attachment. Keep it data-less from the first
        // extraction so resizes don't require another pixel upload.
        image.data = None;
        image.copy_on_resize = false;
        // Library pictures are copied out to be saved.
        image.texture_descriptor.usage |= bevy::render::render_resource::TextureUsages::COPY_SRC;
        let handle = images.add(image);
        let texture = textures.add_image(EguiTextureHandle::Weak(handle.id()));
        Self {
            handle,
            texture,
            specimen,
            base_seed: DEFAULT_BASE_SEED,
            saved: None,
            source: Source::Draw,
        }
    }
}

struct TerrainFeedback {
    key: terrain::TerrainKey,
    progress: (u32, u32),
    detail: Option<Arc<terrain::Detail>>,
    pivot_height: Option<terrain::PivotHeight>,
    hover: Option<terrain::Hover>,
    result: Option<Result<TerrainStats, String>>,
}

enum Export {
    /// An asset. A vine grows on this host, which isn't exported.
    Asset(Specimen, SampleHost),
    Terrain(terrain::TerrainKey, u32),
}

/// How far the plant, stone or piece of dead wood is that [`View::plant`] asks to
/// draw with LODlets.
#[derive(Clone, Debug, PartialEq)]
pub enum PlantStatus {
    /// Its model is on its way, and the usual mesh stands in.
    Building,
    /// The picture shows its model.
    Drawn,
    /// Its model can't be made, for this reason. The usual mesh stays.
    Failed(String),
}

#[derive(Default)]
struct Feedback {
    terrain: Option<TerrainFeedback>,
    ecotope: Option<(Subject, usize, Vec<String>)>,
    region_area: Option<f64>,
    pivot: Option<Vec3>,
    refining: bool,
    smoothing: bool,
    baking: usize,
    /// How far the single plant, stone or piece of dead wood is that the view
    /// wants to see drawn with LODlets.
    plant: Option<PlantStatus>,
    /// How many triangles and voxels LODlets draws of it, or of the scene.
    counts: Option<[u64; 2]>,
    report: Option<(Timing, Memory)>,
    /// How many metres the scene's camera is from the middle of the view.
    distance: Option<f32>,
    /// The specimen that `cards` in its materials was last read of.
    cards: Option<(Subject, bool)>,
    measured: Option<(Specimen, Measured)>,
    pick: Option<(Subject, [f32; 2], u64)>,
    picked: Option<(Subject, u32, Option<[f32; 2]>)>,
    terrain_pick: Option<terrain::PivotPick>,
    generation: u64,
    ready: HashMap<AssetId<Image>, Specimen>,
    /// Library pictures read from their files, each with its pixels, or
    /// `None` if it had none.
    loaded: Vec<(Arc<SavedPicture>, Option<Vec<u8>>)>,
    export: Option<(Export, PathBuf)>,
    note: Option<String>,
    failure: Option<(Subject, String)>,
}

impl Feedback {
    /// Reports that `subject` can't be drawn, and that nothing more is on its way.
    fn fail(&mut self, subject: Subject, error: &str) {
        self.failure = Some((subject, error.to_owned()));
        self.measured = None;
        if let Some(status) = &mut self.plant {
            *status = PlantStatus::Failed(error.to_owned());
            (self.baking, self.smoothing) = (0, false);
        }
    }
}

#[derive(Resource, Clone)]
pub struct Preview {
    /// The recipe library that textures, such as a tree's bark, are looked
    /// up in.
    pub library: Library,
    /// The open project's base seed. The main picture and the seed strip
    /// use it. Library pictures always show the default one, so that every
    /// project can share their files.
    pub base_seed: u32,
    pub main: Picture,
    pub terrain: TerrainView,
    /// The Terrain or Biome in the regions around the main picture's, when
    /// it shows one of the same kind, or `None` for the same as its own.
    pub neighbour: Option<Specimen>,
    /// The library's thumbnails kept so far, each with the frame it was
    /// last shown in.
    thumbnails: HashMap<RecipeId, (Picture, u64)>,
    /// The thumbnails of the seed strip, in order.
    pub seeds: Vec<Picture>,
    pub view: View,
    /// The recipes whose thumbnails are on screen.
    pub visible: Vec<RecipeId>,
    /// Whether the seed strip is on screen.
    pub seeds_visible: bool,
    /// The frame the thumbnails are kept for.
    frame: u64,
    feedback: Arc<Mutex<Feedback>>,
}

/// The most library thumbnails kept at once. The least recently shown
/// beyond it are dropped.
pub const THUMBNAILS: usize = 256;

impl Preview {
    fn terrain_key(&self) -> terrain::TerrainKey {
        self.terrain
            .key(&self.main.specimen, self.neighbour.as_ref())
    }

    pub fn terrain_stats(&self) -> Option<Result<TerrainStats, String>> {
        if self.terrain.provisional {
            return None;
        }
        self.feedback
            .lock()
            .unwrap()
            .terrain
            .as_ref()
            .filter(|f| f.key == self.terrain_key())
            .and_then(|f| f.result.clone())
    }

    pub fn terrain_detail(&self) -> Option<Arc<terrain::Detail>> {
        self.feedback
            .lock()
            .unwrap()
            .terrain
            .as_ref()
            .filter(|f| f.key == self.terrain_key())
            .and_then(|f| f.detail.clone())
    }

    pub fn terrain_progress(&self) -> Option<(u32, u32)> {
        self.feedback
            .lock()
            .unwrap()
            .terrain
            .as_ref()
            .filter(|f| f.key == self.terrain_key() && f.result.is_none())
            .map(|f| f.progress)
    }

    pub(crate) fn new(images: &mut Assets<Image>, textures: &mut EguiUserTextures) -> Self {
        // Studio starts on the built-in full English oak.
        let library = crate::recipes::builtin_library();
        let oak = library
            .resolve::<procgena_flora::FloraRecipe>("tg_english_oak_full")
            .expect("the built-in English oak");
        Self {
            main: Picture::new(images, textures, 256, Specimen::of(&*oak)),
            library,
            base_seed: DEFAULT_BASE_SEED,
            terrain: default(),
            neighbour: None,
            thumbnails: HashMap::new(),
            seeds: Vec::new(),
            view: View::default(),
            visible: Vec::new(),
            seeds_visible: false,
            frame: 0,
            feedback: default(),
        }
    }

    pub fn pick(&self, at: [f32; 2]) {
        let mut f = self.feedback.lock().unwrap();
        f.generation += 1;
        f.picked = None;
        f.pick = Some((self.subject(&self.main.specimen), at, f.generation));
    }
    /// Returns the result of the last [`pick`](Self::pick) on `spec`, once,
    /// when it is ready: the ID of what was clicked (0 for nothing) and
    /// the ground under the click as X and Z in metres, in the frame
    /// [`View::figure_at`] uses, or `None` where the click missed it.
    pub fn selection(&self, spec: &Specimen) -> Option<(u32, Option<[f32; 2]>)> {
        let subject = self.subject(spec);
        self.feedback
            .lock()
            .unwrap()
            .picked
            .take()
            .filter(|(s, _, _)| *s == subject)
            .map(|(_, id, ground)| (id, ground))
    }
    pub fn ready(&self, pic: &Picture) -> bool {
        self.feedback.lock().unwrap().ready.get(&pic.handle.id()) == Some(&pic.specimen)
    }
    /// Whether more of the open Biome's or Ecotope's ground and plants are on
    /// their way. Doesn't count models that are [`baking`](Self::baking).
    pub fn refining(&self) -> bool {
        self.feedback.lock().unwrap().refining
    }
    /// Whether the open Biome or Ecotope, or plant drawn with LODlets, looks as
    /// good as it will get. False for a moment whenever the view moves, until its
    /// edges are smooth again.
    ///
    /// Only in builds with debug assertions.
    #[cfg(debug_assertions)]
    pub fn settled(&self) -> bool {
        let feedback = self.feedback.lock().unwrap();
        !feedback.refining && !feedback.smoothing && feedback.baking == 0
    }
    /// How many of the open Biome's or Ecotope's models are still baking, or 1
    /// while that of a single plant is. Other shapes stand in for them.
    pub fn baking(&self) -> usize {
        self.feedback.lock().unwrap().baking
    }
    pub fn pivot(&self) -> Option<Vec3> {
        self.feedback.lock().unwrap().pivot
    }
    pub fn region_area(&self) -> Option<f64> {
        self.feedback.lock().unwrap().region_area
    }
    pub fn ecotope_status(&self, spec: &Specimen) -> Option<(usize, Vec<String>)> {
        let subject = self.subject(spec);
        self.feedback
            .lock()
            .unwrap()
            .ecotope
            .as_ref()
            .filter(|(s, _, _)| *s == subject)
            .map(|(_, n, names)| (*n, names.clone()))
    }
    pub fn dimensions(&self, specimen: &Specimen) -> Option<([f32; 3], u32)> {
        let feedback = self.feedback.lock().unwrap();
        let (_, own) = feedback.measured.as_ref().filter(|(s, _)| s == specimen)?;
        Some((own.size(), own.triangles))
    }
    /// Whether LODlets can draw `specimen` on its own: only a stone, a piece of
    /// dead wood, or a tree, shrub or other plant without any flat leaf, flower
    /// or fruit cards. `None` until the main picture has grown it.
    pub fn takes_lodlets(&self, specimen: &Specimen) -> Option<bool> {
        if !matches!(specimen.kind, "flora" | "stone" | "deadwood") {
            return Some(false);
        }
        let subject = self.subject(specimen);
        let feedback = self.feedback.lock().unwrap();
        let (_, cards) = feedback.cards.as_ref().filter(|(s, _)| *s == subject)?;
        Some(!cards)
    }
    /// Reports `specimen` as grown, 10 m high and with or without cards, and
    /// `status` as that of its model.
    #[cfg(test)]
    pub fn pretend(&self, specimen: &Specimen, cards: bool, status: Option<PlantStatus>) {
        let subject = self.subject(specimen);
        let size = Measured {
            min: [-3., 0., -3.],
            max: [3., 10., 3.],
            embed: 0.,
            triangles: 1000,
        };
        let mut feedback = self.feedback.lock().unwrap();
        feedback.cards = Some((subject, cards));
        feedback.measured = Some((specimen.clone(), size));
        feedback.plant = status;
    }
    /// Reports a scene as drawn, seen from `distance` metres away, with this many
    /// models still baking.
    #[cfg(test)]
    pub fn pretend_scene(&self, distance: f32, baking: usize) {
        let mut feedback = self.feedback.lock().unwrap();
        (feedback.distance, feedback.baking) = (Some(distance), baking);
    }
    /// Reports `point` as the ground in the middle of a Biome's picture.
    #[cfg(test)]
    pub fn pretend_pivot(&self, point: Vec3) {
        self.feedback.lock().unwrap().pivot = Some(point);
    }
    /// How far what [`View::plant`] asks for is in the main picture. `None` if it
    /// asks for nothing, or LODlets can't draw what is shown.
    pub fn plant_status(&self) -> Option<PlantStatus> {
        self.feedback.lock().unwrap().plant.clone()
    }
    /// How many triangles and voxels LODlets drew in a recent frame of the main
    /// picture. `None` if it shows nothing drawn that way, or while what
    /// [`View::plant`] asks for isn't [drawn](PlantStatus::Drawn) yet.
    pub fn lodlets_counts(&self) -> Option<[u64; 2]> {
        let feedback = self.feedback.lock().unwrap();
        let drawn = matches!(feedback.plant, None | Some(PlantStatus::Drawn));
        feedback.counts.filter(|_| drawn)
    }

    /// Latest measurements of the current LODlets preview.
    pub fn lodlets_report(&self) -> Option<(Timing, Memory)> {
        self.feedback.lock().unwrap().report
    }

    /// How many metres the camera of the open Ecotope or Biome is from the middle
    /// of the view. `None` until LODlets draws one.
    pub fn scene_distance(&self) -> Option<f32> {
        self.feedback.lock().unwrap().distance
    }

    pub fn resize(&self, images: &mut Assets<Image>, size: UVec2) {
        let id = self.main.handle.id();
        if images.get(id).is_some_and(|image| image.size() != size) {
            images.get_mut(id).unwrap().resize(wgpu::Extent3d {
                width: size.x,
                height: size.y,
                depth_or_array_layers: 1,
            });
        }
    }

    /// The thumbnails of the seed strip: one for each of `specimens`, in
    /// order, with the base seed in [`base_seed`](Self::base_seed).
    pub fn seed_thumbnails(
        &mut self,
        images: &mut Assets<Image>,
        textures: &mut EguiUserTextures,
        specimens: impl Iterator<Item = Specimen>,
    ) {
        // Another base seed needs new pictures.
        let base_seed = self.base_seed;
        if self.seeds.iter().any(|pic| pic.base_seed != base_seed) {
            for pic in std::mem::take(&mut self.seeds) {
                self.drop_picture(textures, &pic);
            }
        }

        let mut len = 0;
        for (i, specimen) in specimens.enumerate() {
            len += 1;
            if let Some(pic) = self.seeds.get_mut(i) {
                pic.specimen = specimen;
            } else {
                let pic = Picture::new(images, textures, PICTURE, specimen);
                self.seeds.push(Picture { base_seed, ..pic });
            }
        }
        for pic in self
            .seeds
            .drain(len.min(self.seeds.len())..)
            .collect::<Vec<_>>()
        {
            self.drop_picture(textures, &pic);
        }
    }

    /// The thumbnail of the recipe `id`, if one is kept.
    pub fn thumbnail(&self, id: &RecipeId) -> Option<&Picture> {
        self.thumbnails.get(id).map(|(pic, _)| pic)
    }

    /// Shows `specimen` as the recipe `id`'s thumbnail from now on, and
    /// counts it as shown in this frame.
    ///
    /// With `saved`, the picture is read from that file in the background,
    /// and drawn and saved there only if the file is missing. Pass it only
    /// for a recipe's saved settings, never for unsaved edits.
    pub fn set_thumbnail(
        &mut self,
        images: &mut Assets<Image>,
        textures: &mut EguiUserTextures,
        id: RecipeId,
        specimen: Specimen,
        saved: Option<SavedPicture>,
    ) {
        let frame = self.frame;
        let pic = match self.thumbnails.get_mut(&id) {
            Some((pic, shown)) => {
                pic.specimen = specimen;
                *shown = frame;
                pic
            }
            None => {
                let pic = Picture::new(images, textures, PICTURE, specimen);
                &mut self.thumbnails.entry(id).or_insert((pic, frame)).0
            }
        };

        // Read the saved file, if there is one, in the background.
        pic.saved = saved.map(Arc::new);
        pic.source = Source::Draw;
        if let Some(saved) = pic.saved.clone() {
            pic.source = Source::Loading;
            let feedback = self.feedback.clone();
            bevy::tasks::IoTaskPool::get_or_init(bevy::tasks::TaskPool::new)
                .spawn(async move {
                    let pixels = saved.load();
                    feedback.lock().unwrap().loaded.push((saved, pixels));
                })
                .detach();
        }
    }

    /// Shows the library pictures read from their files since the last
    /// call. Those that had no file are drawn instead.
    pub fn load_thumbnails(&mut self, images: &mut Assets<Image>) {
        let loaded = std::mem::take(&mut self.feedback.lock().unwrap().loaded);
        for (saved, pixels) in loaded {
            // The picture still waiting for this file, if any.
            let Some((pic, _)) = self.thumbnails.values_mut().find(|(pic, _)| {
                pic.source == Source::Loading
                    && pic.saved.as_ref().is_some_and(|s| Arc::ptr_eq(s, &saved))
            }) else {
                continue;
            };
            let Some(pixels) = pixels else {
                pic.source = Source::Draw;
                continue;
            };
            if let Some(mut image) = images.get_mut(&pic.handle) {
                image.data = Some(pixels);
            }
            pic.source = Source::File;
            let mut feedback = self.feedback.lock().unwrap();
            feedback.ready.insert(pic.handle.id(), pic.specimen.clone());
        }
    }

    /// Ends a frame of thumbnails: counts the [`visible`](Self::visible)
    /// ones as shown in it, and drops the least recently shown beyond
    /// [`THUMBNAILS`].
    pub fn keep_thumbnails(&mut self, textures: &mut EguiUserTextures) {
        let frame = self.frame;
        for id in &self.visible {
            if let Some((_, shown)) = self.thumbnails.get_mut(id) {
                *shown = frame;
            }
        }
        if self.thumbnails.len() > THUMBNAILS {
            let mut by_age: Vec<(u64, RecipeId)> = self
                .thumbnails
                .iter()
                .map(|(id, (_, shown))| (*shown, id.clone()))
                .collect();
            by_age.sort_by_key(|(shown, _)| *shown);
            let excess = self.thumbnails.len() - THUMBNAILS;
            for (_, id) in by_age.into_iter().take(excess) {
                let (pic, _) = self.thumbnails.remove(&id).unwrap();
                self.drop_picture(textures, &pic);
            }
        }
        self.frame += 1;
    }

    /// Drops every library thumbnail, to be drawn again when shown.
    pub fn forget_thumbnails(&mut self, textures: &mut EguiUserTextures) {
        for (_, (pic, _)) in std::mem::take(&mut self.thumbnails) {
            self.drop_picture(textures, &pic);
        }
    }

    /// Frees `pic`'s egui texture and forgets that it was drawn. Its image
    /// is freed with its last handle.
    fn drop_picture(&self, textures: &mut EguiUserTextures, pic: &Picture) {
        textures.remove_image(pic.handle.id());
        self.feedback.lock().unwrap().ready.remove(&pic.handle.id());
    }

    pub fn export(&self, specimen: Specimen, path: PathBuf) -> Result<(), String> {
        let request = if specimen.kind == TERRAIN {
            let Some(Ok(stats)) = self
                .terrain_stats()
                .filter(|_| self.main.specimen == specimen)
            else {
                return Err("Wait for the terrain preview to finish building".into());
            };
            if stats.mesh.status != 2 {
                return Err("Fix the terrain preview before exporting".into());
            }
            Export::Terrain(self.terrain_key(), stats.mesh.faces)
        } else {
            Export::Asset(specimen.with_base_seed(self.base_seed), self.view.host)
        };
        self.feedback.lock().unwrap().export = Some((request, path));
        Ok(())
    }

    pub fn failure(&self, specimen: &Specimen) -> Option<String> {
        let subject = self.subject(specimen);
        self.feedback
            .lock()
            .unwrap()
            .failure
            .as_ref()
            .filter(|(failed, _)| *failed == subject)
            .map(|(_, message)| message.clone())
    }

    /// `specimen` as the main picture shows it, with the chosen neighbour
    /// around it if it's a Biome, and on the chosen host if it's a vine.
    fn subject(&self, specimen: &Specimen) -> Subject {
        let neighbour = self.neighbour.as_ref();
        Subject {
            host: if specimen.kind == VINE {
                self.view.host
            } else {
                SampleHost::default()
            },
            spec: specimen.clone(),
            around: neighbour
                .filter(|other| specimen.kind == BIOME && other.kind == BIOME)
                .cloned(),
            base_seed: self.base_seed,
            warp: self.terrain.warp,
        }
    }

    pub fn message(&self) -> Option<String> {
        self.feedback.lock().unwrap().note.take()
    }
}

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut textures: ResMut<EguiUserTextures>,
) {
    commands.spawn(Camera2d);
    commands.insert_resource(Preview::new(&mut images, &mut textures));
}

fn extract(mut commands: Commands, preview: Extract<Option<Res<Preview>>>) {
    if let Some(preview) = preview.as_ref() {
        commands.insert_resource((**preview).clone());
    }
}

/// What the main picture or a thumbnail shows.
#[derive(Clone, PartialEq)]
struct Subject {
    spec: Specimen,
    /// The Biome in the regions around the Biome `spec`, or `None` for
    /// `spec` itself. Always `None` for other kinds.
    around: Option<Specimen>,
    /// The project's base seed.
    base_seed: u32,
    /// Controls the shape of ground borders in the Biome preview.
    warp: BorderWarp,
    /// What a vine grows on. Always the default for other kinds.
    host: SampleHost,
}

impl Subject {
    /// `spec` on its own, with the default base seed: a Biome with itself
    /// all around.
    fn alone(spec: Specimen) -> Self {
        Self {
            spec,
            around: None,
            base_seed: DEFAULT_BASE_SEED,
            warp: BorderWarp::default(),
            host: SampleHost::default(),
        }
    }

    /// The asset to grow: `spec` with the base seed.
    fn asset(&self) -> Specimen {
        self.spec.with_base_seed(self.base_seed)
    }

    /// Reads the Biomes to show.
    ///
    /// # Errors
    ///
    /// When the settings of either can't be read, or aren't a Biome's.
    fn biomes(&self) -> Result<biome::Biomes, String> {
        let around = self.around.as_ref();
        biome::Biomes::read(&self.spec, around, self.warp, self.base_seed)
    }
}

struct Refinement {
    subject: Subject,
    window: biome::Window,
    cancel: Arc<std::sync::atomic::AtomicBool>,
    result: Mutex<std::sync::mpsc::Receiver<Result<ecotope::Prepared, String>>>,
}

impl Drop for Refinement {
    fn drop(&mut self) {
        self.cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

impl Refinement {
    fn start(
        subject: Subject,
        survey: Arc<biome::Survey>,
        window: biome::Window,
        cache: Option<Arc<tiles::Tiles>>,
    ) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop = cancel.clone();
        let shown = subject.clone();
        std::thread::spawn(move || {
            let build = || {
                let biomes = shown.biomes()?;
                let cache = if window == default() {
                    let now = std::time::Instant::now();
                    let tiles = tiles::Tiles::populate(&biomes, &survey.region, &stop)?;
                    if stop.load(std::sync::atomic::Ordering::Relaxed) {
                        return Err("Obsolete region".into());
                    }
                    bevy::log::debug!(
                        "Biome placed {} solid instances in {:?}",
                        tiles.count(),
                        now.elapsed()
                    );
                    Some(Arc::new(tiles))
                } else {
                    cache
                };
                let survey = survey.refine(&biomes, window)?;
                if stop.load(std::sync::atomic::Ordering::Relaxed) {
                    return Err("Obsolete window".into());
                }
                ecotope::Prepared::regional(&biomes, survey, false, cache)
            };
            let _ = tx.send(build());
        });
        Self {
            subject,
            window,
            cancel,
            result: Mutex::new(rx),
        }
    }

    fn poll(job: &mut Option<Self>) -> Option<(Self, Result<ecotope::Prepared, String>)> {
        let ready = match job.as_ref()?.result.lock().unwrap().try_recv() {
            Ok(result) => result,
            Err(std::sync::mpsc::TryRecvError::Empty) => return None,
            Err(_) => Err("Biome refinement stopped".into()),
        };
        Some((job.take().unwrap(), ready))
    }
}

/// What the list of objects in a scene depends on.
struct Listed {
    /// What was ready to draw of the scene.
    progress: Vec<ecotope::Progress>,
    /// The ground of a Biome.
    survey: Option<Arc<biome::Survey>>,
    /// Whether a map hides them all.
    mapped: bool,
}

impl PartialEq for Listed {
    fn eq(&self, other: &Self) -> bool {
        let address = |own: &Self| own.survey.as_ref().map(Arc::as_ptr);
        address(self) == address(other)
            && (self.mapped, &self.progress) == (other.mapped, &other.progress)
    }
}

/// The model of the plant in the main picture, while its view asks for one.
struct Plant {
    subject: Subject,
    /// `None` until it is asked for, once the plant's settings rest.
    model: Option<Arc<Model>>,
    /// Whether the viewer has it.
    shown: bool,
    /// Whether the viewer has drawn it with all the voxels it needs.
    complete: bool,
}

impl Plant {
    /// Whether to show it. Until then it is only drawn to find out which voxels
    /// it needs: a new model has none but the largest.
    fn is_sharp(&self) -> bool {
        self.shown && self.complete
    }
}

#[derive(Resource)]
struct Renderer {
    refined: Option<ecotope::Scene>,
    overview: Option<ecotope::Scene>,
    job: Option<Refinement>,
    population: Option<Refinement>,
    terrain: Option<terrain::Stage>,
    generator: Arc<Generator>,
    stage: Stage,
    /// Draws the open Ecotope or Biome, or the plant below.
    viewer: Viewer,
    plant: Option<Plant>,
    /// What the viewer's objects were listed from.
    listed: Option<Listed>,
    /// Why some of its models failed, as reported to the user.
    failed: Vec<String>,
    target: Option<Target>,
    tile: Target,
    mesh: Option<(Subject, GpuMesh)>,
    /// When `mesh` was last grown.
    grown: Option<Instant>,
    /// The textures of `mesh` that wait for its settings to rest.
    repaint: Option<Repaint>,
    drawn: Option<(View, Subject, bevy::render::render_resource::TextureId)>,
    thumbnails: HashMap<AssetId<Image>, Specimen>,
}

fn init(mut commands: Commands, device: Res<RenderDevice>, queue: Res<RenderQueue>) {
    let device = device.wgpu_device();
    procgena_biome::set_placement_device(&procgena_biome::Compute::new(device, &queue));
    commands.insert_resource(Renderer::new(device, &queue));
}

fn draw(
    mut renderer: ResMut<Renderer>,
    preview: Option<Res<Preview>>,
    images: Res<RenderAssets<GpuImage>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    let Some(preview) = preview else { return };
    if let Err(error) = renderer.draw(&preview, &images, device.wgpu_device(), &queue) {
        let mut feedback = preview.feedback.lock().unwrap();
        if preview.main.specimen.kind == TERRAIN {
            feedback.terrain = Some(TerrainFeedback {
                key: preview.terrain_key(),
                progress: (0, 0),
                detail: None,
                pivot_height: None,
                hover: None,
                result: Some(Err(error)),
            });
        } else {
            feedback.note = Some(error);
        }
    }
}

/// The triangles and voxels in `drawn`, as [`Preview::lodlets_counts`] returns
/// them.
fn counts(drawn: lodlets_wgpu::draw::Totals) -> [u64; 2] {
    [drawn.meshlets.triangles, drawn.cells]
}

/// The full Studio specimen, used for the inspector, near instances and
/// the source of a volume. The recipe keeps its game level for export.
fn viewed(spec: &Specimen) -> Specimen {
    let mut spec = spec.clone();
    if matches!(spec.kind, "flora" | VINE) && spec.value["game_level"] != "full" {
        Arc::make_mut(&mut spec.value)["game_level"] = "full".into();
    }
    spec
}

/// Whether `a` and `b` are plants of one species, whose textures have the
/// same parts in the same places.
fn same_species(a: &Specimen, b: &Specimen) -> bool {
    let part = |spec: &Specimen, name: &str| spec.value["recipe"][name].clone();
    a.kind == "flora"
        && b.kind == "flora"
        && ["species", "asset", "detail"].map(|name| part(a, name))
            == ["species", "asset", "detail"].map(|name| part(b, name))
}

/// Switches sprigs to leaf cards so Ecotope and Biome previews can bake and draw
/// the entire specimen as one mesh. Leaves other specimens unchanged.
fn without_sprigs(mut spec: Specimen) -> Specimen {
    if spec.kind == "flora" && spec.value["recipe"]["detail"] == "sprigs" {
        Arc::make_mut(&mut spec.value)["recipe"]["detail"] = "balanced".into();
    }
    spec
}

/// What [`draw_picture`] draws with, all on one device.
struct PictureTools<'a> {
    device: &'a wgpu::Device,
    queue: &'a wgpu::Queue,
    generator: &'a Generator,
    stage: &'a mut Stage,
    /// The `PICTURE`-square tile pictures are drawn in.
    tile: &'a Target,
    /// The terrain stage, made when a Terrain or Biome needs it.
    terrain: &'a mut Option<terrain::Stage>,
    /// The scene of the Ecotope or Biome open in the preview, whose work a
    /// picture of the same recipe can reuse.
    overview: Option<&'a ecotope::Scene>,
}

/// Records, in `encoder`, the commands that draw a small picture of `spec`,
/// with base seed `base_seed`, into `view`, a `PICTURE`-square view in the
/// preview's format.
///
/// # Errors
///
/// When it can't be drawn: with a message to show, or `None` for an asset
/// that can't be grown, whose errors show when it is opened.
fn draw_picture(
    tools: PictureTools<'_>,
    encoder: &mut wgpu::CommandEncoder,
    spec: &Specimen,
    base_seed: u32,
    view: &wgpu::TextureView,
) -> Result<(), Option<String>> {
    let PictureTools {
        device,
        queue,
        generator,
        stage,
        tile,
        terrain,
        overview,
    } = tools;
    if matches!(spec.kind, TERRAIN | BIOME) && terrain.is_none() {
        *terrain = Some(terrain::Stage::new(device, queue)?);
    }

    // A Terrain on its own.
    if spec.kind == TERRAIN {
        terrain
            .as_ref()
            .unwrap()
            .thumbnail(device, encoder, tile, view, spec)?;
        return stage.maps.check_paint().map_err(Some);
    }

    // An Ecotope or Biome, placed, on its ground.
    if matches!(spec.kind, BIOME | ECOTOPE) {
        let subject = Subject {
            base_seed,
            ..Subject::alone(spec.clone())
        };
        let data = ecotope::Prepared::new(&subject, None, default(), true)?;
        let upload = ecotope::Upload {
            device,
            queue,
            encoder: &mut *encoder,
            generator,
            stage: &mut *stage,
        };
        let scene = ecotope::Scene::upload(upload, &subject, overview, data)?;
        let camera = View {
            grid: false,
            pitch: 0.62,
            coverage: scene.region().is_some(),
            ..default()
        };
        let ground = match scene.region() {
            Some(region) => Some(
                terrain
                    .as_ref()
                    .unwrap()
                    .biome_thumbnail(device, encoder, region)?,
            ),
            None => None,
        };
        let batches = scene.batches(device, encoder, camera, tile.size);
        let frame = scene.frame(device, queue, camera, ground.as_ref());
        stage.draw_batches(
            queue, device, encoder, &batches, tile, view, camera, None, frame,
        );
        return stage.maps.check_paint().map_err(Some);
    }

    // An asset on its own.
    let mesh = grow_to_show(
        (device, queue),
        generator,
        encoder,
        &spec.with_base_seed(base_seed),
        SampleHost::default(),
        stage.maps.library(),
        None,
    )
    .map_err(|_| None)?
    .shown;
    let camera = View {
        grid: false,
        ..default()
    };
    stage.draw(queue, device, encoder, &mesh, tile, view, camera, None);
    stage.maps.check_paint().map_err(Some)
}

/// An asset grown to be shown on its own.
struct Grown {
    /// What to draw.
    shown: GpuMesh,
    /// The asset alone, when `shown` holds something else too.
    alone: Option<GpuMesh>,
}

impl Grown {
    /// The asset, without what is shown with it.
    fn asset(&self) -> &GpuMesh {
        self.alone.as_ref().unwrap_or(&self.shown)
    }
}

/// Records the commands that grow the asset `spec` at full detail to show it
/// on its own, with textures from `library`. A vine is shown on `host`, and
/// is grown at once instead. `last` is as for [`grow_again`].
///
/// # Errors
///
/// The generator's errors.
fn grow_to_show(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    generator: &Generator,
    encoder: &mut wgpu::CommandEncoder,
    spec: &Specimen,
    host: SampleHost,
    library: &Library,
    last: Option<&GpuMesh>,
) -> Result<Grown, String> {
    let spec = viewed(spec);
    if spec.kind == VINE {
        let (vine, shown) = hosts::grow_with_host(generator, device, queue, &spec, host)?;
        return Ok(Grown {
            shown,
            alone: Some(vine),
        });
    }
    let mut shown = grow_again(generator, device, encoder, &spec, library, last)?;
    maps::use_swatch(&mut shown.materials);
    Ok(Grown { shown, alone: None })
}

/// Records the commands that grow `spec`, as [`Generator::encode`] does,
/// except that a tree's bark texture is looked up in `library`, so a
/// project texture shapes its trunk as well as its paint.
///
/// # Errors
///
/// The generator's errors.
pub(crate) fn grow(
    generator: &Generator,
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    spec: &Specimen,
    library: &Library,
) -> Result<GpuMesh, String> {
    grow_again(generator, device, encoder, spec, library, None)
}

/// Does the same as [`grow`], in less time if `spec` differs little from what
/// `last` shows. The commands that make `last` must have been submitted.
///
/// # Errors
///
/// The generator's errors.
fn grow_again(
    generator: &Generator,
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    spec: &Specimen,
    library: &Library,
    last: Option<&GpuMesh>,
) -> Result<GpuMesh, String> {
    if spec.kind != "flora" {
        return generator.encode(device, encoder, spec);
    }
    let bark = bark(spec, library);
    generator.encode_flora_again(device, encoder, spec, bark.as_ref(), false, last)
}

/// Records the commands that grow `spec` at its lower level, as
/// [`Generator::encode_lower`] does, with a tree's bark texture looked up
/// in `library` as [`grow`] does.
///
/// # Errors
///
/// The generator's errors.
pub(crate) fn grow_lower(
    generator: &Generator,
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    spec: &Specimen,
    library: &Library,
) -> Result<Option<GpuMesh>, String> {
    if spec.kind != "flora" {
        return generator.encode_lower(device, encoder, spec);
    }
    let bark = bark(spec, library);
    generator
        .encode_flora(device, encoder, spec, bark.as_ref(), true)
        .map(Some)
}

/// The texture in `library` that a tree's `bark_texture` names, or `None`
/// when it names none or none is found; the species bark is used then.
fn bark(spec: &Specimen, library: &Library) -> Option<procgena_texture::TextureOptions> {
    let name = spec.value["bark_texture"].as_str()?;
    if name.is_empty() {
        return None;
    }
    procgena_texture::TextureOptions::find(library, name).ok()
}

#[test]
fn flora_is_viewed_at_full_resolution_without_changing_the_recipe() {
    let oak = crate::recipes::builtin_library()
        .resolve::<procgena_flora::FloraRecipe>("tg_english_oak_full")
        .unwrap();
    let mut flora = Specimen::of(&*oak);
    for level in ["full", "game", "mobile"] {
        Arc::make_mut(&mut flora.value)["game_level"] = level.into();
        let shown = viewed(&flora);
        shown.validate().unwrap();
        assert_eq!(shown.value["game_level"], "full");
        assert_eq!(shown.value["recipe"], flora.value["recipe"]);
        assert_eq!(flora.value["game_level"], level);
    }
    let bark = Specimen::resolve(
        &crate::recipes::builtin_library(),
        "texture",
        "silver_furrowed_bark",
        procgena_core::library::Layer::BuiltIn,
    )
    .unwrap();
    assert_eq!(viewed(&bark), bark);
}

impl Renderer {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let generator = Arc::new(Generator::new(device));
        Self {
            terrain: None,
            refined: None,
            overview: None,
            job: None,
            population: None,
            viewer: Viewer::new(device, queue, generator.clone()),
            plant: None,
            listed: None,
            failed: vec![],
            generator,
            stage: Stage::new(device),
            target: None,
            tile: Target::new(device, [PICTURE, PICTURE]),
            mesh: None,
            grown: None,
            repaint: None,
            drawn: None,
            thumbnails: default(),
        }
    }

    fn export(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        request: Export,
        path: &std::path::Path,
    ) -> Result<(), String> {
        match request {
            Export::Terrain(key, faces) => {
                let stage = self.terrain.as_ref().ok_or("Terrain preview unavailable")?;
                let bytes = stage.read_vertices(device, queue, &key, faces)?;
                export::write(
                    path,
                    bytemuck::cast_slice(&bytes),
                    &default(),
                    self.stage.maps.library(),
                    None,
                    None,
                )
            }
            Export::Asset(spec, host) => {
                let mut encoder = device.create_command_encoder(&default());
                let library = self.stage.maps.library();
                let mut mesh = if spec.kind == VINE {
                    hosts::grow(&self.generator, device, queue, &spec, host)?
                } else {
                    grow(&self.generator, device, &mut encoder, &spec, library)?
                };
                self.stage.maps.freeze(&mut mesh.materials)?;
                queue.submit([encoder.finish()]);
                let vertices = mesh.read_vertices(device, queue)?;
                export::write(
                    path,
                    &vertices,
                    &mesh.materials,
                    library,
                    Some((device, queue)),
                    mesh.indirect.as_ref(),
                )
            }
        }
        .map_err(|e| e.to_string())
    }

    fn draw(
        &mut self,
        preview: &Preview,
        images: &RenderAssets<GpuImage>,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<(), String> {
        let changed = self.stage.maps.set_library(&preview.library);
        let pending = preview.feedback.lock().unwrap().export.take();
        if let Some((request, path)) = pending {
            let result = self.export(device, queue, request, &path);
            preview.feedback.lock().unwrap().note = Some(match result {
                Ok(()) => format!("Exported {}", path.display()),
                Err(error) => error,
            });
        }
        let spec = &preview.main.specimen;
        if spec.kind != BIOME {
            self.population = None;
            self.job = None;
        }
        let (loaded, error) = self.stage.maps.poll(device, queue);
        if let Some(message) = error {
            preview.feedback.lock().unwrap().note = Some(message);
        }
        if changed {
            // A tree's trunk is shaped by its bark texture: grow it again.
            // Baked models keep their textures too.
            self.mesh = None;
            self.plant = None;
            if self
                .overview
                .as_ref()
                .is_some_and(|scene| scene.survey().is_none() || scene.keeps_textures())
            {
                self.overview = None;
                self.refined = None;
            }
        }
        if changed || loaded {
            self.drawn = None;
            if changed {
                self.viewer.refresh();
            } else {
                self.viewer.detail_arrived();
            }
            self.thumbnails.retain(|_, s| s.kind == TERRAIN);
            // Refresh both representation types when cutouts or surfaces change.
            if let Some(scene) = &self.overview {
                let mut encoder = device.create_command_encoder(&default());
                scene.refresh_bakes(
                    device,
                    queue,
                    &mut encoder,
                    &mut self.stage,
                    self.refined.as_ref(),
                );
                self.stage.maps.check_paint()?;
                queue.submit([encoder.finish()]);
            }
        }
        if matches!(spec.kind, TERRAIN | BIOME) && self.terrain.is_none() {
            self.terrain = Some(terrain::Stage::new(device, queue)?);
        }
        if spec.kind == TERRAIN {
            self.drawn = None;
            if let Some(image) = images.get(preview.main.handle.id()) {
                let size = [image.texture.width(), image.texture.height()];
                if self.target.as_ref().is_none_or(|t| t.size != size) {
                    self.target = Some(Target::new(device, size));
                }
                self.terrain.as_mut().unwrap().draw(
                    device,
                    queue,
                    self.target.as_ref().unwrap(),
                    image,
                    preview,
                )?;
            }
        } else if spec.kind != BIOME
            && let Some(stage) = &mut self.terrain
        {
            stage.invalidate();
        }
        if spec.kind != TERRAIN
            && spec.kind != crate::recipes::WORLD
            && let Some(image) = images.get(preview.main.handle.id())
            && preview.failure(spec).is_none()
        {
            let size = [image.texture.width(), image.texture.height()];
            let subject = preview.subject(spec);
            let stamp = (preview.view, subject.clone(), image.texture.id());
            let request = preview
                .feedback
                .lock()
                .unwrap()
                .pick
                .take()
                .filter(|(s, _, _)| *s == subject);
            // A camera change can refine a close view while the full
            // population is still being resolved in the background.
            let populated = Refinement::poll(&mut self.population);
            let mut finished = Refinement::poll(&mut self.job);
            // A scene with models gets smoother over several frames, and shows each
            // model once it is baked.
            let modelled = spec.kind == ECOTOPE
                || spec.kind == BIOME && preview.view.asset_lod == AssetLod::Models;
            let progressed = modelled
                && self.overview.as_ref().is_some_and(|scene| {
                    let listed = self.listed.as_ref().map(|listed| &listed.progress);
                    listed != Some(&scene.progress())
                });
            // So does a plant that the view asks to draw this way.
            let now = Instant::now();
            let plant = self.show_plant(preview, &subject, now);
            let progressed = progressed || plant.as_ref().is_some_and(|(_, new)| *new);
            let plant = plant.map(|(frame, _)| frame);
            let sharp = self.plant.as_ref().is_some_and(Plant::is_sharp);
            if modelled || plant.is_some() {
                self.viewer.resize(device, size);
            } else {
                // Forget the models of the last scene.
                self.viewer.show(&[]);
                self.listed = None;
                let mut feedback = preview.feedback.lock().unwrap();
                let building = feedback.plant == Some(PlantStatus::Building);
                (feedback.baking, feedback.smoothing) = (building.into(), false);
                (feedback.counts, feedback.distance, feedback.report) = (None, None, None);
            }
            // Paint a changed plant's textures only once its settings rest.
            let unpainted = matches!(&self.mesh, Some((shown, _)) if *shown == subject)
                && self.repaint.as_ref().is_some_and(|r| r.is_due(now));
            let redraw = self.drawn.as_ref() != Some(&stamp)
                || unpainted
                || progressed
                || (modelled || plant.is_some()) && !self.viewer.settled()
                || request.is_some()
                || finished.is_some()
                || populated.is_some();
            let advancing =
                spec.kind == BIOME && self.terrain.as_ref().is_some_and(terrain::Stage::active);
            if redraw || advancing {
                let mut encoder = device.create_command_encoder(&default());
                if !modelled && !sharp && self.target.as_ref().is_none_or(|t| t.size != size) {
                    self.target = Some(Target::new(device, size));
                }
                let picked = request.as_ref().map(|(_, at, _)| *at);
                let pick = request.map(|(s, at, generation)| {
                    let feedback = preview.feedback.clone();
                    render::Pick {
                        at,
                        done: Box::new(move |id, ground| {
                            let mut f = feedback.lock().unwrap();
                            if generation == f.generation {
                                f.picked = Some((s, id, ground));
                            }
                        }),
                    }
                });
                // Whether the same view needs another frame.
                let mut unfinished = false;
                if matches!(spec.kind, BIOME | ECOTOPE) {
                    let upload = |data: Result<ecotope::Prepared, String>,
                                  previous: Option<&ecotope::Scene>,
                                  gpu: ecotope::Upload<'_>| {
                        data.and_then(|data| ecotope::Scene::upload(gpu, &subject, previous, data))
                            .inspect_err(|e| {
                                preview.feedback.lock().unwrap().failure =
                                    Some((subject.clone(), e.clone()))
                            })
                    };
                    if self.overview.as_ref().is_none_or(|s| s.subject != subject) {
                        let region = self.overview.as_ref().and_then(|s| s.region()).cloned();
                        self.refined = None;
                        self.population = None;
                        self.job = None;
                        finished = None;
                        let initial = ecotope::Prepared::new(&subject, region, default(), false);
                        // Resolving solid instances only needs the region.
                        // Overlap it with the first mesh generation and atlas bake.
                        if let Ok(data) = &initial
                            && let Some(survey) = data.survey()
                        {
                            self.population = Some(Refinement::start(
                                subject.clone(),
                                survey.clone(),
                                default(),
                                None,
                            ));
                        }
                        self.overview = Some(upload(
                            initial,
                            self.overview.as_ref(),
                            ecotope::Upload {
                                device,
                                queue,
                                encoder: &mut encoder,
                                generator: &self.generator,
                                stage: &mut self.stage,
                            },
                        )?);
                        self.listed = None;
                    }
                    // Completing the population below also clears the list, but
                    // the picture still belongs to the same scene.
                    let first_listing = self.listed.is_none();
                    if let Some((job, result)) = populated
                        && job.subject == subject
                    {
                        self.overview = Some(upload(
                            result,
                            self.overview.as_ref(),
                            ecotope::Upload {
                                device,
                                queue,
                                encoder: &mut encoder,
                                generator: &self.generator,
                                stage: &mut self.stage,
                            },
                        )?);
                        self.job = None;
                        finished = None;
                        self.listed = None;
                    }
                    if modelled && self.listed.is_none() {
                        let scene = self.overview.as_ref().unwrap();
                        let library = self.stage.maps.library();
                        let models = &mut self.viewer.models;
                        if let Err(error) = scene.request_models(models, library) {
                            return Err(self.give_up(preview, subject, error));
                        }
                    }
                    let overview = self.overview.as_ref().unwrap();
                    let mut scene = overview;
                    let mut refining = false;
                    if let Some(survey) = overview.survey() {
                        // Look at the finest ground so far.
                        let window = survey.region.window(preview.view, size);
                        let fine = self.refined.as_ref();
                        let fine = fine.filter(|s| s.window().covers(window));
                        let ground = fine.and_then(|s| s.survey()).unwrap_or(survey);
                        let eye = modelled.then(|| ground.eye(preview.view));

                        // Advance the same region even on idle frames. Only
                        // rerun asset LOD when the visible tiles change.
                        let terrain = self.terrain.as_mut().unwrap();
                        let changed = terrain
                            .prepare_biome(
                                device,
                                queue,
                                preview,
                                (&survey.region, eye),
                                size,
                                image.texture.id(),
                            )
                            .inspect_err(|error| {
                                preview.feedback.lock().unwrap().failure =
                                    Some((subject.clone(), error.clone()));
                            })?;
                        if !redraw && !changed && terrain.active() {
                            return self.draw_thumbnails(preview, images, device, queue);
                        }
                        if changed {
                            self.viewer.detail_arrived();
                        }
                        refining = terrain.active();
                        if overview.tiles.is_none() && self.population.is_none() {
                            self.population = Some(Refinement::start(
                                subject.clone(),
                                survey.clone(),
                                default(),
                                None,
                            ));
                        }
                        if window != default() {
                            if let Some((job, result)) = finished
                                && job.subject == subject
                                && job.window == window
                            {
                                self.refined = Some(upload(
                                    result,
                                    self.refined
                                        .as_ref()
                                        .filter(|s| s.window() == window)
                                        .or(Some(overview)),
                                    ecotope::Upload {
                                        device,
                                        queue,
                                        encoder: &mut encoder,
                                        generator: &self.generator,
                                        stage: &mut self.stage,
                                    },
                                )?);
                            }
                            // Retain the finer view when zooming into it. Fall back
                            // to the region if a pan or zoom-out exposes its edge.
                            if let Some(fine) = &self.refined
                                && fine.window().covers(window)
                            {
                                scene = fine;
                            }
                            let needs_assets = scene.window() != window
                                || (overview.tiles.is_some() && scene.tiles.is_none());
                            refining |= needs_assets;
                            if needs_assets && self.job.is_none() {
                                self.job = Some(Refinement::start(
                                    subject.clone(),
                                    self.refined
                                        .as_ref()
                                        .and_then(|s| s.survey())
                                        .unwrap_or(survey)
                                        .clone(),
                                    window,
                                    overview.tiles.clone(),
                                ));
                            }
                        }
                    }
                    // The first draw can precede the GPU bounds readback. Revisit
                    // its LOD even when the camera has stopped moving.
                    unfinished = scene.measuring();
                    let pivot = scene
                        .survey()
                        .map(|survey| survey.hit(preview.view, Vec2::ZERO));
                    let panorama = scene.survey().filter(|_| modelled);
                    let panorama = panorama.map(|survey| ecotope::Panorama {
                        region: overview,
                        close: scene,
                        eye: survey.eye(preview.view),
                    });
                    {
                        let labels = match &panorama {
                            Some(panorama) => panorama.labels(),
                            None => scene.labels.clone(),
                        };
                        let mut feedback = preview.feedback.lock().unwrap();
                        feedback.pivot = pivot;
                        feedback.region_area = scene.region().map(|r| r.km2);
                        feedback.ecotope = Some((subject.clone(), scene.instances, labels));
                        feedback.failure = None;
                        // A scene with models reports below, once this frame is drawn.
                        refining |= self.population.is_some();
                        feedback.refining = refining;
                        feedback.smoothing = modelled;
                    }
                    if modelled {
                        // Check before listing what to draw, so nothing goes unnoticed.
                        let view = preview.view;
                        let listed = Listed {
                            progress: overview.progress(),
                            survey: scene.survey().cloned(),
                            mapped: view.is_mapped(),
                        };
                        let batches = match (&panorama, picked) {
                            (Some(all), _) => all.batches(device, &mut encoder, view, size, picked),
                            (None, Some(_)) => scene.batches(device, &mut encoder, view, size),
                            (None, None) => {
                                scene.batches_without_models(device, &mut encoder, view, size)
                            }
                        };
                        if self.listed.as_ref() != Some(&listed) {
                            let objects = match &panorama {
                                _ if listed.mapped => vec![],
                                Some(panorama) => panorama.objects(),
                                None => scene.objects(None),
                            };
                            self.viewer.show(&objects);
                            if first_listing {
                                self.viewer.refresh();
                            } else {
                                self.viewer.detail_arrived();
                            }
                            self.listed = Some(listed);
                        }
                        let terrain = self.terrain.as_ref().and_then(terrain::Stage::scene);
                        let frame = match &panorama {
                            Some(panorama) => panorama.frame(device, queue, view, terrain),
                            None => scene.frame(device, queue, view, None),
                        };
                        let drawn = self.stage.draw_scene(
                            (device, queue),
                            &mut encoder,
                            &batches,
                            &mut self.viewer,
                            &image.texture_view,
                            view,
                            pick,
                            frame,
                        );
                        if let Err(error) = drawn {
                            return Err(self.give_up(preview, subject, error));
                        }

                        // Report how far the models are, and each failure once.
                        let (baking, failed) = overview.bakes();
                        let mut feedback = preview.feedback.lock().unwrap();
                        feedback.baking = baking;
                        feedback.smoothing = !self.viewer.settled();
                        feedback.counts = self.viewer.drawn().map(counts);
                        feedback.report = Some(self.viewer.report());
                        let eye = panorama.as_ref().map(|panorama| panorama.eye);
                        let eye = eye.unwrap_or_else(|| eye::Eye::free(view));
                        feedback.distance = Some(eye.distance());
                        if failed != self.failed {
                            self.failed = failed.iter().map(|error| error.to_string()).collect();
                            if let Some(error) = failed.last() {
                                feedback.note = Some(format!("Model unavailable · {error}"));
                            }
                        }
                    } else {
                        let batches = scene.batches(device, &mut encoder, preview.view, size);
                        let terrain = self.terrain.as_ref().and_then(terrain::Stage::scene);
                        let mut frame = scene.frame(device, queue, preview.view, terrain);
                        frame.surround(overview.frame(device, queue, preview.view, terrain));
                        self.stage.draw_batches(
                            queue,
                            device,
                            &mut encoder,
                            &batches,
                            self.target.as_ref().unwrap(),
                            &image.texture_view,
                            preview.view,
                            pick,
                            frame,
                        );
                    }
                } else {
                    if self.mesh.as_ref().is_none_or(|m| m.0 != subject) {
                        let library = self.stage.maps.library();
                        let grown = match grow_to_show(
                            (device, queue),
                            &self.generator,
                            &mut encoder,
                            &subject.asset(),
                            subject.host,
                            library,
                            self.mesh.as_ref().map(|(_, mesh)| mesh),
                        ) {
                            Ok(grown) => grown,
                            Err(error) => {
                                // Keep the UI responsive until the user changes
                                // this draft. Never label the last mesh as this one.
                                self.drawn = None;
                                self.mesh = None;
                                preview.feedback.lock().unwrap().fail(subject, &error);
                                return Err(error);
                            }
                        };
                        {
                            let mut feedback = preview.feedback.lock().unwrap();
                            feedback.failure = None;
                            let cards = grown.asset().materials.cards;
                            feedback.cards = Some((subject.clone(), cards));
                        }
                        let measured = spec.clone();
                        let feedback = preview.feedback.clone();
                        grown.asset().measure(device, &mut encoder, move |result| {
                            let mut feedback = feedback.lock().unwrap();
                            match result {
                                Ok(own) => feedback.measured = Some((measured, own)),
                                Err(e) => feedback.note = Some(e),
                            }
                        });
                        let mut mesh = grown.shown;
                        self.repaint = self
                            .mesh
                            .as_ref()
                            .filter(|(old, _)| same_species(&old.spec, spec))
                            .and_then(|(_, old)| {
                                let maps = &mut self.stage.maps;
                                let ready = |key: &str| maps.is_painted(key);
                                Repaint::put_off(&mut mesh.materials, &old.materials, ready, now)
                            });
                        self.mesh = Some((subject.clone(), mesh));
                        self.grown = Some(now);
                    } else if unpainted
                        && let Some((_, mesh)) = &mut self.mesh
                        && let Some(repaint) = &mut self.repaint
                        && repaint.paint_next(&mut mesh.materials)
                    {
                        self.repaint = None;
                    }
                    let mesh = &self.mesh.as_ref().unwrap().1;
                    let mut pick = pick;
                    if let Some(frame) = plant {
                        let pick = pick.take_if(|_| sharp);
                        let drawn = self.stage.draw_plant(
                            (device, queue),
                            &mut encoder,
                            mesh,
                            &mut self.viewer,
                            &image.texture_view,
                            preview.view,
                            pick,
                            frame,
                        );
                        if let Err(error) = drawn {
                            return Err(self.give_up(preview, subject, error));
                        }
                        if let Some(own) = self.plant.as_mut().filter(|_| !sharp) {
                            own.complete = self.viewer.is_complete();
                            // The next frame shows it.
                            unfinished = own.complete;
                        }
                        let mut feedback = preview.feedback.lock().unwrap();
                        feedback.baking = usize::from(!sharp);
                        feedback.counts = self.viewer.drawn().map(counts);
                        feedback.report = Some(self.viewer.report());
                        feedback.smoothing = !self.viewer.settled();
                    }
                    // This covers a plant that isn't ready to be seen.
                    if !sharp {
                        self.stage.draw(
                            queue,
                            device,
                            &mut encoder,
                            mesh,
                            self.target.as_ref().unwrap(),
                            &image.texture_view,
                            preview.view,
                            pick,
                        );
                    }
                }
                if let Err(error) = self.stage.maps.check_paint() {
                    return Err(self.give_up(preview, subject, error));
                }
                queue.submit([encoder.finish()]);
                self.drawn = (!unfinished).then_some(stamp);
            }
        }
        self.draw_thumbnails(preview, images, device, queue)
    }

    /// Asks for the model of the plant `subject` if the view wants to see it, and
    /// hands it to the viewer once it is ready. Forgets it otherwise, which
    /// cancels a bake that hasn't started. Reports how far it is.
    ///
    /// Returns the frame that shows the model, and whether it is new to the
    /// viewer. `None` without a model. Show the usual mesh until
    /// [`Plant::is_sharp`].
    fn show_plant(
        &mut self,
        preview: &Preview,
        subject: &Subject,
        now: Instant,
    ) -> Option<(render::Frame<'static>, bool)> {
        let wanted =
            preview.view.plant.is_some() && preview.takes_lodlets(&subject.spec) != Some(false);
        if !wanted {
            self.plant = None;
            preview.feedback.lock().unwrap().plant = None;
            return None;
        }
        if self
            .plant
            .as_ref()
            .is_none_or(|own| own.subject != *subject)
        {
            self.plant = Some(Plant {
                subject: subject.clone(),
                model: None,
                shown: false,
                complete: false,
            });
        }

        // Bake the plant once its settings rest, so a dragged slider doesn't bake
        // every plant on its way.
        let plant = self.plant.as_mut()?;
        let mesh = self.mesh.as_ref().filter(|(shown, _)| shown == subject);
        let rests = self.repaint.is_none()
            && self
                .grown
                .is_some_and(|at| now.duration_since(at) >= repaint::QUIET);
        let mut failure = None;
        if plant.model.is_none()
            && rests
            && let Some((_, mesh)) = mesh
        {
            let library = self.stage.maps.library();
            let models = &mut self.viewer.models;
            match models.request(library, &subject.asset(), &mesh.materials) {
                Ok(model) => plant.model = Some(model),
                Err(error) => failure = Some(error),
            }
        }

        // Its place on the stage follows from the size of the usual mesh.
        let mut feedback = preview.feedback.lock().unwrap();
        let measured = feedback.measured.as_ref();
        let measured = measured.filter(|(spec, _)| *spec == subject.spec);
        let frame = measured.map(|(_, own)| render::Frame::plant(own));
        let model = plant.model.as_ref();
        failure = failure.or_else(|| Some(model?.error()?.to_owned()));
        let ready = model.filter(|model| model.ready().is_some() && mesh.is_some());
        let ready = ready.zip(frame);
        // Without a model, the viewer forgets what it showed.
        let new = !plant.shown;
        plant.shown = ready.is_some();
        feedback.plant = Some(match failure {
            Some(error) => PlantStatus::Failed(error),
            None if plant.is_sharp() => PlantStatus::Drawn,
            None => PlantStatus::Building,
        });
        drop(feedback);

        let (model, frame) = ready?;
        if new {
            plant.complete = false;
            self.viewer.show(&[Placed {
                model: model.clone(),
                pick_id: 0,
                copy: 0,
                transform: Mat4::IDENTITY,
            }]);
            self.viewer.refresh();
            self.listed = None;
        }
        Some((frame, new))
    }

    /// Reports that `subject` can't be drawn, and forgets its meshes. Call this
    /// before dropping an encoder that may hold the commands that grow them.
    /// Returns `error`.
    fn give_up(&mut self, preview: &Preview, subject: Subject, error: String) -> String {
        self.drawn = None;
        self.mesh = None;
        self.overview = None;
        self.refined = None;
        preview.feedback.lock().unwrap().fail(subject, &error);
        error
    }

    fn draw_thumbnails(
        &mut self,
        preview: &Preview,
        images: &RenderAssets<GpuImage>,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<(), String> {
        // Spread the gallery's initial work across frames and keep just
        // the resolved thumbnails, never a library's worth of geometry.
        self.thumbnails.retain(|id, _| images.get(*id).is_some());
        // The variations follow each change of the settings, so wait until they rest.
        let resting = self.grown.is_none_or(|at| at.elapsed() >= repaint::QUIET);
        let seeds = preview
            .seeds
            .iter()
            .filter(|_| preview.seeds_visible && resting);
        let shown = preview
            .visible
            .iter()
            .filter_map(|id| preview.thumbnail(id));
        for pic in shown.chain(seeds) {
            if pic.specimen.kind == crate::recipes::WORLD || pic.source != Source::Draw {
                continue;
            }
            let id = pic.handle.id();
            if self.thumbnails.get(&id) == Some(&pic.specimen) {
                continue;
            }
            let Some(image) = images.get(id) else {
                continue;
            };
            let mut encoder = device.create_command_encoder(&default());
            let tools = PictureTools {
                device,
                queue,
                generator: &self.generator,
                stage: &mut self.stage,
                tile: &self.tile,
                terrain: &mut self.terrain,
                overview: self.overview.as_ref(),
            };
            let (spec, view) = (&pic.specimen, &image.texture_view);
            if let Err(error) = draw_picture(tools, &mut encoder, spec, pic.base_seed, view) {
                self.thumbnails.insert(id, pic.specimen.clone());
                if let Some(error) = error {
                    preview.feedback.lock().unwrap().note = Some(error);
                }
                continue;
            }
            // A picture drawn with a card still to come is drawn again when
            // it arrives, and saved then.
            if let Some(saved) = pic.saved.as_ref().filter(|_| !self.stage.maps.waiting()) {
                save_when_drawn(device, &mut encoder, &image.texture, saved.clone());
            }
            queue.submit([encoder.finish()]);
            self.thumbnails.insert(id, pic.specimen.clone());
            preview
                .feedback
                .lock()
                .unwrap()
                .ready
                .insert(id, pic.specimen.clone());
            break;
        }
        Ok(())
    }
}
