//! How long the shaders of field plants take to compile.
use super::*;
use std::time::{Instant, SystemTime};

/// Prints how long the graphics driver takes to compile each pass for field plants the first
/// time. Someone waits this long for their first plant that needs the pass: one of the passes
/// that start with `place_`, and the three after it, `draw_plan`, `order_pieces` and
/// `finish_plan`. Run it with `--nocapture` while nothing else uses the GPU.
///
/// `PROCGENA_FLORA_PASSES` picks passes by their full names, separated by commas, such as
/// `place_dated_herbs,draw_plan`.
#[test]
#[ignore = "requires a GPU, and only prints times"]
fn time_to_compile_plants() {
    let (d, _) = device();
    let source = crate::flora::BOTANICAL;
    let picked = std::env::var("PROCGENA_FLORA_PASSES").unwrap_or_default();
    let passes = source
        .split("@compute")
        .skip(1)
        .map(|rest| rest.split_once("fn ").unwrap().1.split('(').next().unwrap())
        .filter(|name| picked.is_empty() || picked.split(',').any(|pick| pick == *name));
    // The name that the linker gave to a buffer that every pass can read.
    let draw = source
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .find(|word| word.ends_with("_common_draw"))
        .unwrap();

    for name in passes {
        // Drivers keep compiled shaders between runs. A test for a number that no earlier run
        // had makes this a new one.
        let clock = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        let salt = clock.unwrap().as_micros() as u32;
        let start = source.find(&format!("fn {name}(")).unwrap();
        let body = start + source[start..].find('{').unwrap() + 1;
        let (before, after) = source.split_at(body);
        let salted = format!("{before} if {draw}.instances == {salt}u {{ return; }} {after}");

        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(name),
            source: wgpu::ShaderSource::Wgsl(salted.into()),
        });
        let started = Instant::now();
        let _pass = d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(name),
            layout: None,
            module: &module,
            entry_point: Some(name),
            compilation_options: Default::default(),
            cache: None,
        });
        println!("{name}: {:.1} s", started.elapsed().as_secs_f64());
    }
}
