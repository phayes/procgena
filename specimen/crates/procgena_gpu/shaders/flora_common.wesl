// Shared compute ABI for seeded growth, tessellation and canopy shading.
// The host supplies recipe values only. Axis ids are stable at every LOD.
import package::flora_form::Wood;
import package::flora_trim::{Cut, is_pruned, prune, prune_normal};
import package::surface::{PI, UP, unit, Point};
import nibe_gpu::bits::float::ordered::encode_ordered_vec3f;

// Values of `Settings::sprigs`, which says what each sprig models: nothing (0), a
// whole shoot with its leaves, one of the small branches that a card shows, or a
// single leaf.
const SHOOT_SPRIGS=1u;
const CARD_SPRIGS=2u;
const LEAF_SPRIGS=3u;

struct Settings {
    seed:u32, branches:u32, forks:u32, shoots:u32,
    axis_count:u32, stride:u32, lod:u32, close:u32,
    bush:u32, fir:u32, conifer:u32, native_fir:u32,
    narrow:u32, swept:u32, shape_bloom:u32, organ_native:u32,
    organ_none:u32, sparse:u32, arrangement:u32, whorl_size:u32,
    ringed:u32, bands:u32, fern:u32, extra:u32,
    height:f32, radius:f32, spread:f32, lean:f32,
    flare:f32, bend:f32, twist:f32, lift:f32,
    trunk_noise:f32, trunk_noise_scale:f32, trunk_smooth:f32, tip_radius:f32,
    droop:f32, start:f32, irregularity:f32, density:f32,
    leaf_width:f32, leaf_spacing:f32, leaf_size:f32, spacing:f32,
    shoot_length:f32, variation:f32, leaf_fold:f32, leaf_cup:f32,
    leaf_twist:f32, leaf_curl:f32, lateral:f32, buds:f32,
    bark_scale:f32, twig_smooth:f32, bark_transition:f32, weathering:f32,
    factor:f32, sprigs:u32, pinnule_rows:u32, organ_detail:u32,
    leaf_colour:vec3f, tip_colour:vec3f, young:vec3f,
    surface_roots:f32, groove_scale:f32, groove_depth:f32, grain_lean:f32,
    scars:f32, bark_type:u32, frond_width:f32, frond_arch:f32,
    unfurl:f32, variant:u32, cap_tips:u32, grounded:u32, planes:u32,
    density_hi:f32, density_lo:f32, shrub_hi:f32, shrub_lo:f32, fork_hi:f32, fork_lo:f32,
    plant:array<vec4u,8>,
    // Each grid size stores the number of sides around a limb and segments along it.
    grid_counts:array<vec2u,146>,
    s:Wood,
    cut:Cut,
}
struct Axis {
    points:array<vec4f,145>,
    parent:u32, t:f32, radius:f32, segments:u32,
    sides:u32, level:u32, phase:f32, end:f32,
    cluster:vec3f, light:f32,
    spray:f32, flower_angle:f32, bells:u32, bud_seed:u32,
    leaf_seed:u32, leaf_base:u32, leaf_count:u32, ordinal:u32,
    // Size of the leaves of the spray, and how far along the axis they start.
    leaf_scale:f32, leaf_start:f32,
    // How a root that carries the tree meets the ground: a value of `RISING` or `FALLING`,
    // or 0 for any other axis.
    landing:u32,
    // Share of the axis that its rings cover, and the number of rings above the first one. Only
    // the trunk of a cut tree has a share below 1, and only trunks set the number.
    reach:f32,
    // Colour of the wood at both ends, as multiples of the colour of the bark.
    tint_foot:vec3f, rows:u32, tint_tip:vec3f,
    saw:Saw,
}
// Where a limb was cut. Rings count from the limb's first one, those of its collar included.
struct Saw {
    // The cut faces along `normal` and passes through `centre`, where the limb had this radius
    // and direction. `state` is `WHOLE`, `SAWN` or `GONE` from `flora_trim.wesl`.
    normal:vec3f, state:u32,
    centre:vec3f, radius:f32,
    axis:vec3f,
    // The last ring that the cut touched.
    high:f32,
    // The rings above `base` slide down onto the cut. The limb now ends with ring `top`.
    base:u32, top:u32,
    // How far along the axis the wood ends, from 0 to 1.
    end:f32,
    // Set for a stilt that was cut free of the stem. Its rings count from the ground.
    turned:u32,
    // Where the end shows its wood in the atlas of cuts: the middle, the radius and the turn.
    face:vec4f,
}
// An axis that starts in the ground.
const RISING=1u;
// An axis that ends in the ground.
const FALLING=2u;
struct Vertex {
    position:vec3f, part:u32, normal:vec3f, instance:u32,
    colour:vec3f, material:u32, uv:vec2f, padding:vec2u,
}
// Slot zero is the pinned specimen origin. Each growth axis owns slot
// id+1 even if a lower level drops its geometry. Axes use world-aligned
// rest frames, so translation alone gives the bind and its inverse.
struct Bone {
    origin:vec3f, parent:u32,
    tangent:vec3f, kind:u32,
    local:vec3f, rest:f32,
    inverse:vec3f, along:f32,
}
var<private> skin_tag:vec2u;
fn tag(kind:u32,source:u32,joint:u32,weight:f32){
    skin_tag=vec2u(source,(kind<<24u)|(u32(round(255.0*clamp(weight,0.0,1.0)))<<16u)|joint);
}
// Conditions operate on the evaluated mesh. All joints must undergo the
// same transformation as the surface, including the entire root plate.
const UPROOTED=9u;
// How far an uprooted plant turns around the Z axis as it falls, in radians.
const FALL=-1.32;
fn rotate_fallen(v:vec3f)->vec3f {
    let c=cos(FALL);
    let s=sin(FALL);
    return vec3f(v.x*c-v.y*s,v.x*s+v.y*c,v.z);
}
fn topple(v:vec3f)->vec3f {
    var q=rotate_fallen(v);
    q.y+=max(0.075*p.height,1.35*p.radius);
    let ground=0.015*p.height;
    if q.y<ground {q.y=ground*exp(q.y/ground-1.0);}
    return q;
}
const SNOW=7u;
// Snow on the upper side of a sprig model. The model stands nearly level, wherever its
// copies are placed.
fn dust(pt:Point,foliage:bool)->Point {
    var out=pt;
    let q=pt.p/p.height;
    let grain=sin(670.0*q.x+190.0*q.z)*cos(360.0*q.z);
    let mask=clamp((pt.n.y+select(-0.24,0.09,foliage)+0.26*grain)*2.6,0.0,1.0);
    let fade=select(vec3f(0.28,0.21,0.145),vec3f(0.095,0.21,0.06),foliage);
    let white=vec3f(1,1,1.07)*(0.95*select(1.31,0.94,foliage));
    out.colour=mix(pt.colour*fade,white,mask);
    return out;
}
fn deposit(pt:Point,foliage:bool)->Point {
    let q=pt.p/p.height;
    let grain=sin(67.0*q.x+19.0*q.z+sin(47.0*q.y))*cos(36.0*q.z+8.0*q.y)+0.38*sin(145.0*q.z+39.0*q.x);
    let frost=p.s.habit==7u;
    var mask=0.68-1.23*q.y+0.57*pt.n.y+0.72*grain+0.24*pt.n.z;
    if frost {mask=(pt.n.y+select(-0.24,0.09,foliage)+0.26*grain)*2.6;}
    mask=clamp(mask,0.0,1.0);
    let thick=mask*select(0.0018,0.0031,frost)*p.height;
    var out=pt;
    if q.y>0.002 {out.p+=thick*vec3f(pt.n.x,max(0.0,pt.n.y),pt.n.z);}
    let light=clamp(0.84+grain*0.13+0.22*q.y,0.0,1.0);
    if frost {
        let fade=select(vec3f(0.28,0.21,0.145),vec3f(0.095,0.21,0.06),foliage);
        let tint=mask*light*select(1.31,0.94,foliage);
        out.colour=pt.colour*(1.0-mask)*fade+vec3f(1,1,1.07)*tint;
    } else {
        out.colour=mix(pt.colour,vec3f(0.51,light*1.55,0.29),mask);
    }
    return out;
}
fn bone(slot:u32,parent:u32,kind:u32,from_:vec3f,to:vec3f,hold:vec3f,rest:f32,t:f32){
    var a=from_;
    var b=to;
    var base=hold;
    if p.fern==0u && is_pruned() {
        a=prune(a);b=prune(b);base=prune(base);
    }
    if p.s.habit==9u && p.fern==0u {
        let pos=topple(a);
        let local=pos-select(topple(base),vec3f(0),parent==0u);
        draw.bones[slot]=Bone(pos,parent,unit(topple(b)-pos),kind,local,rest,-pos,t);
    } else {
        draw.bones[slot]=Bone(a,parent,unit(b-a),kind,a-base,rest,-a,t);
    }
}
struct Draw {
    count:atomic<u32>, instances:u32, first:u32, base:u32, bones:array<Bone>,
}
struct Bounds {
    extrema:array<atomic<u32>,6>, depth:f32, scale:f32,
}
@group(0) @binding(0) var<storage,read> p:Settings;
@group(0) @binding(1) var<storage,read_write> axes:array<Axis>;
@group(0) @binding(2) var<storage,read_write> vertices:array<Vertex>;
@group(0) @binding(3) var<storage,read_write> bounds:Bounds;
@group(0) @binding(4) var<storage,read_write> draw:Draw;
@group(0) @binding(5) var<storage,read_write> density:array<atomic<u32>>;

