//! Draws the flowers, fruit and cones of trees and shrubs on their own, away from
//! the leaves that usually hide them.
use super::*;
use glam::{Quat, Vec3};
use procgena_gpu::flora_rig::{binding, class_name};
use procgena_gpu::{GpuMesh, PlacedSprig, Vertex};
use wgpu::util::DeviceExt;

/// Draws sheets of flower, fruit and cone models. Each plant gets four pictures in a
/// row: its first model from the front, then from the side, its last model at an
/// angle, and a few of them on the plant. Two plants share a row.
///
/// Set `PROCGENA_MODEL_GALLERY` to the folder for the sheets, or the test does
/// nothing. `PROCGENA_MODEL_SPECIES` picks the plants: recipe keys separated by
/// commas, or parts of keys. Set `PROCGENA_MODEL_LEAVES` to draw their leafy shoots
/// instead. `PROCGENA_MODEL_WIDTH` widens the picture on the plant by that factor.
#[test]
#[ignore = "requires a GPU and only draws pictures"]
fn contact_sheets_of_flower_models() {
    const N: u32 = 256;
    const PLANTS: usize = 16;
    let Some(folder) = std::env::var_os("PROCGENA_MODEL_GALLERY") else {
        return;
    };
    let words = std::env::var("PROCGENA_MODEL_SPECIES").unwrap_or_default();
    let words: Vec<_> = words.split(',').collect();
    let leaves = std::env::var_os("PROCGENA_MODEL_LEAVES").is_some();
    let width = std::env::var("PROCGENA_MODEL_WIDTH").map_or(1., |x| x.parse::<f32>().unwrap());
    let i = Instance::new(InstanceDescriptor::new_without_display_handle());
    let a = block_on(i.request_adapter(&Default::default())).unwrap();
    let (device, q) = block_on(a.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&device);
    let library = asset_library();
    let target = Target::new(&device, [N, N]);
    let output = readable_output(&device, [N, N]);
    let mut stage = Stage::new(&device);

    let keys: Vec<_> = library
        .entries("flora")
        .into_iter()
        .map(|entry| entry.key.clone())
        .filter(|key| words.iter().any(|word| key.contains(word)))
        .collect();
    let mut plants = vec![];
    for key in keys {
        // Grow the plant, then find the models of its flowers, fruit and cones.
        let mut plant = flora(&key);
        std::sync::Arc::make_mut(&mut plant.value)["game_level"] = "full".into();
        let mut e = device.create_command_encoder(&Default::default());
        let mesh = match super::super::grow(&generator, &device, &mut e, &plant, &library) {
            Ok(mesh) => mesh,
            Err(error) => {
                eprintln!("{key}: {error}");
                continue;
            }
        };
        let (tx, rx) = std::sync::mpsc::channel();
        mesh.measure(&device, &mut e, move |size| tx.send(size).unwrap());
        q.submit([e.finish()]);
        let (_, mut sprigs) = mesh.read_parts(&device, &q).unwrap();
        let size = rx.recv().unwrap().unwrap();
        if leaves {
            // Some shoots carry flowers among their leaves. Take those off.
            for sprig in &mut sprigs {
                let shoots = sprig.vertices.iter().any(is_leaf);
                sprig.vertices.retain(|v| shoots && !is_flower(v));
            }
        }
        let wanted = |s: &&PlacedSprig| {
            let shown = |v| if leaves { is_leaf(v) } else { is_flower(v) };
            !s.placements.is_empty() && s.vertices.iter().any(shown)
        };
        let models: Vec<_> = sprigs.iter().filter(wanted).collect();
        let [Some(first), Some(last)] = [models.first(), models.last()] else {
            continue;
        };

        // Aim at a model on the near side of the plant that faces the camera.
        let whole = View {
            grid: false,
            ..Default::default()
        };
        let [low, high] = [size.min, size.max].map(Vec3::from);
        let extent = (high - low).max_element();
        let eye = whole.axes()[2];
        let facing = |place: &&procgena_gpu::Placement| {
            let ahead = Quat::from_array(place.rotation) * Vec3::X;
            (Vec3::from(place.position).dot(eye) / extent + 0.3 * ahead.dot(eye)).to_bits() as i32
        };
        let place = first.placements.iter().max_by_key(facing).unwrap();
        let reach = |v: &Vertex| Vec3::from(v.position).length();
        let reach = place.scale * first.vertices.iter().map(reach).fold(0., f32::max);
        let mut close = View {
            zoom: (0.72 * extent / (2.5 * width * reach)).clamp(1., 2048.),
            ..whole
        };
        close.centre_on((Vec3::from(place.position) - 0.5 * (low + high)) / extent);

        // Draw the models alone, then the plant.
        let turned = |yaw, pitch| View {
            yaw,
            pitch,
            zoom: 1.4 * whole.zoom,
            ..whole
        };
        let front = turned(std::f32::consts::FRAC_PI_2, 0.);
        let [one, two] = [first, last].map(|sprig| alone(&device, &mesh, sprig));
        let views = [
            (&one, front),
            (&one, turned(0., 0.)),
            (&two, turned(0.8, 0.5)),
            (&mesh, close),
        ];
        let pictures = views
            .map(|(mesh, view)| photograph(&device, &q, &mut stage, mesh, &target, &output, view));
        let triangles = first.vertices.len() / 3;
        let count: usize = models.iter().map(|s| s.placements.len()).sum();
        plants.push((format!("{key} ({triangles} tris x {count})"), pictures));
    }

    // Lay out the sheets, and list their plants from left to right, row by row.
    for (page, plants) in plants.chunks(PLANTS).enumerate() {
        let rows = plants.len().div_ceil(2) as u32;
        let mut sheet = image::RgbaImage::new(8 * N, rows * N);
        for (at, (_, pictures)) in plants.iter().enumerate() {
            for (column, picture) in pictures.iter().enumerate() {
                let [x, y] = [4 * (at % 2) + column, at / 2].map(|at| at as i64 * i64::from(N));
                image::imageops::replace(&mut sheet, picture, x, y);
            }
        }
        let names: Vec<_> = plants.iter().map(|(name, _)| name.as_str()).collect();
        eprintln!("sheet {page}: {}", names.join(", "));
        let name = std::path::Path::new(&folder).join(format!("models_{page:02}.png"));
        sheet.save(name).unwrap();
    }
}

