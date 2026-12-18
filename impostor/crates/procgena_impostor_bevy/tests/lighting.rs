//! Checks that `procgena_impostor`'s spread lighting, for a single
//! surface (an average normal of length 1), gives what Bevy's own standard
//! lighting gives: a grid of spheres of different materials is drawn once
//! with `StandardMaterial` and once with a material that lights them with
//! `spread_light` and `spread_ambient`, under suns from several directions,
//! and every pixel is compared. A new Bevy version that changes its
//! lighting fails here.
//!
//! Needs a GPU, so it is ignored by default. Run it with:
//!
//! ```bash
//! cargo test -p procgena_impostor_bevy --test lighting -- --include-ignored --nocapture
//! ```

use std::time::{Duration, Instant};

use bevy::app::{PluginsState, TerminalCtrlCHandlerPlugin};
use bevy::asset::uuid_handle;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{Hdr, RenderTarget};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::gpu_readback::{Readback, ReadbackComplete};
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use bevy::render::render_resource::{AsBindGroup, TextureFormat, TextureUsages};
use bevy::shader::ShaderRef;
use bevy::tasks::tick_global_task_pools_on_main_thread;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;

/// The longest the test waits for anything before failing.
const LIMIT: Duration = Duration::from_secs(120);

/// Pixels along each side of both pictures.
const SIZE: u32 = 512;

/// The spread lighting module, under the import path the test shader uses.
const LIGHTING_SHADER: Handle<Shader> = uuid_handle!("6c3e2a91-0d4b-4f7e-9b1a-52e7c8d4f310");

/// The test material's fragment shader.
const TEST_SHADER: Handle<Shader> = uuid_handle!("a8f1b6d2-3c47-4e09-8d5b-7f2c1e9a4b63");

/// Lights a `StandardMaterial` with the spread lighting at length 1, as
/// Bevy's forward pass lights it: every directional light, then ambient
/// light, times the view's exposure. No shadows, fog or emissive light.
const TEST_SOURCE: &str = r#"
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{lights, view},
    pbr_fragment::pbr_input_from_standard_material,
};
import procgena_impostor_bevy::shaders::lighting::{SpreadMaterial, spread_ambient, spread_light, spread_surface};

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let pbr = pbr_input_from_standard_material(in, is_front);
    let material = SpreadMaterial(
        pbr.material.base_color.rgb,
        pbr.material.perceptual_roughness,
        pbr.material.reflectance.x,
        pbr.material.metallic,
    );
    let surface = spread_surface(pbr.N, 1.0, pbr.V, material);
    var light = vec3<f32>(0.0);
    for (var i = 0u; i < lights.n_directional_lights; i++) {
        let sun = lights.directional_lights[i];
        light += spread_light(surface, sun.direction_to_light) * sun.color.rgb;
    }
    light += spread_ambient(surface) * lights.ambient_color.rgb * pbr.diffuse_occlusion;
    var out: FragmentOutput;
    out.color = vec4<f32>(light * view.exposure, 1.0);
    return out;
}
"#;

/// Swaps a `StandardMaterial`'s forward lighting for the spread lighting.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
struct SpreadLit {}

impl MaterialExtension for SpreadLit {
    fn fragment_shader() -> ShaderRef {
        TEST_SHADER.into()
    }
}

/// The materials, row by row: (base colour, reflectance, metallic).
const MATERIALS: [([f32; 3], f32, f32); 4] = [
    ([0.5, 0.5, 0.5], 0.5, 0.0),
    ([0.03, 0.06, 0.02], 0.35, 0.0),
    ([0.85, 0.82, 0.75], 1.0, 0.0),
    ([0.9, 0.6, 0.3], 0.5, 1.0),
];

/// The roughnesses, column by column, from below Bevy's clamp to fully
/// rough.
const ROUGHNESS: [f32; 6] = [0.05, 0.2, 0.45, 0.7, 0.9, 1.0];

/// Directions towards the sun: in front, to the side, from behind, and
/// grazing from above.
const SUNS: [Vec3; 5] = [
    Vec3::new(0.3, 0.4, 1.0),
    Vec3::new(1.0, 0.2, 0.1),
    Vec3::new(-0.4, 0.3, -1.0),
    Vec3::new(0.0, 1.0, 0.05),
    Vec3::new(-1.0, -0.6, 0.4),
];

