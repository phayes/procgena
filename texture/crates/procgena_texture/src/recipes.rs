use crate::TextureOptions;
use procgena_core::library::{BUILTIN, Layer, Library, Reference};
use procgena_core::recipe::Recipe;
use std::borrow::Cow;
use std::sync::Arc;

/// Named surface recipe for the shared recipe library.
///
/// A texture recipe is a `.texture.yml` file. The built-in ones are files in
/// procgena's assets folder (`assets/recipes/texture/`): read them through a
/// [`Library`], which also finds the `base` a file of your own names.
#[derive(Clone, Debug, PartialEq)]
pub struct TextureRecipe {
    pub key: Cow<'static, str>,
    pub name: Cow<'static, str>,
    pub description: Cow<'static, str>,
    pub group: Cow<'static, str>,
    pub texture: TextureOptions,
}

impl TextureRecipe {
    /// The built-in texture in `library` that stands for the published set
    /// `id` of a download manifest, such as `Bark001`, if there is one.
    #[must_use]
    pub fn for_source(library: &Library, id: &str) -> Option<Arc<Self>> {
        let entry = library.entries(Self::KIND).into_iter().find(|entry| {
            entry.layer == Layer::BuiltIn
                && procgena_core::texture::surface_source_id(&entry.key) == id
        })?;
        library
            .resolve(&Reference::qualified(BUILTIN, &entry.key))
            .ok()
    }
}

procgena_core::recipe_type! {
    TextureRecipe {
        texture: TextureOptions,
        check: |options| options.validate(),
    }
}
