// The Terrain view: its tiles' boundaries and measures, their shadows,
// shading, picking and water, and the mesh export.

import package::figure::{figure_corner, figure_coverage, figure_ink};
import package::grid::grid_lines;
import package::terrain::geometry::{QUAD, Vertex, coarse_edge, field_vertex_at, fine_edge, indices, join_sample, outlines, samples, vertices};

struct Camera {
    tile: vec4f, view: vec4f, screen: vec4f, pan: vec4f, extent: vec4f,
    detail: vec4f, seam: vec3f, show_sea_level: f32, pivot: vec4f,
    // Enabled, filter, scope, opacity. Independent of the base mode.
    overlay: vec4f,
    // The scale figure's feet in world metres. Only its pass reads this.
    figure: vec4f,
}
struct Report {
    status: u32, passes: u32, vertices: u32, faces: u32,
    low: f32, high: f32, error: f32, revision: u32,
}
struct Info { draw: array<u32,5>, committed: Report, attempt: Report }
@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(3) var<storage,read> bounds: array<Info>;
@group(0) @binding(4) var shadows: texture_depth_2d;
@group(0) @binding(5) var comparison: sampler_comparison;
@group(0) @binding(6) var<storage,read_write> perimeter: array<f32>;
struct TagMeasures { slope2:f32, convex:f32, concave:f32, relief:f32, candidates:u32 }
@group(0) @binding(15) var<storage,read> face_tags: array<u32>;
@group(0) @binding(16) var<storage,read> measures: array<TagMeasures>;

// Project each committed boundary segment onto the 65 lattice points
// of its side. Half-open intervals give each point exactly one writer.
@compute @workgroup_size(64)
fn boundary(@builtin(global_invocation_id) id:vec3u) {
    if id.x>=bounds[0].committed.faces {return;}
    for(var i=0u;i<3u;i++) {
        let a=vertices[indices[id.x*3u+i]];
        let b=vertices[indices[id.x*3u+(i+1u)%3u]];
        let p=vec2u(a.id%65u,a.id/65u);
        let q=vec2u(b.id%65u,b.id/65u);
        var side=0u;
        var u=p.x;
        var v=q.x;
        if p.y==q.y && (p.y==0u || p.y==64u) {
            side=select(0u,2u,p.y==64u);
        } else if p.x==q.x && (p.x==0u || p.x==64u) {
            side=select(1u,3u,p.x==0u);
            u=p.y; v=q.y;
        } else {continue;}
        let end=max(u,v);
        for(var j=min(u,v);j<end;j++){
            let t=(f32(j)-f32(u))/(f32(v)-f32(u));
            perimeter[side*65u+j]=mix(a.position.y,b.position.y,t);
        }
        if end==64u {perimeter[side*65u+64u]=select(b.position.y,a.position.y,u==64u);}
    }
}

struct Fragment {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) bary: vec3f,
    @location(3) altitude: vec2f,
    @location(4) shadow: vec3f,
    @location(5) local_xz: vec2f,
    @location(6) @interpolate(flat) framing: f32,
    @location(7) @interpolate(flat) tags: u32,
    @location(8) @interpolate(flat) observation: vec4f,
}

const LIGHT = vec3f(-.40,.56,-.83);

// Contours span the full relief. Start the land palette no lower than
// sea level so a deep trench cannot turn a low plain into a snowy peak.
fn altitude(y: f32, low: f32, high: f32) -> vec2f {
    return (vec2f(y)-vec2f(low,max(low,0.)))/max(high-low,25.);
}

fn project(corner: u32) -> Fragment {
    return project_point(vertices[indices[corner]],corner,camera.detail.x,camera.detail.y);
}

// A world point placed on screen: its clip position, the framing scale,
// its offset from the middle of the height range, and the radius that
// depth and shadow coordinates are measured against.
struct Placed { clip: vec4f, framing: f32, p: vec3f, r: f32 }

