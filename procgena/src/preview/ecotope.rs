//! Ecotope and regional scenes share specimen identities and GPU meshes.
mod lod;

use super::atlas::Canopy;
use super::biome::{Region, Survey, Window};
use super::render::{Batch, Frame, Ground, Stage, View};
use super::tiles::{Instances, Tiles};
use glam::{DVec2, Mat4, Vec2, Vec3};
use procgena_biome::{EcotopePlacement, PlacementArea};
use procgena_gpu::{Generator, GpuMesh, Specimen};
use std::{
    collections::BTreeMap,
    sync::{Arc, OnceLock},
};
use wgpu::{util::DeviceExt, *};

pub const WIDTH: f32 = 24.;

/// Placement workers submit compute while the previous level draws.
pub(super) struct Prepared {
    survey: Option<Arc<Survey>>,
    sets: Vec<Instances>,
    tiles: Option<Arc<Tiles>>,
}

impl Prepared {
    pub fn survey(&self) -> Option<&Arc<Survey>> {
        self.survey.as_ref()
    }

    pub fn new(
        spec: &Specimen,
        region: Option<Arc<Region>>,
        window: Window,
        thumbnail: bool,
    ) -> Result<Self, String> {
        if spec.kind == crate::recipes::BIOME {
            let biome = crate::recipes::biome(spec)?;
            let region = match region {
                Some(r) => r,
                None if thumbnail => Region::with_detail(&biome, spec.seed(), true)?,
                None => Region::new(&biome, spec.seed())?,
            };
            let survey = Survey::sample(region, &biome, window, thumbnail)?;
            Self::regional(&biome, spec.seed(), Arc::new(survey), thumbnail, None)
        } else {
            let eco = crate::recipes::ecotope(spec)?;
            let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(WIDTH));
            let placed = eco.place_flat(area, eco.default_seed)?;
            Ok(Self {
                sets: Self::unpack(&placed, &BTreeMap::new(), Vec3::ZERO),
                survey: None,
                tiles: None,
            })
        }
    }

    pub fn regional(
        biome: &procgena_biome::Biome,
        seed: u32,
        survey: Arc<Survey>,
        thumbnail: bool,
        tiles: Option<Arc<Tiles>>,
    ) -> Result<Self, String> {
        let sets = if thumbnail {
            Vec::new()
        } else if let Some(cache) = &tiles {
            cache.instances(biome, &survey, seed)?
        } else {
            let names = biome
                .ecotope_rules
                .iter()
                .map(|rule| (rule.key.salt(), format!("{} / ", rule.key)))
                .collect();
            let delta = (survey.centre - survey.region.centre).as_vec2();
            Self::unpack(
                &survey.placement(biome, seed)?,
                &names,
                Vec3::new(delta.x, -survey.region.origin, delta.y),
            )
        };
        Ok(Self {
            survey: Some(survey),
            sets,
            tiles,
        })
    }

    fn unpack(
        placed: &EcotopePlacement,
        names: &BTreeMap<u32, String>,
        offset: Vec3,
    ) -> Vec<Instances> {
        let mut sets = Vec::new();
        for layer in placed.layers() {
            for (key, entry) in &layer.settings.entries {
                for slot in 0..entry.placement.variants {
                    let transforms = layer
                        .copies()
                        .iter()
                        .filter(|c| c.entry == *key && c.variant == slot)
                        .map(|c| {
                            let mut m = Mat4::from(c.transform);
                            m.w_axis += offset.extend(0.);
                            m.to_cols_array()
                        })
                        .collect::<Vec<_>>();
                    if transforms.is_empty() {
                        continue;
                    }
                    let (seed, flora_id) = super::tiles::slot_identity(layer, key, slot);
                    let item = Specimen {
                        kind: entry.asset.kind(),
                        value: Arc::new(entry.asset.settings()),
                    }
                    .seeded(seed);

                    let prefix = names.get(&layer.prefix.ecotope).map_or("", String::as_str);
                    sets.push(Instances {
                        flora_id,
                        item,
                        label: format!("{prefix}{} / {}", layer.key(), key),
                        matrices: transforms,
                    });
                }
            }
        }
        sets
    }
}

struct Land {
    survey: Arc<Survey>,
    colours: [OnceLock<TextureView>; 3],
}

impl Land {
    fn paint(&self, d: &Device, q: &Queue, view: View) -> &TextureView {
        let layer = if view.landforms {
            2
        } else {
            usize::from(view.coverage)
        };
        self.colours[layer].get_or_init(|| {
            let side = self.survey.side();
            let pixels = self.survey.paint(view.coverage, view.landforms);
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
                },
                util::TextureDataOrder::default(),
                bytemuck::cast_slice(&pixels),
            )
            .create_view(&Default::default())
        })
    }
}

struct Variant {
    flora_id: Option<procgena_core::SpecimenId>,
    item: Specimen,
    mesh: GpuMesh,
    lower: Option<GpuMesh>,
    cards: Option<super::impostor::Impostor>,
    geometry: Arc<OnceLock<Option<lod::Geometry>>>,
}

