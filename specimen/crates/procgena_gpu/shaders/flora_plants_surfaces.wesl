// TreeGen 2.17.2, plants/surfaces.js and nature/brush.js. See flora/LICENSE-TreeGen.
// One invocation draws one independently seeded axis. Mesh panels use the
// fourth quadrant of a projected cover atlas or the full 2x2 nature map.
import package::flora_plants_forms as f;
import package::flora_common::{p, tag, bone, draw, bounds, density, vertices, Vertex, skin_tag, reserve, rng, radial, unit, UP, PI};
import nibe_gpu::bits::float::ordered::{encode_ordered_vec3f, decode_ordered_vec3f};

const TURN = 2.39996322972865;
const TAU = 6.283185307179586;
const STEP = 0x6d2b79f5u;
const STRAW = vec3f(0.515,0.352,0.12);

var<private> state:u32;
var<private> axis_id:u32;
var<private> phase:f32;
var<private> label:u32;
var<private> base:vec3f;
var<private> accent:vec3f;

fn rand() -> f32 { var s=state; let v=rng(&s); state=s; return v; }
fn jitter() -> f32 { return rand()*2.0-1.0; }
fn vary(amount:f32) -> f32 { return 1.0+jitter()*p.variation*amount; }
fn family() -> u32 { return p.plant[0].x; }
fn form() -> u32 { return p.plant[0].y; }
fn count() -> u32 { return p.plant[0].z; }
fn variant() -> u32 { return p.plant[0].w; }
fn width() -> f32 { return bitcast<f32>(p.plant[1].x); }
fn spread() -> f32 { return bitcast<f32>(p.plant[1].y); }
fn nature() -> bool { return family()>4u; }
fn detail() -> bool { return p.close!=0u && p.lod==0u; }
fn begin(i:u32) {
    state=p.seed;
    phase=TAU*rand();
    axis_id=i;
    // Split the original stream into stable per-axis subsequences. The
    // meadow and fern routines use exact draw offsets when available.
    state+=i*STEP*2048u;
    label=0u;
    base=p.leaf_colour;
    accent=p.tip_colour;
}
fn ring(axis:vec3f,a:f32) -> vec3f {
    let u=unit(cross(axis,select(UP,vec3f(1,0,0),abs(axis.x)<0.9)));
    return u*cos(a)+cross(axis,u)*sin(a);
}
fn attach(kind:u32,a:vec3f,b:vec3f) {
    bone(axis_id+1u,0u,kind,a,b,vec3f(0),distance(a,b),0.0);
}
fn part(kind:u32) {
    tag(kind,(axis_id<<16u)|label,axis_id+1u,1.0);
    label++;
}

struct Sample {
    pos:vec3f, normal:vec3f, uv:vec2f, colour:vec3f,
}
fn sample_at(q:vec3f,n:vec3f,c:vec3f,panel:u32,u:f32,t:f32) -> Sample {
    let tile=vec2f(f32(panel%2u),f32(panel/2u));
    var uv=vec2f(u,t);
    // Milkweed and Wild Geranium reserve a narrow opaque band for
    // stems underneath the folded leaves in the herb cutout panel.
    if family()==2u && panel==0u && (p.plant[7].y==5u || p.plant[7].y==6u) {uv.y*=0.025;}
    if nature() {
        return Sample(q,n,0.5*(tile+0.024+0.952*uv),c);
    }
    let inset=select(0.055,0.05,family()==4u);
    return Sample(q,n,0.5+0.25*(tile+inset+(1.0-2.0*inset)*uv),c);
}
fn store_vertex(i:u32,v:Sample) {
    if i>=arrayLength(&vertices) {return;}
    vertices[i]=Vertex(v.pos,2u,v.normal,axis_id,v.colour,2u,v.uv,skin_tag);
    if nature() {
        // Nature centres each specimen using its measured bounds. Density
        // storage is unused by these generators and cleared per request.
        let lo=encode_ordered_vec3f(-v.pos);
        let hi=encode_ordered_vec3f(v.pos);
        for(var j=0u;j<3u;j++){
            atomicMax(&density[j],lo[j]);
            atomicMax(&density[j+3u],hi[j]);
        }
    }
}
fn quad(i:u32,a:Sample,b:Sample,c:Sample,d:Sample) {
    store_vertex(i,a);
    store_vertex(i+1u,b);
    store_vertex(i+2u,c);
    store_vertex(i+3u,a);
    store_vertex(i+4u,c);
    store_vertex(i+5u,d);
}

