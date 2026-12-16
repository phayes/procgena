//! Create wind-animated bark and leaf materials, load textures, and style trellis wires.

use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::math::Vec3;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;
use procgena_core_bevy::instanced::attached_vertex;
use procgena_impostor::{BakeOutput, instance_buffer_layout, use_bake_shader};
use procgena_tree::procgena_fruit::FruitMaterial;
use procgena_tree::{
    BarkMap, BarkMaterial, BarkOptions, BarkUvMode, LeafMap, LeafMaterial, LeafOptions,
    TextureCompression, TextureSize, TrellisMaterial, TrellisOptions, WindParams,
    bark_texture_path, leaf_has_normal_map, leaf_texture_path,
};

use crate::mesh::ATTRIBUTE_WIND;

/// Vertex shader for drawing wind-animated trees in the main render pass.
pub(crate) const TREE_SHADER: &str = "embedded://procgena_tree_bevy/shaders/tree.wesl";
/// Vertex shader that keeps depth, shadows and deferred rendering aligned with wind motion.
pub(crate) const TREE_PREPASS_SHADER: &str =
    "embedded://procgena_tree_bevy/shaders/tree_prepass.wesl";

/// Input slot for [`ATTRIBUTE_WIND`], after Bevy's vertex attribute slots 0–7.
const WIND_LOCATION: u32 = 8;

/// A [`StandardMaterial`] with tree wind animation.
///
/// Use meshes from [`bark_mesh`](crate::bark_mesh), [`leaf_mesh`](crate::leaf_mesh)
/// or [`cluster_mesh`](crate::cluster_mesh), or supply [`ATTRIBUTE_WIND`] yourself.
/// Skinning (joint animation) and morph targets are not supported.
pub type TreeMaterial = ExtendedMaterial<StandardMaterial, WindExtension>;

/// Adds wind animation to a [`TreeMaterial`].
///
/// [`TreePlugin`](crate::TreePlugin) updates every tree material from the
/// global [`Wind`](crate::Wind) resource, including materials you create yourself.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
#[bind_group_data(WindKey)]
pub struct WindExtension {
    /// Controls the direction, speed and amount of tree movement.
    #[uniform(100)]
    pub wind: WindUniform,
    /// What a bake copy of the material draws instead of lit colour; see
    /// [`bake_copy`]. Ordinary materials draw lit colour.
    #[reflect(ignore)]
    pub(crate) bake: BakeOutput,
}

/// A copy of `material` for an impostor bake: still, and drawing `output`
/// instead of lit colour. See [`procgena_impostor`] for how bakes use it.
pub fn bake_copy(material: &TreeMaterial, output: BakeOutput) -> TreeMaterial {
    let mut copy = material.clone();
    copy.extension.wind = WindUniform::from(WindParams {
        strength: Vec3::ZERO,
        ..WindParams::default()
    });
    copy.extension.bake = output;
    copy
}

/// The pipeline variant a [`TreeMaterial`] is drawn with. Bevy builds one
/// pipeline per distinct key; you never need to create one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct WindKey {
    /// Whether the pipeline draws grove trees: many trees from one mesh, each
    /// naming its own mesh record through an extra per-tree vertex input.
    pub(crate) grove: bool,
    /// Whether the pipeline draws fruit or flowers attached to trees, each
    /// naming its tree's mesh record and its place on the tree.
    pub(crate) attached: bool,
    /// What a bake copy draws instead of lit colour.
    pub(crate) bake: BakeOutput,
}

impl From<&WindExtension> for WindKey {
    fn from(extension: &WindExtension) -> Self {
        // Materials are always created for single trees; groves and attached
        // fruit ask for their pipelines with `grove` or `attached` set.
        Self {
            grove: false,
            attached: false,
            bake: extension.bake,
        }
    }
}