/// Draws each plant whole, then the leaves nearest the camera from close up, side by
/// side in one picture named after the plant. Plants keep their recipe's own detail, so
/// this works for small plants as well as trees and shrubs.
///
/// Set `PROCGENA_LEAF_GALLERY` to the folder for the pictures, or the test does
/// nothing. `PROCGENA_LEAF_SPECIES` lists the plants: recipe keys separated by commas,
/// each followed by a colon and the width of its close-up in metres, such as
/// `tg_salal:0.3`.
#[test]
#[ignore = "requires a GPU and only draws pictures"]
fn close_ups_of_leaves() {
    const N: u32 = 640;
    let Some(folder) = std::env::var_os("PROCGENA_LEAF_GALLERY") else {
        return;
    };
    let species = std::env::var("PROCGENA_LEAF_SPECIES").unwrap();
    let i = Instance::new(InstanceDescriptor::new_without_display_handle());
    let a = block_on(i.request_adapter(&Default::default())).unwrap();
    let (device, q) = block_on(a.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&device);
    let library = asset_library();
    let target = Target::new(&device, [N, N]);
    let output = readable_output(&device, [N, N]);
    let mut stage = Stage::new(&device);

    for plant in species.split(',') {
        let (key, width) = plant.split_once(':').unwrap();
        let width: f32 = width.parse().unwrap();
        let mut plant = flora(key);
        std::sync::Arc::make_mut(&mut plant.value)["game_level"] = "full".into();
        let mut e = device.create_command_encoder(&Default::default());
        let mesh = super::super::grow(&generator, &device, &mut e, &plant, &library).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        mesh.measure(&device, &mut e, move |size| tx.send(size).unwrap());
        q.submit([e.finish()]);
        let (vertices, sprigs) = mesh.read_parts(&device, &q).unwrap();
        let size = rx.recv().unwrap().unwrap();
        let [low, high] = [size.min, size.max].map(Vec3::from);
        let extent = (high - low).max_element();
        let whole = View {
            grid: false,
            ..Default::default()
        };
        let mut close = View {
            pitch: 0.8,
            zoom: (1.44 * extent / width).clamp(1., 2048.),
            ..whole
        };

        // Find the leaf that is nearest the camera and faces it best.
        let eye = close.axes()[2];
        let middle = 0.5 * (low + high);
        let score = |point: Vec3, normal: Vec3| {
            (point - middle).dot(eye) / extent + 0.3 * normal.dot(eye).abs()
        };
        let mut best = (f32::NEG_INFINITY, middle);
        let mut consider = |point: Vec3, normal: Vec3| {
            let score = score(point, normal);
            if score > best.0 {
                best = (score, point);
            }
        };
        for v in vertices.iter().filter(|v| is_leaf(v)) {
            consider(v.position.into(), v.normal.into());
        }
        for sprig in &sprigs {
            for place in &sprig.placements {
                let turn = Quat::from_array(place.rotation);
                for v in sprig.vertices.iter().filter(|v| is_leaf(v)) {
                    let point = turn * Vec3::from(v.position) * place.scale;
                    consider(
                        Vec3::from(place.position) + point,
                        turn * Vec3::from(v.normal),
                    );
                }
            }
        }
        close.centre_on((best.1 - middle) / extent);

        // Draw both views next to each other.
        let mut sheet = image::RgbaImage::new(2 * N, N);
        for (column, view) in [whole, close].into_iter().enumerate() {
            let picture = photograph(&device, &q, &mut stage, &mesh, &target, &output, view);
            image::imageops::replace(&mut sheet, &picture, column as i64 * i64::from(N), 0);
        }
        eprintln!("{key}: {extent:.2} m across");
        sheet
            .save(std::path::Path::new(&folder).join(format!("{key}.png")))
            .unwrap();
    }
}

