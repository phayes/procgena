use crate::TextureOptions;
use procgena_core::library::{BUILTIN, Layer, Library, Reference};
use procgena_core::recipe::Recipe;
use std::borrow::Cow;
use std::sync::Arc;

/// Named surface recipe for the shared recipe library.
#[derive(Clone, Debug, PartialEq)]
pub struct TextureRecipe {
    pub key: Cow<'static, str>,
    pub name: Cow<'static, str>,
    pub description: Cow<'static, str>,
    pub group: Cow<'static, str>,
    pub texture: TextureOptions,
}

impl TextureRecipe {
    /// The built-in texture in `library` that stands for the published set
    /// `id` of a download manifest, such as `Bark001`, if there is one.
    #[must_use]
    pub fn for_source(library: &Library, id: &str) -> Option<Arc<Self>> {
        let entry = library.entries(Self::KIND).into_iter().find(|entry| {
            entry.layer == Layer::BuiltIn
                && procgena_core::texture::surface_source_id(&entry.key) == id
        })?;
        library
            .resolve(&Reference::qualified(BUILTIN, &entry.key))
            .ok()
    }
}

macro_rules! embedded {
    ($key:ident) => {
        procgena_core::recipe::read::<TextureRecipe>(
            stringify!($key),
            include_str!(concat!("../recipes/", stringify!($key), ".texture.yml")),
        )
        .expect("valid built-in texture")
        .texture
    };
}
procgena_core::catalogue! {
    TextureRecipe {texture:TextureOptions, check: |options| options.validate(),}
 "Soil" {
  dark_forest_loam {name:"Dark Forest Loam",description:"Dark forest soil with grit and scattered fragments of vegetation."} => embedded!(dark_forest_loam);
 }
 "Litter" {
  pine_needle_duff {name:"Pine Needle Duff",description:"Bent pine needles and pale chips over sandy forest duff."} => embedded!(pine_needle_duff);
  autumn_leaf_litter {name:"Autumn Leaf Litter",description:"Overlapping ochre, orange and tan leaves on brown duff."} => embedded!(autumn_leaf_litter);
  russet_leaf_litter {name:"Russet Leaf Litter",description:"A dense layer of weathered reddish brown leaves."} => embedded!(russet_leaf_litter);
  russet_leaf_pile {name:"Russet Leaf Pile",description:"A clump of dry reddish brown leaves matching the ground litter."} => embedded!(russet_leaf_litter);
  twiggy_leaf_litter {name:"Twiggy Leaf Litter",description:"Broken twigs and fine brown leaf fragments with traces of green."} => embedded!(twiggy_leaf_litter);
 }
 "Moss" {
  cushion_moss {name:"Cushion Moss",description:"Fine green tufts over shallow mounds."} => embedded!(cushion_moss);
  speckled_moss {name:"Speckled Moss",description:"Bright specks of moss against deep green shade."} => embedded!(speckled_moss);
  dark_carpet_moss {name:"Dark Carpet Moss",description:"Soft, low mounds of dark green moss."} => embedded!(dark_carpet_moss);
 }
 "Rock" {
  jointed_ochre_cliff {name:"Jointed Ochre Cliff",description:"Warm brown stone with worn edges and branching fractures."} => embedded!(jointed_ochre_cliff);
  pale_granitic_boulder {name:"Pale Granitic Boulder",description:"Light granite with pale mineral inclusions."} => embedded!(pale_granitic_boulder);
  striated_grey_granite {name:"Striated Grey Granite",description:"Fine, warm grey granite with shallow relief."} => embedded!(striated_grey_granite);
  yellow_lichen_outcrop {name:"Yellow Lichen Outcrop",description:"Grey rock split by dark cracks and mottled with yellow-green lichen."} => embedded!(yellow_lichen_outcrop);
  amber_gritstone {name:"Amber Gritstone",description:"Brown rock with amber grains and small pits."} => embedded!(amber_gritstone);
  speckled_buff_granite {name:"Speckled Buff Granite",description:"Sandy granite with dark specks and sparse seams."} => embedded!(speckled_buff_granite);
  coarse_brown_granite {name:"Coarse Brown Granite",description:"Rough granite with dense grains of warm brown and grey."} => embedded!(coarse_brown_granite);
  desert_varnish {name:"Desert Varnish",description:"Rust-coloured patches with dark mottling and broken edges."} => embedded!(desert_varnish);
  mossy_pitted_outcrop {name:"Mossy Pitted Outcrop",description:"Pitted tan stone with grey inclusions and traces of moss."} => embedded!(mossy_pitted_outcrop);
  crustose_lichen_outcrop {name:"Crustose Lichen Outcrop",description:"Pale islands of lichen on dark red-brown stone."} => embedded!(crustose_lichen_outcrop);
  fractured_ochre_boulder {name:"Fractured Ochre Boulder",description:"Light ochre rock divided by fine, connected fractures."} => embedded!(fractured_ochre_boulder);
  spalled_sandstone {name:"Spalled Sandstone",description:"Warm ochre stone with fine sediment and shallow pits."} => embedded!(spalled_sandstone);
  coastal_pumice {name:"Coastal Pumice",description:"Fine-grained charcoal stone with low colour contrast."} => embedded!(coastal_pumice);
  ferruginous_siltstone {name:"Ferruginous Siltstone",description:"Muted brown stone with shallow stains and fine grit."} => embedded!(ferruginous_siltstone);
  vuggy_limestone {name:"Vuggy Limestone",description:"Warm porous stone with dark mineral fragments."} => embedded!(vuggy_limestone);
  ferruginous_breccia {name:"Ferruginous Breccia",description:"Brown aggregate with small dark pits and pale clasts."} => embedded!(ferruginous_breccia);
  rust_brown_outcrop {name:"Rust-Brown Outcrop",description:"A rust-brown face with sparse seams."} => embedded!(rust_brown_outcrop);
  polished_marble {name:"Polished Marble",description:"Smooth light marble with dark flowing veins."} => embedded!(polished_marble);
  clouded_ice {name:"Clouded Ice",description:"Large cloudy facets with pale interior fractures."} => embedded!(clouded_ice);
  weathered_marble {name:"Weathered Marble",description:"Weathered, pitted marble with angular fractures and dark mineral veins."} => embedded!(weathered_marble);
  veined_black_slate {name:"Veined Black Slate",description:"Near-black strata cut by thin mineral seams."} => embedded!(veined_black_slate);
  brushed_steel {name:"Brushed Steel",description:"Pale, reflective metal with small pits and hairline scratches."} => embedded!(brushed_steel);
  amethyst_druse {name:"Amethyst Druse",description:"Angular purple crystals with bright edges and amber inclusions."} => embedded!(amethyst_druse);
  blue_ore_stockwork {name:"Blue Ore Stockwork",description:"A network of thin blue mineral veins cuts through a dark stone matrix."} => embedded!(blue_ore_stockwork);
  fractured_glacial_ice {name:"Fractured Glacial Ice",description:"Deep folds and bright fractures in smoky grey ice."} => embedded!(fractured_glacial_ice);
 }
 "Bark" {
  lichen_flecked_grey_bark {name:"Lichen-Flecked Grey Bark",description:"Grey-brown furrows and patches of olive lichen."} => embedded!(lichen_flecked_grey_bark);
  golden_ridged_bark {name:"Golden Ridged Bark",description:"Warm brown ridges with fine longitudinal cracks."} => embedded!(golden_ridged_bark);
  reticulate_willow_bark {name:"Reticulate Willow Bark",description:"Dark willow bark with shallow, interlocking grooves."} => embedded!(reticulate_willow_bark);
  fibrous_willow_bark {name:"Fibrous Willow Bark",description:"Pale grey-brown fibres over narrow dark seams."} => embedded!(fibrous_willow_bark);
  plated_pine_bark {name:"Plated Pine Bark",description:"Brown plates with reddish flecks and dark irregular edges."} => embedded!(plated_pine_bark);
  yellow_lichen_bark {name:"Yellow Lichen Bark",description:"Pale vertical furrows with yellow-green lichen."} => embedded!(yellow_lichen_bark);
  ringed_palm_trunk {name:"Ringed Palm Trunk",description:"Pale bark marked by horizontal scars."} => embedded!(ringed_palm_trunk);
  sakura_bark {name:"Sakura Bark",description:"Warm satin bark with short horizontal lenticels."} => embedded!(sakura_bark);
  japanese_sycamore_bark {name:"Japanese Sycamore Bark",description:"Small flakes of grey bark revealing lighter skin."} => embedded!(japanese_sycamore_bark);
  japanese_hackberry_bark {name:"Japanese Hackberry Bark",description:"Smooth warm grey bark with olive markings."} => embedded!(japanese_hackberry_bark);
  chinese_cedar_bark {name:"Chinese Cedar Bark",description:"Fine vertical fibres in dark brown bark."} => embedded!(chinese_cedar_bark);
  japanese_zelkova_bark {name:"Japanese Zelkova Bark",description:"Grey bark with small patches of warmer exposed wood."} => embedded!(japanese_zelkova_bark);
  japanese_camphor_bark {name:"Japanese Camphor Bark",description:"Fine, light brown grain with shallow irregular cracks."} => embedded!(japanese_camphor_bark);
  knotted_pine_bark {name:"Knotted Pine Bark",description:"Dark pine bark with scattered knots and faint furrows."} => embedded!(knotted_pine_bark);
  jolcham_oak_bark {name:"Jolcham Oak Bark",description:"Deep brown and olive oak bark with shallow furrows."} => embedded!(jolcham_oak_bark);
  eucalyptus_bark {name:"Eucalyptus Bark",description:"Curling flakes of brown bark expose lighter patches beneath."} => embedded!(eucalyptus_bark);
  trident_maple_bark {name:"Trident Maple Bark",description:"Dark brown skin with a fine, low-contrast grain."} => embedded!(trident_maple_bark);
  scarred_palm_trunk {name:"Scarred Palm Trunk",description:"Fine horizontal streaks on muted brown bark."} => embedded!(scarred_palm_trunk);
  japanese_cedar_bark {name:"Japanese Cedar Bark",description:"Dark upright fibres and thin, shallow slits."} => embedded!(japanese_cedar_bark);
  mottled_plane_bark {name:"Mottled Plane Bark",description:"Small, cool brown patches with worn edges."} => embedded!(mottled_plane_bark);
  blue_gum_bark {name:"Blue Gum Bark",description:"Broad grey-brown plates with scattered scars."} => embedded!(blue_gum_bark);
  metasequoia_bark {name:"Metasequoia Bark",description:"Reddish cedar-like fibres with sparse pale deposits."} => embedded!(metasequoia_bark);
  chinese_hackberry_bark {name:"Chinese Hackberry Bark",description:"Dark, smooth bark with isolated grey marks."} => embedded!(chinese_hackberry_bark);
  bigleaf_maple_bark {name:"Bigleaf Maple Bark",description:"Interlacing grey-brown ridges with warm fissures and islands of olive lichen."} => embedded!(bigleaf_maple_bark);
  silver_furrowed_bark {name:"Silver Furrowed Bark",description:"Cool grey ridges divided by deep-looking vertical cracks."} => embedded!(silver_furrowed_bark);
  tawny_ridged_bark {name:"Tawny Ridged Bark",description:"Pale brown bark with narrow grooves and pronounced relief."} => embedded!(tawny_ridged_bark);
  fine_tan_bark {name:"Fine Tan Bark",description:"Fine tan grain with subtle colour changes and strong relief."} => embedded!(fine_tan_bark);
  arbutus_bark {name:"Arbutus Bark",description:"Curling cinnamon bark over the smooth pale trunk of a Pacific arbutus."} => embedded!(arbutus_bark);
  papery_exfoliating_bark {name:"Papery Exfoliating Bark",description:"Cream flakes over a pale olive layer."} => embedded!(papery_exfoliating_bark);
  russet_stringybark {name:"Russet Stringybark",description:"Long fibres with reddish flecks and shallow seams."} => embedded!(russet_stringybark);
  olive_lichen_bark {name:"Olive Lichen Bark",description:"Shallow brown furrows with broad patches of olive lichen."} => embedded!(olive_lichen_bark);
 }
 "End" {
  split_heartwood {name:"Split Heartwood",description:"A dark rim surrounds a cut face with a central split."} => embedded!(split_heartwood);
  checked_end_grain {name:"Checked End Grain",description:"Pale sawn wood with fine rings and checks around the rim."} => embedded!(checked_end_grain);
 }
 "Snow" {
  twig_strewn_snow {name:"Twig-Strewn Snow",description:"Grey snow over scattered needles and twigs."} => embedded!(twig_strewn_snow);
  rippled_powder_snow {name:"Rippled Powder Snow",description:"Clean snow with faint ripples and fine crystalline relief."} => embedded!(rippled_powder_snow);
  needle_strewn_snow {name:"Needle-Strewn Snow",description:"Cool snow with exposed plant fragments and small depressions."} => embedded!(needle_strewn_snow);
 }
 "Cap" {
  fly_agaric_cap {name:"Fly Agaric Cap",description:"A scarlet fly agaric cap dotted with irregular white warts."} => embedded!(fly_agaric_cap);
 }
 "Stem" {
  pale_reticulate_stipe {name:"Pale Reticulate Stipe",description:"A light tan mushroom stem with pale raised netting."} => embedded!(pale_reticulate_stipe);
  brown_reticulate_stipe {name:"Brown Reticulate Stipe",description:"Warm brown mushroom tissue with narrow, branching cords."} => embedded!(brown_reticulate_stipe);
 }
}
