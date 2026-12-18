//! Ready-made fruit clusters and flower clusters.
//!
//! [`FruitRecipe::all`] and [`FlowerRecipe::all`] list the built-in recipes
//! in menu order, and `named` looks one up by its key. Each built-in
//! recipe is a file in the crate's `recipes` folder, embedded in the crate:
//! a `.fruit.yml` file for fruit, a `.flower.yml` file for flowers. A file
//! of your own loads with [`FruitRecipe::from_yaml`] or
//! [`FlowerRecipe::from_yaml`].

use std::borrow::Cow;

use crate::options::FruitOptions;

/// A named, ready-made cluster of fruit, such as apples or catkins.
///
/// Every built-in recipe has a function of its own, such as
/// [`FruitRecipe::apple`]. Clone its [`fruit`](Self::fruit) options to
/// change them. Its items are always fruit, never flowers.
#[derive(Debug, Clone, PartialEq)]
pub struct FruitRecipe {
    /// The recipe's key, such as `"apple"`, or a loaded file's name.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"Apple"`.
    pub name: Cow<'static, str>,
    /// What the cluster looks like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under: `"Fruit"` for a built-in recipe, or
    /// `"File"` for a loaded file.
    pub group: Cow<'static, str>,
    /// The cluster's settings. They are always valid for a built-in recipe.
    pub fruit: FruitOptions,
}

/// A named, ready-made cluster of flowers, such as a dogwood bloom.
///
/// Every built-in recipe has a function of its own, such as
/// [`FlowerRecipe::dogwood_bloom`]. Clone its [`flower`](Self::flower)
/// options to change them. Its items are always flowers, never fruit.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowerRecipe {
    /// The recipe's key, such as `"dogwood_bloom"`, or a loaded file's name.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"Dogwood Bloom"`.
    pub name: Cow<'static, str>,
    /// What the cluster looks like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under: `"Flowers"` for a built-in recipe, or
    /// `"File"` for a loaded file.
    pub group: Cow<'static, str>,
    /// The cluster's settings. They are always valid for a built-in recipe.
    pub flower: FruitOptions,
}

/// The options of an embedded `.fruit.yml` file, which names no `base`.
///
/// # Panics
///
/// Panics if the file can't be read; a test checks every embedded file.
fn embedded_fruit(key: &str, text: &str) -> FruitOptions {
    procgena_core::recipe::read::<FruitRecipe>(key, text)
        .unwrap_or_else(|error| panic!("built-in recipe {key} is not a valid fruit file: {error}"))
        .fruit
}

/// The options of an embedded `.flower.yml` file, which names no `base`.
///
/// # Panics
///
/// Panics if the file can't be read; a test checks every embedded file.
fn embedded_flower(key: &str, text: &str) -> FruitOptions {
    procgena_core::recipe::read::<FlowerRecipe>(key, text)
        .unwrap_or_else(|error| panic!("built-in recipe {key} is not a valid flower file: {error}"))
        .flower
}

/// Reads the embedded file of fruit recipe `$key` from `recipes/`.
macro_rules! fruit_file {
    ($key:ident) => {
        embedded_fruit(
            stringify!($key),
            include_str!(concat!("../recipes/", stringify!($key), ".fruit.yml")),
        )
    };
}

/// Reads the embedded file of flower recipe `$key` from `recipes/`.
macro_rules! flower_file {
    ($key:ident) => {
        embedded_flower(
            stringify!($key),
            include_str!(concat!("../recipes/", stringify!($key), ".flower.yml")),
        )
    };
}

/// Checks that `options` are valid, and that their items are fruit when
/// `fruit` is true and flowers when it is false.
fn check_items(options: &FruitOptions, fruit: bool) -> Result<(), String> {
    options.validate().map_err(|error| error.to_string())?;
    match (options.item.is_fruit(), fruit) {
        (true, false) => Err("a flower recipe's items must be flowers, not fruit".into()),
        (false, true) => Err("a fruit recipe's items must be fruit, not flowers".into()),
        _ => Ok(()),
    }
}

procgena_core::catalogue! {
    FruitRecipe {
        fruit: FruitOptions,
        check: |options| check_items(options, true),
    }
    "Fruit" {
        apple {
            name: "Apple",
            description: "A ripe apple hanging straight from the branch, flushed red on its \
                sunny side.",
        } => fruit_file!(apple);
        pussy_willow_catkin {
            name: "Pussy Willow Catkin",
            description: "A small upright spray of three fuzzy, silver-grey pussy willow \
                catkins.",
        } => fruit_file!(pussy_willow_catkin);
    }
}

procgena_core::catalogue! {
    FlowerRecipe {
        flower: FruitOptions,
        check: |options| check_items(options, false),
    }
    "Flowers" {
        dogwood_bloom {
            name: "Dogwood Bloom",
            description: "A flowering dogwood bloom of four broad, notched white bracts \
                around a green-gold centre.",
        } => flower_file!(dogwood_bloom);
    }
}