/// Wind settings in the GPU-compatible layout used by the tree shaders.
///
/// Convert from [`WindParams`] with `WindUniform::from(params)`.
#[derive(ShaderType, Reflect, Debug, Clone, Copy, PartialEq)]
pub struct WindUniform {
    /// Direction and amount of movement in tree coordinates; see [`WindParams::strength`].
    pub strength: Vec3,
    /// Animation speed; larger values mean faster movement. See [`WindParams::frequency`].
    pub frequency: f32,
    /// Distance over which wind varies; must be nonzero. See [`WindParams::scale`].
    pub scale: f32,
    /// Trunk movement multiplier; zero keeps the trunk still. See [`WindParams::trunk_bend`].
    pub trunk_bend: f32,
    /// Branch movement multiplier; zero disables branch sway. See [`WindParams::branch_sway`].
    pub branch_sway: f32,
}

impl From<WindParams> for WindUniform {
    fn from(params: WindParams) -> Self {
        Self {
            strength: params.strength,
            frequency: params.frequency,
            scale: params.scale,
            trunk_bend: params.trunk_bend,
            branch_sway: params.branch_sway,
        }
    }
}

impl Default for WindUniform {
    fn default() -> Self {
        WindParams::default().into()
    }
}

impl MaterialExtension for WindExtension {
    fn vertex_shader() -> ShaderRef {
        TREE_SHADER.into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        TREE_PREPASS_SHADER.into()
    }

    fn deferred_vertex_shader() -> ShaderRef {
        TREE_PREPASS_SHADER.into()
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // Bake copies draw base colour or normals in the forward pass.
        use_bake_shader(descriptor, key.bind_group_data.bake);

        // Ecotope trees read their mesh record index and dither from a second,
        // per-instance vertex buffer, laid out as for instanced impostors so
        // a grove feeds both from one buffer.
        if key.bind_group_data.attached {
            attached_vertex(descriptor);
        } else if key.bind_group_data.grove {
            descriptor.vertex.shader_defs.push("GROVE".into());
            descriptor.vertex.buffers.push(instance_buffer_layout());
        }

        // Add the wind input to the vertex attributes selected by Bevy for this render pass.
        let wind = layout
            .0
            .get_layout(&[ATTRIBUTE_WIND.at_shader_location(WIND_LOCATION)])?;
        descriptor.vertex.buffers[0]
            .attributes
            .extend(wind.attributes);
        Ok(())
    }
}

/// The colour, surface detail and roughness images for one bark kind at one size.
#[derive(Debug, Clone, PartialEq)]
pub struct BarkTextures {
    /// Bark colour image, interpreted as sRGB colour.
    pub color: Handle<Image>,
    /// Surface detail normal map, using OpenGL directions and linear colour space.
    pub normal: Handle<Image>,
    /// Roughness map, with the same value in every channel and linear colour space.
    pub roughness: Handle<Image>,
}

impl BarkTextures {
    /// Requests the colour, normal and roughness images for a bark kind.
    ///
    /// `root` is a folder relative to Bevy's asset directory, such as a copy of the
    /// repository's `assets/textures` folder. The files are loaded from
    /// `<root>/<path>`, where `path` comes from [`bark_texture_path`]. Use
    /// [`BarkOptions::kind`] for `kind`; see [`procgena_tree::BARK_KINDS`] for available
    /// names. UASTC files need Bevy's `basis-universal` feature. Images repeat across
    /// the bark and load in the background; the returned handles do not mean
    /// loading is complete.
    pub fn load(
        asset_server: &AssetServer,
        root: &str,
        kind: &str,
        size: TextureSize,
        compression: TextureCompression,
    ) -> Self {
        let load = |map: BarkMap| {
            let path = bark_texture_path(kind, size, map, compression);
            load_repeating(asset_server, format!("{root}/{path}"), map.is_srgb())
        };
        Self {
            color: load(BarkMap::Color),
            normal: load(BarkMap::Normal),
            roughness: load(BarkMap::Roughness),
        }
    }
}

