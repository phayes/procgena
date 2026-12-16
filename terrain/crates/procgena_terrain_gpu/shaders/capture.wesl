// Auxiliary draw streams attached to a committed chunk. A common boundary
// lattice gives neighbouring levels identical positions, slopes and knots.
// The original oriented boundary is an ordered subset of the new one.
import package::surface::{Vertex,Info};
import package::tile::DONE;
public import workgroup::context::WORKGROUP_SIZE;

struct Capture {
    stride:u32, origin:u32, revision:u32, water:u32,
    depth:f32, factor:u32, step:f32,
}
struct WaterSite {level:f32, distance:f32, gap:f32, flags:u32}
struct Shore {position:vec3f, index:u32}
struct Rim {
    position:vec3f, top:u32, normal:vec3f, pad:u32,
    indices:array<u32,12>,
}
struct Extras {
    revision:u32, perimeter:u32, count:u32, added:u32,
    sides:array<Rim>,
}
// The TIN has room for 4096 vertices, 8192 faces. Each new boundary
// point adds precisely one triangle. Space for 4096 additional points.
struct Product {
    vertices:array<Vertex,8192>, indices:array<u32,36864>, water:array<Shore>,
}
@group(0) @binding(0) var<storage,read> cfg:Capture;
@group(0) @binding(1) var<storage,read> info:Info;
@group(0) @binding(2) var<storage,read> vertices:array<Vertex>;
@group(0) @binding(3) var<storage,read> sites:array<WaterSite>;
@group(0) @binding(4) var<storage,read_write> extras:Extras;
@group(0) @binding(5) var<storage,read> indices:array<u32>;
@group(0) @binding(6) var<storage,read> strips:array<vec2f>;
@group(0) @binding(7) var<storage,read_write> product:Product;

fn edge_vertex(i:u32,n:u32)->Vertex {
    let side=i/n;
    let u=select(i%n,n-i%n,side>=2u);
    var p=vec2u(u,0u);
    if side==1u {p=vec2u(n,u);}
    if side==2u {p=vec2u(u,n);}
    if side==3u {p=vec2u(0u,u);}
    var stride=cfg.stride;
    var j=cfg.origin+p.x+stride*p.y;
    if cfg.factor>1u {
        // Four 3-wide strips, each with a one-cell halo in both axes.
        stride=select(n+3u,3u,(side&1u)!=0u);
        j=side*3u*(n+3u)+stride+1u+u*select(1u,stride,(side&1u)!=0u);
    }
    let normal=normalize(vec3f(strips[j-1u].x-strips[j+1u].x,2.*cfg.step,
        strips[j-stride].x-strips[j+stride].x));
    let pos=vec3f(f32(p.x)*cfg.step,strips[j].x,f32(p.y)*cfg.step);
    // Intermediate knots have no source index on the coarser lattice.
    var sample=0xffffffffu;
    if u%cfg.factor==0u {sample=(p.y/cfg.factor)*65u+(p.x/cfg.factor);}
    return Vertex(pos,sample,normal,strips[j].y);
}

// Boundary numbering starts at the smallest XZ corner and follows +X.
fn mapped(id:u32,boundary:u32,added:u32)->u32 {
    if id>=boundary {return id+added;}
    let p=vertices[id].sample_id;
    let x=p%65u;
    let z=p/65u;
    if z==0u {return x*cfg.factor;}
    if x==64u {return (64u+z)*cfg.factor;}
    if z==64u {return (192u-x)*cfg.factor;}
    return (256u-z)*cfg.factor;
}
fn write_face(f:u32,a:u32,b:u32,c:u32) {
    product.indices[3u*f]=a;
    product.indices[3u*f+1u]=b;
    product.indices[3u*f+2u]=c;
}

// A triangle traverses the ring in descending order. Each new point
// reserves one deterministic output face, following the original faces.
// At a corner a second edge can need a fan too. Split the first fan up
// to the last new point, then pivot the second fan around that point.
fn stitch(f:u32,boundary:u32,added:u32,faces:u32) {
    let ring=boundary+added;
    let ids=vec3u(indices[f*3u],indices[f*3u+1u],indices[f*3u+2u]);
    let m=vec3u(mapped(ids.x,boundary,added),mapped(ids.y,boundary,added),mapped(ids.z,boundary,added));
    let follows=(ids.yzx+1u)%boundary==ids;
    let len=(m+ring-m.yzx)%ring;
    let split=vec3u(follows)&vec3u(ids.yzx<vec3u(boundary))&vec3u(len>vec3u(1u));
    if all(split==vec3u(0u)) {write_face(f,m.x,m.y,m.z);return;}
    var k=0u;
    while split[k]==0u || split[(k+2u)%3u]!=0u {k++;}
    let j=(k+1u)%3u;
    let l=(k+2u)%3u;
    let b=m[j];
    let c=m[l];
    for(var t=1u;t<len[k];t++){
        write_face(faces+b-ids[j]+t-1u,(b+t+1u)%ring,b+t,c);
    }
    if split[j]==0u {write_face(f,b+1u,b,c);return;}
    for(var t=1u;t<len[j];t++){
        write_face(faces+c-ids[l]+t-1u,(c+t+1u)%ring,c+t,b+1u);
    }
    write_face(f,c+1u,c,b+1u);
}

