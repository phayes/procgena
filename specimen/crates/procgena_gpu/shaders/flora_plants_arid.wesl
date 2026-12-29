// TreeGen 2.17.2 nature/arid.js, thicket.js and outcrops.js.
// See flora/LICENSE-TreeGen. Cactus ribs and succulent leaves are closed
// grids. The same surface functions position the areoles and marginal teeth.
import package::flora_common::{p, UP, PI, radial, unit, reserve};
import package::flora_plants_forms as f;
import package::flora_plants_surfaces::{attach, part, base, accent, TURN, TAU, phase, rand, jitter, vary, form, count, width, detail, ring, tube, bead, fruit, bloom, lamina, ribbon, blade, sample_at, Sample, quad};

const ZERO=vec3f(0);
const WOOD=vec3f(0.181,0.082,0.044);
const STRAW=vec3f(0.855,0.658,0.319);
const PAD=1u;
const BARREL=2u;
const COLUMN=3u;
const TRUNK=4u;
const ARM=5u;
const ROSETTE=6u;
const STONE=7u;
const LAVA=8u;

struct Surface {
    origin:vec3f, dir:vec3f, side:vec3f, axis:vec3f, c:vec3f,
    r:f32, h:f32, reach:f32, age:f32, power:f32, ribs:f32, style:u32,
}
fn surface(at:vec3f,a:f32,r:f32,h:f32,style:u32) -> Surface {
    return Surface(at,radial(a),radial(a+PI*0.5),UP,base*vary(0.28),r,h,0.0,0.0,1.0,14.0,style);
}
fn long_leaf() -> bool {return form()==f::AGAVE || form()==f::ALOE || form()==f::BLUE_AGAVE;}
fn wide_leaf() -> bool {return form()==f::CHICKS || form()==f::AEONIUM || form()==f::ECHEVERIA;}
fn path(b:Surface,t:f32) -> vec3f {
    let g=form();
    var x=b.reach*t;
    var h=b.h*t;
    switch b.style {
        case TRUNK:{
            x=select(select(0.018,0.024,g==f::THOUARSII)*sin(4.0*t),0.013*sin(5.0*t),g==f::SAGUARO);
        }
        case COLUMN:{x+=0.026*t*t;}
        case LAVA:{h=b.h*pow(t,1.36);}
        case ARM:{
            x=b.reach*(1.0-pow(1.0-t,b.power));
            if g==f::SAGUARO {x+=0.013*sin(5.0*t)+0.034*t;h=b.h*pow(t,1.7);}
            if g==f::MANDACARU || (g==f::PACHYCLADUS && b.power!=3.0) {h=b.h*pow(t,1.46);}
        }
        case ROSETTE:{
            x+=0.06*b.reach*sin(t*PI);
            h+=select(-0.066,0.147,long_leaf())*b.power*sin(t*PI);
        }
        default:{}
    }
    return b.origin+b.dir*x+UP*h;
}
fn radius(b:Surface,t:f32) -> f32 {
    let jointed=form()==f::THOUARSII;
    let crown=saturate((t-0.903)/0.097);
    return b.r*select(0.91+0.09*sin(PI*t),0.907-0.172*cos(8.0*PI*t),jointed)*sqrt(max(0.0003,1.0-crown*crown));
}
fn rib(b:Surface,u:f32,v:f32) -> Sample {
    let a=u*TAU;
    let x=cos(a);
    let y=sin(a);
    let g=form();
    let wave=cos(a*b.ribs);
    var c=b.c;
    var q=b.origin;
    var n=UP;
    var panel=0u;
    if b.style==PAD {
        let z=sin((v-0.5)*3.135);
        let r=b.r*cos((v-0.5)*3.135)*(1.0+0.17*z);
        q+=b.axis*b.h*z+b.dir*r*x+b.side*r*0.235*y;
        n=unit(b.axis*z*b.r/b.h+(b.dir*x+b.side*y/0.235)*r/b.r);
        c*=0.74+0.42*v;
    } else if b.style==BARREL {
        let angle=a+0.26*v;
        let r=b.r*(0.92+0.08*wave)*pow(max(0.013,sin(PI*v)),0.68);
        q=radial(angle)*r+UP*(0.5-0.5*cos(v*PI));
        n=unit((radial(angle)+radial(angle+PI*0.5)*b.ribs*0.08*sin(a*b.ribs))*sin(PI*v)-UP*cos(PI*v));
        c*=0.73+0.16*wave+0.35*v;
    } else if b.style==ROSETTE {
        panel=1u;
        var w=b.r*(0.012+select((0.7+0.48*sin(v*PI))*pow(1.0-v,0.52),pow(max(0.0,sin(v*PI)),0.54)*(0.65+v),wide_leaf()));
        q=path(b,v)+b.side*(w*x)+UP*w*(0.27*x*x+0.27*y)-b.dir*w*0.27*y*b.age;
        n=unit(b.side*(0.27*x-0.54*x*y)+(UP-b.dir*b.age)*y);
        var amount=0.25*v;
        if g==f::ZEBRA {amount=0.81*pow(max(0.0,cos(53.0*v+5.0*x)),6.0);}
        if g==f::VICTORIA_AGAVE {amount=pow(abs(x),16.0)*0.91;}
        if wide_leaf() {amount=saturate(pow(v,5.0)+0.39*pow(abs(x),8.0));}
        if g==f::AEONIUM {amount=0.63*pow(b.age,5.0);}
        c=mix(c,accent,amount)*(0.62+0.49*v+0.12*y);
    } else if b.style==STONE {
        let r=b.r*(1.0+0.163*sin(PI*v))*sqrt(1.0-0.999*pow(v,38.0));
        q+=UP*v*0.51+(b.dir*x*0.64+b.side*y)*r;
        n=unit(b.dir*x/0.64+b.side*y+UP*pow(v,29.0)*7.0);
        c*=0.7+0.43*v+0.13*cos(7.0*a+9.0*v);
    } else {
        let t=select(0.903+0.097*sin((v-0.8)*PI*2.5),v*0.903/0.8,v<0.8);
        let centre=path(b,t);
        let tangent=unit(path(b,min(1.0,t+0.001))-path(b,max(0.0,t-0.001)));
        let d=unit(cross(tangent,b.side));
        let outward=d*x+b.side*y;
        let ridged=g==f::MANDACARU || g==f::PACHYCLADUS;
        let depth=select(0.073,0.143,ridged);
        q=centre+outward*radius(b,t)*(select(0.938,0.86,ridged)+depth*wave);
        n=unit(outward+(b.side*x-d*y)*depth*b.ribs*sin(a*b.ribs)+tangent*pow(saturate((t-0.903)/0.097),2.0)*4.0);
        c*=0.81+0.24*v+0.15*wave;
    }
    return sample_at(q,n,c,panel,u,v);
}
fn grid(b:Surface,rows:u32,cols:u32) {
    var first=reserve(6u*rows*cols);
    part(select(3u,7u,b.style==ROSETTE));
    for(var j=0u;j<rows;j++){
        let lo=f32(j)/f32(rows);
        let hi=f32(j+1u)/f32(rows);
        var a=rib(b,0.0,lo);
        var d=rib(b,0.0,hi);
        for(var k=1u;k<=cols;k++){
            let u=f32(k)/f32(cols);
            let e=rib(b,u,lo);
            let h=rib(b,u,hi);
            quad(first,a,e,h,d);
            first+=6u;
            a=e; d=h;
        }
    }
}
fn areole(pt:vec3f,a:f32,r:f32,spines:u32) {
    let wool=form()==f::WOOL;
    let straw=select(select(STRAW,vec3f(0.328,0.058,0.016),form()==f::FISHHOOK),vec3f(0.855,0.823,0.723),wool);
    if detail() || spines>3u {bead(pt,UP,r*0.19,r*0.16,1.0,straw,3u,4u,3u);}
    for(var i=0u;i<spines;i++){
        let x=f32(i)*TURN;
        let tip=pt+radial(a)*r*(0.25+0.39*rand())+radial(a+PI*0.5)*r*sin(x)*0.61+UP*r*select(cos(x)*0.9,-1.8,wool);
        tube(pt,tip,0.069*r,0.003*r,straw*vary(0.28),3u);
    }
}
fn barrel(i:u32) {
    let g=form();
    let w=width();
    var b=surface(ZERO,phase,w,1.0,BARREL);
    b.c=base;
    b.ribs=f32(count());
    attach(3u,ZERO,UP);
    if i==0u {grid(b,select(21u,32u,detail()),count()*select(4u,6u,detail()));}
    let u=f32(i)/f32(count());
    for(var j=2u;j<=12u;j++){
        let v=(f32(j)+0.35*f32(i%2u))/14.0;
        areole(rib(b,u,v).pos,u*TAU+0.26*v,0.11*w,select(3u,6u,detail()));
    }
    if i!=0u {return;}
    if g==f::MELOCACTUS {
        bead(UP*1.019,UP,w*0.508,0.143,1.0,accent,3u,24u,9u);
        for(var k=0u;k<168u;k++){
            let r=sqrt(f32(k)/168.0);
            let pt=radial(phase+f32(k)*TURN)*r*w*0.464+UP*(1.0+0.141*sqrt(1.0-r*r));
            let tip=pt+UP*(0.028+0.017*rand());
            tube(pt,tip,0.011,0.004,accent*vary(0.28),3u);
        }
        return;
    }
    let num=select(select(0u,6u,g==f::FISHHOOK),2u,g==f::GLOBOSE);
    for(var k=0u;k<num;k++){
        let d=radial(f32(k)*TURN+phase);
        let start=d*0.4*w+UP*0.96;
        let tip=start+d*w*0.36+UP*select(0.031,0.37,g==f::GLOBOSE);
        tube(start,tip,0.044,0.032,base,7u);
        bloom(tip,UP,w*select(0.24,0.66,g==f::GLOBOSE),accent,12u,2u,0.59,STRAW);
    }
    if num==0u {
        for(var k=0u;k<34u;k++){
            bead(radial(f32(k)*TURN)*0.12*sqrt(f32(k)/34.0)+UP*0.982,UP,0.029,0.029,1.0,accent*vary(0.28),3u,5u,3u);
        }
    }
}

