//! Draw already placed flora. Each occupied slot has one batch per patch.
//! Patches share generation work, both mesh levels, textures and the bake.
use std::{collections::HashMap, sync::Arc};

use bevy::{
    math::Affine3A,
    pbr::StandardMaterialKey,
    prelude::*,
    render::{RenderApp, combined_bind_group::CombinedBindGroupData},
};
use procgena_core::{CopyAddress, SpecimenId};
use procgena_core_bevy::AssetLibrary;
use procgena_core_bevy::instanced::*;
use procgena_flora::{FloraOptions, FloraRecipe, GameLevel};
use procgena_impostor_bevy::*;
use procgena_texture::{TextureOptions, TextureRecipe};

/// The WGSL that `build.rs` linked from the WESL entry module `$name` in
/// `src/shaders`.
macro_rules! linked_wgsl {
    ($name:literal) => {
        include_str!(concat!(env!("OUT_DIR"), "/", $name, ".wgsl"))
    };
}

mod promote;
pub use promote::PromotedFlora;
mod bake;
mod gpu;
mod shader_constants;
mod surface;
use surface::Request;

/// Add alongside the other asset plugins. Without a render app the chain
/// ends at the lower mesh.
pub struct FloraPlugin;

/// The asset folder holding the `leaves/` folder of authored cards, shared
/// with deadwood. Defaults to `textures`.
#[derive(Resource)]
pub struct FloraCardRoot(pub String);

impl Default for FloraCardRoot {
    fn default() -> Self {
        Self("textures".into())
    }
}

impl Plugin for FloraPlugin {
    fn build(&self, app: &mut App) {
        AssetLibrary::register::<FloraRecipe>(app);
        AssetLibrary::register::<TextureRecipe>(app);
        app.init_resource::<FloraCardRoot>()
            .add_plugins(InstancedPlugin)
            .add_systems(Update, (draw, publish, promote::sync).chain());
        if app.get_sub_app(RenderApp).is_some() {
            if !app.is_plugin_added::<ImpostorPlugin>() {
                app.add_plugins(ImpostorPlugin::default());
            }
            type Key = CombinedBindGroupData<StandardMaterialKey, ImpostorPipelineKey>;
            app.add_plugins(InstancedMaterialPlugin::<ImpostorMaterial, Key>::new(
                |key| key.extension.instanced = true,
            ));
            gpu::install(app);
        }
    }
}

/// One occupied slot. Transforms are relative to this entity's frame.
/// Change the specimen id together with edits to the recipe.
#[derive(Component)]
#[require(Transform, Visibility)]
pub struct FloraBatch {
    pub options: FloraOptions,
    pub specimen: SpecimenId,
    pub copies: FloraCopies,
}

/// Where a [`FloraBatch`]'s copies are.
#[derive(Clone, Debug)]
pub enum FloraCopies {
    /// The copies' addresses and transforms.
    Listed(Vec<(CopyAddress, Affine3A)>),
    /// Copies of one layer that were placed on the GPU.
    Placed {
        /// The device that made the buffer. Copies of another device than the
        /// renderer's aren't drawn.
        device: wgpu::Device,
        /// The layer's copies, laid out as
        /// [`PlacedCopies::buffer`] says.
        buffer: wgpu::Buffer,
        /// The indices in the buffer of the copies to draw.
        copies: std::ops::Range<u32>,
    },
}

impl From<Vec<(CopyAddress, Affine3A)>> for FloraCopies {
    fn from(copies: Vec<(CopyAddress, Affine3A)>) -> Self {
        Self::Listed(copies)
    }
}

