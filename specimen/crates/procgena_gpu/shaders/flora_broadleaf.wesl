// Foliage atlas, ported from ProcThreeTree's
// `paintLeaves` (`src/maps.js`) and `outlineWidth` (`src/leaf-design.js`).
//
// The atlas is square and has four quadrants. English Oak fills all four with
// differently shaped and blemished leaves. Salal keeps two leaves in the lower
// rows and puts its flowers in the other two, so one draw covers both.
//
// The arithmetic keeps the operand order of the JavaScript source, so that the
// two can be compared texel by texel.

import package::flora_leaf_marks::{eaten,leaf_mark};
import package::flora_leaf_spray_paint::paint_spray;
import package::flora_native_leaf::native_leaf;
import package::flora_native_outlines::native_foot;
import package::flora_paint_common::{p, Texel, noise, rand, PI};

import package::flora_compound::{leaflet,palmate};
import package::flora_lobes::BLUNT_LOBES;
import package::flora_pinnules::pinnules;
import package::flora_toothed::{lobed_spot, toothed_spot, ToothedSpot, TOOTHED};
import package::flora_blade::{maple,outline_width,edge_offset,vein_pattern};

import package::flora_heads::{paint_bloom, paint_elder, paint_petal, paint_wattle};
import package::flora_organ::{paint_organ, pigment, fruit, varied_flowers, BLOOMS, ELDER_HEADS, PETALS};

// Marks a setting that the recipe leaves to the species.
const UNSET: f32 = -1.0;

const RUST_COLOUR: vec3f = vec3f(0.47, 0.25, 0.106);

// Bits of `p.traits`, numbered in `src/flora_maps/profile.rs`: heart-shaped leaves with
// two shallow corners, and leaves with ribs from the base to the tip.
const ANGLED: u32 = 536870912u;
const BASAL_RIBS: u32 = 1073741824u;

// Distance from the central vein to the middle of each lobe of a leaf with two round
// lobes, and half the width of a lobe.
const CLEFT_LOBE: vec2f = vec2f(0.43, 0.53);

// A texel's position on its leaf.
struct Point {
    // Quadrant, 0 to 3, which also varies the leaf's shape.
    variant: f32,
    // Distance along the blade from the petiole (0) to the tip (1).
    f: f32,
    // Signed distance from the midrib, and its absolute value.
    across: f32,
    x: f32,
    // Side of the midrib: -1, 0 or 1.
    side: f32,
}

// Cutout and vein strength of one texel.
struct Cover {
    inside: bool,
    vein: f32,
}

