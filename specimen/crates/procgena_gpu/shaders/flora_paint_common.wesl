import package::flora_lobes::Lobes;

// One recipe block drives painting and the displacement of the trunk.
const PI = 3.141592653589793;
struct Paint {
    seed:u32, size:u32, species:u32, leaf_source:u32,
    unused:u32, close:u32, variant:u32, foliage:u32,
    height:f32, spread:f32, lean:f32, variation:f32,
    groove_scale:f32, groove_depth:f32, grain_lean:f32, scars:f32,
    weathering:f32, roughness:f32, ridges:f32, lichen:f32,
    leaf_bend:f32, leaf_ribs:f32, leaf_lobes:f32, lobe_depth:f32,
    leaf_teeth:f32, vein_width:f32, veins:f32, spots:f32,
    leaf_roughness:f32, leaf_size:f32, leaf_width:f32, leaf_opacity:f32,
    leaf:vec3f, bark:vec3f, tips:vec3f, autumn:f32, autumn_colour:vec3f, blooms:u32, pattern:u32, pack_height:u32,
    accent:vec3f, contrast:f32, highlight:vec3f, grain:f32,
    coverage:f32, cracks:f32, roughness_variation:f32, occlusion_strength:f32,
    occlusion_bias:f32, height_center:f32, height_contrast:f32, aspect:f32,
    // Species profile, packed by flora_maps/profile.rs.
    shape:u32, form:u32, palm:u32, oak:u32,
    margin:u32, venation:u32, organ:u32, traits:u32,
    // `tissue` is what the leaves, petals and stems of a small plant are like, as bits of
    // `flora_nature`.
    terminal:u32, parallel_ribs:u32, tissue:u32, plant_kind:u32,
    petiole:f32, tooth:f32, pairs:f32, pinnae:f32,
    slender:f32, stagger:f32, rise:f32, fingers:f32,
    tooth_depth:f32, asymmetry:f32, apex:f32, basal_notch:f32,
    split_tip:f32, taper:f32, leaf_age:f32, palm_spread:f32,
    finger_width:f32, terminal_width:f32, curve:f32, petiolule:f32,
    first_pair:f32, last_pair:f32, rows:f32, tuft:f32,
    cover_spread:f32, cover_height:f32, cover_wind:f32, cover_scale:f32,
    juvenile:f32, has_petiole:u32, english_oak:u32, secondary:f32,
    organ_colour:vec3f, custom_organ:u32,
    cover_form:u32, straight:u32, crop_flags:u32, cover_leaf:u32,
    shoot_type:u32, laterals:u32, tip_spray:u32, sapling:u32,
    shoot_length:f32, span:f32, blade_length:f32, radius:f32,
    weep:f32, shortest:f32, sweep:f32, thickness:f32,
    bloom_style:u32, head:u32, cutout:u32, organ_flags:u32,
    bracts:f32, gum_wax:f32, blossom:u32,
    // The shape of flowers with petals, packed by flora_maps/flowers.rs.
    flower:u32,
    flower_size:f32, breadth:f32, lean_forward:f32, bend:f32,
    tip:f32, stalk:f32, droop:f32, throat:u32,
    stem:u32, bract:u32, cap:f32, raceme:f32,
    barrel:f32, sepals:f32,
    // The shape of toothed leaflets, packed by flora_maps/leaflets.rs.
    leaflet_first:f32, leaflet_last:f32, leaflet_top:f32,
    leaflet_low:f32, leaflet_high:f32, leaflet_length:f32, leaflet_end_length:f32,
    leaflet_width:f32, leaflet_end_width:f32, leaflet_lower:f32,
    leaflet_angle:f32, leaflet_last_angle:f32, leaflet_foot:f32, leaflet_tip:f32,
    leaflet_tooth:f32, leaflet_small:f32, leaflet_onset:f32, leaflet_cut:f32,
    leaflet_crease:f32, leaflet_vary:f32, leaflet_climb:f32, leaflet_point:f32,
    leaflet_belly:f32, leaflet_aspect:f32, leaflet_teeth:u32,
    // The shape of leaves with blunt lobes, packed by flora_maps/lobes.rs.
    lobes:Lobes,
    lobe_crease:f32, lobe_veins:f32, lobe_base:f32, lobe_pleat:f32, lobe_aspect:f32,
    // The cords of `flora_cords.wesl`: the angle between them, how many leave each side
    // shoot, how steeply their scales point forward and the distance between those.
    cord_angle:f32, cord_fingers:f32, cord_tilt:f32, cord_gap:f32, square_cords:u32,
    // How deeply a leaf with two round lobes is parted, from 0 (not such a leaf) to 1.
    cleft:f32,
    // Share of the leaf that its long tip takes up, how strongly pale islands marble it, how
    // far its edge waves up and down, and the marks on it: `flora_leaf_marks.wesl`.
    drip_tip:f32, marble:f32, wave:f32, marks:u32,
    // The teeth of `flora_native_outlines.wesl`, packed by flora_maps/outlines.rs.
    native_teeth:f32, native_lean:f32, native_side:f32, native_variant:f32, native_start:f32,
    native_steps:array<f32,4>,
    // Leaves that grow in one arrangement everywhere, packed by flora_maps/sprays.rs.
    spray:LeafSpray,
    pinnules:Pinnules,
    // The skin of a cactus, as the table `coat` of flora/tools/plan-cacti.mjs.
    coat:Coat,
    // The shape and colouring of the bark, packed by flora_maps/barks.rs.
    bark_form:BarkForm,
}
// Lengths are in radii of a stem, and the colours in sRGB.
struct Coat {
    // The number of ribs, the distance between two areoles along a rib, and how many of those one
    // repeat of the texture has.
    ribs:f32, gap:f32, period:f32,
    // The height of the corky foot, which is in the mesh, and how chalky the skin is.
    foot:f32, pale:f32,
    // 1 for the flat pads of a prickly pear.
    pad:f32,
    areole:f32,
    // How strongly the crests of the ribs are coloured.
    tint:f32,
    // The spines at each areole: how many there are, their length and their width.
    stars:f32, reach:f32, width:f32,
    // The size of scars.
    scab:f32,
    // Below 0 where the crests have the colour of the skin, and the spines that of the tips.
    crest_r:f32, crest_g:f32, crest_b:f32,
    spine_r:f32, spine_g:f32, spine_b:f32,
}
// Leaves that grow in the same arrangement everywhere on a plant. `flora_leaf_spray.wesl` lays
// them out, and gives the units.
struct LeafSpray {
    // A constant in flora_leaf_spray.wesl, or 0 where leaves grow one by one.
    form:u32, count:u32,
    // Half the width of the picture.
    width:f32,
    // Where the lowest and the highest leaf grow on the twig, or where all of them do.
    first:f32, last:f32, hub:f32,
    // Length and half width of a leaf, and how far the lowest ones turn from the axis.
    length:f32, half:f32, angle:f32,
    // A leaf is broadest below its middle under 1 and above it over 1. It is pointed if
    // `round` is near 1 and blunt if it is less.
    belly:f32, round:f32,
    // Share of the leaf that is its stalk.
    stalk:f32,
    ribs:f32, teeth:f32, tooth:f32,
    // Height of the waves along the edge, and how many there are.
    wave:f32, waves:f32,
    // Strength of the side veins and of the central one.
    veins:f32, midrib:f32,
    // Length and half the thickness of the twig.
    twig_end:f32, twig_width:f32,
    // How far the leaves cup around the tip of the twig, from 0 to 1.
    whorl:f32,
    // How far leaves curl down, how steeply they fold along their middle and how far they arch.
    curl:f32, fold:f32, arch:f32,
    // Colour of the twig in sRGB, or negative for a green one.
    twig_red:f32, twig_green:f32, twig_blue:f32,
}
// Leaflets of tree ferns, cut into narrow segments. Packed by flora_maps/pinnules.rs.
struct Pinnules {
    // How far pinnules slant towards the tip.
    lean:f32,
    // Half their width, or 0 for other leaves, and the depth of the lobes on their edges. Both
    // in distances between pinnules.
    half:f32, depth:f32,
    // How closely those lobes stand.
    lobes:f32,
    // How bluntly pinnules end, and how evenly long they are along the leaflet.
    tip:f32, round:f32,
    // Colour of the third picture in sRGB, which shows a dead leaflet, or black for none.
    dry_red:f32, dry_green:f32, dry_blue:f32,
}
// What sets the bark of one species apart from another's.
struct BarkForm {
    // How the bark cracks and peels, a constant in flora_bark_forms.wesl.
    shape:u32,
    // How it is coloured, a constant in flora_bark.wesl.
    coat:u32,
    // Bits, defined next to the code that reads them.
    traits:u32,
    // 1 where the relief also moves the surface of the trunk.
    displaces:u32,
    // Multiplies the bark's colour, and is added to that where inner bark shows.
    tint:vec3f,
    // Strength of the fine fibres.
    fibre:f32,
    inner_tint:vec3f,
    // Strength of the finest threads among them.
    thread:f32,
    // How grey the bark weathers, and how strongly fine wear marks it.
    ash:f32, wear:f32,
    // Tints of new and old skin.
    warm:f32, cool:f32,
    // How many features the noise along the fibres has around and along the trunk.
    face:vec2f,
    // How many thorns there are around the trunk, and as many along it.
    thorns:u32,
    // 1 where healed branch sockets show.
    sockets:u32,
    // Pale pores in the coloured skin of young stems: how many around and along the trunk,
    // and their strength.
    pores:vec3f,
    // Numbers and colours that vary the shape. Each function in flora_bark_forms.wesl says
    // what it reads.
    numbers:array<vec4f,5>,
    tones:array<vec4f,3>,
}
@group(0) @binding(6) var<storage,read> p:Paint;
struct Texel {albedo:vec4f, orm:vec3f, height:f32}

