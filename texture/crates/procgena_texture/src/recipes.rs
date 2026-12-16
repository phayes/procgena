use crate::TextureOptions;
use std::borrow::Cow;

/// Named surface recipe for the shared recipe registry.
#[derive(Clone, Debug, PartialEq)]
pub struct TextureRecipe {
    pub key: Cow<'static, str>,
    pub name: Cow<'static, str>,
    pub description: Cow<'static, str>,
    pub group: Cow<'static, str>,
    pub texture: TextureOptions,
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
  mud_forest {name:"Mud Forest",description:"Dark forest soil with grit and scattered fragments of vegetation."} => embedded!(mud_forest);
 }
 "Litter" {
  forrest_ground_03 {name:"Forrest Ground 03",description:"Bent pine needles and pale chips over sandy forest duff."} => embedded!(forrest_ground_03);
  leaves_forest_ground {name:"Leaves Forest Ground",description:"Overlapping ochre, orange and tan leaves on brown duff."} => embedded!(leaves_forest_ground);
  dry_decay_leaves {name:"Dry Decay Leaves",description:"A dense layer of weathered reddish brown leaves."} => embedded!(dry_decay_leaves);
  leaves_dry_decay {name:"Leaves Dry Decay",description:"The clump catalogue uses the same dry leaf material as terrain."} => embedded!(dry_decay_leaves);
  leaves_forest_03 {name:"Leaves Forest 03",description:"Broken twigs and fine brown leaf fragments with traces of green."} => embedded!(leaves_forest_03);
 }
 "Moss" {
  moss_002 {name:"Moss 002",description:"Fine green tufts over shallow mounds."} => embedded!(moss_002);
  moss_003 {name:"Moss 003",description:"Bright specks of moss against deep green shade."} => embedded!(moss_003);
  moss_004 {name:"Moss 004",description:"Soft, low mounds of dark green moss."} => embedded!(moss_004);
 }
 "Rock" {
  rock_face_03 {name:"Rock Face 03",description:"Warm brown stone with worn edges and branching fractures."} => embedded!(rock_face_03);
  rock_boulder_dry {name:"Rock Boulder Dry",description:"Light granite with pale mineral inclusions."} => embedded!(rock_boulder_dry);
  rock_01 {name:"Rock 01",description:"Fine, warm grey granite with shallow relief."} => embedded!(rock_01);
  lichen_rock_02 {name:"Lichen Rock 02",description:"Grey rock split by dark cracks and mottled with yellow-green lichen."} => embedded!(lichen_rock_02);
  rock_05 {name:"Rock 05",description:"Brown rock with amber grains and small pits."} => embedded!(rock_05);
  rock_08 {name:"Rock 08",description:"Sandy granite with dark specks and sparse seams."} => embedded!(rock_08);
  rock_04 {name:"Rock 04",description:"Rough granite with dense grains of warm brown and grey."} => embedded!(rock_04);
  rock_06 {name:"Rock 06",description:"Rust-coloured patches with dark mottling and broken edges."} => embedded!(rock_06);
  rock_pitted_mossy {name:"Rock Pitted Mossy",description:"Pitted tan stone with grey inclusions and traces of moss."} => embedded!(rock_pitted_mossy);
  lichen_rock {name:"Lichen Rock",description:"Pale islands of lichen on dark red-brown stone."} => embedded!(lichen_rock);
  rock_boulder_cracked {name:"Rock Boulder Cracked",description:"Light ochre rock divided by fine, connected fractures."} => embedded!(rock_boulder_cracked);
  worn_rock_natural_01 {name:"Worn Rock Natural 01",description:"Warm ochre stone with fine sediment and shallow pits."} => embedded!(worn_rock_natural_01);
  seaside_rock {name:"Seaside Rock",description:"Fine-grained charcoal stone with low colour contrast."} => embedded!(seaside_rock);
  rock_surface {name:"Rock Surface",description:"Muted brown stone with shallow stains and fine grit."} => embedded!(rock_surface);
  rock_2 {name:"Rock 2",description:"Warm porous stone with dark mineral fragments."} => embedded!(rock_2);
  rock_3 {name:"Rock 3",description:"Brown aggregate with small dark pits and pale clasts."} => embedded!(rock_3);
  rock_face {name:"Rock Face",description:"A rust-brown face with sparse seams."} => embedded!(rock_face);
  marble_polished {name:"Polished Marble",description:"Smooth light marble with dark flowing veins."} => embedded!(marble_polished);
  ice_clouded {name:"Clouded Ice",description:"Large cloudy facets with pale interior fractures."} => embedded!(ice_clouded);
  marble_rock_01 {name:"Marble Rock 01",description:"Rough pale marble crossed by dark veins."} => embedded!(marble_rock_01);
  dark_rock {name:"Dark Rock",description:"Near-black strata cut by thin mineral seams."} => embedded!(dark_rock);
  metal {name:"Metal",description:"Pale, reflective metal with small pits and hairline scratches."} => embedded!(metal);
  amethyst_1 {name:"Amethyst 1",description:"Angular purple crystals with bright edges and amber inclusions."} => embedded!(amethyst_1);
  rock_ore_002 {name:"Rock Ore 002",description:"Blue metallic inclusions in a dark stone matrix."} => embedded!(rock_ore_002);
  ice {name:"Ice",description:"Cloudy translucent-looking facets with pale internal fractures."} => embedded!(ice);
 }
 "Bark" {
  bigleaf_maple_bark {name:"Bigleaf Maple Bark",description:"Interlacing grey-brown ridges with warm fissures and islands of olive lichen."} => embedded!(bigleaf_maple_bark);
  bark_brown_02 {name:"Bark Brown 02",description:"Grey-brown furrows and patches of olive lichen."} => embedded!(bark_brown_02);
  bark_brown_01 {name:"Bark Brown 01",description:"Warm brown ridges with fine longitudinal cracks."} => embedded!(bark_brown_01);
  bark_willow {name:"Bark Willow",description:"Dark willow bark with shallow, interlocking grooves."} => embedded!(bark_willow);
  bark_willow_02 {name:"Bark Willow 02",description:"Pale grey-brown fibres over narrow dark seams."} => embedded!(bark_willow_02);
  pine_bark {name:"Pine Bark",description:"Brown plates with reddish flecks and dark irregular edges."} => embedded!(pine_bark);
  tree_bark_03 {name:"Tree Bark 03",description:"Pale vertical furrows with yellow-green lichen."} => embedded!(tree_bark_03);
  palm_tree_bark {name:"Palm Tree Bark",description:"Pale bark marked by horizontal scars."} => embedded!(palm_tree_bark);
  sakura_bark {name:"Sakura Bark",description:"Warm satin bark with short horizontal lenticels."} => embedded!(sakura_bark);
  japanese_sycamore {name:"Japanese Sycamore",description:"Small flakes of grey bark revealing lighter skin."} => embedded!(japanese_sycamore);
  japanese_hackberry_bark {name:"Japanese Hackberry Bark",description:"Smooth warm grey bark with olive markings."} => embedded!(japanese_hackberry_bark);
  chinese_cedar_bark {name:"Chinese Cedar Bark",description:"Fine vertical fibres in dark brown bark."} => embedded!(chinese_cedar_bark);
  japanese_zelkova_bark {name:"Japanese Zelkova Bark",description:"Grey bark with small patches of warmer exposed wood."} => embedded!(japanese_zelkova_bark);
  japanese_camphor_bark {name:"Japanese Camphor Bark",description:"Fine, light brown grain with shallow irregular cracks."} => embedded!(japanese_camphor_bark);
  knotted_pine_bark {name:"Knotted Pine Bark",description:"Dark pine bark with scattered knots and faint furrows."} => embedded!(knotted_pine_bark);
  jolcham_oak_bark_01 {name:"Jolcham Oak Bark 01",description:"Deep brown and olive oak bark with shallow furrows."} => embedded!(jolcham_oak_bark_01);
  eucalyptus_bark {name:"Eucalyptus Bark",description:"Smooth brown bark with sparse pale flecks."} => embedded!(eucalyptus_bark);
  trident_maple_bark {name:"Trident Maple Bark",description:"Dark brown skin with a fine, low-contrast grain."} => embedded!(trident_maple_bark);
  palm_bark {name:"Palm Bark",description:"Fine horizontal streaks on muted brown bark."} => embedded!(palm_bark);
  japanese_cedar_bark {name:"Japanese Cedar Bark",description:"Dark upright fibres and thin, shallow slits."} => embedded!(japanese_cedar_bark);
  bark_platanus {name:"Bark Platanus",description:"Small, cool brown patches with worn edges."} => embedded!(bark_platanus);
  bark_bluegum {name:"Bark Bluegum",description:"Broad grey-brown plates with scattered scars."} => embedded!(bark_bluegum);
  metasequoia_bark {name:"Metasequoia Bark",description:"Reddish cedar-like fibres with sparse pale deposits."} => embedded!(metasequoia_bark);
  chinese_hackberry_bark {name:"Chinese Hackberry Bark",description:"Dark, smooth bark with isolated grey marks."} => embedded!(chinese_hackberry_bark);
  bark001 {name:"Bark001",description:"Cool grey ridges divided by deep-looking vertical cracks."} => embedded!(bark001);
  bark002 {name:"Bark002",description:"Pale brown bark with narrow grooves and pronounced relief."} => embedded!(bark002);
  bark003 {name:"Bark003",description:"Fine tan grain with subtle colour changes and strong relief."} => embedded!(bark003);
  arbutus_bark {name:"Arbutus Bark",description:"Curling cinnamon bark over the smooth pale trunk of a Pacific arbutus."} => embedded!(arbutus_bark);
  bark009 {name:"Bark009",description:"Cream flakes over a pale olive layer."} => embedded!(bark009);
  bark014 {name:"Bark014",description:"Long fibres with reddish flecks and shallow seams."} => embedded!(bark014);
  bark016 {name:"Bark016",description:"Shallow brown furrows with broad patches of olive lichen."} => embedded!(bark016);
 }
 "End" {
  treeend003 {name:"Treeend003",description:"A dark rim surrounds a cut face with a central split."} => embedded!(treeend003);
  treeend005 {name:"Treeend005",description:"Pale sawn wood with fine rings and checks around the rim."} => embedded!(treeend005);
 }
 "Snow" {
  snow_02 {name:"Snow 02",description:"Grey snow over scattered needles and twigs."} => embedded!(snow_02);
  snow_005 {name:"Snow 005",description:"Clean snow with faint ripples and fine crystalline relief."} => embedded!(snow_005);
  snow_014 {name:"Snow 014",description:"Cool snow with exposed plant fragments and small depressions."} => embedded!(snow_014);
 }
 "Cap" {
  mushroom_top_001 {name:"Mushroom Top 001",description:"A red mushroom cap with irregular white spots."} => embedded!(mushroom_top_001);
 }
 "Stem" {
  creamy_tan {name:"Creamy Tan",description:"A light tan mushroom stem with pale raised netting."} => embedded!(creamy_tan);
  brown_net {name:"Brown Net",description:"Warm brown mushroom tissue with narrow, branching cords."} => embedded!(brown_net);
 }
}
