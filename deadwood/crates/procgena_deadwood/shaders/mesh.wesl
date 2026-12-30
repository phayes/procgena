// The indexed mesh is shared by native clients and the preview vertex stream.
// All angle and slope samples use the settled, transported frames.
import nibe_gpu::bits::float::ordered::encode_ordered_vec3f;
import package::noise::{noise, derive};
import package::surface::{UP, PI, TAU, rotate, Patch};
import package::streams::{axis_angle,qmul};
import package::planning::{controls, headers, data, draw};
import package::body::axis::{X, Z, limb, frame, card_at, safe, seed, perpendicular, radial, nominal};
import package::body::sprout::{sprout_point, sprout_size, sprout_triangles};
import package::body::limb::{point, end_at, end_u, end_sign, end_point, plane, bare, wall,
    inner_point, inner_radius, bark_rho, hollow_rho, hollow_limit};

struct Vertex {
    position: vec3f, part: u32,
    normal: vec3f, instance: u32,
    colour: vec3f, material: u32,
    uv: vec2f, padding: vec2u,
}
struct Native {
    v: Vertex,
    tangent: vec4f,
    wood: vec4f,
    pivot: vec4f,
    axis: vec4f,
}
struct Bounds {
    extrema: array<atomic<u32>, 6>,
    embed_depth: f32,
    embed_scale: f32,
}
@group(0) @binding(4) var<storage, read_write> vertices: array<Native>;
@group(0) @binding(5) var<storage, read_write> indices: array<u32>;
@group(0) @binding(6) var<storage, read_write> preview: array<Vertex>;
@group(0) @binding(7) var<storage, read_write> bounds: Bounds;

fn angle(j: u32, sides: u32) -> f32 { return f32(j % sides) / f32(sides) * TAU; }
fn rot(p: vec3f) -> f32 { return data[2].w * (0.6 + 0.4 * noise(p * 3.0, 0xf07u)); }
fn side(bark: f32, decay: f32) -> vec3f {
    let w = data[3].w;
    let cover = mix(controls[24].xyz, controls[25].xyz, w);
    let peeled = mix(controls[26].xyz, controls[25].xyz, 0.5 * w);
    return mix(mix(peeled, cover, bark), controls[28].xyz, 0.6 * decay);
}
fn sapwood(f: f32, decay: f32) -> vec3f {
    let wood = mix(controls[27].xyz, controls[26].xyz, smoothstep(0.55,0.8,f));
    return mix(wood, controls[28].xyz, 0.6 * decay);
}
fn hollow_colour() -> vec3f { return mix(controls[28].xyz, controls[27].xyz, 0.3); }
fn tangent(n: vec3f, along: vec3f, bitangent: vec3f) -> vec4f {
    let t = perpendicular(along,n);
    return vec4f(t,select(-1.0,1.0,dot(cross(n,t),bitangent) >= 0.0));
}
fn vertex(h: Patch, pos: vec3f, n: vec3f, uv: vec2f, colour: vec3f, mat: u32) -> Vertex {
    let tag = select(2u,3u,data[limb(h.instance)].x == 4.0);
    return Vertex(pos,select(tag,1u,h.instance == 0u),n,h.instance,colour,mat,uv,vec2u(0));
}
fn triangle(i: u32, a: u32, b: u32, c: u32, forward: bool) {
    indices[i] = a;
    indices[i + 1u] = select(c,b,forward);
    indices[i + 2u] = select(b,c,forward);
}
fn quad(i: u32, a: u32, b: u32, c: u32, d: u32, forward: bool) {
    triangle(i,a,b,c,forward);
    triangle(i + 3u,b,d,c,forward);
}