struct Group {
    variant: Arc<Variant>,
    placements: Vec<[f32; 16]>,
    max_scale: f32,
    transforms: Buffer,
}

pub(super) struct Scene {
    ground: Option<Arc<Land>>,
    pub recipe: Specimen,
    pub tiles: Option<Arc<Tiles>>,
    groups: Vec<Group>,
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
        spec: &Specimen,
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
        let mut scene = Self {
            recipe: spec.clone(),
            tiles: data.tiles,
            ground,
            groups: vec![],
            canopy: None,
            instances: 0,
            labels: vec![],
        };
        for Instances {
            flora_id,
            item,
            label,
            matrices: transforms,
        } in data.sets
        {
            let regional = scene.ground.is_some();
            let cached = previous
                .into_iter()
                .flat_map(|s| &s.groups)
                .chain(&scene.groups)
                .map(|g| &g.variant)
                .find(|v| {
                    v.flora_id == flora_id && v.item == item && v.cards.is_some() == regional
                });
            let variant = if let Some(v) = cached {
                v.clone()
            } else {
                let library = stage.maps.library();
                let mesh = super::grow(generator, device, encoder, &item, library)?;
                let lower = super::grow_lower(generator, device, encoder, &item, library)?;
                let cards = regional
                    .then(|| stage.bake(queue, device, encoder, &mesh))
                    .transpose()
                    .map_err(|e| e.to_string())?;
                stage.maps.check_paint()?;
                let geometry = Arc::new(OnceLock::new());
                if regional || lower.is_some() {
                    let measured = geometry.clone();
                    mesh.measure(device, encoder, move |result| {
                        let _ = measured.set(result.ok().map(|(size, triangles)| lod::Geometry {
                            size: Vec3::from(size),
                            vertices: triangles * 3,
                        }));
                    });
                }
                Arc::new(Variant {
                    flora_id,
                    item,
                    mesh,
                    lower,
                    cards,
                    geometry,
                })
            };
            scene.instances += transforms.len();
            scene.labels.push(label);
            let gpu_transforms = if regional {
                buffer(device, &transforms)
            } else {
                let limit = if variant.item.kind == "plant" {
                    30000
                } else {
                    4096
                };
                let stride = transforms.len().div_ceil(limit);
                buffer(
                    device,
                    &transforms
                        .iter()
                        .copied()
                        .step_by(stride)
                        .collect::<Vec<_>>(),
                )
            };
            scene.groups.push(Group {
                variant,
                max_scale: transforms.iter().map(lod::scale).fold(0., f32::max),
                placements: if regional { transforms } else { Vec::new() },
                transforms: gpu_transforms,
            });
        }
        if scene.window() == Window::default()
            && scene.tiles.is_some()
            && !scene.groups.is_empty()
            && let Some(region) = scene.region()
        {
            scene.canopy = Some(Canopy::new(device, region));
            scene.bake_tiles(device, encoder, stage);
        }
        if let Some(tile) = &scene.canopy {
            let cards: u64 = scene
                .groups
                .iter()
                .filter_map(|g| g.variant.cards.as_ref())
                .map(|a| a.bytes())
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
                .map(|group| Batch {
                    cast_shadow: false,
                    pick_id: 0,
                    mesh: &group.variant.mesh,
                    transforms: group.transforms.clone().into(),
                    card: group.variant.cards.as_ref(),
                })
                .collect::<Vec<_>>();
            stage.composite(device, encoder, canopy, &batches);
        }
    }

    /// Whether a tree in the scene names a bark texture, which shapes its
    /// trunk: the scene must be grown again when that texture changes.
    pub fn names_bark(&self) -> bool {
        self.groups.iter().any(|group| {
            let item = &group.variant.item;
            item.kind == "flora"
                && item.value["bark_texture"]
                    .as_str()
                    .is_some_and(|s| !s.is_empty())
        })
    }

    pub fn refresh_cards(
        &self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        stage: &mut Stage,
    ) {
        for group in &self.groups {
            let variant = &group.variant;
            if let Some(cards) = &variant.cards {
                stage.refresh(queue, device, encoder, &variant.mesh, cards);
            }
        }
        self.bake_tiles(device, encoder, stage);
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
                pick_id: self.groups.len() as u32 + 1,
                canopy: if view.landforms || view.coverage || view.mode != 0 {
                    None
                } else {
                    self.canopy.as_ref()
                },
            }),
        }
    }

    pub fn measuring(&self) -> bool {
        self.groups.iter().any(|g| {
            (self.ground.is_some() || g.variant.lower.is_some())
                && g.variant.geometry.get().is_none()
        })
    }

    pub fn batches(&self, device: &Device, view: View, size: [u32; 2]) -> Vec<Batch<'_>> {
        if view.landforms || view.coverage {
            Vec::new()
        } else {
            self.instance_batches(device, view, size)
        }
    }
}

pub fn buffer(device: &Device, transforms: &[[f32; 16]]) -> Buffer {
    device.create_buffer_init(&util::BufferInitDescriptor {
        label: Some("Instance transforms"),
        usage: BufferUsages::VERTEX,
        contents: bytemuck::cast_slice(transforms),
    })
}
