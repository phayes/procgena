//! Export the original map planes and the live GPU replacements for inspection.
//! Pass a fresh output directory and optionally a previous export directory.
//! Original BC7 inputs are local and checksum verified.
#[path = "../../src/bc7.rs"]
mod bc7;

use futures_lite::future::block_on;
use image::{ColorType, RgbaImage};
use procgena_gpu::flora_maps::Painter;
use procgena_texture::{TextureOptions, TextureRecipe};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    error::Error,
    fs,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn original(family: &str, file: &Value) -> Result<RgbaImage> {
    let name = file["path"].as_str().ok_or("Missing path")?;
    let local = root(family).join(name);
    let path = if local.exists() {
        local
    } else {
        dirs::cache_dir()
            .ok_or("No texture cache")?
            .join("procgena/textures")
            .join(family)
            .join(name)
    };
    let bytes = fs::read(&path).map_err(|e| format!("{} {e}", path.display()))?;
    let hash: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if file["sha256"] != hash {
        return Err(format!("Checksum mismatch in {}", path.display()).into());
    }
    let pixels = bc7::decode(&bytes, name)?;
    if file["width"] != pixels.width() || file["height"] != pixels.height() {
        return Err(format!("Wrong size for {name}").into());
    }
    Ok(pixels)
}

fn root(family: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(family)
        .join("assets/textures")
}

// RGB planes retain their encoded values. Split scalar channels without a
// colour transform. The GPU readback stores height in A, metallic in B.
fn plane(
    dir: &Path,
    name: &str,
    (w, h): (u32, u32),
    rgba: &[u8],
    channel: Option<usize>,
) -> Result<()> {
    let path = dir.join(format!("{name}.png"));
    if let Some(c) = channel {
        let data: Vec<_> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| pixel[c])
            .collect();
        image::save_buffer(path, &data, w, h, ColorType::L8)?;
    } else {
        image::save_buffer(path, rgba, w, h, ColorType::Rgba8)?;
    }
    Ok(())
}

fn render(
    dir: &Path,
    painter: &Painter,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    options: &TextureOptions,
    packed: bool,
) -> Result<()> {
    let gpu = painter.readback_texture(device, queue, options)?;
    let res = (gpu.size, gpu.size);
    plane(dir, "gpu-color", res, &gpu.albedo, None)?;
    plane(dir, "gpu-normal", res, &gpu.normal, None)?;
    plane(dir, "gpu-roughness", res, &gpu.orm, Some(1))?;
    if packed {
        plane(dir, "gpu-occlusion", res, &gpu.orm, Some(0))?;
        plane(dir, "gpu-height", res, &gpu.orm, Some(3))?;
    }
    Ok(())
}

