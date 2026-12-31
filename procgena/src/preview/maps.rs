//! The surface painter and authored card atlas share a per-device cache.
use image::RgbaImage;
use procgena_core::library::{Card, Library, LibraryRecipe};
use procgena_core::recipe::Recipe;
use procgena_gpu::flora_maps::{PaintKey, paint_key, plant_of_key, swatch_key};
use procgena_texture::{TextureOptions, TextureRecipe};
use std::collections::HashMap;
use wgpu::{util::DeviceExt, *};

pub struct Maps {
    /// Where textures are looked up.
    library: Library,
    /// The project's texture files in `library`, to tell when they change.
    project: Vec<LibraryRecipe>,
    flora: procgena_gpu::flora_maps::Painter,
    produce: procgena_gpu::ProducePainter,
    vines: procgena_gpu::VinePainter,
    paint_error: Option<String>,
    textures: HashMap<String, Painted>,
    /// Maps that plants with different settings can share.
    shared: HashMap<PaintKey, Painted>,
    /// The key in `shared` of each material that has one.
    names: HashMap<String, PaintKey>,
    pending: Vec<(String, std::thread::JoinHandle<Result<RgbaImage, String>>)>,
}

/// The maps of one material.
struct Painted {
    colour: TextureView,
    /// Normal X and Y, roughness and occlusion. Authored cards have none.
    detail: Option<TextureView>,
    /// A tangent-space normal map whose Y axis follows the texture's V axis.
    normal: Option<TextureView>,
}

/// Looks textures up in the built-in recipes alone.
impl Default for Maps {
    fn default() -> Self {
        Self {
            library: crate::recipes::builtin_library(),
            project: Vec::new(),
            flora: Default::default(),
            produce: Default::default(),
            vines: Default::default(),
            paint_error: None,
            textures: HashMap::new(),
            shared: HashMap::new(),
            names: HashMap::new(),
            pending: Vec::new(),
        }
    }
}
/// Whether `key` names an authored card, such as
/// `tree/leaves/maple-color-bc7.ktx2`: `tree/` and the card's path in the
/// library. A texture recipe with the same name never replaces a card or
/// changes its alpha mask.
pub fn is_card(key: &str) -> bool {
    key.starts_with("tree/leaves/")
}

/// The card that the card key `key` names in `library`'s list of cards.
fn card<'a>(library: &'a Library, key: &str) -> Result<&'a Card, String> {
    let path = key.strip_prefix("tree/").ok_or("Invalid card family")?;
    library
        .card(path)
        .ok_or_else(|| format!("{path} is not in the assets folder's textures/cards.json"))
}

/// Whether the card `key` names is already saved in `library`'s folder of
/// built-in assets, so reading it needs no download. Doesn't check the
/// file's checksum.
fn saved(library: &Library, key: &str) -> bool {
    card(library, key)
        .ok()
        .and_then(|card| library.card_file(card))
        .is_some_and(|file| file.is_file())
}

/// The image of the card that `key` names in `library`. Reads the copy
/// saved in the folder of built-in assets if its checksum matches;
/// otherwise downloads the card, blocking until it arrives, and saves it
/// there for next time.
pub fn decode(library: &Library, key: &str) -> Result<RgbaImage, String> {
    let bytes = card_bytes(library, key, crate::download::http_fetch())?;
    crate::bc7::decode(&bytes, key)
}

/// The file of the card that `key` names in `library`: the saved copy if
/// its checksum matches, or else what `fetch` downloads from the card's
/// URL, which is then saved.
fn card_bytes(
    library: &Library,
    key: &str,
    fetch: impl FnOnce(&str) -> Result<Vec<u8>, String>,
) -> Result<Vec<u8>, String> {
    let card = card(library, key)?;
    let file = library.card_file(card);
    crate::download::cached_or_fetch(file.as_deref(), &card.url, &card.sha256, fetch)
}

impl Maps {
    pub fn poll(&mut self, d: &Device, q: &Queue) -> (bool, Option<String>) {
        let mut changed = false;
        let mut error = None;
        while let Some(i) = self.pending.iter().position(|(_, job)| job.is_finished()) {
            let (key, job) = self.pending.swap_remove(i);
            match job
                .join()
                .unwrap_or_else(|_| Err("Texture task failed".into()))
            {
                Ok(image) => {
                    self.upload(d, q, &key, image);
                    changed = true;
                }
                Err(e) => error = Some(format!("Texture unavailable · {key} · {e}")),
            }
        }
        (changed, self.paint_error.take().or(error))
    }
    /// Looks textures up in `library` from now on. Returns whether its
    /// project textures differ from the last library's; their maps are
    /// painted again then.
    pub fn set_library(&mut self, library: &Library) -> bool {
        self.library = library.clone();
        let project: Vec<LibraryRecipe> = library
            .project()
            .iter()
            .filter(|recipe| recipe.kind == TextureRecipe::KIND)
            .cloned()
            .collect();
        if self.project == project {
            return false;
        }
        self.project = project;
        self.textures.retain(|key, _| !names_texture(key));
        true
    }

