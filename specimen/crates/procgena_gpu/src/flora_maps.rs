//! Procedural material generation for TreeGen specimens.
mod barks;
mod blooms;
mod cut_ends;
mod flowers;
mod harvest;
mod leaflets;
mod lobes;
mod outlines;
mod pinnules;
mod profile;
mod shrub_heads;
mod sprays;
pub(crate) use blooms::{bloom, blooms};
pub(crate) use flowers::{Truss, flower};
pub(crate) use harvest::{VERSIONS as HARVEST_VERSIONS, harvest};
pub(crate) use leaflets::toothed;
pub(crate) use lobes::lobes;
pub(crate) use outlines::{has_bites, native_teeth};
use outlines::{marks, native_form};
pub(crate) use pinnules::pinnules;
use procgena_flora::{FloraOptions, Maps, srgb};
use procgena_texture::Pattern;
pub use procgena_texture::TextureOptions;
pub(crate) use profile::{Blossom, blossom, cleft};
use shrub_heads::petal_colour;
pub(crate) use shrub_heads::{OUTER_SHARE, PER_CENTIMETRE, shrub_heads};
pub(crate) use sprays::sprayed_leaves;
use std::sync::OnceLock;
use wgpu::{util::DeviceExt, *};

pub struct GpuMaps {
    pub size: u32,
    pub albedo: Texture,
    pub normal: Texture,
    pub orm: Texture,
    pub detail: Texture,
}

/// The width and height of a plant's bark or foliage maps, in pixels.
///
/// `bark` is the texture that `o.bark_texture` names, or `None` to use the
/// species bark. It sets the bark map's size; foliage ignores it.
pub fn size(o: &FloraOptions, bark: Option<&TextureOptions>, foliage: bool) -> u32 {
    if !foliage && let Some(texture) = bark {
        return texture.resolution;
    }
    let r = &o.recipe;
    if !foliage && r.bark_resolution != 0 {
        r.bark_resolution
    } else {
        r.resolution
    }
}

/// The width and height in pixels of the maps for the wood that shows where the plant's stems
/// are cut, or `None` if nothing is cut.
#[must_use]
pub fn cut_size(o: &FloraOptions) -> Option<u32> {
    cut_ends::size(o)
}

/// The recipe that a plant's maps show, from the one that was saved: the plant on its day, with
/// modelled leaves in place of an authored card if it uses sprigs.
fn drawn(r: &procgena_flora::Recipe) -> procgena_flora::Recipe {
    r.on_its_day().with_modelled_card()
}

/// At 4x4 each quadrant still has an independent 2x2 footprint. Sampling
/// the final levels of a mixed atlas turns green leaves the colour of its
/// fruit or flowers. Keep all mip levels for downloads and coverage tests.
///
/// `bark` is as for [`size`].
pub fn last_albedo_mip(o: &FloraOptions, bark: Option<&TextureOptions>, foliage: bool) -> u32 {
    let last = size(o, bark, foliage).max(1).ilog2();
    let recipe = drawn(&o.recipe);
    let blossom = profile::blossom(&recipe);
    if foliage && matches!(blossom, Some(Blossom::Blooms | Blossom::Petals)) {
        // These pictures of petals fill their quadrants to the edge, beside those of stalks, so
        // more of them mixes with the greens around them.
        last.saturating_sub(4)
    } else if foliage && (blossom.is_some() || profile::organ(&recipe) != 0) {
        last.saturating_sub(2)
    } else {
        last
    }
}
/// Whether the plant's foliage maps hold the skin of a cactus, which repeats along its stems.
///
/// Sample such maps with [`AddressMode::Repeat`] along U. Its vertices have U coordinates above 1.
pub fn repeats(r: &procgena_flora::Recipe) -> bool {
    procgena_flora::plan::plan(&r.species)
        .and_then(|plan| plan.layout.as_ref())
        .is_some_and(|layout| layout.cactus)
}

/// The words of the paint settings buffer for `o`. `bark` is as for [`size`].
pub(crate) fn settings(o: &FloraOptions, bark: Option<&TextureOptions>, foliage: bool) -> Vec<u32> {
    // The same pattern, seed and frequency drive the trunk displacement
    // and its painted relief. Organ classification and seasonal colour
    // come from the host even when the bark is a separate texture recipe.
    let target = if foliage {
        Target::Foliage
    } else {
        Target::Trunk
    };
    if !foliage && let Some(s) = bark {
        return paint_words(&s.paint_settings(), target, Some(s), false, &o.recipe);
    }
    paint_words(o, target, None, false, &o.recipe)
}

/// What paint settings are for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    /// The bark maps.
    Bark,
    /// The leaf, flower and fruit maps.
    Foliage,
    /// The relief of the bark on the mesh of the trunk. It keeps the shape that the bark grew
    /// with when the plant dies or burns.
    Trunk,
}

fn paint_buffer(
    d: &Device,
    o: &FloraOptions,
    target: Target,
    surface: Option<&TextureOptions>,
    height: bool,
    host: &procgena_flora::Recipe,
) -> Buffer {
    d.create_buffer_init(&util::BufferInitDescriptor {
        label: Some("Flora painter settings"),
        contents: bytemuck::cast_slice(&paint_words(o, target, surface, height, host)),
        usage: BufferUsages::STORAGE,
    })
}

// `o` is the recipe as it was saved. The paint is for the plant on its day.
fn paint_words(
    o: &FloraOptions,
    target: Target,
    surface: Option<&TextureOptions>,
    height: bool,
    host: &procgena_flora::Recipe,
) -> Vec<u32> {
    let foliage = target == Target::Foliage;
    let [r, host] = &[drawn(&o.recipe), drawn(host)];
    let species = |s: &str| match s {
        "Douglas Fir" => 1,
        "Salal" => 2,
        "Western Sword Fern" => 3,
        _ => 0,
    };
    let leaf = if r.leaf_source == "native" || r.leaf_source.is_empty() {
        &r.species
    } else {
        &r.leaf_source
    };
    // Plants of a recipe share their sprigs and the pictures on them, whatever their own seed.
    let seed = if foliage && r.uses_sprigs() {
        procgena_core::sprig_root(o.base_seed)
    } else {
        o.default_seed
    };
    let mut words = vec![
        seed,
        size(o, None, foliage),
        species(&r.species),
        species(leaf),
        0,
        u32::from(r.detail == "closeup"),
        match r.variant.as_str() {
            "sparse" => 1,
            "lush" => 2,
            "dry" => 3,
            "unfurling" => 4,
            _ => 0,
        },
        u32::from(foliage),
    ];
    words.extend(
        [
            r.height,
            r.spread * procgena_flora::plan::reach(&r.species),
            r.lean,
            r.variation,
            r.groove_scale,
            r.groove_depth,
            r.grain_lean,
            r.scars,
            r.weathering,
            r.roughness,
            r.ridges,
            r.lichen,
            r.leaf_bend.unwrap_or(-1.),
            r.leaf_ribs.unwrap_or(-1.),
            r.leaf_lobes.unwrap_or(-1.),
            r.lobe_depth.unwrap_or(-1.),
            r.leaf_teeth.unwrap_or(-1.),
            r.vein_width,
            r.veins,
            r.spots,
            r.leaf_roughness,
            r.leaf_size,
            r.leaf_width.unwrap_or(-1.),
            r.leaf_opacity,
        ]
        .map(|v| (v as f32).to_bits()),
    );
    let petals = petal_colour(r);
    let tips = petals.as_deref().unwrap_or(&r.tips);
    for c in [&r.leaf, &r.bark, tips] {
        words.extend(srgb(c).map(|v| (v as f32).to_bits()));
        words.push(0);
    }
    let autumn = if host.turns_in_autumn() {
        host.autumn
    } else {
        0.
    };
    words[43] = (autumn as f32).to_bits();
    words.extend(srgb(&host.autumn_colour).map(|v| (v as f32).to_bits()));
    words.push(u32::from(r.shape == "bloom" && r.organ == "native"));
    // The original TreeGen settings end at word 48. Keep vec3 fields
    // aligned to four words, even when the plant needs no surface override.
    words.extend([
        surface.map_or(0, |s| s.pattern as u32),
        u32::from(height),
        0,
        0,
    ]);
    if let Some(s) = surface {
        words.extend(s.accent.map(f32::to_bits));
        words.push(s.contrast.to_bits());
        words.extend(s.highlight.map(f32::to_bits));
        words.extend(
            [
                s.grain,
                s.coverage,
                s.cracks,
                s.roughness_variation,
                s.occlusion_strength,
                s.occlusion_bias,
                s.height_center,
                s.height_contrast,
                s.aspect,
            ]
            .map(f32::to_bits),
        );
    }
    words.resize(68, 0);
    let joined = foliage && crate::flora::joins_leaflets(o);
    let weathered = target != Target::Trunk;
    profile::pack(host, joined, weathered, &mut words);

    // `BarkForm` holds vectors, so it starts at a multiple of four words and ends at one.
    words.resize(words.len().next_multiple_of(4), 0);
    let charred = surface.is_none() && r.habit == "charred" && weathered;
    let mut bark = barks::bark(r, if charred { "plate" } else { &r.bark_type });
    if surface.is_some_and(|s| matches!(s.pattern, Pattern::Smooth | Pattern::Lenticel)) {
        bark = bark.softened();
    }
    if surface.is_none() {
        words[12..14].copy_from_slice(&bark.groove.map(f32::to_bits));
    }
    words.extend(bark.words());
    words
}