// Apply the single global transform after all arms are present, including
// the bind frames. Normal vectors use the inverse transpose of the shear.
fn transform(i:u32,live:u32) {
    if live==0u || (!nature() && !detail()) { return; }
    let has_joint=i<p.axis_count;
    if i>=live && !has_joint {return;}
    var h=p.height;
    var centre=vec3f(0);
    var factor=p.spread/spread();
    var lean=p.lean;
    if nature() {
        let minp=-decode_ordered_vec3f(vec3u(atomicLoad(&density[0]),atomicLoad(&density[1]),atomicLoad(&density[2])));
        let maxp=decode_ordered_vec3f(vec3u(atomicLoad(&density[3]),atomicLoad(&density[4]),atomicLoad(&density[5])));
        h/=max(0.00001,maxp.y-minp.y);
        centre=(maxp+minp)*0.5;
        centre.y=minp.y;
        factor=p.spread*select(select(1.0,1.42,variant()==14u),0.67,variant()==13u);
    } else if family()==1u {
        h*=select(1.0,0.58,variant()==5u);
        lean+=select(0.0,0.3,variant()==7u);
    } else if family()==2u {
        // Flower stems already carry the requested bed spread.
        factor=1.0;
    } else if family()==3u && variant()==11u {
        h*=0.69;
        factor/=0.69;
    }
    let scale=vec3f(factor,1.0,factor)*h;
    if has_joint && draw.bones[i+1u].kind!=0u {
        var b=draw.bones[i+1u];
        b.origin=(b.origin-centre)*scale;
        b.origin.x+=b.origin.y*lean;
        b.local=b.origin;
        b.inverse=-b.origin;
        var direction=b.tangent*scale;
        direction.x+=direction.y*lean;
        b.rest*=length(direction);
        b.tangent=unit(direction);
        draw.bones[i+1u]=b;
    }
    if i>=live {return;}
    var q=(vertices[i].position-centre)*scale;
    q.x+=q.y*lean;
    var n=vertices[i].normal/scale;
    n.y-=n.x*lean;
    vertices[i].position=q;
    vertices[i].normal=unit(n);
    let lo=encode_ordered_vec3f(-q);
    let hi=encode_ordered_vec3f(q);
    for(var j=0u;j<3u;j++){
        atomicMax(&bounds.extrema[j],lo[j]);
        atomicMax(&bounds.extrema[j+3u],hi[j]);
    }
}

// Stems have an open seam with a continuous normal and a separate UV.
fn tube(a:vec3f,b:vec3f,r:f32,s:f32,c:vec3f,sides:u32) {
    let axis=unit(b-a);
    let start=reserve(6u*sides);
    let bottom=select(0.91,0.78,nature());
    let top=select(1.08,1.04,nature());
    let panel=select(0u,2u,family()==4u);
    part(3u);
    var edge=ring(axis,0.0);
    var v=sample_at(a+edge*r,edge,c*bottom,panel,0.0,0.0);
    var w=sample_at(b+edge*s,edge,c*top,panel,0.0,1.0);
    for(var j=1u;j<=sides;j++) {
        let u=f32(j)/f32(sides);
        edge=ring(axis,TAU*u);
        let next_v=sample_at(a+edge*r,edge,c*bottom,panel,u,0.0);
        let next_w=sample_at(b+edge*s,edge,c*top,panel,u,1.0);
        quad(start+(j-1u)*6u,v,next_v,next_w,w);
        v=next_v;
        w=next_w;
    }
}

