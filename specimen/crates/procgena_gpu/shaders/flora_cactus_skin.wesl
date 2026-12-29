// The texture of a cactus. Its skin fills the lower seven eighths: across the picture it follows
// the stem and repeats, and up the picture it goes around the stem once. The strip above holds
// four plain tiles, for bark, leaves, petals and fruit. After ProcThreeTree 2.31.0,
// nature/cactus-skin.js. See flora/LICENSE-TreeGen.
//
// The stems of `flora_plan_cacti` follow the same ribs and areoles, so the spines of the mesh
// stand on the cushions painted here. All colours are sRGB.
import package::flora_paint_common::{p, Texel, PI, noise, cells, rand};

const TAU=6.28318530717959;
const SHARE=0.875;
const INSET=0.02;

fn smooth_step(x:f32)->f32 {let t=saturate(x); return t*t*(3.0-2.0*t);}
fn linear(c:vec3f)->vec3f {return select(pow((c+0.055)/1.055,vec3f(2.4)),c/12.92,c<=vec3f(0.04045));}
fn encoded(c:vec3f)->vec3f {return select(1.055*pow(c,vec3f(1.0/2.4))-0.055,c*12.92,c<=vec3f(0.0031308));}
fn body()->vec3f {return mix(linear(p.leaf),linear(vec3f(196.0,200.0,187.0)/255.0),p.coat.pale);}

// The height of the skin in the picture, and how many pixels one stem radius has along the stem.
fn skin_rows()->f32 {return SHARE*f32(p.size);}
fn along()->f32 {return f32(p.size)/(p.coat.period*p.coat.gap);}
// The number of cells of this size, in stem radii, along one repeat of the skin and around it.
fn lattice(size:f32)->vec2u {
    let cells=vec2f(p.coat.period*p.coat.gap,TAU)/size;
    return vec2u(clamp(floor(cells+0.5),vec2f(2.0),vec2f(255.0)));
}
fn on_lattice(at:vec2f,size:f32)->f32 {let n=lattice(size); return noise(at,n.x,n.y)-0.5;}

// Marks -------------------------------------------------------------------------------------

// Scars, threads and spines are drawn one over the other. Each has random numbers of its own:
// first all the scars, then the threads, then the spines of each areole.
var<private> skin:Texel;
fn draw_of(i:u32)->f32 {return rand(p.seed+7741u,i);}
const SCAR_DRAWS=8u;
const THREAD_DRAWS=7u;
fn scar_count()->u32 {return u32(floor(7.0*p.weathering+0.5));}
fn thread_count()->u32 {
    if p.coat.pad>0.0 {return 0u;}
    return u32(floor(0.8*p.weathering*p.coat.ribs*p.coat.period+0.5));
}

// The way from the point `b` of the skin to `a` in stem radii, along the stem and around it. Both
// are shares of the repeat and of the way around.
fn between(a:vec2f,b:vec2f)->vec2f {
    let d=a-b;
    return (d-floor(d+0.5))*vec2f(p.coat.period*p.coat.gap,TAU);
}
fn cover(colour:vec3f,share:f32) {skin.albedo=vec4f(saturate(mix(skin.albedo.rgb,colour,share)),1.0);}

// A tapered line that starts at `foot` and runs by `d` stem radii.
struct Stroke {width:f32, colour:vec3f, lift:f32, alpha:f32, bend:f32}
fn stroke(at:vec2f,foot:vec2f,d:vec2f,o:Stroke) {
    let length=length(d);
    let dir=d/length;
    let from_foot=between(at,foot);
    let t=dot(from_foot,dir)/length;
    if t< -0.02 || t>1.02 {return;}
    let away=abs(dir.x*from_foot.y-dir.y*from_foot.x+o.bend*length*sin(PI*saturate(t)));
    let k=o.alpha*saturate((0.5*o.width*(1.0-0.8*t)-away)*along()+0.5);
    cover(o.colour*(0.86+0.24*t),k);
    skin.height+=o.lift*k*(1.0-0.6*t);
}

