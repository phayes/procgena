//! Links Studio's preview shaders from WESL into one WGSL file per shader
//! module in `OUT_DIR`, which `src/preview` includes.

use std::{env, fs, path::PathBuf};
use wesl::{
    Compiler,
    resolver::{FileResolver, Router, StandardResolver, VirtualResolver},
};

mod atlas_size {
    include!("src/preview/atlas_size.rs");
}

/// Studio's own shaders: `package::` paths start here.
const SHADERS: &str = "src/preview/shaders";
/// The impostor baker's shaders, such as the atlas layout, imported as
/// `package::impostor`.
const IMPOSTOR: &str = "../impostor/crates/procgena_impostor/src/shaders";

// Link the original Voxlets implementation. Studio supplies its own mesh
// sampling, projection and render targets around the shared field ABI.
const VOXLETS: &str = "../../bevy_voxlets/crates/voxlets_shaders/src";
mod voxels {
    include!("src/preview/voxel_size.rs");
}

fn main() {
    println!("cargo:rerun-if-changed={VOXLETS}");
    println!("cargo:rerun-if-changed=src/preview/voxel_size.rs");
    println!("cargo:rerun-if-changed={SHADERS}");
    println!("cargo:rerun-if-changed={IMPOSTOR}");
    println!("cargo:rerun-if-changed=src/preview/atlas_size.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());

    // Each module becomes its own wgpu shader module. A Biome's ground binds
    // the terrain buffers in group 1, the Terrain view in group 0.
    for (module, biome) in [
        ("stage", false),
        ("vox_bake", false),
        ("vox_pack", false),
        ("vox_draw", false),
        ("impostors", false),
        ("solids", false),
        ("biome", true),
        ("downsample", false),
        ("terrain", false),
    ] {
        let mut local = StandardResolver::new(SHADERS);
        for package in pecania::shader_packages() {
            local.add_package(package);
        }
        local.add_constant("FRAMES", atlas_size::FRAMES);
        local.add_constant("VIEW_TEXELS", f64::from(atlas_size::VIEW));
        let mut router = Router::new();
        router.mount_resolver(
            "package::impostor".parse().unwrap(),
            FileResolver::new(IMPOSTOR),
        );
        if module.starts_with("vox_") {
            local.add_constant("SIDE", voxels::SIDE);
            local.add_constant("STRATA", voxels::STRATA);
            // Preserve package-relative imports between the Voxlets modules.
            for name in ["bake", "render", "scene", "fade", "tiles"] {
                let mut resolver = VirtualResolver::new();
                let src = fs::read_to_string(format!("{VOXLETS}/{name}.wesl")).unwrap();
                resolver.add_module("package".parse().unwrap(), src.into());
                router.mount_resolver(format!("package::{name}").parse().unwrap(), resolver);
            }
        }
        router.mount_fallback_resolver(local);
        let mut compiler = Compiler::default().with_resolver(router);
        compiler.options.features.set("biome", biome);
        compiler
            .options
            .features
            .set("vox_draw", module == "vox_draw");
        for flag in [
            "counts",
            "parent",
            "table",
            "cuts",
            "hierarchy",
            "ray",
            "index",
        ] {
            compiler
                .options
                .features
                .set(format!("voxlet_{flag}"), false);
        }
        let wgsl = compiler
            .compile_module(&format!("package::{module}").parse().unwrap())
            .unwrap_or_else(|e| panic!("linking {module}\n{e}"));
        fs::write(out.join(format!("{module}.wgsl")), wgsl.to_string()).unwrap();
    }
}
