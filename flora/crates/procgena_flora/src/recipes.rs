use crate::FloraOptions;
use std::borrow::Cow;

/// Named TreeGen recipe for the shared recipe library.
///
/// A flora recipe is a `.flora.yml` file. The built-in ones are files in
/// procgena's assets folder (`assets/recipes/flora/`), one or more for each
/// species profile: read them through a `procgena_core::library::Library`,
/// which also finds the `base` a file of your own names.
#[derive(Clone, Debug, PartialEq)]
pub struct FloraRecipe {
    pub key: Cow<'static, str>,
    pub name: Cow<'static, str>,
    pub description: Cow<'static, str>,
    pub group: Cow<'static, str>,
    pub flora: FloraOptions,
}

procgena_core::recipe_type! {
    FloraRecipe {
        flora: FloraOptions,
        check: |options| options.validate(),
    }
}