/// An app that renders without a window.
fn headless_app() -> App {
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins
            .build()
            .disable::<PipelinedRenderingPlugin>()
            .disable::<TerminalCtrlCHandlerPlugin>()
            .disable::<WinitPlugin>()
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            }),
        MaterialPlugin::<ExtendedMaterial<StandardMaterial, SpreadLit>>::default(),
    ));
    let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
    shaders
        .insert(
            LIGHTING_SHADER.id(),
            Shader::from_wesl(
                procgena_impostor::shaders::LIGHTING,
                "embedded://procgena_impostor_bevy/shaders/lighting.wesl",
            ),
        )
        .unwrap();
    shaders
        .insert(
            TEST_SHADER.id(),
            Shader::from_wesl(
                TEST_SOURCE,
                "embedded://procgena_impostor_bevy/tests/spread_lit.wesl",
            ),
        )
        .unwrap();

    // The renderer starts in the background; wait for it.
    while app.plugins_state() == PluginsState::Adding {
        tick_global_task_pools_on_main_thread();
    }
    app.finish();
    app.cleanup();
    app
}

/// A half-float picture for a camera to draw into and the test to read.
fn target() -> Image {
    let mut image = Image::new_target_texture(SIZE, SIZE, TextureFormat::Rgba16Float, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    image
}

/// Spawns the spheres on both layers, the two cameras and the sun; returns
/// the two pictures (Bevy's, then the spread lighting's) and the sun.
fn scene(app: &mut App) -> ([Handle<Image>; 2], Entity) {
    let world = app.world_mut();
    let sphere = world
        .resource_mut::<Assets<Mesh>>()
        .add(Sphere::new(0.45).mesh().uv(64, 32));
    let mut materials = Vec::new();
    for (row, (base, reflectance, metallic)) in MATERIALS.into_iter().enumerate() {
        for (column, roughness) in ROUGHNESS.into_iter().enumerate() {
            let standard = StandardMaterial {
                base_color: Color::linear_rgb(base[0], base[1], base[2]),
                perceptual_roughness: roughness,
                reflectance,
                metallic,
                ..default()
            };
            let at = Vec3::new(column as f32 - 2.5, 1.5 - row as f32, 0.0);
            materials.push((standard, at));
        }
    }
    for (standard, at) in materials {
        let bevy = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(standard.clone());
        let spread = world
            .resource_mut::<Assets<ExtendedMaterial<StandardMaterial, SpreadLit>>>()
            .add(ExtendedMaterial {
                base: standard,
                extension: SpreadLit {},
            });
        world.spawn((
            Mesh3d(sphere.clone()),
            MeshMaterial3d(bevy),
            Transform::from_translation(at),
            RenderLayers::layer(1),
        ));
        world.spawn((
            Mesh3d(sphere.clone()),
            MeshMaterial3d(spread),
            Transform::from_translation(at),
            RenderLayers::layer(2),
        ));
    }

    // One camera per layer, both high dynamic range and untouched after
    // lighting.
    let pictures = [1, 2].map(|layer| {
        let image = world.resource_mut::<Assets<Image>>().add(target());
        world.spawn((
            Camera3d::default(),
            Camera {
                clear_color: ClearColorConfig::Custom(Color::NONE),
                ..default()
            },
            RenderTarget::Image(image.clone().into()),
            Hdr,
            Tonemapping::None,
            DebandDither::Disabled,
            Msaa::Off,
            Transform::from_xyz(0.0, 0.0, 9.0).looking_at(Vec3::ZERO, Vec3::Y),
            RenderLayers::layer(layer),
        ));
        image
    });
    let sun = world
        .spawn((
            DirectionalLight {
                illuminance: 2000.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::default(),
            RenderLayers::from_layers(&[1, 2]),
        ))
        .id();
    world.insert_resource(GlobalAmbientLight {
        brightness: 300.0,
        ..default()
    });
    (pictures, sun)
}

/// Reads `image` back from the GPU as linear RGBA, rows packed tightly.
fn read(app: &mut App, image: Handle<Image>) -> Vec<[f32; 4]> {
    #[derive(Resource, Default)]
    struct Read(Option<Vec<u8>>);
    app.world_mut().insert_resource(Read::default());
    app.world_mut().spawn(Readback::texture(image)).observe(
        |event: On<ReadbackComplete>, mut read: ResMut<Read>, mut commands: Commands| {
            read.0.get_or_insert_with(|| event.data.clone());
            commands.entity(event.entity).try_despawn();
        },
    );
    let start = Instant::now();
    while app.world().resource::<Read>().0.is_none() {
        app.update();
        assert!(
            start.elapsed() < LIMIT,
            "timed out waiting for the readback"
        );
    }
    let data = app
        .world_mut()
        .remove_resource::<Read>()
        .unwrap()
        .0
        .unwrap();

    // Drop each row's padding and decode the half floats.
    let row = SIZE as usize * 8;
    let padded = row.div_ceil(256) * 256;
    (0..SIZE as usize)
        .flat_map(|y| data[y * padded..y * padded + row].as_chunks::<8>().0)
        .map(|pixel| {
            std::array::from_fn(|c| {
                half_to_f32(u16::from_le_bytes([pixel[c * 2], pixel[c * 2 + 1]]))
            })
        })
        .collect()
}

/// The row and column of the sphere nearest pixel `index` of a picture.
fn sphere_at(index: usize) -> (usize, usize) {
    // The camera's default 45° field of view, 9 units from the spheres.
    let half = 9.0 * (std::f32::consts::FRAC_PI_8).tan();
    let x = ((index % SIZE as usize) as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
    let y = 1.0 - ((index / SIZE as usize) as f32 + 0.5) / SIZE as f32 * 2.0;
    let column = (x * half + 2.5).round().clamp(0.0, 5.0) as usize;
    let row = (1.5 - y * half).round().clamp(0.0, 3.0) as usize;
    (row, column)
}

/// An IEEE half-precision float's value.
fn half_to_f32(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let fraction = f32::from(bits & 0x3ff);
    sign * match exponent {
        0 => fraction * 2f32.powi(-24),
        31 => f32::INFINITY,
        _ => (1.0 + fraction / 1024.0) * 2f32.powi(exponent - 15),
    }
}

#[test]
#[ignore = "requires a GPU"]
fn a_single_surface_is_lit_as_bevy_lights_it() {
    let mut app = headless_app();
    let (pictures, sun) = scene(&mut app);

    for direction in SUNS {
        *app.world_mut().get_mut::<Transform>(sun).unwrap() =
            Transform::default().looking_to(-direction.normalize(), Vec3::Y);
        // Let pipelines compile and the light settle.
        for _ in 0..30 {
            app.update();
        }
        let bevy = read(&mut app, pictures[0].clone());
        let spread = read(&mut app, pictures[1].clone());

        // Every pixel either picture covers: within half-float rounding,
        // one part in 500 of the larger value, or 1e-4 for dark pixels,
        // plus what rounding the cosine to the half vector by two steps of
        // a 32-bit float does to the peak of the highlight. Near the peak,
        // `D_GGX` divides by `1 - NdotH² + (NdotH α)²`, which is about α²;
        // one step of NdotH just below 1 (2⁻²⁴) moves `1 - NdotH²` by
        // 2⁻²³, so `D` moves by 2 · 2⁻²³ / α² = 2⁻²² / α² of itself, and two
        // steps by 2 · 2⁻²² / α². On the smoothest material Bevy allows
        // (α = 0.089²) that is a few parts in a thousand.
        // The worst pixel of each sphere, as a share of its allowance.
        let mut covered = 0;
        let mut worst = [[(0.0f32, [0.0f32; 3], [0.0f32; 3]); 6]; 4];
        for (i, (b, s)) in bevy.iter().zip(&spread).enumerate() {
            if b[3] == 0.0 && s[3] == 0.0 {
                continue;
            }
            covered += 1;
            assert_eq!(b[3], s[3], "the two pictures cover different pixels");
            let (row, column) = sphere_at(i);
            let roughness = ROUGHNESS[column].clamp(0.089, 1.0).powi(2);
            let peak = 2.0 * 2f32.powi(-22) / (roughness * roughness);
            for c in 0..3 {
                let difference = (b[c] - s[c]).abs();
                let allowed = (2e-3 + peak) * b[c].abs().max(s[c].abs()) + 1e-4;
                let share = difference / allowed;
                if share > worst[row][column].0 {
                    worst[row][column] = (share, [b[0], b[1], b[2]], [s[0], s[1], s[2]]);
                }
            }
        }
        assert!(covered > 10_000, "the spheres cover only {covered} pixels");
        let largest = worst.iter().flatten().map(|w| w.0).fold(0.0, f32::max);
        println!("sun towards {direction}: {covered} pixels, worst {largest:.2} of the allowance");
        let mut failed = false;
        for (row, spheres) in worst.iter().enumerate() {
            for (column, (share, b, s)) in spheres.iter().enumerate() {
                if *share > 1.0 {
                    failed = true;
                    println!(
                        "  material {row}, roughness {}: {share:.1} times the allowance, Bevy {b:?}, spread lighting {s:?}",
                        ROUGHNESS[column]
                    );
                }
            }
        }
        assert!(
            !failed,
            "sun towards {direction}: some spheres differ from Bevy's lighting"
        );
    }
}
