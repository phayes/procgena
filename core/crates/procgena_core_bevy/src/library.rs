//! The one recipe library a Bevy app's assets are looked up in.

use std::ops::Deref;
use std::sync::{Arc, PoisonError, RwLock};

use bevy::app::{App, First, PreStartup};
use bevy::ecs::change_detection::{DetectChanges, DetectChangesMut};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Res, ResMut};
use procgena_core::library::Library;
use procgena_core::recipe::Recipe;
#[cfg(not(target_arch = "wasm32"))]
use {
    bevy::log::warn,
    procgena_core::library::{ASSETS_ENV, assets_dir},
    std::path::Path,
};

/// The recipe library that an app's asset plugins look recipes and
/// textures up in, such as a bark texture named by a plant.
///
/// Each asset plugin registers its own kinds with [`register`](Self::register)
/// when it is added, in any order.
///
/// When the app has no library, the first plugin inserts one. On native
/// builds it holds the built-in recipes of the folder of built-in assets,
/// [`assets_dir`](procgena_core::library::assets_dir). If that folder
/// can't be read, it logs a warning naming the folder and why, and each
/// kind takes its built-in recipes from its code catalogue instead. On the
/// web nothing is read, and every kind uses its code catalogue.
///
/// An app may insert its own library with [`new`](Self::new), for example
/// one holding a project's recipes, before or after the plugins. It gets
/// exactly the library it gave, with the plugins' kinds added before the
/// app's first frame: load the built-in assets into it first if you want
/// them. Replace it later with [`set`](Self::set), which keeps those kinds
/// at once; a library inserted while the app runs gets them from the next
/// frame on.
///
/// Read the [`Library`] through `Deref`. Work that runs on another thread
/// or in the render world takes a copy with `library.clone()`, which is
/// cheap and doesn't change when the resource does. Asset loaders, which
/// can't read resources, take theirs from a [`LoaderLibrary`].
///
/// Assets read the library when they are asked for. After it changes, what
/// is already drawn keeps its look and new requests see the new library,
/// but a texture or specimen that was already made under the same name may
/// still come from a cache, even if its recipe was edited.
#[derive(Resource)]
pub struct AssetLibrary {
    library: Library,
    /// The kinds the plugins registered, added again by `set`.
    registrations: Vec<Registration>,
}

/// Kinds a plugin registered, and how to add them to a library.
#[derive(Clone, Copy)]
struct Registration {
    /// Names the registration, so registering it again does nothing.
    name: &'static str,
    /// Adds the kinds that a library lacks, and leaves the others alone.
    add: fn(&mut Library),
}

/// What the plugins asked for, kept apart from [`AssetLibrary`] so that a
/// library inserted after the plugins gets it too.
#[derive(Resource, Default)]
struct Kept {
    /// Every registration, in the order made.
    registrations: Vec<Registration>,
    /// The copy given to asset loaders.
    loaders: LoaderLibrary,
}

/// A copy of the app's [`AssetLibrary`] for asset loaders, which run on
/// other threads and can't read resources. Get one from
/// [`AssetLibrary::loader_library`] when building a loader, and call
/// [`get`](Self::get) each time a load starts.
///
/// The copy follows the resource, kinds included: from the app's first
/// frame on it is the library as it was at the start of the frame, and a
/// change made during a frame reaches it at the start of the next. A load
/// that has started keeps the library it started with.
#[derive(Clone, Default)]
pub struct LoaderLibrary(Arc<RwLock<Library>>);

impl std::fmt::Debug for LoaderLibrary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoaderLibrary").finish_non_exhaustive()
    }
}

impl LoaderLibrary {
    /// The app's library, as described on [`LoaderLibrary`]. Cheap: the
    /// library shares its recipes with the resource's.
    #[must_use]
    pub fn get(&self) -> Library {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Makes `library` the copy that loaders get.
    fn publish(&self, library: &Library) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = library.clone();
    }
}

/// Registers `P` in `library` unless its kind is already there.
fn add_kind<P: Recipe>(library: &mut Library) {
    if !library.kinds().any(|kind| kind == P::KIND) {
        library.register::<P>();
    }
}