fn sheet(h: Patch, v0: u32, i0: u32, local: u32) -> Native {
    let k = limb(h.instance);
    let width = h.sides + 1u;
    let row = local / width;
    let j = local % width;
    let t = f32(row) / f32(h.rows);
    let a = angle(j,h.sides);
    let dt = PI / f32(h.sides);
    var du = 0.5 / f32(h.rows);
    let inner = h.mode == 2u;
    var u: f32;
    var p: vec3f;
    var along: vec3f;
    var around: vec3f;
    var bark = 0.0;
    if inner {
        let lo = hollow_limit(k,0u,a);
        u = lo + (hollow_limit(k,1u,a) - lo) * t;
        du *= abs(hollow_limit(k,1u,0.0) - hollow_limit(k,0u,0.0));
        p = inner_point(k,u,a);
        let e = u32(row == h.rows);
        if (row == 0u || row == h.rows) && data[k + 3u][e] > 0.0 {
            p = end_point(k,e,hollow_rho(k,e,a),a);
        }
        around = inner_point(k,u,a + dt) - inner_point(k,u,a - dt);
        along = inner_point(k,u + du,a) - inner_point(k,u - du,a);
    } else {
        u = wall(k,t,a);
        p = point(k,u,a);
        around = point(k,u,a + dt) - point(k,u,a - dt);
        along = point(k,u + du,a) - point(k,u - du,a);
        bark = 1.0 - bare(k,u,a);
    }
    let f = frame(k,u);
    let normal = safe(cross(around,along), radial(f,a)) * select(1.0,-1.0,inner);
    let uv = vec2f(f32(j) / f32(h.sides),u * data[k + 1u].z / (TAU * data[k + 1u].x));
    let decay = max(rot(p), select(0.0,data[2].w,inner));
    let colour = select(side(bark,decay),hollow_colour(),inner);
    let wood = vec4f(select(0.0,2.0,inner),distance(p,f.p),bark,decay);
    if row < h.rows && j < h.sides {
        let v = v0 + local;
        quad(i0 + 6u * (row * h.sides + j),v,v + 1u,v + width,v + width + 1u,!inner);
    }
    return Native(vertex(h,p,normal,uv,colour,select(u32(controls[24].w),0u,inner)),
        tangent(normal,around,along),wood,vec4f(0),vec4f(0));
}

fn cap_normal(k: u32, e: u32, rho: f32, a: f32, dr: f32, dt: f32) -> vec3f {
    let r = max(rho,dr);
    let across = end_point(k,e,min(1.0,r + dr),a) - end_point(k,e,max(0.0,r - dr),a);
    let around = end_point(k,e,r,a + dt) - end_point(k,e,r,a - dt);
    return safe(cross(across,around) * end_sign(e), frame(k,plane(k,e)).t * end_sign(e));
}

fn cap_rings(h: Patch) -> u32 {
    let k = limb(h.instance);
    let wood = data[end_at(k,h.flags)].x != 4.0;
    return h.rows + 2u * u32(wood) + u32(data[k + 3u][h.flags] > 0.0);
}

fn cap(h: Patch, v0: u32, i0: u32, local: u32) -> Native {
    let k = limb(h.instance);
    let e = h.flags;
    let kind = data[end_at(k,e)].x;
    let wood = kind != 4.0;
    let open = data[k + 3u][e] > 0.0;
    let rings = cap_rings(h);
    let centre = local == rings * h.sides;
    // End cap vertices are column-major with a single, shared fan centre.
    let row = local % rings;
    let j = local / rings;
    let a = angle(j,h.sides);
    let u = plane(k,e);
    let f = frame(k,u);
    var outline = 0.0;
    for (var n = 0u; n < 8u; n++) { outline += nominal(k,u,f32(n) * TAU / 8.0); }
    let uv_scale = 0.5 / max(1e-4, outline / 8.0);
    let wall_u = end_u(k,e,1.0,a);
    var rho = 1.0;
    if centre { rho = 0.0; }
    else if row > 0u {
        if wood {
            rho = bark_rho(k,e,a);
            if row > 2u {
                var inner = 0.0;
                if open { inner = hollow_rho(k,e,a); }
                let t = f32(row - 2u) / f32(h.rows);
                rho = select(rho + (inner - rho) * t, inner, open && row + 1u == rings);
            }
        } else {
            rho = 1.0 - f32(row) / f32(h.rows);
        }
    }
    var p: vec3f;
    if row == 0u && !centre { p = point(k,wall_u,a); }
    else { p = end_point(k,e,rho,a); }
    let n = cap_normal(k,e,rho,a,0.5 / f32(h.rows),PI / f32(h.sides));
    let v = p - f.p;
    let uv = vec2f(0.5) + select(vec2f(dot(v,f.n),dot(v,f.b)) * uv_scale,vec2f(0),centre);
    let distance_to_axis = select(length(v - f.t * dot(v,f.t)),0.0,centre);
    let decay = rot(p);
    let end_wood = wood && (centre || row >= 2u);
    let bark = select(1.0 - bare(k,select(wall_u,u,centre),a),0.0,end_wood);
    let zone = select(0.0,select(1.0,3.0,kind < 2.0),wood);
    let colour = select(side(bark,decay),sapwood(rho,decay),end_wood);
    let mat = select(u32(controls[24].w),3u * u32(controls[25].w),end_wood);
    if !centre && !(wood && row == 1u) {
        let band = row - u32(wood && row > 1u);
        let first = v0 + local;
        let next = v0 + ((j + 1u) % h.sides) * rings + row;
        let start = i0 + 6u * band * h.sides;
        if row + 1u < rings { quad(start + 6u * j,first,next,first + 1u,next + 1u,e == 1u); }
        else if !open { triangle(start + 3u * j,first,next,h.end - 1u,e == 1u); }
    }
    return Native(vertex(h,p,n,uv,colour,mat),tangent(n,f.n,f.b),vec4f(zone,distance_to_axis,bark,decay),vec4f(0),vec4f(0));
}