/// The settings and base seed of `o` as one line of text, for the name of a map painted for it.
/// Read them back with [`plant_of_key`].
#[must_use]
pub fn plant_key(o: &FloraOptions) -> String {
    let settings = serde_json::to_string(o).expect("a plant's settings are plain data");
    format!("{}/{settings}", o.base_seed)
}

/// The plant that a key from [`plant_key`] describes.
///
/// # Errors
///
/// When `key` isn't such a key.
pub fn plant_of_key(key: &str) -> Result<FloraOptions, String> {
    let (base_seed, settings) = key
        .split_once('/')
        .ok_or("a plant's key has no base seed")?;
    let base_seed = base_seed
        .parse()
        .map_err(|e| format!("a plant's key has a bad base seed: {e}"))?;
    let options: FloraOptions = serde_json::from_str(settings).map_err(|e| e.to_string())?;
    Ok(FloraOptions {
        base_seed,
        ..options
    })
}

/// Everything that a plant's bark or foliage maps depend on. Two plants with equal keys have
/// identical maps, even if their other settings differ.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PaintKey {
    part: Part,
    species: String,
    // These choose the shader that paints.
    asset: String,
    shape: String,
    tunnels: Option<u32>,
    last_mip: u32,
    settings: Vec<u32>,
}

/// Which of a plant's maps to paint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Part {
    Bark,
    Foliage,
    /// Only the leaf and stem tissue in the foliage maps of a fern or field plant.
    Swatch,
}

/// The key of the maps that [`Painter::encode`] paints for `o`'s foliage or bark, to tell
/// whether a change of settings needs new ones.
///
/// Returns `None` for maps that may depend on any setting: the foliage of ferns and field
/// plants, which holds pictures of the whole plant, and bark that comes from a separate
/// texture. For the first of these, [`swatch_key`] may have a key.
#[must_use]
pub fn paint_key(o: &FloraOptions, foliage: bool) -> Option<PaintKey> {
    if foliage && holds_pictures(&drawn(&o.recipe)) || !foliage && !o.bark_texture.is_empty() {
        return None;
    }
    Some(key(o, if foliage { Part::Foliage } else { Part::Bark }))
}

/// The key of the maps that [`Painter::paint_swatch`] paints for `o`, to tell whether a change
/// of settings needs new ones.
///
/// Returns `None` for plants that have no swatch. Only ferns and field plants modelled up close
/// at the full level of detail have one.
#[must_use]
pub fn swatch_key(o: &FloraOptions) -> Option<PaintKey> {
    let r = drawn(&o.recipe);
    let close = r.detail == "closeup" && o.game_level == procgena_flora::GameLevel::Full;
    (close && holds_pictures(&r)).then(|| key(o, Part::Swatch))
}

/// Whether a plant's foliage maps hold pictures of the whole plant, for its flat cards.
fn holds_pictures(r: &procgena_flora::Recipe) -> bool {
    r.asset != "nature" && !r.planes.is_empty()
}

fn key(o: &FloraOptions, part: Part) -> PaintKey {
    let r = drawn(&o.recipe);
    let foliage = part != Part::Bark;
    let target = if foliage {
        Target::Foliage
    } else {
        Target::Bark
    };
    PaintKey {
        part,
        tunnels: barks::tunnels(&r, o.default_seed).filter(|_| !foliage),
        last_mip: last_albedo_mip(o, None, foliage),
        settings: paint_words(o, target, None, false, &o.recipe),
        species: r.species.clone(),
        asset: r.asset.clone(),
        shape: r.shape.clone(),
    }
}

/// The flower, fruit or cone in a plant's leaf pictures: the value of `organ` in
/// `flora_paint_common.wesl`, or 0 for none.
pub(crate) fn painted_organ(r: &procgena_flora::Recipe) -> u32 {
    profile::organ(r)
}

/// A fingerprint of the texture painter's shaders: it changes whenever the
/// code that paints bark, rock, end grain and the other procedural textures
/// changes.
///
/// Put it in the key of anything that keeps painted pixels, such as a baked
/// impostor, so that a painter change makes the old pixels stale. It says
/// nothing about which textures were painted; add
/// [`texture_fingerprint`] for those.
#[must_use]
pub fn painter_fingerprint() -> [u8; 8] {
    static ID: OnceLock<[u8; 8]> = OnceLock::new();
    *ID.get_or_init(|| {
        let mut hash = procgena_core::ContentHasher::new();
        for source in painter_shaders() {
            hash.write_str(source);
        }
        hash.finish().to_le_bytes()
    })
}

/// The text of every shader that the [`Painter`] paints procedural textures
/// with: bark, rock, end grain, foliage and the others, and their mipmaps.
/// The shaders for a plant's own cut stems ([`Painter::encode_cut_ends`]) and
/// swatch ([`Painter::paint_swatch`]) aren't included.
#[must_use]
pub fn painter_shaders() -> [&'static str; 4] {
    [MATERIAL, FERN, NEEDLES, MIPS]
}

