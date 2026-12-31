// Projected ground cover atlases from ProcThreeTree's crop-atlas.js,
// fern-surfaces.js, flower-surface.js and crop-surfaces.js.
//
// The atlas has four square cells. Cells 0 to 2 hold the close-up mesh seen
// from three angles. Cell 3 holds the material swatch, split into three leaf
// panels and one stem panel. Card-only recipes use cell 3 for a fourth view.
// Row 0 is v = 0, so plants grow towards higher rows.
//
// Host state for the projection, with one draw per view:
// - viewport: the whole atlas
// - scissor: the view's cell, inset by one pixel on every side
// - depth: cleared to 0, compare `GreaterEqual`, with writes on, so the last of
//   two equally near surfaces shows
// - culling: none
// - colour targets: not sRGB formats, as albedo is already encoded
import package::flora_cover::cover_panel;
import package::flora_paint_common::{p, Texel, noise, PI};

// Must match `Vertex` in flora_common.wesl.
struct Vertex {
    position:vec3f, part:u32, normal:vec3f, instance:u32,
    colour:vec3f, material:u32, uv:vec2f, padding:vec2u,
}
@group(0) @binding(0) var<storage,read> vertices:array<Vertex>;
// Only x is used, the view index from 0 to 3.
@group(0) @binding(1) var<uniform> view_id:vec4u;


// Vein pairs along one leaf panel.
const VEIN_PAIRS = 12.0;
const STEM_PANEL = 2u;
const DRY = 3u;

fn ridge(phase:f32,power:f32) -> f32 {
    return pow(abs(cos(phase*PI)),power);
}

// The material swatch at one atlas pixel. Pixels outside cell 3 are transparent.
fn fern_surface(pixel:vec2u) -> Texel {
    let size = select(min(256u,p.size),p.size,p.close != 0u);
    let origin = size/2u;
    if any(pixel < vec2u(origin)) || any(pixel >= vec2u(size)) {
        return Texel(vec4f(0),vec3f(0),0.0);
    }
    let side = size/4u;
    let local = pixel-vec2u(origin);
    let tile = local/side;
    let panel = tile.x+2u*tile.y;
    let stem = panel == STEM_PANEL;
    let dry = p.variant == DRY;
    let index = f32(panel);

    // The vein field continues through each panel's 5% border, so filtering
    // across a panel's edge stays seamless.
    let uv = (vec2f(local%side)+0.5)/f32(side);
    if p.plant_kind!=6u {return cover_panel(panel,uv,vec2f(local%side));}
    let u = uv.x;
    let t = uv.y;
    // From 0 on the midrib to 1 at the margin.
    let x = abs(2.0*u-1.0);

    let at = uv+index*vec2f(0.317,0.271);
    let pigment = noise(at,5u,8u)-0.5;
    let patches = noise(at,14u,25u)-0.5;
    let grain = noise(at,73u,119u)-0.5;
    let speckle = noise(at,37u,64u);
    let warp = 0.29*pigment+0.105*patches;

    // Secondary veins leave the midrib at a shallow angle and fork towards
    // the margins. The stem has straight fibres instead.
    var rib = 0.0;
    var branch = 11.0*u;
    if !stem {
        rib = exp(-21.0*x)*(1.0-0.68*t);
        branch = t*(VEIN_PAIRS+0.63*index)-1.7*x*(1.22-0.52*x)+0.34*sin(17.0*t+index);
    }
    let vein = p.veins*(ridge(branch+warp,14.0)*(0.87-0.36*x)
        +0.48*ridge(2.0*(branch+warp)+0.42*x,11.0)*x);
    let lift = p.veins*rib;

    // Browning at the margins and in flecks, on leaves only.
    var edge = 0.0;
    var wear = 0.0;
    if !stem {
        edge = saturate((x-0.73)*4.0+patches)*(0.6+0.37*sin(18.0*t+index));
        let fleck = saturate((speckle+0.34*patches+0.19*pigment-0.88)*9.0);
        wear = p.spots*(fleck+edge*(0.54+patches)+select(0.0,0.29,dry));
    }

    let shade = 0.87+0.18*pigment+0.12*patches+0.056*grain+0.14*vein+0.26*lift-0.046*edge;
    let warmth = 0.074*pigment+0.056*patches+0.05*vein;
    let albedo = vec3f(shade+warmth+0.12*wear,shade-0.34*wear,shade-warmth-0.37*wear);
    let occlusion = 0.96+0.04*patches-0.07*wear;
    let roughness = 0.23+0.68*p.roughness+select(0.0,0.12,dry)
        +0.14*pigment+0.11*patches+0.09*grain+0.12*wear-0.042*vein;
    let height = 0.009*grain+0.023*vein+0.11*lift+0.027*patches+0.035*pigment-0.021*wear;
    return Texel(
        vec4f(saturate(albedo),1.0),
        saturate(vec3f(occlusion,roughness,0.0)),
        height,
    );
}

