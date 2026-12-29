//! Growing one fruit or vegetable from an entity's settings, painting its
//! maps, and spawning its game-level and lower meshes.

use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use procgena_core::Quality;
use procgena_core::chain::Step;
use procgena_core::recipe::{Recipe, to_value};
use procgena_core_bevy::{LodQuality, RenderCompute, visibility_range};
use procgena_fruit::gpu::Compute;
use procgena_fruit::{OptionsError, ProduceOptions, ProduceRecipe};
use procgena_gpu::{Generator, GpuMesh, ProducePainter, Specimen, Vertex};

use crate::spawn::mesh_ranges;

/// The settings of the fruit or vegetable this entity draws. Changing or
/// replacing the component builds the piece again.
///
/// The piece rests on the entity's origin, with +Y up. To draw another
/// piece of the same kind, change
/// [`default_seed`](ProduceOptions::default_seed).
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Transform, Visibility)]
pub struct ProduceParams(pub Arc<ProduceOptions>);

impl ProduceParams {
    /// Draws a piece with `options`.
    pub fn new(options: ProduceOptions) -> Self {
        Self(Arc::new(options))
    }

    /// Draws the piece of a built-in or loaded recipe.
    pub fn recipe(recipe: &ProduceRecipe) -> Self {
        Self::new(recipe.produce.clone())
    }
}

/// One mesh step of a drawn piece, a child of the entity with
/// [`ProduceParams`].
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProducePart {
    /// The step: [`Step::Game`] or [`Step::Lower`].
    pub step: Step,
}

/// Triggered on an entity with [`ProduceParams`] after its piece was built
/// and its meshes spawned, or with the reason it couldn't be.
#[derive(EntityEvent, Debug, Clone)]
pub struct ProduceFinished {
    /// The entity whose piece was built.
    pub entity: Entity,
    /// The number of triangles of the game-level mesh, then of the lower
    /// mesh, or why the piece couldn't be built. On an error the old meshes
    /// stay.
    pub result: Result<[usize; 2], OptionsError>,
}

/// The shaders that build and paint pieces on one GPU device.
struct Shaders {
    generator: Generator,
    painter: ProducePainter,
}

/// A piece that is ready to spawn.
struct Piece {
    /// The vertices of the game-level and lower meshes, three to a triangle.
    levels: [Vec<Vertex>; 2],
    maps: procgena_gpu::Maps,
    /// Its largest extent in metres.
    size: f32,
}

/// Builds the pieces whose settings changed, replacing their meshes.
#[expect(clippy::too_many_arguments, reason = "one Bevy system")]
pub(crate) fn build_changed(
    changed: Query<(Entity, &ProduceParams, Option<&Children>), Changed<ProduceParams>>,
    parts: Query<(), With<ProducePart>>,
    quality: Option<Res<LodQuality>>,
    compute: Option<Res<RenderCompute>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let quality = quality.map_or(Quality::High, |q| q.0);
    for (entity, params, children) in &changed {
        let gpu = match &compute {
            Some(compute) => Ok(Compute::clone(compute)),
            None => Compute::headless().map_err(OptionsError::Gpu),
        };
        let piece = match gpu.and_then(|gpu| grow(&gpu, &params.0)) {
            Ok(piece) => piece,
            Err(error) => {
                commands.trigger(ProduceFinished {
                    entity,
                    result: Err(error),
                });
                continue;
            }
        };

        // Replace the old meshes.
        for child in children.into_iter().flatten() {
            if parts.contains(*child) {
                commands.entity(*child).despawn();
            }
        }

        // One child per mesh step, fading by distance for this piece's size.
        let ranges = mesh_ranges(piece.size, quality);
        let material = materials.add(material(piece.maps, &mut images));
        for (step, vertices) in [Step::Game, Step::Lower].into_iter().zip(&piece.levels) {
            let mut part = commands.spawn((
                ProducePart { step },
                Mesh3d(meshes.add(mesh(vertices))),
                MeshMaterial3d(material.clone()),
                ChildOf(entity),
            ));
            let range = &ranges[step.index()];
            if !range.is_always() {
                part.insert(visibility_range(range));
            }
        }
        commands.trigger(ProduceFinished {
            entity,
            result: Ok(piece.levels.map(|vertices| vertices.len() / 3)),
        });
    }
}

