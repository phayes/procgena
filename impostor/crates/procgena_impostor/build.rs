//! Links the crate's WESL shaders into one WGSL file per entry module and
//! variant in `OUT_DIR`, which the crate includes.

use std::{env, fs, path::PathBuf};
use wesl::{CompileOptions, Compiler, Features, resolver::StandardResolver};

mod shader_constants {
    include!("src/shader_constants.rs");
}

/// The crate's shaders: `package::` paths start here.
const SHADERS: &str = "src/shaders";

fn main() {
    println!("cargo:rerun-if-changed={SHADERS}");
    println!("cargo:rerun-if-changed=src/shader_constants.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());

    // Every entry module, as `(output name, module, features set)`; every
    // other feature is unset. Modules that read the drawn first level come
    // in two variants, for one sample per texel and for several (the
    // `multisampled` feature). Where normals are averaged, in the smaller
    // levels and in resolving several samples, there is also a variant
    // that keeps the averaged length (the `keep_length` feature).
    let entries: [(&str, &str, &[&str]); 16] = [
        ("search", "search", &[]),
        ("search_multisampled", "search", &["multisampled"]),
        ("fill", "fill", &[]),
        ("fill_multisampled", "fill", &["multisampled"]),
        (
            "fill_multisampled_keep_length",
            "fill",
            &["multisampled", "keep_length"],
        ),
        ("coverage", "coverage", &[]),
        ("reduce", "reduce", &[]),
        ("reduce_keep_length", "reduce", &["keep_length"]),
        ("material", "material", &[]),
        ("material_multisampled", "material", &["multisampled"]),
        ("measure", "measure", &[]),
        // Used only by the crate's tests.
        ("test_pattern", "test_pattern", &[]),
        ("test_layout", "test_layout", &[]),
        ("test_surface", "test_surface", &[]),
        ("test_lighting", "test_lighting", &[]),
        ("test_drawing", "test_drawing", &[]),
    ];
    for (name, module, set) in entries {
        let compiler = compiler(set);
        let wgsl = compiler
            .compile_module(&format!("package::{module}").parse().unwrap())
            .unwrap_or_else(|e| panic!("linking {name}\n{e}"));
        fs::write(out.join(format!("{name}.wgsl")), wgsl.to_string()).unwrap();
    }
}

/// A compiler that sees the shared constants and nibe's shader packages,
/// with the features in `set` set and the others unset.
fn compiler(set: &[&str]) -> Compiler<StandardResolver> {
    let mut resolver = StandardResolver::new(SHADERS);
    for package in pecania::shader_packages() {
        resolver.add_package(package);
    }
    for (name, value) in [
        ("LINE", shader_constants::LINE),
        ("BINS", shader_constants::BINS),
        ("NONE", shader_constants::NONE),
    ] {
        resolver.add_constant(name, value);
    }
    let mut features = Features::new();
    for feature in ["multisampled", "keep_length"] {
        features.set(feature, set.contains(&feature));
    }
    let options = CompileOptions {
        features,
        ..Default::default()
    };
    Compiler::new_with_resolver(options, resolver)
}
