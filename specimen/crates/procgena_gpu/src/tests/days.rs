//! Plants on the days of the year.
use super::*;
use procgena_flora::{FloraRecipe, GameLevel, Season};
use std::sync::Arc;

/// Recipes of the plants with a calendar, by species. `PROCGENA_FLORA_SPECIES` picks some of
/// them: parts of names, separated by commas.
fn plants() -> Vec<(&'static str, Arc<FloraRecipe>)> {
    let words = std::env::var("PROCGENA_FLORA_SPECIES").unwrap_or_default();
    let words: Vec<_> = words.split(',').collect();
    procgena_flora::calendar_species()
        .filter(|species| words.iter().any(|word| species.contains(word)))
        .map(|species| {
            let key = &procgena_flora::profile(species).unwrap()["key"];
            (species, crate::test_library::flora(key.as_str().unwrap()))
        })
        .collect()
}

/// The recipe at full detail on `day`.
fn on_day(recipe: &FloraRecipe, day: Option<u32>) -> FloraRecipe {
    let mut recipe = recipe.clone();
    recipe.flora.game_level = GameLevel::Full;
    recipe.flora.recipe.day = day;
    recipe
}

type Parts = (Vec<Vertex>, Vec<PlacedSprig>);

fn parts(
    g: &Generator,
    d: &wgpu::Device,
    q: &wgpu::Queue,
    recipe: &FloraRecipe,
) -> Result<Parts, String> {
    let bark = Some(recipe.flora.bark_texture.as_str())
        .filter(|name| !name.is_empty())
        .map(|name| procgena_texture::TextureOptions::find(&asset_library(), name).unwrap());
    let mut encoder = d.create_command_encoder(&Default::default());
    let mesh = g.encode_flora(d, &mut encoder, &Specimen::of(recipe), bark.as_ref(), false)?;
    q.submit([encoder.finish()]);
    mesh.read_parts(d, q)
}

#[test]
#[ignore = "temporary"]
fn dump_days() {
    let (d, q) = device();
    let generator = Generator::new(&d);
    for (species, recipe) in plants() {
        for day in [20, 100, 150, 175, 200, 320] {
            let dated = on_day(&recipe, Some(day));
            let season: Season = dated.flora.on_its_day().recipe.season.unwrap();
            let (_, sprigs) = parts(&generator, &d, &q, &dated).unwrap();
            println!(
                "{species} {day}: leaves {} open {} fruit {} density {}",
                season.leaves,
                season.open_flowers(),
                season.ripe_fruit(),
                dated.flora.on_its_day().recipe.density
            );
            for (i, s) in sprigs.iter().enumerate() {
                let mut kinds = std::collections::BTreeMap::new();
                for v in &s.vertices {
                    let kind = flora_rig::binding(v).kind;
                    *kinds.entry(flora_rig::class_name(kind)).or_insert(0) += 1;
                }
                if !s.placements.is_empty() || !s.vertices.is_empty() {
                    println!("   model {i}: {} places, {kinds:?}", s.placements.len());
                }
            }
        }
    }
}

/// Every plant with a calendar draws something on every tenth day, and fits the buffers made
/// for it. A mesh or sprig model that doesn't fit is left empty.
#[test]
#[ignore = "requires a GPU, and takes several minutes"]
fn every_plant_grows_on_every_tenth_day() {
    let (d, q) = device();
    let generator = Generator::new(&d);
    let mut faults = vec![];
    for (species, recipe) in plants() {
        for day in (1..=365).step_by(10) {
            match parts(&generator, &d, &q, &on_day(&recipe, Some(day))) {
                Err(error) => faults.push(format!("{species}, day {day}: {error}")),
                Ok((vertices, sprigs)) => {
                    let lost = sprigs
                        .iter()
                        .any(|s| s.vertices.is_empty() && !s.placements.is_empty());
                    let points = vertices.iter().map(|v| v.position);
                    let places = sprigs.iter().flat_map(|s| &s.placements);
                    let finite = points
                        .chain(places.map(|p| p.position))
                        .flatten()
                        .all(f32::is_finite);
                    if lost || !finite {
                        faults.push(format!(
                            "{species}, day {day}: lost {lost}, finite {finite}"
                        ));
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// Trees and shrubs keep their wood all year, and show leaves, flowers and fruit on the days
/// that their calendars give.
#[test]
#[ignore = "requires a GPU"]
fn woody_plants_change_with_the_day() {
    let (d, q) = device();
    let generator = Generator::new(&d);
    let wood = |(vertices, _): &Parts| {
        let trunk = vertices
            .iter()
            .filter(|v| v.part != 2)
            .map(|v| v.position)
            .map(|p| p.map(|x| (1000. * x).round() as i32));
        trunk.collect::<std::collections::BTreeSet<_>>()
    };
    let shows = |(_, sprigs): &Parts, classes: &[&str]| {
        sprigs.iter().any(|s| {
            let kind = |v: &Vertex| flora_rig::class_name(flora_rig::binding(v).kind);
            !s.placements.is_empty() && s.vertices.iter().any(|v| classes.contains(&kind(v)))
        })
    };
    for (species, recipe) in plants() {
        let profile = procgena_flora::profile(species).unwrap();
        let shrub = profile["plantKind"] == "shrub";
        if !(shrub || profile["plantKind"] == "tree") || !recipe.flora.recipe.uses_sprigs() {
            continue;
        }
        let bare = parts(&generator, &d, &q, &on_day(&recipe, Some(20))).unwrap();
        for day in [100, 125, 150, 200, 250, 300, 340] {
            let dated = on_day(&recipe, Some(day));
            let grown = parts(&generator, &d, &q, &dated).unwrap();
            let again = parts(&generator, &d, &q, &dated).unwrap();
            assert_eq!(grown.0.len(), again.0.len(), "{species}, day {day}");
            // Leafy shoots bring their own twigs, which are not in the mesh of the tree.
            let [bare, grown_wood] = [wood(&bare), wood(&grown)];
            assert!(
                bare.is_subset(&grown_wood) || grown_wood.is_subset(&bare),
                "{species}: other branches on day {day}"
            );

            // Whether it should be in leaf, in flower or in fruit.
            let season: Season = dated.flora.on_its_day().recipe.season.unwrap();
            let leafy = shows(&grown, &["Blade", "Needle spray"]);
            if season.leaves > 0.3 {
                assert!(leafy, "{species} has no leaves on day {day}");
            }
            if season.leaves == 0. {
                assert!(!leafy, "{species} has leaves on day {day}");
            }
            let organs = shows(&grown, &["Flower", "Fruit"]);
            let due = season.showing();
            let has_any =
                shrub || season.clusters || procgena_flora::seasonal_organs(species).is_some();
            if has_any && season.open_flowers() + season.ripe_fruit() > 0. {
                assert!(organs, "{species} shows nothing on day {day}");
            }
            if !due {
                assert!(!organs, "{species} flowers on day {day}");
            }
        }
    }
}