fn water_triangle(a:vec2u,b:vec2u,c:vec2u,start:u32)->u32 {
    let coords=array(a,b,c);
    var level=array<f32,3>();
    var wet=array<bool,3>();
    var sum=0.;
    var n=0.;
    for(var i=0u;i<3u;i++){
        let s=sites[cfg.origin+coords[i].x+coords[i].y*cfg.stride];
        level[i]=s.level;
        wet[i]=(s.flags&1u)!=0u;
        if wet[i] {sum+=s.level; n+=1.;}
    }
    if n==0. {return start;}
    for(var i=0u;i<3u;i++){
        let xz=vec2f(coords[i]);
        let y=select(sum/n,level[i],wet[i]);
        product.water[start+i]=Shore(vec3f(xz.x,y,xz.y),start+i);
    }
    return start+3u;
}

// The adaptive mesh was audited at publication. Check that the new
// partitions retain upward winding and exactly cover the projected square.
var<workgroup> projected:atomic<u32>;
var<workgroup> invalid:atomic<u32>;
fn audit_face(f:u32,limit:u32)->u32 {
    let ids=vec3u(product.indices[f*3u],product.indices[f*3u+1u],product.indices[f*3u+2u]);
    if any(ids>=vec3u(limit)) {atomicStore(&invalid,1u);return 0u;}
    let a=vec2i(product.vertices[ids.x].position.xz/cfg.step);
    let b=vec2i(product.vertices[ids.y].position.xz/cfg.step)-a;
    let c=vec2i(product.vertices[ids.z].position.xz/cfg.step)-a;
    let twice=b.y*c.x-b.x*c.y;
    if twice<=0 {atomicStore(&invalid,1u);return 0u;}
    return u32(twice);
}

// Stable row-major ordering of water triangles. Each lane counts one
// row, then writes it at the exclusive prefix of the preceding rows.
var<workgroup> counts:array<u32,64>;
@compute @workgroup_size(WORKGROUP_SIZE)
fn capture_stream(@builtin(local_invocation_index) lane:u32) {
    let r=info.committed;
    if r.status!=DONE || r.revision!=cfg.revision {return;}
    // Euler's formula gives the original boundary size.
    let old=2u*r.vertices-r.faces-2u;
    let n=256u*cfg.factor;
    if old<4u || old>256u || n>4096u {return;}
    let added=n-old;
    for(var i=lane;i<n;i+=WORKGROUP_SIZE){
        let next=(i+1u)%n;
        let v=edge_vertex(i,n/4u);
        product.vertices[i]=v;
        let a=r.vertices+added+i;
        let b=r.vertices+added+next;
        // A steep drop can expose the skirt from inside either chunk.
        extras.sides[i]=Rim(v.position-vec3f(0.,cfg.depth,0.),i,v.normal,0u,
            array(i,next,b,i,b,a,i,b,next,i,a,b));
    }
    for(var i=lane+old;i<r.vertices;i+=WORKGROUP_SIZE){
        product.vertices[i+added]=vertices[i];
    }
    for(var f=lane;f<r.faces;f+=WORKGROUP_SIZE){
        stitch(f,old,added,r.faces);
    }
    storageBarrier();
    var area=0u;
    for(var f=lane;f<r.faces+added;f+=WORKGROUP_SIZE){
        area+=audit_face(f,r.vertices+added);
    }
    atomicAdd(&projected,area);
    workgroupBarrier();
    if lane==0u {
        let ok=atomicLoad(&invalid)==0u && atomicLoad(&projected)==2u*(n/4u)*(n/4u);
        extras.revision=select(0u,r.revision,ok);
        extras.perimeter=n;
        extras.added=added;
    }
    if cfg.water==0u {return;}
    let row=cfg.origin+cfg.stride*lane;
    var total=0u;
    for(var x=0u;x<64u;x++){
        let a=sites[row+x].flags&1u;
        let b=sites[row+x+1u].flags&1u;
        let c=sites[row+x+1u+cfg.stride].flags&1u;
        let d=sites[row+x+cfg.stride].flags&1u;
        let even=(x+lane)%2u==0u;
        total+=3u*select((a|d|b)+(d|c|b),(a|d|c)+(a|c|b),even);
    }
    counts[lane]=total;
    workgroupBarrier();
    var first=0u;
    for(var j=0u;j<lane;j++){first+=counts[j];}
    if lane==63u {extras.count=first+total;}
    if total==0u{return;}
    for(var x=0u;x<64u;x++){
        let a=vec2u(x,lane);
        let b=a+vec2u(1,0);
        let c=a+vec2u(1,1);
        let d=a+vec2u(0,1);
        if (x+lane)%2u==0u {
            first=water_triangle(a,d,c,first);
            first=water_triangle(a,c,b,first);
        } else {
            first=water_triangle(a,d,b,first);
            first=water_triangle(d,c,b,first);
        }
    }
}