// Places the world point `world`, in metres, on screen, for heights
// that range from `low` to `high`.
fn place(world: vec3f, low: f32, high: f32) -> Placed {
    let width = camera.screen.z;
    let p = world - vec3f(camera.pan.z,.5*(low+high),camera.pan.w);
    let a = camera.view.x;
    let b = camera.view.y;
    let right = vec3f(cos(a),0.,-sin(a));
    let eye = vec3f(sin(a)*cos(b),sin(b),cos(a)*cos(b));
    let up = cross(eye,right);
    let dim = camera.screen.xy;
    let r = width*1.46 + (high-low)*.42;
    // When zooming out into a larger patch, reveal its extra rows
    // gradually so an off-centre region stays under the cursor.
    let close = smoothstep(1.,1.85,camera.view.z);
    let half_size = mix(camera.extent.xy,camera.extent.zz,close);
    let across = dot(half_size,abs(right.xz));
    // Keep the world origin fixed across recipe changes at region scale.
    // Close views frame the actual height range of the smaller patch.
    let wide = width >= 2048.;
    let tall = dot(half_size,abs(up.xz)) + select(.5*(high-low),camera.extent.z*.16,wide)*cos(b);
    let centred = camera.pivot.w > 0.;
    // Remember the magnification at the click. Fitting the whole
    // extent again on every orbit would also zoom the pinned view.
    let short_side = min(dim.x,dim.y);
    let fit = .94 * min(dim.x/across,dim.y/tall);
    let framing = select(fit * camera.extent.z / short_side,camera.pivot.w,centred);
    let scale = select(fit,framing*short_side/camera.extent.z,centred) * camera.view.z / dim;
    let centre = camera.pan.zw * (1.-close);
    let original = select(p,world-vec3f(centre.x,150.,centre.y),wide);
    let focus = select(original,world-camera.pivot.xyz,centred);
    var xy = vec2f(dot(focus,right),dot(focus,up))*scale + camera.pan.xy;
    // The pick pass translates the clicked point to the origin and
    // expands one viewport pixel to fill its 1×1 render target.
    if camera.extent.w > 0. { xy *= dim; }
    return Placed(vec4f(xy,.5-dot(p,eye)/r*.25,1.),framing,p,r);
}

fn project_point(v: Vertex, corner: u32, low: f32, high: f32) -> Fragment {
    let world = v.position + vec3f(camera.tile.x,0.,camera.tile.y);
    let placed = place(world,low,high);
    let p = placed.p;
    let r = placed.r;
    var bary = vec3f(0.);
    bary[corner%3u] = 1.;
    let sun = normalize(LIGHT);
    let u = normalize(cross(vec3f(0.,1.,0.),sun));
    let shadow = vec3f(dot(p,u)/r,dot(p,cross(sun,u))/r,.5-.25*dot(p,sun)/r);
    return Fragment(placed.clip,world,v.normal,bary,
        altitude(world.y,low,high),shadow,v.position.xz,placed.framing,0x80008000u,vec4f(0.));
}

struct FigureCard {
    @builtin(position) clip: vec4f,
    // Metres across the card and up from the soles.
    @location(0) card: vec2f,
}

// Draws the scale figure as six vertices, two triangles, with its feet
// at `camera.figure`.
@vertex
fn figure_vertex(@builtin(vertex_index) i: u32) -> FigureCard {
    let corner = figure_corner(array(0u,1u,2u,2u,1u,3u)[i]);
    let a = camera.view.x;
    let right = vec3f(cos(a),0.,-sin(a));
    let world = camera.figure.xyz + right*corner.x + vec3f(0.,corner.y,0.);
    return FigureCard(place(world,camera.detail.x,camera.detail.y).clip,corner);
}

@fragment
fn figure_pixel(v: FigureCard) -> @location(0) vec4f {
    let coverage = figure_coverage(v.card);
    if coverage <= 0. { discard; }
    return vec4f(figure_ink(0.),coverage);
}

@vertex
fn shadow_vertex(@builtin(vertex_index) corner:u32) -> @builtin(position) vec4f {
    return vec4f(project(corner).shadow,1.);
}

@vertex
fn vertex(@builtin(vertex_index) corner: u32) -> Fragment {
    return project(corner);
}

fn probe(id:u32)->vec2u { return vec2u(id%65u,id/65u); }

@vertex
fn tag_vertex(@builtin(vertex_index) corner:u32) -> Fragment {
    var v = project(corner);
    let f = corner/3u;
    v.tags = face_tags[f];
    if camera.overlay.y >= 12. || camera.extent.w > .5 {
        let a = probe(vertices[indices[3u*f]].id);
        let b = probe(vertices[indices[3u*f+1u]].id);
        let c = probe(vertices[indices[3u*f+2u]].id);
        let cell = (a+b+c)/12u;
        let m = measures[cell.x+cell.y*16u];
        let step = camera.tile.z/8.;
        v.observation = vec4f(sqrt(m.slope2),m.convex*step,-m.concave*step,m.relief/step);
    }
    return v;
}

