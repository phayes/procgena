//! The render world owns geometry. The UI keeps only recipes and Bevy images.
mod export;
mod maps;
mod render;
mod terrain;
pub(crate) use terrain::{TRIANGLE_CAP, TerrainStats, TerrainView};
#[cfg(test)]
mod tests;

use crate::presets::TERRAIN;
use bevy::prelude::*;
use bevy::render::{
    Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems,
    render_asset::RenderAssets,
    renderer::{RenderDevice, RenderQueue},
    texture::GpuImage,
};
use bevy_egui::{EguiTextureHandle, EguiUserTextures, egui::TextureId};
use procgena_gpu::{Generator, GpuMesh, Specimen};
pub use render::View;
use render::{Stage, Target};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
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
    handle: Handle<Image>,
    pub texture: TextureId,
    pub specimen: Specimen,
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
        let handle = images.add(image);
        let texture = textures.add_image(EguiTextureHandle::Weak(handle.id()));
        Self {
            handle,
            texture,
            specimen,
        }
    }
}

struct TerrainFeedback {
    key: terrain::TerrainKey,
    progress: (u32, u32),
    detail: Option<Arc<terrain::Detail>>,
    pivot_height: Option<terrain::PivotHeight>,
    result: Option<Result<TerrainStats, String>>,
}

enum Export {
    Asset(Specimen),
    Terrain(terrain::TerrainKey, u32),
}

#[derive(Default)]
struct Feedback {
    terrain: Option<TerrainFeedback>,
    dimensions: Option<(Specimen, ([f32; 3], u32))>,
    pick: Option<(Specimen, [f32; 2], u64)>,
    picked: Option<(Specimen, u32)>,
    terrain_pick: Option<terrain::PivotPick>,
    generation: u64,
    ready: HashMap<AssetId<Image>, Specimen>,
    export: Option<(Export, PathBuf)>,
    note: Option<String>,
    failure: Option<(Specimen, String)>,
}

#[derive(Resource, Clone)]
pub struct Preview {
    pub main: Picture,
    pub terrain: TerrainView,
    pub neighbour: Option<Specimen>,
    pub thumbnails: Vec<Picture>,
    pub view: View,
    pub visible: Vec<usize>,
    feedback: Arc<Mutex<Feedback>>,
}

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
        Self {
            main: Picture::new(images, textures, 256, Specimen::default()),
            terrain: default(),
            neighbour: None,
            thumbnails: Vec::new(),
            view: View::default(),
            visible: Vec::new(),
            feedback: default(),
        }
    }

    pub fn pick(&self, at: [f32; 2]) {
        let mut f = self.feedback.lock().unwrap();
        f.generation += 1;
        f.picked = None;
        f.pick = Some((self.main.specimen.clone(), at, f.generation));
    }
    pub fn selection(&self, spec: &Specimen) -> Option<u32> {
        self.feedback
            .lock()
            .unwrap()
            .picked
            .take()
            .filter(|(s, _)| s == spec)
            .map(|(_, id)| id)
    }
    pub fn ready(&self, pic: &Picture) -> bool {
        self.feedback.lock().unwrap().ready.get(&pic.handle.id()) == Some(&pic.specimen)
    }
    pub fn dimensions(&self, specimen: &Specimen) -> Option<([f32; 3], u32)> {
        self.feedback
            .lock()
            .unwrap()
            .dimensions
            .as_ref()
            .filter(|(s, _)| s == specimen)
            .map(|(_, size)| *size)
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

    pub fn thumbnails(
        &mut self,
        images: &mut Assets<Image>,
        textures: &mut EguiUserTextures,
        specimens: impl Iterator<Item = Specimen>,
    ) {
        let mut len = 0;
        for (i, specimen) in specimens.enumerate() {
            len += 1;
            if let Some(pic) = self.thumbnails.get_mut(i) {
                pic.specimen = specimen;
            } else {
                self.thumbnails
                    .push(Picture::new(images, textures, 128, specimen));
            }
        }
        if self.thumbnails.len() > len {
            let mut f = self.feedback.lock().unwrap();
            for pic in self.thumbnails.drain(len..) {
                f.ready.remove(&pic.handle.id());
            }
        }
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
            Export::Asset(specimen)
        };
        self.feedback.lock().unwrap().export = Some((request, path));
        Ok(())
    }

    pub fn failure(&self, specimen: &Specimen) -> Option<String> {
        self.feedback
            .lock()
            .unwrap()
            .failure
            .as_ref()
            .filter(|(failed, _)| failed == specimen)
            .map(|(_, message)| message.clone())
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

#[derive(Resource)]
struct Renderer {
    terrain: Option<terrain::Stage>,
    generator: Generator,
    stage: Stage,
    target: Option<Target>,
    tile: Target,
    mesh: Option<(Specimen, GpuMesh)>,
    drawn: Option<(View, Specimen, bevy::render::render_resource::TextureId)>,
    thumbnails: HashMap<AssetId<Image>, Specimen>,
}

fn init(mut commands: Commands, device: Res<RenderDevice>) {
    let device = device.wgpu_device();
    commands.insert_resource(Renderer {
        terrain: None,
        generator: Generator::new(device),
        stage: Stage::new(device),
        target: None,
        tile: Target::new(device, [128, 128]),
        mesh: None,
        drawn: None,
        thumbnails: default(),
    });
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
                result: Some(Err(error)),
            });
        } else {
            feedback.note = Some(error);
        }
    }
}