/// A fingerprint of the textures `names` name, as `library` resolves them.
///
/// Each name is looked up with [`TextureOptions::find`], so a project
/// texture that shares a built-in texture's name gives a different result
/// from the built-in one. Only the full settings of each texture found are
/// hashed, not the names: the order of `names` and repeated names don't
/// matter, and editing a texture that isn't named changes nothing. A name
/// that can't be found counts as one missing texture, so it differs from
/// both an empty list and a list where it is found.
///
/// Pass the names a specimen's options use, such as those its asset kind
/// lists. Use it with [`painter_fingerprint`] in the key of anything that
/// keeps painted pixels.
///
/// Texture settings are numbers and a pattern today. If a texture recipe
/// ever names an image or other file, that file's content must be hashed
/// here too, or edits to it go unnoticed.
#[must_use]
pub fn texture_fingerprint<'a>(
    library: &procgena_core::library::Library,
    names: impl IntoIterator<Item = &'a str>,
) -> [u8; 8] {
    // Each texture's settings, or `None` for a name that isn't found, once each.
    let textures: std::collections::BTreeSet<Option<String>> = names
        .into_iter()
        .map(|name| {
            TextureOptions::find(library, name)
                .ok()
                .map(|options| serde_json::to_string(&options).expect("texture settings"))
        })
        .collect();

    // Hash them in sorted order.
    let mut hash = procgena_core::ContentHasher::new();
    hash.write_usize(textures.len());
    for texture in &textures {
        hash.write_bool(texture.is_some());
        hash.write_str(texture.as_deref().unwrap_or_default());
    }
    hash.finish().to_le_bytes()
}

/// Reuse on one device across seeds, specimens, resolution and detail changes.
/// A scene only compiles the painters for its own vegetation.
#[derive(Default)]
pub struct Painter {
    flaky: OnceLock<ComputePipeline>,
    encrusted: OnceLock<ComputePipeline>,
    aggregate: OnceLock<ComputePipeline>,
    outcrop: OnceLock<ComputePipeline>,
    breccia: OnceLock<ComputePipeline>,
    weathered_marble: OnceLock<ComputePipeline>,
    jointed: OnceLock<ComputePipeline>,
    veined_ore: OnceLock<ComputePipeline>,
    glacial: OnceLock<ComputePipeline>,
    crystals: OnceLock<ComputePipeline>,
    needle_litter: OnceLock<ComputePipeline>,
    grained: OnceLock<ComputePipeline>,
    striated: OnceLock<ComputePipeline>,
    spalled: OnceLock<ComputePipeline>,
    pumice: OnceLock<ComputePipeline>,
    cliff: OnceLock<ComputePipeline>,
    bark_finish: OnceLock<ComputePipeline>,
    rock: OnceLock<ComputePipeline>,
    facets: OnceLock<ComputePipeline>,
    end: OnceLock<ComputePipeline>,
    stem: OnceLock<ComputePipeline>,
    litter: OnceLock<ComputePipeline>,
    moss: OnceLock<ComputePipeline>,
    cap: OnceLock<ComputePipeline>,
    metal: OnceLock<ComputePipeline>,
    soil: OnceLock<ComputePipeline>,
    snow: OnceLock<ComputePipeline>,
    material: OnceLock<ShaderModule>,
    bark: OnceLock<ComputePipeline>,
    tunnelled_bark: OnceLock<ComputePipeline>,
    broadleaf: OnceLock<ComputePipeline>,
    needles: OnceLock<ComputePipeline>,
    fern: OnceLock<ComputePipeline>,
    swatch: OnceLock<ComputePipeline>,
    nature: OnceLock<ComputePipeline>,
    cactus: OnceLock<ComputePipeline>,
    cuts: OnceLock<[ComputePipeline; 2]>,
    finish: OnceLock<ComputePipeline>,
    mips: OnceLock<[ComputePipeline; 4]>,
    growth: OnceLock<crate::flora::Flora>,
    projection: OnceLock<RenderPipeline>,
    shoots: OnceLock<(ComputePipeline, RenderPipeline)>,
}

impl Painter {
    pub fn paint_texture(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        options: &TextureOptions,
    ) -> Result<GpuMaps, String> {
        self.paint_material(d, e, options, false)
    }

    /// Set `height` for triplanar materials that expect occlusion,
    /// roughness and height in RGB instead of the glTF metalness channel.
    pub fn paint_material(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        options: &TextureOptions,
        height: bool,
    ) -> Result<GpuMaps, String> {
        options.validate()?;
        encode(
            self,
            d,
            e,
            &options.paint_settings(),
            None,
            Part::Bark,
            Some(options),
            height,
        )
    }

    pub fn readback_texture(
        &self,
        d: &Device,
        q: &Queue,
        options: &TextureOptions,
    ) -> Result<Maps, String> {
        let mut encoder = d.create_command_encoder(&Default::default());
        let maps = self.paint_texture(d, &mut encoder, options)?;
        maps.download(d, q, encoder)
    }

    /// Paints and submits a plant's bark or foliage maps, returning views of
    /// the albedo, detail and normal maps, in that order. `bark` and the errors
    /// are as for [`Painter::encode`].
    pub fn paint(
        &self,
        d: &Device,
        q: &Queue,
        o: &FloraOptions,
        bark: Option<&TextureOptions>,
        foliage: bool,
    ) -> Result<[TextureView; 3], String> {
        let mut e = d.create_command_encoder(&Default::default());
        let maps = self.encode(d, &mut e, o, bark, foliage)?;
        q.submit([e.finish()]);
        Ok(maps.views(last_albedo_mip(o, bark, foliage)))
    }

    /// Records the commands that paint a plant's bark or foliage maps.
    ///
    /// `bark` is the texture that `o.bark_texture` names, or `None` when it
    /// names none or it can't be found. Bark maps are painted from it, and a
    /// fern's foliage grows its fronds with it.
    ///
    /// # Errors
    ///
    /// Fails when `o` is invalid, when `o.bark_texture` names a texture but
    /// `bark` is `None` while painting bark, or when the maps can't be
    /// painted on this device.
    pub fn encode(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        o: &FloraOptions,
        bark: Option<&TextureOptions>,
        foliage: bool,
    ) -> Result<GpuMaps, String> {
        o.validate()?;
        if !foliage && !o.bark_texture.is_empty() {
            let bark = bark.ok_or_else(|| format!("Unknown texture {}", o.bark_texture))?;
            return self.paint_texture(d, e, bark);
        }
        let part = if foliage { Part::Foliage } else { Part::Bark };
        encode(self, d, e, o, bark, part, None, false)
    }

    /// Paints and submits the swatch of leaf and stem tissue that the mesh of a fern or field
    /// plant takes its texture from up close, returning views of the albedo, detail and normal
    /// maps, in that order.
    ///
    /// These can replace the plant's foliage maps for the mesh at the full level of detail, and
    /// take much less time to paint. Don't use them for its flat cards, which show pictures of
    /// the plant that a swatch doesn't have.
    ///
    /// # Errors
    ///
    /// Fails when `o` is invalid, when the plant has no swatch (see [`swatch_key`]), or when the
    /// maps can't be painted on this device.
    pub fn paint_swatch(
        &self,
        d: &Device,
        q: &Queue,
        o: &FloraOptions,
    ) -> Result<[TextureView; 3], String> {
        let mut e = d.create_command_encoder(&Default::default());
        let maps = self.encode_swatch(d, &mut e, o)?;
        q.submit([e.finish()]);
        Ok(maps.views(last_albedo_mip(o, None, true)))
    }

    /// Records the commands of [`Painter::paint_swatch`].
    pub(crate) fn encode_swatch(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        o: &FloraOptions,
    ) -> Result<GpuMaps, String> {
        o.validate()?;
        if swatch_key(o).is_none() {
            return Err("The plant has no swatch".into());
        }
        encode(self, d, e, o, None, Part::Swatch, None, false)
    }