// One colour per bit in TerrainTags order. The overview prefers
// specific forms. The individual filters reveal overlapping labels.
const PALETTE = array<vec3f,11>(
    vec3f(.04,.50,.65),vec3f(.08,.18,.86),vec3f(.95,.57,.05),vec3f(1.,.91,.38),
    vec3f(.75,.22,.14),vec3f(.98,.09,.03),vec3f(.83,.06,.43),vec3f(.55,.20,.88),
    vec3f(.05,.95,.82),vec3f(.63,.89,.16),vec3f(.24,.44,.18)
);
const PRIORITY = array<u32,11>(8u,9u,7u,6u,5u,4u,1u,3u,0u,2u,10u);

fn classification_colour(v: Fragment) -> vec4f {
    let local = v.tags & 65535u;
    let inherited = v.tags >> 16u;
    let filter_id = u32(camera.overlay.y);
    let scope = u32(camera.overlay.z);
    var bits = local;
    var layer = vec4f(0.);
    if filter_id >= 12u {
        let i = filter_id - 12u;
        let t = clamp(v.observation[i]*vec4f(.25,2.,2.,.125)[i],0.,1.);
        if (local & 32768u)==0u {
            layer = vec4f(mix(vec3f(.03,.09,.19),vec3f(1.,.76,.18),t),1.);
        }
    } else {
        if scope == 0u { bits |= inherited; }
        if scope == 2u {
            bits = inherited;
            if camera.tile.z == camera.detail.z && inherited == 0u {
                let offset = fract(v.clip.xy/8.)-.5;
                return vec4f(.65,.70,.74,f32(dot(offset,offset)<.045));
            }
        }
        if filter_id > 0u {
            let bit = filter_id-1u;
            if (bits & (1u<<bit))!=0u { layer = vec4f(PALETTE[bit],1.); }
        } else {
            for(var i=0u; i<11u; i++) {
                let bit = PRIORITY[i];
                if (bits & (1u<<bit))!=0u { layer = vec4f(PALETTE[bit],1.); break; }
            }
        }
    }
    if (bits & 32768u)!=0u && fract((v.clip.x+v.clip.y)/9.) < .3 {
        return vec4f(.60,.62,.65,1.);
    }
    return layer;
}

fn join_point(corner:u32)->Fragment {
    let v=join_sample(corner,camera.seam,camera.tile.z);
    return project_point(v,corner,camera.detail.x,camera.detail.y);
}

@vertex
fn join_vertex(@builtin(vertex_index) corner:u32)->Fragment {
    return join_point(corner);
}

@vertex
fn join_shadow(@builtin(vertex_index) corner:u32)->@builtin(position) vec4f {
    return vec4f(join_point(corner).shadow,1.);
}

// A provisional surface for dragging and thumbnails. Pull the exact
// source samples, including the normal halo, without refining a TIN.
@group(0) @binding(11) var<storage,read_write> range_out: vec2f;
@group(0) @binding(12) var<storage,read> height_range: vec2f;
var<workgroup> ranges: array<vec2f,64>;

@compute @workgroup_size(64)
fn measure_field(@builtin(local_invocation_index) lane: u32) {
    var span = vec2f(2e7);
    for (var i=lane; i<arrayLength(&samples); i+=64u) {
        let h = samples[i].x;
        span = min(span,vec2f(h,-h));
    }
    ranges[lane] = span;
    workgroupBarrier();
    for (var step=32u; step>0u; step/=2u) {
        if lane < step { ranges[lane] = min(ranges[lane],ranges[lane+step]); }
        workgroupBarrier();
    }
    if lane == 0u { range_out = vec2f(ranges[0].x,-ranges[0].y); }
}

fn field_sample(corner: u32) -> Vertex {
    return field_vertex_at(corner,camera.tile.z,camera.extent.x*2.);
}

fn field_point(corner: u32) -> Fragment {
    return project_point(field_sample(corner),corner,height_range.x,height_range.y);
}

@vertex
fn field_shadow(@builtin(vertex_index) corner:u32) -> @builtin(position) vec4f {
    return vec4f(field_point(corner).shadow,1.);
}

@vertex
fn field_vertex(@builtin(vertex_index) corner:u32) -> Fragment {
    return field_point(corner);
}