// The donor selects the blade. The host determines the flower's shape.
fn paint_leaves(pixel: vec2u) -> Texel {
    let blooms = p.blooms != 0u;
    let ribs = max(1.0,setting(p.leaf_ribs, 8.0));
    let bend = setting(p.leaf_bend, 0.0);
    let petiole = p.petiole;
    let blade_length = 0.999-petiole;
    let stem_width = select(0.029, 0.022, p.has_petiole!=0u);

    let size = f32(p.size);
    let atlas = (vec2f(pixel) + 0.5) / size;
    let grain = rand(p.seed, pixel.y * p.size + pixel.x) - 0.5;
    let mottled = noise(atlas, 25u, 28u);
    let speck = noise(atlas, 151u, 167u);
    let mottling = noise(atlas, 64u, 51u);

    // Move from atlas to leaf coordinates, with a small margin above and below
    // each leaf.
    let tile = vec2u(atlas * 2.0);
    let quadrant = tile.x + 2u * tile.y;
    if (p.organ_flags & 64u) != 0u && all(pixel > vec2u(0)) && all(pixel <= vec2u(5u * p.size / 128u)) {
        // A white spot beside the first leaf's stalk, for the solid fruit of
        // `flora_sprig_harvest.wesl` and the heads of `flora_sprig_heads.wesl`. They bring
        // their own colours.
        return Texel(vec4f(1), vec3f(1.0, 0.51, 0.0), 0.0);
    }
    if p.close!=0u && p.cover_leaf>=3u && quadrant<select(2u,3u,p.cover_leaf==3u) {
        return native_leaf(quadrant,fract(atlas*2.0),vec2f(pixel%(p.size/2u)),size*0.5);
    }
    if quadrant >= 2u && varied_flowers() {
        if p.blossom == ELDER_HEADS {
            return paint_elder(quadrant, fract(atlas * 2.0));
        }
        if p.blossom == PETALS {
            return paint_petal(quadrant, fract(atlas * 2.0));
        }
        if p.blossom == BLOOMS {
            return paint_bloom(quadrant, fract(atlas * 2.0));
        }
        return paint_wattle(quadrant, fract(atlas * 2.0));
    }
    if p.spray.form != 0u && !(blooms && quadrant >= 2u) {
        return paint_spray(quadrant, fract(atlas * 2.0));
    }
    let variant = f32(quadrant);
    let u = fract(atlas.x * 2.0);
    let v = (fract(atlas.y * 2.0) - 0.021) / 0.958;
    let across = 2.0 * u - 1.0 + midrib_shift(v, variant, tile.x);
    let f = saturate((v - petiole) / blade_length);
    let x = abs(across);
    let side = sign(across);
    let at = Point(variant, f, across, x, side);

    let blade_width=outline_width(f,v,x,side,variant,bend,speck);
    var outline=blade_width.x;
    var lateral=blade_width.y;
    if p.oak!=0u {
        let lobes=oak_lobes();
        outline=oak_outline(at,lobes.x,lobes.y);
        if p.english_oak!=0u {
            lateral=f-0.12*x+(0.17*side+0.083*variant+0.074*sin(16.0*f+variant))/ribs;
        }
    }
    outline=trimmed(outline,f,side);

    let rib = exp(-x * 66.0);
    let flower = blooms && quadrant >= 2u;
    var cover: Cover;
    var petal_tint = 0.0;
    var pollen = 0.0;
    if flower {
        let stem = x < stem_width && v >= 0.0 && v < 0.49;
        let organ = paint_organ(across, v, f, variant, stem, rib, grain, speck);
        cover = Cover(organ.inside, organ.vein);
        petal_tint = organ.tint;
        pollen = organ.pollen;
    } else {
        let stem = x < stem_width && v >= 0.0 && v < 0.49;
        // The oak's basal lobes part where they meet the petiole.
        let notched = p.english_oak!=0u && !stem && f < 0.042 * exp(-x * 7.0);
        cover.inside = ((f > 0.0 && f < 1.0 && x < outline) || stem) && !notched;

        let along = lateral * ribs;
        let dist = abs(along - round(along));
        let network = abs(sin(lateral * 142.0 - 31.0 * x + speck * 0.76 + 1.7 * mottling));
        cover.vein = rib
            + 0.73 * exp(-dist * 23.0) * (1.0 - 0.78 * x)
            + 0.23 * exp(-network * 9.0);
        if p.shape==2u || p.shape==3u || (p.shape==12u && p.leaf_lobes>0.0) {
            let blade=maple(across,f,variant,speck,network);
            cover.inside=stem || (f>0.0 && f<1.0 && blade.x>0.0);
            cover.vein=blade.y;
        }
        if p.form==14u || p.organ==7u {
            let pointed=(p.traits&8u)!=0u;
            let vertical=(f-0.24)*select(1.27,1.46,pointed);
            let rim=heart_rim(atan2(across,vertical),x,pointed);
            cover.inside=stem || (f>0.0 && f<1.0 && length(vec2f(across,vertical))<rim);
            if p.form==14u && p.apex>0.0 {
                cover.inside=stem||(f>heart_notch(x) && x<tailed_width(f));
            }
        }
        if p.shape==5u || p.organ==15u || ((p.traits&16777216u)!=0u && (p.shape==12u || p.petiolule>0.0)){
            let result=palmate(across,f,stem);
            cover=Cover(result.inside,result.vein);
        }
        if p.shape==4u || p.organ==5u || p.organ==13u || p.pinnae>0.0 || (p.traits&2048u)!=0u {
            let result=leaflet(x,v,side,variant);
            cover=Cover(result.inside,result.vein);
        }
        if p.pinnules.half>0.0 {
            let result=pinnules(x,f,v,side,variant);
            cover=Cover(result.inside,result.vein);
        }
        if (p.traits&TOOTHED)!=0u {
            let spot=toothed_spot(x,v,side,variant,atlas);
            cover=Cover(spot.inside,spot.vein);
        }
        if (p.traits&BLUNT_LOBES)!=0u {
            let spot=lobed_spot(across,v,variant,atlas);
            cover=Cover(spot.inside,spot.vein);
        }
        if p.form==13u {
            let basal=0.048+0.22*x+0.65*x*x;
            cover.vein=max(cover.vein,0.93*exp(-abs(f-basal)*86.0));
        }
        if p.form==21u && f>0.965-0.093*exp(-x*11.0) {cover.inside=false;}
        if !stem && f<max(p.basal_notch*exp(-x*5.0),native_foot(x)) {cover.inside=false;}
        if eaten(across,f,variant) {cover.inside=false;}
        if p.cleft>0.0 {
            // One blade with two round lobes. Its ribs spread from the stalk.
            let edges=cleft_edges(x);
            cover.inside=(stem && f<0.3) || (f>edges.x && f<edges.y);
            cover.vein=exp(-abs(sin(10.0*atan2(x,(f-0.16)*1.8)))*14.0);
        }
        if f>1.0-tip_split()*exp(-x*5.0) {cover.inside=false;}
        if p.venation!=0u {
            cover.vein=vein_pattern(across,f,outline,ribs,speck);
        } else if (p.traits&BASAL_RIBS)!=0u {
            // Strong ribs on both sides of the central vein, from the base to the tip.
            let arch=positive_pow(sin(PI*f),0.78);
            let inner=exp(-abs(x-0.39*arch)*69.0);
            let outer=exp(-abs(x-0.73*arch)*54.0);
            cover.vein=(0.36*cover.vein+rib+inner+0.81*outer)*p.vein_width;
        } else if p.vein_width != 1.0 {
            cover.vein = positive_pow(cover.vein, 1.0 / p.vein_width);
        }
    }
    // A transparent texel at every edge keeps neighbouring quadrants out of the
    // alpha test at every resolution.
    let border = 2.0 / size;
    let visible = cover.inside && u >= border && u <= 1.0 - border && v > 0.0 && v < 1.0;

    let freckles =
        ease(saturate((0.47 * mottled + 0.38 * mottling + 0.15 * speck - 0.69) * 12.0)) * p.spots;
    let edge = saturate((x - outline + 0.065) * 14.0) * 0.08;
    let vein = cover.vein * p.veins;
    let mottle = 0.136 * (mottled - 0.5)
        + 0.092 * (mottling - 0.5)
        + 0.053 * (speck - 0.5)
        + 0.048 * grain;
    var height = 0.093 * (1.0 - x) + 0.059 * vein + 0.165 * mottle - 0.031 * freckles
        + 0.01 * sin(45.0 * x + f * 15.0);

    // How far the colour moves from the leaf to the tip colour. On a flowering
    // plant the tip colour belongs to the petals.
    var blend = saturate(petal_tint + 0.36 * v + 0.24 * vein + 0.07 * variant + 0.43 * mottle + edge);
    if blooms {
        blend = select(0.055 * blend, 0.96 + 0.04 * blend, flower);
    }
    var occlusion = 0.81 + 0.18 * f - 0.19 * freckles;
    var rough = p.leaf_roughness - 0.12 * vein + 0.12 * grain + 0.15 * freckles;
    var value = 0.82 + 0.18 * f + mottle + 0.226 * vein - 0.25 * freckles;
    if (p.traits & (TOOTHED | BLUNT_LOBES)) != 0u && !flower {
        // The veins are pale and thin, at the bottom of shaded grooves.
        var spot: ToothedSpot;
        if (p.traits & TOOTHED) != 0u {
            spot = toothed_spot(x, v, side, variant, atlas);
        } else {
            spot = lobed_spot(across, v, variant, atlas);
        }
        height = spot.height - 0.031 * freckles;
        occlusion = 1.0 - 0.45 * spot.groove - 0.19 * freckles;
        rough = p.leaf_roughness + 0.12 * grain;
        value = 1.0 + mottle + 0.24 * vein - 0.24 * spot.groove - 0.25 * freckles;
    }

    var colour = mix(p.leaf, p.tips, blend);
    if flower {
        if fruit() {
            let d = saturate(length(vec2f(across, (f - 0.54) * 2.19)));
            let bulge = sqrt(1.0 - d*d);
            value *= 0.42 + 0.58 * bulge;
            height += 0.5 * bulge;
            rough = 0.44 + 0.07 * grain;
        }
        colour = pigment(colour, across, v, f, variant, vein, speck, pollen);
    } else if p.gum_wax > 0.0 {
        let wax = p.gum_wax * (0.57 + 0.37 * mottled + 0.11 * variant);
        rough += 0.17 * wax;
        colour = mix(colour, vec3f(0.53, 0.64, 0.68), wax);
    } else if p.marble > 0.0 {
        // Pale islands between the veins.
        let islands = ease(saturate((0.55 * mottled + 0.45 * mottling - 0.43) * 7.0));
        colour = mix(colour, 1.12 * p.tips, p.marble * islands * saturate(1.0 - 1.2 * vein));
    }
    if (p.organ_flags & 32u) != 0u { rough *= 0.63; }
    // Fade broad leaves toward a pale atlas so the vertex pigments can
    // turn amber. Keep the original colours on blossom quadrants.
    if p.autumn>0.0 && !flower {
        let age = smoothstep(0.0,1.0,0.61 + mottle*9.0 + (f-0.65)*0.67 + 0.38*x - 1.65*vein);
        let fade = vec3f(0.91,1.19,1.19) + vec3f(0.12,-0.46,-0.61)*age;
        let parchment = vec3f(0.94,0.88,0.69)*(0.93+0.17*blend+mottle)*fade;
        colour = mix(colour,parchment,smoothstep(0.0,0.32,p.autumn));
    }
    if p.marks != 0u && !flower {
        let mark = leaf_mark(x, side, f, outline, variant);
        colour = mix(colour, mark.tint, mark.amount) * mark.light;
    }
    colour = mix(colour, RUST_COLOUR, freckles * 0.84);
    let dry = vec3f(p.pinnules.dry_red, p.pinnules.dry_green, p.pinnules.dry_blue);
    if quadrant == 2u && any(dry > vec3f(0.0)) {
        colour = dry * (0.8 + 0.4 * blend);
    }

    return Texel(
        vec4f(saturate(value * colour), select(0.0, 1.0, visible)),
        vec3f(saturate(occlusion), saturate(rough), 0.0),
        height,
    );
}

