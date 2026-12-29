//! Large or clustered fruit that a tree bears on its shoots or old wood, such as jackfruit, figs
//! and rowan berries. `profiles.json` says which species have it, and [`FORMS`] how each form
//! is built.
use super::blooms::{barren, linear};
use procgena_flora::{Recipe, profile, seasonal_organs};
use serde_json::Value;

/// Models of a cluster that each tree has. They differ in their number of fruits, their sizes
/// and the way that they hang.
pub(crate) const VERSIONS: u32 = 6;

/// How the fruits of a cluster are arranged. The values match the constants in
/// `flora_sprig_harvest.wesl`, as those of [`Site`] and the order of [`FORMS`] do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Layout {
    /// One fruit at the end of a cord.
    Single = 0,
    /// Fruits that spread from the end of a cord.
    Fan = 1,
    /// Fruits that spread from the shoot itself.
    Sessile = 2,
    /// Along a hanging stalk, on short ones of their own.
    Bunch = 3,
    /// Small round fruits in a domed head.
    Corymb = 4,
    /// Small round fruits packed around a shoot.
    Axil = 5,
    /// Small round fruits along a hanging thread.
    String = 6,
    /// Figs on three stalks without leaves.
    Figs = 7,
    /// Bristly fruits in an upright head.
    Burr = 8,
}

/// Where the clusters grow.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Site {
    /// Shoots at the edge of the crown.
    Tip = 0,
    /// Shoots throughout the crown.
    Twig = 1,
    /// The heavy limbs.
    Bough = 2,
    /// The trunk and the heavy limbs.
    Trunk = 3,
}

/// How one form of cluster is built. Lengths are in fruits.
struct Form {
    name: &'static str,
    layout: Layout,
    /// Length of the cord that a cluster hangs by: the least, and how much it varies.
    drop: [f32; 2],
    cord: f32,
    /// How far apart the fruits of a fan spread.
    spread: f32,
    /// Distance between fruits down the cord or shoot.
    step: f32,
    /// Length of each fruit's own stalk, how much it varies, and its radius.
    stalk: [f32; 3],
    /// Length of a fruit, how much it varies, and its radius as a fraction of its length.
    fruit: [f32; 3],
    /// Rows and sides of a fruit's surface.
    grid: [u32; 2],
    /// Share of the species' usual number of fruits that every cluster has, and how much more
    /// it may have.
    group: [f32; 2],
    least: u32,
    /// Triangles of what each fruit has besides its surface and its stalk.
    extra: u32,
}

const NONE: Form = Form {
    name: "",
    layout: Layout::Single,
    drop: [0.; 2],
    cord: 0.,
    spread: 0.,
    step: 0.,
    stalk: [0.; 3],
    fruit: [0.85, 0.25, 0.5],
    grid: [8, 12],
    group: [0.7, 0.6],
    least: 1,
    extra: 0,
};