// Compare decoded pixels so a different PNG encoder cannot flag a change.
// Keep the previous maps local so the export can be moved as a unit.
fn compare_previous(out: &Path, previous: &Path, rows: &mut [Value]) -> Result<()> {
    let baseline: Vec<Value> = serde_json::from_slice(&fs::read(previous.join("manifest.json"))?)?;
    let mut changed = BTreeMap::new();
    for row in rows {
        let id = row["id"].as_str().ok_or("Missing ID")?;
        // A rename doesn't change the reference scan. Pair the same family's
        // source images and check their hashes before reading the old maps.
        let Some(old) = baseline.iter().find(|old| {
            old["id"] == id
                || (row["original"].is_string()
                    && old["family"] == row["family"]
                    && old["original"] == row["original"])
                || (row["standalone"] == true
                    && old["standalone"] == true
                    && old["title"] == row["title"])
        }) else {
            row["added"] = json!(true);
            continue;
        };
        if row["sha256"] != old["sha256"] {
            return Err(format!("Different originals for {id}").into());
        }
        if !changed.contains_key(id) {
            let prior_id = old["id"]
                .as_str()
                .filter(|s| {
                    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                })
                .ok_or("Invalid previous recipe ID")?;
            let mut files = Vec::new();
            let mut different = false;
            for map in ["color", "normal", "roughness", "occlusion", "height"] {
                let file = format!("gpu-{map}.png");
                let current = out.join(id).join(&file);
                if !current.exists() {
                    continue;
                }
                let prior = previous.join(prior_id).join(file);
                different |= image::open(&current)? != image::open(&prior)?;
                files.push((prior, out.join(id).join(format!("previous-{map}.png"))));
            }
            if different {
                for (src, dst) in files {
                    fs::copy(src, dst)?;
                }
            }
            changed.insert(id.to_owned(), different);
        }
        if changed[id] {
            row["previous"] = old["options"].clone();
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("Expected output directory")?);
    let previous = args.next().map(PathBuf::from);
    fs::create_dir(&out)?;
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = block_on(adapter.request_device(&Default::default()))?;
    let painter = Painter::default();
    // The built-in textures, from the assets folder.
    let library = procgena_gpu::asset_library();
    let mut rows = vec![];
    let mut processed = BTreeMap::new();
    for family in ["tree", "deadwood", "stone", "terrain", "clump", "mushroom"] {
        let manifest: Value =
            serde_json::from_slice(&fs::read(root(family).join("assets_manifest.json"))?)?;
        for asset in manifest["assets"].as_array().ok_or("Missing assets")? {
            let category = asset["category"].as_str().ok_or("Missing category")?;
            if category == "stalks" || (category == "leaves" && family != "clump") {
                continue;
            }
            let source = asset["id"].as_str().ok_or("Missing ID")?;
            let recipe = TextureRecipe::for_source(&library, source)
                .ok_or_else(|| format!("Missing surface recipe for {family}/{source}"))?;
            let id = recipe.key.to_string();
            let options = &recipe.texture;
            let files: BTreeMap<_, _> = asset["files"]
                .as_array()
                .ok_or("Missing files")?
                .iter()
                .filter(|f| f["size"] == "512" && f["format"] == "bc7")
                .map(|f| (f["map"].as_str().unwrap_or_default(), f))
                .collect();
            let packed = files.contains_key("orh");
            let shape = if packed { "orh" } else { "roughness" };
            let mut maps = BTreeMap::new();
            let mut hashes = BTreeMap::new();
            for name in ["color", "normal", shape] {
                let file = files
                    .get(name)
                    .ok_or_else(|| format!("Missing {family}/{id} {name}"))?;
                maps.insert(name, original(family, file)?);
                hashes.insert(name, file["sha256"].clone());
            }
            let size = maps["color"].dimensions();
            if maps.values().any(|image| image.dimensions() != size) {
                return Err(format!("Mismatched dimensions for {id}").into());
            }
            rows.push(json!({
                "family":family, "category":category, "id":id, "original":asset["id"],
                "title":recipe.name, "description":recipe.description,
                "sourceTitle":asset["title"], "authors":asset["authors"], "source":asset["source"],
                "url":asset["sourceUrl"], "license":asset["license"], "size":size,
                "packed":packed, "options":options, "sha256":hashes
            }));
            // Share output only if all original hashes agree across families.
            if let Some(first) = processed.get(&id) {
                if first != &hashes {
                    return Err(format!("Distinct inputs share the key {id}").into());
                }
                continue;
            }
            let dir = out.join(&id);
            fs::create_dir(&dir)?;
            render(&dir, &painter, &device, &queue, options, packed)?;
            for name in ["color", "normal"] {
                plane(&dir, &format!("original-{name}"), size, &maps[name], None)?;
            }
            for (name, src) in [("roughness", 1), ("occlusion", 0), ("height", 2)] {
                if packed || name == "roughness" {
                    plane(
                        &dir,
                        &format!("original-{name}"),
                        size,
                        &maps[shape],
                        Some(src),
                    )?;
                }
            }
            processed.insert(id.clone(), hashes);
            println!("{} • {id}", processed.len());
        }
    }
    let entries = rows.len();
    for entry in library.entries("texture") {
        let recipe: std::sync::Arc<TextureRecipe> =
            library.resolve(&format!("builtin:{}", entry.key))?;
        let id = recipe.key.as_ref();
        if processed.contains_key(id) {
            continue;
        }
        let dir = out.join(id);
        fs::create_dir(&dir)?;
        render(&dir, &painter, &device, &queue, &recipe.texture, true)?;
        rows.push(json!({
            "family":"standalone", "category":recipe.group, "id":id,
            "title":recipe.name, "description":recipe.description,
            "packed":true, "options":recipe.texture, "standalone":true
        }));
    }
    if let Some(path) = previous {
        compare_previous(&out, &path, &mut rows)?;
    }
    let data = serde_json::to_string(&rows)?.replace('<', "\\u003c");
    fs::write(
        out.join("manifest.json"),
        serde_json::to_string_pretty(&rows)?,
    )?;
    fs::write(
        out.join("index.html"),
        include_str!("index.html").replace("__MANIFEST__", &data),
    )?;
    println!(
        "{} family entries, {} recipe IDs",
        entries,
        processed.len() + rows.len() - entries
    );
    Ok(())
}
