//! World recipes: `.world.yml` files of [`WorldOptions`].

use std::borrow::Cow;

use crate::options::WorldOptions;

/// A named World with tuned settings.
///
/// A recipe is a `.world.yml` file. The built-in ones are files in
/// procgena's assets folder (`assets/recipes/world/`): read them through a
/// `procgena_core::library::Library`. They are landscapes, which choose
/// their Biomes by weighted selection, and scale classes, from
/// Minecraft-like small worlds to real-life ones. The scale classes share
/// the default World's elevation, selector fields and Biome rules, and
/// differ in their [`scale`](WorldOptions::scale), region size and border
/// warp; `medium_small`, the Valheim-like class, is the default World.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldRecipe {
    /// The recipe's key, such as `"medium"`, or a loaded file's name.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"Medium"`.
    pub name: Cow<'static, str>,
    /// What the World is like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under, such as `"Scale classes"`, or
    /// `"File"` for a loaded file.
    pub group: Cow<'static, str>,
    /// The World's settings.
    pub world: WorldOptions,
}

procgena_core::recipe_type! {
    WorldRecipe {
        world: WorldOptions,
        check: |options| options.validate().map_err(|error| error.to_string()),
    }
}