impl FruitRecipe {
    /// The key of the built-in recipe whose options equal `options`, if any.
    pub fn key_of(options: &FruitOptions) -> Option<&'static str> {
        Self::all()
            .find(|recipe| &recipe.fruit == options)
            .map(|recipe| recipe.key.as_ref())
    }
}

impl FlowerRecipe {
    /// The key of the built-in recipe whose options equal `options`, if any.
    pub fn key_of(options: &FruitOptions) -> Option<&'static str> {
        Self::all()
            .find(|recipe| &recipe.flower == options)
            .map(|recipe| recipe.key.as_ref())
    }
}

/// Every built-in fruit recipe, then every built-in flower recipe, as its
/// key and settings. Keys are unique across both.
pub fn cluster_recipes() -> impl Iterator<Item = (&'static str, &'static FruitOptions)> {
    let fruit = FruitRecipe::all().map(|recipe| (recipe.key.as_ref(), &recipe.fruit));
    let flowers = FlowerRecipe::all().map(|recipe| (recipe.key.as_ref(), &recipe.flower));
    fruit.chain(flowers)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use procgena_core::library::{Library, assets_dir};
    use procgena_core::recipe::Recipe;

    use super::*;

    /// A library of the fruit and flower kinds with the built-in recipes of
    /// the assets folder.
    fn library() -> Library {
        let mut library = Library::new();
        library.register::<FruitRecipe>().register::<FlowerRecipe>();
        library.load_assets(&assets_dir()).unwrap();
        library
    }

    /// Every built-in recipe of kind `P` in `library`.
    fn built_in<P: Recipe>(library: &Library) -> Vec<Arc<P>> {
        library
            .entries(P::KIND)
            .into_iter()
            .map(|entry| library.resolve::<P>(&entry.key).unwrap())
            .collect()
    }

    #[test]
    fn every_built_in_recipe_is_valid() {
        let library = library();
        for recipe in built_in::<FruitRecipe>(&library) {
            check_items(&recipe.fruit, true).unwrap_or_else(|e| panic!("{}: {e}", recipe.key));
        }
        for recipe in built_in::<FlowerRecipe>(&library) {
            check_items(&recipe.flower, false).unwrap_or_else(|e| panic!("{}: {e}", recipe.key));
        }
    }

    #[test]
    fn recipes_round_trip_through_their_files() {
        let library = library();
        let apple = library.resolve::<FruitRecipe>("apple").unwrap();
        for recipe in built_in::<FruitRecipe>(&library) {
            let text = recipe.to_yaml(None);
            let read = FruitRecipe::from_yaml(&recipe.key, &text).unwrap();
            assert_eq!(read.fruit, recipe.fruit, "{}", recipe.key);
            let text = recipe.to_yaml(Some(&apple));
            let read = library.read::<FruitRecipe>(&recipe.key, &text).unwrap();
            assert_eq!(read.fruit, recipe.fruit, "{} over apple", recipe.key);
        }
        for recipe in built_in::<FlowerRecipe>(&library) {
            let text = recipe.to_yaml(None);
            let read = FlowerRecipe::from_yaml(&recipe.key, &text).unwrap();
            assert_eq!(read.flower, recipe.flower, "{}", recipe.key);
        }
    }

    #[test]
    fn fruit_and_flowers_are_separate_kinds() {
        let library = library();
        let keys = |kind| {
            library
                .entries(kind)
                .into_iter()
                .map(|entry| entry.key)
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(FruitRecipe::KIND), ["apple", "pussy_willow_catkin"]);
        assert_eq!(keys(FlowerRecipe::KIND), ["dogwood_bloom"]);
    }

    #[test]
    fn key_of_finds_a_built_in_recipe_by_its_settings() {
        assert_eq!(
            FruitRecipe::key_of(&FruitRecipe::apple().fruit),
            Some("apple")
        );
        assert_eq!(
            FlowerRecipe::key_of(&FlowerRecipe::dogwood_bloom().flower),
            Some("dogwood_bloom")
        );
        assert_eq!(
            FruitRecipe::key_of(&FlowerRecipe::dogwood_bloom().flower),
            None
        );
        let keys: Vec<_> = cluster_recipes().map(|(key, _)| key).collect();
        assert_eq!(keys, ["apple", "pussy_willow_catkin", "dogwood_bloom"]);
    }

    #[test]
    fn each_file_type_refuses_the_other_kind_of_item() {
        let library = library();
        let flower_as_fruit = library
            .resolve::<FlowerRecipe>("dogwood_bloom")
            .unwrap()
            .to_yaml(None)
            .replace("\nflower:", "\nfruit:");
        let error = FruitRecipe::from_yaml("bloom", &flower_as_fruit).unwrap_err();
        assert!(error.to_string().contains("must be fruit"), "{error}");

        let fruit_as_flower = library
            .resolve::<FruitRecipe>("apple")
            .unwrap()
            .to_yaml(None)
            .replace("\nfruit:", "\nflower:");
        let error = FlowerRecipe::from_yaml("apple", &fruit_as_flower).unwrap_err();
        assert!(error.to_string().contains("must be flowers"), "{error}");
    }
}