    /// Paints a plant's bark or foliage maps and reads them back. `bark`
    /// and the errors are as for [`Painter::encode`].
    pub fn readback(
        &self,
        d: &Device,
        q: &Queue,
        o: &FloraOptions,
        bark: Option<&TextureOptions>,
        foliage: bool,
    ) -> Result<Maps, String> {
        let mut e = d.create_command_encoder(&Default::default());
        let maps = self.encode(d, &mut e, o, bark, foliage)?;
        maps.download(d, q, e)
    }

    /// Records the commands that paint the wood that shows where a plant's stems are cut, for
    /// the triangles of material 3. Returns `None` if nothing is cut.
    ///
    /// # Errors
    ///
    /// Fails when `o` is invalid, or when the maps can't be painted on this device.
    pub fn encode_cut_ends(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        o: &FloraOptions,
    ) -> Result<Option<GpuMaps>, String> {
        o.validate()?;
        let Some(n) = cut_size(o) else {
            return Ok(None);
        };
        check_size(d, n)?;
        let ends = cut_ends::cut_ends(o, n);
        let buffer = |contents: &[u8]| {
            d.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Cut wood"),
                contents,
                usage: BufferUsages::STORAGE,
            })
        };
        let settings = buffer(bytemuck::cast_slice(&ends.settings));
        let rings = buffer(bytemuck::cast_slice(&ends.rings));
        let marks = buffer(&ends.marks);

        // Paint the slices, then take the normals and hollows from their heights.
        let maps = GpuMaps::new(d, n);
        let [colour, field] = canvases(d, n);
        let base = colour.create_view(&Default::default());
        let fields = field.create_view(&Default::default());
        let [normal, orm, detail] =
            [&maps.normal, &maps.orm, &maps.detail].map(|t| t.create_view(&Default::default()));
        let [paint, finish] = self.cuts.get_or_init(|| {
            let shader = module(d, CUTS);
            ["cut_ends", "finish_cuts"].map(|entry| kernel(d, &shader, entry))
        });
        let groups = [n.div_ceil(8); 2];
        run(
            d,
            e,
            paint,
            &[
                view(0, &base),
                view(1, &fields),
                buf(6, &settings),
                buf(7, &rings),
                buf(8, &marks),
            ],
            groups,
        );
        run(
            d,
            e,
            finish,
            &[
                view(2, &fields),
                view(3, &normal),
                view(4, &orm),
                view(5, &detail),
                buf(6, &settings),
            ],
            groups,
        );
        mips(self, d, e, &colour, &maps.albedo, true, false);
        Ok(Some(maps))
    }

    /// Paints the maps of [`Painter::encode_cut_ends`] and reads them back.
    ///
    /// # Errors
    ///
    /// As for [`Painter::encode_cut_ends`], and if the readback fails.
    pub fn readback_cut_ends(
        &self,
        d: &Device,
        q: &Queue,
        o: &FloraOptions,
    ) -> Result<Option<Maps>, String> {
        let mut e = d.create_command_encoder(&Default::default());
        let maps = self.encode_cut_ends(d, &mut e, o)?;
        maps.map(|maps| maps.download(d, q, e)).transpose()
    }
}

pub(crate) const NEEDLES: &str = include_str!(concat!(env!("OUT_DIR"), "/flora_needles.wgsl"));
const MATERIAL: &str = include_str!(concat!(env!("OUT_DIR"), "/flora_maps.wgsl"));
const MIPS: &str = include_str!(concat!(env!("OUT_DIR"), "/flora_mips.wgsl"));
const FERN: &str = include_str!(concat!(env!("OUT_DIR"), "/flora_fern_maps.wgsl"));
pub(crate) const CUTS: &str = include_str!(concat!(env!("OUT_DIR"), "/flora_cut_maps.wgsl"));
pub(crate) const SWATCH: &str = include_str!(concat!(env!("OUT_DIR"), "/flora_swatch_maps.wgsl"));
const RGBA: TextureFormat = TextureFormat::Rgba8Unorm;
const FIELD: TextureFormat = TextureFormat::Rgba16Float;