// Offset of the central vein at height `v` in a leaf image in column 0 or 1.
// Positive values shift it left. One unit is half the image width.
fn midrib_shift(v: f32, variant: f32, column: u32) -> f32 {
    let bend = setting(p.leaf_bend, 0.0);
    let sweep = select(-1.0, 1.0, column == 1u);
    return sin(v * PI) * (0.035 * sin(v * 4.0 + variant * 3.0) + bend * sweep * select(1.0,0.39,(p.traits&1u)!=0u && column==0u));
}

// Adjust the distance from the central vein to one edge at fraction `f` along the leaf.
// The recipe controls the teeth, taper, asymmetry and sharpness of the tip.
fn trimmed(width: f32, f: f32, side: f32) -> f32 {
    var outline=width;
    if p.drip_tip>0.0 {
        let narrow=saturate((1.0-f)/p.drip_tip);
        outline*=0.27+0.73*ease(narrow);
    }
    outline+=edge_offset(f*setting(p.leaf_teeth,12.0)+0.19*side);
    outline*=1.0+p.taper*(f-0.5)+side*p.asymmetry*sin(PI*f);
    if p.apex>0.0 {outline*=1.0-0.91*saturate((f-1.0+p.apex)*2.0/p.apex);}
    return min(0.974,outline);
}