    /// Whether a leaf card is still downloading. Until it arrives, what is
    /// drawn shows a blank placeholder in its place.
    pub fn waiting(&self) -> bool {
        !self.pending.is_empty()
    }

    /// The library textures are looked up in.
    pub fn library(&self) -> &Library {
        &self.library
    }

    fn options(&self, key: &str) -> Result<TextureOptions, String> {
        TextureOptions::find(&self.library, key.strip_prefix("texture/").unwrap_or(key))
    }

    /// Snapshot project references for the exporter before reading maps back.
    pub fn freeze(&self, m: &mut procgena_gpu::Materials) -> Result<(), String> {
        for key in [&mut m.surface, &mut m.secondary, &mut m.leaf]
            .into_iter()
            .flatten()
        {
            if key.starts_with("texture/") {
                *key = self.options(key)?.reference();
            }
        }
        Ok(())
    }
    // Rendering records commands before submission. A failed painter must
    // invalidate the entire draw or bake, including its temporary bindings.
    pub fn check_paint(&mut self) -> Result<(), String> {
        self.paint_error.take().map_or(Ok(()), Err)
    }

    /// Whether the material `key` can be drawn without painting it first.
    pub fn is_painted(&mut self, key: &str) -> bool {
        self.learn(key);
        self.painted(key).is_some()
    }

    /// Finds out which maps the plant material `name` can share.
    fn learn(&mut self, name: &str) {
        if !name.starts_with("flora/") || self.names.contains_key(name) {
            return;
        }
        let shared = match generated(name) {
            Ok((o, PlantSurface::Bark)) => paint_key(&o, false),
            Ok((o, PlantSurface::Leaf)) => paint_key(&o, true),
            Ok((o, PlantSurface::Swatch)) => swatch_key(&o),
            Ok((_, PlantSurface::CutWood)) | Err(_) => None,
        };
        if let Some(shared) = shared {
            // Every step of a slider adds a name.
            if self.names.len() >= 1024 {
                self.names.clear();
            }
            self.names.insert(name.into(), shared);
        }
    }

    /// The maps of the material `name`, if they are painted.
    fn painted(&self, name: &str) -> Option<&Painted> {
        match self.names.get(name) {
            Some(shared) => self.shared.get(shared),
            None => self.textures.get(name),
        }
    }

    pub fn get(&mut self, d: &Device, q: &Queue, key: Option<&str>) -> TextureView {
        let name = key.unwrap_or("");
        self.learn(name);
        if let Some(map) = self.painted(name) {
            return map.colour.clone();
        }
        if is_card(name) {
            // A card still to download arrives in the background.
            if card(&self.library, name).is_ok() && !saved(&self.library, name) {
                if !self.pending.iter().any(|(k, _)| k == name) {
                    let key = name.to_owned();
                    let library = self.library.clone();
                    self.pending.push((
                        key.clone(),
                        std::thread::spawn(move || decode(&library, &key)),
                    ));
                }
                // Hide the card until the actual cutout arrives, then rebake.
                return self.upload(d, q, name, RgbaImage::new(1, 1));
            }
            match decode(&self.library, name) {
                Ok(image) => return self.upload(d, q, name, image),
                Err(error) => {
                    self.paint_error = Some(format!("Card unavailable · {name} · {error}"));
                    return self.get(d, q, None);
                }
            }
        }
        // A bake may run immediately after generation. Paint locally before
        // binding the atlas so no placeholder is captured in an impostor.
        if !name.is_empty() {
            let result = if let Some(piece) = procgena_gpu::produce_map_options(name) {
                self.produce.paint(d, q, &piece)
            } else if let Some(vine) = procgena_gpu::vine_map_options(name) {
                self.vines.paint(d, q, &vine)
            } else if !name.starts_with("flora/") {
                self.options(name).and_then(|options| {
                    let mut encoder = d.create_command_encoder(&Default::default());
                    let maps = self.flora.paint_texture(d, &mut encoder, &options)?;
                    q.submit([encoder.finish()]);
                    let maps = [maps.albedo, maps.detail, maps.normal];
                    Ok(maps.map(|map| map.create_view(&Default::default())))
                })
            } else {
                generated(name).and_then(|(o, surface)| {
                    match surface {
                        PlantSurface::CutWood => return self.paint_cut_ends(d, q, &o),
                        PlantSurface::Swatch => return self.flora.paint_swatch(d, q, &o),
                        PlantSurface::Bark | PlantSurface::Leaf => {}
                    }
                    let leaf = surface == PlantSurface::Leaf;
                    let bark = generated_bark(&self.library, &o, leaf)?;
                    self.flora.paint(d, q, &o, bark.as_ref(), leaf)
                })
            };
            match result {
                Ok([colour, detail, normal]) => {
                    return self.insert(name, colour, Some([detail, normal]));
                }
                Err(e) => {
                    self.paint_error = Some(format!("Procedural texture unavailable · {e}"));
                    // Satisfy the bind group layout while the caller finishes
                    // encoding. Never cache this view under the failed key.
                    return self.get(d, q, None);
                }
            }
        }
        // A missing material slot still needs a neutral texture binding.
        let view = texture(d, q, [1, 1], 1, TextureFormat::Rgba8UnormSrgb, &[255; 4]);
        self.insert(name, view, None)
    }
    /// Paints the wood where a plant's stems are cut. Returns the colour,
    /// detail and normal maps.
    fn paint_cut_ends(
        &self,
        d: &Device,
        q: &Queue,
        o: &procgena_flora::FloraOptions,
    ) -> Result<[TextureView; 3], String> {
        let mut encoder = d.create_command_encoder(&Default::default());
        let maps = self
            .flora
            .encode_cut_ends(d, &mut encoder, o)?
            .ok_or("The plant is not cut")?;
        q.submit([encoder.finish()]);
        Ok([maps.albedo, maps.detail, maps.normal].map(|map| map.create_view(&Default::default())))
    }