/// Image handles for a leaf kind's colour and optional surface lighting detail.
/// Pass these to [`leaf_material`] to texture the leaf mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct LeafTextures {
    /// sRGB colour image with alpha transparency defining the leaf or branch outline.
    pub color: Handle<Image>,
    /// Optional OpenGL (+Y) normal map, read as linear data, for lighting detail
    /// without extra geometry. [`Self::load`] sets this to `None` when
    /// [`leaf_has_normal_map`] returns false.
    pub normal: Option<Handle<Image>>,
}

impl LeafTextures {
    /// Starts loading a leaf kind's colour image and its normal map, if available.
    ///
    /// Use a name from [`procgena_tree::LEAF_KINDS`], usually [`LeafOptions::kind`].
    /// `root` is relative to Bevy's asset directory: use `"textures"` for files
    /// in `assets/textures/`. Paths below it come from [`leaf_texture_path`].
    /// Colour loads as sRGB; normal maps load as linear data.
    ///
    /// UASTC files require Bevy's `basis-universal` feature. Loading runs in the
    /// background, so returned handles do not mean the images are ready to draw.
    pub fn load(
        asset_server: &AssetServer,
        root: &str,
        kind: &str,
        compression: TextureCompression,
    ) -> Self {
        let load = |map| load_leaf_map(asset_server, root, kind, map, compression);
        Self {
            color: load(LeafMap::Color),
            normal: leaf_has_normal_map(kind).then(|| load(LeafMap::Normal)),
        }
    }
}

/// Starts loading one leaf image under `root`, using sRGB for colour images
/// and linear data for normal maps.
fn load_leaf_map(
    asset_server: &AssetServer,
    root: &str,
    kind: &str,
    map: LeafMap,
    compression: TextureCompression,
) -> Handle<Image> {
    let srgb = map.is_srgb();
    asset_server
        .load_builder()
        .with_settings(move |settings: &mut ImageLoaderSettings| settings.is_srgb = srgb)
        .load(format!(
            "{root}/{}",
            leaf_texture_path(kind, map, compression)
        ))
}

/// Requests an image with linear filtering and repetition in both texture directions.
fn load_repeating(asset_server: &AssetServer, path: String, srgb: bool) -> Handle<Image> {
    asset_server
        .load_builder()
        .with_settings(move |settings: &mut ImageLoaderSettings| {
            settings.is_srgb = srgb;
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                ..ImageSamplerDescriptor::linear()
            });
        })
        .load(path)
}

/// Creates a bark material with the requested appearance and initial wind settings.
///
/// Supply textures matching [`BarkOptions::kind`]. They are used only when
/// [`BarkOptions::textured`] is enabled; otherwise the bark uses its tint alone.
/// The normal map adds lighting detail without extra geometry. Keep the default
/// [`BarkUvMode::Continuous`] to use it. With [`BarkUvMode::Mirrored`], the material
/// omits the normal map to avoid reversed lighting detail on every other branch
/// section. Pair this material with [`bark_mesh`](crate::bark_mesh) for texture
/// repeat and flat shading.
/// [`TreePlugin`](crate::TreePlugin) replaces `wind` with the global [`Wind`](crate::Wind).
pub fn bark_material(
    bark: &BarkOptions,
    textures: Option<&BarkTextures>,
    wind: WindParams,
) -> TreeMaterial {
    let settings = BarkMaterial::new(bark);
    let [r, g, b] = settings.base_color;
    let mut base = StandardMaterial {
        base_color: Color::linear_rgb(r, g, b),
        metallic: settings.metallic,
        perceptual_roughness: settings.roughness,
        ..default()
    };
    if let Some(textures) = textures.filter(|_| settings.textured) {
        base.base_color_texture = Some(textures.color.clone());
        base.metallic_roughness_texture = Some(textures.roughness.clone());
        if bark.uv_mode == BarkUvMode::Continuous {
            base.normal_map_texture = Some(textures.normal.clone());
        }
    }
    TreeMaterial {
        base,
        extension: WindExtension {
            wind: wind.into(),
            bake: BakeOutput::None,
        },
    }
}

