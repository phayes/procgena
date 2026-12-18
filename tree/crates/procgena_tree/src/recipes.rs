//! Ready-made tree settings covering several species and sizes: the recipes
//! from ez-tree, plus trees that grow fruit or flowers.
//!
//! [`TreeRecipe::all`] lists the built-in recipes in menu order, and
//! [`TreeRecipe::named`] looks one up by its key. Each built-in recipe is a
//! `.tree.yml` file in the crate's `recipes` folder, embedded in the crate; a
//! file of your own loads with [`TreeRecipe::from_yaml`].

use std::borrow::Cow;

use crate::options::TreeOptions;

/// A named, ready-made tree.
///
/// Every built-in recipe has a function of its own, such as
/// [`TreeRecipe::oak_small`]. Clone its [`tree`](Self::tree) options to
/// customise them.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeRecipe {
    /// The recipe's key, such as `"oak_small"`, or a loaded file's name.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"Oak Small"`.
    pub name: Cow<'static, str>,
    /// What the tree looks like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under, such as `"Oak"`, or `"File"` for a
    /// loaded file.
    pub group: Cow<'static, str>,
    /// The tree's settings.
    pub tree: TreeOptions,
}

/// The options of an embedded recipe file, which names no `base`, with the
/// fruit and flower recipes it names read from the built-in assets folder.
///
/// # Panics
///
/// Panics if the assets folder or the file can't be read; a test checks
/// every embedded file.
fn embedded(key: &str, text: &str) -> TreeOptions {
    use procgena_core::library::{Library, assets_dir};
    use procgena_fruit::{FlowerRecipe, FruitRecipe};

    static LIBRARY: std::sync::LazyLock<Library> = std::sync::LazyLock::new(|| {
        let mut library = Library::new();
        library
            .register::<FruitRecipe>()
            .register::<FlowerRecipe>()
            .register::<TreeRecipe>();
        library
            .load_assets(&assets_dir())
            .expect("the assets folder reads");
        library
    });
    LIBRARY
        .read::<TreeRecipe>(key, text)
        .unwrap_or_else(|error| panic!("built-in recipe {key} is not a valid tree file: {error}"))
        .tree
}

/// Declares the catalogue from the embedded files in `recipes/`.
macro_rules! tree_file {
    ($key:ident) => {
        embedded(
            stringify!($key),
            include_str!(concat!("../recipes/", stringify!($key), ".tree.yml")),
        )
    };
}

procgena_core::catalogue! {
    TreeRecipe {
        tree: TreeOptions,
        references: procgena_core::library::References {
            slots: crate::attached::fruit_slots,
        },
        check: |options| options.validate().map_err(|error| error.to_string()),
    }
    "Ash" {
        ash_small {
            name: "Ash Small",
            description: "A young ash with a light, open crown.",
        } => tree_file!(ash_small);
        ash_medium {
            name: "Ash Medium",
            description: "A medium ash with a rounded crown.",
        } => tree_file!(ash_medium);
        ash_large {
            name: "Ash Large",
            description: "A tall, mature ash with a broad crown.",
        } => tree_file!(ash_large);
    }
    "Aspen" {
        aspen_small {
            name: "Aspen Small",
            description: "A young aspen sapling.",
        } => tree_file!(aspen_small);
        aspen_medium {
            name: "Aspen Medium",
            description: "A slender aspen with a narrow crown.",
        } => tree_file!(aspen_medium);
        aspen_large {
            name: "Aspen Large",
            description: "A tall aspen with a narrow crown.",
        } => tree_file!(aspen_large);
    }
    "Bushes" {
        bush_1 {
            name: "Bush 1",
            description: "A low, rounded bush.",
        } => tree_file!(bush_1);
        bush_2 {
            name: "Bush 2",
            description: "A dense, compact bush.",
        } => tree_file!(bush_2);
        bush_3 {
            name: "Bush 3",
            description: "A loose, spreading bush.",
        } => tree_file!(bush_3);
    }
    "Oak" {
        oak_small {
            name: "Oak Small",
            description: "A young oak with a rounded crown.",
        } => tree_file!(oak_small);
        oak_medium {
            name: "Oak Medium",
            description: "A medium oak with spreading branches.",
        } => tree_file!(oak_medium);
        oak_large {
            name: "Oak Large",
            description: "A broad, mature oak with a wide crown.",
        } => tree_file!(oak_large);
    }
    "Pine" {
        pine_small {
            name: "Pine Small",
            description: "A young pine sapling.",
        } => tree_file!(pine_small);
        pine_medium {
            name: "Pine Medium",
            description: "A medium pine with a conical crown.",
        } => tree_file!(pine_medium);
        pine_large {
            name: "Pine Large",
            description: "A tall pine with a conical crown.",
        } => tree_file!(pine_large);
    }
    "Garden" {
        trellis {
            name: "Trellis",
            description: "A broadleaf tree configured to grow along a grid of guide wires. It \
                suits a garden.",
        } => tree_file!(trellis);
    }
    "Maple" {
        big_leaf_maple_medium {
            name: "Big Leaf Maple Medium",
            description: "A single-trunked bigleaf maple of moderate height with a broad \
                crown of large autumn-coloured leaves.",
        } => tree_file!(big_leaf_maple_medium);
        big_leaf_maple_large {
            name: "Big Leaf Maple Large",
            description: "A tall, many-stemmed bigleaf maple with a broad crown of large \
                autumn-coloured leaves.",
        } => tree_file!(big_leaf_maple_large);
    }
    "Fruit and Blossom" {
        apple {
            name: "Apple",
            description: "A short, spreading apple tree hung with ripe apples.",
        } => tree_file!(apple);
        flowering_dogwood {
            name: "Flowering Dogwood",
            description: "A low-forking flowering dogwood in full bloom, covered in white, \
                four-bracted flowers that face the sky.",
        } => tree_file!(flowering_dogwood);
        spring_pussy_willow {
            name: "Spring Pussy Willow",
            description: "A many-stemmed pussy willow shrub in early spring: bare upright \
                stems studded with fuzzy, upward-pointing catkins.",
        } => tree_file!(spring_pussy_willow);
    }
    "Winter" {
        winter_thicket {
            name: "Winter Thicket",
            description: "A dense, many-stemmed willow thicket in winter: bare upright stems \
                with no leaves, fruit or flowers.",
        } => tree_file!(winter_thicket);
    }
    "Conifer" {
        cedar {
            name: "Cedar",
            description: "A tall, narrow cedar with a single straight trunk and layered \
                branches carrying flat, horizontal sprays of green foliage.",
        } => tree_file!(cedar);
    }
}

impl TreeRecipe {
    /// The 13 recipes whose settings match ez-tree's own recipes, in ez-tree
    /// display order. They grow no fruit or flowers. Their shapes differ from
    /// ez-tree's, since this crate draws its own random numbers.
    pub fn ez_tree() -> impl Iterator<Item = &'static Self> {
        const KEYS: [&str; 13] = [
            "ash_small",
            "ash_medium",
            "ash_large",
            "aspen_small",
            "aspen_medium",
            "aspen_large",
            "bush_1",
            "bush_2",
            "bush_3",
            "pine_small",
            "pine_medium",
            "pine_large",
            "trellis",
        ];
        KEYS.into_iter()
            .map(|key| Self::named(key).expect("every ez-tree recipe is in the catalogue"))
    }
}
