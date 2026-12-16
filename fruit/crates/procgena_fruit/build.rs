use std::{env, fs, path::PathBuf};

fn main() {
    let shared = "../../../specimen/crates/procgena_gpu/shaders";
    let hash = "../../../stone/crates/procgena_stone/shaders";
    println!("cargo:rerun-if-changed=shaders");
    println!("cargo:rerun-if-changed={hash}/hash.wesl");
    for source in ["planning", "surface", "garden"] {
        println!("cargo:rerun-if-changed={shared}/{source}.wesl");
    }
    let mut router = wesl::resolver::Router::new();
    for (namespace, root) in [("fruit", "shaders"), ("rng", hash)] {
        router.mount_resolver(
            format!("package::{namespace}").parse().unwrap(),
            wesl::resolver::FileResolver::new(root),
        );
    }
    router.mount_fallback_resolver(wesl::resolver::FileResolver::new(shared));
    let compiler = wesl::Compiler::default().with_resolver(router);
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for module in ["growth", "mesh"] {
        let source = compiler
            .compile_module(&format!("package::fruit::{module}").parse().unwrap())
            .unwrap_or_else(|e| panic!("linking fruit {module}\n{e}"));
        fs::write(out.join(format!("{module}.wgsl")), source.to_string()).unwrap();
    }
}
