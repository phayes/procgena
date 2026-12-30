//! Compares sprigs with the leaf cards they replace.
use super::*;

/// What growing one plant's sprigs showed, compared with its leaf cards.
#[derive(Default)]
struct SprigReport {
    /// What is wrong with the sprigs. Empty if nothing is.
    faults: Vec<String>,
    /// Triangles in the whole plant with cards, and with sprigs.
    triangles: [u32; 2],
    models: usize,
    placements: usize,
    /// For each botanical class, the share of its models inside the painted outline.
    inside: std::collections::BTreeMap<u32, f32>,
    /// The share of the painted leaves that the modelled ones fill.
    filled: Option<f32>,
}

/// Size in metres of a plant drawn with cards, along x, y and z. Counts only the parts of
/// each card where `pictures` shows a leaf or flower, and not the clear edges around them.
fn visible_size(vertices: &[Vertex], pictures: &procgena_flora::Maps) -> [f32; 3] {
    const STEPS: u32 = 16;
    let side = pictures.size as usize;
    let opaque = |uv: glam::Vec2| {
        let [x, y] = uv
            .to_array()
            .map(|x| ((x * side as f32) as usize).min(side - 1));
        pictures.albedo[(y * side + x) * 4 + 3] > 127
    };
    let [mut low, mut high] = [glam::Vec3::MAX, glam::Vec3::MIN];
    for t in vertices.as_chunks::<3>().0 {
        // A triangle inside the box found so far cannot make it larger.
        let [a, b, c] = t.map(|v| glam::Vec3::from(v.position));
        if a.min(b).min(c).cmpge(low).all() && a.max(b).max(c).cmple(high).all() {
            continue;
        }
        if t[0].part != 2 {
            low = low.min(a).min(b).min(c);
            high = high.max(a).max(b).max(c);
            continue;
        }

        // Look at points spread evenly over the card.
        let [ua, ub, uc] = t.map(|v| glam::Vec2::from(v.uv));
        for i in 0..=STEPS {
            for j in 0..=STEPS - i {
                let [x, y] = [i, j].map(|n| n as f32 / STEPS as f32);
                if opaque(ua + (ub - ua) * x + (uc - ua) * y) {
                    let at = a + (b - a) * x + (c - a) * y;
                    low = low.min(at);
                    high = high.max(at);
                }
            }
        }
    }
    (high - low).to_array()
}

/// Size in metres of all `vertices` together, along x, y and z.
fn span(vertices: &[Vertex]) -> [f32; 3] {
    let places = vertices.iter().map(|v| glam::Vec3::from(v.position));
    let start = [glam::Vec3::MAX, glam::Vec3::MIN];
    let [low, high] = places.fold(start, |[low, high], at| [low.min(at), high.max(at)]);
    (high - low).to_array()
}