struct Pad {root:vec3f, a:f32, tilt:f32, size:f32, depth:u32}
fn prickly_pear(i:u32) {
    let g=form();
    let woody=g==f::GALAPAGEIA;
    let ears=g==f::EARS;
    let flowering=g==f::BEAVERTAIL;
    if !woody && i>=select(3u,1u,ears) {return;}
    let a=phase+f32(i)*TURN;
    var initial=Pad(ZERO,a,select(0.76,0.05,i==0u),1.0-f32(i)*0.11,select(2u,1u,flowering));
    if woody {
        let t=(f32(i)+0.5)/f32(count());
        let u=0.631+0.369*t;
        let node=radial(phase)*0.051*sin(4.0*u)+UP*1.26*u;
        let tip=node+radial(a)*0.353*(1.0-t)+UP*0.194;
        if i==0u {
            var prev=ZERO;
            for(var k=1u;k<=17u;k++){
                let v=f32(k)/17.0;
                let pt=radial(phase)*0.051*sin(4.0*v)+UP*1.26*v;
                tube(prev,pt,0.162-0.067*(v-1.0/17.0),0.162-0.067*v,WOOD,23u);
                prev=pt;
            }
        }
        tube(node,tip,0.081,0.059,WOOD,8u);
        initial=Pad(tip,a,0.946-0.874*t,0.963,2u);
    }
    attach(3u,initial.root,initial.root+UP*0.49);
    // The source's two generations of pads fit in a three-slot DFS stack.
    var stack:array<Pad,3>;
    stack[0]=initial;
    var n=1u;
    while n>0u {
        n--;
        let pad=stack[n];
        let h=select(0.245,0.29,flowering)*pad.size;
        let axis=radial(pad.a)*sin(pad.tilt)+UP*cos(pad.tilt);
        var b=surface(pad.root+axis*h*0.82,pad.a,width()*pad.size,h,PAD);
        b.dir=b.dir*cos(pad.tilt)-UP*sin(pad.tilt);
        b.axis=axis;
        grid(b,select(12u,20u,detail()),select(16u,28u,detail()));
        for(var j=0u;j<7u;j++){
            for(var k=0u;k<10u;k++){
                let u=(f32(k)+0.5*f32((j+1u)%2u))/10.0;
                let pt=rib(b,u,0.5+(f32(j)-3.0)*0.318/3.135).pos;
                bead(pt,UP,b.r*select(0.028,0.05,ears),b.r*0.038,1.0,select(STRAW,accent,ears),3u,4u,3u);
            }
        }
        if pad.depth!=0u {
            for(var k=0u;k<2u;k++){
                if pad.depth==1u && rand()<0.3 {continue;}
                let root=rib(b,f32(k)*0.5,0.5+(0.91+rand()*0.2)/3.135).pos;
                let angle=pad.a+jitter()*0.58;
                let tilt=pad.tilt*0.49+select(1.0,-1.0,k==1u)*(0.36+0.34*rand());
                stack[n]=Pad(root,angle,tilt,pad.size*0.79,pad.depth-1u);
                n++;
            }
        } else {
            let tip=rib(b,0.0,0.5+1.48/3.135).pos;
            if woody {if rand()<0.38 {bloom(tip,axis,b.r*0.384,accent,9u,1u,0.617,STRAW);}}
            else if flowering {bloom(tip,axis,b.r*0.7,accent,10u,2u,0.53,STRAW);}
            else if !ears && rand()>0.33 {fruit(tip,b.r*0.26,b.r*0.43,accent);}
        }
    }
}

