use std::{env, fs, path::PathBuf};

fn main() {
    let shared = "../../../specimen/crates/procgena_gpu/shaders";
    println!("cargo:rerun-if-changed=shaders");
    for source in [
        "planning",
        "surface",
        "cap_shape",
        "mushroom",
        "noise",
        "streams",
    ] {
        println!("cargo:rerun-if-changed={shared}/{source}.wesl");
    }
    let mut resolver = wesl::resolver::StandardResolver::new(shared);
    for package in pecania::shader_packages() {
        resolver.add_package(package);
    }
    let mut router = wesl::resolver::Router::new();
    router.mount_resolver(
        "package::body".parse().unwrap(),
        wesl::resolver::FileResolver::new("shaders"),
    );
    router.mount_fallback_resolver(resolver);
    let compiler = wesl::Compiler::default().with_resolver(router);
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for module in ["growth", "mesh", "scatter"] {
        let source = compiler
            .compile_module(&format!("package::body::{module}").parse().unwrap())
            .unwrap_or_else(|e| panic!("linking mushroom {module}\n{e}"));
        fs::write(out.join(format!("{module}.wgsl")), source.to_string()).unwrap();
    }
}
