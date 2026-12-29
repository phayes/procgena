import package::flora_paint_common::{p as paint, noise};
import package::flora_common::{tag,p, axes, vertices, voxel, next_word, rng, signed, UP, PI, radial, unit, emit, Point, Vertex, reserve, deposit_leaf, CARD_SPRIGS, LEAF_SPRIGS, SHOOT_SPRIGS};
import package::flora_drawn_crowns::KANUKA;
import package::flora_organ::{flower_models, varied_flowers, BLOOMS, PETALS};
import package::flora_sprig_organs::organ_length;
import package::flora_trim::stays;
import package::streams::{axis_angle,qmul};
import package::surface::rotate;

var<private> carrier:u32;
// The limb that the leaves grow on, which may have no wood of its own.
var<private> grower:u32;
// Set while placing the second of two cards that cross to show one flower or fruit.
var<private> crossed:bool;
// Set to 1 or 2 before a call of `blade` to give the leaf the first or the second picture, and
// back to 0 to let its number decide, or make it a flower.
var<private> picture:u32;
fn roll_about(v: vec3f, axis: vec3f, angle: f32) -> vec3f {
    return v * cos(angle) + cross(axis,v) * sin(angle) + axis * dot(axis,v) * (1.0 - cos(angle));
}

struct Blade {
    base: vec3f,
    dir: vec3f,
    side: vec3f,
    size: f32,
    width: f32,
    normal: vec3f,
    curl: f32,
    tile: u32,
    colour: vec3f,
    twig: bool,
    blossom: bool,
}

fn position(b: Blade, x: f32, y: f32) -> vec3f {
    if p.s.arc_second>0.0 && !b.blossom {return on_arc(b,x,y);}
    var pos = b.base + b.size * (b.dir * y + b.side * (b.width * x));
    // Cards that show a whole branch stay flat. The leaves of a sprig curl.
    if p.s.authored_card!=0u && p.sprigs==0u {return pos;}
    if b.twig {
        let lift = b.width * y * (abs(x) * (0.32 + p.leaf_fold + p.leaf_cup * y) + p.leaf_twist * x);
        pos += unit(cross(b.side,b.dir)) * (b.size * (lift - p.leaf_curl * y * y));
    } else {
        if !b.blossom {
            let lift = b.width * (p.leaf_fold * abs(x) + p.leaf_cup * x*x * (0.5 + y)
                + p.leaf_twist * x*y + edge_wave(b, x, y)) - p.leaf_curl * y*y;
            pos += b.normal * (b.size * lift);
        }
        pos.y += b.size * (abs(x)*b.width*(0.21+0.1*y)-y*b.curl+sin(PI*y)*(0.087+b.curl*0.22));
    }
    return pos;
}

// The same as `position` for a long leaf that bends down in an arc, which tightens towards its
// tip. Its sides rise, so that it makes a channel.
fn on_arc(b: Blade, x: f32, y: f32) -> vec3f {
    let turn = select(p.s.arc_first, p.s.arc_second, b.tile % 2u == 1u);
    let up = unit(cross(b.side, b.dir));

    // Add up short steps along the middle of the leaf.
    let steps = 8u;
    var middle = b.base;
    for (var i = 0u; i < steps; i++) {
        let angle = turn * pow(max(1e-6, y * (f32(i) + 0.5) / f32(steps)), 1.35);
        middle += (b.dir * cos(angle) - up * sin(angle)) * (b.size * y / f32(steps));
    }
    let angle = turn * pow(max(1e-6, y), 1.35);
    let across = b.size * b.width * x;
    let lift = abs(across) * p.s.arc_fold * (1.0 - 0.5 * y);
    return middle + b.side * across + (up * cos(angle) + b.dir * sin(angle)) * lift;
}

// How far the crisped edge of some leaves rises and falls, as a fraction of the leaf's half
// width. The two edges are out of step.
fn edge_wave(b: Blade, x: f32, y: f32) -> f32 {
    let phase = 2.4 * f32(b.tile) + select(0.0, 1.6, x < 0.0);
    return paint.wave * x * abs(x) * sin(22.0 * y + phase);
}

// TreeGen samples fract(id * 0.61803398875). Fixed point prevents f32 from
// losing the low bits of the fraction on large crowns.
fn keep_leaf(id: u32) -> bool {
    if p.lod == 0u { return true; }
    let rank = id * 2654435769u + u32(f32(id) * 0.497682);
    return rank < select(1407249242u, 546456924u, p.lod >= 2u);
}