fn column(b:Surface,areoles:u32,main:bool) {
    let g=form();
    let wool=g==f::WOOL;
    grid(b,select(29u,46u,detail()),u32(b.ribs)*select(3u,4u,detail()));
    if wool || detail() || g==f::NESIOTICUS || g==f::THOUARSII || g==f::FINGER || g==f::TORCH {
        for(var j=1u;j<areoles;j++){
            for(var k=0u;k<u32(b.ribs);k++){
                let t=(f32(j)+0.4*f32(k%2u))/f32(areoles);
                let a=TAU*f32(k)/b.ribs;
                areole(path(b,t)+radial(a)*radius(b,t),a,b.r*select(0.195,0.44,wool),select(select(1u,2u,detail()),4u,wool));
            }
        }
    }
    if g==f::TORCH || g==f::CEREUS || (g==f::SAGUARO && main) {
        for(var k=0u;k<3u;k++){
            let d=radial(phase+f32(k)*TURN);
            if g==f::SAGUARO {bloom(d*b.r*0.36+UP*0.995,UP,b.r*0.38,accent,7u,1u,0.52,STRAW);}
            else {bead(path(b,0.84+rand()*0.1)+d*b.r,d*0.8+UP*0.6,0.38*b.r,0.8*b.r,1.0,accent,3u,7u,5u);}
        }
    }
}
fn cactus(i:u32) {
    let g=form();
    let w=width();
    let u=f32(i)/f32(count());
    let a=f32(i)*TURN+phase;
    let d=radial(a);
    let saguaro=g==f::SAGUARO;
    let blue=g==f::PACHYCLADUS;
    let jointed=g==f::THOUARSII;
    let ribs=select(select(14.0,9.0,blue || g==f::FINGER),7.0,g==f::MANDACARU || g==f::CEREUS);
    if saguaro || blue || jointed || g==f::MANDACARU {
        var trunk=surface(ZERO,select(0.0,phase,jointed),w,1.0,TRUNK);
        trunk.ribs=ribs;
        if i==count() {
            attach(3u,ZERO,UP);
            column(trunk,select(select(22u,19u,jointed),28u,saguaro),true);
            return;
        }
        var arm=surface(ZERO,a,w,1.0,ARM);
        arm.ribs=ribs;
        if saguaro {
            let h=0.26+f32(i)*0.105+0.04*jitter();
            arm.origin=UP*h;arm.reach=0.156+0.089*rand();
            arm.h=(0.87-h)*(0.69+0.35*rand());arm.power=5.0;
            arm.r=w*(0.57+0.23*rand());
        } else if jointed {
            let h=0.183+0.444*u;
            arm.origin=path(trunk,h);arm.reach=0.194;
            arm.h=(0.98-h)*(0.651+0.214*rand());arm.power=2.74;arm.r=w*0.712;
        } else {
            let h=0.13+0.49*u;
            arm.origin=path(trunk,h);arm.reach=select(0.184,0.372,blue)*(0.72+0.42*rand());
            arm.h=(0.98-h)*(0.53+0.45*rand());arm.power=select(4.0,2.6,blue);arm.r=w*0.74;
        }
        attach(3u,arm.origin,path(arm,1.0));
        column(arm,select(13u,12u,saguaro||jointed),false);
        if (jointed || blue) && i%2u==0u {
            var fork=surface(path(arm,0.48),a+select(0.96,1.19,jointed),w*0.54,arm.h*0.43,ARM);
            fork.ribs=ribs;fork.reach=select(0.13,0.099,jointed);fork.power=3.0;
            column(fork,8u,false);
            if jointed {fruit(path(arm,0.814)+d*w*0.701,w*0.272,w*0.48,accent);}
        }
        if i%3u==0u {
            if blue {fruit(path(arm,0.894)+d*w*0.71,w*0.421,w*0.61,accent);}
            if g==f::MANDACARU {bloom(path(arm,0.951)+d*w*0.59,d*0.8+UP*0.6,w*0.918,accent,12u,2u,0.46,STRAW);}
        }
        return;
    }
    if i>=count() {return;}
    switch g {
        case f::PEAR,f::EARS,f::BEAVERTAIL,f::GALAPAGEIA:{prickly_pear(i);}
        case f::BARREL,f::FISHHOOK,f::GLOBOSE,f::MELOCACTUS:{barrel(i);}
        case f::NESIOTICUS:{
            let reach=0.089+0.608*u;
            let rise=(1.0-0.778*u)*(0.83+0.144*jitter());
            var b=surface(d*reach*0.27,a,w*(1.0+0.169*jitter()),rise,LAVA);
            b.reach=0.73*reach;b.c=mix(base,accent,select(0.159,0.861,u<0.418))*vary(0.28);
            attach(3u,b.origin,path(b,1.0));
            column(b,10u,u<0.418);
        }
        default:{
            let r=sqrt(u);
            let h=select(0.99-r*0.24+jitter()*0.188,1.0,i==0u);
            var b=surface(d*r*w*sqrt(f32(count()))*0.91,a,w*(1.0+0.17*jitter()),h,COLUMN);
            b.reach=r*select(0.128,0.275,g==f::PIPE);b.ribs=ribs;
            attach(3u,b.origin,path(b,1.0));
            column(b,select(10u,17u,g==f::WOOL),i==0u);
        }
    }
}

