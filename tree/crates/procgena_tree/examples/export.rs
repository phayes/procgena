//! Export every built-in tree recipe as OBJ and GLB files for other 3D tools.
//!
//! ```text
//! cargo run -p procgena_tree --example export --features export-obj,export-gltf -- [OUT_DIR] [TEXTURE_DIR]
//! ```
//!
//! Files are saved in `OUT_DIR`, which defaults to `target/procgena_tree_export` in
//! this workspace. Each recipe produces:
//!
//! - `<recipe>.obj` and `<recipe>.mtl`: the game-level model and its material
//!   description. Available texture images are copied to `OUT_DIR/textures/`.
//!   Keep these files together when moving or sharing the export.
//! - `<recipe>.glb`: one file with the game-level mesh and the coarser lower
//!   mesh for farther viewing, available texture images and a rig of up to 64 joints for
//!   animating bark and leaves. Animation
//!   clips are not included, and fruit and flowers do not move with the joints.
//!
//! `TEXTURE_DIR` is optional and defaults to `assets/textures/images` in this
//! workspace. It must contain the paths given by [`TextureRef::image_path`];
//! this example uses 1k bark images. Populate it with `uv run --project tools textures images tree`
//! or download the images listed in its `images_manifest.json`. Missing images
//! are omitted, leaving the material colours or surface settings in use.
//!
//! Some viewers display both GLB meshes together. Select one version,
//! or configure the receiving tool to switch versions with viewing distance.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use procgena_core::library::{Library, assets_dir};
use procgena_tree::export::TextureRef;
use procgena_tree::export::gltf::{EmbeddedImage, GltfOptions, GltfTextures, ImageFormat, to_glb};
use procgena_tree::export::obj::{ObjOptions, to_obj};
use procgena_tree::procgena_fruit::{FlowerRecipe, FruitRecipe};
use procgena_tree::{RigOptions, TextureSize, Tree, TreeRecipe};

fn main() -> Result<(), Box<dyn Error>> {
    // Use command-line folders when supplied, otherwise the workspace defaults.
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let mut args = std::env::args().skip(1);
    let out_dir = args.next().map_or_else(
        || workspace.join("target/procgena_tree_export"),
        PathBuf::from,
    );
    let texture_dir = args
        .next()
        .map(PathBuf::from)
        .or_else(|| Some(workspace.join("assets/textures/images")))
        .filter(|dir| dir.is_dir());
    fs::create_dir_all(&out_dir)?;
    match &texture_dir {
        Some(dir) => println!("textures from {}", dir.display()),
        None => println!("no texture folder found; exporting colours only"),
    }

    // Resolve the requested texture kind and role to an existing image file.
    let texture_path = |t: TextureRef<'_>| -> Option<PathBuf> {
        let path = texture_dir
            .as_ref()?
            .join(t.image_path(TextureSize::Size1k));
        path.is_file().then_some(path)
    };
    // Copy images beside the export so relative material paths remain usable
    // when the output folder is moved.
    let obj_path = |t: TextureRef<'_>| {
        let source = texture_path(t)?;
        let name = source.file_name()?.to_str()?.to_owned();
        let copy = out_dir.join("textures").join(&name);
        if !copy.is_file() {
            fs::create_dir_all(copy.parent()?).ok()?;
            fs::copy(&source, &copy).ok()?;
        }
        Some(format!("textures/{name}"))
    };
    let embed = |t: TextureRef<'_>| {
        let path = texture_path(t)?;
        let format = match path.extension()?.to_str()? {
            "png" => ImageFormat::Png,
            _ => ImageFormat::Jpeg,
        };
        Some(EmbeddedImage {
            bytes: fs::read(path).ok()?,
            format,
        })
    };

    // The built-in trees, with the fruit and flowers they name.
    let mut library = Library::new();
    library
        .register::<TreeRecipe>()
        .register::<FruitRecipe>()
        .register::<FlowerRecipe>();
    library.load_assets(&assets_dir())?;

    for entry in library.entries("tree") {
        let recipe = library.resolve::<TreeRecipe>(&entry.key)?;
        let tree = Tree::from_recipe(&recipe)?;
        let stem = &recipe.key;

        // Save full-detail geometry with relative paths to the copied images.
        let mtl_name = format!("{stem}.mtl");
        let obj = to_obj(
            tree.mesh(),
            tree.options(),
            &ObjOptions {
                material_library: &mtl_name,
                textures: Some(&obj_path),
                ..ObjOptions::default()
            },
        );
        fs::write(out_dir.join(format!("{stem}.obj")), obj.obj)?;
        fs::write(out_dir.join(&mtl_name), obj.mtl)?;

        // Include the game-level and lower meshes, shared joints, and available
        // image bytes in GLB.
        let rig = tree.rig(&RigOptions::default())?;
        let meshes = [tree.mesh().clone(), tree.lower_mesh()];
        let glb = to_glb(
            &meshes,
            tree.options(),
            &GltfOptions {
                rig: Some(&rig),
                textures: GltfTextures::Embed(&embed),
                ..GltfOptions::default()
            },
        )?;
        fs::write(out_dir.join(format!("{stem}.glb")), &glb)?;

        println!(
            "{:14} {:>7} triangles, {:>2} joints, {:>5.1} MB glb",
            recipe.name,
            tree.triangle_count(),
            rig.joint_count(),
            glb.len() as f64 / 1e6
        );
    }
    println!("wrote {}", out_dir.display());
    Ok(())
}
