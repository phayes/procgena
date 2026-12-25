//! # procgena_tree_bevy
//!
//! **Deprecated.** This crate and `procgena_tree` are kept working but no
//! longer developed. Use Flora instead: `procgena_flora` for tree
//! recipes, and `procgena_flora_bevy` to draw them.
//!
//! Display procedural trees in Bevy with background generation, textured materials,
//! wind animation, and distance-based mesh detail. Built on `procgena_tree`. Your app
//! must use the Bevy revision and the `[patch.crates-io]` lines in procgena's root
//! `Cargo.toml`.
//!
//! ## Display a tree
//!
//! Add `TreePlugin` after Bevy's default plugins, then spawn a `TreeParams` component.
//! This complete example includes a camera and light and runs without texture files:
//!
//! ```no_run
//! use bevy::prelude::*;
//! use procgena_core_bevy::AssetLibrary;
//! use procgena_tree::TreeRecipe;
//! use procgena_tree_bevy::{TreeParams, TreePlugin};
//!
//! fn main() {
//!     App::new()
//!         .add_plugins((
//!             DefaultPlugins,
//!             TreePlugin {
//!                 textures: false,
//!                 ..default()
//!             },
//!         ))
//!         .add_systems(Startup, setup)
//!         .run();
//! }
//!
//! fn setup(mut commands: Commands, library: Res<AssetLibrary>) {
//!     let oak = library.resolve::<TreeRecipe>("oak_small").unwrap();
//!     commands.spawn(TreeParams::recipe(&oak));
//!     commands.spawn((
//!         Camera3d::default(),
//!         Transform::from_xyz(3.5, 2.5, 5.5)
//!             .looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
//!     ));
//!     commands.spawn((
//!         DirectionalLight {
//!             illuminance: 12_000.0,
//!             shadow_maps_enabled: true,
//!             ..default()
//!         },
//!         Transform::from_xyz(30.0, 50.0, 30.0).looking_at(Vec3::ZERO, Vec3::Y),
//!     ));
//! }
//! ```
//!
//! The tree appears when background generation finishes. Bark, leaves, and any
//! visible trellis support wires are spawned as child entities. Trees with identical
//! options share meshes and materials.
//!
//! With `textures: false`, trees use material colours and leaves are solid
//! rectangles. Add textures to give leaves their outline and bark its surface detail.
//!
//! ## Textures
//!
//! The plugin paints bark on the GPU. Set `card_root` to the asset folder
//! containing `leaves/` for the authored cards. It defaults to `textures`,
//! so the cards go in `<your assets folder>/textures/leaves/`; download them
//! with `uv run --project tools textures download tree --only cards --dest
//! <your assets folder>/textures`. Select BC7 or UASTC with `card_compression`.
//! Use `textures: false` to draw plain colours.
//!
//! Bark normal maps add lighting detail without extra geometry. Keep the default
//! `BarkUvMode::Continuous` to use them. With `BarkUvMode::Mirrored`, Bevy omits
//! the bark normal map to avoid reversed lighting detail on every other branch
//! section.
//!
//! ## Customize and position trees
//!
//! Edit a recipe's options and wrap them with `TreeParams::new`. Add a `Transform` to
//! position each tree. Register this function as a startup system in your app:
//!
//! ```no_run
//! use bevy::prelude::*;
//! use procgena_core_bevy::AssetLibrary;
//! use procgena_tree::TreeRecipe;
//! use procgena_tree_bevy::TreeParams;
//!
//! fn plant_trees(mut commands: Commands, library: Res<AssetLibrary>) {
//!     let oak = library.resolve::<TreeRecipe>("oak_small").unwrap();
//!     for i in 0..5 {
//!         let mut options = oak.tree.clone();
//!         options.default_seed = i;
//!         options.branch.length[0] = 12.0; // Trunk length.
//!
//!         commands.spawn((
//!             TreeParams::new(options),
//!             Transform::from_xyz(i as f32 * 20.0, 0.0, 0.0),
//!         ));
//!     }
//! }
//! ```
//!
//! The same options and seed produce the same shape. Changing a tree's `TreeParams`
//! component rebuilds its generated parts; removing the component removes those
//! children. Moving the parent entity moves the whole tree.
//!
//! This crate draws single trees only. To spread many trees over the
//! ground, use Flora's trees in an Ecotope (`procgena_biome` and
//! `procgena_biome_bevy`).
//!
//! Far away, trees are drawn as baked impostors; see `default_tree_impostor`.
//!
//! ## Load a recipe file
//!
//! Save a tree recipe to `assets/trees/oak.tree.yml`. It names a built-in recipe as
//! its `base` and gives only the settings that differ. For example:
//!
//! ```yaml
//! base: oak_small
//! tree:
//!   default_seed: 42
//!   branch:
//!     length: { "0": 12.0 }
//! ```
//!
//! Load the file through Bevy's asset server in a startup system:
//!
//! ```no_run
//! use bevy::prelude::*;
//! use procgena_tree_bevy::TreeParams;
//!
//! fn load_tree(mut commands: Commands, asset_server: Res<AssetServer>) {
//!     commands.spawn((
//!         TreeParams::Asset(asset_server.load("trees/oak.tree.yml")),
//!         Transform::from_xyz(20.0, 0.0, 0.0),
//!     ));
//! }
//! ```
//!
//! The filename must end in `.tree.yml`. The tree waits for the asset to load,
//! then generates in the background. It rebuilds when Bevy reports that the asset
//! has changed; detecting live file edits requires Bevy asset watching to be enabled.
//!
//! ## Control wind
//!
//! By default, trunks bend, branches sway, and leaves flutter. Change the global
//! `Wind` resource to update all tree materials. For example, register this startup
//! system to keep trunks and branches still while leaves flutter:
//!
//! ```no_run
//! use bevy::prelude::*;
//! use procgena_tree::WindParams;
//! use procgena_tree_bevy::Wind;
//!
//! fn set_wind(mut wind: ResMut<Wind>) {
//!     wind.0 = WindParams::LEAVES_ONLY;
//! }
//! ```
//!
//! Wind animation runs on the GPU and is included in shadows and motion vectors.
//! Each tree's position varies the timing so copies do not all move together.
//! The plugin synchronizes every `TreeMaterial` with the global resource, including
//! materials you create yourself.
//!
//! ## Choose mesh detail
//!
//! Each tree's `TreeOptions::game_level` sets its real shape: the branch,
//! leaf and fruit detail drawn while the tree is large on screen. A coarser
//! lower mesh is derived from it, with fewer bark sections and leaf cards
//! and open branch ends, and an impostor is baked from it. Which one is
//! drawn depends on how large the tree looks on screen, the same for every
//! kind of object (see `procgena_core::chain`); Bevy fades between them, and
//! stops drawing the tree once it is a few pixels tall. Fruit and flowers
//! switch by their own size until their tree's impostor takes over.
//!
//! For a lighter tree that keeps every second leaf card, and every second
//! bark section, even when it is close:
//!
//! ```rust
//! use procgena_core::library::{Library, assets_dir};
//! use procgena_tree::TreeRecipe;
//! use procgena_tree_bevy::TreeParams;
//!
//! let mut library = Library::new();
//! library.register::<TreeRecipe>();
//! library.load_assets(&assets_dir())?;
//!
//! let mut options = library.resolve::<TreeRecipe>("oak_small")?.tree.clone();
//! options.game_level.leaf_stride = 2;
//! options.game_level.section_stride = 2;
//! let tree = TreeParams::new(options);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! With textures enabled, the game-level mesh uses 1k bark
//! textures and the lower mesh 512 ones. Generated children have a
//! `TreePart` component naming the step they draw and whether they draw
//! bark, leaves, fruit and flowers, the impostor, or a trellis wire.
//!
//! ## Try the viewer
//!
//! From the repository, run:
//!
//! ```sh
//! cargo run -p procgena_tree_bevy --example viewer
//! ```
//!
//! Press Left/Right to switch recipes,
//! F to toggle a forest, Space to toggle trunk and branch movement, and N to toggle
//! bark normal maps. Hold the left mouse button to look around and use WASD and Q/E
//! to fly. Press J to toggle shape variation and R to generate new variations.
//!
//! ## Build your own entities
//!
//! For direct control, convert a `procgena_tree::TreeMesh` with `bark_mesh` and `leaf_mesh`,
//! create materials with `bark_material` and `leaf_material`, and attach the mesh
//! handles and `MeshMaterial3d<TreeMaterial>` to your entities. Keep `TreePlugin`
//! installed to register shaders and synchronize wind settings.