/// Every form, in the order of the constants in `flora_sprig_harvest.wesl`. ProcThreeTree
/// 2.31.0 src/plants/tree-fruit.js and src/plants/countries/new-zealand/forest-models.js.
#[rustfmt::skip]
const FORMS: [Form; 25] = [
    Form { name: "knobbly", drop: [0.18, 0.3], cord: 0.028, fruit: [0.72, 0.36, 0.29], grid: [16, 22], ..NONE },
    Form { name: "spiny", drop: [0.75, 0.], cord: 0.032, fruit: [0.82, 0.25, 0.4], grid: [13, 20], ..NONE },
    Form { name: "soursop", drop: [0.34, 0.], cord: 0.045, fruit: [0.78, 0.34, 0.4], grid: [15, 18], extra: 60 * 2, ..NONE },
    Form { name: "scaled", drop: [0.42, 0.], cord: 0.045, fruit: [0.85, 0.25, 0.52], grid: [10, 14], ..NONE },
    Form { name: "round", drop: [0.4, 0.], cord: 0.05, extra: 2 * 2 * 5, ..NONE },
    Form { name: "egg", drop: [0.12, 0.], cord: 0.03, fruit: [0.85, 0.25, 0.36], grid: [9, 12], ..NONE },
    Form { name: "pod", drop: [0.42, 0.], cord: 0.035, fruit: [0.85, 0.25, 0.29], grid: [10, 12], ..NONE },
    Form { name: "cashew", drop: [0.9, 0.], cord: 0.035, fruit: [0.85, 0.3, 0.36], grid: [8, 11], extra: 2 * 6 * 7, ..NONE },
    Form { name: "sausage", drop: [2.2, 3.], cord: 0.022, fruit: [0.75, 0.4, 0.125], grid: [10, 12], ..NONE },
    Form { name: "bell", layout: Layout::Fan, drop: [0.5, 0.], cord: 0.035, spread: 0.75, stalk: [0.32, 0., 0.02], fruit: [0.8, 0.3, 0.46], grid: [8, 10], extra: 2 * 2 * 5, ..NONE },
    Form { name: "star", layout: Layout::Fan, drop: [0.35, 0.], cord: 0.02, spread: 0.5, fruit: [0.85, 0.25, 0.31], grid: [7, 10], group: [0.2, 0.8], ..NONE },
    Form { name: "hairy", layout: Layout::Fan, drop: [0.9, 0.], cord: 0.05, spread: 1., step: 0.2, stalk: [0.4, 0., 0.025], fruit: [0.92, 0., 0.45], grid: [5, 7], extra: 22 * 2, ..NONE },
    Form { name: "bunch", layout: Layout::Bunch, cord: 0.06, spread: 1.3, stalk: [0.75, 0.5, 0.03], fruit: [1., 0., 0.5], grid: [5, 7], ..NONE },
    Form { name: "corymb", layout: Layout::Corymb, cord: 0.09, stalk: [0., 0., 0.06], fruit: [1.08, 0., 0.5], grid: [4, 6], group: [0.7, 0.5], ..NONE },
    Form { name: "axil", layout: Layout::Axil, stalk: [0., 0., 0.07], fruit: [1.04, 0., 0.5], grid: [4, 6], group: [0.6, 0.7], ..NONE },
    Form { name: "stalked", layout: Layout::Sessile, spread: 0.7, stalk: [3.4, 1.6, 0.07], fruit: [1.1, 0., 0.5], grid: [5, 7], ..NONE },
    Form { name: "string", layout: Layout::String, cord: 0.08, fruit: [1., 0., 0.5], grid: [4, 5], group: [0.7, 0.5], ..NONE },
    Form { name: "figs", layout: Layout::Figs, drop: [3.2, 0.], cord: 0.17, stalk: [0., 0., 0.1], fruit: [1., 0., 0.52], grid: [5, 7], least: 3, ..NONE },
    Form { name: "wings", layout: Layout::Sessile, spread: 2.1, step: 0.12, stalk: [0.3, 0., 0.022], fruit: [0.8, 0.35, 0.36], grid: [7, 2], group: [0.6, 0.8], extra: 2 * 3 * 3, ..NONE },
    Form { name: "fourwing", layout: Layout::Sessile, spread: 0.85, step: 0.18, stalk: [0.32, 0., 0.022], fruit: [0.85, 0.3, 0.43], grid: [6, 8], ..NONE },
    Form { name: "balloon", layout: Layout::Fan, drop: [0.45, 0.], cord: 0.035, spread: 0.6, stalk: [0.3, 0., 0.025], fruit: [0.85, 0.3, 0.46], grid: [8, 12], group: [0.34, 0.66], ..NONE },
    Form { name: "disc", layout: Layout::Fan, drop: [0.4, 0.], cord: 0.025, spread: 0.75, fruit: [0.85, 0.25, 0.5], grid: [7, 2], group: [0.34, 0.66], extra: 2 * 4 * 12, ..NONE },
    Form { name: "bean", layout: Layout::Fan, drop: [0.2, 0.], cord: 0.02, spread: 0.42, fruit: [0.7, 0.45, 0.075], grid: [9, 6], group: [0.6, 0.8], ..NONE },
    Form { name: "aril", layout: Layout::Fan, drop: [0.8, 0.], cord: 0.07, spread: 1.5, step: 0.35, stalk: [0.7, 0.3, 0.05], fruit: [0.8, 0., 0.54], grid: [4, 7], group: [0.6, 0.7], least: 2, extra: 2 * (3 * 6 + 3 * 6) },
    Form { name: "burr", layout: Layout::Burr, drop: [0.5, 0.], cord: 0.07, stalk: [0., 0., 0.045], fruit: [0.6, 0., 0.5], grid: [5, 7], least: 3, extra: 46 * 2, ..NONE },
];

/// The clusters of fruit that a recipe's tree bears.
pub(crate) struct Harvest {
    spec: &'static Value,
    form: &'static Form,
    // Which form it is, in the order that the shader numbers them.
    number: u32,
    // Height of the tree as a share of the species' own, up to 1.
    grown: f64,
    // Space in metres that the leaves at the end of a shoot take up.
    tuft: f64,
    // How far the fruit has grown on the tree's day, from 0 to 1.
    ripe: f64,
    // The colour of clusters whose description has none.
    season_colour: Option<String>,
}

