// Skirts and water for a committed chunk. The chunk's own mesh is copied
// out unchanged beside them.
import package::surface::{Vertex,Info};
import package::tile::DONE;
public import workgroup::context::WORKGROUP_SIZE;

struct Capture {
    stride:u32, origin:u32, revision:u32, water:u32, depth:f32,
}
struct WaterSite {level:f32, distance:f32, gap:f32, flags:u32}
struct Shore {position:vec3f, index:u32}
struct Rim {
    position:vec3f, top:u32, normal:vec3f, pad:u32,
    indices:array<u32,12>,
}
struct Extras {
    revision:u32, perimeter:u32, count:u32, pad:u32,
    sides:array<Rim,256>,
}
@group(0) @binding(0) var<storage,read> cfg:Capture;
@group(0) @binding(1) var<storage,read> info:Info;
@group(0) @binding(2) var<storage,read> vertices:array<Vertex>;
@group(0) @binding(3) var<storage,read> sites:array<WaterSite>;
@group(0) @binding(4) var<storage,read_write> extras:Extras;
@group(0) @binding(5) var<storage,read_write> shores:array<Shore>;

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
        shores[start+i]=Shore(vec3f(xz.x,y,xz.y),start+i);
    }
    return start+3u;
}

// Stable row-major ordering of water triangles. Each lane counts one
// row, then writes it at the exclusive prefix of the preceding rows.
var<workgroup> counts:array<u32,64>;
@compute @workgroup_size(WORKGROUP_SIZE)
fn capture_stream(@builtin(local_invocation_index) lane:u32) {
    let r=info.committed;
    if r.status!=DONE || r.revision!=cfg.revision {return;}
    // A mesh's border vertices come first, in order around the chunk.
    // Euler's formula gives how many there are.
    let n=2u*r.vertices-r.faces-2u;
    if n<4u || n>256u {return;}
    for(var i=lane;i<n;i+=WORKGROUP_SIZE){
        let next=(i+1u)%n;
        let v=vertices[i];
        let a=r.vertices+i;
        let b=r.vertices+next;
        // A steep drop can expose the skirt from inside either chunk.
        extras.sides[i]=Rim(v.position-vec3f(0.,cfg.depth,0.),i,v.normal,0u,
            array(i,next,b,i,b,a,i,b,next,i,a,b));
    }
    if lane==0u {
        extras.revision=r.revision;
        extras.perimeter=n;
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