struct Projected {
    @builtin(position) clip:vec4f,
    // sRGB encoded before interpolation, as in the original.
    @location(0) colour:vec3f,
    @location(1) uv:vec2f,
    // Distance towards the viewer, in mature heights.
    @location(2) depth:f32,
    @location(3) @interpolate(flat) light:f32,
}
struct Maps {
    @location(0) albedo:vec4f,
    @location(1) orm:vec4f,
}

// Top-left pixel of a view's cell.
fn cell_origin(view:u32) -> vec2u {
    return vec2u(view%2u,view/2u)*(p.size/2u);
}

// Pixels per mature height, across and up a cell. Leaves a two-pixel margin.
fn cell_scale() -> vec2f {
    return (f32(p.size/2u)-4.0)*vec2f(0.49/p.cover_spread,p.cover_scale);
}

// Undo the species scale so the projected geometry matches its card dimensions.
fn unit_position(position:vec3f) -> vec3f {
    let q = position/p.height;
    let width = p.spread/p.cover_spread;
    return vec3f((q.x-q.y*(p.lean+p.cover_wind))/width,q.y/p.cover_height,q.z/width);
}

// Turns a unit position to face the view. Returns the pixel within the cell,
// and the distance towards the viewer.
fn view_position(position:vec3f,view:u32) -> vec3f {
    let q = unit_position(position);
    let angle = select(f32(view)*PI/3.0,PI/2.0,view==3u);
    let c = cos(angle);
    let s = sin(angle);
    let across = q.x*c+q.z*s;
    let pixel = vec2f(0.25*f32(p.size),2.0)+cell_scale()*vec2f(across,q.y);
    return vec3f(pixel,q.z*c-q.x*s);
}

// Baked light for one flat face, the same from either side.
fn face_light(a:vec3f,b:vec3f,c:vec3f) -> f32 {
    let normal = cross(b-a,c-a)*vec3f(cell_scale(),1.0);
    return 0.81+0.21*abs(dot(normal,vec3f(-0.47,0.32,1.0)))/length(normal);
}

// three.js's transfer function, with its constants.
fn encode_srgb(colour:vec3f) -> vec3f {
    let c = max(colour,vec3f(0));
    return select(1.055*pow(c,vec3f(0.41666))-0.055,12.92*c,c < vec3f(0.0031308));
}

@vertex
fn project(@builtin(vertex_index) id:u32) -> Projected {
    let view = view_id.x;
    // Every corner reads its whole triangle, to light the face as one.
    let corner = id%3u;
    let first = id-corner;
    let face = array<vec3f,3>(
        view_position(vertices[first].position,view),
        view_position(vertices[first+1u].position,view),
        view_position(vertices[first+2u].position,view),
    );
    var at = face[0];
    if corner == 1u {at = face[1];}
    if corner == 2u {at = face[2];}

    let ndc = 2.0*(vec2f(cell_origin(view))+at.xy)/f32(p.size)-1.0;
    var out:Projected;
    // A plant stays well within two mature heights of its root.
    out.clip = vec4f(ndc.x,-ndc.y,0.5+0.25*at.z,1.0);
    out.colour = encode_srgb(vertices[id].colour);
    out.uv = vertices[id].uv;
    out.depth = at.z;
    out.light = face_light(face[0],face[1],face[2]);
    return out;
}

@fragment
fn frond(in:Projected) -> Maps {
    // Take the nearest swatch texel, as the original does.
    let size = select(min(256u,p.size),p.size,p.close != 0u);
    let surface = fern_surface(vec2u(in.uv*f32(size)));
    if surface.albedo.a<0.5 {discard;}
    let row = floor(in.clip.y)-f32(cell_origin(view_id.x).y);
    let occlusion = (196.0+56.0*row/f32(p.size/2u))/255.0;

    var out:Maps;
    // The original clamps the lit vertex colour before applying the pigment.
    out.albedo = vec4f(saturate(in.light*in.colour)*surface.albedo.rgb,1.0);
    out.orm = vec4f(occlusion,surface.orm.y,0.0,0.026+0.02*in.depth);
    return out;
}