fn texture(
    d: &Device,
    n: u32,
    levels: u32,
    format: TextureFormat,
    usage: TextureUsages,
) -> Texture {
    d.create_texture(&TextureDescriptor {
        label: Some("TreeGen surface"),
        dimension: TextureDimension::D2,
        size: Extent3d {
            width: n,
            height: n,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}
fn module(d: &Device, src: &'static str) -> ShaderModule {
    d.create_shader_module(ShaderModuleDescriptor {
        label: Some("TreeGen material"),
        source: ShaderSource::Wgsl(src.into()),
    })
}
fn kernel(d: &Device, shader: &ShaderModule, entry: &'static str) -> ComputePipeline {
    d.create_compute_pipeline(&ComputePipelineDescriptor {
        label: Some(entry),
        layout: None,
        module: shader,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    })
}
fn buf(binding: u32, b: &Buffer) -> BindGroupEntry<'_> {
    BindGroupEntry {
        binding,
        resource: b.as_entire_binding(),
    }
}
fn view(binding: u32, t: &TextureView) -> BindGroupEntry<'_> {
    BindGroupEntry {
        binding,
        resource: BindingResource::TextureView(t),
    }
}
fn run(
    d: &Device,
    e: &mut CommandEncoder,
    k: &ComputePipeline,
    entries: &[BindGroupEntry],
    groups: [u32; 2],
) {
    let group = d.create_bind_group(&BindGroupDescriptor {
        label: Some("Flora painter"),
        layout: &k.get_bind_group_layout(0),
        entries,
    });
    let mut pass = e.begin_compute_pass(&Default::default());
    pass.set_pipeline(k);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(groups[0], groups[1], 1);
}

/// Records the commands that paint `o`'s maps. `bark` is the texture that
/// `o.bark_texture` names, for the fern fronds grown to paint foliage.
#[expect(clippy::too_many_arguments, reason = "one private painting entry")]
fn encode(
    painter: &Painter,
    d: &Device,
    e: &mut CommandEncoder,
    o: &FloraOptions,
    bark: Option<&TextureOptions>,
    part: Part,
    surface: Option<&TextureOptions>,
    height: bool,
) -> Result<GpuMaps, String> {
    let foliage = part != Part::Bark;
    let n = size(o, None, foliage);
    check_size(d, n)?;
    let target = if foliage {
        Target::Foliage
    } else {
        Target::Bark
    };
    let params = paint_buffer(d, o, target, surface, height, &o.recipe);
    let controls = buf(6, &params);
    let r = &drawn(&o.recipe);
    let tunnels = barks::tunnels(r, o.default_seed)
        .filter(|_| !foliage && surface.is_none())
        .map(|seed| {
            d.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Tunnels in bark"),
                contents: &barks::tunnel_ink(seed),
                usage: BufferUsages::STORAGE,
            })
        });
    let maps = GpuMaps::new(d, n);
    let [colour, field] = canvases(d, n);
    let base = colour.create_view(&Default::default());
    let fields = field.create_view(&Default::default());
    let shader = painter.material.get_or_init(|| module(d, MATERIAL));
    let pipeline = if !foliage {
        use Pattern::*;
        let (cache, entry) = match surface.map_or(Bark, |s| s.pattern) {
            Flaky => (&painter.flaky, "surface_flaky"),
            Encrusted => (&painter.encrusted, "surface_encrusted"),
            Aggregate => (&painter.aggregate, "surface_aggregate"),
            Outcrop => (&painter.outcrop, "surface_outcrop"),
            Breccia => (&painter.breccia, "surface_breccia"),
            WeatheredMarble => (&painter.weathered_marble, "surface_weathered_marble"),
            Jointed => (&painter.jointed, "surface_jointed"),
            VeinedOre => (&painter.veined_ore, "surface_veined_ore"),
            Glacial => (&painter.glacial, "surface_glacial"),
            Crystals => (&painter.crystals, "surface_crystals"),
            NeedleLitter => (&painter.needle_litter, "surface_needle_litter"),
            Grained => (&painter.grained, "surface_grained"),
            Striated => (&painter.striated, "surface_striated"),
            Spalled => (&painter.spalled, "surface_spalled"),
            Pumice => (&painter.pumice, "surface_pumice"),
            Cliff => (&painter.cliff, "surface_cliff"),
            Bark if tunnels.is_some() => (&painter.tunnelled_bark, "tunnelled_bark"),
            Bark | Scaly => (&painter.bark, "bark"),
            Fibrous | FineGrain | Banded | Patchy | Smooth | Lenticel | Reticulate | Block
            | Horizontal => (&painter.bark_finish, "surface_bark_finish"),
            Rock | Granite | Marble | Clasts | Iron | Strata | Ore => {
                (&painter.rock, "surface_rock")
            }
            Facets => (&painter.facets, "surface_facets"),
            End => (&painter.end, "surface_end"),
            Stem => (&painter.stem, "surface_stem"),
            Litter => (&painter.litter, "surface_litter"),
            Moss => (&painter.moss, "surface_moss"),
            Cap => (&painter.cap, "surface_cap"),
            Metal => (&painter.metal, "surface_metal"),
            Soil => (&painter.soil, "surface_soil"),
            Snow => (&painter.snow, "surface_snow"),
        };
        cache.get_or_init(|| kernel(d, shader, entry))
    } else if part == Part::Swatch {
        painter
            .swatch
            .get_or_init(|| kernel(d, &module(d, SWATCH), "swatch"))
    } else if repeats(r) {
        painter
            .cactus
            .get_or_init(|| kernel(d, shader, "cactus_atlas"))
    } else if r.asset == "nature" {
        painter
            .nature
            .get_or_init(|| kernel(d, shader, "nature_atlas"))
    } else if !r.planes.is_empty() {
        painter.fern.get_or_init(|| kernel(d, shader, "fern_atlas"))
    } else if matches!(r.shape.as_str(), "needle" | "pine" | "scale") {
        painter.needles.get_or_init(|| kernel(d, shader, "needles"))
    } else {
        painter
            .broadleaf
            .get_or_init(|| kernel(d, shader, "broadleaf"))
    };
    let groups = [n.div_ceil(8); 2];
    let mut entries = vec![view(0, &base), view(1, &fields), controls];
    entries.extend(tunnels.as_ref().map(|ink| buf(7, ink)));
    run(d, e, pipeline, &entries, groups);
    if part == Part::Foliage && holds_pictures(r) {
        project_fern(painter, d, e, o, bark, &params, [&base, &fields], n)?;
    } else if part == Part::Foliage
        && r.asset != "nature"
        && matches!(r.shape.as_str(), "needle" | "pine" | "scale")
    {
        project_shoots(painter, d, e, &params, [&base, &fields], n);
    }
    let [normal, orm, detail] =
        [&maps.normal, &maps.orm, &maps.detail].map(|t| t.create_view(&Default::default()));
    run(
        d,
        e,
        painter
            .finish
            .get_or_init(|| kernel(d, shader, "finish_maps")),
        &[
            view(2, &fields),
            view(3, &normal),
            view(4, &orm),
            view(5, &detail),
            buf(6, &params),
        ],
        groups,
    );
    let tree = surface.is_some()
        || procgena_flora::profile(&r.species).is_some_and(|p| p["plantKind"] == "tree");
    mips(painter, d, e, &colour, &maps.albedo, tree, foliage);
    Ok(maps)
}

/// Refuses maps that are `n` pixels wide if the painter or the device can't make them.
fn check_size(d: &Device, n: u32) -> Result<(), String> {
    if n < 8 || !n.is_power_of_two() || n > d.limits().max_texture_dimension_2d {
        return Err(format!("Unsupported flora map size {n}"));
    }
    Ok(())
}

/// Textures `n` pixels wide that the painters draw colours and surface fields on, before they
/// become [`GpuMaps`].
fn canvases(d: &Device, n: u32) -> [Texture; 2] {
    use TextureUsages as U;
    let usage = U::STORAGE_BINDING | U::TEXTURE_BINDING | U::RENDER_ATTACHMENT;
    [
        texture(d, n, 1, RGBA, usage | U::COPY_SRC),
        texture(d, n, 1, FIELD, usage),
    ]
}

fn words(d: &Device, data: [u32; 4]) -> Buffer {
    d.create_buffer_init(&util::BufferInitDescriptor {
        label: Some("Flora settings"),
        contents: bytemuck::cast_slice(&data),
        usage: BufferUsages::UNIFORM,
    })
}

fn mips(
    painter: &Painter,
    d: &Device,
    e: &mut CommandEncoder,
    colour: &Texture,
    output: &Texture,
    tree: bool,
    foliage: bool,
) {
    use TextureUsages as U;
    let n = colour.width();
    let level_count = output.mip_level_count();
    let [coverage, filter, gains, correct] = painter.mips.get_or_init(|| {
        let shader = module(d, MIPS);
        ["coverage", "filter_level", "gains", "correct"].map(|entry| kernel(d, &shader, entry))
    });
    let scratch = |size| {
        d.create_buffer(&BufferDescriptor {
            label: Some("Alpha histogram"),
            size,
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
        })
    };
    let stats = scratch(256);
    let cfg = words(d, [n, tree as u32, foliage as u32, 0]);
    let mut previous = colour.create_view(&Default::default());
    run(
        d,
        e,
        coverage,
        &[view(0, &previous), buf(2, &stats)],
        [n.div_ceil(8); 2],
    );
    e.copy_texture_to_texture(
        colour.as_image_copy(),
        output.as_image_copy(),
        colour.size(),
    );
    // Filter the unscaled alphas all the way down. Otherwise each correction
    // feeds the next and a sparse canopy turns into a solid mass at distance.
    let mut levels = vec![];
    for level in 1..level_count {
        let width = n >> level;
        let bins = scratch(8192);
        let raw = texture(d, width, 1, RGBA, U::STORAGE_BINDING | U::TEXTURE_BINDING)
            .create_view(&Default::default());
        run(
            d,
            e,
            filter,
            &[
                view(0, &previous),
                view(1, &raw),
                buf(2, &stats),
                buf(3, &bins),
            ],
            [width.div_ceil(8); 2],
        );
        previous = raw.clone();
        levels.push((level, raw, bins));
    }
    for (level, src, bins) in levels {
        let width = n >> level;
        let dst = texture(d, width, 1, RGBA, U::STORAGE_BINDING | U::COPY_SRC);
        let out = dst.create_view(&Default::default());
        run(
            d,
            e,
            gains,
            &[view(0, &src), buf(2, &stats), buf(3, &bins), buf(4, &cfg)],
            [4, 1],
        );
        run(
            d,
            e,
            correct,
            &[
                view(0, &src),
                view(1, &out),
                buf(2, &stats),
                buf(3, &bins),
                buf(4, &cfg),
            ],
            [width.div_ceil(8); 2],
        );
        let mut to = output.as_image_copy();
        to.mip_level = level;
        e.copy_texture_to_texture(dst.as_image_copy(), to, dst.size());
    }
}

