// Scalar profile resolved from the TreeGen catalogue by flora/woody.rs.
// Species flags apply the source's exceptions independently of leaf grafts.
struct Wood {
    first:u32, habit:u32, palm:u32, whorls:u32,
    envelope:u32, bottle:u32, tiers:u32, arms:u32,
    architecture:u32, flower:u32, shrub_shoots:u32, shrub_flowers:u32,
    berries:u32, nodes:u32, organ:u32, tree_flowers:u32,
    pairs:u32, rosette:u32, cane:u32, canes:u32,
    widths:array<f32,5>, bole:array<f32,5>,
    stem:f32, arch:f32, fork_lift:f32, lower_drop:f32,
    lower:f32, upper:f32, fork:f32, tip:f32,
    reach:f32, drop:f32, bend:f32, exposure:f32, wind:f32,
    low:f32, high:f32, rachis_arch:f32, pinna_start:f32,
    pitch:f32, scatter:f32, stalk:f32, fingers:f32, split:f32,
    blade_length:f32, aspect:f32, spray:f32,
    bloom:f32, bloom_scale:f32, organ_size:f32, organ_density:f32,
    flower_scale:f32, frequency:f32, fruit_scale:f32,
    flower_drop:f32, tube:f32, funnel:f32,
    oak:u32, willow:u32, ghaf:u32, larch:u32, tamarack:u32, redwood:u32,
    bald:u32, dawn:u32, giant:u32, layered:u32, white_pine:u32, black_pine:u32,
    deodar:u32, cedar:u32, stone:u32, cypress:u32, yew:u32, yellowwood:u32,
    umbrella:u32, silver:u32, birch:u32, river:u32, himalayan:u32, alder:u32,
    mountain:u32, aspen:u32, ginkgo:u32, beech:u32, tulip:u32, snow_gum:u32,
    gum:u32, lenga:u32, rainbow:u32, cherry:u32, sassafras:u32, sweetgum:u32,
    magnolia:u32, mango:u32, tupelo:u32, tawa:u32, andean_oak:u32, baobab:u32,
    grandidier:u32, boab:u32, olive:u32, banyan:u32, poinciana:u32, fig:u32,
    cork:u32, floss:u32, kapok:u32, redbud:u32, chain:u32, mangrove:u32,
    loop_root:u32, grey_mangrove:u32, stilt:u32, bristle:u32, swiss:u32, patula:u32,
    norway:u32, jack:u32, coast:u32, rhodo:u32, quadrijuga:u32, andean:u32,
    sea_grape:u32, argan:u32, apple:u32, orange:u32, high_crown:u32, guanacaste:u32,
    kauri:u32, pohutukawa:u32, palo:u32, silk:u32, babul:u32, jujube:u32,
    zigzag:u32, monkey:u32, norfolk:u32, parana:u32, quiver:u32, dragon:u32,
    joshua:u32, cabbage:u32, doum:u32, acai:u32, royal:u32, wine:u32,
    coconut:u32, wax:u32, date:u32, desert_date:u32, windmill:u32, washingtonia:u32,
    fan:u32, pleated:u32, feather:u32, tree_fern:u32, silver_fern:u32, traveller:u32,
    basal:u32, fill:u32, gum_crown:u32, gum_leaf:u32, opposite:u32, pine:u32,
    tip_spray:u32, axillary:u32, coral:u32, banksia:u32, trumpet:u32, caudex:u32,
    spike:u32, boxwood:u32, rosemary:u32, sage:u32, dwarf:u32, pilu:u32,
    ber:u32, gugal:u32, sumac:u32, elder:u32, choke:u32, bare:u32,
    service:u32, ninebark:u32,
    stems:u32, stem_angle:f32, authored_card:u32, cone:u32, roots:u32,
    peel_kind:u32, peels:u32, peel_lift:f32, plank:f32,tingle:u32, hingot:u32, continuation:u32,
    stem_spacing:f32, wand:u32, new_growth:f32,
    // The outline of a tree's crown. `flora_shell.wesl` uses these.
    dome:f32, flat:f32, spired:u32, taper_band:f32,
    crown_stems:u32, curtain:f32, parasol:u32, sag:f32,
    tuft:u32, crown_rosette:u32, plates:f32, fork_start:f32,
    fever:u32, limp:u32, scaly:u32, nod:f32, splay:f32,
    // How a shrub's stems, twigs and leaves differ from those of a common thicket.
    lively:f32, trailing:f32, skirt:u32, joints:f32, twigs:f32, stout:f32,
    bell_shoots:u32, tualang:u32,
    // How a tree's branches grow: the recipe's settings of the same names. `branch_girth` and
    // `fork_length` are 0, and `fork_angle` is below 0, where the species decides.
    crook:f32, leader_girth:f32, branch_girth:f32, fork_angle:f32, fork_length:f32, bark_drift:f32,
    // The girth and the bark of the trunk. `bole_girth` widens the bark of bottle trunks.
    girth:f32, girth_reach:f32, bole_girth:f32, bark_tile:f32,
    mottled:u32, girdled:u32, tight:u32, sleek:u32, paper:u32,
    lobes:f32, iriartea:u32, eucalypt:u32,
    // How needle shoots sit on the twigs: in brushes around each tip if `burst` is set,
    // hanging by `shoot_weep`.
    burst:u32, shoot_weep:f32,
    // How strongly leaves reach up instead of out.
    upright:f32,
    // How sunny a spot in the crown must be for its leaves to show the second picture, or 0
    // where leaves show any picture anywhere.
    sun_tile:f32,
    // Roots that clasp the trunk: `flora_ropes.wesl`.
    ropes:u32,
    // Which crown of `flora_drawn_crowns.wesl` the plant has, or 0 for none.
    drawn:u32,
    // How far leaves bend from their base to their tip, in radians, in the models of the first
    // and the second picture, and how steeply their sides rise. 0 for leaves that only curl.
    arc_first:f32, arc_second:f32, arc_fold:f32,
    fern:TreeFern,
    shaft:Crownshaft,
    // Measured flowers of a shrub: `Measured` in `src/flora/shrub_flowers.rs`. The first is 0
    // for shrubs whose layout has a chance and sizes of its own. The last adds up `LONE_FLOWERS`
    // and the other constants below.
    flower_odds:f32, flower_girth:f32, flower_flags:u32,
    // Twiglets: `Twiglet` in `src/flora/twiglets.rs`.
    twig_style:u32, twig_chance:f32, twig_span:f32, twig_leaf:f32, twig_width:f32, twig_forks:u32,
    twig_angle:f32, twig_gap:f32, twig_turn:f32, twig_paired:u32,
    twig_leaves:u32, twig_stems:u32,
    // Rows of points along their leaves, or 0 for leaves like all others.
    twig_detail:u32,
    // Share of the leaves that the tree goes without while it flowers.
    leafless:f32,
    // Share of the leaves and twiglets along each leafy shoot that are drawn, 1 for all.
    leaf_share:f32,
}