// Flatten the same triangles used by the ground. Interpolating their
// original heights gives the exact water depth at the surface's XZ and
// trims the plane to the shore, including while dragging a slider.
struct Water {
    @builtin(position) clip: vec4f,
    @location(0) xz: vec2f,
    @location(1) depth: f32,
    @location(2) @interpolate(flat) side: u32,
}

fn water_point(v: Vertex, corner: u32, range: vec2f) -> Water {
    var surface = v;
    surface.position.y = 0.;
    let p = project_point(surface,corner,range.x,range.y);
    // A deep seabed can put zero above the near plane of a small patch.
    return Water(vec4f(p.clip.xy,max(0.,p.clip.z),1.),p.world.xz,-v.position.y,0u);
}

// The cut faces follow the actual perimeter down to the seabed. Both
// mesh edges and preview grids are sampled in increasing X or Z order.
fn rim(side: u32, i: u32, size: vec2u) -> vec2u {
    switch side {
        case 1u: { return vec2u(i,0u); }
        case 2u: { return vec2u(size.x,i); }
        case 3u: { return vec2u(i,size.y); }
        default: { return vec2u(0u,i); }
    }
}

fn water_side(corner: u32, side: u32, a: vec2u, b: vec2u, h: vec2f, range: vec2f) -> Water {
    let off = QUAD[corner%6u];
    var t = f32(off.x);
    // Move the dry end of a crossing segment to the waterline.
    if h[off.x] > 0. && h[1u-off.x] < 0. {
        t = h.x/(h.x-h.y);
    }
    let xz = mix(vec2f(a),vec2f(b),t) * (camera.tile.z/64.);
    let y = min(0.,h[off.x]) * f32(off.y);
    let v = Vertex(vec3f(xz.x,y,xz.y),0u,vec3f(0.,1.,0.),0.);
    let p = project_point(v,corner,range.x,range.y);
    return Water(vec4f(p.clip.xy,max(0.,p.clip.z),1.),p.world.xz,-y,side);
}

@vertex
fn water_vertex(@builtin(vertex_index) corner: u32, @builtin(instance_index) side: u32) -> Water {
    if side == 0u {
        return water_point(vertices[indices[corner]],corner,camera.detail.xy);
    }
    let i = corner/6u;
    let j = (side-1u)*65u+i;
    let h = vec2f(fine_edge[j],fine_edge[j+1u]);
    return water_side(corner,side,rim(side,i,vec2u(64u)),rim(side,i+1u,vec2u(64u)),h,camera.detail.xy);
}

@vertex
fn field_water_vertex(@builtin(vertex_index) corner: u32, @builtin(instance_index) side: u32) -> Water {
    if side == 0u {
        return water_point(field_sample(corner),corner,height_range);
    }
    let size = vec2u(camera.extent.xy*128./camera.tile.z);
    let stride = size.x+3u;
    let a = rim(side,corner/6u,size);
    let b = rim(side,corner/6u+1u,size);
    let h = vec2f(samples[a.x+1u+(a.y+1u)*stride].x,samples[b.x+1u+(b.y+1u)*stride].x);
    return water_side(corner,side,a,b,h,height_range);
}

@fragment
fn water(v: Water) -> @location(0) vec4f {
    // Static, world-space highlights. Fade out wavelengths smaller than
    // a few screen pixels to keep the surface steady as the camera moves.
    let p = v.xz;
    let phase = vec3f(dot(p,vec2f(.015,.055)),dot(p,vec2f(-.06,.136)),
                      dot(p,vec2f(.17,.44)));
    let drift = sin(vec3f(dot(p,vec2f(.031,-.009)),dot(p,vec2f(.071,.019)),
                           dot(p,vec2f(-.19,.073))));
    let ripple = sin(phase+drift*1.8) * (1.-smoothstep(vec3f(.7),vec3f(2.5),fwidth(phase)));
    if v.depth <= 0. { discard; }
    if v.side != 0u {
        let light = select(.78,1.,v.side == 1u || v.side == 4u);
        let glass = mix(vec3f(.012,.19,.31),vec3f(.003,.034,.096),1.-exp(-v.depth/55.));
        return vec4f(glass*light,.76);
    }
    let grazing = pow(1.-sin(camera.view.y),4.);
    let glint = max(dot(ripple,vec3f(.42,.36,.22)),0.);
    let shelf = mix(vec3f(.018,.49,.56),vec3f(.007,.19,.385),smoothstep(0.,48.,v.depth));
    let sea = mix(shelf,vec3f(.003,.044,.145),smoothstep(35.,210.,v.depth));
    let sky = vec3f(.28,.6,.82);
    let colour = mix(sea,sky,.025+.39*grazing+(.055+.32*grazing)*glint*glint);
    let opacity = .92-.51*(1.-grazing)*exp(-v.depth/51.);
    return vec4f(colour,opacity);
}