// An old wound: a pale, sunken scab with a raised dark rim. `pixel` is the place of the lower
// left corner of the pixel.
fn scar(at:vec2f,pixel:vec2f,i:u32) {
    let first=i*SCAR_DRAWS;
    let chance=draw_of(first);
    let size=p.coat.scab*(0.55+1.1*chance*chance);
    let long=1.0+1.3*draw_of(first+1u);
    let lean=0.7*(draw_of(first+2u)-0.5);
    let d=between(at,vec2f(draw_of(first+6u),draw_of(first+7u)));
    if any(abs(d)>vec2f(1.7*size*long)) {return;}
    let u=(d.x*cos(lean)+d.y*sin(lean))/long;
    let w=d.y*cos(lean)-d.x*sin(lean);
    let angle=atan2(w,u);
    let a=TAU*draw_of(first+3u);
    let b=TAU*draw_of(first+4u);
    let rough=0.5*on_lattice(pixel,0.11)+0.35*on_lattice(pixel,0.042);
    let r=length(vec2f(u,w))/(size*(1.0+0.24*sin(2.0*angle+a)+0.16*sin(5.0*angle+b)))+rough;
    if r>1.5 {return;}

    let rim=exp(-42.0*(r-1.0)*(r-1.0));
    let inside=smooth_step(7.0*(1.0-r));
    var n=lattice(0.16);
    n=select(2u*n,n,2u*n>vec2u(255u));
    let crack=exp(-9.0*cells(pixel,n.x,n.y));
    let tone=0.86+0.2*draw_of(first+5u);
    cover(vec3f(200.0,172.0,146.0)/255.0*(tone*(1.0+0.3*rough-0.34*crack+0.1*(1.0-r))),0.94*inside);
    cover(vec3f(66.0,50.0,36.0)/255.0,0.8*rim);
    skin.height+=0.13*rim-0.1*inside-0.07*crack*inside;
    skin.orm.g=max(skin.orm.g,235.0/255.0*inside);
}

// A loose thread of dead fluff, caught in the furrow between two ribs.
fn thread_foot(i:u32)->vec2f {
    let first=scar_count()*SCAR_DRAWS+i*THREAD_DRAWS;
    let rib=floor(draw_of(first+1u)*p.coat.ribs);
    return vec2f(draw_of(first),(rib+0.5+0.26*(draw_of(first+2u)-0.5))/p.coat.ribs);
}
fn longest_thread()->f32 {return min(1.0,6.0/p.coat.ribs+0.45)*min(1.0,3.0*p.coat.gap);}
fn thread(at:vec2f,i:u32) {
    let first=scar_count()*SCAR_DRAWS+i*THREAD_DRAWS;
    let a=2.2*(draw_of(first+3u)-0.5)+select(0.0,PI,draw_of(first+4u)<0.5);
    let l=(0.12+0.2*draw_of(first+5u))*longest_thread();
    let straw=vec3f(214.0,205.0,184.0)/255.0;
    stroke(at,thread_foot(i),vec2f(l*cos(a),0.6*l*sin(a)),Stroke(0.02,straw,0.05,0.55,draw_of(first+6u)-0.5));
}

// The short spines of the areole `j` of the rib `k`.
fn areole_spines(at:vec2f,k:u32,j:u32) {
    let c=p.coat;
    let lines=u32(max(4.0,c.stars-2.0));
    let first=scar_count()*SCAR_DRAWS+thread_count()*THREAD_DRAWS+(k*u32(c.period)+j)*(1u+3u*lines);
    let foot=vec2f((f32(j)+0.5*f32(k%2u))/c.period,f32(k)/c.ribs);
    let size=c.reach*min(0.45,0.55*c.gap/c.reach);
    if any(abs(between(at,foot))>vec2f(1.2*size+c.width)) {return;}
    let colour=select(vec3f(c.spine_r,c.spine_g,c.spine_b),p.tips,c.spine_r<0.0);
    let spin=TAU*draw_of(first);
    for(var i=0u;i<lines;i++) {
        let l=size*(0.62+0.5*draw_of(first+1u+3u*i));
        let a=spin+(f32(i)+0.5*(draw_of(first+2u+3u*i)-0.5))*TAU/c.stars;
        let tone=0.82+0.3*draw_of(first+3u+3u*i);
        stroke(at,foot,l*vec2f(cos(a),sin(a)),Stroke(max(c.width,1.2/along()),colour*tone,0.1,0.8,0.0));
    }
}
// The spines of all areoles near this point, in the order of their numbers.
fn spines_near(at:vec2f) {
    let ribs=u32(p.coat.ribs);
    let period=u32(p.coat.period);
    let rib=u32(floor(at.y*p.coat.ribs+0.5)+p.coat.ribs)%ribs;
    // Three neighbours each way, the lowest number first.
    var near_ribs=ordered(vec3u((rib+ribs-1u)%ribs,rib,(rib+1u)%ribs));
    for(var a=0u;a<3u;a++) {
        let k=near_ribs[a];
        let tier=at.x*p.coat.period-0.5*f32(k%2u);
        let j=u32(floor(tier+0.5)+p.coat.period)%period;
        let near=ordered(vec3u((j+period-1u)%period,j,(j+1u)%period));
        for(var b=0u;b<3u;b++) {areole_spines(at,k,near[b]);}
    }
}
fn ordered(v:vec3u)->vec3u {
    let low=min(v.x,min(v.y,v.z));
    let high=max(v.x,max(v.y,v.z));
    return vec3u(low,v.x+v.y+v.z-low-high,high);
}