// Distance from the top of the stalk to the edge of a heart-shaped leaf, in the direction
// `a` from its central vein. `x` is how far the edge is from that vein.
fn heart_rim(a: f32, x: f32, pointed: bool) -> f32 {
    let teeth=max(0.0,p.leaf_teeth);
    let margin=select(0.024*sin(a*teeth*2.0),edge_offset(a*teeth/PI),p.margin!=0u);
    if (p.traits&32768u)!=0u {
        return 0.69+0.13*cos(a)+0.25*exp(-x*7.0)+0.195*exp(-abs(abs(a)-1.1)*4.3)+margin;
    }
    // Two shallow corners at the shoulders of the leaf.
    let corners=select(0.0,0.085*exp(-abs(abs(a)-0.95)*7.0),(p.traits&ANGLED)!=0u);
    if pointed {
        return 0.68+0.32*cos(a)-0.121*cos(3.0*a)+0.214*exp(-x*5.0)+margin*(1.0-exp(-x*8.0))+corners;
    }
    return 0.68+0.38*cos(a)-0.19*cos(3.0*a)+0.077*exp(-x*16.0)+margin+corners;
}

// Lowest and highest points of a leaf with two round lobes, as fractions along the leaf,
// at distance `x` from its central vein.
fn cleft_edges(x: f32) -> vec2f {
    let lobe=(x-CLEFT_LOBE.x)/CLEFT_LOBE.y;
    let round=sqrt(max(0.0,1.0-lobe*lobe));
    return vec2f(0.51-0.5*round,min(0.51+0.48*round,1.0-p.cleft*exp(-x*6.0)));
}