    fn upload(&mut self, d: &Device, q: &Queue, name: &str, image: RgbaImage) -> TextureView {
        let (w, h) = image.dimensions();
        let base = texture(d, q, [w, h], 1, TextureFormat::Rgba8UnormSrgb, &image);
        self.insert(name, base, None)
    }
    fn insert(
        &mut self,
        name: &str,
        view: TextureView,
        relief: Option<[TextureView; 2]>,
    ) -> TextureView {
        if self.textures.len() + self.shared.len() >= 64 {
            self.textures.clear();
            self.shared.clear();
        }
        let (detail, normal) = relief.map(|[detail, normal]| (detail, normal)).unzip();
        let painted = Painted {
            colour: view.clone(),
            detail,
            normal,
        };
        match self.names.get(name) {
            Some(shared) => self.shared.insert(shared.clone(), painted),
            None => self.textures.insert(name.into(), painted),
        };
        view
    }

    pub fn detail(&self, key: Option<&str>, fallback: &TextureView) -> TextureView {
        key.and_then(|key| self.painted(key))
            .and_then(|painted| painted.detail.as_ref())
            .unwrap_or(fallback)
            .clone()
    }

    /// The normal map of the material `key`, whose Y axis follows the texture's
    /// V axis. `None` for an authored card, and before [`get`](Self::get) has
    /// painted the material.
    pub fn normal(&self, key: &str) -> Option<TextureView> {
        self.painted(key)?.normal.clone()
    }
}

fn texture(
    d: &Device,
    q: &Queue,
    [w, h]: [u32; 2],
    mip_level_count: u32,
    format: TextureFormat,
    data: &[u8],
) -> TextureView {
    let descriptor = TextureDescriptor {
        label: Some("Specimen map"),
        size: Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    };
    d.create_texture_with_data(q, &descriptor, util::TextureDataOrder::LayerMajor, data)
        .create_view(&Default::default())
}

/// The part of a plant that a generated map shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlantSurface {
    Bark,
    Leaf,
    /// The leaf and stem tissue of a fern or field plant, without the pictures of the whole
    /// plant that its `Leaf` map has too.
    Swatch,
    /// The wood where a stem is cut.
    CutWood,
}

/// Gives a fern or field plant a texture that takes much less time to paint than its own, if
/// `materials` are those of its mesh at full detail. Don't use this for a mesh that is also
/// drawn at a lower level with the same materials.
pub fn use_swatch(materials: &mut procgena_gpu::Materials) {
    if let Some(name) = &mut materials.leaf
        && let Some(settings) = name.strip_prefix("flora/leaf/")
        && generated(name).is_ok_and(|(o, _)| swatch_key(&o).is_some())
    {
        *name = format!("flora/swatch/{settings}");
    }
}

/// The plant whose generated map has this key, such as `flora/bark/` and the
/// plant's own key (see [`plant_key`](procgena_gpu::flora_maps::plant_key)),
/// and the part of the plant that the map shows.
pub fn generated(key: &str) -> Result<(procgena_flora::FloraOptions, PlantSurface), String> {
    let (kind, plant) = key
        .strip_prefix("flora/")
        .and_then(|s| s.split_once('/'))
        .ok_or("Invalid flora texture")?;
    let surface = match kind {
        "bark" => PlantSurface::Bark,
        "leaf" => PlantSurface::Leaf,
        "swatch" => PlantSurface::Swatch,
        "cut" => PlantSurface::CutWood,
        _ => return Err("Invalid flora texture".into()),
    };
    Ok((plant_of_key(plant)?, surface))
}