/// Builds both levels of the piece `options` and paints its maps.
fn grow(gpu: &Compute, options: &ProduceOptions) -> Result<Piece, OptionsError> {
    options.validate()?;
    let (device, queue) = (gpu.device(), gpu.queue());
    let shaders = gpu.pipeline(|device| Shaders {
        generator: Generator::new(device),
        painter: ProducePainter::default(),
    });

    // Both levels, then their vertices.
    let spec = Specimen {
        kind: ProduceRecipe::KIND,
        value: Arc::new(to_value(options)),
    };
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let game = shaders
        .generator
        .encode(device, &mut encoder, &spec)
        .map_err(OptionsError::Gpu)?;
    let lower = shaders
        .generator
        .encode_lower(device, &mut encoder, &spec)
        .map_err(OptionsError::Gpu)?
        .ok_or_else(|| OptionsError::Gpu("the piece has no lower mesh".to_owned()))?;
    queue.submit([encoder.finish()]);
    let read = |mesh: &GpuMesh| mesh.read_vertices(device, queue).map_err(OptionsError::Gpu);
    let levels = [read(&game)?, read(&lower)?];

    let maps = shaders
        .painter
        .readback(device, queue, options)
        .map_err(OptionsError::Gpu)?;
    let positions = levels[0].iter().map(|vertex| Vec3::from(vertex.position));
    let (low, high) = positions.fold((Vec3::MAX, Vec3::MIN), |(low, high), at| {
        (low.min(at), high.max(at))
    });
    Ok(Piece {
        levels,
        maps,
        size: (high - low).max_element(),
    })
}

/// A Bevy mesh of `vertices`, three to a triangle, with the tangents that
/// the normal map needs.
fn mesh(vertices: &[Vertex]) -> Mesh {
    let tangents: Vec<[f32; 4]> = vertices.as_chunks().0.iter().flat_map(tangents).collect();
    let colours: Vec<[f32; 4]> = vertices
        .iter()
        .map(|v| [v.colour[0], v.colour[1], v.colour[2], 1.0])
        .collect();
    let positions: Vec<_> = vertices.iter().map(|v| v.position).collect();
    let normals: Vec<_> = vertices.iter().map(|v| v.normal).collect();
    let uvs: Vec<_> = vertices.iter().map(|v| v.uv).collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tangents)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
}

/// The tangents of one triangle's corners. They follow U across the
/// surface, and their sign makes the bitangent follow V, as the painted
/// normals do.
fn tangents(corners: &[Vertex; 3]) -> [[f32; 4]; 3] {
    // How the surface moves with U and with V.
    let [a, b, c] = corners.map(|v| (Vec3::from(v.position), Vec2::from(v.uv)));
    let (ab, ac) = (b.0 - a.0, c.0 - a.0);
    let (du, dv) = (b.1 - a.1, c.1 - a.1);
    let turn = if du.perp_dot(dv) < 0.0 { -1.0 } else { 1.0 };
    let along_u = (ab * dv.y - ac * du.y) * turn;
    let along_v = (ac * du.x - ab * dv.x) * turn;

    corners.map(|v| {
        let normal = Vec3::from(v.normal);
        // Where the map is squeezed to a point, any direction will do.
        let tangent = along_u
            .reject_from_normalized(normal)
            .try_normalize()
            .unwrap_or_else(|| normal.any_orthonormal_vector());
        let sign = if normal.cross(tangent).dot(along_v) < 0.0 {
            -1.0
        } else {
            1.0
        };
        tangent.extend(sign).to_array()
    })
}

/// The material that draws `maps`, whose images are added to `images`. The
/// vertex colours tint it.
fn material(maps: procgena_gpu::Maps, images: &mut Assets<Image>) -> StandardMaterial {
    let mut colour = maps.albedo;
    colour.extend(maps.mips.into_iter().flatten());
    let mut add = |bytes, format| images.add(image(maps.size, bytes, format));
    let surface = add(with_levels(maps.size, maps.orm), TextureFormat::Rgba8Unorm);
    let normal = with_levels(maps.size, maps.normal);
    StandardMaterial {
        base_color_texture: Some(add(colour, TextureFormat::Rgba8UnormSrgb)),
        normal_map_texture: Some(add(normal, TextureFormat::Rgba8Unorm)),
        occlusion_texture: Some(surface.clone()),
        metallic_roughness_texture: Some(surface),
        perceptual_roughness: 1.0,
        metallic: 1.0,
        ..default()
    }
}

