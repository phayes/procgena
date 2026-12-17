// Terrain tiles as triangles: their vertices, the joins between tiles of
// different detail, and the provisional sample grid. The Terrain view and
// a Biome's ground share them. A Biome binds these buffers in group 1,
// after its stage camera, so compile with the `biome` feature there.

struct Vertex { position: vec3f, id: u32, normal: vec3f, elevation: f32 }
struct Outlines {
    // First segment, first outer segment, end (exclusive), padding.
    ranges: array<vec4u,4096>,
    lines: array<vec4f>,
}

@if(biome) @group(1) @binding(1) var<storage, read> vertices: array<Vertex>;
@if(biome) @group(1) @binding(2) var<storage, read> indices: array<u32>;
@if(biome) @group(1) @binding(7) var<storage, read> outlines: Outlines;
@if(biome) @group(1) @binding(10) var<storage, read> samples: array<vec2f>;
@if(biome) @group(1) @binding(13) var<storage, read> fine_edge: array<f32>;
@if(biome) @group(1) @binding(14) var<storage, read> coarse_edge: array<f32>;
@if(!biome) @group(0) @binding(1) var<storage, read> vertices: array<Vertex>;
@if(!biome) @group(0) @binding(2) var<storage, read> indices: array<u32>;
@if(!biome) @group(0) @binding(7) var<storage, read> outlines: Outlines;
@if(!biome) @group(0) @binding(10) var<storage, read> samples: array<vec2f>;
@if(!biome) @group(0) @binding(13) var<storage, read> fine_edge: array<f32>;
@if(!biome) @group(0) @binding(14) var<storage, read> coarse_edge: array<f32>;

const QUAD = array<vec2u,6>(vec2u(0,0),vec2u(0,1),vec2u(1,0),
                            vec2u(1,0),vec2u(0,1),vec2u(1,1));

// Join the two actual polylines only where a fine edge touches a coarser
// neighbour. Both sets of knots lie on the fine grid. No TIN is edited.
fn join_sample(corner:u32, seam:vec3f, size:f32)->Vertex {
    let side=u32(seam.x);
    let horizontal=side%2u==0u;
    let outer=side==1u || side==2u;
    let off=QUAD[corner%6u];
    let j=corner/6u+off.x;
    let t=seam.y+f32(j)*seam.z;
    let base=((side+2u)%4u)*65u;
    let low=base+u32(floor(t));
    let high=base+u32(ceil(t));
    let other=mix(coarse_edge[low],coarse_edge[high],fract(t));
    let h=select(fine_edge[side*65u+j],other,off.y==1u);
    let p=vec2f(f32(j)/64.,select(0.,1.,outer))*size;
    let xz=select(p.yx,p,horizontal);
    return Vertex(vec3f(xz.x,h,xz.y),0u,vec3f(0.,1.,0.),0.);
}

fn field_vertex_at(corner: u32, size:f32, width_m:f32) -> Vertex {
    let step = size/64.;
    let width = u32(width_m/step);
    let stride = width+3u;
    let cell = corner/6u;
    let p = vec2u(cell%width,cell/width)+QUAD[corner%6u];
    let i = p.x+1u+(p.y+1u)*stride;
    let h = samples[i];
    let normal = normalize(vec3f(samples[i-1u].x-samples[i+1u].x,2.*step,
                                 samples[i-stride].x-samples[i+stride].x));
    return Vertex(vec3f(f32(p.x)*step,h.x,f32(p.y)*step),i,normal,h.y);
}