impl FloraBatch {
    /// The copies to draw, all of the first slot, leaving out those whose
    /// address is in `promoted`.
    fn drawn_copies(&self, promoted: &[CopyAddress]) -> InstancedCopies {
        match &self.copies {
            FloraCopies::Listed(copies) => copies
                .iter()
                .filter(|(address, _)| !promoted.contains(address))
                .map(|&(_, transform)| instance(transform, &self.options))
                .collect(),
            FloraCopies::Placed {
                device,
                buffer,
                copies,
            } => PlacedCopies {
                device: device.clone(),
                buffer: buffer.clone(),
                groups: vec![PlacedGroup {
                    slot: 0,
                    copies: copies.clone(),
                    copy_from_slot: Affine3A::IDENTITY,
                    size: visible_diameter(&self.options),
                }],
                hidden: promoted.iter().map(|a| [a.cell.x(), a.cell.z()]).collect(),
            }
            .into(),
        }
    }
}

#[derive(Component, Clone)]
struct Job(Arc<Request>);

/// The game and lower meshes are awaiting GPU submission. Once they are
/// drawn, the impostor follows a few frames later, when its bake has been
/// measured: watch [`InstancedSlot::impostor`].
#[derive(Component)]
pub struct FloraGenerating;

/// The recipe was invalid, or the GPU could not generate this specimen or
/// found it empty.
#[derive(Component, Debug)]
pub struct FloraFailed(pub String);

fn publish(
    mut commands: Commands,
    server: Option<Res<AssetServer>>,
    mut baked: Option<ResMut<Assets<ImpostorMaterial>>>,
    mut batches: Query<(Entity, &Job, &mut InstanceBatch, Has<FloraGenerating>)>,
) {
    for (entity, job, mut batch, generating) in &mut batches {
        // Only update a batch whose meshes or impostor are still to come.
        let awaiting_impostor = !batch.slots[0].impostor && job.0.measured.get().is_some();
        if !generating && !awaiting_impostor {
            continue;
        }
        if generating
            && job.0.options.recipe.uses_card()
            && let Some(server) = &server
        {
            for handle in &job.0.maps[1] {
                if let Some(bevy::asset::LoadState::Failed(err)) =
                    server.get_load_state(handle.id())
                {
                    let _ = job
                        .0
                        .submitted
                        .set(Err(format!("Loading branch card: {err}")));
                }
            }
        }
        let Some(result) = job.0.submitted.get() else {
            continue;
        };
        let mut e = commands.entity(entity);
        e.remove::<FloraGenerating>();
        match result
            .clone()
            .and_then(|()| job.0.current_slot(baked.as_deref_mut()))
        {
            Ok(slot) => batch.slots = [slot].into(),
            Err(message) => {
                e.insert(FloraFailed(message)).remove::<InstanceBatch>();
            }
        }
    }
}

type Cache = HashMap<(SpecimenId, GameLevel), (Job, u8)>;

