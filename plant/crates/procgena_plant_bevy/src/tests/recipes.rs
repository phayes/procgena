//! The recipe tables in `docs/recipes.md`, checked against the constants.
//! They live here because a branched plant's height comes from the CPU
//! mirror of the shaders.

use std::fmt::Write as _;

use procgena_biome::EcotopeRecipe;

use crate::PlantParams;
use crate::compiled::is_cover;

/// The lines around the generated tables in `docs/recipes.md`.
const TABLE_START: &str =
    "<!-- recipe numbers: checked against the constants by a test, do not edit by hand -->";
const TABLE_END: &str = "<!-- end of recipe numbers -->";

/// How high `plant` reaches: a branched plant's highest point at rest, or an
/// unbranched plant's length, which also leaves room for its head.
fn top_of(plant: &PlantParams) -> f32 {
    if plant.levels[0].is_on() {
        crate::mirror::branched_top(plant)
    } else {
        plant.height.y
    }
}

/// Generates recipe size tables from the constants for `docs/recipes.md`.
/// This keeps the dimensions readers use to choose plants in sync with the code.
fn recipe_tables() -> String {
    let mut table = String::from(
        "| Cover recipe | Name | Plants | Tallest plant (m) | Plants per m² | Spacing (cm) |\n\
         | --- | --- | --- | --- | --- | --- |\n",
    );
    // In the order of the built-in catalogue, which the page follows.
    let covers = EcotopeRecipe::all()
        .filter(|recipe| is_cover(recipe))
        .map(|recipe| super::cover(&recipe.key));
    for recipe in covers {
        let field = &recipe.buffer;
        let tallest = field
            .plants
            .iter()
            .map(|entry| top_of(&entry.plant))
            .fold(0.0, f32::max);
        writeln!(
            table,
            "| `{}` | {} | {} | {tallest:.2} | {:.0} | {:.1} |",
            recipe.key,
            recipe.name,
            field.plants.len(),
            field.density(),
            field.spacing() * 100.0,
        )
        .expect("writing to a String cannot fail");
    }
    table.push_str(
        "\n| Plant recipe | Name | Plants per m² | Height (m) | Top (m) |\n\
         | --- | --- | --- | --- | --- |\n",
    );
    // In the library's order: by group, then by name.
    for recipe in super::plant_recipes() {
        let plant = &recipe.plant;
        writeln!(
            table,
            "| `{}` | {} | {} | {:.2}–{:.2} | {:.2} |",
            recipe.key,
            recipe.name,
            plant.density,
            plant.height.x,
            plant.height.y,
            top_of(plant),
        )
        .expect("writing to a String cannot fail");
    }
    table
}

#[test]
fn the_recipe_numbers_in_the_docs_match_the_constants() {
    // When a recipe changes, copy the table this test prints into the page.
    let path = format!("{}/../../docs/recipes.md", env!("CARGO_MANIFEST_DIR"));
    // The crates.io package leaves `docs/` out; there is nothing to check.
    let Ok(page) = std::fs::read_to_string(&path) else {
        return;
    };
    let start = page
        .find(TABLE_START)
        .expect("docs/recipes.md has the table's start line")
        + TABLE_START.len();
    let end = page
        .find(TABLE_END)
        .expect("docs/recipes.md has the table's end line");
    let written = page[start..end].trim();
    let table = recipe_tables();
    assert_eq!(
        written,
        table.trim(),
        "docs/recipes.md is out of date: replace its table with the one above"
    );
}