impl AssetLibrary {
    /// A resource holding `library`. Insert it into the app to look
    /// recipes up in it; the plugins add their kinds to it.
    #[must_use]
    pub fn new(library: Library) -> Self {
        Self {
            library,
            registrations: Vec::new(),
        }
    }

    /// Replaces the library with `library`, adding every kind a plugin
    /// registered that it lacks.
    pub fn set(&mut self, mut library: Library) {
        for registration in &self.registrations {
            (registration.add)(&mut library);
        }
        self.library = library;
    }

    /// Makes the app's library know the recipe kind `P`, now and after
    /// every [`set`](Self::set) or replacement. Inserts the library of
    /// built-in recipes described on [`AssetLibrary`] if the app has none.
    /// Asset plugins call it from their `build`; calling it again for the
    /// same kind does nothing.
    pub fn register<P: Recipe>(app: &mut App) {
        Self::register_kinds(app, P::KIND, add_kind::<P>);
    }

    /// Like [`register`](Self::register), for kinds that another crate
    /// adds together, such as every kind an Ecotope can name.
    ///
    /// `add` must add only the kinds a library lacks, and leave the others
    /// alone: it is called again for every library the app gets. `name`
    /// names the registration, so calling this again with the same `name`
    /// does nothing.
    pub fn register_kinds(app: &mut App, name: &'static str, add: fn(&mut Library)) {
        Self::install(app);
        let registration = Registration { name, add };
        let world = app.world_mut();
        let mut kept = world.resource_mut::<Kept>();
        if !kept.registrations.iter().any(|r| r.name == name) {
            kept.registrations.push(registration);
        }
        world.resource_mut::<AssetLibrary>().keep(registration);
    }

    /// The copy of the app's library for an asset loader to read; see
    /// [`LoaderLibrary`]. Inserts the library of built-in recipes described
    /// on [`AssetLibrary`] if the app has none. Plugins call it from their
    /// `build`.
    pub fn loader_library(app: &mut App) -> LoaderLibrary {
        Self::install(app);
        let world = app.world();
        let loaders = world.resource::<Kept>().loaders.clone();
        loaders.publish(world.resource::<AssetLibrary>());
        loaders
    }

    /// Adds the resources and the system that keep the app's library.
    fn install(app: &mut App) {
        if !app.world().contains_resource::<Kept>() {
            app.init_resource::<Kept>()
                .add_systems(PreStartup, keep_library)
                .add_systems(First, keep_library);
        }
        if !app.world().contains_resource::<AssetLibrary>() {
            app.insert_resource(Self::new(builtin_library()));
        }
    }

    /// Remembers `registration` and adds its kinds to the library.
    fn keep(&mut self, registration: Registration) {
        if !self
            .registrations
            .iter()
            .any(|r| r.name == registration.name)
        {
            self.registrations.push(registration);
        }
        (registration.add)(&mut self.library);
    }
}

impl Deref for AssetLibrary {
    type Target = Library;

    fn deref(&self) -> &Library {
        &self.library
    }
}

/// The library for an app that inserted none: on native builds, the built-in
/// recipes of [`assets_dir`], as described on [`AssetLibrary`].
#[cfg(not(target_arch = "wasm32"))]
fn builtin_library() -> Library {
    read_builtin_assets(&assets_dir())
}

/// The library for an app that inserted none: on the web, one that reads
/// nothing, so every kind uses its code catalogue.
#[cfg(target_arch = "wasm32")]
fn builtin_library() -> Library {
    Library::new()
}

/// A library holding the built-in recipes of the folder of built-in assets
/// `assets`. If the folder can't be read, it logs a warning naming the
/// folder and why, and returns a library that reads nothing, so every kind
/// uses its code catalogue.
#[cfg(not(target_arch = "wasm32"))]
fn read_builtin_assets(assets: &Path) -> Library {
    let mut library = Library::new();
    if let Err(error) = library.load_assets(assets) {
        warn!(
            "can't read the built-in assets folder {}: {error}. Built-in recipes come from \
             code instead; set {ASSETS_ENV} to the `assets` folder of a procgena checkout",
            assets.display()
        );
    }
    library
}