fn trailing(a:f32,h:f32,t:f32,i:u32) -> vec3f {
    return radial(a)*(0.045+0.22*sqrt(t)+0.06*sin(t*6.0+f32(i))*t)+UP*(1.0-h*t+0.066*sin(TAU*t));
}
fn rosette(i:u32) {
    let g=form();
    let stems=select(select(1u,6u,g==f::CHICKS),5u,g==f::AEONIUM);
    let t=f32(i)/f32(count());
    for(var k=0u;k<stems;k++){
        let a=phase+f32(i)*TURN+f32(k);
        var at=ZERO;
        if g==f::AEONIUM {
            at=radial(f32(k)*TURN)*0.32*sqrt(f32(k))+UP*(0.76-0.084*f32(k));
            if i==0u {tube(ZERO,at,0.043,0.024,WOOD,7u);}
        } else if k>0u {at=radial(f32(k)*TURN)*0.76;}
        let s=select(select(1.0,0.45,k>0u),0.53,g==f::AEONIUM);
        let l=s*(1.0-0.48*t*t*t)*(0.94+rand()*0.12);
        let h=l*(0.09+1.23*t+0.055*jitter());
        var b=surface(at,a,s*width(),h,ROSETTE);
        b.power=l;b.age=t;b.reach=l*(1.0-t*0.87);
        if k==0u {attach(7u,at,path(b,1.0));}
        grid(b,select(10u,16u,detail()),select(8u,12u,detail()));
        if long_leaf() && detail() {
            for(var j=1u;j<11u;j++){
                for(var side=0u;side<2u;side++){
                    let pt=rib(b,0.5*f32(side),f32(j)/12.0).pos;
                    tube(pt,pt+b.side*width()*select(0.15,-0.15,side==1u)+b.dir*0.023,0.005,0.0003,STRAW,3u);
                }
            }
        }
    }
    if g==f::ALOE && i==0u {
        tube(ZERO,UP*1.44,0.014,0.008,base,7u);
        for(var k=0u;k<34u;k++){
            let dir=radial(TURN*f32(k));
            bead(dir*0.037+UP*(1.0+f32(k)*0.013),dir*0.6+UP*0.8,0.021,0.075,1.0,accent*vary(0.28),3u,6u,4u);
        }
    }
}
fn jade(i:u32) {
    if i>2u {return;}
    let trunk=radial(phase)*0.41*0.52+UP*0.41;
    if i==0u {tube(ZERO,trunk,0.056,0.03136,vec3f(0.227,0.188,0.098),8u);}
    let a=phase+TURN*f32(i)+0.39;
    let root=trunk*(0.6+0.2*f32(i));
    let h=0.41*(0.62+0.27*rand());
    let tip=root+radial(a)*h*0.52+UP*h;
    attach(3u,root,tip);
    tube(root,tip,0.0319,0.01787,vec3f(0.227,0.188,0.098),7u);
    for(var j=0u;j<3u;j++){
        let node=mix(root,tip,0.6+0.2*f32(j));
        let dir=a+TURN*f32(j)+0.39;
        let len=h*(0.62+0.27*rand());
        let end=node+radial(dir)*len*0.52+UP*len;
        for(var k=0u;k<4u;k++){
            let angle=dir+TURN*f32(k)+0.39;
            let start=select(mix(node,end,0.6+0.2*f32(k)),node,k==3u);
            let span=len*(0.62+0.27*rand());
            let pt=select(start+radial(angle)*span*0.52+UP*span,end,k==3u);
            tube(start,pt,0.012,0.006,vec3f(0.227,0.188,0.098),7u);
            for(var m=0u;m<9u;m++){
                let axis=radial(angle+f32(m)*1.62)*0.8+UP*0.6;
                let pos=mix(start,pt,0.4+0.075*f32(m))+axis*0.046;
                let c=mix(base,accent,0.13*rand());
                bead(pos,axis,width(),0.079,0.49,c*vary(0.28),1u,select(6u,9u,detail()),select(4u,6u,detail()));
            }
        }
    }
}

