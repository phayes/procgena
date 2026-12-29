use std::{env, fs, path::PathBuf};
use workgroup::config::WorkgroupConfig;

fn main() {
    println!("cargo:rerun-if-changed=shaders");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut resolver = wesl::resolver::StandardResolver::new("shaders");
    for package in pecania::shader_packages() {
        resolver.add_package(package);
    }
    let layout = "../../../plant/crates/procgena_plant_bevy/src/shaders";
    println!("cargo:rerun-if-changed={layout}/crown.wesl");
    let mut router = wesl::resolver::Router::new();
    router.mount_resolver(
        "package::layout".parse().unwrap(),
        wesl::resolver::FileResolver::new(layout),
    );
    // The triangle tree that vines search their host with.
    let shared = "../procgena_specimen/shaders";
    println!("cargo:rerun-if-changed={shared}");
    router.mount_resolver(
        "package::shared".parse().unwrap(),
        wesl::resolver::FileResolver::new(shared),
    );
    router.mount_fallback_resolver(resolver);
    let compiler = wesl::Compiler::default().with_resolver(router);
    for module in [
        "generate",
        "plant_growth",
        "flora",
        "flora_plants",
        "flora_bend",
        "flora_maps",
        "flora_needles",
        "flora_fern_maps",
        "flora_cut_maps",
        "flora_swatch_maps",
        "flora_mips",
        "produce_rings",
        "produce_mesh",
        "produce_settle",
        "produce_emit",
        "produce_skins",
        "produce_skins_garden",
        "produce_marks",
        "produce_coat",
        "produce_flesh",
        "map_finish",
        "vine_host",
        "vine_climb",
        "vine_sites",
        "vine_edges",
        "vine_flowers",
        "vine_shoots",
        "vine_leaves",
        "vine_emit",
        "vine_paint",
    ] {
        let wgsl = compiler
            .compile_module(&format!("package::{module}").parse().unwrap())
            .unwrap_or_else(|e| panic!("linking {module}\n{e}"));
        fs::write(out.join(format!("{module}.wgsl")), wgsl.to_string()).unwrap();
    }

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