// Values that `Wood::flower_flags` adds up: each flower grows on its own from the shoot, all
// along the shoot instead of at its end, and inside the crown too.
const LONE_FLOWERS=1u;
const FLOWERS_ALONG=2u;
const FLOWERS_INSIDE=4u;
// `flora_shrub_heads.wesl` places the flowers instead of the leaf passes.
const WHOLE_HEADS=8u;
// The bits above these hold the number of heads on each shoot that flowers.
const HEADS_SHIFT=8u;

// The tree ferns of `flora_tree_ferns.wesl`, packed by `src/flora/tree_ferns.rs`. Lengths are
// in metres on a plant that is `size` metres high.
struct TreeFern {
    // 1 for these tree ferns, and 0 for all other plants.
    grows:u32,
    // How many dead fronds, bare midribs, broken stalks and curled young fronds each stem has.
    dead:u32, ribs:u32, stubs:u32, croziers:u32,
    // Pairs of leaflets on a living frond and on a dead one.
    pairs:u32, dead_pairs:u32,
    // Whether fronds narrow towards their base, and whether stubs cover the whole stem.
    narrow:u32, rough:u32,
    // `reach` is the spread of the crown, as a share of the height, at which fronds are `frond`
    // metres long.
    size:f32, reach:f32,
    frond:f32, stalk:f32,
    // Share of a frond without leaflets, and the length of the longest of them.
    bare:f32, pinna:f32,
    // How far leaflets lean towards the tip, at the base and the tip of a frond, and how far
    // they hang, in radians.
    sweep_first:f32, sweep_last:f32, hang:f32,
    // Slopes of the lowest and the highest frond, at its foot and at its tip, in radians.
    old_foot:f32, old_tip:f32, young_foot:f32, young_tip:f32,
    // How late a frond bends, and how quickly fronds rise from the lowest to the highest.
    bend:f32, erect:f32,
    dead_length:f32, rib_length:f32, stub_length:f32,
    // How high young fronds rise, the size of their coil and half their thickness.
    crozier_rise:f32, crozier_coil:f32, crozier_radius:f32,
    // The shape of the trunk: `Bole` in `src/flora/tree_ferns.rs`.
    bole_middle:f32, bole_foot:f32, bole_foot_power:f32, bole_top:f32, bole_top_power:f32,
    bole_wave:f32, bole_rate:f32, bole_phase:f32, bole_fade:f32,
    // Colours of parts, divided by the colour of the bark texture.
    trunk_tint:array<f32,3>, stalk_tint:array<f32,3>, tip_tint:array<f32,3>,
    dry_tint:array<f32,3>, stub_tint:array<f32,3>, skin_tint:array<f32,3>,
}

// The smooth tube of leaf bases that ends the trunk of some palms.
struct Crownshaft {
    // Height along the trunk where it starts (0 to 1), or 0 for palms without one.
    start:f32,
    // Its radius above the bulge at its foot and at the top, as multiples of the trunk radius.
    swell:f32, top:f32,
    red:f32, green:f32, blue:f32,
}

fn curve(stations:array<f32,5>, t:f32) -> f32 {
    let x=clamp(t,0.0,1.0)*4.0;
    let i=min(3u,u32(x));
    return mix(stations[i],stations[i+1u],x-f32(i));
}
