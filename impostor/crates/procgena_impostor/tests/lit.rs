//! Checks that impostors baked with unit normals are lit as Bevy's own
//! lighting lights them. One impostor, in a scene with a shadowed
//! directional light, a shadowed point light, a shadowed spot light,
//! ambient light and fog, is drawn with the crate's material by one camera
//! and with a material that lights the same surface with Bevy's
//! `apply_pbr_lighting` by another, and every pixel is compared. A second
//! test adds an environment map, an irradiance volume and contact shadows.
//!
//! Two more bake a material texture: lit with unit normals, its values
//! must light the impostor exactly as Bevy lights a material with them;
//! lit with averaged normals, as the spread of surfaces each texel stands
//! for, it must stay close to Bevy's lighting, since the test object's
//! surfaces are smooth.
//!
//! Each test writes both pictures and their difference as PPM files to
//! `CARGO_TARGET_TMPDIR/procgena_impostor_lit/`.
//!
//! Needs a GPU, so the tests are ignored by default. Run them with:
//!
//! ```bash
//! cargo test -p procgena_impostor --test lit -- --include-ignored --nocapture --test-threads=1
//! ```

use std::path::Path;
use std::time::{Duration, Instant};

use bevy::app::{PluginsState, TerminalCtrlCHandlerPlugin};
use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::camera::visibility::{NoAutoAabb, RenderLayers};
use bevy::camera::{Hdr, RenderTarget};
use bevy::core_pipeline::prepass::DepthPrepass;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::light::{EnvironmentMapLight, IrradianceVolume, NotShadowCaster};
use bevy::pbr::{ContactShadows, DistanceFog, ExtendedMaterial, FogFalloff, MaterialExtension};
use bevy::prelude::*;
use bevy::render::gpu_readback::{Readback, ReadbackComplete};
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, TextureDimension, TextureFormat, TextureUsages,
};
use bevy::shader::ShaderRef;
use bevy::tasks::tick_global_task_pools_on_main_thread;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use procgena_core::{GeneratorKind, OptionsHash, PoolId, SpecimenId};
use procgena_impostor::{
    BakeOutput, BakePart, BakeSettings, BakeStandardMaterial, BakedImpostor,
    IMPOSTOR_PREPASS_SHADER, IMPOSTOR_SHADER, Impostor, ImpostorKey, ImpostorMaterial,
    ImpostorPlugin, ImpostorQuad, ImpostorRequest, ImpostorUniform, Impostors, Normals,
    bake_standard,
};

/// The longest the test waits for anything before failing.
const LIMIT: Duration = Duration::from_secs(180);

/// Pixels along each side of the pictures.
const SIZE: u32 = 512;

/// The reference material's fragment shader.
const BEVY_LIT_SHADER: Handle<Shader> = uuid_handle!("2d7c9e41-6a3f-4b85-9e10-c4f7a2b9d356");

/// The impostor fragment shader as it was before the crate lit impostors
/// itself: the surface, lit by Bevy's `apply_pbr_lighting`.
const BEVY_LIT_SOURCE: &str = r#"
import bevy_pbr::render::{
    forward_io::VertexOutput,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};
import procgena_impostor::shaders::camera::impostor_camera;
import procgena_impostor::shaders::common::{albedo_atlas, atlas_sampler, impostor, normal_atlas};
import procgena_impostor::shaders::surface::{impostor_surface, view_depth};

