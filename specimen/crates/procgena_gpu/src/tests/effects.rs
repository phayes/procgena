//! Whether `procgena_flora::has_effect` is right about every growth setting of every tree and
//! shrub.
use super::*;
use flora_rig::{Joint, read_joints};
use procgena_flora::{FloraRecipe, GameLevel, Recipe, has_effect, is_integer, profile};
use serde_json::{Value, json};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

/// The growth settings, each with the other settings that it needs to do anything to a plant of
/// this height.
fn growth_settings(height: f64) -> Vec<(&'static str, Value)> {
    let several = json!({"stems": 3});
    // Through the trunk, or high enough for branches below the cut.
    let low_cut = json!({"cutHeight": 0.1 * height});
    let cut = json!({"cutHeight": 0.9 * height});
    vec![
        ("height", json!({})),
        ("radius", json!({})),
        ("bend", json!({})),
        ("lean", json!({})),
        ("stems", json!({})),
        ("stemForm", several.clone()),
        ("stemSpacing", several.clone()),
        ("stemAngle", several),
        ("branches", json!({})),
        ("forks", json!({})),
        ("shoots", json!({})),
        ("start", json!({})),
        ("spread", json!({})),
        ("lift", json!({})),
        ("twist", json!({})),
        ("irregularity", json!({})),
        ("tipRadius", json!({})),
        ("crook", json!({})),
        ("crownDome", json!({})),
        ("droop", json!({})),
        ("trunkNoise", json!({})),
        ("trunkNoiseScale", json!({"trunkNoise": 1.0})),
        ("trunkSmooth", json!({"trunkNoise": 1.0})),
        ("flare", json!({})),
        ("surfaceRoots", json!({})),
        ("coastalExposure", json!({})),
        ("windAngle", json!({"coastalExposure": 0.8})),
        ("cutHeight", json!({})),
        ("cutAngle", low_cut),
        ("cutBranches", cut.clone()),
        ("regrowthYears", cut),
        ("vigour", json!({})),
    ]
}

/// A recipe with some of its settings changed, or `None` if it is not a valid one.
fn changed(recipe: &FloraRecipe, changes: &Value) -> Option<FloraRecipe> {
    let mut settings = serde_json::to_value(&recipe.flora.recipe).unwrap();
    for (key, value) in changes.as_object().unwrap() {
        settings[key] = value.clone();
    }
    let mut next = recipe.clone();
    next.flora.recipe = serde_json::from_value(settings).unwrap();
    next.flora.validate().ok().map(|()| next)
}

/// Other values for a setting, from all over its range.
fn other_values(info: &Value, recipe: &Recipe, key: &str) -> Vec<Value> {
    let current = &serde_json::to_value(recipe).unwrap()[key];
    let values = if let Some(choices) = info["choices"][key].as_array() {
        choices.clone()
    } else if let Some(choices) = procgena_flora::choices(key) {
        choices.to_vec()
    } else {
        let bounds = &info["bounds"][key];
        let (low, high) = (bounds[0].as_f64().unwrap(), bounds[1].as_f64().unwrap());
        if is_integer(key) {
            // Counts near the current one, as plants with far more branches take long to grow.
            let now = current.as_f64().unwrap();
            let counts = [now - 1., now + 2., low + 1., 1.5 * now];
            counts
                .map(|n| json!(n.clamp(low, high).round() as i64))
                .to_vec()
        } else if key == "cutHeight" {
            vec![json!(0.3 * recipe.height), json!(0.6 * recipe.height)]
        } else {
            let shares = [0.3, 0.1, 0.6, 0., 1.];
            shares
                .map(|share| json!(low + share * (high - low)))
                .to_vec()
        }
    };
    values
        .into_iter()
        .filter(|value| value != current)
        .collect()
}

struct Grower {
    d: wgpu::Device,
    q: wgpu::Queue,
    g: Generator,
}

/// A grown plant: its joints, and what else shows, in any order.
struct Grown {
    mesh: GpuMesh,
    joints: Vec<Joint>,
}

impl Grower {
    fn grow(&self, recipe: &FloraRecipe) -> Option<Grown> {
        let mut encoder = self.d.create_command_encoder(&Default::default());
        let plant = Specimen::of(recipe);
        let mesh = self
            .g
            .encode_flora(&self.d, &mut encoder, &plant, None, false)
            .ok()?;
        self.q.submit([encoder.finish()]);
        let joints = read_joints(&self.d, &self.q, mesh.indirect.as_ref().unwrap()).unwrap();
        Some(Grown { mesh, joints })
    }

