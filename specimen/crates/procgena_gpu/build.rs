use std::{env, fs, path::PathBuf};
use workgroup::config::WorkgroupConfig;

fn main() {
    println!("cargo:rerun-if-changed=shaders");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut resolver = wesl::resolver::StandardResolver::new("shaders");
    for package in pecania::shader_packages() {
        resolver.add_package(package);
    }
    let compiler = wesl::Compiler::default().with_resolver(resolver);
    let wgsl = compiler
        .compile_module(&"package::generate".parse().unwrap())
        .unwrap_or_else(|e| panic!("linking the specimen generator\n{e}"));
    fs::write(out.join("generate.wgsl"), wgsl.to_string()).unwrap();

    let config = WorkgroupConfig::linear(64);
    let constants = config
        .pipeline_constants(&wesl::mangler::EscapeMangler)
        .unwrap();
    fs::write(
        out.join("dispatch.rs"),
        format!(
            "const LANES: u32 = {}; const CONSTANTS: &[(&str, f64)] = &{constants:?};",
            config.total().unwrap()
        ),
    )
    .unwrap();
}