struct ImpostorFragmentOutput {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> ImpostorFragmentOutput {
    let camera = impostor_camera();
    let surface = impostor_surface(
        camera, impostor, albedo_atlas, normal_atlas, atlas_sampler, in.world_position.xyz, in.uv,
    );
@if(VISIBILITY_RANGE_DITHER)
    pbr_functions::visibility_range_dither(in.position, in.visibility_range_dither);
    if surface.coverage < 0.5 {
        discard;
    }
    var at_surface = in;
    at_surface.world_position = vec4<f32>(surface.world_position, 1.0);
    at_surface.world_normal = surface.world_normal;
    var pbr_input = pbr_input_from_standard_material(at_surface, is_front);
    pbr_input.material.base_color =
        vec4<f32>(surface.color * pbr_input.material.base_color.rgb, 1.0);
    pbr_input.N = surface.world_normal;
    pbr_input.world_normal = surface.world_normal;
    var out: ImpostorFragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    out.depth = view_depth(camera, surface.world_position);
    return out;
}
"#;

/// An impostor lit by Bevy's `apply_pbr_lighting`: the crate's material
/// with the reference fragment shader.
type BevyLitMaterial = ExtendedMaterial<StandardMaterial, BevyLit>;

/// The impostor's bindings, at the numbers the impostor shaders read.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
struct BevyLit {
    #[uniform(100)]
    params: ImpostorUniform,
    #[texture(101)]
    #[sampler(102)]
    albedo: Handle<Image>,
    #[texture(103)]
    normal: Handle<Image>,
}

impl MaterialExtension for BevyLit {
    fn vertex_shader() -> ShaderRef {
        IMPOSTOR_SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        BEVY_LIT_SHADER.into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        IMPOSTOR_PREPASS_SHADER.into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        IMPOSTOR_PREPASS_SHADER.into()
    }
}

/// The render layers of the crate's picture and of Bevy's, and both.
const CRATE_LAYER: usize = 1;
const BEVY_LAYER: usize = 2;
const BOTH: [usize; 2] = [CRATE_LAYER, BEVY_LAYER];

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
        ImpostorPlugin::default(),
        MaterialPlugin::<BevyLitMaterial>::default(),
    ));
    app.world_mut()
        .resource_mut::<Assets<Shader>>()
        .insert(
            BEVY_LIT_SHADER.id(),
            Shader::from_wesl(
                BEVY_LIT_SOURCE,
                "embedded://procgena_impostor/tests/impostor_bevy_lit.wesl",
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

/// Asks for the example's object, a trunk and two crowns, baked with
/// `bake`, and waits for it. Returns the impostor and the shared material
/// that draws it.
///
/// With `written`, every part writes those roughness, reflectance and
/// metallic values, and an occlusion of 1, into a material texture.
fn bake(
    app: &mut App,
    bake: BakeSettings,
    written: Option<[f32; 3]>,
) -> (Impostor, ImpostorMaterial) {
    let world = app.world_mut();
    let shapes = [
        (
            Cylinder::new(0.15, 2.0)
                .mesh()
                .build()
                .translated_by(Vec3::Y),
            Color::srgb(0.45, 0.3, 0.18),
        ),
        (
            Sphere::new(0.9).mesh().build().translated_by(Vec3::Y * 2.4),
            Color::srgb(0.2, 0.55, 0.2),
        ),
        (
            Sphere::new(0.6)
                .mesh()
                .build()
                .translated_by(Vec3::new(0.5, 3.1, 0.2)),
            Color::srgb(0.2, 0.55, 0.2),
        ),
    ];
    let mut parts = Vec::new();
    for (mesh, colour) in shapes {
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let material = StandardMaterial::from(colour);
        let mut bake_materials = world.resource_mut::<Assets<BakeStandardMaterial>>();
        let albedo = bake_materials.add(bake_standard(&material, BakeOutput::Albedo));
        let normal = bake_materials.add(bake_standard(&material, BakeOutput::Normal));
        let mut part = BakePart::new(mesh, albedo, normal);
        // A base-colour copy whose linear colour holds the values writes
        // them unchanged into the material texture, with 1 in alpha.
        if let Some([roughness, reflectance, metallic]) = written {
            let values =
                StandardMaterial::from(Color::linear_rgb(roughness, reflectance, metallic));
            part =
                part.with_material(bake_materials.add(bake_standard(&values, BakeOutput::Albedo)));
        }
        parts.push(part);
    }
    let pool = PoolId::new(GeneratorKind::from_key("impostor.lit_test"), OptionsHash(0));
    let key = ImpostorKey::specimen(SpecimenId::new(0, pool, 0), bake, &[]);
    let request = world
        .spawn(ImpostorRequest {
            key,
            parts,
            wait_for: Vec::new(),
        })
        .id();

    let start = Instant::now();
    loop {
        app.update();
        if let Some(BakedImpostor(impostor)) = app.world().get::<BakedImpostor>(request) {
            let handle = app.world().resource::<Impostors>().material(key).unwrap();
            let material = app
                .world()
                .resource::<Assets<ImpostorMaterial>>()
                .get(handle);
            return (impostor.clone(), material.unwrap().clone());
        }
        assert!(start.elapsed() < LIMIT, "timed out waiting for the bake");
    }
}

/// A half-float picture for a camera to draw into and the test to read.
fn target() -> Image {
    let mut image = Image::new_target_texture(SIZE, SIZE, TextureFormat::Rgba16Float, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    image
}

/// An irradiance volume's voxels: one voxel, a different colour from each
/// side, encoded as `bevy_pbr::light_probe::irradiance_volume` describes.
fn voxels() -> Image {
    // Layers by axis (x, y, z), rows by sign (+, -).
    let colours: [[u8; 4]; 6] = [
        [255, 200, 150, 255],
        [100, 120, 160, 255],
        [180, 220, 255, 255],
        [90, 70, 50, 255],
        [200, 255, 200, 255],
        [140, 100, 160, 255],
    ];
    Image::new(
        Extent3d {
            width: 1,
            height: 2,
            depth_or_array_layers: 3,
        },
        TextureDimension::D3,
        colours.concat(),
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// The scene's entities the test switches on and off.
struct Scene {
    /// The crate's picture, then Bevy's.
    pictures: [Handle<Image>; 2],
    /// The impostor drawn with the crate's material, then with Bevy's
    /// lighting.
    impostors: [Entity; 2],
    /// The directional, point and spot light.
    lights: [Entity; 3],
}

/// Where each light is.
const SUN_TOWARDS: Vec3 = Vec3::new(0.5, 0.9, 0.6);
const POINT_AT: Vec3 = Vec3::new(-3.0, 3.5, 2.5);
const SPOT_AT: Vec3 = Vec3::new(3.0, 3.0, 3.0);

/// Spawns the impostor at the origin twice, once for each camera, the
/// ground, the three lights each with a small ball casting a shadow across
/// the crown, ambient light, and the two cameras with fog. With `extras`,
/// also an environment map, an irradiance volume and contact shadows.
///
/// The crate draws the impostor with `spread`; Bevy lights the same atlases
/// with `bevy_base`'s settings.
fn scene(
    app: &mut App,
    impostor: &Impostor,
    extras: bool,
    spread: ImpostorMaterial,
    bevy_base: StandardMaterial,
) -> Scene {
    let world = app.world_mut();
    let quad = world.resource::<ImpostorQuad>().clone();
    let both = RenderLayers::from_layers(&BOTH);

    // The impostor, with the crate's material and with Bevy's lighting.
    let bevy = BevyLitMaterial {
        base: bevy_base,
        extension: BevyLit {
            params: spread.extension.params,
            albedo: spread.extension.albedo.clone(),
            normal: spread.extension.normal.clone(),
        },
    };
    let spread = world.resource_mut::<Assets<ImpostorMaterial>>().add(spread);
    let bevy = world.resource_mut::<Assets<BevyLitMaterial>>().add(bevy);
    let impostors = [
        world
            .spawn((
                impostor.bundle(&quad, spread),
                NotShadowCaster,
                RenderLayers::layer(CRATE_LAYER),
            ))
            .id(),
        world
            .spawn((
                Mesh3d(quad.0.clone()),
                MeshMaterial3d(bevy),
                impostor.aabb(),
                NoAutoAabb,
                NotShadowCaster,
                RenderLayers::layer(BEVY_LAYER),
            ))
            .id(),
    ];

    // The ground, and one ball per light between it and the crown.
    let ground = world
        .resource_mut::<Assets<Mesh>>()
        .add(Plane3d::default().mesh().size(30.0, 30.0));
    let ball = world
        .resource_mut::<Assets<Mesh>>()
        .add(Sphere::new(0.3).mesh().uv(32, 16));
    let grey = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(Color::srgb(0.5, 0.5, 0.45));
    world.spawn((Mesh3d(ground), MeshMaterial3d(grey.clone()), both.clone()));
    let crown = Vec3::new(0.0, 2.6, 0.4);
    for ball_at in [
        crown + SUN_TOWARDS.normalize() * 2.0,
        crown.lerp(POINT_AT, 0.45),
        crown.lerp(SPOT_AT, 0.5),
    ] {
        world.spawn((
            Mesh3d(ball.clone()),
            MeshMaterial3d(grey.clone()),
            Transform::from_translation(ball_at),
            both.clone(),
        ));
    }

    // The lights, every one shadowed, the point and spot lights as points.
    let lights = [
        world
            .spawn((
                DirectionalLight {
                    illuminance: 4000.0,
                    shadow_maps_enabled: true,
                    contact_shadows_enabled: extras,
                    ..default()
                },
                Transform::default().looking_to(-SUN_TOWARDS, Vec3::Y),
                both.clone(),
            ))
            .id(),
        world
            .spawn((
                PointLight {
                    color: Color::srgb(1.0, 0.8, 0.6),
                    intensity: 600_000.0,
                    range: 30.0,
                    radius: 0.0,
                    shadow_maps_enabled: true,
                    contact_shadows_enabled: extras,
                    ..default()
                },
                Transform::from_translation(POINT_AT),
                both.clone(),
            ))
            .id(),
        world
            .spawn((
                SpotLight {
                    color: Color::srgb(0.6, 0.8, 1.0),
                    intensity: 900_000.0,
                    range: 30.0,
                    radius: 0.0,
                    shadow_maps_enabled: true,
                    contact_shadows_enabled: extras,
                    inner_angle: 0.2,
                    outer_angle: 0.45,
                    ..default()
                },
                Transform::from_translation(SPOT_AT).looking_at(Vec3::new(0.0, 2.0, 0.0), Vec3::Y),
                both.clone(),
            ))
            .id(),
    ];
    world.insert_resource(GlobalAmbientLight {
        brightness: 200.0,
        ..default()
    });
    let environment = extras.then(|| {
        EnvironmentMapLight::hemispherical_gradient(
            &mut world.resource_mut::<Assets<Image>>(),
            Color::srgb(0.5, 0.7, 1.0),
            Color::srgb(0.8, 0.8, 0.7),
            Color::srgb(0.3, 0.25, 0.2),
        )
        .with_intensity(400.0)
    });
    if extras {
        let voxels = world.resource_mut::<Assets<Image>>().add(voxels());
        world.spawn((
            IrradianceVolume {
                voxels,
                intensity: 300.0,
                ..default()
            },
            Transform::from_xyz(0.0, 2.0, 0.0).with_scale(Vec3::new(4.0, 5.0, 4.0)),
            both.clone(),
        ));
    }

    // One high dynamic range camera per layer, untouched after lighting,
    // with fog.
    let pictures = [CRATE_LAYER, BEVY_LAYER].map(|layer| {
        let picture = world.resource_mut::<Assets<Image>>().add(target());
        let mut camera = world.spawn((
            Camera3d::default(),
            Camera {
                clear_color: ClearColorConfig::Custom(Color::NONE),
                ..default()
            },
            RenderTarget::Image(picture.clone().into()),
            Hdr,
            Tonemapping::None,
            DebandDither::Disabled,
            Msaa::Off,
            DistanceFog {
                color: Color::srgba(0.35, 0.4, 0.5, 1.0),
                directional_light_color: Color::srgba(1.0, 0.9, 0.7, 0.5),
                directional_light_exponent: 20.0,
                falloff: FogFalloff::Linear {
                    start: 3.0,
                    end: 25.0,
                },
            },
            Transform::from_xyz(0.0, 2.0, 7.5).looking_at(Vec3::new(0.0, 1.8, 0.0), Vec3::Y),
            RenderLayers::layer(layer),
        ));
        if let Some(environment) = &environment {
            camera.insert((environment.clone(), ContactShadows::default(), DepthPrepass));
        }
        picture
    });
    Scene {
        pictures,
        impostors,
        lights,
    }
}

/// Shows or hides both impostors.
fn show(app: &mut App, scene: &Scene, shown: bool) {
    let visibility = if shown {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for entity in scene.impostors {
        app.world_mut().entity_mut(entity).insert(visibility);
    }
    settle(app);
}

/// Turns light `index`'s shadows on or off.
fn shadows(app: &mut App, scene: &Scene, index: usize, on: bool) {
    let mut light = app.world_mut().entity_mut(scene.lights[index]);
    if let Some(mut sun) = light.get_mut::<DirectionalLight>() {
        sun.shadow_maps_enabled = on;
    } else if let Some(mut point) = light.get_mut::<PointLight>() {
        point.shadow_maps_enabled = on;
    } else if let Some(mut spot) = light.get_mut::<SpotLight>() {
        spot.shadow_maps_enabled = on;
    }
    settle(app);
}

/// Updates `app` long enough for pipelines to compile and lights to settle.
fn settle(app: &mut App) {
    for _ in 0..40 {
        app.update();
    }
}

/// Reads both pictures back from the GPU as linear RGBA, rows packed
/// tightly, from the same frame.
fn read(app: &mut App, scene: &Scene) -> [Vec<[f32; 4]>; 2] {
    #[derive(Resource, Default)]
    struct Read([Option<Vec<u8>>; 2]);
    app.world_mut().insert_resource(Read::default());
    for (index, picture) in scene.pictures.iter().enumerate() {
        app.world_mut()
            .spawn(Readback::texture(picture.clone()))
            .observe(
                move |event: On<ReadbackComplete>,
                      mut read: ResMut<Read>,
                      mut commands: Commands| {
                    read.0[index].get_or_insert_with(|| event.data.clone());
                    commands.entity(event.entity).try_despawn();
                },
            );
    }
    let start = Instant::now();
    while app.world().resource::<Read>().0.iter().any(Option::is_none) {
        app.update();
        assert!(
            start.elapsed() < LIMIT,
            "timed out waiting for the readback"
        );
    }
    let data = app.world_mut().remove_resource::<Read>().unwrap().0;

    // Drop each row's padding and decode the half floats.
    let row = SIZE as usize * 8;
    let padded = row.div_ceil(256) * 256;
    data.map(|data| {
        let data = data.unwrap();
        (0..SIZE as usize)
            .flat_map(|y| data[y * padded..y * padded + row].as_chunks::<8>().0)
            .map(|pixel| {
                std::array::from_fn(|c| {
                    half_to_f32(u16::from_le_bytes([pixel[c * 2], pixel[c * 2 + 1]]))
                })
            })
            .collect()
    })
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

/// The brightness of a linear colour.
fn luminance(pixel: &[f32; 4]) -> f32 {
    0.2126 * pixel[0] + 0.7152 * pixel[1] + 0.0722 * pixel[2]
}

/// Writes `pixels` to `path` as an 8-bit sRGB PPM, after multiplying by
/// `scale`.
fn write_ppm(path: &Path, pixels: &[[f32; 4]], scale: f32) {
    let encode = |value: f32| {
        let value = (value * scale).clamp(0.0, 1.0);
        let srgb = if value <= 0.003_130_8 {
            value * 12.92
        } else {
            1.055 * value.powf(1.0 / 2.4) - 0.055
        };
        (srgb * 255.0).round() as u8
    };
    let mut bytes = format!("P6\n{SIZE} {SIZE}\n255\n").into_bytes();
    for pixel in pixels {
        bytes.extend(pixel[..3].iter().map(|&c| encode(c)));
    }
    std::fs::write(path, bytes).unwrap();
}

/// One comparison of the crate's lighting with Bevy's.
struct Case {
    /// Names the pictures written.
    name: &'static str,
    /// As [`scene`] takes it.
    extras: bool,
    /// How the impostor is baked.
    bake: BakeSettings,
    /// The roughness, reflectance and metallic the parts write into a
    /// material texture, if the bake has one. Bevy lights the impostor with
    /// them as its base material's settings.
    written: Option<[f32; 3]>,
    /// How the crate's material lights the normals, whatever the bake
    /// stored.
    lit_as: Normals,
    /// Whether the two pictures must agree in every pixel, or only on the
    /// whole.
    exact: bool,
}

/// Draws the scene for `case`, and checks the crate's picture against
/// Bevy's.
fn compare(case: Case) {
    let mut app = headless_app();
    let (impostor, mut spread) = bake(&mut app, case.bake, case.written);
    assert_eq!(
        spread.extension.material.is_some(),
        case.written.is_some(),
        "the shared material binds the material texture"
    );
    assert_eq!(
        spread.extension.normals, case.bake.normals,
        "the shared material lights normals as they were baked"
    );
    spread.extension.normals = case.lit_as;
    let mut bevy_base = spread.base.clone();
    if let Some([roughness, reflectance, metallic]) = case.written {
        bevy_base.perceptual_roughness = roughness;
        bevy_base.reflectance = reflectance;
        bevy_base.metallic = metallic;
    }
    let (name, extras) = (case.name, case.extras);
    let scene = scene(&mut app, &impostor, extras, spread, bevy_base);

    // Both pictures, then the scene without the impostor, then with each
    // light's shadows off in turn.
    show(&mut app, &scene, true);
    let [spread, bevy] = read(&mut app, &scene);
    show(&mut app, &scene, false);
    let [_, empty] = read(&mut app, &scene);
    show(&mut app, &scene, true);
    let unshadowed: Vec<Vec<[f32; 4]>> = (0..3)
        .map(|index| {
            shadows(&mut app, &scene, index, false);
            let [_, picture] = read(&mut app, &scene);
            shadows(&mut app, &scene, index, true);
            picture
        })
        .collect();

    // Save the pictures and their difference, ten times brighter.
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("procgena_impostor_lit");
    std::fs::create_dir_all(&folder).unwrap();
    let brightest = bevy.iter().map(luminance).fold(0.0, f32::max);
    write_ppm(
        &folder.join(format!("{name}_bevy.ppm")),
        &bevy,
        1.0 / brightest,
    );
    write_ppm(
        &folder.join(format!("{name}_crate.ppm")),
        &spread,
        1.0 / brightest,
    );
    let difference: Vec<[f32; 4]> = bevy
        .iter()
        .zip(&spread)
        .map(|(b, s)| std::array::from_fn(|c| (b[c] - s[c]).abs()))
        .collect();
    write_ppm(
        &folder.join(format!("{name}_difference.ppm")),
        &difference,
        10.0 / brightest,
    );
    println!("pictures in {}", folder.display());

    // The impostor's pixels: where drawing it changes the picture.
    let covered: Vec<usize> = (0..bevy.len())
        .filter(|&i| (0..3).any(|c| (bevy[i][c] - empty[i][c]).abs() > 1e-3))
        .collect();
    assert!(
        covered.len() > 5_000,
        "the impostor covers only {} pixels",
        covered.len()
    );

    // The test sees something only if each light shadows part of the
    // impostor and leaves part of it lit.
    for (index, light) in ["directional", "point", "spot"].into_iter().enumerate() {
        let shadowed = covered
            .iter()
            .filter(|&&i| luminance(&unshadowed[index][i]) > luminance(&bevy[i]) * 1.05 + 1e-3)
            .count();
        println!(
            "{light} light: shadows {shadowed} of {} pixels",
            covered.len()
        );
        assert!(
            shadowed > 100,
            "the {light} light shadows only {shadowed} of the impostor's pixels"
        );
        assert!(
            shadowed + 100 < covered.len(),
            "the {light} light shadows nearly all of the impostor"
        );
    }

    // Every pixel: within half-float rounding, one part in 500 of the
    // larger value, or 1e-4 for dark pixels. The impostor's roughness of
    // 0.9 makes the sphere test's allowance for the peak of a sharp
    // highlight negligible here.
    let mut worst = (0.0f32, 0, [0.0f32; 3], [0.0f32; 3]);
    for (i, (b, s)) in bevy.iter().zip(&spread).enumerate() {
        for c in 0..3 {
            let difference = (b[c] - s[c]).abs();
            let allowed = 2e-3 * b[c].abs().max(s[c].abs()) + 1e-4;
            let share = difference / allowed;
            if share > worst.0 {
                worst = (share, i, [b[0], b[1], b[2]], [s[0], s[1], s[2]]);
            }
        }
    }
    let (share, at, b, s) = worst;
    println!(
        "worst pixel ({}, {}): {share:.2} of the allowance, Bevy {b:?}, crate {s:?}",
        at % SIZE as usize,
        at / SIZE as usize
    );

    // How far each covered pixel's brightness is from Bevy's.
    let mut ratios: Vec<f32> = covered
        .iter()
        .map(|&i| (luminance(&spread[i]) + 1e-4) / (luminance(&bevy[i]) + 1e-4))
        .collect();
    ratios.sort_by(f32::total_cmp);
    let median = ratios[ratios.len() / 2];
    let outside = ratios.iter().filter(|r| (*r - 1.0).abs() > 0.05).count();
    println!(
        "brightness against Bevy's: median {median:.4}, {outside} of {} pixels more than 5% off",
        ratios.len()
    );
    if case.exact {
        assert!(share <= 1.0, "the impostor's lighting differs from Bevy's");
    } else {
        assert!(
            ratios.iter().all(|r| r.is_finite()),
            "a pixel is not a number"
        );
        assert!(
            (median - 1.0).abs() < 0.01,
            "the brightness moved on the whole"
        );
        assert!(
            outside * 20 < ratios.len(),
            "more than one pixel in 20 is more than 5% off"
        );
    }
}

/// The baker's usual layout, with unit normals.
const UNIT: BakeSettings = BakeSettings::new(8, 256).with_normals(Normals::Unit);

#[test]
#[ignore = "requires a GPU"]
fn unit_impostors_are_lit_as_bevy_lights_them() {
    compare(Case {
        name: "lights",
        extras: false,
        bake: UNIT,
        written: None,
        lit_as: Normals::Unit,
        exact: true,
    });
}

#[test]
#[ignore = "requires a GPU"]
fn unit_impostors_take_environment_light_and_contact_shadows_as_bevy_gives_them() {
    compare(Case {
        name: "extras",
        extras: true,
        bake: UNIT,
        written: None,
        lit_as: Normals::Unit,
        exact: true,
    });
}

/// Roughness, reflectance and metallic that 8-bit texels hold exactly.
const WRITTEN: [f32; 3] = [204.0 / 255.0, 102.0 / 255.0, 0.0];

#[test]
#[ignore = "requires a GPU"]
fn material_textures_are_lit_as_bevy_lights_their_values() {
    compare(Case {
        name: "material",
        extras: true,
        bake: BakeSettings::new(8, 256).with_material(),
        written: Some(WRITTEN),
        lit_as: Normals::Unit,
        exact: true,
    });
}

/// With averaged normals the crate lights each texel as the spread of
/// surfaces it stands for, which Bevy can't; the test object's surfaces
/// are smooth, so it must stay close to Bevy's lighting.
#[test]
#[ignore = "requires a GPU"]
fn material_textures_and_averaged_normals_are_drawn_together() {
    let bake = BakeSettings::new(8, 256).with_material();
    assert_eq!(bake.normals, Normals::Averaged);
    compare(Case {
        name: "averaged",
        extras: true,
        bake,
        written: Some(WRITTEN),
        lit_as: Normals::Averaged,
        exact: false,
    });
}