fn aloe(i:u32) {
    let g=form();
    let tree=g==f::VAOMBE;
    let branch=g==f::DIVARICATA;
    let bristles=g==f::HAWORTHIOIDES;
    let narrow=g==f::ALBIFLORA || g==f::BELLATULA;
    let heads=select(select(1u,5u,bristles),3u,branch);
    let n=select(count(),u32(ceil(f32(count())*0.58)),bristles);
    if i>=n {return;}
    for(var k=0u;k<heads;k++){
        let dir=radial(phase+f32(k)*TURN);
        let at=dir*select(select(0.01,0.179*f32(k),branch),0.37,bristles && k>0u)+UP*select(select(0.052,0.59-0.089*f32(k),branch),0.638,tree);
        let a=f32(i)*TURN+phase+f32(k)*2.41;
        let q=(f32(i)+0.4)/f32(n);
        let angle=select(select(select(-0.185,-0.41,narrow),-0.865,branch),-1.32,tree)+q*select(select(1.59,2.33,branch),2.88,tree);
        let len=width()*(1.0-0.38*q*q*q+0.088*jitter())*select(1.0,0.66,bristles && k>0u);
        let w=len*select(select(select(0.14,0.096,tree),0.226,g==f::RAUHII),0.041,narrow);
        let root=at-UP*(1.0-q)*select(0.045,0.151,tree);
        let arch=len*select(select(0.073,0.226,narrow),0.213,tree)*(1.0-q);
        var b=lamina(root,radial(a),UP,len*cos(angle),len*sin(angle),w,arch,select(base,WOOD,tree && q<0.19));
        b.power=0.646;b.flare=-1.05;b.fold=0.47;b.twist=0.21*jitter();
        if k==0u {attach(7u,root,root+b.dir*b.reach+UP*b.rise);}
        ribbon(b,select(22u,10u,bristles),select(8u,4u,bristles));
        if i==0u {
            tube(ZERO,at,select(0.067,0.042,branch),0.049,select(base,WOOD,tree||branch),10u);
            let h=select(0.53,0.22,bristles || narrow);
            let axis=unit(UP+dir*0.18);
            tube(at,at+axis*h,0.009,0.004,base,7u);
            let m=select(24u,11u,narrow);
            for(var j=0u;j<m;j++){
                let u=f32(j)/f32(m);
                let side=radial(f32(j)*TURN);
                let pos=at+axis*h*(0.68+0.32*u);
                let tip=pos+side*0.048+UP*select(0.072*u-0.027,0.028,g==f::CAPITATA);
                tube(pos,tip,0.006,0.011,accent*vary(0.23),6u);
            }
        }
    }
}
fn kalanchoe(i:u32) {
    let g=form();
    let felt=g==f::BEHARENSIS;
    let panda=g==f::TOMENTOSA;
    let mother=g==f::DAIGREMONTIANA;
    let tubes=g==f::DELAGOENSIS;
    let walking=g==f::SYNSEPALA;
    let katy=g==f::BLOSSFELDIANA;
    let copper=g==f::ORGYALIS;
    let clusters=select(select(select(4u,3u,walking||copper),6u,katy||g==f::FEDTSCHENKOI),1u,mother||tubes);
    if i>=clusters {return;}
    let a=phase+f32(i)*TURN;
    let root=select(ZERO,radial(a)*0.71+UP*0.052,walking&&i>0u);
    if walking && i>0u {tube(ZERO,root,0.014,0.008,base,6u);}
    let t=f32(i)/f32(clusters);
    let h=select(select(select(0.594,0.874,felt),0.249,katy),0.086,walking)*(1.0-0.477*t+0.086*jitter());
    let end=root+radial(a)*select(pow(t,0.66)*select(0.329,0.409,felt),0.0,walking)+UP*h;
    attach(3u,root,end);
    tube(root,end,select(0.018,0.044,felt),select(0.009,0.018,felt),select(base,WOOD,felt),8u);
    for(var j=0u;j<count();j++){
        let q=(f32(j)+0.7)/f32(count());
        let start=mix(root,end,select(0.082+0.918*q,0.537+0.463*q,felt));
        let n=select(2u,3u,tubes);
        for(var k=0u;k<n;k++){
            let az=a+PI*(f32(k)*2.0/f32(n)+f32(j)*select(0.5,1.0/3.0,tubes))+0.138*jitter();
            let size=width()*(1.0-0.396*q*q*q+0.071*jitter())*select(1.0,0.46,walking&&i>0u);
            let w=size*select(select(select(select(0.401,0.463,felt),0.238,mother),0.223,panda),0.053,tubes);
            let rise=size*(0.012+q*select(0.53,0.843,panda)+0.078*jitter());
            let arch=size*select(select(0.093,0.026,tubes),0.15,mother);
            var b=lamina(start,radial(az),UP,size,rise,w,arch,select(base,mix(base,accent,pow(q,1.56)),copper));
            b.flare=select(select(0.871,0.0,tubes),-0.714,mother||felt);
            b.ripple=select(0.07,0.15,felt);b.fold=0.29;
            ribbon(b,select(12u,24u,detail()),select(6u,8u,detail()));
            if mother || tubes {
                for(var l=0u;l<6u;l++){
                    let u=select(0.55+0.068*f32(l),0.92+0.01*f32(l),tubes);
                    let pt=start+b.dir*size*u+UP*(rise*u+arch*4.0*u*(1.0-u))+b.side*w*select(-0.81,0.81,l%2u==1u)*sin(PI*u);
                    bead(pt,UP,0.007,0.014,0.6,accent,1u,5u,3u);
                }
            }
        }
    }
    if katy {
        for(var j=0u;j<9u;j++){
            let pt=end+radial(TURN*f32(j))*0.065+UP*(0.087+rand()*0.064);
            tube(end,pt,0.004,0.002,base,5u);
            bloom(pt,UP,0.034,accent,4u,1u,0.27,STRAW);
        }
    }
}
fn pachypodium(i:u32) {
    let g=form();
    let single=g==f::GEAYI;
    let tall=single || g==f::LAMEREI || g==f::RUTENBERGIANUM;
    let flat=g==f::BREVICAULE;
    let dense=g==f::DENSIFLORUM;
    let red=g==f::BARONII;
    let grey=select(vec3f(0.309,0.266,0.194),vec3f(0.462,0.434,0.361),flat);
    let h=select(select(select(select(0.241,0.327,red),0.109,flat),0.57,tall),0.91,single);
    let r=select(select(select(select(0.241,0.096,red),0.391,flat),0.076,tall),0.057,single);
    if i==0u {
        if flat {bead(UP*h*0.59,UP,r,0.099,0.96,grey,0u,22u,10u);}
        else {
            var size=r*1.1;
            for(var k=1u;k<=22u;k++){
                let t=f32(k)/22.0;
                let tip=r*(1.1-0.51*t+0.157*sin(t*PI)-0.58*pow(t,12.0));
                tube(UP*h*(t-1.0/22.0),UP*h*t,size,tip,grey,17u);
                size=tip;
            }
        }
    }
    let a=phase+f32(i)*TURN;
    let q=(f32(i)+0.15)/f32(count());
    let start=UP*h*(0.975-q*0.41);
    let reach=select(select(width()*(0.17+0.841*pow(q,0.59)),0.32*(0.26+q*0.78),flat),0.0,single);
    let rise=select(select(select(0.382,0.534,dense)*(1.0-0.67*q+0.22*jitter()),0.11,flat),0.031,single);
    let end=start+radial(a)*reach+UP*rise;
    attach(3u,start,end);
    let w=select(select(select(0.053,0.027,red),0.033,tall),0.14,flat);
    if flat {bead(end-UP*0.078,UP,w,0.083,0.92,grey,0u,12u,8u);}
    else {
        tube(start,end,w*1.36,w*0.52,grey,12u);
        for(var j=0u;j<37u;j++){
            let t=0.068+0.91*f32(j)/37.0;
            let pt=mix(start,end,t)+radial(a+TURN*f32(j))*w*(1.36-0.84*t);
            tube(pt,pt+radial(a+TURN*f32(j))*0.024+UP*0.015,0.0048,0.00018,STRAW,4u);
        }
    }
    let leaves=select(select(select(11u,7u,dense),26u,tall),48u,single);
    for(var j=0u;j<leaves;j++){
        let u=f32(j)/f32(leaves);
        let len=select(0.14,0.29,tall)*(0.81+0.36*rand());
        blade(end,a+f32(j)*TURN,len*(1.0-0.67*u),len*(1.26*u-0.37),len*0.115,len*0.12,base);
    }
    if !tall || i==0u {
        let tip=end+UP*0.17;
        tube(end,tip,0.006,0.004,base,6u);
        bloom(tip,UP,select(0.061,0.039,dense),accent,5u,1u,0.32,STRAW);
    }
}
fn thicket(i:u32,a:f32) {
    let g=form();
    let curved=g==f::PROCERA;
    let upright=g==f::ASCENDENS;
    let small=g==f::MONTAGNACII;
    let whip=g==f::DUMOSA;
    let octopus=g==f::DIDIEREA;
    let pendant=g==f::TROLLII;
    let silver=g==f::STENOCLADA;
    let zigzag=g==f::DECARYA;
    let bulb=g==f::LOPHOGONA || g==f::LEUCONEURA;
    let flowers=g==f::MILII || g==f::GEROLDII;
    let top=UP*select(select(select(0.056,0.173,curved),0.342,upright),0.45,octopus);
    if !whip && i==0u {tube(ZERO,top,select(0.044,0.076,octopus),0.032,base,12u);}
    let q=(f32(i)+0.18)/f32(count());
    let start=top*(1.0-q*0.42);
    let h=(1.0-start.y)*(1.0-q*select(select(0.306,0.56,whip),0.98,pendant)+0.11*jitter());
    let w=select(width(),0.51,g==f::THOR || g==f::EDMONSTONEI);
    let r=select(select(select(0.02,0.025,small),0.033,upright),0.009,whip);
    var prev=start;
    var size=r*1.14;
    let n=select(45u,64u,detail());
    for(var j=1u;j<=n;j++){
        let t=f32(j)/f32(n);
        let reach=w*(0.086+pow(q,0.54))*select(t,sin(1.64*t),curved || upright);
        let sway=sin(t*PI*select(1.0,2.0,curved))*q*select(0.087,0.048,curved);
        let tip=start+radial(a)*reach+UP*(h*t+select(0.0,0.148*sin(t*PI)*q,pendant||whip))+radial(a+PI*0.5)*(sway+select(0.0,0.028*sin(t*PI*8.0),zigzag));
        let radius=r*(1.14-0.43*t-0.67*pow(t,16.0));
        tube(prev,tip,size,radius,base,7u);
        prev=tip;size=radius;
        let angle=a+f32(j)*select(TURN,2.76,small);
        if whip || silver || g==f::COMOSA || g==f::THOR || g==f::EDMONSTONEI {
            if j%7u==0u {
                let end=tip+radial(angle)*0.14+UP*0.09;
                tube(tip,end,0.009,0.003,base,5u);
                if !whip {
                    for(var k=0u;k<3u;k++){tube(end,end+radial(angle+TURN*f32(k))*0.057+UP*0.073,0.004,0.0003,base,4u);}
                }
            }
        } else if t>0.114 {
            let root=tip+radial(angle)*0.85*radius;
            let len=select(select(0.034,0.048,small),0.061,octopus);
            let end=root+(radial(angle)+UP*(0.274+jitter()*0.33))*len;
            if !bulb {tube(root,end,0.0039,0.00023,STRAW,3u);}
            if (!bulb && !flowers && t>0.2) || t>0.79 {
                for(var k=0u;k<2u;k++){
                    let dir=radial(angle+select(-0.44,0.44,k==1u));
                    let l=select(0.027,0.123,flowers||bulb);
                    ribbon(lamina(root,dir,UP,l,0.72*l,l*0.39,0.21*l,base*vary(0.28)),4u,2u);
                }
            }
        }
    }
    attach(3u,start,prev);
    if flowers || bulb {bloom(prev,UP,0.046,accent,4u,1u,0.29,STRAW);}
}
fn succulent(i:u32) {
    if i>=count() {return;}
    let g=form();
    let a=phase+f32(i)*TURN;
    let w=width();
    switch g {
        case f::PEARLS,f::SEDUM:{
            let h=select(0.54+0.46*rand(),1.0,i==0u);
            var prev=trailing(a,h,0.0,i);
            attach(3u,prev,trailing(a,h,1.0,i));
            for(var j=1u;j<=14u;j++){
                let tip=trailing(a,h,f32(j)/14.0,i);
                tube(prev,tip,0.006,0.006,base,5u);
                prev=tip;
            }
            let n=h*select(61.0,18.0,g==f::PEARLS);
            for(var k=0u;f32(k)<n;k++){
                let pt=trailing(a,h,f32(k)/n,i);
                let dir=radial(f32(k)*TURN)*0.8-UP*0.6;
                let c=mix(base,accent,rand()*0.44);
                bead(pt+dir*w*0.79,dir,w*0.83,w*select(1.68,0.92,g==f::PEARLS),1.0,c*vary(0.28),3u,select(5u,9u,detail()),select(4u,6u,detail()));
            }
        }
        case f::LITHOPS:{
            let pt=radial(a)*sqrt(f32(i))*0.545+UP*(0.28+rand()*0.056);
            attach(3u,pt,pt+UP*0.51);
            for(var j=0u;j<2u;j++){
                let at=pt+radial(a)*w*select(-0.69,0.69,j==1u);
                grid(surface(at,a,w,0.51,STONE),18u,15u);
            }
            if i==0u {bloom(pt+UP*0.51,UP,0.306,accent,19u,2u,0.21,STRAW);}
        }
        case f::JADE:{jade(i);}
        case f::AGAVE,f::VICTORIA_AGAVE,f::BLUE_AGAVE,f::ALOE,f::ZEBRA,f::ECHEVERIA,f::CHICKS,f::AEONIUM:{rosette(i);}
        case f::VAOMBE,f::DIVARICATA,f::HAWORTHIOIDES,f::MACROCLADA,f::CAPITATA,f::ALBIFLORA,f::BELLATULA,f::RAUHII:{aloe(i);}
        case f::BEHARENSIS,f::TOMENTOSA,f::DAIGREMONTIANA,f::DELAGOENSIS,f::SYNSEPALA,f::BLOSSFELDIANA,f::FEDTSCHENKOI,f::ORGYALIS:{kalanchoe(i);}
        case f::GEAYI,f::LAMEREI,f::RUTENBERGIANUM,f::BREVICAULE,f::DENSIFLORUM,f::BARONII,f::ROSULATUM,f::HOROMBENSE:{pachypodium(i);}
        default:{thicket(i,a);}
    }
}
