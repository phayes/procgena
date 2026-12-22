use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=shaders");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let compiler =
        wesl::Compiler::default().with_resolver(wesl::resolver::StandardResolver::new("shaders"));
    for name in ["placement", "ground", "exclude", "gather", "coverage"] {
        let module = compiler
            .compile_module(&format!("package::{name}").parse().unwrap())
            .unwrap_or_else(|e| panic!("linking {name}\n{e}"));
        fs::write(out.join(format!("{name}.wgsl")), module.to_string()).unwrap();
    }
}
