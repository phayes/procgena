//! Read only the visible face at a resting pointer. A moved pointer or
//! a replacement mesh gets its own result, even at the same screen pixel.
use super::super::Preview;
use super::*;
use procgena_terrain_gpu::TerrainTags;
use std::sync::{Arc, OnceLock};

pub(super) const FORMAT: TextureFormat = TextureFormat::Rgba32Uint;

#[derive(Clone, Copy)]
pub struct Reading {
    pub tags: TerrainTags,
    pub height: f32,
    pub step: u32,
    pub root: bool,
    // Slope in degrees, unless a different local measure is displayed.
    pub value: f32,
}

pub(in crate::preview) struct Hover {
    view: TerrainView,
    at: Vec2,
    result: Option<Arc<OnceLock<Option<Reading>>>>,
}

impl Preview {
    pub fn terrain_hover(&self, at: Option<[f32; 2]>) -> Option<Reading> {
        let mut f = self.feedback.lock().unwrap();
        let terrain = f.terrain.as_mut()?;
        let Some(at) = at.map(Vec2::from).filter(|_| {
            self.terrain.show_tags
                && !self.terrain.provisional
                && terrain.key == self.terrain_key()
                && matches!(terrain.result, Some(Ok(stats)) if stats.mesh.status == 2)
        }) else {
            terrain.hover = None;
            return None;
        };
        if let Some(hover) = &terrain.hover
            && hover.view == self.terrain
            && hover.at == at
        {
            return *hover.result.as_ref()?.get()?;
        }
        terrain.hover = Some(Hover {
            view: self.terrain,
            at,
            result: None,
        });
        None
    }

    pub(super) fn needs_terrain_hover(&self) -> bool {
        self.terrain.show_tags
            && self
                .feedback
                .lock()
                .unwrap()
                .terrain
                .as_ref()
                .and_then(|t| t.hover.as_ref())
                .is_some_and(|h| h.view == self.terrain && h.result.is_none())
    }
}

impl Stage {
    pub(super) fn inspect(
        &self,
        d: &Device,
        encoder: &mut CommandEncoder,
        preview: &Preview,
        size: [u32; 2],
        redraw: bool,
    ) -> bool {
        let view = preview.terrain;
        if !view.show_tags {
            return false;
        }
        let Some(scene) = &self.scene else {
            return false;
        };
        if !matches!(scene.surface, Surface::Mesh(_)) {
            return false;
        }
        let (at, result) = {
            let mut f = preview.feedback.lock().unwrap();
            let Some(hover) = f
                .terrain
                .as_mut()
                .filter(|t| t.key == scene.key)
                .and_then(|t| t.hover.as_mut())
                .filter(|h| h.view == view && (redraw || h.result.is_none()))
            else {
                return false;
            };
            let result = Arc::new(OnceLock::new());
            hover.result = Some(result.clone());
            (hover.at, result)
        };
        let root_step = scene.region.grid.first.step() as u32;
        let read = self.read_pixel(d, encoder, scene, view, size, Pass::Inspect(at));
        encoder.map_buffer_on_submit(&read.clone(), MapMode::Read, .., move |mapped| {
            let reading = mapped
                .ok()
                .and_then(|()| read.get_mapped_range(..).ok())
                .and_then(|bytes| {
                    let [bits, height, step, value]: [u32; 4] =
                        bytemuck::pod_read_unaligned(&bytes);
                    // Clear pixels and display-only joins have no terrain face.
                    (step != 0).then(|| Reading {
                        tags: TerrainTags(bits),
                        height: f32::from_bits(height),
                        step,
                        root: step == root_step,
                        value: f32::from_bits(value),
                    })
                });
            let _ = result.set(reading);
        });
        true
    }
}