fn blind(h: Patch, v0: u32, i0: u32, local: u32) -> Native {
    let k = limb(h.instance);
    let e = h.part;
    let row = local / h.sides;
    let j = local % h.sides;
    let u = hollow_limit(k,e,0.0);
    let f = frame(k,u);
    let dir = f.t * end_sign(e);
    let depth = 0.5 * inner_radius(k,u,0.0);
    let rho = 1.0 - f32(row + 1u) / f32(h.rows);
    let a = angle(j,h.sides);
    let p = f.p + (inner_point(k,u,a) - f.p) * rho + dir * depth * sqrt(max(0.0,1.0 - rho * rho));
    let along = dot(p - f.p,dir);
    let across = p - f.p - dir * along;
    let r = max(1e-6,inner_radius(k,u,a));
    let n = safe(-(across / (r * r) + dir * along / max(1e-12,depth * depth)),-dir);
    let uv = vec2f(f32(j) / f32(h.sides),0);
    let previous = select(v0 + (row - 1u) * h.sides,h.flags,row == 0u);
    let start = i0 + 6u * row * h.sides;
    if row + 1u == h.rows {
        for (var i = 0u; i < h.sides; i++) {
            triangle(start + 3u * i,previous + i,previous + (i + 1u) % h.sides,v0 + local,e == 0u);
        }
    } else {
        let next = (j + 1u) % h.sides;
        quad(start + 6u * j, previous + j,previous + next,v0 + local,v0 + row * h.sides + next,e == 0u);
    }
    return Native(vertex(h,p,n,uv,hollow_colour(),0u),tangent(n,f.n,f.b),vec4f(2,0,0,data[2].w),vec4f(0),vec4f(0));
}

fn ribbon(h: Patch, v0: u32, i0: u32, local: u32) -> Native {
    let k = limb(h.instance);
    let row = local / 2u;
    let u = f32(row) / f32(h.rows);
    let f = frame(k,u);
    let r = nominal(k,u,0.0);
    let bark = 1.0 - bare(k,u,0.0);
    let colour = side(bark,rot(f.p));
    let across = select(f.n,f.b,h.mode == 6u);
    let n = select(f.b,f.n,h.mode == 6u);
    let uv = vec2f(f32(local % 2u),u * data[k + 1u].z / (TAU * data[k + 1u].x));
    let offset = (uv.x * 2.0 - 1.0) * r;
    if row < h.rows && local % 2u == 0u {
        let v = v0 + local;
        quad(i0 + row * 6u,v,v + 1u,v + 2u,v + 3u,true);
    }
    return Native(vertex(h,f.p + across * offset,n,uv,colour,u32(controls[24].w)),vec4f(across,1),
        vec4f(0,r,bark,0),vec4f(f.p,offset),vec4f(f.t,0));
}