fn bead_point(at:vec3f,axis:vec3f,w:f32,h:f32,depth:f32,tint:vec3f,panel:u32,u:f32,t:f32) -> Sample {
    let angle=TAU*u;
    let lat=PI*(t-0.5);
    let side=ring(axis,0.0);
    let dir=side*cos(angle)+cross(axis,side)*sin(angle)*depth;
    let r=max(0.004,cos(lat));
    let pos=at+axis*(h*sin(lat))+dir*(w*r);
    let normal=unit(dir*(r*h)+axis*(sin(lat)*w));
    return sample_at(pos,normal,tint*select(0.74+0.4*t,0.79+0.31*t,nature()),panel,u,t);
}
fn bead(at:vec3f,axis:vec3f,w:f32,h:f32,depth:f32,tint:vec3f,panel:u32,cols:u32,rows:u32) {
    var first=reserve(rows*cols*6u);
    part(select(9u,16u,family()==16u && panel==3u));
    for(var j=0u;j<rows;j++) {
        let a=f32(j)/f32(rows);
        let b=f32(j+1u)/f32(rows);
        var v=bead_point(at,axis,w,h,depth,tint,panel,0.0,a);
        var w0=bead_point(at,axis,w,h,depth,tint,panel,0.0,b);
        for(var k=1u;k<=cols;k++) {
            let u=f32(k)/f32(cols);
            let next_v=bead_point(at,axis,w,h,depth,tint,panel,u,a);
            let next_w=bead_point(at,axis,w,h,depth,tint,panel,u,b);
            quad(first,v,next_v,next_w,w0);
            first+=6u;
            v=next_v;
            w0=next_w;
        }
    }
}
fn fruit(at:vec3f,w:f32,h:f32,tint:vec3f) {
    bead(at,UP,w,h,1.0,tint,3u,select(8u,11u,detail()),select(5u,7u,detail()));
}

