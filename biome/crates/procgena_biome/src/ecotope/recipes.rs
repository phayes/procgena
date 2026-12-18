//! Ready-made Ecotopes, each an embedded `.ecotope.yml` file in the assets
//! folder's `recipes/ecotope`.

use std::borrow::Cow;

use super::Ecotope;

/// A reusable set of keyed placement layers and asset entries.
///
/// An entry that names a recipe, such as `stone: boulder`, can only be
/// read through a library: read files with
/// [`Library::read`](procgena_core::library::Library::read) or
/// [`Library::resolve`](procgena_core::library::Library::resolve).
/// [`from_yaml`](Self::from_yaml) reads only files whose entries give
/// their settings in full, and refuses a recipe reference.
#[derive(Debug, Clone, PartialEq)]
pub struct EcotopeRecipe {
    /// The recipe's key, such as `"pine_forest_floor"`, or a loaded file's
    /// name.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"Pine forest floor"`.
    pub name: Cow<'static, str>,
    /// What the Ecotope looks like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under, such as `"Forest"`, or `"File"` for a
    /// loaded file.
    pub group: Cow<'static, str>,
    /// The Ecotope itself.
    pub ecotope: Ecotope,
}

/// The Ecotope of an embedded recipe file, which names no `base`, with the
/// recipes its entries name looked up among the built-in recipes.
///
/// # Panics
///
/// Panics if the file can't be read; a test checks every embedded file.
fn embedded(key: &str, text: &str) -> Ecotope {
    crate::library::builtin()
        .read::<EcotopeRecipe>(key, text)
        .unwrap_or_else(|error| {
            panic!("built-in recipe {key} is not a valid Ecotope file: {error}")
        })
        .ecotope
}

impl EcotopeRecipe {
    /// Write a standalone file if a simple diff would restore deleted keys.
    pub fn to_file(&self, base: Option<&Self>) -> String {
        use procgena_core::recipe::{diff, merge, to_value};
        let base = base.filter(|b| {
            let mut original = to_value(&b.ecotope);
            let edited = to_value(&self.ecotope);
            if let Some(change) = diff(&original, &edited) {
                merge(&mut original, change);
            }
            original == edited
        });
        self.to_yaml(base)
    }
}

/// Reads the embedded file of a built-in recipe in the assets folder.
macro_rules! ecotope_file {
    ($key:ident) => {
        embedded(
            stringify!($key),
            include_str!(concat!(
                "../../../../../assets/recipes/ecotope/",
                stringify!($key),
                ".ecotope.yml"
            )),
        )
    };
}

