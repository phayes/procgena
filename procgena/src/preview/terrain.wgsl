struct Camera {
    tile: vec4f, view: vec4f, screen: vec4f, pan: vec4f, extent: vec4f,
    detail: vec4f, seam: vec3f, show_sea_level: f32, pivot: vec4f,
}
struct Vertex { position: vec3f, id: u32, normal: vec3f, elevation: f32 }
struct Report {
    status: u32, passes: u32, vertices: u32, faces: u32,
    low: f32, high: f32, error: f32, revision: u32,
}
struct Info { draw: array<u32,5>, committed: Report, attempt: Report }
@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var<storage,read> vertices: array<Vertex>;
@group(0) @binding(2) var<storage,read> indices: array<u32>;
@group(0) @binding(3) var<storage,read> bounds: array<Info>;
@group(0) @binding(4) var shadows: texture_depth_2d;
@group(0) @binding(5) var comparison: sampler_comparison;
@group(0) @binding(6) var<storage,read_write> perimeter: array<f32>;
@group(0) @binding(13) var<storage,read> fine_edge: array<f32>;
@group(0) @binding(14) var<storage,read> coarse_edge: array<f32>;
struct Outlines {
    // First segment, first outer segment, end (exclusive), padding.
    ranges: array<vec4u,4096>,
    lines: array<vec4f>,
}
@group(0) @binding(7) var<storage,read> outlines: Outlines;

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

fn project_point(v: Vertex, corner: u32, low: f32, high: f32) -> Fragment {
    let width = camera.screen.z;
    let world = v.position + vec3f(camera.tile.x,0.,camera.tile.y);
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
    // Keep the world origin fixed across preset changes at region scale.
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
    var bary = vec3f(0.);
    bary[corner%3u] = 1.;
    let sun = normalize(LIGHT);
    let u = normalize(cross(vec3f(0.,1.,0.),sun));
    let shadow = vec3f(dot(p,u)/r,dot(p,cross(sun,u))/r,.5-.25*dot(p,sun)/r);
    return Fragment(vec4f(xy,.5-dot(p,eye)/r*.25,1.),world,v.normal,bary,
        altitude(world.y,low,high),shadow,v.position.xz,framing);
}

@vertex
fn shadow_vertex(@builtin(vertex_index) corner:u32) -> @builtin(position) vec4f {
    return vec4f(project(corner).shadow,1.);
}

@vertex
fn vertex(@builtin(vertex_index) corner: u32) -> Fragment {
    return project(corner);
}

// Join the two actual polylines only where a fine edge touches a coarser
// neighbour. Both sets of knots lie on the fine grid. No TIN is edited.
fn join_point(corner:u32)->Fragment {
    let side=u32(camera.seam.x);
    let horizontal=side%2u==0u;
    let outer=side==1u || side==2u;
    let offsets=array<vec2u,6>(vec2u(0,0),vec2u(0,1),vec2u(1,0),
                                vec2u(1,0),vec2u(0,1),vec2u(1,1));
    let off=offsets[corner%6u];
    let j=corner/6u+off.x;
    let t=camera.seam.y+f32(j)*camera.seam.z;
    let base=((side+2u)%4u)*65u;
    let low=base+u32(floor(t));
    let high=base+u32(ceil(t));
    let other=mix(coarse_edge[low],coarse_edge[high],fract(t));
    let h=select(fine_edge[side*65u+j],other,off.y==1u);
    let p=vec2f(f32(j)/64.,select(0.,1.,outer))*camera.tile.z;
    let xz=select(p.yx,p,horizontal);
    let v=Vertex(vec3f(xz.x,h,xz.y),0u,vec3f(0.,1.,0.),0.);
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
@group(0) @binding(10) var<storage,read> samples: array<vec2f>;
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

fn field_point(corner: u32) -> Fragment {
    let step = camera.tile.z/64.;
    let width = u32(camera.extent.x*2./step);
    let stride = width+3u;
    let cell = corner/6u;
    let offsets = array<vec2u,6>(vec2u(0,0),vec2u(0,1),vec2u(1,0),
                                  vec2u(1,0),vec2u(0,1),vec2u(1,1));
    let p = vec2u(cell%width,cell/width)+offsets[corner%6u];
    let i = p.x+1u+(p.y+1u)*stride;
    let h = samples[i];
    let normal = normalize(vec3f(samples[i-1u].x-samples[i+1u].x,2.*step,
                                 samples[i-stride].x-samples[i+stride].x));
    let v = Vertex(vec3f(f32(p.x)*step,h.x,f32(p.y)*step),i,normal,h.y);
    return project_point(v,corner,height_range.x,height_range.y);
}

@vertex
fn field_shadow(@builtin(vertex_index) corner:u32) -> @builtin(position) vec4f {
    return vec4f(field_point(corner).shadow,1.);
}

@vertex
fn field_vertex(@builtin(vertex_index) corner:u32) -> Fragment {
    return field_point(corner);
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

// Every tile starts at whole metres. Local XZ keeps the world grid
// precise on close-ups kilometres from the origin. Fade each family
// of lines by its perpendicular spacing on screen, even on slopes.
fn metre_grid(p: vec2f) -> f32 {
    let dx = dpdx(p);
    let dy = dpdy(p);
    let pixels = inverseSqrt(max(dx*dx + dy*dy,vec2f(1e-12)));
    let distance = abs(fract(p+.5)-.5)*pixels;
    let opacity = smoothstep(vec2f(8.),vec2f(18.),pixels);
    let lines = opacity*(1.-smoothstep(vec2f(.05),vec2f(1.3),distance));
    return max(lines.x,lines.y);
}

@fragment
fn pick_ground(v: Fragment) -> @location(0) vec4f {
    return vec4f(v.world,v.framing);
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
        col = mix(col,vec3f(.92,.94,.77),.7*(1.-smoothstep(.35,1.35,fine)));
    }
    // Sea level is absolute. Keep relief and lighting visible through
    // the tint, including in isolated dry depressions below zero.
    if camera.show_sea_level > .5 {
        let y = v.world.y;
        let slope = length(vec2f(dpdx(y),dpdy(y)));
        let dist = y/max(slope,1e-6);
        let below = select(0.,1.,y < 0.);
        let tint = mix(vec3f(.026,.32,.52),vec3f(.012,.106,.32),smoothstep(0.,150.,-y));
        col = mix(col,tint*(.72+.48*diffuse),.64*below);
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
        col = mix(col,vec3f(.006,.012,.014),.20*metre_grid(v.local_xz));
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