fn expand(b: Blade, id: u32, support:vec3f) {
    deposit_leaf(position(b, -1.0, 0.0));
    if !keep_leaf(id) { return; }
    let card=p.s.authored_card!=0u;
    let rows = select(1u, 2u, !card && p.close != 0u && p.lod == 0u);
    let columns = select(1u, 2u, !card && p.lod == 0u);
    let scale = select(select(1.61574641, 2.42674246, p.lod >= 2u), 1.0, p.lod == 0u);
    let start = reserve(rows * columns * 6u);
    let tile = vec2f(f32(b.tile % 2u), f32(b.tile / 2u));
    // At lower detail a folded leaf loses the crease along its middle. Lower its raised foot
    // corners, so that the leaf still meets its stalk.
    var foot = b.base;
    if columns == 1u && !card && p.conifer == 0u {
        foot = 0.5 * (position(b, -1.0, 0.0) + position(b, 1.0, 0.0));
    }
    for (var i = 0u; i < rows * columns * 6u; i++) {
        let corner = array<vec2u, 6>(
            vec2u(0,0), vec2u(1,0), vec2u(1,1),
            vec2u(0,0), vec2u(1,1), vec2u(0,1)
        )[i % 6u];
        let cell = i / 6u;
        let x = 2.0 * f32(cell % columns + corner.x) / f32(columns) - 1.0;
        let y = f32(cell / columns + corner.y) / f32(rows);
        let original = position(b,x,y);
        let pivot = select(foot, b.base, y > 0.0);
        var pos = b.base + (original - pivot) * scale + support*(1.0-0.35*y);
        let fold = x * (select(0.41,0.29,b.twig) + p.leaf_fold + p.leaf_cup*y) + p.leaf_twist*y;
        var normal = unit(b.normal + b.side*fold + b.dir*((y-0.5)*0.38));
        var uv = (tile + vec2f(0.5+x*0.495,0.005+y*0.99))*0.5;
        if card {
            // Hold the tip edge still as lower detail widens the spray.
            pos+=b.dir*b.size*(1.0-scale);
            normal=unit(cross(b.side,b.dir)*0.1+(pos-b.base));
            uv=vec2f(0.5+0.5*x,1.0-y);
        }
        emit(start+i, 2u, id, Point(pos,normal,b.colour,uv,2u));
        // Lighting is evaluated before the surviving blades are enlarged.
        if start+i < arrayLength(&vertices) {
            vertices[start+i].padding.x = voxel(original);
        }
    }
}

// Length in metres of the branch that a leaf card shows, before each card's own scale.
fn card_length() -> f32 {
    return select(paint.shoot_length, p.s.blade_length, p.s.authored_card != 0u);
}

// Whether picture `tile` shows a flower, fruit or cone instead of leaves.
fn organ_tile(tile: u32) -> bool {
    return (paint.blooms != 0u || paint.blossom == BLOOMS) && tile >= 2u;
}

// Length in metres of the model that takes the place of picture `tile`.
fn model_length(tile: u32) -> f32 {
    return select(organ_length(), card_length(), p.sprigs == CARD_SPRIGS && !organ_tile(tile));
}

// Notes where a model takes the place of card `id`. The list of cards is bound in
// place of the plant's vertices, with one entry per card. `gather_cards` in
// `flora_sprigs.wesl` turns the entries into placements.
fn record_card(id: u32, base: vec3f, dir: vec3f, side: vec3f, size: f32, tile: u32, colour: vec3f) {
    if id >= arrayLength(&vertices) {
        return;
    }
    // Turn +X to the card's direction, then roll about it so that +Y follows the
    // side of the card that faces up. Leaves that hang almost straight down are turned
    // over, so that they bow outwards.
    let heading = qmul(axis_angle(UP, atan2(-dir.z, dir.x)), axis_angle(vec3f(0, 0, 1), asin(clamp(dir.y, -1.0, 1.0))));
    let across = side * select(-1.0, 1.0, (cross(side, dir).y >= 0.0) != (p.sprigs == LEAF_SPRIGS && dir.y < -0.7));
    let roll = atan2(-dot(across, rotate(heading, UP)), dot(across, rotate(heading, vec3f(0, 0, 1))));
    let rotation = qmul(heading, axis_angle(vec3f(1, 0, 0), roll));

    // Where flowers have several shapes, choose one by the card's number. The pictures of
    // flowers with petals may stand for different parts, so keep to the card's own.
    var model = tile;
    if varied_flowers() && paint.blossom != PETALS && organ_tile(tile) {
        model = 2u + ((id * 2654435761u) >> 16u) % flower_models();
    }

    vertices[id] = Vertex(
        base, 1u + model, rotation.xyz, id, colour, carrier,
        vec2f(rotation.w, size / model_length(tile)), vec2u(carrier - 1u, 0u),
    );
}