// The skin ----------------------------------------------------------------------------------

// The skin without marks. `at` is the share of one repeat along the stem, and of the way around.
fn plain_skin(at:vec2f)->Texel {
    let c=p.coat;
    let pad=c.pad>0.0;
    let phase=at.y*c.ribs;
    let rib=floor(phase+0.5);
    let off=phase-rib;
    let odd=0.5*(((rib+c.ribs)%c.ribs)%2.0);
    let valley=select(2.0*abs(off),0.0,pad);

    let blotch=on_lattice(at,1.3);
    let lump=on_lattice(at,0.3);
    let fine_n=on_lattice(at,0.042);
    let middle=on_lattice(at+vec2f(0.004*lump,0.0),0.11);
    // Shallow creases run across the ribs and wander with the lumps.
    let folds=noise(at+vec2f(0.03*lump,0.02*middle),lattice(0.075).x,lattice(0.42).y);
    let crease=max(0.0,0.36-folds)*select(1.4-0.7*valley,0.6,pad);
    let facets=lattice(0.16);
    let facet=min(1.0,1.6*cells(at,facets.x,facets.y));
    let pore=max(0.0,0.27-(fine_n+0.5))*2.4;
    var top=0.5+0.17*lump+0.15*middle+0.09*fine_n-0.34*crease+0.05*facet-0.12*pore;

    // Mottled skin: paler and yellower lumps, darker creases and pores.
    var light=1.13+0.15*blotch+0.19*lump+0.14*middle+0.11*fine_n-0.42*crease-0.32*pore+0.07*(facet-0.6);
    let warm=0.03+0.16*blotch+0.1*lump;
    let edge=select(c.tint*smooth_step(1.1-2.1*valley+0.7*lump+0.4*middle),0.0,pad);
    var colour=floor(encoded(body())*255.0+0.5)/255.0;
    if !pad {colour=mix(colour,vec3f(c.crest_r,c.crest_g,c.crest_b),edge);}
    colour*=vec3f(1.0+warm,1.0,1.0-warm);
    if !pad {
        // The groove is dark, and dust and dead fluff collect in it.
        light*=1.0-0.36*smooth_step(2.2*(valley-0.5));
        top-=0.16*smooth_step(3.6*(valley-0.72));
        let dust=min(0.8,p.weathering*1.5*smooth_step(2.8*(valley-0.6+0.5*middle+0.35*blotch))*(0.45+0.9*(fine_n+0.5)));
        colour=mix(colour,vec3f(158.0,143.0,116.0)/255.0,dust);
        top+=0.09*dust;
    }
    // Corky flecks grow with age.
    let fleck=p.weathering*smooth_step(6.0*(middle+0.6*blotch+0.5*fine_n-0.36));
    colour=mix(colour,vec3f(150.0,128.0,98.0)/255.0,0.55*fleck);

    // Each areole is a rounded bump that carries a small felt cushion.
    let tier=at.x*c.period-odd;
    let y=(tier-floor(tier+0.5))*c.gap;
    let d=length(vec2f(off*TAU/c.ribs,0.85*y))/c.areole;
    if d<2.6 {
        top+=0.34*exp(-0.8*d*d);
        let felt=smooth_step(4.0*(0.86-d+0.5*fine_n));
        light*=1.0-0.2*exp(-6.0*(d-1.15)*(d-1.15))*(1.0-felt);
        let wool=select(vec3f(150.0,134.0,108.0)/255.0,vec3f(c.spine_r,c.spine_g,c.spine_b),pad);
        colour=mix(colour,wool*(select(0.62,0.8,pad)+0.5*(fine_n+0.5)),0.85*felt);
        light+=(1.0-light)*felt*0.6;
    }
    let rough=clamp(p.roughness+0.16-0.2*edge-0.1*lump+0.12*valley*valley,0.2,1.0);
    return Texel(vec4f(saturate(colour*light),1.0),vec3f(0.0,rough,0.0),top);
}

