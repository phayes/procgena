//! The [`catalogue!`](crate::catalogue) macro.

/// Implements [`Recipe`](crate::recipe::Recipe) for a crate's recipe type.
///
/// The recipe type must be a struct with public fields `key`, `name`,
/// `description` and `group`, all `Cow<'static, str>`, plus one field
/// holding the options, named after the file kind.
///
/// The macro adds to it:
///
/// - `from_yaml(key, text)` and `to_yaml(&self, base)`, which call
///   [`read`](crate::recipe::read) and [`write`](fn@crate::recipe::write);
/// - the [`Recipe`](crate::recipe::Recipe) impl, whose `check` runs the given
///   check on options read from a file.
///
/// The kind's built-in recipes are the files a
/// [`Library`](crate::library::Library) reads from the assets folder.
/// `from_yaml` reads a file that gives its settings in full, and refuses
/// one that names a `base` with
/// [`RecipeFileError::BaseNeedsLibrary`](crate::recipe::RecipeFileError::BaseNeedsLibrary):
/// read such a file with [`Library::read`](crate::library::Library::read),
/// which finds the base.
///
/// A recipe type whose settings refer to recipes of other kinds by key
/// names how in `references: <expr>` before `check`, where the expression
/// is a [`References`](crate::library::References); see
/// [`Recipe::references`](crate::recipe::Recipe::references).
///
/// ```
/// use std::borrow::Cow;
///
/// #[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
/// pub struct MossOptions {
///     pub depth: f32,
/// }
///
/// #[derive(Debug)]
/// pub struct MossRecipe {
///     pub key: Cow<'static, str>,
///     pub name: Cow<'static, str>,
///     pub description: Cow<'static, str>,
///     pub group: Cow<'static, str>,
///     pub moss: MossOptions,
/// }
///
/// procgena_core::catalogue! {
///     MossRecipe { moss: MossOptions, check: |_options| Ok(()) }
/// }
///
/// let thick = MossRecipe::from_yaml("thick", "moss:\n  depth: 0.1\n").unwrap();
/// assert_eq!(thick.moss.depth, 0.1);
/// let based = MossRecipe::from_yaml("based", "base: thick\n").unwrap_err();
/// assert!(based.to_string().contains("Library::read"));
/// ```
#[macro_export]
macro_rules! catalogue {
    (
        $recipe:ident {
            $field:ident : $options:ty,
            $(inherit: [$($inherit:ident),* $(,)?],)?
            $(references: $references:expr,)?
            check: $check:expr $(,)?
        }
    ) => {
        impl $recipe {
            /// Reads a recipe from the text of a file; see
            /// [`procgena_core::recipe::read`]. `key` is usually the file
            /// name without its extension.
            ///
            /// # Errors
            ///
            /// Returns a [`procgena_core::recipe::RecipeFileError`] for text
            /// that isn't YAML, unknown keys or settings, a `base` (read a
            /// file with a `base` through a
            /// `procgena_core::library::Library` instead), and settings that
            /// fail the options' check.
            pub fn from_yaml(
                key: &str,
                text: &str,
            ) -> ::std::result::Result<Self, $crate::recipe::RecipeFileError> {
                $crate::recipe::read(key, text)
            }

            /// Writes the recipe as the text of a file holding only what
            /// differs from `base`, or from the default options when `base`
            /// is `None`; see [`procgena_core::recipe::write`].
            #[must_use]
            pub fn to_yaml(&self, base: ::std::option::Option<&Self>) -> ::std::string::String {
                $crate::recipe::write(self, base)
            }
        }

        impl $crate::recipe::Recipe for $recipe {
            type Options = $options;
            const KIND: &'static str = ::std::stringify!($field);

            fn key(&self) -> &str {
                &self.key
            }
            fn name(&self) -> &str {
                &self.name
            }
            fn description(&self) -> &str {
                &self.description
            }
            fn group(&self) -> &str {
                &self.group
            }
            fn options(&self) -> &$options {
                &self.$field
            }
            fn into_options(self) -> $options {
                self.$field
            }
            fn from_parts(
                meta: $crate::recipe::RecipeMeta,
                options: $options,
                base: ::std::option::Option<&'static Self>,
            ) -> Self {
                let _ = base;
                Self {
                    key: ::std::borrow::Cow::Owned(meta.key),
                    name: ::std::borrow::Cow::Owned(meta.name),
                    description: ::std::borrow::Cow::Owned(meta.description),
                    group: ::std::borrow::Cow::Owned(meta.group),
                    $field: options,
                    $($(
                        $inherit: ::std::default::Default::default(),
                    )*)?
                }
            }
            fn check(options: &$options) -> ::std::result::Result<(), ::std::string::String> {
                let check: fn(&$options) -> ::std::result::Result<(), ::std::string::String> = $check;
                check(options)
            }
            $(
                fn references() -> $crate::library::References {
                    $references
                }
            )?
        }
    };
}