mod clusters;
mod fruit_impostor;
mod impostor;
mod material;
mod material_key;
mod mesh;
mod spawn;
#[cfg(test)]
mod test_library;
mod wind;

use bevy::asset::embedded_asset;
use bevy::camera::visibility::VisibilitySystems;
use bevy::pbr::MaterialPlugin;
use bevy::prelude::*;
use bevy::shader::{Shader, load_shader_library};
use procgena_tree::WIND_WESL;

pub use fruit_impostor::default_fruit_impostor;
pub use impostor::default_tree_impostor;
pub use material::{
    BarkTextures, LeafTextures, TreeMaterial, WindExtension, WindKey, WindUniform, bake_copy,
    bark_material, flower_material, fruit_material, leaf_material, trellis_material,
};
pub use mesh::{ATTRIBUTE_WIND, bark_mesh, cluster_mesh, leaf_mesh};
pub use spawn::{
    TreeFinished, TreeGenerating, TreeParams, TreePart, TreePartKind, TreeRecipeAsset,
};
pub use wind::Wind;

use bevy::pbr::StandardMaterialKey;
use bevy::render::combined_bind_group::CombinedBindGroupData;
use procgena_core_bevy::LodPlugin;
use procgena_core_bevy::instanced::InstancedMaterialPlugin;
use procgena_impostor_bevy::{BakeSettings, ImpostorPlugin};

