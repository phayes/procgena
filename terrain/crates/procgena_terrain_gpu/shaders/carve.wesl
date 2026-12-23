// Each station is part of an existing regional plan. Eligibility, distance,
// cutting, filling and classification are evaluated independently per point.
import package::procgena_gradient::terrain_hash;
import package::stencil::{EPSILON,PROBES,offset_at};
import package::survey::{Survey,UNLABELLED};
public import workgroup::context::WORKGROUP_SIZE;

struct Settings {
    first:vec2f, step:f32, stride:u32,
    cells:vec2i, columns:u32, rows:u32,
    gully:vec2i, seed:u32, edges:u32,
    count:u32, stencil:f32, curvature:f32, points:u32,
    // When shape probes lie on the grid, ring is their offset in grid steps
    // and margin is the number of extra samples on each side. Both are zero
    // when each position has its own probes.
    ring:u32, margin:u32,
    // Number of heights per point. A full survey uses PROBES. Skipping
    // landforms leaves the centre and four heights for slope.
    probes:u32, pad:u32,
}
struct Station {
    line:vec4f, section:vec4f,
    a:vec4f, b:vec4f, c:vec4f, d:vec4f,
    road:u32, pond:u32, depth:f32, gullies:u32,
}
struct Context {
    water:f32, water_distance:f32, road_distance:f32, flags:u32,
}
@group(0) @binding(0) var<storage,read> cfg:Settings;
@group(0) @binding(1) var<storage,read> edges:array<vec4f>;
@group(0) @binding(2) var<storage,read> stations:array<Station>;
@group(0) @binding(3) var<storage,read> cells:array<u32>;
@group(0) @binding(4) var<storage,read> natural:array<vec2f>;
@group(0) @binding(5) var<storage,read_write> ground:array<vec2f>;
@group(0) @binding(6) var<storage,read_write> context:array<Context>;
@group(0) @binding(7) var<storage,read> positions:array<vec4f>;
@group(0) @binding(8) var<storage,read_write> survey:array<Survey>;

fn owned(q:vec2f)->bool {
    if cfg.edges==0u {return true;}
    var inside=false;
    for(var i=0u;i<cfg.edges;i++){
        let a=edges[i].xy;
        let b=edges[i].zw;
        if (a.y>q.y)!=(b.y>q.y) {
            if q.x<mix(a.x,b.x,(q.y-a.y)/(b.y-a.y)) {inside=!inside;}
        }
    }
    return inside;
}
fn softer(a:f32,b:f32,k:f32)->f32 {
    let d=max(0.,k-abs(a-b));
    return min(a,b)-d*d*0.25/max(k,1.e-12);
}
fn ease(u:f32)->f32 {
    let t=saturate(u);
    return t*t*t*(t*(6.*t-15.)+10.);
}
fn point(s:Station,q:vec2f)->vec4f {
    let d=s.line.zw-s.line.xy;
    let delta=q-s.line.xy;
    let t=saturate(dot(delta,d)/max(dot(d,d),1.e-16));
    let v=d*t-delta;
    return vec4f(v,length(v),t);
}