fn sunlight(p:vec3f, plane:vec3f) -> f32 {
    let uv = p.xy * vec2f(.5,-.5) + .5;
    // Compare each tap at the receiver plane's depth there. A single
    // centre depth leaves diagonal self-shadow bands across broad slopes.
    let sun = normalize(LIGHT);
    let u = normalize(cross(vec3f(0.,1.,0.),sun));
    let v = cross(sun,u);
    let facing = dot(plane,sun);
    let dz = .5 * vec2f(dot(plane,u),-dot(plane,v)) * sign(facing) / max(abs(facing),.1);
    var visibility = 0.;
    for (var i=-1; i<=1; i++) {
        for (var j=-1; j<=1; j++) {
            let offset = vec2f(f32(i),f32(j)) / vec2f(textureDimensions(shadows));
            visibility += textureSampleCompareLevel(shadows,comparison,uv+offset,p.z+dot(offset,dz)-.00008);
        }
    }
    return visibility/9.;
}

// Convert the nearest XZ offset to pixels along the stroke normal.
// On tilted faces the two world directions have different pixel scales.
fn border_distance(p: vec2f, dx: vec2f, dy: vec2f, first: u32, end: u32) -> f32 {
    var best = 1e6;
    for (var i=first; i<end; i++) {
        let line = outlines.lines[i];
        let ab = line.zw-line.xy;
        let v = p-line.xy;
        let d = v - ab*clamp(dot(v,ab)/dot(ab,ab),0.,1.);
        let slope = length(vec2f(dot(d,dx),dot(d,dy)));
        let distance = dot(d,d)/max(slope,1e-7);
        best = min(best,distance);
    }
    return best;
}

fn ground_colour(height: f32, n: vec3f) -> vec3f {
    let slope = 1.-clamp(n.y,0.,1.);
    let meadow = mix(vec3f(.074,.22,.164),vec3f(.47,.54,.21),smoothstep(.0,.37,height));
    let rock = mix(vec3f(.23,.19,.15),vec3f(.56,.47,.33),height);
    let snow = smoothstep(.72,.89,height-.34*slope);
    let base = mix(meadow,rock,smoothstep(.075,.42,slope+height*.25));
    return mix(base,vec3f(.91,.92,.88),snow);
}

@fragment
fn pick_ground(v: Fragment) -> @location(0) vec4f {
    return vec4f(v.world,v.framing);
}

// Inspect exactly the same face word and centroid cell as the overlay.
// A join occludes the ground behind it but has no classification.
@fragment
fn inspect_ground(v: Fragment) -> @location(0) vec4u {
    if camera.seam.z > 0. { return vec4u(0u); }
    let span = camera.tile.z / 8.;
    var value = degrees(atan(v.observation.x));
    switch u32(camera.overlay.y) {
        case 13u: { value = v.observation.y / span; }
        case 14u: { value = v.observation.z / span; }
        case 15u: { value = v.observation.w * span; }
        default: {}
    }
    return vec4u(v.tags,bitcast<u32>(v.world.y),u32(camera.tile.z/64.),bitcast<u32>(value));
}

