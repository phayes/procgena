//! The built-in recipe files in the assets folder are the recipes in code.

use procgena_core::library::{BUILTIN, Layer, Library, Reference, assets_dir};
use procgena_core::recipe::Recipe;
use procgena_texture::TextureRecipe;

/// A library of textures that reads the assets folder. It fails on any
/// problem.
fn library() -> Library {
    let mut library = Library::new();
    library.register::<TextureRecipe>();
    library.load_assets(&assets_dir()).unwrap();
    assert!(library.problems().is_empty(), "{:?}", library.problems());
    library
}

/// The keys of `P`'s built-in recipes in `library`, sorted.
fn file_keys<P: Recipe>(library: &Library) -> Vec<String> {
    let mut keys: Vec<String> = library
        .entries(P::KIND)
        .into_iter()
        .filter(|entry| entry.layer == Layer::BuiltIn)
        .map(|entry| entry.key)
        .collect();
    keys.sort();
    keys
}

/// The keys of the files in the assets folder's `P` folder, sorted.
fn folder_keys<P: Recipe>() -> Vec<String> {
    let suffix = format!(".{}.yml", P::KIND);
    let mut keys: Vec<String> = std::fs::read_dir(assets_dir().join("recipes").join(P::KIND))
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .filter_map(|name| name.strip_suffix(&suffix).map(str::to_owned))
        .collect();
    keys.sort();
    keys
}

/// The keys of `P`'s recipes in code, sorted.
fn code_keys<P: Recipe>() -> Vec<String> {
    let mut keys: Vec<String> = P::all().map(|recipe| recipe.key().to_owned()).collect();
    keys.sort();
    keys
}

#[test]
fn every_texture_file_is_its_recipe_in_code() {
    let library = library();
    assert_eq!(folder_keys::<TextureRecipe>(), code_keys::<TextureRecipe>());
    assert_eq!(
        file_keys::<TextureRecipe>(&library),
        code_keys::<TextureRecipe>()
    );
    for code in TextureRecipe::all() {
        let file = library
            .resolve::<TextureRecipe>(&Reference::qualified(BUILTIN, &code.key))
            .unwrap();
        assert_eq!(*file, *code, "{}", code.key);
        assert_eq!(
            file.texture.reference(),
            code.texture.reference(),
            "{}",
            code.key
        );
    }
}

#[test]
fn the_russet_leaf_pile_is_the_litter_under_another_name() {
    let library = library();
    let pile = library
        .resolve::<TextureRecipe>("russet_leaf_pile")
        .unwrap();
    let litter = library
        .resolve::<TextureRecipe>("russet_leaf_litter")
        .unwrap();
    assert_eq!(pile.texture, litter.texture);
    assert_eq!(pile.name, "Russet Leaf Pile");
}