/// Whether the map `key` is painted from a texture recipe: a texture's
/// map, or a plant's maps when the plant names a bark texture.
fn names_texture(key: &str) -> bool {
    key.starts_with("texture/") || generated(key).is_ok_and(|(o, _)| !o.bark_texture.is_empty())
}

/// The texture in `library` that a generated map's `bark_texture` names,
/// to pass to the flora painter: `None` when it names none. Fails when it
/// can't be found and `leaf` is false; foliage then gets `None`.
pub fn generated_bark(
    library: &Library,
    o: &procgena_flora::FloraOptions,
    leaf: bool,
) -> Result<Option<TextureOptions>, String> {
    if o.bark_texture.is_empty() {
        return Ok(None);
    }
    match TextureOptions::find(library, &o.bark_texture) {
        Ok(texture) => Ok(Some(texture)),
        Err(error) if !leaf => Err(error),
        Err(_) => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_painted_from_a_texture_recipe_are_known_by_their_key() {
        let oak = crate::recipes::builtin_library()
            .resolve::<procgena_flora::FloraRecipe>("tg_english_oak")
            .unwrap()
            .flora
            .clone();
        let key = |kind: &str, bark: &str| {
            let mut o = oak.clone();
            o.bark_texture = bark.into();
            format!("flora/{kind}/{}", procgena_gpu::flora_maps::plant_key(&o))
        };
        assert!(names_texture("texture/project_bark"));
        assert!(names_texture(&key("leaf", "project_bark")));
        assert!(names_texture(&key("bark", "project_bark")));
        assert!(!names_texture(&key("leaf", "")));
        assert!(!names_texture(&key("bark", "")));
        assert!(!names_texture("tree/leaves/maple-color-bc7.ktx2"));
    }

    #[test]
    fn every_authored_card_is_listed_for_download() {
        let library = crate::recipes::builtin_library();
        for kind in procgena_flora::LEAF_KINDS {
            let key = format!("tree/leaves/{kind}-color-bc7.ktx2");
            let card = card(&library, &key).unwrap();
            assert!(card.url.starts_with("https://"), "{key}");
            assert_eq!(
                card.url.rsplit_once('/').unwrap().1,
                format!("{kind}-color-bc7.ktx2")
            );
        }
        assert!(card(&library, "tree/leaves/../maple-color-bc7.ktx2").is_err());
        assert!(card(&library, "tree/leaves/unknown-color-bc7.ktx2").is_err());
        assert!(!is_card("texture/maple"));
    }

    #[test]
    fn a_card_is_downloaded_into_the_assets_folder_and_then_read_from_it() {
        // An assets folder that lists one card and holds no card files.
        let assets = std::env::temp_dir().join(format!("procgena-cards-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&assets);
        std::fs::create_dir_all(assets.join("textures")).unwrap();
        std::fs::write(
            assets.join("procgena.yml"),
            "format: 1\nid: builtin\nname: cards\ndescription: A test folder.\n",
        )
        .unwrap();
        let bytes = b"card".to_vec();
        let sha256 = crate::download::hex_sha256(&bytes);
        let list = format!(
            r#"{{"baseUrl": "https://example.com/tree/", "cards": [{{"files": [
                {{"path": "leaves/maple-color-bc7.ktx2", "bytes": 4, "sha256": "{sha256}"}}]}}]}}"#
        );
        std::fs::write(assets.join("textures/cards.json"), list).unwrap();
        let mut library = Library::new();
        library.load_assets(&assets).unwrap();
        let key = "tree/leaves/maple-color-bc7.ktx2";
        assert!(!saved(&library, key));

        // The first read downloads the card from its URL and saves it.
        let fetch = |url: &str| {
            assert_eq!(url, "https://example.com/tree/leaves/maple-color-bc7.ktx2");
            Ok(bytes.clone())
        };
        assert_eq!(card_bytes(&library, key, fetch).unwrap(), bytes);
        assert!(saved(&library, key));
        let file = assets.join("textures/leaves/maple-color-bc7.ktx2");
        assert_eq!(std::fs::read(&file).unwrap(), bytes);

        // Offline, the saved copy is read.
        let offline = |_: &str| Err("offline".to_owned());
        assert_eq!(card_bytes(&library, key, offline).unwrap(), bytes);

        // A saved copy that doesn't match is downloaded again.
        std::fs::write(&file, b"stale").unwrap();
        assert!(card_bytes(&library, key, offline).is_err());
        std::fs::remove_dir_all(&assets).unwrap();
    }
}