// The four plain tiles.
fn plain_tile(pixel:vec2u)->Texel {
    let n=f32(p.size);
    let x=(f32(pixel.x)+0.5)*4.0/n;
    let uv=vec2f(fract(x),(f32(pixel.y)+0.5-skin_rows())/(n-skin_rows()));
    let grain=noise(uv,40u,30u)-0.5;
    let cloud=noise(uv,7u,9u)-0.5;
    var fibre=0.0;
    if u32(x)==2u {fibre=0.16*sin(60.0*uv.x+4.0*uv.y);}
    else if u32(x)==0u {fibre=noise(uv+vec2f(0.02*cloud,0.0),24u,4u)-0.5;}
    let tone=min(1.0,0.96+0.05*grain+0.05*cloud+0.09*fibre);
    return Texel(vec4f(vec3f(tone),1.0),vec3f(0.0,max(0.16,p.roughness+0.08*grain),0.0),
        0.5+0.08*grain+0.06*cloud+0.12*fibre);
}

// The place of a pixel in the skin, as shares of one repeat and of the way around.
fn place(pixel:vec2f)->vec2f {
    return vec2f(pixel.x/f32(p.size),(pixel.y/skin_rows()-INSET)/(1.0-2.0*INSET));
}

// The threads that can reach the 8 by 8 pixels of one workgroup, in the order of their numbers.
// The whole skin can have a few thousand, spread evenly.
const MOST_THREADS=256u;
var<workgroup> threads:array<u32,MOST_THREADS>;
var<workgroup> found:u32;

// Fills `threads` for the square of 8 by 8 pixels whose first is `corner`. Call it from one lane,
// and let the others wait.
fn find_threads(corner:vec2u) {
    let middle=place(vec2f(corner)+4.0);
    let half=vec2f(4.0/along(),4.0/skin_rows()/(1.0-2.0*INSET)*TAU);
    for(var i=0u;i<thread_count() && found<MOST_THREADS;i++) {
        let d=abs(between(middle,thread_foot(i)));
        if all(d<half+0.5*longest_thread()+0.05) {threads[found]=i; found++;}
    }
}

// The finished texel. Call `find_threads` first.
fn cactus_pixel(pixel:vec2u)->Texel {
    if f32(pixel.y)<skin_rows() {
        let at=place(vec2f(pixel)+0.5);
        skin=plain_skin(at);
        let corner=vec2f(pixel)/vec2f(f32(p.size),skin_rows());
        for(var i=0u;i<scar_count();i++) {scar(at,corner,i);}
        for(var i=0u;i<found;i++) {thread(at,threads[i]);}
        spines_near(at);

        // The mesh holds back some red, so that the corky foot can turn brown. Keep the hue of
        // pale marks when their red would run out of range.
        let red=skin.albedo.r*pow(clamp(1.2*body().r,0.62,1.0),-1.0/2.25);
        let c=vec3f(red,skin.albedo.gb)*min(1.0,1.0/red);
        skin.albedo=vec4f(c,1.0);
    } else {
        skin=plain_tile(pixel);
    }
    skin.height=saturate(0.5+(skin.height-0.5)*p.veins/0.74);
    skin.orm.r=(180.0+75.0*skin.height)/255.0;
    return skin;
}