/// The pipeline key of a [`TreeMaterial`].
type TreeMaterialKey = CombinedBindGroupData<StandardMaterialKey, WindKey>;

/// The pipeline key of a [`FruitImpostorMaterial`].
type FruitImpostorMaterialKey = CombinedBindGroupData<StandardMaterialKey, FruitImpostorKey>;
use fruit_impostor::{FruitImpostorKey, FruitImpostorMaterial};

use spawn::{SpawnSettings, TreeCache, TreeRecipeLoader};

/// Enables tree generation, rendering, wind, and `.tree.yml` loading.
///
/// Add after Bevy's default plugins, then spawn entities with [`TreeParams`].
#[deprecated(
    note = "procgena_tree_bevy is deprecated; use Flora (procgena_flora and procgena_flora_bevy) instead"
)]
#[derive(Debug, Clone)]
pub struct TreePlugin {
    /// Paint surfaces and load authored foliage cards. Disable for plain colours.
    pub textures: bool,
    /// Asset folder containing `leaves/`. Cards carry the authored silhouette.
    pub card_root: String,
    /// Select the BC7 or UASTC edition of each card.
    pub card_compression: procgena_tree::TextureCompression,
    /// How trees' impostors are baked; trees are drawn as their impostor
    /// when they are small on screen, the last step of the shared drawing
    /// chain. Defaults to [`default_tree_impostor`]. `None` draws each
    /// tree's lower mesh until it is culled.
    pub impostor: Option<BakeSettings>,
    /// How fruit and flower clusters' impostors are baked; a cluster is
    /// drawn as its impostor when it is small on screen. Defaults to
    /// [`default_fruit_impostor`]. Clusters get their impostors together
    /// with their tree's, so this has no effect when
    /// [`impostor`](Self::impostor) is `None`. `None` draws each cluster's
    /// lower mesh until the tree's impostor takes over.
    pub fruit_impostor: Option<BakeSettings>,
}

