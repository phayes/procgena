use naga::{
    back::{pipeline_constants::process_overrides, wgsl},
    inline::{InlineStrategy, InlineTarget, process},
    valid::{Capabilities, ValidationFlags, Validator},
};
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
    let cfg = WorkgroupConfig::linear(64);
    let overrides = cfg
        .pipeline_constants(&wesl::mangler::EscapeMangler)
        .unwrap();
    let mut names = std::collections::HashSet::new();
    for name in [
        "field",
        "carve",
        "capture",
        "seed",
        "refine",
        "publish",
        "query",
        "classify",
        "hash_check",
    ] {
        let source = compiler
            .compile_module(&format!("package::{name}").parse().unwrap())
            .unwrap_or_else(|e| panic!("linking {name}\n{e}"))
            .to_string();
        let module = naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|e| panic!("{name}\n{}", e.emit_to_string(&source)));
        let info = Validator::new(ValidationFlags::all(), Capabilities::all())
            .validate(&module)
            .unwrap_or_else(|e| panic!("{name}\n{}", e.emit_to_string(&source)));
        let constants = if module.overrides.is_empty() {
            Default::default()
        } else {
            overrides.clone().into_iter().collect()
        };
        // Specialize first so dead entry points and their resources disappear.
        // Logical SPIR-V requires the same pointer restrictions as Naga 30.
        for entry in &module.entry_points {
            assert!(
                names.insert(entry.name.clone()),
                "duplicate kernel {}",
                entry.name
            );
            let (m, _) =
                process_overrides(&module, &info, Some((entry.stage, &entry.name)), &constants)
                    .unwrap();
            let mut m = m.into_owned();
            // The pinned WGSL writer loses the element type of arrays
            // still referring to a specialized override. Resolve their
            // lengths in the IR before emitting workgroup scratch.
            let mut arrays = Vec::new();
            for (h, ty) in m.types.iter() {
                let mut ty = ty.clone();
                if let naga::TypeInner::Array { ref mut size, .. } = ty.inner
                    && matches!(size, naga::ArraySize::Pending(_))
                {
                    let naga::proc::IndexableLength::Known(len) = size.resolve(m.to_ctx()).unwrap()
                    else {
                        unreachable!()
                    };
                    *size = naga::ArraySize::Constant(len.try_into().unwrap());
                    arrays.push((h, ty));
                }
            }
            for (h, ty) in arrays {
                m.types.replace(h, ty);
            }
            naga::compact::compact(&mut m, naga::compact::KeepUnused::No);
            let lowered = process(&mut m, InlineStrategy::OnlyNeeded(InlineTarget::Spirv))
                .unwrap()
                .unwrap_or_else(|| {
                    Validator::new(ValidationFlags::all(), Capabilities::all())
                        .validate(&m)
                        .unwrap()
                });
            let text = wgsl::write_string(&m, &lowered, wgsl::WriterFlags::empty()).unwrap();
            fs::write(out.join(format!("{}.wgsl", entry.name)), text).unwrap();
        }
    }
}
