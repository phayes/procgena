//! Links Studio's preview shaders from WESL into one WGSL file per shader
//! module in `OUT_DIR`, which `src/preview` includes.

use std::{env, fs, path::PathBuf};
use wesl::{
    Compiler,
    resolver::{FileResolver, Router, StandardResolver},
};

mod atlas_size {
    include!("src/preview/atlas_size.rs");
}

/// Studio's own shaders: `package::` paths start here.
const SHADERS: &str = "src/preview/shaders";
/// The impostor baker's shaders, such as the atlas layout, imported as
/// `package::impostor`.
const IMPOSTOR: &str = "../impostor/crates/procgena_impostor/src/shaders";

fn main() {
    println!("cargo:rerun-if-changed={SHADERS}");
    println!("cargo:rerun-if-changed={IMPOSTOR}");
    println!("cargo:rerun-if-changed=src/preview/atlas_size.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());

    // Each module becomes its own wgpu shader module, with one feature on or
    // none. A Biome's ground binds the terrain buffers in group 1, the Terrain
    // view in group 0. Voxels draw faster on GPUs with early depth tests. Pictures
    // are developed from one sample per pixel or from four.
    for (module, feature) in [
        ("stage", None),
        ("impostors", None),
        ("solids", None),
        ("biome", Some("biome")),
        ("downsample", None),
        ("terrain", None),
        ("average", None),
        ("occlusion", None),
        ("occlusion", Some("multisampled")),
        ("develop", None),
        ("develop", Some("multisampled")),
        ("lodlets::lit", None),
        ("lodlets::meshlets", None),
        ("lodlets::voxels", None),
        ("lodlets::voxels", Some("early_depth")),
        ("lodlets::far", None),
        ("lodlets::shadows", None),
    ] {
        let mut local = StandardResolver::new(SHADERS);
        // LODlets' packages include Pecania's, at the version LODlets needs.
        if module.starts_with("lodlets::") {
            for package in lodlets_wesl::shader_packages() {
                local.add_package(package);
            }
        } else {
            for package in pecania::shader_packages() {
                local.add_package(package);
            }
        }
        local.add_constant("FRAMES", atlas_size::FRAMES);
        local.add_constant("VIEW_TEXELS", f64::from(atlas_size::VIEW));
        let mut router = Router::new();
        router.mount_resolver(
            "package::impostor".parse().unwrap(),
            FileResolver::new(IMPOSTOR),
        );
        router.mount_fallback_resolver(local);
        let mut compiler = Compiler::default().with_resolver(router);
        for name in ["biome", "early_depth", "multisampled"] {
            compiler.options.features.set(name, feature == Some(name));
        }
        let wgsl = compiler
            .compile_module(&format!("package::{module}").parse().unwrap())
            .unwrap_or_else(|e| panic!("linking {module}\n{e}"));
        let mut file = module.replace("::", "_");
        if let Some(name @ ("early_depth" | "multisampled")) = feature {
            file += &format!("_{name}");
        }
        fs::write(out.join(file + ".wgsl"), wgsl.to_string()).unwrap();
    }
}
