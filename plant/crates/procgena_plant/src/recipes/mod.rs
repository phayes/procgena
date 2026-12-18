//! Named plant recipes. Cover recipes live in Ecotope files.
use std::borrow::Cow;

#[cfg(feature = "reflect")]
use bevy_reflect::Reflect;

use crate::look::PlantParams;

/// A named plant recipe, ready to add to a cover layer.
///
/// A plant recipe is a `.plant.yml` file, keyed by its file name without
/// the `.plant.yml` extension. The built-in plants, such as `fern`, are
/// files in procgena's assets folder (`assets/recipes/plant/`): read them,
/// and files of your own that name one as their `base`, through a
/// `procgena_core::library::Library`. [`PlantRecipe::from_yaml`] reads a
/// file that names no base. Mix a recipe's plant into a cover layer with
/// [`crate::CoverEntry::new`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Debug, PartialEq))]
pub struct PlantRecipe {
    /// The recipe's key, such as `"fern"`: its file's name without the
    /// extension.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"Fern"`.
    pub name: Cow<'static, str>,
    /// What the plant looks like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under, such as `"Ground cover"`, or `"File"` for
    /// a file that names none.
    pub group: Cow<'static, str>,
    /// The plant itself.
    pub plant: PlantParams,
}

#[cfg(test)]
mod tests;