// Colour factor for the leaves of shoot `id`, which are brighter and yellower the closer
// it grows to the end of a wand.
fn fresh_tint(id:u32) -> vec3f {
    let young=p.s.new_growth*smoothstep(0.5,1.0,axes[id].t)*f32(p.s.wand);
    return mix(vec3f(1),vec3f(3.6,2.5,1.0),young);
}

// The factor for the leaves that `blade` adds.
var<private> leaf_tint:vec3f=vec3f(1);

fn linear_colour(c:vec3f) -> vec3f {
    return select(pow((c+0.055)/1.055,vec3f(2.4)),c/12.92,c<vec3f(0.04045));
}

// The atlas fades toward parchment in sRGB. Divide out the resulting
// linear colour when moving autumn pigments into the vertex tint.
fn autumn_tint(base:vec3f,roll:f32,tint:vec3f,shade:f32,bloom:bool) -> vec3f {
    let weight=smoothstep(0.0,0.32,paint.autumn);
    var green=mix(p.leaf_colour,p.tip_colour,select(0.30,0.015,bloom));
    if p.sprigs==CARD_SPRIGS {
        // Forked twigs are painted in the colours of the card they replace.
        green=mix(linear_colour(paint.leaf),linear_colour(paint.tips),0.30);
    }
    let srgb=select(1.055*pow(green,vec3f(1.0/2.4))-0.055,12.92*green,green<vec3f(0.0031308));
    let atlas=linear_colour(mix(srgb,vec3f(0.94,0.88,0.69),weight));
    let gold=linear_colour(vec3f(232,184,46)/255.0);
    let late=linear_colour(paint.autumn_colour);
    let q=base/p.height;
    let outer=min(1.0,length(vec2f(q.x-p.lean*q.y,q.z))/p.spread);
    let high=clamp((q.y-p.start)/(1.0-p.start),0.0,1.0);
    let mottling=noise(q.xy+q.z*vec2f(0.41,0.57),5u,5u);
    let cluster=noise(q.zy+q.x*vec2f(-0.55,0.3),17u,15u);
    let exposure=0.32*high+0.16*outer+0.38*mottling+0.2*cluster;
    let onset=clamp(0.99-exposure-(roll-0.5)*0.13,0.105,0.77);
    let t=paint.autumn-onset;
    let dry=smoothstep(0.35,0.76,t);
    let ochre=mix(gold,late,smoothstep(0.04,0.37,t+(cluster-0.5)*0.18));
    let colour=mix(ochre,gold,0.16*(1.0-dry)*(1.0-roll*0.7))*shade*(0.85+0.21*roll)*(1.0-dry*0.41);
    let value=mix(tint*green,colour,smoothstep(-0.09,0.12,t))/max(vec3f(0.001),atlas);
    return value-weight*max(vec3f(0),value-1.0);
}