/// Grows `recipe`, which must ask for sprigs, and compares it with the same plant
/// drawn with cards.
fn check_sprigs(
    d: &wgpu::Device,
    q: &wgpu::Queue,
    generator: &Generator,
    painter: &crate::flora_maps::Painter,
    recipe: &procgena_flora::FloraRecipe,
) -> Result<SprigReport, String> {
    let mut report = SprigReport::default();
    let mut cards = recipe.clone();
    cards.flora = cards.flora.without_sprigs();
    let grow = |recipe: &procgena_flora::FloraRecipe| {
        let options = &recipe.flora;
        let bark = (!options.bark_texture.is_empty()).then(|| {
            procgena_texture::TextureOptions::find(&asset_library(), &options.bark_texture).unwrap()
        });
        let mut encoder = d.create_command_encoder(&Default::default());
        let spec = Specimen::of(recipe);
        let mesh = generator.encode_flora(d, &mut encoder, &spec, bark.as_ref(), false)?;
        let (tx, rx) = std::sync::mpsc::channel();
        mesh.measure(d, &mut encoder, move |r| tx.send(r).unwrap());
        q.submit([encoder.finish()]);
        d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let size = rx.try_recv().unwrap().map_err(|e| e.to_string())?;
        Ok::<_, String>((mesh, size))
    };
    let (mesh, size) = grow(recipe)?;
    let (card_mesh, card_size) = grow(&cards).map_err(|e| format!("with cards: {e}"))?;
    let (wood, sprigs) = mesh.read_parts(d, q).map_err(|e| e.to_string())?;
    report.triangles = [card_size.triangles, size.triangles];
    report.models = sprigs.len();
    report.placements = sprigs.iter().map(|s| s.placements.len()).sum();
    let mut fault = |text: String| report.faults.push(text);

    // Every model has triangles with sound corners, and together with the wood they
    // add up to the reported count.
    let count = |s: &PlacedSprig| s.vertices.len() * s.placements.len();
    let total = wood.len() + sprigs.iter().map(count).sum::<usize>();
    if size.triangles as usize * 3 != total {
        fault(format!(
            "reports {} triangles, has {}",
            size.triangles,
            total / 3
        ));
    }
    let sound = |v: &Vertex| {
        let values = [v.position, v.normal, v.colour];
        values.as_flattened().iter().all(|x| x.is_finite())
            && (glam::Vec3::from(v.normal).length() - 1.).abs() < 1e-3
    };
    if !sprigs.iter().flat_map(|s| &s.vertices).all(sound) {
        fault("has corners that are not finite, or normals that are not unit length".into());
    }
    let empty = sprigs.iter().filter(|s| s.vertices.is_empty()).count();
    if empty > 0 {
        fault(format!("{empty} models are empty"));
    }

    // Each copy moves with a joint that the plant has.
    let draw = mesh.indirect.as_ref().unwrap();
    let joints = flora_rig::read_joints(d, q, draw)?;
    let moved = |place: &Placement| {
        let joint = joints.get(place.joint as usize);
        joint.is_some_and(|joint| place.joint == 0 || joint.kind != 0)
    };
    let places = sprigs.iter().flat_map(|s| &s.placements);
    let loose: Vec<_> = places
        .filter(|place| !moved(place))
        .map(|place| place.joint)
        .collect();
    if !loose.is_empty() {
        let [count, joints] = [loose.len(), joints.len()];
        fault(format!(
            "{count} copies have no joint: {loose:?} of {joints}"
        ));
    }

    // The plant is about as large as with cards.
    let class_of = |v: &Vertex| v.padding[1] >> 24;
    let card_vertices = card_mesh.read_vertices(d, q).map_err(|e| e.to_string())?;
    let pictures = painter.readback(d, q, &cards.flora, None, true)?;
    let shown = visible_size(&card_vertices, &pictures);
    let sizes = if crate::flora_maps::shrub_heads(&recipe.flora.recipe).is_some() {
        // Whole heads of flowers have measured sizes and places of their own. They may reach
        // further than the flowers on cards, but the rest of the plant may not.
        for (now, before) in size.size().into_iter().zip(shown) {
            let change = (now - before).abs() / shown[1];
            if change > 0.25 {
                fault(format!(
                    "flowers change a size of {before:.3} m to {now:.3} m"
                ));
            }
        }
        let plain = |t: &&[Vertex; 3]| t[0].part != 2 || !matches!(class_of(&t[0]), 9 | 10 | 16);
        let without_flowers = |vertices: &[Vertex]| {
            let triangles = vertices.as_chunks::<3>().0.iter();
            triangles
                .filter(plain)
                .flatten()
                .copied()
                .collect::<Vec<_>>()
        };
        let mut grown = without_flowers(&wood);
        let leafy: Vec<_> = sprigs
            .iter()
            .map(|sprig| PlacedSprig {
                vertices: without_flowers(&sprig.vertices),
                placements: sprig.placements.clone(),
            })
            .collect();
        crate::sprigs::flatten(&leafy, &mut grown);
        let before = without_flowers(&card_vertices);
        [
            span(&grown),
            visible_size(&before, &pictures),
            span(&before),
        ]
    } else {
        [size.size(), shown, card_size.size()]
    };
    let [size, shown, card_size] = sizes;
    for i in 0..3 {
        let change = (size[i] - shown[i]).abs() / shown[1];
        if change > 0.08 {
            let whole = (size[i] - card_size[i]).abs() / card_size[1];
            let [now, before] = [size[i], shown[i]];
            fault(format!(
                "axis {i} changed by {change:.3}, or {whole:.3} with the clear edges of cards: \
                 {before:.3} m with cards, {now:.3} m now"
            ));
        }
    }

    // It has leaves, flowers, stalks, fruit and cones if the cards show them. Whole heads and
    // clusters only grow as sprigs, and may be fruit where the cards show flowers.
    let clusters = crate::flora_maps::harvest(&recipe.flora.recipe).is_some()
        || crate::flora_maps::shrub_heads(&recipe.flora.recipe).is_some();
    let modelled = clusters || crate::flora_maps::blooms(&recipe.flora.recipe);
    let has = |vertices: &[Vertex], classes: &[u32]| {
        let mut leaves = vertices.iter().filter(|v| v.part == 2);
        leaves.any(|v| classes.contains(&class_of(v)))
    };
    let leaves: &[u32] = &[7, 8, 11, 13, 14];
    let kinds: &[&[u32]] = if modelled {
        &[leaves, &[9, 16], &[17]]
    } else {
        &[leaves, &[9], &[16], &[17]]
    };
    for &classes in kinds {
        let placed = sprigs.iter().filter(|s| !s.placements.is_empty());
        let grown = has(&wood, classes) || placed.into_iter().any(|s| has(&s.vertices, classes));
        let shown = has(&card_vertices, classes) || (modelled && classes == [9, 16]);
        // With whole heads, forsythias flower before their leaves open.
        let bare = clusters && recipe.flora.recipe.species == "Golden Bell" && classes == leaves;
        if grown != (shown && !bare) {
            fault(format!(
                "class {classes:?}: {shown} with cards, {grown} with sprigs"
            ));
        }
    }

    // No transparency mask hides the parts of a leaf outside its painted outline, so
    // they must be small.
    if !sprigs.is_empty() && mesh.materials.cutoff != 0. {
        fault("still hides pixels with a transparency mask".into());
    }
    let maps = painter.readback(d, q, &recipe.flora, None, true)?;
    let side = maps.size as usize;
    let opaque = |x: usize, y: usize| maps.albedo[(y * side + x) * 4 + 3] > 127;
    let texel = |uv: glam::Vec2| {
        uv.to_array()
            .map(|x| ((x * side as f32) as usize).min(side - 1))
    };
    let mut covered = std::collections::BTreeMap::<u32, [f32; 2]>::new();
    let mut filled = vec![false; side * side];
    let mut tiles = [false; 4];
    for t in sprigs.iter().flat_map(|s| s.vertices.as_chunks::<3>().0) {
        if t[0].part != 2 {
            continue;
        }
        let [a, b, c] = t.map(|v| glam::Vec2::from(v.uv));
        let double = (b - a).perp_dot(c - a);
        let own = class_of(&t[0]);
        let class = covered.entry(own).or_default();
        for [x, y] in [[0.33, 0.33], [0.1, 0.1], [0.8, 0.1], [0.1, 0.8]] {
            let [x, y] = texel(a + (b - a) * x + (c - a) * y);
            class[1] += double.abs().max(1e-9);
            class[0] += double.abs().max(1e-9) * f32::from(opaque(x, y));
        }

        // Mark the texels that whole leaves show. A fan palm's leaf has a shape of its
        // own, and only takes its colours from the picture.
        let fan = recipe.flora.recipe.shape == "pleated";
        if fan || !matches!(own, 7 | 11 | 13) || double.abs() < 1e-12 {
            continue;
        }
        let middle = (a + b + c) / 3.;
        tiles[usize::from(middle.x > 0.5) + 2 * usize::from(middle.y > 0.5)] = true;
        let [low, high] = [texel(a.min(b).min(c)), texel(a.max(b).max(c))];
        for y in low[1]..=high[1] {
            for x in low[0]..=high[0] {
                let at = (glam::Vec2::new(x as f32, y as f32) + 0.5) / side as f32;
                let edges = [(a, b), (b, c), (c, a)];
                let within = |(p, r): (glam::Vec2, glam::Vec2)| {
                    (r - p).perp_dot(at - p) * double.signum() >= 0.
                };
                filled[y * side + x] |= edges.into_iter().all(within);
            }
        }
    }
    for (class, [inside, total]) in covered {
        report.inside.insert(class, inside / total);
        if inside / total < 0.95 {
            fault(format!("class {class}: {:.3} inside", inside / total));
        }
    }
    let half = side / 2;
    // `paint_leaves` in `flora_broadleaf.wesl` paints a white spot for clusters that is no leaf.
    let spot = if clusters { 5 * side / 128 } else { 0 };
    let painted = (0..side * side).filter(|i| {
        let [x, y] = [i % side, i / side];
        (x > spot || y > spot)
            && tiles[usize::from(x >= half) + 2 * usize::from(y >= half)]
            && opaque(x, y)
    });
    let (mut shown, mut all) = (0, 0);
    for i in painted {
        all += 1;
        shown += usize::from(filled[i]);
    }
    if all > 0 {
        let share = shown as f32 / all as f32;
        // Leaves divided into hundreds of tiny leaflets have plainer ones.
        let r = &recipe.flora.recipe;
        let donor = procgena_flora::leaf_donor(r);
        let own = &procgena_flora::profile(donor).unwrap()["foliage"]["pinnae"];
        let divided = r.pinnae.unwrap_or(own.as_f64().unwrap_or(0.)) > 0.;
        if share < if divided { 0.75 } else { 0.93 } {
            fault(format!("leaves fill {share:.3} of their outline"));
        }
        report.filled = Some(share);
    }
    Ok(report)
}