@fragment
fn shade(v: Fragment) -> @location(0) vec4f {
    let plane = normalize(cross(dpdy(v.world),dpdx(v.world)));
    let up = select(-plane,plane,plane.y >= 0.);
    let n = normalize(mix(v.normal,up,.32));
    let light = normalize(LIGHT);
    let diffuse = max(dot(n,light),0.)*sunlight(v.shadow,up);
    let base = ground_colour(max(v.altitude.y,0.),n);
    let sky = vec3f(.24,.34,.48) * (.58+.42*n.y);
    var col = base*(sky + vec3f(1.31,1.16,.89)*diffuse);
    let contour = v.world.y / max(2.,camera.detail.z/32.);
    let fine = abs(fract(contour+.5)-.5)/max(fwidth(contour),1e-5);
    if camera.tile.w == 1. {
        let hypsometry = mix(vec3f(.045,.15,.18),vec3f(.74,.81,.54),v.altitude.x);
        col = hypsometry * (.68+.42*diffuse);
    }
    if camera.overlay.x > .5 {
        let layer = classification_colour(v);
        col = mix(col,layer.rgb*(.69+.45*diffuse),layer.a*camera.overlay.w);
    }
    if camera.tile.w == 1. {
        col = mix(col,vec3f(.92,.94,.77),.7*(1.-smoothstep(.35,1.35,fine)));
    }
    // Keep the zero contour on the actual ground at the waterline.
    if camera.show_sea_level > .5 {
        let y = v.world.y;
        let slope = length(vec2f(dpdx(y),dpdy(y)));
        let dist = y/max(slope,1e-6);
        // A flat face at 0 m has no crossing to outline.
        let line = select(0.,1.-smoothstep(.45,1.55,abs(dist)),slope > 1e-6);
        col = mix(col,vec3f(.35,.94,1.),.95*line);
    }
    let distances = v.bary/max(fwidth(v.bary),vec3f(1e-6));
    let edge = min(distances.x,min(distances.y,distances.z));
    if camera.tile.w == 2. {
        col = mix(vec3f(.72,.89,.69),col*.29 + vec3f(.014,.027,.035),smoothstep(.25,1.15,edge));
    }
    if camera.detail.w > .5 {
        // Measure from the tile corner to keep grid lines precise at high zoom.
        // Tile corners fall on whole metres, so lines match across tile edges.
        col = mix(col,vec3f(.006,.012,.014),.20*grid_lines(v.local_xz,1.,vec2f(8.,18.)));
    }
    let d = abs(fract(v.world.xz/camera.tile.z+.5)-.5)*camera.tile.z/max(fwidth(v.world.xz),vec2f(1e-5));
    if camera.view.w > .5 {
        col = mix(col,vec3f(1.,.59,.17),1.-smoothstep(1.,2.,min(d.x,d.y)));
    }
    let dx = dpdx(v.world.xz);
    let dy = dpdy(v.world.xz);
    if camera.screen.w > .5 {
        let p = v.world.xz-camera.pan.zw;
        let cell = vec2u(clamp((p/camera.screen.z+1.)*32.,vec2f(0.),vec2f(63.)));
        let ids = outlines.ranges[cell.x+64u*cell.y];
        let inner = border_distance(p,dx,dy,ids.x,ids.y);
        let outer = border_distance(p,dx,dy,ids.y,ids.z);
        let ink = vec3f(.012,.025,.024);
        col = mix(col,ink,.56*(1.-smoothstep(1.,2.4,outer)));
        col = mix(col,vec3f(.87,.94,.85),.76*(1.-smoothstep(.32,1.22,outer)));
        col = mix(col,ink,.85*(1.-smoothstep(2.,3.8,inner)));
        col = mix(col,vec3f(.69,.99,.33),1.-smoothstep(1.1,2.1,inner));
    }
    return vec4f(col,1.);
}

// Expand the committed index prefixes into procgena_gpu::Vertex only
// on explicit export. Keep preview overlays and lighting out of the file.
struct OutputVertex {
    position: vec3f, part: u32,
    normal: vec3f, instance: u32,
    colour: vec3f, material: u32,
    uv: vec2f, padding: vec2u,
}
struct Tile { origin: vec2f, index: u32, pad: u32 }
@group(0) @binding(8) var<storage, read_write> output_vertices: array<OutputVertex>;
@group(0) @binding(9) var<uniform> tile: Tile;

@compute @workgroup_size(64)
fn export_mesh(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= bounds[tile.index].committed.faces*3u { return; }
    var offset = 0u;
    var low = 2e7;
    var high = -2e7;
    for (var i=0u; i<arrayLength(&bounds); i++) {
        let r = bounds[i].committed;
        if i < tile.index { offset += 3u*r.faces; }
        low = min(low,r.low);
        high = max(high,r.high);
    }
    let v = vertices[indices[id.x]];
    let world = v.position + vec3f(tile.origin.x,0.,tile.origin.y);
    let colour = ground_colour(max(altitude(world.y,low,high).y,0.), v.normal);
    output_vertices[offset+id.x] = OutputVertex(world,1u,v.normal,tile.index,colour,0u,world.xz,vec2u(0));
}