/// Draws every plant twice, side by side: whole, and close to its nearest leaves or
/// flowers. Each plant gets a picture named after its recipe key, so that two runs can be
/// compared plant by plant. Plants keep their recipe's own detail, unless
/// `PROCGENA_PLANT_DETAIL` names another, such as `balanced`.
///
/// Set `PROCGENA_PLANT_PICTURES` to the folder for the pictures, or the test does
/// nothing. `PROCGENA_PLANT_KEYS` picks the plants: parts of recipe keys, separated by
/// commas. `PROCGENA_PLANT_SETTINGS` changes their settings: a JSON object such as
/// `{"cutHeight": 2}`. `PROCGENA_PLANT_PART` draws a share of them, such as `2/4` for the second
/// quarter, so that several runs can work side by side. Plants that cannot be drawn are
/// listed in `failed_<part>.txt`.
#[test]
#[ignore = "requires a GPU and only draws pictures"]
fn pictures_of_plants() {
    const N: u32 = 320;
    let Some(folder) = std::env::var_os("PROCGENA_PLANT_PICTURES") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let words = std::env::var("PROCGENA_PLANT_KEYS").unwrap_or_default();
    let words: Vec<_> = words.split(',').collect();
    let changes = std::env::var("PROCGENA_PLANT_SETTINGS").unwrap_or("{}".into());
    let changes: serde_json::Value = serde_json::from_str(&changes).unwrap();
    let part = std::env::var("PROCGENA_PLANT_PART").unwrap_or("1/1".into());
    let (part, parts) = part.split_once('/').unwrap();
    let [part, parts] = [part, parts].map(|n| n.parse::<usize>().unwrap());
    let i = Instance::new(InstanceDescriptor::new_without_display_handle());
    let a = block_on(i.request_adapter(&Default::default())).unwrap();
    let (device, q) = block_on(a.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&device);
    let library = asset_library();
    let target = Target::new(&device, [N, N]);
    let output = readable_output(&device, [N, N]);
    let mut stage = Stage::new(&device);

    let keys: Vec<_> = library
        .entries("flora")
        .into_iter()
        .map(|entry| entry.key.clone())
        .filter(|key| words.iter().any(|word| key.contains(word)))
        .skip(part - 1)
        .step_by(parts)
        .collect();
    let mut failed = String::new();
    for key in keys {
        let mut plant = flora(&key);
        let options = std::sync::Arc::make_mut(&mut plant.value);
        options["game_level"] = "full".into();
        if let Ok(detail) = std::env::var("PROCGENA_PLANT_DETAIL") {
            options["recipe"]["detail"] = detail.into();
        }
        let changes = changes.as_object().into_iter().flatten();
        for (setting, value) in changes.map(|(setting, value)| (setting, value.clone())) {
            options["recipe"][setting] = value;
        }
        let mut e = device.create_command_encoder(&Default::default());
        let mesh = match super::super::grow(&generator, &device, &mut e, &plant, &library) {
            Ok(mesh) => mesh,
            Err(error) => {
                failed += &format!("{key}: {error}\n");
                continue;
            }
        };
        let (tx, rx) = std::sync::mpsc::channel();
        mesh.measure(&device, &mut e, move |size| tx.send(size).unwrap());
        q.submit([e.finish()]);
        let read = mesh.read_parts(&device, &q);
        let (size, vertices, sprigs) = match (rx.recv().unwrap(), read) {
            (Ok(size), Ok((vertices, sprigs))) => (size, vertices, sprigs),
            (Err(error), _) => {
                failed += &format!("{key}: {error}\n");
                continue;
            }
            (_, Err(error)) => {
                failed += &format!("{key}: {error}\n");
                continue;
            }
        };

        // Aim at the first stem that is cut, or else at the leaf or flower nearest the camera,
        // and show a fixed share of the plant.
        let whole = View {
            grid: false,
            ..Default::default()
        };
        let [low, high] = [size.min, size.max].map(Vec3::from);
        let extent = (high - low).max_element();
        let middle = 0.5 * (low + high);
        let eye = whole.axes()[2];
        let own = vertices
            .iter()
            .filter(|v| is_leaf(v) || is_flower(v))
            .map(|v| Vec3::from(v.position));
        let placed = sprigs
            .iter()
            .flat_map(|sprig| sprig.placements.iter().map(|p| Vec3::from(p.position)));
        let cut = vertices
            .iter()
            .filter(|v| class_name(binding(v).kind) == "Cut end")
            .min_by_key(|v| binding(v).source);
        let nearest = cut.map(|v| Vec3::from(v.position)).unwrap_or_else(|| {
            own.chain(placed)
                .max_by(|a, b| a.dot(eye).total_cmp(&b.dot(eye)))
                .unwrap_or(middle)
        });
        let shown = extent.min(0.25 * extent + 0.15);
        let mut close = View {
            zoom: (1.44 * extent / shown).clamp(1., 2048.),
            ..whole
        };
        close.centre_on((nearest - middle) / extent);

        let mut sheet = image::RgbaImage::new(2 * N, N);
        for (column, view) in [whole, close].into_iter().enumerate() {
            let picture = photograph(&device, &q, &mut stage, &mesh, &target, &output, view);
            image::imageops::replace(&mut sheet, &picture, column as i64 * i64::from(N), 0);
        }
        sheet.save(folder.join(format!("{key}.png"))).unwrap();
    }
    std::fs::write(folder.join(format!("failed_{part}.txt")), failed).unwrap();
}