#[test]
#[ignore = "requires a GPU"]
fn sprigs_of_every_plant_follow_their_painted_pictures() {
    let (d, q) = device();
    let generator = Generator::new(&d);
    let painter = crate::flora_maps::Painter::default();
    let mut faults = vec![];
    for key in SPRIG_PLANTS {
        let report = check_sprigs(&d, &q, &generator, &painter, &full(key)).unwrap();
        eprintln!(
            "{key}: inside {:.3?}, filled {:.3?}",
            report.inside, report.filled
        );
        faults.extend(report.faults.iter().map(|fault| format!("{key}: {fault}")));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// Settings can give a plant leaves, flowers or branches that its own species lacks.
///
/// Set `PROCGENA_SPRIG_SETTINGS` to a file with a list of TreeGen recipes, such as
/// `[{"species": "English Oak", "leafSource": "Ginkgo"}]`, to print what is wrong with each of
/// those instead.
#[test]
#[ignore = "requires a GPU"]
fn sprigs_follow_settings_that_other_species_use() {
    use serde_json::json;
    let (d, q) = device();
    let generator = Generator::new(&d);
    let painter = crate::flora_maps::Painter::default();
    let mut faults = vec![];
    if let Some(path) = std::env::var_os("PROCGENA_SPRIG_SETTINGS") {
        let plants = std::fs::read_to_string(path).unwrap();
        let plants: Vec<serde_json::Value> = serde_json::from_str(&plants).unwrap();
        for plant in plants {
            let mut recipe = (*crate::test_library::flora("tg_english_oak_full")).clone();
            let options = procgena_flora::import_treegen(&plant.to_string());
            recipe.flora = options.unwrap_or_else(|e| panic!("{plant}: {e}")).options;
            match check_sprigs(&d, &q, &generator, &painter, &recipe) {
                Ok(r) => eprintln!("{plant}\t{:?}\t{}", r.triangles, r.faults.join("; ")),
                Err(error) => eprintln!("{plant}\tFAILED\t{error}"),
            }
        }
        return;
    }
    for (species, key, value) in [
        ("English Oak", "leafForm", json!("cordate")),
        ("Common Hazel", "leafForm", json!("bilobed")),
        ("English Oak", "pinnae", json!(4)),
        ("English Oak", "organ", json!("fruit")),
        ("English Oak", "organ", json!("flower")),
        ("English Oak", "organ", json!("cone")),
        ("Common Hazel", "leafForm", json!("lobed")),
        ("Common Hazel", "leafForm", json!("cordate")),
        ("Common Hazel", "basalNotch", json!(0.3)),
        ("Common Hazel", "splitTip", json!(0.46)),
        ("Quaking Aspen", "leafForm", json!("strap")),
        ("White Ash", "pinnae", json!(4)),
        ("Bigleaf Maple", "leafLobes", json!(7)),
        // Plants on their side.
        ("English Oak", "habit", json!("uprooted")),
        ("Scots Pine", "habit", json!("uprooted")),
        ("Coconut Palm", "habit", json!("uprooted")),
        // Leaves of other species, whole and divided.
        ("English Oak", "leafSource", json!("Ginkgo")),
        ("English Oak", "leafSource", json!("White Ash")),
        ("Salal", "leafSource", json!("English Oak")),
        ("Scots Pine", "leafSource", json!("European Beech")),
        ("English Oak", "splitTip", json!(0.46)),
        // Leaves in place of an authored card.
        ("English Oak", "leafCard", json!("maple")),
        ("English Oak", "leafCard", json!("black_locust")),
        ("English Oak", "leafCard", json!("fir")),
    ] {
        let name = format!("{species} with {key} {value}");
        let input = json!({"species": species, "detail": "sprigs", key: value});
        let options = procgena_flora::import_treegen(&input.to_string())
            .unwrap_or_else(|error| panic!("{name}: {error}"))
            .options;
        let mut recipe = (*crate::test_library::flora("tg_english_oak_full")).clone();
        recipe.flora = options;
        match check_sprigs(&d, &q, &generator, &painter, &recipe) {
            Ok(report) => faults.extend(report.faults.iter().map(|f| format!("{name}: {f}"))),
            Err(error) => faults.push(format!("{name}: {error}")),
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// Checks the sprigs of every tree and shrub in the library, which takes a while.
///
/// Set `PROCGENA_SPRIG_SPECIES` to check only the recipes whose key contains one of its
/// comma-separated words, and `PROCGENA_SPRIG_REPORT` to a file to write a line there for
/// each recipe. To share the work between processes, set `PROCGENA_SPRIG_SHARD` to a
/// number and a count, such as `0/4` for the first of four. `PROCGENA_SPRIG_HABIT` grows
/// every plant in another habit, such as `snow`.
#[test]
#[ignore = "requires a GPU and takes minutes"]
fn catalogue_sprigs_match_their_cards() {
    use std::io::Write;
    let (d, q) = device();
    let generator = Generator::new(&d);
    let painter = crate::flora_maps::Painter::default();
    let words = std::env::var("PROCGENA_SPRIG_SPECIES").unwrap_or_default();
    let words: Vec<_> = words.split(',').collect();
    let mut file =
        std::env::var_os("PROCGENA_SPRIG_REPORT").map(|path| std::fs::File::create(path).unwrap());

    let shard = std::env::var("PROCGENA_SPRIG_SHARD").unwrap_or("0/1".into());
    let (shard, shards) = shard.split_once('/').expect("a number and a count");
    let [shard, shards] = [shard, shards].map(|n| n.parse::<usize>().unwrap());

    let mut faults = vec![];
    let entries = crate::test_library::library().entries("flora");
    for entry in entries.into_iter().skip(shard).step_by(shards) {
        let key = &entry.key;
        let mut recipe = (*crate::test_library::flora(key)).clone();
        let info = procgena_flora::profile(&recipe.flora.recipe.species).unwrap();
        if !matches!(info["plantKind"].as_str(), Some("tree" | "shrub"))
            || !words.iter().any(|word| key.contains(word))
        {
            continue;
        }
        if let Ok(habit) = std::env::var("PROCGENA_SPRIG_HABIT") {
            recipe.flora.recipe.habit = habit;
        }
        recipe.flora.recipe.detail = "sprigs".into();
        recipe.flora.game_level = procgena_flora::GameLevel::Full;
        let shape = &recipe.flora.recipe.shape;
        let line = match check_sprigs(&d, &q, &generator, &painter, &recipe) {
            Ok(r) => {
                faults.extend(r.faults.iter().map(|fault| format!("{key}: {fault}")));
                format!(
                    "{key}\t{shape}\t{}\t{}\t{}\t{}\t{:.3?}\t{:.3}\t{}",
                    r.triangles[0],
                    r.triangles[1],
                    r.models,
                    r.placements,
                    r.inside,
                    r.filled.unwrap_or(1.),
                    r.faults.join("; ")
                )
            }
            Err(error) => {
                // A species that keeps its cards says so, and is not at fault.
                if procgena_flora::has_sprigs(&recipe.flora.recipe.species) {
                    faults.push(format!("{key}: {error}"));
                }
                format!("{key}\t{shape}\t\t\t\t\t\t\tREFUSED {error}")
            }
        };
        if let Some(file) = &mut file {
            writeln!(file, "{line}").unwrap();
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
