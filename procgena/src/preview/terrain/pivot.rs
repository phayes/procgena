//! Pick the visible ground. Orbit pivots and tag inspection share a
//! depth-tested one-pixel pass, independent of the shaded viewport.
use super::super::{Preview, render::attachment};
use super::*;
use std::sync::{Arc, OnceLock};

pub(super) const FORMAT: TextureFormat = TextureFormat::Rgba32Float;

// A surface replacement can change the height at the pinned XZ.
// The terrain feedback owns the probe, so results from an old draft or
// a discarded level cannot overwrite the current measurement.
pub(in crate::preview) struct PivotHeight {
    tile: ChunkKey,
    at: Vec2,
    height: Arc<OnceLock<f32>>,
}

pub(in crate::preview) struct PivotPick {
    id: u64,
    key: TerrainKey,
    at: Vec2,
    submitted: bool,
    hit: Arc<OnceLock<Option<Vec4>>>,
}

impl TerrainView {
    pub fn pick_pivot(&mut self, preview: &Preview, at: [f32; 2]) {
        let mut f = preview.feedback.lock().unwrap();
        f.generation += 1;
        self.pending_pick = Some(f.generation);
        f.terrain_pick = Some(PivotPick {
            id: f.generation,
            key: preview.terrain_key(),
            at: Vec2::from(at),
            submitted: false,
            hit: Arc::default(),
        });
    }

    pub fn accept_pivot(&mut self, preview: &Preview) {
        if self.pending_pick.is_none() && self.pivot.is_none() {
            return;
        }
        let mut f = preview.feedback.lock().unwrap();
        if let Some(pivot) = &mut self.pivot
            && let Some(terrain) = &f.terrain
            && let Some(probe) = &terrain.pivot_height
            && probe.at == Vec2::new(pivot.x, pivot.z)
            && let Some(&height) = probe.height.get()
            && terrain.key == preview.terrain_key()
        {
            pivot.y = height;
            if let Some(feet) = &mut self.figure_at
                && (feet.x, feet.z) == (pivot.x, pivot.z)
            {
                feet.y = height;
            }
        }
        let Some(id) = self.pending_pick else { return };
        let Some(pick) = f.terrain_pick.as_ref().filter(|p| p.id == id) else {
            self.pending_pick = None;
            return;
        };
        if pick.key == preview.terrain_key() {
            let Some(hit) = pick.hit.get() else { return };
            if let Some(point) = *hit {
                self.pivot = Some(point);
                self.pan = pick.at;
                // The figure stands where the ground was clicked.
                self.figure_at = Some(point.truncate());
            }
        }
        self.pending_pick = None;
        f.terrain_pick = None;
    }

    pub fn pivot_position(&self) -> Option<[f32; 2]> {
        self.pivot.map(|_| self.pan.to_array())
    }
}

