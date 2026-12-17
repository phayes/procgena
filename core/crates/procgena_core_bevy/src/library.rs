//! The one recipe library a Bevy app's assets are looked up in.

use std::ops::Deref;

use bevy::app::{App, First, PreStartup};
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Res, ResMut};
use procgena_core::library::Library;
use procgena_core::recipe::Recipe;

/// The recipe library that an app's asset plugins look recipes and
/// textures up in, such as a bark texture named by a plant.
///
/// Each asset plugin registers its own kinds with [`register`](Self::register)
/// when it is added, in any order. An app may insert its own library, for
/// example one holding a project's recipes, before or after the plugins:
/// the plugins' kinds are added to it before the app's first frame. Replace
/// it later with [`set`](Self::set), which keeps those kinds at once; a
/// library inserted while the app runs gets them from the next frame on.
///
/// Read the [`Library`] through `Deref`. Work that runs on another thread
/// or in the render world takes a copy with `library.clone()`, which is
/// cheap and doesn't change when the resource does.
///
/// Assets read the library when they are asked for. After it changes, what
/// is already drawn keeps its look and new requests see the new library,
/// but a texture or specimen that was already made under the same name may
/// still come from a cache, even if its recipe was edited.
#[derive(Resource, Default)]
pub struct AssetLibrary {
    library: Library,
    /// The kinds the plugins registered, added again by `set`.
    registrations: Vec<Registration>,
}

/// One kind a plugin registered, and how to add it to a library that
/// lacks it.
#[derive(Clone, Copy)]
struct Registration {
    kind: &'static str,
    add: fn(&mut Library),
}

/// Every kind the plugins registered, kept apart from [`AssetLibrary`] so
/// that a library inserted after the plugins gets them too.
#[derive(Resource, Default)]
struct Registrations(Vec<Registration>);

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
    /// every [`set`](Self::set) or replacement. Inserts an empty
    /// [`AssetLibrary`] if the app has none. Asset plugins call it from
    /// their `build`; calling it again for the same kind does nothing.
    pub fn register<P: Recipe>(app: &mut App) {
        if !app.world().contains_resource::<Registrations>() {
            app.init_resource::<Registrations>()
                .add_systems(PreStartup, keep_kinds)
                .add_systems(First, keep_kinds);
        }
        app.init_resource::<AssetLibrary>();
        let registration = Registration {
            kind: P::KIND,
            add: add_kind::<P>,
        };
        let world = app.world_mut();
        let mut registrations = world.resource_mut::<Registrations>();
        if !registrations.0.iter().any(|r| r.kind == P::KIND) {
            registrations.0.push(registration);
        }
        world.resource_mut::<AssetLibrary>().keep(registration);
    }

    /// Remembers `registration` and adds its kind to the library.
    fn keep(&mut self, registration: Registration) {
        if !self
            .registrations
            .iter()
            .any(|r| r.kind == registration.kind)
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

/// Adds the registered kinds to an [`AssetLibrary`] that was inserted or
/// replaced since the last run and lacks them.
fn keep_kinds(registrations: Res<Registrations>, library: Option<ResMut<AssetLibrary>>) {
    let Some(mut library) = library else {
        return;
    };
    if !library.is_changed() {
        return;
    }
    let missing: Vec<Registration> = registrations
        .0
        .iter()
        .filter(|r| {
            !library.registrations.iter().any(|kept| kept.kind == r.kind)
                || !library.library.kinds().any(|kind| kind == r.kind)
        })
        .copied()
        .collect();
    for registration in missing {
        library.keep(registration);
    }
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