fn blade(state: ptr<function,u32>, id: u32, base: vec3f, dir: vec3f, side: vec3f,
    span: f32, width: f32, cluster: vec3f, tint: f32, flower: u32, support:vec3f) {
    var organs=p.seed+4127u+0x6d2b79f5u*id;
    let custom=picture==0u && p.s.organ==10u && rng(&organs)<p.s.organ_density;
    let blossom = flower >= 2u || custom;
    if p.s.leafless>0.0 && !blossom {
        // The tree goes without this leaf while it flowers. Take its random numbers anyway,
        // so that its neighbours stay in place.
        var shed=p.seed+9973u+0x6d2b79f5u*id;
        if rng(&shed)<p.s.leafless {
            *state+=3u*0x6d2b79f5u;
            return;
        }
    }
    var size=span;
    let twig = p.conifer != 0u && !blossom;
    var normal = unit(unit(base + dir * (size * 0.58) - cluster) + UP * 0.65 + dir * 0.32);
    if twig {
        normal = unit(unit(cross(side,dir))*0.43 + UP*0.77 + dir*0.29);
        if p.s.burst!=0u {
            // Shade the tufts of one bough together, as a rounded cushion.
            normal = unit(normal*0.45 + unit(base+dir*(size*0.58)-cluster)*0.5 + UP*0.3);
        }
    }
    let shade = (0.945 + signed(state) * select(0.22,0.074,twig))*tint;
    let ratio = (select(0.06,0.25,twig) + rng(state)*select(0.63,0.23,twig))*p.variation;
    let bloom = p.s.organ!=0u;
    let mean = max(vec3f(0.012), mix(p.leaf_colour,p.tip_colour,0.3));
    var colour = min(vec3f(4.2),mix(p.leaf_colour,p.tip_colour,ratio)/mean)*shade;
    if bloom { colour = vec3f(shade*(1.0+(ratio-0.3)*0.45)); }
    else if twig {
        // Needles on one tree share a hue. A full mix with the tip colour would turn
        // half of a blue conifer brown.
        colour=mix(vec3f(dot(colour,vec3f(0.2126,0.7152,0.0722))),colour,0.22);
    }
    if !blossom { colour *= leaf_tint; }
    // The picture of a dead fern leaflet has all of its colour.
    if p.s.fern.dead>0u && picture==3u {colour=vec3f(tint);}
    let roll = rng(state);
    let curl = (roll * 2.0 - 1.0) * 0.12 + 0.085;
    var tile = id % select(4u,2u,bloom || p.organ_none != 0u);
    var w = width;
    if picture>0u {tile=picture-1u;}
    if blossom {tile=flower;}
    if custom {
        tile=2u+id%2u;
        w=select(0.5,0.294,p.s.cone!=0u);
        // Kanuka's flowers open along whole leafy shoots.
        size*=p.s.organ_size*select(1.0,p.s.twig_span,p.s.drawn==KANUKA);
    }
    if p.s.organ==1u && p.bush==0u && p.s.cane==0u && p.s.axillary==0u {
        var chance:f32;
        if p.s.bloom_scale==1.0 {chance=rng(state);} else {chance=rng(&organs);}
        if chance<p.s.bloom {tile=2u+id%2u; w=0.52; size*=p.s.bloom_scale;}
    }
    if p.s.organ==2u || p.s.organ==3u {
        let magnolia=p.s.organ==3u;
        let chance=select(select(0.16,0.67,tint>1.02),select(0.035,0.23,tint>1.03),magnolia);
        if rng(state)<chance {tile=2u+id%2u; size*=select(0.83,1.23,magnolia);}
    }
    if twig { tile = min(3u,u32(roll*select(4.0,2.0,p.organ_none != 0u || p.s.organ>=10u))); }
    if p.s.twig_style!=0u && tile<2u && !blossom {
        size*=p.s.twig_span*p.s.twig_leaf;
        if p.sprigs==0u {
            // Cards have no twiglets. Fill the crown with larger leaves instead.
            size*=sqrt(p.s.twig_span);
        }else{
            // The first picture is a single leaf, and the others are twiglets.
            var twiglet=p.seed+93133u+0x6d2b79f5u*(id-1u);
            tile=0u;
            if id>0u && rng(&twiglet)<p.s.twig_chance {
                tile=1u+id%select(3u,1u,bloom || p.organ_none!=0u);
                size/=p.s.twig_leaf;
                w=0.42;
            }
        }
    }
    if p.s.authored_card!=0u {
        // The painted card already carries leaf and twig colour. Use the
        // recipe tint directly, without normalising it to a generated atlas.
        colour=mix(p.leaf_colour,p.tip_colour,ratio)*shade;
    }
    if flower==1u {colour*=vec3f(2.27,0.63,0.44);}
    if paint.autumn>0.0 && !twig && !blossom && !(bloom && tile>=2u) {
        colour=autumn_tint(base,roll,colour,shade,bloom);
    }
    var kind=select(7u,8u,twig);
    if blossom || (bloom && tile>=2u) {
        kind=select(9u,10u,flower==3u);
        if paint.organ==2u || paint.organ==3u || (paint.organ_flags&1u)!=0u {kind=16u;}
        if paint.organ==4u {kind=17u;}
    }
    if p.s.palm!=0u {kind=select(13u,11u,p.s.fan+p.s.traveller!=0u);}
    if p.s.authored_card!=0u {kind=14u;}
    if !stays(grower,base) {return;}
    if p.sprigs!=0u {
        // A shoot's sprig already holds its leaves, and a rounded model needs one
        // copy where two crossed cards stood.
        if !crossed && (p.sprigs!=SHOOT_SPRIGS || flower>=2u) {
            deposit_leaf(base);
            record_card(id,base,dir,side,size,tile,colour);
        }
        return;
    }
    tag(kind,id,carrier,1.0);
    expand(Blade(base,dir,side,size,w,normal,curl,tile,colour,twig,blossom),id,support);
}