fn next_word(state:ptr<function,u32>) -> u32 {
    *state += 0x6d2b79f5u;
    var t = *state;
    t = (t ^ (t >> 15u)) * (t | 1u);
    t ^= t + (t ^ (t >> 7u)) * (t | 61u);
    return t ^ (t >> 14u);
}
fn rng(state:ptr<function,u32>) -> f32 {
    return min(0.99999994, f32(next_word(state)) / 4294967296.0);
}
fn signed(state:ptr<function,u32>) -> f32 {return 2.0*rng(state)-1.0;}
fn radial(a:f32) -> vec3f {return vec3f(cos(a),0,sin(a));}
fn reserve(count:u32) -> u32 {return atomicAdd(&draw.count,count);}
fn emit(index:u32,part:u32,instance:u32,sample:Point) {
    if index >= arrayLength(&vertices) {return;}
    store(index,part,instance,settle(sample,part));
}
// Moves a point of the wood (part 1) or a leaf (part 2) to where the plant's condition and the
// shears leave it.
fn settle(sample:Point,part:u32)->Point {
    var pt=sample;
    if p.fern!=0u {return pt;}
    if p.s.habit==7u || (p.s.habit==8u && part==1u) {pt=deposit(pt,part==2u);}
    if is_pruned() {
        pt.n=prune_normal(pt.p,pt.n);
        pt.p=prune(pt.p);
    }
    if p.s.habit==UPROOTED {pt.p=topple(pt.p);pt.n=rotate_fallen(pt.n);}
    return pt;
}
// Writes a vertex just as it is, and extends the bounds.
fn store(index:u32,part:u32,instance:u32,pt:Point) {
    if index >= arrayLength(&vertices) {return;}
    vertices[index] = Vertex(pt.p,part,pt.n,instance,pt.colour,pt.material,pt.uv,skin_tag);
    let lo = encode_ordered_vec3f(-pt.p);
    let hi = encode_ordered_vec3f(pt.p);
    for(var d=0u;d<3u;d++){
        atomicMax(&bounds.extrema[d],lo[d]);
        atomicMax(&bounds.extrema[d+3u],hi[d]);
    }
}
fn voxel(pos:vec3f)->u32 {
    let v=vec3u(clamp((pos/p.height+vec3f(0.85,0.08,0.85))*(48.0/1.7),vec3f(0),vec3f(47)));
    return v.x+48u*v.z+2304u*v.y;
}
fn deposit_leaf(pos:vec3f){
    atomicAdd(&density[voxel(pos)],1u);
}
@group(0) @binding(7) var<storage,read_write> trunk_samples:array<Point>;

// Even at low detail, keep at least three sides to enclose the limb
// and two segments so it can bend.
fn ring_sides(authored:u32) -> u32 {return max(3u,p.grid_counts[authored].x);}
fn curve_segments(authored:u32) -> u32 {return max(2u,p.grid_counts[authored].y);}