/// Conifers clipped to a box have the same hue as whole ones from the same distance, and nearly
/// the same brightness, although each of their many more branches has fewer needles.
///
/// Set `PROCGENA_PLANT_PICTURES` to a folder to keep the pictures.
#[test]
#[ignore = "requires a GPU"]
fn clipped_conifers_are_as_green_as_whole_ones() {
    const N: u32 = 512;
    // The width of the view in metres.
    const WIDTH: f32 = 1.5;
    let i = Instance::new(InstanceDescriptor::new_without_display_handle());
    let a = block_on(i.request_adapter(&Default::default())).unwrap();
    let (device, q) = block_on(a.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&device);
    let library = asset_library();
    let target = Target::new(&device, [N, N]);
    let output = readable_output(&device, [N, N]);
    let mut stage = Stage::new(&device);
    let folder = std::env::var_os("PROCGENA_PLANT_PICTURES");

    // The mean colour of the upper crown.
    let mut colour = |key: &str, name: &str, caps: [f64; 3]| {
        let mut plant = flora(key);
        let options = std::sync::Arc::make_mut(&mut plant.value);
        options["game_level"] = "full".into();
        options["recipe"]["detail"] = "sprigs".into();
        for (setting, cap) in ["heightCap", "widthCap", "depthCap"].into_iter().zip(caps) {
            options["recipe"][setting] = cap.into();
        }
        let mut e = device.create_command_encoder(&Default::default());
        let mesh = super::super::grow(&generator, &device, &mut e, &plant, &library).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        mesh.measure(&device, &mut e, move |size| tx.send(size).unwrap());
        q.submit([e.finish()]);
        device.poll(PollType::wait_indefinitely()).unwrap();
        let size = rx.recv().unwrap().unwrap();
        let [low, high] = [size.min, size.max].map(Vec3::from);

        // Aim at the upper crown, which hides the trunk.
        let extent = (high - low).max_element();
        let mut view = View {
            grid: false,
            zoom: 1.44 * extent / WIDTH,
            ..Default::default()
        };
        view.centre_on(Vec3::Y * (0.5 * (high.y - low.y) - 0.7) / extent);
        let mut shoot = |view| photograph(&device, &q, &mut stage, &mesh, &target, &output, view);
        let picture = shoot(view);
        if let Some(folder) = &folder {
            let path = std::path::Path::new(folder).join(format!("{key}_{name}.png"));
            picture.save(path).unwrap();
        }

        // Count only the pixels that change when the plant moves out of sight.
        view.centre_on(Vec3::Y * 10.);
        let backdrop = shoot(view);
        let (mut sum, mut count) = ([0.; 3], 0.);
        for (pixel, behind) in picture.pixels().zip(backdrop.pixels()) {
            if pixel != behind {
                sum = std::array::from_fn(|c| sum[c] + f64::from(pixel[c]));
                count += 1.;
            }
        }
        assert!(count > 0.3 * f64::from(N * N), "{key}: {count} pixels");
        sum.map(|c| c / count)
    };

    let colours = [
        ("tg_english_yew", [4., 3., 3.]),
        ("tg_northern_white_cedar", [5., 2., 2.]),
    ]
    .map(|(key, caps)| {
        let whole = colour(key, "whole", [0.; 3]);
        let clipped = colour(key, "clipped", caps);
        eprintln!("{key}: whole {whole:.1?}, clipped {clipped:.1?}");
        (key, whole, clipped)
    });
    for (key, whole, clipped) in colours {
        // Twigs that show through the needles add red.
        let red = |[red, green, _]: [f64; 3]| red / green;
        let browner = red(clipped) / red(whole);
        assert!(
            (0.92..1.08).contains(&browner),
            "{key}: {clipped:.0?} for {whole:.0?}"
        );

        // Clipping brings another part of the crown to the top, with its own shade.
        let light = clipped.iter().sum::<f64>() / whole.iter().sum::<f64>();
        assert!(
            (0.75..1.25).contains(&light),
            "{key}: {light:.2} times as bright"
        );
    }
}