#[expect(clippy::too_many_arguments, reason = "one Bevy system")]
fn draw(
    mut commands: Commands,
    batches: Query<(Entity, Ref<FloraBatch>)>,
    mut cache: Local<Cache>,
    mut materials: ResMut<Assets<InstancedStandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut removed: RemovedComponents<FloraBatch>,
    mut baked: Option<ResMut<Assets<ImpostorMaterial>>>,
    quad: Option<Res<ImpostorQuad>>,
    root: Res<FloraCardRoot>,
    server: Option<Res<AssetServer>>,
    library: Option<Res<AssetLibrary>>,
) {
    for entity in removed.read() {
        if !batches.contains(entity)
            && let Ok(mut e) = commands.get_entity(entity)
        {
            e.remove::<(InstanceBatch, Job, FloraGenerating, FloraFailed)>();
        }
    }
    for (entity, batch) in &batches {
        let id = batch.specimen;
        let detail = batch.options.game_level;
        if !batch.is_changed() {
            if let Some((_, life)) = cache.get_mut(&(id, detail)) {
                *life = 60;
            }
            continue;
        }
        let card = batch.options.recipe.uses_card();
        let bark = find_bark(library.as_deref(), &batch.options);
        if let Err(message) = validate(&batch.options, &bark).and_then(|()| {
            if card && server.is_none() {
                Err("Authored branch cards require an AssetServer".into())
            } else {
                Ok(())
            }
        }) {
            commands
                .entity(entity)
                .insert(FloraFailed(message))
                .remove::<(InstanceBatch, Job, FloraGenerating)>();
            continue;
        }
        let (job, life) = cache.entry((id, detail)).or_insert_with(|| {
            let mut options = batch.options.clone();
            options.default_seed = procgena_flora::slot_seed(id.seed());
            let request = Request::new(
                id,
                options,
                bark.clone(),
                &mut materials,
                &mut images,
                card.then(|| {
                    let name = &batch.options.recipe.leaf_card;
                    let count = if procgena_flora::leaf_has_normal_map(name) {
                        2
                    } else {
                        1
                    };
                    ["color", "normal"]
                        .into_iter()
                        .take(count)
                        .map(|map| {
                            server
                                .as_ref()
                                .unwrap()
                                .load_builder()
                                .with_settings(
                                    move |settings: &mut bevy::image::ImageLoaderSettings| {
                                        settings.is_srgb = map == "color"
                                    },
                                )
                                .load(format!("{}/leaves/{name}-{map}-bc7.ktx2", root.0))
                        })
                        .collect()
                }),
                baked.as_deref_mut().zip(quad.as_deref()),
            );
            (Job(Arc::new(request)), 60)
        });
        *life = 60;
        let job = job.clone();
        let copies = batch.drawn_copies(&[]);
        let mut e = commands.entity(entity);
        let slot = match job.0.current_slot(baked.as_deref_mut()) {
            Ok(slot) => slot,
            Err(message) => {
                e.insert(FloraFailed(message))
                    .remove::<(InstanceBatch, Job, FloraGenerating)>();
                continue;
            }
        };
        e.remove::<FloraFailed>();
        // Without a render app nothing is submitted and only the meshes'
        // slot is drawn.
        if job.0.bake.is_some() && !matches!(job.0.submitted.get(), Some(Ok(()))) {
            e.insert(FloraGenerating);
        } else {
            e.remove::<FloraGenerating>();
        }
        e.insert((
            job,
            InstanceBatch {
                slots: [slot].into(),
                copies,
            },
        ));
    }
    cache.retain(|_, (_, life)| {
        *life -= 1;
        *life > 0
    });
}

/// The bark texture that `options.bark_texture` names, as
/// [`find_bark`] gives it.
type Bark = Result<Option<TextureOptions>, String>;

/// The texture that `options.bark_texture` names in `library`: `Ok(None)`
/// when it names none, and an error when it can't be found.
fn find_bark(library: Option<&AssetLibrary>, options: &FloraOptions) -> Bark {
    if options.bark_texture.is_empty() {
        return Ok(None);
    }
    let library = library.ok_or("Asset library unavailable")?;
    TextureOptions::find(library, &options.bark_texture).map(Some)
}

/// Checks `options` and the sizes of its maps with `bark`, its bark
/// texture; a bark texture that can't be found is left to the painter.
fn validate(options: &FloraOptions, bark: &Bark) -> Result<(), String> {
    options.validate()?;
    let bark = bark.as_ref().ok().and_then(Option::as_ref);
    for foliage in [false, true] {
        let size = procgena_gpu::flora_maps::size(options, bark, foliage);
        if size < 8 || !size.is_power_of_two() {
            return Err(format!("Unsupported flora map size {size}"));
        }
    }
    Ok(())
}

/// The diameter of a plant as it looks, at a scale of 1. The culling volume
/// is larger, as it includes worst-case lean and overhang.
fn visible_diameter(options: &FloraOptions) -> f32 {
    let height = options.recipe.height as f32;
    let width = 2. * height * options.recipe.spread as f32;
    height.hypot(width)
}

fn instance(transform: Affine3A, options: &FloraOptions) -> InstancedCopy {
    let (scale, _, _) = transform.to_scale_rotation_translation();
    InstancedCopy {
        slot: 0,
        transform,
        size: visible_diameter(options) * scale.abs().max_element(),
        wind_phase: 0.,
    }
}

#[cfg(test)]
mod tests;