#[allow(deprecated)]
impl Default for TreePlugin {
    fn default() -> Self {
        Self {
            textures: true,
            card_root: "textures".into(),
            card_compression: procgena_tree::TextureCompression::Bc7,

            impostor: Some(default_tree_impostor()),
            fruit_impostor: Some(default_fruit_impostor()),
        }
    }
}

/// Retains the core wind shader so tree shaders can continue importing it.
#[derive(Resource)]
struct WindShader(#[allow(dead_code)] Handle<Shader>);

#[allow(deprecated)]
impl Plugin for TreePlugin {
    fn build(&self, app: &mut App) {
        // Trees, and the fruit and flowers they name, in the app's library.
        procgena_core_bevy::AssetLibrary::register::<procgena_tree::TreeRecipe>(app);
        procgena_core_bevy::AssetLibrary::register::<procgena_tree::procgena_fruit::FruitRecipe>(
            app,
        );
        procgena_core_bevy::AssetLibrary::register::<procgena_tree::procgena_fruit::FlowerRecipe>(
            app,
        );
        let library = procgena_core_bevy::AssetLibrary::loader_library(app);
        procgena_texture_bevy::install(app);
        // Register the shared wind module under the path imported by the tree shaders.
        let wind_shader = app
            .world_mut()
            .resource_mut::<Assets<Shader>>()
            .add(Shader::from_wesl(
                WIND_WESL,
                "embedded://procgena_tree/wind.wesl",
            ));
        app.insert_resource(WindShader(wind_shader));
        load_shader_library!(app, "shaders/tree_wind_phase.wesl");
        load_shader_library!(app, "shaders/tree_wind.wesl");
        embedded_asset!(app, "shaders/tree.wesl");
        embedded_asset!(app, "shaders/tree_prepass.wesl");
        load_shader_library!(app, "shaders/fruit_impostor_place.wesl");
        embedded_asset!(app, "shaders/fruit_impostor.wesl");
        embedded_asset!(app, "shaders/fruit_impostor_prepass.wesl");

        let settings = SpawnSettings {
            textures: self.textures,
            card_root: self.card_root.clone(),
            card_compression: self.card_compression,

            impostor: self.impostor,
            fruit_impostor: self.fruit_impostor,
        };
        let impostor = settings.impostor;

        // Impostors, unless the app added the plugin itself with settings
        // of its own.
        if !app.is_plugin_added::<ImpostorPlugin>() {
            app.add_plugins(ImpostorPlugin::default());
        }

        // Fruit and flowers draw through the shared instanced renderer,
        // attached to their trees, with tree materials and their impostors'.
        app.add_plugins((
            LodPlugin,
            MaterialPlugin::<TreeMaterial>::default(),
            InstancedMaterialPlugin::<TreeMaterial, TreeMaterialKey>::attached(|key| {
                key.extension.attached = true;
            }),
            MaterialPlugin::<FruitImpostorMaterial>::default(),
            InstancedMaterialPlugin::<FruitImpostorMaterial, FruitImpostorMaterialKey>::attached(
                |key| key.extension.attached = true,
            ),
        ))
        .init_resource::<impostor::FruitImpostorMaterials>()
        .init_asset::<TreeRecipeAsset>()
        .register_asset_loader(TreeRecipeLoader { library })
        .init_resource::<Wind>()
        .init_resource::<TreeCache>()
        .insert_resource(settings)
        .add_systems(
            Update,
            (
                spawn::reload_modified_options,
                spawn::reset_changed_trees,
                spawn::start_generation,
                spawn::finish_generation,
                spawn::spawn_parts,
                spawn::prune_cache,
                wind::sync_wind,
                fruit_impostor::sync_fruit_wind,
            )
                .chain(),
        )
        .add_systems(
            PostUpdate,
            spawn::resize_ranges
                .after(TransformSystems::Propagate)
                .before(VisibilitySystems::CheckVisibility),
        );
        if impostor.is_some() {
            app.add_systems(
                Update,
                (impostor::request_impostors, impostor::show_impostors)
                    .chain()
                    .after(spawn::prune_cache),
            );
        }
    }
}
