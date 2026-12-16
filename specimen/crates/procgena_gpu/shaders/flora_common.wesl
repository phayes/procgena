// Shared compute ABI for seeded growth, tessellation and canopy shading.
// The host supplies recipe values only. Axis ids are stable at every LOD.
import package::surface::{PI, UP, unit, Point};
import nibe_gpu::bits::float::ordered::encode_ordered_vec3f;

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
    ring_res:u32, curve_res:u32, bark_scale:f32, twig_smooth:f32,
    bark_transition:f32, weathering:f32, factor:f32, pad:f32,
    leaf_colour:vec3f, tip_colour:vec3f, young:vec3f,
    surface_roots:f32, groove_scale:f32, groove_depth:f32, grain_lean:f32,
    scars:f32, bark_type:u32, frond_width:f32, frond_arch:f32,
    unfurl:f32, variant:u32, cap_tips:u32, unused2:u32, planes:u32,
    density_hi:f32, density_lo:f32, shrub_hi:f32, shrub_lo:f32, fork_hi:f32, fork_lo:f32,
}
struct Axis {
    points:array<vec4f,145>,
    parent:u32, t:f32, radius:f32, segments:u32,
    sides:u32, level:u32, phase:f32, end:f32,
    cluster:vec3f, light:f32,
    spray:f32, flower_angle:f32, bells:u32, bud_seed:u32,
    leaf_seed:u32, leaf_base:u32, leaf_count:u32, ordinal:u32,
}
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
fn bone(slot:u32,parent:u32,kind:u32,a:vec3f,b:vec3f,base:vec3f,rest:f32,t:f32){
    draw.bones[slot]=Bone(a,parent,unit(b-a),kind,a-base,rest,-a,t);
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
fn emit(index:u32,part:u32,instance:u32,pt:Point) {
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

// The recipe supplies both resolution controls in units of 1/GRID_SCALE.
// Match the reference's half-up rounding before applying each grid minimum.
const GRID_SCALE:u32 = 524160u;
fn grid_size(n:u32,resolution:u32) -> u32 {
    return (n*resolution+GRID_SCALE/2u)/GRID_SCALE;
}