    fn surface(&self, plant: &Grown) -> u64 {
        let hash = |bytes: &[u8]| {
            let mut hasher = DefaultHasher::new();
            bytes.hash(&mut hasher);
            hasher.finish()
        };
        let (vertices, sprigs) = plant.mesh.read_parts(&self.d, &self.q).unwrap();
        let mut sum = 0_u64;
        for v in vertices
            .iter()
            .chain(sprigs.iter().flat_map(|sprig| &sprig.vertices))
        {
            sum = sum.wrapping_add(hash(bytemuck::bytes_of(v)));
        }
        for place in sprigs.iter().flat_map(|sprig| &sprig.placements) {
            sum = sum.wrapping_add(hash(format!("{place:?}").as_bytes()));
        }
        sum
    }

    fn differ(&self, a: &Grown, b: &Grown) -> bool {
        let bytes = |plant: &Grown| bytemuck::cast_slice::<_, u8>(&plant.joints).to_vec();
        bytes(a) != bytes(b) || self.surface(a) != self.surface(b)
    }
}

/// Whether another value of a setting changes `plain`, which is the plant of `before`.
fn works(grower: &Grower, before: &FloraRecipe, plain: &Grown, key: &str) -> bool {
    let info = profile(&before.flora.recipe.species).unwrap();
    let values = other_values(info, &before.flora.recipe, key);
    values.iter().any(|value| {
        let after = changed(before, &json!({key: value}));
        let after = after.and_then(|after| grower.grow(&after));
        after.is_some_and(|after| grower.differ(plain, &after))
    })
}

/// The first built-in recipe of every species of these kinds, such as `tree`.
pub(super) fn species_of(kinds: &[&str]) -> Vec<Arc<FloraRecipe>> {
    let library = crate::test_library::library();
    let mut seen = std::collections::HashSet::new();
    let mut species = vec![];
    for entry in library.entries("flora") {
        let recipe = crate::test_library::flora(&entry.key);
        let info = profile(&recipe.flora.recipe.species).unwrap();
        let wanted = kinds.iter().any(|&kind| info["plantKind"] == kind);
        if wanted && seen.insert(recipe.flora.recipe.species.clone()) {
            species.push(recipe);
        }
    }
    species
}

