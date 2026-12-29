//! Compiles the generator's WESL shaders to WGSL in `OUT_DIR`.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    compile_shaders();
}

/// Shader modules with entry points, compiled to `<module>.wgsl`. Keep in
/// step with `ENTRY_MODULES` in `src/shaders.rs`.
const ENTRY_MODULES: [&str; 14] = [
    "ingest",
    "triangle_list",
    "weld",
    "bvh",
    "measure",
    "scatter",
    "output",
    "patch",
    "simplify",
    "envelope",
    "refine",
    "shell",
    "close",
    "strict",
];

/// Writes `<module>.wgsl` to `OUT_DIR` for each module in [`ENTRY_MODULES`].
fn compile_shaders() {
    use std::path::PathBuf;
    use wesl::resolver::{FileResolver, Router};

    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let shaders = manifest.join("shaders");
    let shared = manifest.join("../../../specimen/crates/procgena_specimen/shaders");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    for folder in [&shaders, &shared] {
        println!("cargo::rerun-if-changed={}", folder.display());
    }

    let mut router = Router::new();
    router.mount_resolver(
        "package::shared".parse().unwrap(),
        FileResolver::new(shared),
    );
    router.mount_fallback_resolver(FileResolver::new(shaders));
    let compiler = wesl::Compiler::default().with_resolver(router);
    for module in ENTRY_MODULES {
        let path = format!("package::{module}").parse().unwrap();
        let wgsl = compiler
            .compile_module(&path)
            .unwrap_or_else(|e| panic!("compiling shaders/{module}.wesl: {e}"))
            .to_string();
        std::fs::write(out.join(format!("{module}.wgsl")), wgsl).unwrap();
    }
}