/// The clusters of fruit of the recipe's tree, or `None` if it bears none.
///
/// Trees drawn with leaf cards never do. Nor do young, bare and pollarded trees, or those
/// whose recipe asks for other flowers or fruit than the species' own. A tree with a season
/// bears fruit in the weeks that it has any, and some bear small flowers in clusters too.
pub(crate) fn harvest(r: &Recipe) -> Option<Harvest> {
    let profile = profile(&r.species)?;
    let mut spec = &profile["fruit"];
    let mut density = r.density;
    let mut ripe = 1.;
    let mut season_colour = None;
    if let Some(season) = &r.season {
        let organs = seasonal_organs(&r.species);
        let clusters = organs.and_then(|organs| organs.clusters.as_ref());
        density = season.full_density;
        if let Some(clusters) = clusters.filter(|_| season.open_flowers() > 0.) {
            spec = clusters;
            ripe = season.open_flowers();
            season_colour = Some(season.flower_colour.clone());
        } else if season.ripe_fruit() > 0. {
            spec = organs.and_then(|o| o.fruit.as_ref()).unwrap_or(spec);
            ripe = season.ripe_fruit();
            season_colour = Some(season.fruit_colour.as_ref().unwrap_or(&r.tips).clone());
        } else {
            return None;
        }
    }
    let bare = barren(r) || matches!(r.habit.as_str(), "sapling" | "pollarded");
    if !spec.is_object() || !r.uses_sprigs() || r.organ != "native" || bare || density <= 0.05 {
        return None;
    }

    let name = spec["form"].as_str()?;
    let (number, form) = FORMS
        .iter()
        .enumerate()
        .find(|(_, form)| form.name == name)?;
    let own = profile["settings"]["height"].as_f64().unwrap_or(r.height);
    Some(Harvest {
        spec,
        form,
        number: number as u32,
        grown: (r.height / own).clamp(0.3, 1.),
        tuft: 0.1 * r.height * r.leaf_size,
        ripe,
        season_colour,
    })
}

impl Harvest {
    fn site(&self) -> Site {
        match self.spec["site"].as_str() {
            Some("twig") => Site::Twig,
            Some("bough") => Site::Bough,
            Some("trunk") => Site::Trunk,
            _ => Site::Tip,
        }
    }

    // The species' usual number of fruits in a cluster.
    fn group(&self) -> f32 {
        self.spec["group"].as_f64().unwrap_or(1.) as f32
    }

    // The least and most fruits in a cluster.
    fn fruits(&self) -> [u32; 2] {
        if self.form.layout == Layout::Single {
            return [1; 2];
        }
        let [least, more] = self.form.group;
        [least, least + more]
            .map(|share| ((self.group() * share).round() as u32).max(self.form.least))
    }

    /// The most clusters on the tree.
    pub fn clusters(&self) -> u64 {
        self.spec["count"].as_u64().unwrap_or(0)
    }

    /// The most triangles in one cluster.
    pub fn triangles(&self) -> u64 {
        let Form { grid, extra, .. } = self.form;
        let surface = 2 * grid[0] * grid[1] + extra;
        let stalk = 2 * 3;
        // The cord has 5 sides and up to 3 pieces, and starts from the shoot with another. Figs
        // have three more stalks of 4 sides.
        let cords = 2 * (3 * 5 + 3 + 3 * 4);
        u64::from(cords + self.fruits()[1] * (surface + stalk))
    }

    /// The settings that the fruit shaders read: `Harvest` in `flora_sprig_harvest.wesl`.
    pub fn words(&self) -> Vec<u32> {
        let form = self.form;
        let raw = self.spec["size"].as_f64().unwrap_or(0.1);
        // Fruit is a little larger than life, like the leaves beside it.
        let larger = match raw {
            ..0.03 => 1.6,
            ..0.15 => 1.4,
            _ => 1.2,
        };
        let slim = form.name == "bean" && raw > 0.4;
        let ratio = if slim { 0.026 } else { form.fruit[2] };
        let [least, most] = self.fruits();
        let tuft = if self.site() == Site::Tip {
            self.tuft
        } else {
            0.
        };

        let mut words = vec![
            self.number,
            form.layout as u32,
            self.site() as u32,
            self.clusters() as u32,
            least,
            most,
            form.grid[0],
            form.grid[1],
        ];
        words.extend(
            [
                (raw * larger * self.grown * (0.55 + 0.45 * self.ripe)) as f32,
                tuft as f32,
                form.cord,
                form.spread,
                form.drop[0],
                form.drop[1],
                form.step,
                if slim { 0. } else { 1. },
                form.stalk[0],
                form.stalk[1],
                form.stalk[2],
                0.,
                form.fruit[0],
                form.fruit[1],
                ratio,
                0.,
            ]
            .map(f32::to_bits),
        );
        // Without a second colour, the skin is darker in places.
        let own = self.spec["colour"].as_str();
        let colour = own
            .or(self.season_colour.as_deref())
            .map_or([0.25; 3], linear);
        let second = self.spec["second"]
            .as_str()
            .map_or(colour.map(|v| 0.6 * v), linear);
        for [r, g, b] in [colour, second] {
            words.extend([r, g, b, 1.].map(f32::to_bits));
        }
        words
    }
}