procgena_core::catalogue! {
    EcotopeRecipe {
        ecotope: Ecotope,
        references: super::file::REFERENCES,
        check: |ecotope| ecotope.validate().map_err(|error| error.to_string()),
    }
    "Forest" {
        tg_coastal_forest {
            name: "Coastal Forest",
            description: "Douglas firs above salal and sword ferns, with a floor of native moss and litter.",
        } => ecotope_file!(tg_coastal_forest);
        pine_forest_floor {
            name: "Pine forest floor",
            description: "Pines of three sizes over boulders, mossy fallen logs, porcini, a few \
                fly agarics and an undergrowth of moss, ferns and leaf litter.",
        } => ecotope_file!(pine_forest_floor);
        oak_maple_forest {
            name: "Oak and maple forest",
            description: "A mature deciduous forest of oaks and big-leaf maples with the odd \
                cedar, over bushes, ferns and shrubs, mossy boulders, fallen logs, old stumps and \
                clusters of mushrooms.",
        } => ecotope_file!(oak_maple_forest);
        after_rain {
            name: "After rain",
            description: "A damp clearing of fallen logs with fly agarics, fern beds and moss beneath scattered maples.",
        } => ecotope_file!(after_rain);
    }
    "Meadow" {
        sunbreak_meadow {
            name: "Sunbreak meadow",
            description: "Open grass, drifts of poppies and cornflowers, and a few small pines sheltering beside worn stones.",
        } => ecotope_file!(sunbreak_meadow);
    }
    "Woodland" {
        tg_oak_woodland {
            name: "TreeGen Oak Woodland",
            description: "English oaks on the same sites as the medium oaks in Oak Woodland.",
        } => ecotope_file!(tg_oak_woodland);
        aspen_stand { name: "Aspen Stand", description: "Aspens of three sizes, the young ones in dense clumps.", } => ecotope_file!(aspen_stand);
        mixed_deciduous { name: "Mixed Deciduous", description: "Big-leaf maple, ash, aspen and oak, each in loose stands.", } => ecotope_file!(mixed_deciduous);
        oak_woodland { name: "Oak Woodland", description: "Medium oaks with a few large ones, small stands of ash and scattered bushes.", } => ecotope_file!(oak_woodland);
    }
    "Conifer" {
        cedar_grove { name: "Cedar Grove", description: "Cedars with a few pines and clumps of evergreen bushes.", } => ecotope_file!(cedar_grove);
        pine_stand { name: "Pine Stand", description: "Pines of three sizes, the young ones in dense clumps.", } => ecotope_file!(pine_stand);
    }
    "Cultivated" {
        orchard { name: "Orchard", description: "Apple trees spread evenly, standing straight and of similar size.", } => ecotope_file!(orchard);
    }
    "Seasonal" {
        spring_blossom { name: "Spring Blossom", description: "Flowering dogwoods with clumps of pussy willow in catkin.", } => ecotope_file!(spring_blossom);
        winter_copse { name: "Winter Copse", description: "Leafless winter thickets with a few pussy willows.", } => ecotope_file!(winter_copse);
    }
    "General" {
        meadow { name: "Meadow", description: "Fresh green, soft, mixed heights. The default for temperate worlds.", } => ecotope_file!(meadow);
        tall_prairie { name: "Tall prairie", description: "Deep green to straw tips, loose and flowing. For hiding in grass and dramatic wind.", } => ecotope_file!(tall_prairie);
        wheat { name: "Wheat", description: "Golden, dense, stiff stems with a sheen. Farmland.", } => ecotope_file!(wheat);
        dry_savanna { name: "Dry savanna", description: "Yellow-brown, sparse and stiff. Arid and late-summer biomes.", } => ecotope_file!(dry_savanna);
        lawn { name: "Lawn", description: "Uniform, short and dense. Gardens, towns, sports fields.", } => ecotope_file!(lawn);
        stylized { name: "Stylised", description: "Flat toon bands, wide blades and no specular, for non-photoreal art.", } => ecotope_file!(stylized);
    }
    "Seasons" {
        summer_tall { name: "Summer tall", description: "Tall green summer grass.", } => ecotope_file!(summer_tall);
        autumn_tall { name: "Autumn tall", description: "Tall brown autumn grass: the summer field gone dry, so stiffer and less translucent.", } => ecotope_file!(autumn_tall);
    }
    "Wild" {
        summer_wild { name: "Summer wild", description: "Summer grass gone wild: tufts and bare spots, blades that twist and droop, yellower patches, dry tips, seed heads, broad leaves and a few flowers.", } => ecotope_file!(summer_wild);
        autumn_wild { name: "Autumn wild", description: "Autumn grass gone wild: drier, more dead blades and beaten-down tufts, rusty patches, and seed heads and leaves gone brown.", } => ecotope_file!(autumn_wild);
        wildflower_meadow { name: "Wildflower meadow", description: "A short meadow full of flowers and clover.", } => ecotope_file!(wildflower_meadow);
    }
    "Forest" {
        forest_moss { name: "Forest moss", description: "A dense carpet of very short, wide moss, in dark patches.", } => ecotope_file!(forest_moss);
        forest_ferns { name: "Forest ferns", description: "Arching fern crowns above broad leaves and clover.\n\nSparse ferns leave space for the lower ground cover.", } => ecotope_file!(forest_ferns);
        forest_floor { name: "Forest floor", description: "The whole floor as one field: moss, clumps of ferns, fallen leaves, clover and broad leaves among them.", } => ecotope_file!(forest_floor);
        forest_bracken { name: "Forest bracken", description: "Bracken in its autumn colour: rusty fern fronds over fallen leaves.", } => ecotope_file!(forest_bracken);
    }
    "Understory" {
        salal { name: "Salal", description: "Salal thickets above moss.\n\nGlossy leaves form dense clumps among the ground cover.", } => ecotope_file!(salal);
        sapling { name: "Saplings", description: "Scattered young trees above moss.\n\nSparse sapling clumps leave the ground cover visible.", } => ecotope_file!(sapling);
        huckleberry { name: "Huckleberry", description: "Airy red huckleberry bushes above moss.\n\nLoose clumps add taller foliage without hiding all the ground cover.", } => ecotope_file!(huckleberry);
        oregon_grape { name: "Oregon grape", description: "Low Oregon grape patches above moss.\n\nGlossy, paired leaflets form broad clumps close to the ground.", } => ecotope_file!(oregon_grape);
        nettle { name: "Nettles", description: "Dense nettle beds above moss.\n\nStrong clustering leaves gaps between groups of upright stems.", } => ecotope_file!(nettle);
        mature_bracken { name: "Mature bracken", description: "Loose stands of head-high bracken above moss.\n\nBroad fronds provide a tall layer of forest ground cover.", } => ecotope_file!(mature_bracken);
        bramble { name: "Bramble", description: "Bramble thickets of arching canes above moss.\n\nCanes loop out from each crown and back into the ground, in tangled clumps.", } => ecotope_file!(bramble);
        forest_understory { name: "Forest understory", description: "Mixed forest shrubs and ferns above moss and fallen leaves.\n\nCombines all understory plants in clumps, with leaf litter between them.", } => ecotope_file!(forest_understory);
    }
    "Shrubs" {
        broom { name: "Broom", description: "Broom bushes scattered through meadow grass.\n\nClumps of tall green rods stand well above the grass.", } => ecotope_file!(broom);
    }
    "Biomes" {
        cotton_bog { name: "Cotton bog", description: "A Baltic raised bog: low sedge in tussocks over red and ochre sphagnum, white tufts of cotton grass, and dark pools where the ground shows through.", } => ecotope_file!(cotton_bog);
        reed_marsh { name: "Reed marsh", description: "Reeds taller than a person in dense clumps, with cattails among them and open water between the clumps.", } => ecotope_file!(reed_marsh);
        dune_marram { name: "Dune marram", description: "Coastal dune grass: blue-grey, rolled, waxy blades in separate clumps on open sand, like marram on the Curonian Spit.", } => ecotope_file!(dune_marram);
        rye_and_cornflowers { name: "Rye and cornflowers", description: "Ripening rye, green-gold with seed heads, with blue cornflowers and red poppies growing through it.", } => ecotope_file!(rye_and_cornflowers);
        pampas { name: "Pampas", description: "Pampas grass: every tuft a fountain of long arching leaves, with tall cream plumes standing out of it.", } => ecotope_file!(pampas);
        spinifex { name: "Spinifex", description: "Spinifex: stiff, needle-thin blades splayed out of round hummocks on bare red earth. Outback, desert and wasteland.", } => ecotope_file!(spinifex);
        elephant_grass { name: "Elephant grass", description: "Elephant grass: a wall of broad, arching blades twice as tall as a person, with sunlight glowing through it. Something to hide in.", } => ecotope_file!(elephant_grass);
        frosted_meadow { name: "Frosted meadow", description: "A meadow on a frosty morning: stiff, glinting, near-white blades growing out of snow, with straw stalks and frosted seed heads, and green where the frost has melted.", } => ecotope_file!(frosted_meadow);
        burnt_regrowth { name: "Burnt regrowth", description: "After a grass fire: charcoal stubble in grey ash, scorched stalks, and bright new shoots coming through in patches.", } => ecotope_file!(burnt_regrowth);
        lavender { name: "Lavender", description: "Lavender: grey-green bushes of stiff stems with long purple heads. A density mask with stripes plants it in rows.", } => ecotope_file!(lavender);
    }
    "Fantasy" {
        crystal_spires { name: "Crystal spires", description: "Clusters of glassy crystal shards that barely move in the wind: folded into sharp V-shaped facets, fully translucent and glossy.", } => ecotope_file!(crystal_spires);
        corkscrew_alien { name: "Corkscrew alien", description: "Wide violet-to-cyan ribbons, each twisted two full turns, with magenta seed pods among them. Flat two-band toon shading.", } => ecotope_file!(corkscrew_alien);
        kelp_bed { name: "Kelp bed", description: "A kelp bed: long, soft, translucent ribbons rising from holdfasts on the sand, some with a float, and seagrass between them. Give the level a slow wind with lively sway, and it moves like a current.", } => ecotope_file!(kelp_bed);
        blighted { name: "Blighted", description: "Corrupted land: bruised violet blades that twist and hang, sickly green patches, dead stalks, and pale bone-white seed heads.", } => ecotope_file!(blighted);
    }
    "Toon" {
        cel_field { name: "Cel field", description: "A cel-shaded field in the manner of open-world adventure games: wide, saturated blades gathered into chunky tufts, two bands of light, and red and white flowers in clumps.", } => ecotope_file!(cel_field);
        cozy_pastel { name: "Cosy pastel", description: "Short, soft, floppy mint grass with pastel flowers and four soft bands of light: cosy and casual games.", } => ecotope_file!(cozy_pastel);
    }
    "Woodland floor" {
        kindling { name: "Kindling", description: "Dry sticks scattered over the ground, lying along its slope.", } => ecotope_file!(kindling);
        twig_litter { name: "Twig litter", description: "A dense litter of small twigs over the ground.", } => ecotope_file!(twig_litter);
        fallen_logs { name: "Fallen logs", description: "A few wind-thrown logs lying far apart on gentle slopes.", } => ecotope_file!(fallen_logs);
        boulder_field { name: "Boulder field", description: "Boulders, river stones and pebbles in loose clusters, the smaller stones in smaller patches.", } => ecotope_file!(boulder_field);
    }
}
