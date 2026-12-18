//! The smallest scene that shows grass: a camera, a light, some ground and a
//! field. The README's quick start is this file.
//!
//! ```text
//! cargo run --release --example minimal
//! ```

use bevy::prelude::*;
use procgena_plant_bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, PlantPlugins))
        .add_systems(Startup, setup)
        .run();
}

fn setup(
    mut commands: Commands,
    library: Res<AssetLibrary>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 1.5, 6.0).looking_at(Vec3::new(0.0, 0.4, 0.0), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(4.0, 8.0, 3.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(64.0, 64.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.2, 0.15, 0.09))),
    ));
    let meadow = CompiledCover::named(&library, "meadow").unwrap();
    commands.spawn(PlantCover::from_recipe(&meadow, Vec2::splat(64.0)));
}