// A leafy shoot. It can have a second one at right angles.
fn sprout(h: Patch, v0: u32, i0: u32, local: u32) -> Native {
    let k = card_at(h.instance);
    let origin = data[k];
    let size = sprout_size();
    let pane = local / size.x;
    let corner = local % size.x;
    var q = data[k + 1u];
    if pane > 0u { q = qmul(q,axis_angle(UP,0.5 * PI)); }

    let list = sprout_triangles(corner);
    for (var j = 0u; j < list.count; j++) {
        let v = list.corners[j] + v0 + pane * size.x;
        triangle(i0 + 3u * (pane * size.y + list.first + j),v.x,v.y,v.z,true);
    }

    let shoot = derive(seed(controls[18].y),2u * h.instance + pane);
    let s = sprout_point(shoot,corner);
    let p = rotate(q,s.position * origin.w) + origin.xyz;
    let w = vec4f(rotate(q,s.tangent.xyz),s.tangent.w);
    return Native(Vertex(p,4u,rotate(q,s.normal),h.flags,s.colour,2u,vec2f(0),vec2u(0)),
        w,vec4f(0),vec4f(0),vec4f(0));
}

@compute @workgroup_size(64)
fn emit(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) count: vec3u) {
    if draw[6] != 0u || id.y >= draw[5] { return; }
    let prev = headers[id.y];
    let h = headers[id.y + 1u];
    for (var i = id.x; i < h.end - prev.end; i += count.x * 64u) {
        var v: Native;
        switch h.mode {
            case 0u, 2u: { v = sheet(h,prev.end,prev.data,i); }
            case 1u: { v = cap(h,prev.end,prev.data,i); }
            case 3u: { v = blind(h,prev.end,prev.data,i); }
            case 5u: { v = sprout(h,prev.end,prev.data,i); }
            default: { v = ribbon(h,prev.end,prev.data,i); }
        }
        vertices[prev.end + i] = v;
    }
}

// Closes the seams around each end cap. The compiler may round the same
// expression differently in `sheet` and `cap`, so neighbouring patches share
// a rim only when one copies the other's positions. A stem's patches follow
// one another: outer wall, base cap, tip cap, then the hollow's wall, if any.
@compute @workgroup_size(64)
fn weld(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) count: vec3u) {
    if draw[6] != 0u || id.y >= draw[5] { return; }
    let h = headers[id.y + 1u];
    if h.mode != 1u { return; }
    let e = h.flags;
    let first = headers[id.y].end;
    let rings = cap_rings(h);
    let width = h.sides + 1u;

    // The cap's outer ring takes the wall's last row at this end.
    let outer = id.y - 1u - e;
    let wall_rim = headers[outer].end + e * headers[outer + 1u].rows * width;
    for (var j = id.x; j < h.sides; j += count.x * 64u) {
        vertices[first + j * rings].v.position = vertices[wall_rim + j].v.position;
    }

    // An open hollow's wall takes the cap's inner ring.
    if data[limb(h.instance) + 3u][e] == 0.0 { return; }
    let inner = id.y + 2u - e;
    let hollow_rim = headers[inner].end + e * headers[inner + 1u].rows * width;
    for (var j = id.x; j < width; j += count.x * 64u) {
        let ring = first + (j % h.sides) * rings + rings - 1u;
        vertices[hollow_rim + j].v.position = vertices[ring].v.position;
    }
}

@compute @workgroup_size(64)
fn expand(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= draw[0] { return; }
    if i == 0u { bounds.embed_depth = data[0].z; bounds.embed_scale = 1.0; }
    let v = vertices[indices[i]].v;
    preview[i] = v;
    let lo = encode_ordered_vec3f(-v.position);
    let hi = encode_ordered_vec3f(v.position);
    for (var j = 0u; j < 3u; j++) {
        atomicMax(&bounds.extrema[j],lo[j]);
        atomicMax(&bounds.extrema[j + 3u],hi[j]);
    }
}