// Mulberry32 draw i. The state is affine in the draw count, so each
// invocation can address a lattice entry without a shared random stream.
fn rand(seed:u32,i:u32)->f32 {
    var t = seed + (i+1u)*0x6d2b79f5u;
    t = (t ^ (t >> 15u)) * (t | 1u);
    t ^= t + (t ^ (t >> 7u)) * (t | 61u);
    return f32(t ^ (t >> 14u))/4294967296.0;
}
fn sample_noise(x:u32,y:u32)->f32 {return rand(p.seed+13u,y*256u+x);}
fn noise(uv:vec2f,w:u32,h:u32)->f32 {
    let at = fract(uv)*vec2f(f32(w),f32(h));
    let f = fract(at);
    let s = f*f*(3.0-2.0*f);
    let left = u32(at.x)%w;
    let right = (left+1u)%w;
    let row = u32(at.y)%h;
    let next = (row+1u)%h;
    return mix(mix(sample_noise(left,row), sample_noise(right,row),s.x),
               mix(sample_noise(left,next), sample_noise(right,next),s.x),s.y);
}

// Integer periods keep both edges of scaled surface patterns continuous.
fn surface_noise(uv:vec2f, frequency:f32)->f32 {
    let n=max(2u,u32(round(frequency/p.groove_scale)));
    return noise(uv,n,n)-0.5;
}

fn stretched_noise(uv:vec2f, width:f32, height:f32)->f32 {
    let n=max(vec2u(1u),vec2u(round(vec2f(width,height)/p.groove_scale)));
    return noise(uv,n.x,n.y)-0.5;
}

// TreeGen noise.js cells. Sample the same two offsets from its 256-square
// table in each of the nine neighbouring cells, wrapping both coordinates.
fn cells(uv:vec2f,w:u32,h:u32)->f32 {
    let dim=vec2i(i32(w),i32(h));
    let at=fract(uv)*vec2f(dim);
    var nearest=8.0;
    var second=8.0;
    for (var y=-1;y<=1;y++) {
        for (var x=-1;x<=1;x++) {
            let offset=vec2i(x,y);
            let cell=(vec2i(at)+offset+dim)%dim;
            let k=u32(cell.y)*256u+u32(cell.x);
            let xy=vec2f(rand(p.seed+13u,k),rand(p.seed+13u,(k+8117u)&65535u));
            let delta=vec2f(offset)+xy-fract(at);
            let d=dot(delta,delta);
            second=min(second,max(nearest,d));
            nearest=min(nearest,d);
        }
    }
    return sqrt(second)-sqrt(nearest);
}
