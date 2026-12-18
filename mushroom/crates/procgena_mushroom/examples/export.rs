//! Saves every recipe as OBJ and GLB files, each with its game-level mesh
//! and its lower mesh, in `target/procgena_mushroom_export/`.
//!
//! ```bash
//! cargo run -p procgena_mushroom --example export --features export-obj,export-gltf
//! ```

use std::fs;
use std::path::Path;

use procgena_core::library::{Library, assets_dir};
use procgena_mushroom::export::{gltf, obj};
use procgena_mushroom::{Mushroom, MushroomRecipe};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target/procgena_mushroom_export");
    fs::create_dir_all(&dir)?;

    // The built-in recipes, from the assets folder.
    let mut library = Library::new();
    library.register::<MushroomRecipe>();
    library.load_assets(&assets_dir())?;

    for entry in library.entries("mushroom") {
        let recipe = library.resolve::<MushroomRecipe>(&entry.key)?;
        let mushroom = Mushroom::from_recipe(&recipe)?;
        let meshes = mushroom.lod_meshes().map(|(_, mesh)| mesh);
        let name = &recipe.key;

        let files = obj::to_obj(&meshes, mushroom.options(), &format!("{name}.mtl"));
        fs::write(dir.join(format!("{name}.obj")), files.obj)?;
        fs::write(dir.join(format!("{name}.mtl")), files.mtl)?;
        fs::write(
            dir.join(format!("{name}.glb")),
            gltf::to_glb(&meshes, mushroom.options())?,
        )?;
        println!("{name}: {} levels", meshes.len());
    }
    println!("wrote {}", dir.display());
    Ok(())
}
