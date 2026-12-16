// One recipe block drives painting and the displacement of the trunk.
const PI = 3.141592653589793;
struct Paint {
    seed:u32, size:u32, species:u32, leaf_source:u32,
    bark_type:u32, close:u32, variant:u32, foliage:u32,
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