fn projection(d: &Device, shader: &ShaderModule) -> RenderPipeline {
    d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("Foliage projections"),
        layout: None,
        vertex: VertexState {
            module: shader,
            entry_point: Some("project"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(FragmentState {
            module: shader,
            entry_point: Some("frond"),
            targets: &[Some(RGBA.into()), Some(FIELD.into())],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
        depth_stencil: Some(DepthStencilState {
            format: TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
    })
}
fn atlas_pass<'a>(
    d: &Device,
    e: &'a mut CommandEncoder,
    views: [&TextureView; 2],
    n: u32,
    pipeline: &RenderPipeline,
) -> RenderPass<'a> {
    let depth = texture(
        d,
        n,
        1,
        TextureFormat::Depth32Float,
        TextureUsages::RENDER_ATTACHMENT,
    )
    .create_view(&Default::default());
    let mut pass = e.begin_render_pass(&RenderPassDescriptor {
        label: Some("Foliage card atlas"),
        color_attachments: &views.map(|v| {
            Some(RenderPassColorAttachment {
                view: v,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })
        }),
        depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
            view: &depth,
            depth_ops: Some(Operations {
                load: LoadOp::Clear(0.),
                store: StoreOp::Discard,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass
}

fn project_shoots(
    painter: &Painter,
    d: &Device,
    e: &mut CommandEncoder,
    params: &Buffer,
    views: [&TextureView; 2],
    n: u32,
) {
    let (grow, paint) = painter.shoots.get_or_init(|| {
        let shader = module(d, NEEDLES);
        (kernel(d, &shader, "grow_shoot"), projection(d, &shader))
    });
    let storage = |size, extra| {
        d.create_buffer(&BufferDescriptor {
            label: Some("Conifer atlas"),
            size,
            usage: BufferUsages::STORAGE | extra,
            mapped_at_creation: false,
        })
    };
    // Four tiles. Each stroke has two vec4s (see flora_shoot::Stroke).
    let lines = storage(4 * 32768 * 32, BufferUsages::empty());
    let draws = storage(4 * 16, BufferUsages::INDIRECT);
    let fit = storage(4 * 8, BufferUsages::empty());
    run(
        d,
        e,
        grow,
        &[buf(0, &lines), buf(1, &draws), buf(2, &fit), buf(6, params)],
        [4, 1],
    );
    let bindings = d.create_bind_group(&BindGroupDescriptor {
        label: Some("Conifer projection"),
        layout: &paint.get_bind_group_layout(0),
        entries: &[buf(3, &lines), buf(4, &fit), buf(6, params)],
    });
    let mut pass = atlas_pass(d, e, views, n, paint);
    pass.set_bind_group(0, &bindings, &[]);
    let side = n / 2;
    for i in 0..4u32 {
        pass.set_scissor_rect((i % 2) * side + 1, (i / 2) * side + 1, side - 2, side - 2);
        pass.draw_indirect(&draws, u64::from(i) * 16);
    }
}

/// Project fronds into three cells for a close-up recipe or four for cards alone.
#[expect(clippy::too_many_arguments, reason = "one private painting step")]
fn project_fern(
    painter: &Painter,
    d: &Device,
    e: &mut CommandEncoder,
    o: &FloraOptions,
    bark: Option<&TextureOptions>,
    params: &Buffer,
    views: [&TextureView; 2],
    n: u32,
) -> Result<(), String> {
    let mut full = o.clone();
    full.game_level = procgena_flora::GameLevel::Full;
    full.recipe.detail = "closeup".into();
    let spec = crate::Specimen::plant(&full);
    let growth = painter.growth.get_or_init(|| crate::flora::Flora::new(d));
    let mesh = growth.encode(d, e, &spec, bark, false, None)?;
    let pipeline = painter
        .projection
        .get_or_init(|| projection(d, &module(d, FERN)));
    let mut pass = atlas_pass(d, e, views, n, pipeline);
    let view_count = if o.recipe.detail == "closeup" { 3 } else { 4 };
    for i in 0..view_count {
        let id = words(d, [i, 0, 0, 0]);
        let bindings = d.create_bind_group(&BindGroupDescriptor {
            label: Some("Frond view"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[buf(0, &mesh.vertices), buf(1, &id), buf(6, params)],
        });
        pass.set_bind_group(0, &bindings, &[]);
        let side = n / 2;
        pass.set_scissor_rect((i % 2) * side + 1, (i / 2) * side + 1, side - 2, side - 2);
        pass.draw_indirect(
            mesh.indirect
                .as_ref()
                .ok_or("Missing flora indirect draw")?,
            0,
        );
    }
    Ok(())
}

impl GpuMaps {
    /// Empty maps that are `n` pixels wide.
    fn new(d: &Device, n: u32) -> Self {
        use TextureUsages as U;
        let flat = || {
            let usage = U::STORAGE_BINDING | U::TEXTURE_BINDING | U::COPY_SRC;
            texture(d, n, 1, RGBA, usage)
        };
        Self {
            size: n,
            albedo: texture(
                d,
                n,
                n.ilog2() + 1,
                TextureFormat::Rgba8UnormSrgb,
                U::COPY_SRC | U::TEXTURE_BINDING | U::COPY_DST,
            ),
            normal: flat(),
            orm: flat(),
            detail: flat(),
        }
    }

    /// Views of the albedo, down to the mip level `last_mip`, detail and normal maps.
    fn views(&self, last_mip: u32) -> [TextureView; 3] {
        [
            self.albedo.create_view(&TextureViewDescriptor {
                mip_level_count: Some(last_mip + 1),
                ..Default::default()
            }),
            self.detail.create_view(&Default::default()),
            self.normal.create_view(&Default::default()),
        ]
    }

    pub(crate) fn download(
        self,
        d: &Device,
        q: &Queue,
        mut e: CommandEncoder,
    ) -> Result<Maps, String> {
        let row = (self.size * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
        let bytes = u64::from(row) * u64::from(self.size);
        let mut total = bytes * 3;
        let mut levels = Vec::new();
        for level in 1..self.albedo.mip_level_count() {
            let width = self.size >> level;
            let stride = (4 * width).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
            levels.push((level, width, stride, total));
            total += u64::from(stride) * u64::from(width);
        }
        let staging = d.create_buffer(&BufferDescriptor {
            label: Some("Flora map readback"),
            size: total,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        for (i, t) in [&self.albedo, &self.normal, &self.orm]
            .into_iter()
            .enumerate()
        {
            e.copy_texture_to_buffer(
                t.as_image_copy(),
                TexelCopyBufferInfo {
                    buffer: &staging,
                    layout: TexelCopyBufferLayout {
                        offset: bytes * i as u64,
                        bytes_per_row: Some(row),
                        rows_per_image: None,
                    },
                },
                t.size(),
            );
        }
        for &(level, width, stride, offset) in &levels {
            let mut from = self.albedo.as_image_copy();
            from.mip_level = level;
            e.copy_texture_to_buffer(
                from,
                TexelCopyBufferInfo {
                    buffer: &staging,
                    layout: TexelCopyBufferLayout {
                        offset,
                        bytes_per_row: Some(stride),
                        rows_per_image: None,
                    },
                },
                Extent3d {
                    width,
                    height: width,
                    depth_or_array_layers: 1,
                },
            );
        }
        q.submit([e.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        staging.map_async(MapMode::Read, .., move |result| {
            let _ = tx.send(result);
        });
        d.poll(PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        rx.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let pixels = staging.get_mapped_range(..).map_err(|e| e.to_string())?;
        let [albedo, normal, orm] = [0, 1, 2].map(|i| {
            pixels[i * bytes as usize..(i + 1) * bytes as usize]
                .chunks_exact(row as usize)
                .flat_map(|line| line[..4 * self.size as usize].iter().copied())
                .collect()
        });
        let mips = levels
            .into_iter()
            .map(|(_, width, stride, offset)| {
                pixels[offset as usize..]
                    .chunks_exact(stride as usize)
                    .take(width as usize)
                    .flat_map(|line| line[..4 * width as usize].iter().copied())
                    .collect()
            })
            .collect();
        Ok(Maps {
            size: self.size,
            albedo,
            normal,
            orm,
            mips,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use procgena_core::library::{Library, assets_dir};
    use procgena_texture::TextureRecipe;
    use std::sync::LazyLock;

    /// A library of textures with the built-in recipes of the assets folder.
    fn builtin_textures() -> Library {
        static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
            let mut library = Library::new();
            library.register::<TextureRecipe>();
            library
                .load_assets(&assets_dir())
                .expect("the assets folder reads");
            library
        });
        LIBRARY.clone()
    }

    /// The built-in texture `key`.
    fn builtin(key: &str) -> TextureOptions {
        TextureOptions::find(&builtin_textures(), key).unwrap()
    }

    /// A library of the built-in textures with project textures `(key,
    /// colour)`, each the default texture in that colour.
    fn textures(project: &[(&str, [f32; 3])]) -> Library {
        let mut library = builtin_textures();
        for (key, color) in project {
            let options = TextureOptions {
                color: *color,
                ..TextureOptions::default()
            };
            let json = serde_json::to_string(&options).unwrap();
            library
                .add("texture", key, &format!("texture: {json}\n"), None)
                .unwrap();
        }
        library
    }

    const BUILT_IN: &str = "silver_furrowed_bark";

    #[test]
    fn a_project_texture_with_a_built_in_name_changes_the_fingerprint() {
        let builtin = texture_fingerprint(&textures(&[]), [BUILT_IN]);
        let red = texture_fingerprint(&textures(&[(BUILT_IN, [0.5, 0.1, 0.1])]), [BUILT_IN]);
        let green = texture_fingerprint(&textures(&[(BUILT_IN, [0.1, 0.5, 0.1])]), [BUILT_IN]);
        assert_ne!(builtin, red);
        assert_ne!(red, green);
    }

    #[test]
    fn an_unused_texture_changes_nothing() {
        let before = textures(&[("used", [0.5, 0.1, 0.1]), ("unused", [0.1, 0.5, 0.1])]);
        let after = textures(&[("used", [0.5, 0.1, 0.1]), ("unused", [0.9, 0.9, 0.9])]);
        assert_eq!(
            texture_fingerprint(&before, ["used"]),
            texture_fingerprint(&after, ["used"])
        );
    }

    #[test]
    fn order_and_repeats_do_not_matter() {
        let library = textures(&[("a", [0.5, 0.1, 0.1]), ("b", [0.1, 0.5, 0.1])]);
        assert_eq!(
            texture_fingerprint(&library, ["a", "b"]),
            texture_fingerprint(&library, ["b", "a", "a"])
        );
        assert_ne!(
            texture_fingerprint(&library, ["a"]),
            texture_fingerprint(&library, ["a", "b"])
        );
    }

    #[test]
    fn a_missing_texture_counts() {
        let library = textures(&[("a", [0.5, 0.1, 0.1])]);
        let missing = texture_fingerprint(&library, ["nowhere"]);
        assert_ne!(missing, texture_fingerprint(&library, Vec::<&str>::new()));
        assert_ne!(missing, texture_fingerprint(&library, ["a"]));
        assert_ne!(
            texture_fingerprint(&library, ["a", "nowhere"]),
            texture_fingerprint(&library, ["a"])
        );
    }

    #[test]
    #[ignore = "requires compute adapter"]
    fn gpu_material_probes() {
        use futures_lite::future::block_on;
        let i = Instance::new(InstanceDescriptor::new_without_display_handle());
        let a = block_on(i.request_adapter(&Default::default())).unwrap();
        let (d, q) = block_on(a.request_device(&Default::default())).unwrap();
        let oracle: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../flora/crates/procgena_flora/data/reference.json"
        ))
        .unwrap();
        let painter = Painter::default();
        for row in oracle["maps"].as_array().unwrap() {
            let input = &row["input"];
            let species = input["species"].as_str().unwrap();
            let options = procgena_flora::import_treegen(&input.to_string())
                .unwrap()
                .options
                .without_sprigs();
            for (slot, expected) in row["maps"].as_object().unwrap() {
                let m = painter
                    .readback(&d, &q, &options, None, slot == "leaf")
                    .unwrap();
                let visible =
                    |p: &[u8]| p.as_chunks::<4>().0.iter().filter(|c| c[3] >= 110).count();
                let reference = expected["visible"].as_u64().unwrap() as usize;
                let count = visible(&m.albedo);
                let mut error = [0usize; 3];
                for probe in expected["probes"].as_array().unwrap() {
                    let index = probe[0].as_u64().unwrap() as usize * 4;
                    for (j, bytes) in [&m.albedo, &m.normal, &m.orm].iter().enumerate() {
                        for c in 0..4 {
                            let target = probe[1 + 4 * j + c].as_u64().unwrap() as u8;
                            error[j] += bytes[index + c].abs_diff(target) as usize;
                        }
                    }
                }
                eprintln!(
                    "{input} {slot} coverage {count}/{reference} abs error {error:?} mips {:?}",
                    m.mips.iter().map(|p| visible(p)).collect::<Vec<_>>()
                );
                // Allow for half-float heights and subpixel differences when
                // rasterising fronds. Each map has nine RGBA reference pixels.
                assert!(count.abs_diff(reference) <= 12, "{species} {slot} coverage");
                assert!(error.iter().all(|&e| e <= 72), "{species} {slot} {error:?}");
                if slot == "leaf" {
                    let levels = expected["levels"].as_array().unwrap();
                    assert_eq!(m.mips.len(), levels.len());
                    for (mip, n) in m.mips.iter().zip(levels) {
                        assert!(
                            visible(mip).abs_diff(n.as_u64().unwrap() as usize) <= 3,
                            "{species} mip coverage {} vs {n}",
                            visible(mip)
                        );
                    }
                    let tree = matches!(species, "English Oak" | "Douglas Fir");
                    let cpu = crate::foliage_mips::foliage_mips(&m.albedo, m.size, tree);
                    assert_eq!(cpu.len(), m.mips.len());
                    for (a, b) in m.mips.iter().zip(cpu) {
                        assert!(
                            a.iter().skip(3).step_by(4).eq(b.iter().skip(3).step_by(4)),
                            "{species}, {} texels",
                            a.len() / 4
                        );
                    }
                }
            }
        }
    }
    #[test]
    #[ignore = "requires compute adapter"]
    fn texture_materials() {
        use futures_lite::future::block_on;
        let i = Instance::new(InstanceDescriptor::new_without_display_handle());
        let a = block_on(i.request_adapter(&Default::default())).unwrap();
        let (d, q) = block_on(a.request_device(&Default::default())).unwrap();
        let painter = Painter::default();
        let read = |key| {
            let mut o = builtin(key);
            o.resolution = 128;
            painter.readback_texture(&d, &q, &o).unwrap()
        };
        let rock = read("striated_grey_granite");
        let ore = read("blue_ore_stockwork");
        let grains = ore
            .orm
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[2] > 128)
            .count();
        assert!(
            grains > 128 && grains < 15_000,
            "metallic inclusions {grains}"
        );
        assert!(rock.orm.as_chunks::<4>().0.iter().all(|p| p[2] == 0));
        assert!(rock.normal.as_chunks::<4>().0.iter().any(|p| p[0] < 120));
        assert!(
            read("brushed_steel")
                .orm
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[2] == 255)
        );
        // The triplanar stone shader reads height from blue. The GLB
        // metallic channel above must remain zero for the same recipe.
        let mut o = builtin("striated_grey_granite");
        o.resolution = 128;
        let mut encoder = d.create_command_encoder(&Default::default());
        let orh = painter
            .paint_material(&d, &mut encoder, &o, true)
            .unwrap()
            .download(&d, &q, encoder)
            .unwrap()
            .orm;
        assert!(orh.as_chunks::<4>().0.iter().any(|p| p[2] > 64));
        assert!(orh.as_chunks::<4>().0.iter().any(|p| p[2] < 224));
        assert!(
            orh.as_chunks::<4>()
                .0
                .iter()
                .zip(rock.orm.as_chunks::<4>().0)
                .all(|(h, m)| h[2] == m[3] && h[..2] == m[..2])
        );
    }

    #[test]
    #[ignore = "requires compute adapter"]
    fn texture_surface_profiles() {
        use futures_lite::future::block_on;
        let i = Instance::new(InstanceDescriptor::new_without_display_handle());
        let a = block_on(i.request_adapter(&Default::default())).unwrap();
        let (d, q) = block_on(a.request_device(&Default::default())).unwrap();
        let painter = Painter::default();

        // Independent targets from the original 512-size BC7 maps. The
        // location of individual features depends on the procedural seed.
        // Check mean sRGB, roughness and RMS normal deflection in byte units.
        for (key, rgb, roughness, slope) in [
            ("amethyst_druse", [138, 114, 146], 229, 92.0),
            ("papery_exfoliating_bark", [205, 203, 172], 130, 39.0),
            ("eucalyptus_bark", [85, 69, 49], 249, 33.0),
            ("pine_needle_duff", [160, 132, 106], 226, 28.0),
            ("yellow_lichen_outcrop", [110, 108, 88], 205, 27.0),
            ("weathered_marble", [152, 138, 122], 230, 27.0),
            ("amber_gritstone", [130, 108, 86], 132, 20.0),
            ("jointed_ochre_cliff", [131, 105, 81], 209, 35.0),
            ("mossy_pitted_outcrop", [196, 157, 119], 172, 54.0),
            ("blue_ore_stockwork", [51, 63, 76], 128, 60.0),
            ("veined_black_slate", [33, 28, 24], 203, 34.0),
            ("fractured_glacial_ice", [107, 105, 100], 123, 35.0),
            ("brown_reticulate_stipe", [170, 127, 96], 205, 55.0),
            ("autumn_leaf_litter", [115, 89, 50], 182, 58.0),
            ("japanese_sycamore_bark", [156, 147, 131], 172, 24.0),
            ("coarse_brown_granite", [142, 120, 97], 244, 25.0),
            ("rippled_powder_snow", [148, 149, 150], 73, 13.0),
        ] {
            let options = builtin(key);
            let maps = painter.readback_texture(&d, &q, &options).unwrap();
            let count = maps.size.pow(2);
            let mean = |bytes: &[u8], channel: usize| {
                bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|p| u32::from(p[channel]))
                    .sum::<u32>()
                    / count
            };
            for (channel, expected) in rgb.into_iter().enumerate() {
                let actual = mean(&maps.albedo, channel);
                assert!(
                    actual.abs_diff(expected) < 16,
                    "{key} RGB[{channel}] {actual}"
                );
            }
            let actual = mean(&maps.orm, 1);
            assert!(actual.abs_diff(roughness) < 18, "{key} roughness {actual}");
            // Original stone has deep relief in its blending mask even though
            // its normals are relatively gentle. A flat height channel loses that.
            if key == "coarse_brown_granite" {
                let ao = mean(&maps.orm, 0);
                assert!(ao.abs_diff(175) < 25, "stone occlusion {ao}");
                let height = mean(&maps.orm, 3);
                assert!(height.abs_diff(97) < 22, "stone height {height}");
                let range = maps
                    .orm
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[3] < 65 || p[3] > 175)
                    .count();
                assert!(range > 25_000, "stone height extremes {range}");
            }
            let energy: f64 = maps
                .normal
                .as_chunks::<4>()
                .0
                .iter()
                .map(|n| (f64::from(n[0]) - 128.).powi(2) + (f64::from(n[1]) - 128.).powi(2))
                .sum();
            let rms = (energy / f64::from(count)).sqrt();
            assert!(
                (0.6..1.5).contains(&(rms / slope)),
                "{key} normal RMS {rms}"
            );
        }
    }

    #[test]
    #[ignore = "requires compute adapter"]
    fn texture_height_feature_scale() {
        use futures_lite::future::block_on;
        let i = Instance::new(InstanceDescriptor::new_without_display_handle());
        let a = block_on(i.request_adapter(&Default::default())).unwrap();
        let (d, q) = block_on(a.request_device(&Default::default())).unwrap();
        let painter = Painter::default();

        // Mean absolute height differences at 1, 12 and 64 pixels in the
        // original BC7 tiles. Uniform speckle changes too quickly at short
        // distances. Broad slopes alone lose the pits of the seaside stone.
        for (key, expected) in [
            ("coarse_brown_granite", [2., 11., 36.]),
            ("jointed_ochre_cliff", [3., 17., 39.]),
            ("weathered_marble", [3., 18., 37.]),
            ("yellow_lichen_outcrop", [2., 12., 37.]),
            ("mossy_pitted_outcrop", [3., 21., 53.]),
            ("veined_black_slate", [3., 20., 47.]),
            ("coastal_pumice", [12., 47., 52.]),
            ("spalled_sandstone", [2., 14., 35.]),
        ] {
            let options = builtin(key);
            let maps = painter.readback_texture(&d, &q, &options).unwrap();
            let size = maps.size as usize;
            assert_eq!(size, 512);
            let h = |x: usize, y: usize| maps.orm[4 * ((y % size) * size + x % size) + 3];
            for (step, target) in [1, 12, 64].into_iter().zip(expected) {
                let mut diff = 0u64;
                for y in 0..size {
                    for x in 0..size {
                        let here = h(x, y);
                        diff += u64::from(here.abs_diff(h(x + step, y)));
                        diff += u64::from(here.abs_diff(h(x, y + step)));
                    }
                }
                let mean = diff as f64 / (2 * size * size) as f64;
                assert!(
                    (mean - target).abs() < 2.5 + 0.35 * target,
                    "{key} height change over {step}px was {mean}, expected about {target}"
                );
            }
        }
    }

    #[test]
    fn painters_link_and_validate() {
        for shader in [MATERIAL, MIPS, FERN, CUTS] {
            let module = naga::front::wgsl::parse_str(shader)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(shader)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(shader)));
        }
    }
}
