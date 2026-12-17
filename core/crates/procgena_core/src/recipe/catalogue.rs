//! The [`catalogue!`](crate::catalogue) macro.

/// Declares a crate's built-in recipes and implements
/// [`Recipe`](crate::recipe::Recipe) for its recipe type.
///
/// The recipe type must be a struct with public fields `key`, `name`,
/// `description` and `group`, all `Cow<'static, str>`, plus one field
/// holding the options, named after the file kind. The macro adds to it:
///
/// - one function per recipe, named by its key, such as
///   `StoneRecipe::boulder()`, returning the built-in recipe;
/// - `all()`, every recipe in the order listed; `named(key)`, a recipe by
///   its exact key; and `groups()`, the recipes grouped for a menu;
/// - `from_yaml(key, text)` and `to_yaml(&self, base)`, which call
///   [`read`](crate::recipe::read) and [`write`](fn@crate::recipe::write);
/// - the [`Recipe`](crate::recipe::Recipe) impl, whose `check` runs the given
///   check on options read from a file.
///
/// A recipe type may have more fields of its own besides the options, such
/// as a tree's suggested spacing in a layer. List them after the
/// description of each recipe (`spacing: 1.5`), and name them in
/// `inherit: [spacing]` before `check`. A recipe read from a file then
/// takes them from its `base`, or from their `Default` when it has none.
///
/// A recipe type whose settings refer to recipes of other kinds by key
/// names how in `references: <expr>` before `check`, where the expression
/// is a [`References`](crate::library::References); see
/// [`Recipe::references`](crate::recipe::Recipe::references).
///
/// Each recipe's options are built once, the first time any recipe is
/// used. Keys must be unique; listing one twice makes `named` find only
/// the first.
///
/// ```
/// use std::borrow::Cow;
///
/// #[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
/// pub struct RockOptions {
///     pub size: f32,
/// }
///
/// pub struct RockRecipe {
///     pub key: Cow<'static, str>,
///     pub name: Cow<'static, str>,
///     pub description: Cow<'static, str>,
///     pub group: Cow<'static, str>,
///     pub rock: RockOptions,
/// }
///
/// procgena_core::catalogue! {
///     RockRecipe { rock: RockOptions, check: |_options| Ok(()) }
///     "Large" {
///         boulder { name: "Boulder", description: "A big rock." }
///             => RockOptions { size: 2.5 };
///     }
///     "Small" {
///         pebble { name: "Pebble", description: "A small rock." }
///             => RockOptions { size: 0.15 };
///     }
/// }
///
/// assert_eq!(RockRecipe::pebble().rock.size, 0.15);
/// assert_eq!(RockRecipe::named("boulder").unwrap().name, "Boulder");
/// let mine = RockRecipe::from_yaml("mine", "base: boulder\nrock:\n  size: 3.0\n").unwrap();
/// assert_eq!(mine.rock.size, 3.0);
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
        $(
            $group:literal {
                $(
                    $key:ident {
                        name: $name:literal,
                        description: $description:literal
                        $(, $extra:ident: $extra_value:expr)* $(,)?
                    } => $value:expr;
                )*
            }
        )*
    ) => {
        impl $recipe {
            /// Every built-in recipe, in catalogue order: grouped, and in
            /// display order within each group.
            pub fn all() -> impl ::std::iter::Iterator<Item = &'static Self> {
                static CATALOGUE: ::std::sync::LazyLock<::std::vec::Vec<$recipe>> =
                    ::std::sync::LazyLock::new(|| {
                        ::std::vec![
                            $($(
                                $recipe {
                                    key: ::std::borrow::Cow::Borrowed(::std::stringify!($key)),
                                    name: ::std::borrow::Cow::Borrowed($name),
                                    description: ::std::borrow::Cow::Borrowed($description),
                                    group: ::std::borrow::Cow::Borrowed($group),
                                    $field: $value,
                                    $($extra: $extra_value,)*
                                },
                            )*)*
                        ]
                    });
                CATALOGUE.iter()
            }

            /// The built-in recipe with this exact key, such as the
            /// file-style key of one of this type's recipe functions.
            /// Returns `None` for an unknown key.
            #[must_use]
            pub fn named(key: &str) -> ::std::option::Option<&'static Self> {
                Self::all().find(|recipe| recipe.key == key)
            }

            /// The built-in recipes grouped for a menu: each group's name
            /// and its recipes, in catalogue order.
            #[must_use]
            pub fn groups() -> ::std::vec::Vec<(&'static str, ::std::vec::Vec<&'static Self>)> {
                $crate::recipe::groups::<Self>()
            }

            /// Reads a recipe from the text of a file; see
            /// [`procgena_core::recipe::read`]. `key` is usually the file
            /// name without its extension.
            ///
            /// # Errors
            ///
            /// Returns a [`procgena_core::recipe::RecipeFileError`] for text
            /// that isn't YAML, unknown keys or settings, an unknown `base`,
            /// and settings that fail the options' check.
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

            $($(
                #[doc = $description]
                #[must_use]
                pub fn $key() -> &'static Self {
                    Self::named(::std::stringify!($key))
                        .expect("every listed recipe is in the catalogue")
                }
            )*)*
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
                        $inherit: base
                            .map(|base| ::std::clone::Clone::clone(&base.$inherit))
                            .unwrap_or_default(),
                    )*)?
                }
            }
            fn all() -> impl ::std::iter::Iterator<Item = &'static Self> {
                $recipe::all()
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