/// Checks one of `parts` equal shares of the species.
fn check(part: usize, parts: usize) {
    let (d, q) = device();
    let g = Generator::new(&d);
    let grower = Grower { d, q, g };
    let species = species_of(&["tree", "shrub"]);

    let mut wrong = vec![];
    for recipe in species.iter().skip(part).step_by(parts) {
        let name = &recipe.flora.recipe.species;
        let info = profile(name).unwrap();
        // The unchanged plant, at each level and with each set of other settings.
        let mut plants = std::collections::HashMap::new();
        for (key, needs) in growth_settings(recipe.flora.recipe.height) {
            if info["settings"].get(key).is_none() {
                continue;
            }
            // A setting that is hidden must also do nothing with more branches or stems, or show
            // with those.
            let branches = recipe.flora.recipe.branches;
            let more = [
                json!({}),
                json!({"branches": branches + 3}),
                json!({"stems": 3}),
            ];
            for (case, more) in more.iter().enumerate() {
                // Leave out what the species has no setting for.
                let mut needs = needs.clone();
                let settings = needs.as_object_mut().unwrap();
                settings.extend(more.as_object().unwrap().clone());
                settings.retain(|other, _| other != key && info["settings"].get(other).is_some());
                let Some(before) = changed(recipe, &needs) else {
                    continue;
                };
                let shown = has_effect(&before.flora.recipe, key);
                // The simpler plants of a low level are quick to grow, and nearly always tell.
                // Only droop needs the plant's own level, since the leaves of each level differ.
                let own = [recipe.flora.game_level];
                let levels = match key {
                    "droop" => &own[..],
                    _ if case > 0 && !shown => &[GameLevel::Mobile],
                    _ => &[GameLevel::Mobile, GameLevel::Full],
                };
                let works = levels.iter().any(|&level| {
                    let mut before = before.clone();
                    before.flora.game_level = level;
                    let plain = plants
                        .entry(format!("{level:?} {needs}"))
                        .or_insert_with(|| grower.grow(&before).unwrap());
                    works(&grower, &before, plain, key)
                });
                if shown != works {
                    let is = if shown {
                        "shown, but does nothing"
                    } else {
                        "hidden, but works"
                    };
                    wrong.push(format!("{name}\t{key}\t{is}\t{needs}"));
                }
                if case == 0 && shown {
                    break;
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
#[ignore = "requires a GPU"]
fn droop_shows_on_a_golden_bell_with_leaf_cards_and_never_on_kerda() {
    let (d, q) = device();
    let g = Generator::new(&d);
    let grower = Grower { d, q, g };
    for key in ["tg_golden_bell", "tg_kerda"] {
        let modelled = crate::test_library::flora(key);
        for (detail, day) in [("sprigs", 180), ("balanced", 180), ("balanced", 90)] {
            let recipe = changed(&modelled, &json!({"detail": detail, "day": day}));
            let recipe = recipe.unwrap_or_else(|| panic!("{key} has no {detail}"));
            let plain = grower.grow(&recipe).unwrap();
            let droops = works(&grower, &recipe, &plain, "droop");
            let shown = has_effect(&recipe.flora.recipe, "droop");
            assert_eq!(shown, droops, "{key}, {detail}, day {day}");
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn arm_settings_show_on_a_mountain_cabbage_tree_that_has_arms() {
    let (d, q) = device();
    let g = Generator::new(&d);
    let grower = Grower { d, q, g };
    let tree = crate::test_library::flora("tg_mountain_cabbage_tree");
    let mut wrong = vec![];
    // Some growth forms have more branches than the recipe asks for, and others break them.
    for habit in procgena_flora::choices("habit").unwrap() {
        for (branches, stems) in [(1, 1), (3, 1), (3, 3), (5, 5)] {
            let settings = json!({"habit": habit, "branches": branches, "stems": stems});
            let recipe = changed(&tree, &settings).unwrap();
            let plain = grower.grow(&recipe).unwrap();
            for key in ["spread", "lift"] {
                let shown = has_effect(&recipe.flora.recipe, key);
                let works = works(&grower, &recipe, &plain, key);
                // The seed decides which limbs these two break, if any.
                let maybe = key == "spread" && (habit == "lightning" || habit == "storm");
                if shown != works && !(maybe && shown) {
                    wrong.push(format!("{settings}: {key}, shown: {shown}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Checks one of `parts` equal shares of trees with every kind of crown.
fn check_hidden(part: usize, parts: usize) {
    let trees = [
        "tg_american_beech",
        "tg_river_red_gum",
        "tg_serviceberry",
        "tg_coconut_palm",
        "tg_moriche_palm",
        "tg_mamaku",
        "tg_silver_tree_fern",
        "tg_travellers_tree",
        "tg_joshua_tree",
        "tg_mountain_cabbage_tree",
        "tg_dragons_blood_tree",
        "tg_forest_cabbage_tree",
        "tg_quiver_tree",
        "tg_norfolk_island_pine",
        "tg_monterey_cypress",
        "tg_toothed_lancewood",
        "tg_mountain_neinei",
        "tg_kanuka",
    ];
    let (d, q) = device();
    let g = Generator::new(&d);
    let grower = Grower { d, q, g };
    let mut wrong = vec![];
    for key in trees.into_iter().skip(part).step_by(parts) {
        let tree = crate::test_library::flora(key);
        for habit in procgena_flora::choices("habit").unwrap() {
            // These can't be pollarded yet: the first may hang the graphics card. See
            // https://github.com/phayes/procgena/issues/63.
            let drawn = ["tg_kanuka", "tg_mountain_neinei", "tg_toothed_lancewood"];
            if habit == "pollarded" && drawn.contains(&key) {
                continue;
            }
            let mut plants = std::collections::HashMap::new();
            for (setting, mut needs) in growth_settings(tree.flora.recipe.height) {
                let info = profile(&tree.flora.recipe.species).unwrap();
                let has = |other: &str| info["settings"].get(other).is_some();
                let settings = needs.as_object_mut().unwrap();
                settings.retain(|other, _| has(other));
                settings.insert("habit".into(), habit.clone());
                let Some(mut before) = has(setting).then(|| changed(&tree, &needs)).flatten()
                else {
                    continue;
                };
                before.flora.game_level = GameLevel::Mobile;
                if has_effect(&before.flora.recipe, setting) {
                    continue;
                }
                let plain = plants
                    .entry(needs.to_string())
                    .or_insert_with(|| grower.grow(&before).unwrap());
                if works(&grower, &before, plain, setting) {
                    wrong.push(format!("{key}\t{setting}\t{needs}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
#[ignore = "requires a GPU"]
fn hidden_growth_settings_do_nothing_in_any_growth_form_1() {
    check_hidden(0, 2);
}

#[test]
#[ignore = "requires a GPU"]
fn hidden_growth_settings_do_nothing_in_any_growth_form_2() {
    check_hidden(1, 2);
}

#[test]
#[ignore = "requires a GPU"]
fn growth_settings_that_show_do_something_1() {
    check(0, 4);
}

#[test]
#[ignore = "requires a GPU"]
fn growth_settings_that_show_do_something_2() {
    check(1, 4);
}

#[test]
#[ignore = "requires a GPU"]
fn growth_settings_that_show_do_something_3() {
    check(2, 4);
}

#[test]
#[ignore = "requires a GPU"]
fn growth_settings_that_show_do_something_4() {
    check(3, 4);
}