// Depth of the notch at the tip of the leaf, from 0 to 1.
fn tip_split() -> f32 {
    return select(p.split_tip,0.27,p.form==18u && p.split_tip==0.0 && p.cleft==0.0);
}

// Half-width of a heart-shaped leaf that narrows to a long tip, at fraction `f`.
fn tailed_width(f: f32) -> f32 {
    let narrow=1.0-0.7*p.apex;
    let lower=saturate(f/narrow);
    let width=0.92*positive_pow(sin(PI*lower),0.49)*(1.36-0.86*lower)+0.078*f;
    let tip=0.078*(1.0-f)/(1.0-narrow);
    return select(tip,width,f<narrow);
}

// Lower edge of the same leaf at distance `x` from the central vein.
fn heart_notch(x: f32) -> f32 {
    return 0.023+0.117*exp(-x*6.0);
}

// Number of rounded lobes per side and depth of the gaps between them (0 to 1).
fn oak_lobes() -> vec2f {
    return vec2f(
        setting(p.leaf_lobes,select(4.0,5.0,p.oak==2u)),
        setting(p.lobe_depth,select(select(0.46,0.54,p.oak==3u),0.57,p.oak==2u)),
    );
}

// Position along the lobes on one edge. Whole numbers mark lobe centres,
// and halfway points mark the deepest part of each gap.
fn oak_phase(at: Point, lobes: f32) -> f32 {
    let f = at.f;
    let side = at.side;
    let variant = at.variant;
    return (f - select(0.12,0.182,p.oak==2u) * at.x) * lobes
        + 0.17 * side
        + 0.074 * sin(16.0 * f + variant)
        + 0.083 * variant
        + 0.053 * sin(f * 27.0 + 1.3 * side)
        + 0.036 * side * sin(f * 11.0 + variant);
}

// Distance from the central vein to the oak leaf edge. The lobes lean towards
// the tip and the gaps on opposite sides are staggered.
fn oak_outline(at: Point, lobes: f32, depth: f32) -> f32 {
    return oak_width(at, oak_phase(at, lobes), depth);
}

// Returns the same width as `oak_outline` for a known position in the lobe pattern.
fn oak_width(at: Point, phase: f32, depth: f32) -> f32 {
    let f = at.f;
    let side = at.side;
    let variant = at.variant;
    let d = abs(phase - round(phase)) * 2.0;
    let wave = select(positive_pow(1.0 - d * d, 0.65),positive_pow(1.0-d,0.79)+0.176*sin(3.9*PI*d)*sin(PI*d),p.oak==2u);
    var outline = positive_pow(sin(f * PI), 0.43)
        * (0.73 + 0.32 * f)
        * (1.0 - depth + depth * wave);
    outline *= 1.0
        + 0.057 * sin(11.0 * f + side + variant)
        + 0.038 * sin(23.0 * f + side * 2.0);
    if p.oak==2u {return outline*(1.0-0.28*pow(f,7.0));}
    if p.oak==3u {
        outline+=0.16*exp(-(f-0.732)*(f-0.732)*63.0);
        return outline*(0.89+0.13*f-0.59*exp(-(f-0.46)*(f-0.46)*162.0));
    }
    if p.english_oak==0u {return outline+0.18*exp(-(f-0.064)*(f-0.064)*490.0);}
    // The first pair of lobes turns back around the short petiole.
    let ear = (f - 0.055 - 0.012 * side) / 0.062;
    return min(0.974, max(outline, 0.43 * sqrt(max(0.0, 1.0 - ear * ear))));
}

fn setting(value: f32, species_value: f32) -> f32 {
    return select(value, species_value, value == UNSET);
}

// `pow` for bases that reach zero, such as `sin(PI * f)` at either end of a
// blade. In `f32` that sine is slightly negative at the tip, and WGSL leaves
// `pow` undefined below zero and imprecise at it.
fn positive_pow(base: f32, exponent: f32) -> f32 {
    return pow(max(base, 1e-12), exponent);
}

fn ease(x: f32) -> f32 {
    return x * x * (3.0 - 2.0 * x);
}
