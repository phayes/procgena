//! Checksums of plants, to find out which ones a change to the code alters.
use super::*;
use procgena_core::ContentHasher;
use std::fmt::Write;

/// Writes a line for each built-in plant to the file named by `PROCGENA_FLORA_SUMS`: its key
/// and checksums of its mesh with its sprigs, of their places and of its painted leaves. Run it
/// before and after a change, and compare the files.
///
/// `PROCGENA_FLORA_SPECIES` picks plants: parts of names, separated by commas. To share the work
/// between processes, give each a file of its own and a part of the plants in
/// `PROCGENA_FLORA_SHARD`, such as `0/4` to `3/4`.
#[test]
#[ignore = "requires a GPU, and writes a file to compare"]
fn write_checksums_of_plants() {
    let Ok(path) = std::env::var("PROCGENA_FLORA_SUMS") else {
        return;
    };
    let (d, q) = device();
    let generator = Generator::new(&d);
    let painter = crate::flora_maps::Painter::default();
    let words = std::env::var("PROCGENA_FLORA_SPECIES").unwrap_or_default();
    let words: Vec<_> = words.split(',').collect();
    let sum = |bytes: &[u8]| {
        let mut hash = ContentHasher::new();
        hash.write_bytes(bytes);
        hash.finish()
    };

    let shard = std::env::var("PROCGENA_FLORA_SHARD").unwrap_or("0/1".into());
    let (shard, shards) = shard.split_once('/').expect("a number and a count");
    let [shard, shards] = [shard, shards].map(|n| n.parse::<usize>().unwrap());

    let mut lines = String::new();
    for species in procgena_flora::species().skip(shard).step_by(shards) {
        if !words.iter().any(|word| species.contains(word)) {
            continue;
        }
        let key = procgena_flora::profile(species).unwrap()["key"]
            .as_str()
            .unwrap();
        let mut recipe = (*crate::test_library::flora(key)).clone();
        recipe.flora.game_level = procgena_flora::GameLevel::Full;
        recipe.flora.recipe.resolution = 128;

        // The mesh, the models and where they are.
        let bark = Some(recipe.flora.bark_texture.as_str())
            .filter(|name| !name.is_empty())
            .map(|name| procgena_texture::TextureOptions::find(&asset_library(), name).unwrap());
        let mut encoder = d.create_command_encoder(&Default::default());
        let specimen = Specimen::of(&recipe);
        let mesh = generator
            .encode_flora(&d, &mut encoder, &specimen, bark.as_ref(), false)
            .unwrap_or_else(|error| panic!("{key}: {error}"));
        q.submit([encoder.finish()]);
        let (mut vertices, sprigs) = mesh.read_parts(&d, &q).unwrap();
        let mut places: Vec<crate::Placement> = vec![];
        for sprig in &sprigs {
            vertices.extend_from_slice(&sprig.vertices);
            places.extend_from_slice(&sprig.placements);
        }

        // Passes that run side by side write triangles and places in any order.
        let mut triangles: Vec<_> = vertices.as_chunks::<3>().0.iter().collect();
        triangles.sort_unstable_by(|a, b| {
            bytemuck::cast_slice::<_, u8>(*a).cmp(bytemuck::cast_slice(*b))
        });
        places.sort_unstable_by(|a, b| bytemuck::bytes_of(a).cmp(bytemuck::bytes_of(b)));
        let triangles: Vec<_> = triangles.into_iter().flatten().copied().collect();

        let maps = painter
            .readback(&d, &q, &recipe.flora, None, true)
            .unwrap_or_else(|error| panic!("{key}: {error}"));
        writeln!(
            lines,
            "{key} {} {:016x} {:016x} {:016x}",
            vertices.len(),
            sum(bytemuck::cast_slice(&triangles)),
            sum(bytemuck::cast_slice(&places)),
            sum(&maps.albedo),
        )
        .unwrap();
    }
    std::fs::write(path, lines).unwrap();
}
