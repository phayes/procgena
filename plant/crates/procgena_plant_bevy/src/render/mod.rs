//! The render world: shared and per-view resources, compute passes, draws.
//! None of it runs on a device that cannot draw grass (see `platform`).

pub(crate) mod bevy_glue;
mod compute;
mod extract;
mod fill;
#[cfg(test)]
mod gpu_test;
mod msaa;
pub(crate) mod platform;
pub(crate) mod resources;
mod shadows;
pub(crate) mod view;

use bevy::app::{App, Plugin, PostUpdate};
use bevy::core_pipeline::core_3d::Opaque3d;
use bevy::core_pipeline::deferred::Opaque3dDeferred;
use bevy::core_pipeline::prepass::Opaque3dPrepass;
use bevy::core_pipeline::schedule::camera_driver;
use bevy::ecs::prelude::*;
use bevy::log::warn;
use bevy::pbr::Shadow;
use bevy::render::render_phase::AddRenderCommand;
use bevy::render::render_resource::SpecializedRenderPipelines;
use bevy::render::renderer::{RenderAdapter, RenderDevice, RenderGraph};
use bevy::render::{ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems};

use platform::PlantSupport;

/// Wires the render app. Added by `PlantPlugin`.
pub(crate) struct PlantRenderPlugin {
    pub shaders: resources::PlantShaders,
}

impl Plugin for PlantRenderPlugin {
    fn build(&self, app: &mut App) {
        // The stats the render world reads back go to the main world through
        // this shared handle.
        let readings = app.world().resource::<crate::stats::GpuReadings>().clone();
        app.init_resource::<PlantSupport>()
            .init_resource::<msaa::MsaaSupport>()
            .add_systems(PostUpdate, msaa::fit_msaa);
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .insert_resource(readings)
            .insert_resource(self.shaders.clone())
            .init_resource::<resources::ExtractedPlants>()
            .init_resource::<resources::PlantSharedBindGroups>()
            .init_resource::<SpecializedRenderPipelines<bevy_glue::PlantMainPipeline>>()
            .init_resource::<SpecializedRenderPipelines<bevy_glue::PlantPrepassPipeline>>()
            .init_resource::<SpecializedRenderPipelines<bevy_glue::PlantShadowPipeline>>()
            .init_resource::<bevy_glue::PlantBranchedPipelines>()
            .add_render_command::<Opaque3d, bevy_glue::DrawPlantMain>()
            .add_render_command::<Opaque3dPrepass, bevy_glue::DrawPlantPrepass>()
            .add_render_command::<Opaque3dDeferred, bevy_glue::DrawPlantPrepass>()
            .add_render_command::<Shadow, bevy_glue::DrawPlantShadow>()
            .add_systems(
                RenderStartup,
                (
                    resources::init_shared,
                    (
                        bevy_glue::init_pipelines
                            .after(bevy::pbr::MeshPipelineSystems)
                            .after(bevy::pbr::init_prepass_pipeline),
                        compute::init_generate_pipelines,
                        fill::init_fill_pipelines,
                    ),
                )
                    .chain()
                    .run_if(platform::supported),
            )
            .add_systems(
                ExtractSchedule,
                (resources::extract_plants, resources::extract_cameras).run_if(platform::supported),
            )
            .add_systems(
                Render,
                (
                    bevy_glue::queue_plants.in_set(RenderSystems::Queue),
                    (resources::prepare_shared, view::prepare_views)
                        .in_set(RenderSystems::PrepareResources),
                    (
                        resources::prepare_shared_bind_groups,
                        fill::prepare_fills,
                        view::prepare_view_bind_groups,
                    )
                        .in_set(RenderSystems::PrepareBindGroups),
                )
                    .run_if(platform::supported),
            )
            .add_systems(
                RenderGraph,
                (fill::run_fills, compute::run_generate)
                    .chain()
                    .before(camera_driver)
                    .run_if(platform::supported),
            );
    }

    /// Decides [`PlantSupport`] once the render device exists, which
    /// `RenderPlugin` sees to in its own `finish`, before this one.
    fn finish(&self, app: &mut App) {
        let world = app.world();
        let (Some(adapter), Some(device)) = (
            world.get_resource::<RenderAdapter>(),
            world.get_resource::<RenderDevice>(),
        ) else {
            return;
        };
        let support = platform::check(
            adapter.get_downlevel_capabilities().flags,
            &device.limits(),
            &resources::PlantLayouts::new(),
        );
        let msaa = msaa::MsaaSupport::of(adapter);
        if !support.is_supported() {
            warn!("procgena_plant: no grass is drawn on this GPU: {support}. See PlantSupport.");
        }
        app.insert_resource(support).insert_resource(msaa);
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.insert_resource(support);
        }
    }
}