impl Stage {
    // Query a single committed tile only when the point or its mesh
    // level changes. Orbiting needs no depth readback.
    pub(super) fn track_pivot(
        &self,
        d: &Device,
        encoder: &mut CommandEncoder,
        preview: &Preview,
    ) -> Result<(), String> {
        let Some(pivot) = preview.terrain.pivot else {
            return Ok(());
        };
        let Some(Scene {
            surface: Surface::Mesh(cache),
            ..
        }) = &self.scene
        else {
            return Ok(());
        };
        let at = Vec2::new(pivot.x, pivot.z);
        let draw = &cache.plan.draw;
        let Some(&tile) = draw
            .tiles
            .iter()
            .chain(&draw.casters)
            .find(|k| **k == ChunkKey::containing(at.as_dvec2(), k.level))
        else {
            return Ok(());
        };
        let height = {
            let mut f = preview.feedback.lock().unwrap();
            let Some(terrain) = &mut f.terrain else {
                return Ok(());
            };
            if terrain
                .pivot_height
                .as_ref()
                .is_some_and(|p| p.tile == tile && p.at == at)
            {
                return Ok(());
            }
            let height = Arc::new(OnceLock::new());
            terrain.pivot_height = Some(PivotHeight {
                tile,
                at,
                height: height.clone(),
            });
            height
        };
        let point = d.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Terrain pivot in tile"),
            contents: bytemuck::bytes_of(&(at - tile.min_corner().as_vec2()).to_array()),
            usage: BufferUsages::STORAGE,
        });
        let hits = self
            .generator
            .query(encoder, &cache.tiles[&tile].chunk, &point)?;
        let read = d.create_buffer(&BufferDescriptor {
            label: Some("Ground under pivot"),
            size: hits.size(),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_buffer_to_buffer(&hits, 0, &read, 0, hits.size());
        encoder.map_buffer_on_submit(&read.clone(), MapMode::Read, .., move |mapped| {
            if mapped.is_ok()
                && let Ok(bytes) = read.get_mapped_range(..)
            {
                let hit: procgena_terrain_gpu::Hit = bytemuck::pod_read_unaligned(&bytes);
                if hit.revision != 0 && hit.height.is_finite() {
                    let _ = height.set(hit.height);
                }
            }
        });
        Ok(())
    }

    pub(super) fn pick(
        &self,
        d: &Device,
        encoder: &mut CommandEncoder,
        preview: &Preview,
        size: [u32; 2],
    ) -> bool {
        let Some(id) = preview.terrain.pending_pick else {
            return false;
        };
        let (at, hit) = {
            let mut f = preview.feedback.lock().unwrap();
            let Some(pick) = f
                .terrain_pick
                .as_mut()
                .filter(|p| p.id == id && !p.submitted)
            else {
                return false;
            };
            pick.submitted = true;
            if self.scene.as_ref().is_none_or(|s| s.key != pick.key) {
                let _ = pick.hit.set(None);
                return false;
            }
            (pick.at, pick.hit.clone())
        };
        let scene = self.scene.as_ref().unwrap();
        let view = self.drawn.map_or(preview.terrain, |(view, _)| view);
        let result = self.read_pixel(d, encoder, scene, view, size, Pass::Pick(at));
        // A newer click or Fit drops the old request. No callback can
        // move the camera directly, even if the results arrive out of order.
        encoder.map_buffer_on_submit(&result.clone(), MapMode::Read, .., move |mapped| {
            let point = mapped
                .ok()
                .and_then(|()| result.get_mapped_range(..).ok())
                .map(|bytes| Vec4::from_array(bytemuck::pod_read_unaligned(&bytes)))
                .filter(|p| p.is_finite() && p.w > 0.);
            let _ = hit.set(point);
        });
        true
    }

    pub(super) fn read_pixel(
        &self,
        d: &Device,
        encoder: &mut CommandEncoder,
        scene: &Scene,
        view: TerrainView,
        size: [u32; 2],
        pass_kind: Pass<'_>,
    ) -> Buffer {
        let pixel = d.create_texture(&TextureDescriptor {
            label: Some("Terrain at cursor"),
            size: Extent3d::default(),
            dimension: TextureDimension::D2,
            format: if matches!(pass_kind, Pass::Inspect(_)) {
                hover::FORMAT
            } else {
                FORMAT
            },
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            mip_level_count: 1,
            sample_count: 1,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Pick visible terrain"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &pixel.create_view(&Default::default()),
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::TRANSPARENT),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &attachment(d, [1, 1], DEPTH, 1),
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.),
                    store: StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        self.draw_tiles(d, &mut pass, scene, view, size, pass_kind);
        drop(pass);
        let result = d.create_buffer(&BufferDescriptor {
            label: Some("Terrain pick result"),
            size: 16,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            pixel.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &result,
                layout: Default::default(),
            },
            Extent3d::default(),
        );
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_clicks_cannot_move_a_reset_camera_or_replace_a_newer_pick() {
        let mut preview = Preview::new(&mut Default::default(), &mut Default::default());
        preview.main.specimen = Specimen::of(
            &*crate::recipes::builtin_library()
                .resolve::<procgena_terrain::TerrainRecipe>("plains")
                .unwrap(),
        );
        let mut view = TerrainView::default();
        let pending = || {
            preview
                .feedback
                .lock()
                .unwrap()
                .terrain_pick
                .as_ref()
                .unwrap()
                .hit
                .clone()
        };
        let first = Vec4::new(10., 40., 20., 0.84);
        let second = Vec4::new(-22., 32., -9., 0.84);
        view.pick_pivot(&preview, [0.25, 0.1]);
        let stale = pending();
        view.pick_pivot(&preview, [-0.4, -0.05]);
        pending().set(Some(second)).unwrap();
        stale.set(Some(first)).unwrap();
        view.accept_pivot(&preview);
        assert_eq!(view.pivot, Some(second));
        assert_eq!(view.pivot_position(), Some([-0.4, -0.05]));

        view.pick_pivot(&preview, [0.2, 0.2]);
        let stale = pending();
        view.fit();
        stale.set(Some(first)).unwrap();
        view.accept_pivot(&preview);
        assert_eq!(view.pivot, None);

        view.pick_pivot(&preview, [0.2, 0.2]);
        pending().set(Some(first)).unwrap();
        preview.main.specimen = Specimen::of(
            &*crate::recipes::builtin_library()
                .resolve::<procgena_terrain::TerrainRecipe>("mountains")
                .unwrap(),
        );
        view.accept_pivot(&preview);
        assert_eq!(view.pivot, None);
    }
}
