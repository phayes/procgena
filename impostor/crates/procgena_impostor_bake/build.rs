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

    // Every entry module, as `(output name, module, multisampled)`. Modules
    // that read the drawn first level come in two variants, for one sample
    // per texel and for several.
    let entries = [
        ("search", "search", false),
        ("search_multisampled", "search", true),
        ("fill", "fill", false),
        ("fill_multisampled", "fill", true),
        ("coverage", "coverage", false),
        ("reduce", "reduce", false),
        ("measure", "measure", false),
        // Used only by the crate's tests.
        ("test_pattern", "test_pattern", false),
        ("test_layout", "test_layout", false),
        ("test_surface", "test_surface", false),
    ];
    for (name, module, multisampled) in entries {
        let compiler = compiler(multisampled);
        let wgsl = compiler
            .compile_module(&format!("package::{module}").parse().unwrap())
            .unwrap_or_else(|e| panic!("linking {name}\n{e}"));
        fs::write(out.join(format!("{name}.wgsl")), wgsl.to_string()).unwrap();
    }
}

/// A compiler that sees the shared constants and nibe's shader packages,
/// with the `multisampled` feature set as given.
fn compiler(multisampled: bool) -> Compiler<StandardResolver> {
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
    features.set("multisampled", multisampled);
    let options = CompileOptions {
        features,
        ..Default::default()
    };
    Compiler::new_with_resolver(options, resolver)
}