// The two stripe octaves use the original signed-cell hash. Work relative
// to a fixed integer cell origin to keep distant valleys stable.
fn stripes(q:vec2f,flow:vec2f,octave:u32)->f32 {
    let spacing=40./f32(1u+octave);
    let centre=vec2i(floor(q/spacing));
    let perp=vec2f(-flow.y,flow.x);
    var phase=vec2f(0.);
    var total=0.;
    for(var z=-1;z<=1;z++) {
        for(var x=-1;x<=1;x++) {
            let cell=centre+vec2i(x,z);
            let h=terrain_hash(cfg.gully*i32(1u+octave)+cell,cfg.seed^octave);
            let jitter=(vec2f(vec2u(h&65535u,h>>16u))/65535.-0.5)*0.6;
            let d=q/spacing-(vec2f(cell)+0.5+jitter);
            let r=dot(d,d);
            if r>=1.44 {continue;}
            let w=exp(-2.*r)-exp(-2.88);
            let a=6.28318530718*dot(d,perp);
            phase+=w*vec2f(cos(a),sin(a));
            total+=w;
        }
    }
    return phase.x/max(max(length(phase),0.5*total),1.e-8);
}
fn valley(q:vec2f,s:Station,h:f32,p:vec4f,level:f32,road_fade:f32)->f32 {
    let gap=p.z-s.section.z;
    if gap<=0. {
        let r=p.z/s.section.z;
        return -softer(level-s.depth*(1.-r*r)-h,0.,0.5);
    }
    let delta=s.line.zw-s.line.xy;
    let axis=delta/max(length(delta),1.e-8);
    let left=saturate(0.5+0.5*dot(vec2f(-axis.y,axis.x),q-s.line.xy)/p.z);
    let shape=mix(mix(s.b.xyz,s.a.xyz,left),mix(s.d.xyz,s.c.xyz,left),p.w);
    if gap>=shape.z {return 0.;}
    let x=max(0.,gap-shape.x);
    let u=x/(shape.z-shape.x);
    let fade=1.-u*u;
    let ramp=select(x-4.,x*x/16.,x<8.);
    let profile=level+shape.y*ramp;
    var lowering=-softer(profile-h,0.,0.5)*fade*fade;
    if s.gullies!=0u && road_fade>0. && x>0. && h-lowering>level {
        let most=min(0.15*(h-lowering-level),6.)*6.75*u*(1.-u)*(1.-u);
        let flow=p.xy/p.z;
        let groove=0.5+(stripes(q,flow,0u)+0.5*stripes(q,flow,1u))/3.;
        lowering+=road_fade*most*groove*groove;
    }
    return lowering;
}

struct Road {distance:f32, half_width:f32, level:f32, section:vec4f}
fn past(q:vec2f,extremity:vec4f)->f32 {
    let along=max(0.,dot(q-extremity.xy,extremity.zw));
    return along*along*99.;
}
// Mix sections near a bend by nearness to individual segments. Renormalize
// the running sum whenever a closer segment is encountered.
fn road_view(q:vec2f,start:u32,end:u32)->Road {
    let first=stations[cells[start]];
    let extension=past(q,first.c)+past(q,first.d);
    var nearest=1.e20;
    var total=0.;
    var section=vec4f(0.);
    var shape=vec2f(0.);
    for(var k=start;k<end;k++){
        let s=stations[cells[k]];
        let p=point(s,q);
        let d=sqrt(dot(p.xy,p.xy)+extension);
        let scale=exp(min(0.,(d-nearest)*10.));
        let w=exp(min(0.,(nearest-d)*10.));
        nearest=min(d,nearest);
        if w<1.e-12 {continue;}
        total=total*scale+w;
        section=section*scale+w*mix(s.a,s.b,p.w);
        shape=shape*scale+w*mix(s.section.xz,s.section.yw,p.w);
    }
    return Road(nearest,shape.y/total,shape.x/total,section/total);
}
struct Band {low:f32,high:f32,beyond:f32,wall:bool}
fn road_band(r:Road)->Band {
    let edge=r.half_width+r.section.x;
    let beyond=r.distance-edge;
    let d=min(r.distance,edge);
    let crown=select(d,d*d+0.25,d<0.5);
    let level=r.level-r.section.y*(crown-0.25);
    let x=max(0.,beyond-(40.-r.section.x-3.));
    let wall=20.*x/max(1.e-7,1.-pow(x/3.,8.));
    return Band(level-r.section.w*max(0.,beyond)-wall,level+r.section.z*max(0.,beyond)+wall,beyond,x>0.);
}
fn road_end(start:u32,end:u32)->u32 {
    let road=stations[cells[start]].road;
    var k=start+1u;
    while k<end && stations[cells[k]].road==road {k++;}
    return k;
}

