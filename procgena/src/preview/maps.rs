//! The surface painter and authored card atlas share a per-device cache.
use image::RgbaImage;
use procgena_core::library::{Library, LibraryRecipe};
use procgena_core::recipe::Recipe;
use procgena_texture::{TextureOptions, TextureRecipe};
use std::{collections::HashMap, path::Path};
use wgpu::{util::DeviceExt, *};

pub struct Maps {
    /// Where textures are looked up.
    library: Library,
    /// The project's texture files in `library`, to tell when they change.
    project: Vec<LibraryRecipe>,
    flora: procgena_gpu::flora_maps::Painter,
    paint_error: Option<String>,
    textures: HashMap<String, (TextureView, Option<TextureView>)>,
    pending: Vec<(String, std::thread::JoinHandle<Result<RgbaImage, String>>)>,
}

/// Looks textures up in the built-in recipes alone.
impl Default for Maps {
    fn default() -> Self {
        Self {
            library: crate::recipes::builtin_library(),
            project: Vec::new(),
            flora: Default::default(),
            paint_error: None,
            textures: HashMap::new(),
            pending: Vec::new(),
        }
    }
}
/// Native trees and deadwood share one published set of authored cards.
fn card_source(path: &str) -> Result<(String, String), String> {
    let manifest = include_str!("../../../tree/assets/textures/assets_manifest.json");
    let list: serde_json::Value = serde_json::from_str(manifest).map_err(|e| e.to_string())?;
    let base = list["baseUrl"].as_str().ok_or("Missing texture URL")?;
    let hash = list["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["files"].as_array())
        .flatten()
        .find(|f| f["path"] == path)
        .and_then(|f| f["sha256"].as_str())
        .ok_or_else(|| format!("Unpublished texture {path}"))?;
    Ok((base.to_owned(), hash.to_owned()))
}

fn published(path: &str) -> Result<Vec<u8>, String> {
    use crate::download::{cached_or_fetch, http_fetch};
    let (base, hash) = card_source(path)?;
    let cache = dirs::cache_dir().map(|dir| dir.join("procgena/textures/tree").join(path));
    cached_or_fetch(cache.as_deref(), path, &hash, http_fetch(base))
}

/// Only native card IDs can resolve to files. A texture recipe with the
/// same name must never replace a card or change its alpha mask.
pub fn is_card(key: &str) -> bool {
    key.starts_with("tree/leaves/")
}

fn card_path(key: &str) -> Result<(&str, std::path::PathBuf), String> {
    let path = key.strip_prefix("tree/").ok_or("Invalid card family")?;
    let kind = path
        .strip_prefix("leaves/")
        .and_then(|s| s.strip_suffix("-color-bc7.ktx2"))
        .ok_or("Invalid card path")?;
    if !procgena_flora::LEAF_KINDS.contains(&kind) {
        return Err(format!("Invalid foliage card {key}"));
    }
    let root = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../tree/assets/textures"
    ));
    Ok((path, root.join(path)))
}

pub fn decode(key: &str) -> Result<RgbaImage, String> {
    let (path, file) = card_path(key)?;
    let bytes = match std::fs::read(&file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => published(path)?,
        Err(e) => return Err(format!("{} {e}", file.display())),
    };
    crate::bc7::decode(&bytes, key)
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

    pub fn get(&mut self, d: &Device, q: &Queue, key: Option<&str>) -> TextureView {
        let name = key.unwrap_or("");
        if let Some(map) = self.textures.get(name) {
            return map.0.clone();
        }
        if is_card(name) {
            if card_path(name).is_ok_and(|(_, path)| !path.is_file()) {
                if !self.pending.iter().any(|(k, _)| k == name) {
                    let key = name.to_owned();
                    self.pending
                        .push((key.clone(), std::thread::spawn(move || decode(&key))));
                }
                // Hide the card until the actual cutout arrives, then rebake.
                return self.upload(d, q, name, RgbaImage::new(1, 1));
            }
            match decode(name) {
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
            let result = if !name.starts_with("flora/") {
                self.options(name).and_then(|options| {
                    let mut encoder = d.create_command_encoder(&Default::default());
                    let maps = self.flora.paint_texture(d, &mut encoder, &options)?;
                    q.submit([encoder.finish()]);
                    Ok((
                        maps.albedo.create_view(&Default::default()),
                        maps.detail.create_view(&Default::default()),
                    ))
                })
            } else {
                generated(name).and_then(|(o, leaf)| {
                    let bark = generated_bark(&self.library, &o, leaf)?;
                    self.flora.paint(d, q, &o, bark.as_ref(), leaf)
                })
            };
            match result {
                Ok((base, detail)) => return self.insert(name, base, Some(detail)),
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
    fn upload(&mut self, d: &Device, q: &Queue, name: &str, image: RgbaImage) -> TextureView {
        let (w, h) = image.dimensions();
        let base = texture(d, q, [w, h], 1, TextureFormat::Rgba8UnormSrgb, &image);
        self.insert(name, base, None)
    }
    fn insert(
        &mut self,
        name: &str,
        view: TextureView,
        detail: Option<TextureView>,
    ) -> TextureView {
        if self.textures.len() >= 64 {
            self.textures.clear();
        }
        self.textures.insert(name.into(), (view.clone(), detail));
        view
    }

    pub fn detail(&self, key: Option<&str>, fallback: &TextureView) -> TextureView {
        key.and_then(|key| self.textures.get(key))
            .and_then(|pair| pair.1.as_ref())
            .unwrap_or(fallback)
            .clone()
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
        usage: TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    };
    d.create_texture_with_data(q, &descriptor, util::TextureDataOrder::LayerMajor, data)
        .create_view(&Default::default())
}
pub fn generated(key: &str) -> Result<(procgena_flora::FloraOptions, bool), String> {
    let (kind, json) = key
        .strip_prefix("flora/")
        .and_then(|s| s.split_once('/'))
        .ok_or("Invalid flora texture")?;
    let options: procgena_flora::FloraOptions =
        serde_json::from_str(json).map_err(|e| e.to_string())?;
    Ok((options, kind == "leaf"))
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
            format!("flora/{kind}/{}", serde_json::to_string(&o).unwrap())
        };
        assert!(names_texture("texture/project_bark"));
        assert!(names_texture(&key("leaf", "project_bark")));
        assert!(names_texture(&key("bark", "project_bark")));
        assert!(!names_texture(&key("leaf", "")));
        assert!(!names_texture(&key("bark", "")));
        assert!(!names_texture("tree/leaves/maple-color-bc7.ktx2"));
    }

    #[test]
    fn authored_cards_have_a_published_source_without_local_assets() {
        for kind in procgena_flora::LEAF_KINDS {
            let key = format!("tree/leaves/{kind}-color-bc7.ktx2");
            let (relative, _) = card_path(&key).unwrap();
            let (base, hash) = card_source(relative).unwrap();
            assert!(base.starts_with("https://") && base.ends_with('/'), "{key}");
            assert_eq!(hash.len(), 64, "{key}");
        }
        assert!(card_path("tree/leaves/../maple-color-bc7.ktx2").is_err());
        assert!(!is_card("texture/maple"));
    }
}