/// Creates a two-sided leaf material with the supplied appearance and initial wind.
///
/// Pass textures matching [`LeafOptions::kind`]. The colour image’s alpha and
/// [`LeafOptions::alpha_test`] define the cutout outline; without an image, cards
/// are solid rectangles. For a normal map, use [`leaf_mesh`](crate::leaf_mesh)
/// to supply the tangents that orient its lighting detail.
/// With [`LeafOptions::rounded_normals`], back faces keep the front’s lighting
/// direction for a softer canopy appearance.
/// [`TreePlugin`](crate::TreePlugin) replaces `wind` with the global [`Wind`](crate::Wind).
pub fn leaf_material(
    leaves: &LeafOptions,
    textures: Option<&LeafTextures>,
    wind: WindParams,
) -> TreeMaterial {
    let settings = LeafMaterial::new(leaves);
    let [r, g, b] = settings.base_color;
    let base = StandardMaterial {
        base_color: Color::linear_rgb(r, g, b),
        base_color_texture: textures.map(|t| t.color.clone()),
        normal_map_texture: textures.and_then(|t| t.normal.clone()),
        alpha_mode: AlphaMode::Mask(settings.alpha_cutoff),
        metallic: settings.metallic,
        perceptual_roughness: settings.roughness,
        cull_mode: (!settings.double_sided).then_some(Face::Back),
        double_sided: settings.double_sided && !settings.rounded_normals,
        ..default()
    };
    TreeMaterial {
        base,
        extension: WindExtension {
            wind: wind.into(),
            bake: BakeOutput::None,
        },
    }
}

/// Creates a wind-animated fruit material. Pair it with
/// [`cluster_mesh`](crate::cluster_mesh): the colour comes from the mesh's
/// vertex colours. Both sides of each triangle are visible.
/// [`TreePlugin`](crate::TreePlugin) replaces `wind` with the global [`Wind`](crate::Wind).
pub fn fruit_material(wind: WindParams) -> TreeMaterial {
    let settings = FruitMaterial::FRUIT;
    vertex_color_material(
        settings.metallic,
        settings.roughness,
        settings.double_sided,
        wind,
    )
}

/// Creates a wind-animated flower material. Pair it with
/// [`cluster_mesh`](crate::cluster_mesh): the colour comes from the mesh's
/// vertex colours. Both sides of each triangle are visible.
/// [`TreePlugin`](crate::TreePlugin) replaces `wind` with the global [`Wind`](crate::Wind).
pub fn flower_material(wind: WindParams) -> TreeMaterial {
    let settings = FruitMaterial::FLOWER;
    vertex_color_material(
        settings.metallic,
        settings.roughness,
        settings.double_sided,
        wind,
    )
}

/// Builds an untextured, white-based material whose colour comes from vertex colours.
fn vertex_color_material(
    metallic: f32,
    roughness: f32,
    double_sided: bool,
    wind: WindParams,
) -> TreeMaterial {
    let base = StandardMaterial {
        base_color: Color::WHITE,
        metallic,
        perceptual_roughness: roughness,
        cull_mode: (!double_sided).then_some(Face::Back),
        double_sided,
        ..default()
    };
    TreeMaterial {
        base,
        extension: WindExtension {
            wind: wind.into(),
            bake: BakeOutput::None,
        },
    }
}

/// Creates a material for the support wires of a trellis. Wires remain still in the wind.
pub fn trellis_material(trellis: &TrellisOptions) -> StandardMaterial {
    let settings = TrellisMaterial::new(trellis);
    let [r, g, b] = settings.base_color;
    StandardMaterial {
        base_color: Color::linear_rgb(r, g, b),
        metallic: settings.metallic,
        perceptual_roughness: settings.roughness,
        ..default()
    }
}