impl Renderer {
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
                export::write(path, bytemuck::cast_slice(&bytes), &default())
            }
            Export::Asset(spec) => {
                let mut encoder = device.create_command_encoder(&default());
                let mesh = self.generator.encode(device, &mut encoder, &spec)?;
                queue.submit([encoder.finish()]);
                let vertices = mesh.read_vertices(device, queue)?;
                export::write(path, &vertices, &mesh.materials)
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
        let pending = preview.feedback.lock().unwrap().export.take();
        if let Some((request, path)) = pending {
            let result = self.export(device, queue, request, &path);
            preview.feedback.lock().unwrap().note = Some(match result {
                Ok(()) => format!("Exported {}", path.display()),
                Err(error) => error,
            });
        }
        let spec = &preview.main.specimen;
        let (loaded, error) = self.stage.maps.poll(device, queue);
        if let Some(error) = error {
            preview.feedback.lock().unwrap().note = Some(error);
        }
        if loaded {
            self.drawn = None;
            self.thumbnails.retain(|_, s| s.kind == TERRAIN);
        }
        if spec.kind == TERRAIN {
            self.drawn = None;
            if let Some(image) = images.get(preview.main.handle.id()) {
                let size = [image.texture.width(), image.texture.height()];
                if self.target.as_ref().is_none_or(|t| t.size != size) {
                    self.target = Some(Target::new(device, size));
                }
                if self.terrain.is_none() {
                    self.terrain = Some(terrain::Stage::new(device, queue)?);
                }
                self.terrain.as_mut().unwrap().draw(
                    device,
                    queue,
                    self.target.as_ref().unwrap(),
                    image,
                    preview,
                )?;
            }
        } else if let Some(stage) = &mut self.terrain {
            stage.invalidate();
        }
        if spec.kind != TERRAIN
            && let Some(image) = images.get(preview.main.handle.id())
            && preview.failure(spec).is_none()
        {
            let size = [image.texture.width(), image.texture.height()];
            let stamp = (preview.view, spec.clone(), image.texture.id());
            let request = preview
                .feedback
                .lock()
                .unwrap()
                .pick
                .take()
                .filter(|(s, _, _)| s == spec);
            if self.drawn.as_ref() != Some(&stamp) || request.is_some() {
                let mut encoder = device.create_command_encoder(&default());
                if self.target.as_ref().is_none_or(|t| t.size != size) {
                    self.target = Some(Target::new(device, size));
                }
                if self.mesh.as_ref().is_none_or(|m| &m.0 != spec) {
                    let mesh = match self.generator.encode(device, &mut encoder, spec) {
                        Ok(mesh) => mesh,
                        Err(error) => {
                            // Keep the UI responsive until the user changes
                            // this draft. Never label the last mesh as this one.
                            self.drawn = None;
                            self.mesh = None;
                            let mut f = preview.feedback.lock().unwrap();
                            f.failure = Some((spec.clone(), error.clone()));
                            f.dimensions = None;
                            return Err(error);
                        }
                    };
                    preview.feedback.lock().unwrap().failure = None;
                    let measured = spec.clone();
                    let feedback = preview.feedback.clone();
                    mesh.measure(device, &mut encoder, move |result| {
                        let mut feedback = feedback.lock().unwrap();
                        match result {
                            Ok(size) => feedback.dimensions = Some((measured, size)),
                            Err(e) => feedback.note = Some(e),
                        }
                    });
                    self.mesh = Some((spec.clone(), mesh));
                }
                self.stage.draw(
                    queue,
                    device,
                    &mut encoder,
                    &self.mesh.as_ref().unwrap().1,
                    self.target.as_ref().unwrap(),
                    &image.texture_view,
                    preview.view,
                    request.map(|(s, at, generation)| {
                        let feedback = preview.feedback.clone();
                        render::Pick {
                            at,
                            done: Box::new(move |id| {
                                let mut f = feedback.lock().unwrap();
                                if generation == f.generation {
                                    f.picked = Some((s, id));
                                }
                            }),
                        }
                    }),
                );
                queue.submit([encoder.finish()]);
                self.drawn = Some(stamp);
            }
        }
        // Spread the gallery's initial work across frames and keep just
        // the resolved thumbnails, never a library's worth of geometry.
        self.thumbnails.retain(|id, _| images.get(*id).is_some());
        for &i in &preview.visible {
            let Some(pic) = preview.thumbnails.get(i) else {
                continue;
            };
            let id = pic.handle.id();
            if self.thumbnails.get(&id) == Some(&pic.specimen) {
                continue;
            }
            let Some(image) = images.get(id) else {
                continue;
            };
            let mut encoder = device.create_command_encoder(&default());
            if pic.specimen.kind == TERRAIN {
                if self.terrain.is_none() {
                    self.terrain = Some(terrain::Stage::new(device, queue)?);
                }
                if let Err(error) = self.terrain.as_ref().unwrap().thumbnail(
                    device,
                    &mut encoder,
                    &self.tile,
                    &image.texture_view,
                    &pic.specimen,
                ) {
                    self.thumbnails.insert(id, pic.specimen.clone());
                    preview.feedback.lock().unwrap().note = Some(error);
                    continue;
                }
            } else if let Ok(mesh) = self.generator.encode(device, &mut encoder, &pic.specimen) {
                self.stage.draw(
                    queue,
                    device,
                    &mut encoder,
                    &mesh,
                    &self.tile,
                    &image.texture_view,
                    View {
                        grid: false,
                        ..default()
                    },
                    None,
                );
            } else {
                self.thumbnails.insert(id, pic.specimen.clone());
                continue;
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