// Folded blades and petals are evaluated along their own midrib. The
// second half-width term controls flare independently of the tip angle.
struct Blade {
    root:vec3f, dir:vec3f, axis:vec3f, side:vec3f,
    reach:f32, rise:f32, width:f32, arch:f32,
    power:f32, flare:f32, fold:f32, twist:f32,
    curve:f32, ripple:f32, colour:vec3f, tile:u32,
}
// Species-specific margins and pigments from nature/{garden,canopy,
// edible,epiphytes,brazil,marsh}.js. These vary with the leaf coordinates
// and stay attached to the surface as the blade bends.
fn serration(t:f32,n:f32) -> f32 {
    let v=0.5+0.5*sin(n*TAU*t);
    return 1.0-0.14*v*v;
}
fn edge_factor(t:f32,x:f32) -> f32 {
    let g=form();
    switch g {
        case f::IVY,f::GRAPE:{return 0.82+0.21*cos(14.0*t+0.38*x);}
        case f::REDCURRANT,f::BLACKCURRANT,f::GOOSEBERRY,f::CLOUDBERRY:{
            return (1.0+0.21*sin(t*5.0*PI+0.7))*(1.0+0.18*abs(x))*serration(t,7.0);
        }
        case f::RASPBERRY,f::BLACKBERRY,f::WOODBERRY:{return serration(t,9.0);}
        case f::MINT:{return serration(t,8.0);}
        case f::THISTLE,f::MARIGOLD,f::NETTLE,f::ROSE,f::DANDELION:{
            return 0.83+select(0.32,0.12,g==f::NETTLE || g==f::ROSE)*cos(select(29.0,46.0,g==f::NETTLE)*t+x);
        }
        case f::ERYNGIUM:{return 0.81+0.58*pow(abs(cos(t*PI*5.0)),8.0);}
        case f::COTTON:{return 0.83+0.17*sin(15.0*t);}
        case f::SERRATUM:{return 1.42-t;}
        case f::CHANTINII,f::COMPLANATA,f::SANGUINEA:{return 1.0+0.115*sin(51.0*t);}
        case f::MACULATA:{return 1.0+0.45*x;}
        default:{return 1.0;}
    }
}
fn leaf_pigment(c:vec3f,t:f32,x:f32) -> vec3f {
    let a=abs(x);
    let g=form();
    switch g {
        case f::VASE:{return c*(1.0+0.25*pow(max(0.0,cos(59.0*t+sin(6.0*x))),3.0));}
        case f::PRAYER:{return mix(c,accent,0.57*pow(max(0.0,cos(44.0*t-3.0*a)),2.0)*pow(a,0.4));}
        case f::CALADIUM,f::CROTON:{
            let margin=0.71*pow(a,4.0)+0.49*pow(max(0.0,cos(46.0*t-5.0*a)),8.0);
            return mix(c,select(base,accent,g==f::CROTON),saturate(margin));
        }
        case f::MINT,f::SAGE,f::BASIL:{return mix(c,base*1.63,saturate(0.21-0.54*a));}
        case f::SERRATUM:{return mix(c,accent,0.44*pow(a,5.0));}
        case f::CHANTINII:{return c*(1.0+0.438*sin(47.0*t+1.6*x));}
        case f::ERYNGIUM:{return c*(1.0+0.58*pow(a,6.0));}
        case f::ESPELETIA,f::PYCNOPHYLLA:{return c*(1.0+0.2*pow(a,5.0)+0.15*pow(abs(cos(x*13.0)),16.0));}
        default:{return c;}
    }
}
fn blade_point(b:Blade,u:f32,t:f32) -> Sample {
    let x=2.0*u-1.0;
    let bend=4.0*t*(1.0-t);
    let mid=b.root+b.dir*(b.reach*t)+b.axis*(b.rise*t+b.arch*bend)+b.side*(b.curve*t*t);
    var span=b.width*(select(0.022,0.012,nature())+pow(max(0.0,sin(PI*t)),b.power)*(1.0+b.flare*(t-0.5)));
    if nature() && b.tile==1u {span*=edge_factor(t,x);}
    let tw=b.twist*select(t*t,t,nature());
    let angle=atan2(b.dir.z,b.dir.x);
    let ripple=b.ripple*select((sin(12.0*t+angle+6.0*x)+0.41*sin(27.0*t+13.0*x))*t,sin(17.0*t+5.0*x)*abs(x),nature());
    var lift=b.axis;
    if nature() {lift=unit(cross(b.side,b.dir));}
    var pos=mid+b.side*(span*x*cos(tw))+lift*(span*(b.fold*x*x+x*sin(tw)+ripple));
    let along=b.dir*b.reach+b.axis*(b.rise+b.arch*(4.0-8.0*t))+2.0*b.side*b.curve*t;
    let across=b.side*cos(tw)+lift*(2.0*x*b.fold+sin(tw));
    let normal=unit(cross(across,along));
    let shade=(0.59+0.54*sqrt(t))*(1.0-0.095*abs(x)+0.05*cos(7.0*x+6.0*t));
    var tint=b.colour*shade;
    if nature() && b.tile==1u {tint=leaf_pigment(tint,t,x);}
    if !nature() {
        let light=(0.65+0.48*sqrt(t))*(1.0-0.11*abs(x)+0.045*sin(x*12.0+angle+t*6.0));
        tint=b.colour*light;
        if family()==1u && p.plant[7].y==7u {tint=mix(tint,accent,min(1.0,pow(t,1.4)*1.3));}
        if family()==2u && b.tile==1u {
            let species=p.plant[7].y;
            if species==2u && t<0.68+0.045*sin(6.0*x) {tint=light*vec3f(0.63,0.026,0.008);}
            if species==3u && t>0.71+0.043*cos(5.0*x) {tint=light*vec3f(1.0,1.0,0.94);}
            if species==4u && u32(round(16.0*u))%2u==1u {pos-=b.dir*b.reach*0.112*pow(t,6.0);}
            if species==7u && t>0.864 {tint*=vec3f(0.429,0.503,0.184);}
            if species==8u {tint=mix(tint,vec3f(0.6514,0.6724,1),0.83*pow(1.0-t,3.0));}
            if p.plant[6].z!=0u && (form()==f::DAISY || form()==f::CONE) {
                pos-=b.dir*b.reach*0.081*pow(t,6.0)*(1.0-x*x);
                if t>0.86 && abs(x)<0.45 {tint*=0.46;}
            }
            if species==4u && t>0.19 && t<0.39+0.038*cos(12.0*x) {tint*=0.32;}
        }
    }
    return sample_at(pos,normal,tint,b.tile,u,t);
}
fn ribbon(b:Blade,rows:u32,cols:u32) {
    var first=reserve(rows*cols*6u);
    part(select(7u,9u,b.tile==2u || (!nature() && b.tile==1u)));
    for(var j=0u;j<rows;j++) {
        let lo=f32(j)/f32(rows);
        let hi=f32(j+1u)/f32(rows);
        var a=blade_point(b,0.0,lo);
        var d=blade_point(b,0.0,hi);
        for(var k=1u;k<=cols;k++) {
            let u=f32(k)/f32(cols);
            let e=blade_point(b,u,lo);
            let f=blade_point(b,u,hi);
            quad(first,a,e,f,d);
            first+=6u;
            a=e;
            d=f;
        }
    }
}
fn lamina(at:vec3f,dir:vec3f,axis:vec3f,reach:f32,rise:f32,w:f32,arch:f32,c:vec3f) -> Blade {
    let tile=select(0u,1u,nature());
    return Blade(at,dir,axis,unit(cross(dir,axis)),reach,rise,w,arch,0.72,0.0,0.18,0.0,0.0,0.0,c,tile);
}
fn blade(at:vec3f,a:f32,reach:f32,rise:f32,w:f32,arch:f32,c:vec3f) {
    var b=lamina(at,radial(a),UP,reach,rise,w,arch,c*vary(0.2));
    b.twist=jitter()*0.14;
    ribbon(b,select(7u,12u,detail()),select(4u,6u,detail()));
}
fn bloom(at:vec3f,axis:vec3f,r:f32,tint:vec3f,petals:u32,layers:u32,cup:f32,heart:vec3f) {
    for(var layer=0u;layer<layers;layer++){
        let k=f32(layer)/f32(layers);
        let n=max(3u,u32(floor(0.5+f32(petals)*(1.0-0.35*k))));
        for(var i=0u;i<n;i++){
            let angle=phase+(f32(i)+0.04*jitter())*TAU/f32(n)+f32(layer)*TURN;
            let radius=r*(1.0-0.73*k)*(0.97+0.055*jitter());
            var b=lamina(at+axis*(k*r*0.13),ring(axis,angle),axis,radius,(cup+0.74*k+0.065*jitter())*r,radius*min(0.67,4.25/f32(n)),r*(0.095-0.32*k),tint*(1.0-0.28*k));
            b.tile=select(1u,2u,nature());
            b.fold=0.33;
            b.power=0.55;
            b.flare=0.37;
            b.twist=jitter()*0.28;
            b.ripple=0.055;
            if nature() {b.colour*=vary(0.2);}
            if nature() && r>0.035 {
                ribbon(b,select(6u,9u,detail()),select(4u,6u,detail()));
            } else {
                ribbon(b,select(4u,6u,detail() && r>0.035),select(2u,4u,detail() && r>0.035));
            }
        }
    }
    bead(at,axis,r*0.245,r*0.206,1.0,heart,3u,8u,4u);
    if nature() && detail() && r>0.035 && layers<3u {
        for(var j=0u;j<16u;j++){
            let pt=at+ring(axis,TURN*f32(j))*0.22*r*sqrt(f32(j)/16.0)+axis*r*(0.2+0.1*rand());
            bead(pt,UP,r*0.043,r*0.061,1.0,heart*vary(0.28),3u,4u,3u);
        }
    }
}