/// Adds the registered kinds to an [`AssetLibrary`] that was inserted or
/// changed since the last run, and gives the result to the loaders.
fn keep_library(kept: Res<Kept>, library: Option<ResMut<AssetLibrary>>) {
    let Some(mut library) = library else {
        return;
    };
    if !library.is_changed() {
        return;
    }
    // It is already marked as changed, so adding kinds needn't mark it again.
    let library = library.bypass_change_detection();
    for registration in &kept.registrations {
        library.keep(*registration);
    }
    kept.loaders.publish(&library.library);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::app::Update;
    use bevy::ecs::system::{Commands, Local};
    use procgena_core::library::Layer;
    use procgena_core::recipe::RecipeMeta;

    /// Declares a test recipe kind with no built-in recipes.
    macro_rules! kind {
        ($name:ident, $kind:literal) => {
            struct $name;
            impl Recipe for $name {
                type Options = ();
                const KIND: &'static str = $kind;
                fn key(&self) -> &str {
                    ""
                }
                fn name(&self) -> &str {
                    ""
                }
                fn description(&self) -> &str {
                    ""
                }
                fn group(&self) -> &str {
                    ""
                }
                fn options(&self) -> &() {
                    &()
                }
                fn into_options(self) {}
                fn from_parts(_: RecipeMeta, (): (), _: Option<&'static Self>) -> Self {
                    Self
                }
                fn all() -> impl Iterator<Item = &'static Self> {
                    std::iter::empty()
                }
            }
        };
    }

    kind!(Rock, "rock");
    kind!(Moss, "moss");

    fn kinds(app: &App) -> Vec<&'static str> {
        let mut kinds: Vec<_> = app.world().resource::<AssetLibrary>().kinds().collect();
        kinds.sort_unstable();
        kinds
    }

    #[test]
    fn plugins_register_their_kinds_in_any_order() {
        for order in [[0, 1], [1, 0]] {
            let mut app = App::new();
            for i in order {
                if i == 0 {
                    AssetLibrary::register::<Rock>(&mut app);
                } else {
                    AssetLibrary::register::<Moss>(&mut app);
                }
            }
            AssetLibrary::register::<Rock>(&mut app);
            assert_eq!(kinds(&app), ["moss", "rock"]);
        }
    }

    #[test]
    fn an_app_library_inserted_first_is_kept() {
        let mut app = App::new();
        let mut library = Library::new();
        library.set_namespace("my_forest").unwrap();
        app.insert_resource(AssetLibrary::new(library));
        AssetLibrary::register::<Rock>(&mut app);
        let library = app.world().resource::<AssetLibrary>();
        assert_eq!(library.namespace(Layer::Project), Some("my_forest"));
        assert_eq!(kinds(&app), ["rock"]);
    }

    #[test]
    fn set_keeps_the_registered_kinds() {
        let mut app = App::new();
        AssetLibrary::register::<Rock>(&mut app);
        AssetLibrary::register::<Moss>(&mut app);
        let mut library = Library::new();
        library.set_namespace("my_forest").unwrap();
        app.world_mut().resource_mut::<AssetLibrary>().set(library);
        assert_eq!(kinds(&app), ["moss", "rock"]);
        let library = app.world().resource::<AssetLibrary>();
        assert_eq!(library.namespace(Layer::Project), Some("my_forest"));
    }

    #[test]
    fn a_library_inserted_after_the_plugins_gets_their_kinds() {
        // Inserted while building the app.
        let mut app = App::new();
        AssetLibrary::register::<Rock>(&mut app);
        app.insert_resource(AssetLibrary::new(Library::new()));
        app.update();
        assert_eq!(kinds(&app), ["rock"]);

        // Inserted once by a system while the app runs: it has the kinds
        // from the next frame on.
        app.add_systems(Update, |mut commands: Commands, mut done: Local<bool>| {
            if !std::mem::replace(&mut *done, true) {
                commands.insert_resource(AssetLibrary::new(Library::new()));
            }
        });
        app.update();
        assert!(kinds(&app).is_empty());
        app.update();
        assert_eq!(kinds(&app), ["rock"]);
    }

    /// Adds Rock and Moss, each only if missing.
    fn rock_and_moss(library: &mut Library) {
        add_kind::<Rock>(library);
        add_kind::<Moss>(library);
    }

    #[test]
    fn kinds_registered_together_join_those_registered_alone() {
        let mut app = App::new();
        AssetLibrary::register::<Rock>(&mut app);
        AssetLibrary::register_kinds(&mut app, "ground", rock_and_moss);
        AssetLibrary::register_kinds(&mut app, "ground", rock_and_moss);
        assert_eq!(kinds(&app), ["moss", "rock"]);

        // A replacement gets them all, by `set` or by insertion.
        app.world_mut()
            .resource_mut::<AssetLibrary>()
            .set(Library::new());
        assert_eq!(kinds(&app), ["moss", "rock"]);
        app.insert_resource(AssetLibrary::new(Library::new()));
        app.update();
        assert_eq!(kinds(&app), ["moss", "rock"]);
    }

    #[test]
    fn loaders_see_the_library_from_the_start_of_each_frame() {
        let namespace = |library: &Library| library.namespace(Layer::Project).map(str::to_owned);
        let named = |name: &str| {
            let mut library = Library::new();
            library.set_namespace(name).unwrap();
            library
        };

        // A library inserted after the plugins reaches the loaders, with
        // the plugins' kinds, before the first frame's systems run.
        let mut app = App::new();
        AssetLibrary::register::<Rock>(&mut app);
        let loaders = AssetLibrary::loader_library(&mut app);
        app.insert_resource(AssetLibrary::new(named("first")));
        assert_eq!(namespace(&loaders.get()), None);
        app.add_systems(bevy::app::Startup, {
            let loaders = loaders.clone();
            move || assert_eq!(namespace(&loaders.get()).as_deref(), Some("first"))
        });
        app.update();
        assert_eq!(loaders.get().kinds().collect::<Vec<_>>(), ["rock"]);

        // A replacement made during a frame reaches them at the next.
        app.world_mut()
            .resource_mut::<AssetLibrary>()
            .set(named("second"));
        assert_eq!(namespace(&loaders.get()).as_deref(), Some("first"));
        app.update();
        assert_eq!(namespace(&loaders.get()).as_deref(), Some("second"));
        assert_eq!(loaders.get().kinds().collect::<Vec<_>>(), ["rock"]);
    }

    /// The keys of the built-in rocks in `library`, sorted.
    fn builtin_rocks(library: &Library) -> Vec<String> {
        let mut keys: Vec<String> = library
            .entries("rock")
            .into_iter()
            .filter(|entry| entry.layer == Layer::BuiltIn)
            .map(|entry| entry.key)
            .collect();
        keys.sort();
        keys
    }

    #[test]
    fn the_library_the_plugins_insert_reads_the_built_in_assets() {
        let assets =
            std::env::temp_dir().join(format!("procgena_core_bevy_builtin_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&assets);
        std::fs::create_dir_all(assets.join("recipes/rock")).unwrap();
        std::fs::write(assets.join("procgena.yml"), "format: 1\nid: builtin\n").unwrap();
        std::fs::write(
            assets.join("recipes/rock/granite.rock.yml"),
            "name: Granite\n",
        )
        .unwrap();

        // Kinds registered after reading take their built-ins from the folder.
        let mut library = read_builtin_assets(&assets);
        library.register::<Rock>();
        assert_eq!(builtin_rocks(&library), ["granite"]);

        // A folder that isn't one reads nothing, and the kinds use code.
        std::fs::remove_file(assets.join("procgena.yml")).unwrap();
        let mut library = read_builtin_assets(&assets);
        library.register::<Rock>();
        assert!(builtin_rocks(&library).is_empty());
        assert!(library.problems().is_empty());
        std::fs::remove_dir_all(&assets).unwrap();
    }

    #[test]
    fn reading_the_library_does_not_change_it() {
        let mut app = App::new();
        AssetLibrary::register::<Rock>(&mut app);
        app.add_systems(Update, |library: Res<AssetLibrary>| {
            assert_eq!(library.kinds().count(), 1);
        });
        app.update();
        let changed = |app: &App| {
            app.world()
                .get_resource_ref::<AssetLibrary>()
                .unwrap()
                .last_changed()
        };
        let before = changed(&app);
        app.update();
        app.update();
        assert_eq!(changed(&app), before);
    }
}
