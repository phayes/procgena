// Pad and reduce the baked atlas, one level at a time.
// Each level ends at a whole number of texels per view. Never borrow a
// silhouette from the adjacent view when padding an uncovered texel.
import constants::FRAMES;

@group(0) @binding(0) var colour: texture_2d<f32>;
@group(0) @binding(1) var detail: texture_2d<f32>;

@vertex fn screen(@builtin(vertex_index) i:u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1u)*4.-1.,f32(i >> 1u)*4.-1.,0.,1.);
}
struct Pair {
    @location(0) rgba: vec4f,
    @location(1) normal_depth: vec4f,
}

@fragment fn pad(@builtin(position) p:vec4f) -> Pair {
    let xy=vec2i(p.xy);
    let a=textureLoad(colour,xy,0);
    if a.a>0. { return Pair(a,textureLoad(detail,xy,0)); }
    let size=i32(textureDimensions(colour).x)/i32(FRAMES);
    let origin=xy/size*size;
    for(var j=-1;j<=1;j++){
        for(var i=-1;i<=1;i++){
            let neighbour=clamp(xy+vec2i(i,j),origin,origin+vec2i(size-1));
            let c=textureLoad(colour,neighbour,0);
            if c.a>0. {
                return Pair(vec4f(c.rgb,0.),textureLoad(detail,neighbour,0));
            }
        }
    }
    return Pair(vec4f(0.),vec4f(0.));
}

@fragment fn reduce(@builtin(position) p:vec4f) -> Pair {
    let base=vec2i(p.xy)*2;
    var sum=vec4f(0.);
    var normals=vec4f(0.);
    var n=0.;
    for(var i=0;i<4;i++){
        let xy=base+vec2i(i%2,i/2);
        let a=textureLoad(colour,xy,0);
        let d=textureLoad(detail,xy,0);
        // Include the padded pixels in the pigment but not in the alpha.
        if any(d.rgb!=vec3f(0.)) {
            sum+=a;
            normals+=d;
            n+=1.;
        }
    }
    return Pair(vec4f(sum.rgb/max(n,1.),sum.a*0.25),normals/max(n,1.));
}