@compute @workgroup_size(WORKGROUP_SIZE)
fn carve(@builtin(global_invocation_id) id:vec3u){
    if id.x>=arrayLength(&ground){return;}
    let site=id.x%cfg.count;
    let layer=id.x/cfg.count;
    var centre=cfg.first+vec2f(vec2u(site%cfg.stride,site/cfg.stride))*cfg.step;
    if cfg.points!=0u {
        // A zero in the last float marks an unused point.
        if positions[site].w==0. {return;}
        centre=cfg.first+positions[site].xy;
    }
    // Sample all adjacent shape probes from the *same region* as the
    // centre, even when the stencil straddles a boundary.
    if !owned(centre) {return;}
    let q=centre+offset_at(layer,cfg.stencil);
    let cell=clamp(vec2i(floor(q/64.))-cfg.cells,vec2i(0),vec2i(i32(cfg.columns)-1,i32(cfg.rows)-1));
    let head=3u*(u32(cell.y)*cfg.columns+u32(cell.x));
    let start=cells[head];
    let split=cells[head+1u];
    let end=cells[head+2u];
    let src=natural[id.x];
    let h=src.x;
    var road_gap=40.;
    for(var k=split;k<end;){
        let next=road_end(k,end);
        let r=road_view(q,k,next);
        road_gap=min(road_gap,r.distance-r.half_width);
        k=next;
    }
    let road_fade=ease((road_gap-10.)/30.);
    var lowering=0.;
    var water=-1.e30;
    var nearest=40.;
    var pond=false;
    for(var k=start;k<split;k++){
        let s=stations[cells[k]];
        let p=point(s,q);
        let level=mix(s.section.x,s.section.y,p.w);
        let gap=p.z-s.section.z;
        if gap<=0. {water=max(water,level);}
        if max(0.,gap)<nearest || (max(0.,gap)==nearest && s.pond!=0u) {
            nearest=max(0.,gap);
            pond=s.pond!=0u;
        }
        lowering=max(lowering,valley(q,s,h,p,level,road_fade));
    }
    let uncut=h-lowering;
    var y=uncut;
    var last=end;
    while last>split {
        var k=last-1u;
        let road=stations[cells[k]].road;
        while k>split && stations[cells[k-1u]].road==road {k--;}
        let r=road_view(q,k,last);
        if r.distance-r.half_width<40. {
            let b=road_band(r);
            let soft=0.2*saturate(b.beyond);
            y=-softer(-softer(y,b.high,soft),-b.low,soft);
        }
        last=k;
    }
    ground[id.x]=vec2f(y,src.y);
    if layer!=0u{return;}
    var flags=select(0u,1u,water>y);
    if nearest<=8. || flags==1u {flags|=select(2u,4u,pond);}
    if cfg.stencil<=0. {
        context[id.x]=Context(water,nearest,road_gap,flags);
        return;
    }
    if nearest<30. && water<=y {
        var weight=0.;
        var levels=0.;
        for(var k=start;k<split;k++){
            let s=stations[cells[k]];
            let p=point(s,q);
            let gap=max(0.,p.z-s.section.z);
            let w=(1.-ease((gap-nearest)/10.))/((1.+gap)*(1.+gap));
            levels+=w*mix(s.section.x,s.section.y,p.w);
            weight+=w;
        }
        let above=y-levels/max(1.e-16,weight);
        if above<1. {flags|=32u;}
        if above<=2. && nearest<=8. {flags|=128u;}
    }
    var road_distance=40.;
    for(var k=split;k<end;){
        let next=road_end(k,end);
        let r=road_view(q,k,next);
        for(var j=k;j<next;j++){
            let s=stations[cells[j]];
            let p=point(s,q);
            road_distance=min(road_distance,max(0.,p.z-mix(s.section.z,s.section.w,p.w)));
        }
        let gap=r.distance-r.half_width;
        if gap<=0. {flags|=8u;}
        else if gap<40. && gap>r.section.x {
            let b=road_band(r);
            let cut=uncut>b.high && abs(y-b.high)<=0.2;
            let fill=uncut<b.low && abs(y-b.low)<=0.2;
            if cut || fill {
                flags|=16u;
                if b.wall || select(r.section.w,r.section.z,cut)>=2.14450692 {flags|=64u;}
            }
        }
        k=next;
    }
    context[id.x]=Context(water,nearest,road_distance,flags);
}