/// Whether a vertex belongs to a flower, fruit or cone.
pub(super) fn is_flower(v: &Vertex) -> bool {
    matches!(class_name(binding(v).kind), "Flower" | "Fruit" | "Cone")
}

/// Whether a vertex belongs to a leaf.
pub(super) fn is_leaf(v: &Vertex) -> bool {
    class_name(binding(v).kind) == "Blade"
}

/// A mesh of one model without its plant.
fn alone(device: &Device, plant: &GpuMesh, sprig: &PlacedSprig) -> GpuMesh {
    mesh_of(device, &sprig.vertices, plant.materials.clone())
}

/// A mesh of these triangles.
pub(super) fn mesh_of(
    device: &Device,
    vertices: &[Vertex],
    materials: procgena_gpu::Materials,
) -> GpuMesh {
    // The bounds hold the negated minimum, then the maximum, as ordered integers.
    let mut far = [f32::NEG_INFINITY; 6];
    for v in vertices {
        for (axis, x) in v.position.into_iter().enumerate() {
            far[axis] = far[axis].max(-x);
            far[axis + 3] = far[axis + 3].max(x);
        }
    }
    let ordered = |x: f32| {
        let bits = x.to_bits();
        if bits >> 31 == 0 {
            bits | 1 << 31
        } else {
            !bits
        }
    };
    let mut bounds = [0; 8];
    bounds[..6].copy_from_slice(&far.map(ordered));

    let buffer = |contents: &[u8], usage| {
        device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Picture mesh"),
            contents,
            usage,
        })
    };
    GpuMesh {
        vertices: buffer(bytemuck::cast_slice(vertices), BufferUsages::VERTEX),
        vertex_count: vertices.len() as u32,
        indirect: None,
        bounds: buffer(bytemuck::bytes_of(&bounds), BufferUsages::STORAGE),
        materials,
        sprigs: None,
    }
}

/// Draws `mesh` and returns the picture. `output` must be square.
pub(super) fn photograph(
    device: &Device,
    q: &Queue,
    stage: &mut Stage,
    mesh: &GpuMesh,
    target: &Target,
    output: &Texture,
    view: View,
) -> image::RgbaImage {
    let n = output.width();
    let row = (n * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&BufferDescriptor {
        label: Some("Flower model picture"),
        size: u64::from(n * row),
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut e = device.create_command_encoder(&Default::default());
    let picture = output.create_view(&Default::default());
    stage.draw(q, device, &mut e, mesh, target, &picture, view, None);
    e.copy_texture_to_buffer(
        output.as_image_copy(),
        TexelCopyBufferInfo {
            buffer: &buffer,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        output.size(),
    );
    q.submit([e.finish()]);
    buffer.map_async(MapMode::Read, .., |r| r.unwrap());
    device.poll(PollType::wait_indefinitely()).unwrap();
    let bytes = buffer.get_mapped_range(..).unwrap();
    image::RgbaImage::from_fn(n, n, |x, y| {
        let at = (y * row + 4 * x) as usize;
        image::Rgba(bytes[at..at + 4].try_into().unwrap())
    })
}
