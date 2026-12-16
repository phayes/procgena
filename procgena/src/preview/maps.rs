//! Share the original BC7 assets with export, including on devices where
//! the Bevy renderer has not requested native BC texture support.
use image::RgbaImage;
use std::{
    collections::HashMap,
    io::Read,
    path::{Component, Path},
};
use wgpu::{util::DeviceExt, *};

#[derive(Default)]
pub struct Maps {
    flora: procgena_gpu::flora_maps::Painter,
    paint_error: Option<String>,
    textures: HashMap<String, (TextureView, Option<TextureView>)>,
    pending: Vec<(String, std::thread::JoinHandle<Result<RgbaImage, String>>)>,
}
fn published(family: &str, path: &str) -> Result<Vec<u8>, String> {
    use crate::download::{cached_or_fetch, http_fetch};
    let manifest = match family {
        "tree" => include_str!("../../../tree/assets/textures/assets_manifest.json"),
        "stone" => include_str!("../../../stone/assets/textures/assets_manifest.json"),
        "deadwood" => include_str!("../../../deadwood/assets/textures/assets_manifest.json"),
        "mushroom" => include_str!("../../../mushroom/assets/textures/assets_manifest.json"),
        _ => return Err("No texture catalogue for this family".into()),
    };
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
    let cache = dirs::cache_dir().map(|dir| dir.join("procgena/textures").join(family).join(path));
    cached_or_fetch(cache.as_deref(), path, hash, http_fetch(base))
}
fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

pub fn decode(key: &str) -> Result<RgbaImage, String> {
    let (family, path) = key.split_once('/').ok_or("Missing texture family")?;
    if !procgena_gpu::KINDS.contains(&family)
        || Path::new(path)
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err("Invalid texture name".into());
    }
    let file = root().join(family).join("assets/textures").join(path);
    let bytes = match std::fs::read(&file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => published(family, path)?,
        Err(e) => return Err(format!("{} {e}", file.display())),
    };
    let reader = ktx2::Reader::new(&bytes).map_err(|e| format!("{e:?}"))?;
    let header = reader.header();
    let (w, h) = (header.pixel_width, header.pixel_height);
    let level = reader.levels().next().ok_or("Missing texture level")?;
    let mut unpacked = Vec::new();
    let data = if header.supercompression_scheme.is_some() {
        let mut decoder =
            ruzstd::decoding::StreamingDecoder::new(level.data).map_err(|e| e.to_string())?;
        decoder
            .read_to_end(&mut unpacked)
            .map_err(|e| e.to_string())?;
        unpacked.as_slice()
    } else {
        level.data
    };
    if w % 4 != 0 || h % 4 != 0 || w as usize * h as usize != data.len() {
        return Err(format!("Invalid BC7 image {key}"));
    }
    let mut pixels = RgbaImage::new(w, h);
    let mut tile = [0u8; 64];
    for (i, block) in data.as_chunks::<16>().0.iter().enumerate() {
        bcdec_rs::bc7(block, &mut tile, 16);
        let start = i / (w as usize / 4) * 4 * w as usize + i % (w as usize / 4) * 4;
        for row in 0..4 {
            let at = (start + row * w as usize) * 4;
            pixels.as_mut()[at..at + 16].copy_from_slice(&tile[row * 16..row * 16 + 16]);
        }
    }
    Ok(pixels)
}
impl Maps {
    #[cfg(test)]
    pub fn finish_loading(&mut self, d: &Device, q: &Queue) -> bool {
        let mut refreshed = false;
        while !self.pending.is_empty() || self.paint_error.is_some() {
            let (changed, error) = self.poll(d, q);
            assert!(error.is_none(), "{error:?}");
            refreshed |= changed;
            if !self.pending.is_empty() {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        refreshed
    }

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
        // A bake may run immediately after generation. Paint locally before
        // binding the atlas so no placeholder is captured in an impostor.
        if name.starts_with("flora/") {
            match generated(name).and_then(|(o, leaf)| self.flora.paint(d, q, &o, leaf)) {
                Ok((base, detail)) => return self.insert(name, base, Some(detail)),
                Err(e) => {
                    self.paint_error = Some(format!("Flora texture unavailable · {e}"));
                    // Satisfy the bind group layout while the caller finishes
                    // encoding. Never cache this view under the failed key.
                    return self.get(d, q, None);
                }
            }
        } else if let Some((family, path)) = name.split_once('/') {
            if root()
                .join(family)
                .join("assets/textures")
                .join(path)
                .is_file()
            {
                match decode(name) {
                    Ok(image) => return self.upload(d, q, name, image),
                    Err(e) => bevy::log::warn!("{e}"),
                }
            } else {
                let key = name.to_owned();
                self.pending
                    .push((key.clone(), std::thread::spawn(move || decode(&key))));
            }
        }
        // Keep alpha testing meaningful while the leaf image is in flight.
        let fallback = if name.contains("/leaves/") {
            RgbaImage::from_fn(64, 64, |x, y| {
                let a = (x as f32 - 31.5) / 21.;
                let b = (y as f32 - 31.5) / 31.;
                image::Rgba([141, 185, 91, if a * a + b * b < 1. { 255 } else { 0 }])
            })
        } else {
            RgbaImage::from_pixel(1, 1, image::Rgba([255; 4]))
        };
        self.upload(d, q, name, fallback)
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