// Returns ground height and World elevation for position p. As in offset_at,
// k selects the position itself (0), a neighbour used to measure how the
// ground bends (1–8), or a nearby point used to measure slope (9–12).
fn probe(p:u32,k:u32)->vec2f {
    // Without the eight heights used to identify landforms, slope probes 9–12
    // occupy slots 1–4 directly after the centre.
    if cfg.ring==0u {return ground[p+select(k,k+cfg.probes-PROBES,k>8u)*cfg.count];}
    // The grid holds the centre and shape samples. The four groups of slope
    // samples follow it in the buffer, one group per direction.
    if k>8u {return ground[arrayLength(&ground)-(13u-k)*cfg.count+p];}
    let width=cfg.stride-2u*cfg.margin;
    let at=vec2i(vec2u(p%width,p/width)+cfg.margin)+vec2i(offset_at(k,1.))*i32(cfg.ring);
    return ground[u32(at.y)*cfg.stride+u32(at.x)];
}

fn label(y:f32,p:u32,g:vec2f,flags:u32)->u32 {
    if (flags&1u)!=0u {return select(7u,8u,(flags&4u)!=0u);}
    if (flags&8u)!=0u {return 9u;}
    let slope=sqrt(dot(g,g)/(1.+dot(g,g)));
    if slope>=0.819152 || (flags&64u)!=0u {return 2u;}
    if (flags&128u)!=0u {return select(10u,11u,(flags&4u)!=0u);}
    let s2=cfg.stencil*cfg.stencil;
    let xx=(probe(p,1u).x+probe(p,2u).x-2.*y)/s2;
    let zz=(probe(p,3u).x+probe(p,4u).x-2.*y)/s2;
    let xz=(probe(p,5u).x-probe(p,6u).x-probe(p,7u).x+probe(p,8u).x)/(4.*s2);
    let mean=0.5*(xx+zz);
    let spread=length(vec2f(0.5*(xx-zz),xz));
    let most=spread-mean;
    let least=-mean-spread;
    let t=cfg.curvature;
    if least>=max(t,most/3.) {return 4u;}
    if -most>=max(t,-least/3.) {return 6u;}
    if most>=t || least<=-t {return select(5u,3u,most>=-least);}
    return select(0u,1u,slope>=0.342020);
}
fn surveyed(p:u32,c:Context)->Survey {
    let y=probe(p,0u);
    let g=vec2f(probe(p,9u).x-probe(p,10u).x,probe(p,11u).x-probe(p,12u).x)/(2.*EPSILON);
    var landform=UNLABELLED;
    if cfg.probes==PROBES {landform=label(y.x,p,g,c.flags);}
    return Survey(y.x,y.y,g,landform,c.flags&63u,c.water_distance,c.road_distance,vec2i(0));
}
@compute @workgroup_size(WORKGROUP_SIZE)
fn survey_labels(@builtin(global_invocation_id) id:vec3u){
    if id.x>=cfg.count{return;}
    survey[id.x]=surveyed(id.x,context[id.x]);
}
// Ground without rivers or roads: both lie at the farthest distance surveyed.
@compute @workgroup_size(WORKGROUP_SIZE)
fn survey_natural(@builtin(global_invocation_id) id:vec3u){
    if id.x>=cfg.count{return;}
    survey[id.x]=surveyed(id.x,Context(-1.e30,40.,40.,0u));
}