/// The texels of a square map `size` wide, followed by all its smaller
/// levels. Each of their texels is the mean of the four it covers, so relief
/// too fine to see flattens out instead of glittering. The map must hold
/// plain values, not sRGB colours.
fn with_levels(size: u32, mut texels: Vec<u8>) -> Vec<u8> {
    let mut width = size as usize;
    let mut start = 0;
    while width > 1 {
        let next = texels.len();
        for y in (0..width).step_by(2) {
            for x in (0..width).step_by(2) {
                let corner = start + (y * width + x) * 4;
                for channel in corner..corner + 4 {
                    let sum: u32 = [0, 4, width * 4, width * 4 + 4]
                        .map(|offset| u32::from(texels[channel + offset]))
                        .iter()
                        .sum();
                    texels.push(((sum + 2) / 4) as u8);
                }
            }
        }
        start = next;
        width /= 2;
    }
    texels
}

/// A square image `size` texels wide that repeats. `bytes` holds every
/// level, from the largest to a single texel.
fn image(size: u32, bytes: Vec<u8>, format: TextureFormat) -> Image {
    let mut image = Image::new_uninit(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = size.ilog2() + 1;
    image.data = Some(bytes);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;
    use procgena_core_bevy::AssetLibrary;
    use procgena_fruit::CutKind;

    use super::*;

    /// The results of every piece built so far.
    #[derive(Resource, Clone, Default)]
    struct Finished(Vec<Result<[usize; 2], OptionsError>>);

    /// An app that builds pieces, without a window or renderer.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<bevy::shader::Shader>()
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .init_resource::<Finished>()
            .add_plugins(crate::FruitPlugin)
            .add_observer(
                |event: On<ProduceFinished>, mut finished: ResMut<Finished>| {
                    finished.0.push(event.result.clone());
                },
            );
        app
    }

    /// The options of the built-in piece `key`, with small maps.
    fn options(app: &App, key: &str) -> ProduceOptions {
        let library = app.world().resource::<AssetLibrary>();
        let recipe = library.resolve::<ProduceRecipe>(key).unwrap();
        ProduceOptions {
            texture_size: 256,
            ..recipe.produce.clone()
        }
    }

    /// Every spawned part, game level first.
    fn parts(app: &mut App) -> Vec<(Entity, Step)> {
        let mut query = app.world_mut().query::<(Entity, &ProducePart)>();
        let mut parts: Vec<_> = query
            .iter(app.world())
            .map(|(entity, part)| (entity, part.step))
            .collect();
        parts.sort_unstable_by_key(|(_, step)| step.index());
        parts
    }

    fn finished(app: &App) -> Vec<Result<[usize; 2], OptionsError>> {
        app.world().resource::<Finished>().0.clone()
    }

    #[test]
    fn both_mesh_steps_spawn_once_and_are_replaced_on_change() {
        let mut app = app();
        let mut apple = options(&app, "apple_fruit");
        let entity = app
            .world_mut()
            .spawn(ProduceParams::new(apple.clone()))
            .id();
        app.update();
        let whole = parts(&mut app);
        assert_eq!(
            whole.iter().map(|p| p.1).collect::<Vec<_>>(),
            [Step::Game, Step::Lower]
        );
        let [game, lower] = *finished(&app)[0].as_ref().unwrap();
        assert!(game > lower && lower > 0, "{game} and {lower} triangles");

        // Cut the apple. The parts of the whole one go.
        apple.cut.kind = CutKind::Half;
        app.world_mut()
            .entity_mut(entity)
            .insert(ProduceParams::new(apple));
        app.update();
        app.update();
        let half = parts(&mut app);
        assert_eq!(half.len(), 2);
        assert!(half.iter().all(|part| !whole.contains(part)));
        assert_eq!(finished(&app).len(), 2);
    }

    /// The tangents lie along the surface, and the images hold every level.
    #[test]
    fn a_piece_has_tangents_and_painted_maps() {
        let mut app = app();
        let pear = options(&app, "pear_fruit");
        app.world_mut().spawn(ProduceParams::new(pear));
        app.update();
        let (part, _) = parts(&mut app)[0];
        let world = app.world();

        let mesh = &world.get::<Mesh3d>(part).unwrap().0;
        let mesh = world.resource::<Assets<Mesh>>().get(mesh).unwrap();
        let normals = mesh.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap();
        let normals = normals.as_float3().unwrap();
        let Some(VertexAttributeValues::Float32x4(tangents)) =
            mesh.attribute(Mesh::ATTRIBUTE_TANGENT)
        else {
            panic!("no tangents")
        };
        assert_eq!(normals.len(), tangents.len());
        for (normal, tangent) in normals.iter().zip(tangents) {
            let tangent = Vec4::from(*tangent);
            assert!((tangent.xyz().length() - 1.0).abs() < 1e-3);
            assert!(tangent.xyz().dot(Vec3::from(*normal)).abs() < 1e-3);
            assert_eq!(tangent.w.abs(), 1.0);
        }

        let material = &world
            .get::<MeshMaterial3d<StandardMaterial>>(part)
            .unwrap()
            .0;
        let material = world.resource::<Assets<StandardMaterial>>().get(material);
        let material = material.unwrap();
        let images = world.resource::<Assets<Image>>();
        let bytes = |handle: &Option<Handle<Image>>| {
            let image = images.get(handle.as_ref().unwrap()).unwrap();
            assert_eq!(image.width(), 256);
            image.data.as_ref().unwrap().len()
        };
        let full = 256 * 256 * 4;
        let levels: usize = (0..=8).map(|level| full >> (2 * level)).sum();
        assert_eq!(bytes(&material.base_color_texture), levels);
        assert_eq!(bytes(&material.normal_map_texture), levels);
        assert_eq!(bytes(&material.metallic_roughness_texture), levels);
    }

    #[test]
    fn smaller_levels_hold_the_means() {
        // The red of a map four texels wide: a different value in each quarter.
        let red = [0, 4, 100, 100, 8, 12, 100, 100, 40, 40, 7, 7, 40, 40, 7, 9];
        let texels = red.iter().flat_map(|red| [*red, 0, 0, 255]).collect();
        let levels = with_levels(4, texels);
        let smaller: Vec<_> = levels.chunks(4).skip(16).collect();
        let reds: Vec<_> = smaller.iter().map(|texel| texel[0]).collect();
        assert_eq!(reds, [6, 100, 40, 8, 39]);
        assert!(smaller.iter().all(|texel| texel[1..] == [0, 0, 255]));
    }

    #[test]
    fn invalid_settings_report_an_error_and_keep_the_old_piece() {
        let mut app = app();
        let mut lemon = options(&app, "lemon_fruit");
        let entity = app
            .world_mut()
            .spawn(ProduceParams::new(lemon.clone()))
            .id();
        app.update();
        let before = parts(&mut app);

        lemon.ageing = 2.0;
        app.world_mut()
            .entity_mut(entity)
            .insert(ProduceParams::new(lemon));
        app.update();
        app.update();
        let results = finished(&app);
        assert_eq!(results.len(), 2);
        assert!(matches!(
            &results[1],
            Err(OptionsError::InvalidSetting { field, .. }) if field == "ageing"
        ));
        assert_eq!(parts(&mut app), before);
    }

    /// On a flat square whose V runs down, the bitangent runs down too, and
    /// also where the map is mirrored.
    #[test]
    fn the_bitangent_follows_v() {
        for mirror in [1.0, -1.0] {
            let corner = |x: f32, y: f32| Vertex {
                position: [x, -y, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [x * mirror, y],
                ..Vertex::default()
            };
            let corners = [corner(0.0, 0.0), corner(0.0, 1.0), corner(1.0, 1.0)];
            for tangent in tangents(&corners) {
                let tangent = Vec4::from(tangent);
                assert_eq!(tangent.xyz(), Vec3::X * mirror);
                assert_eq!(Vec3::Z.cross(tangent.xyz()) * tangent.w, Vec3::NEG_Y);
            }
        }
    }
}
