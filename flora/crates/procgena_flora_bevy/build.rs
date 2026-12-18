//! Links the crate's WESL shaders into one WGSL file per entry module in
//! `OUT_DIR`, which the crate includes.

use std::{env, fs, path::PathBuf};
use wesl::{
    Compiler,
    resolver::{FileResolver, Router, StandardResolver},
};

mod shader_constants {
    include!("src/shader_constants.rs");
}

/// The crate's shaders: `package::` paths start here.
const SHADERS: &str = "src/shaders";
/// The impostor baker's shaders, imported as `package::impostor`.
const IMPOSTOR: &str = "../../../impostor/crates/procgena_impostor_bake/src/shaders";

fn main() {
    println!("cargo:rerun-if-changed={SHADERS}");
    println!("cargo:rerun-if-changed={IMPOSTOR}");
    println!("cargo:rerun-if-changed=src/shader_constants.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());

    // Every module sees the same constants as the Rust code, nibe's shader
    // packages and the impostor baker's modules.
    let mut local = StandardResolver::new(SHADERS);
    for package in pecania::shader_packages() {
        local.add_package(package);
    }
    for (name, value) in [
        ("WORKGROUP", shader_constants::WORKGROUP),
        ("DRAW_WORDS", shader_constants::DRAW_WORDS),
        ("LIVE_COUNT", shader_constants::LIVE_COUNT),
        ("DOUBLE_SIDED", shader_constants::DOUBLE_SIDED),
        ("NORMAL_MAP", shader_constants::NORMAL_MAP),
        ("TWO_COMPONENT", shader_constants::TWO_COMPONENT),
        ("ORM_MAP", shader_constants::ORM_MAP),
    ] {
        local.add_constant(name, value);
    }
    let mut router = Router::new();
    router.mount_resolver(
        "package::impostor".parse().unwrap(),
        FileResolver::new(IMPOSTOR),
    );
    router.mount_fallback_resolver(local);
    let compiler = Compiler::default().with_resolver(router);

    // Each entry module becomes its own wgpu shader module.
    for module in ["split", "bake"] {
        let wgsl = compiler
            .compile_module(&format!("package::{module}").parse().unwrap())
            .unwrap_or_else(|e| panic!("linking {module}\n{e}"));
        fs::write(out.join(format!("{module}.wgsl")), wgsl.to_string()).unwrap();
    }
}
