// TreeGen branchlet.js. A node shares its point with every dependent
// branch. A hand of opposite leaves, a cedar spur and a scale fan have
// distinct socket arrangements even at the same shoot dimensions.
import package::flora_paint_common::{p,PI};
import package::flora_shoot::{rnd,jitter,stem,bud,needle,side_of,radial};
const FIR=3u;
const AWL=4u;
const LANCE=5u;
const RANKS=6u;
const WHORL=7u;
const SPUR=8u;
const LARCH=9u;
const COASTAL=10u;
const OPPOSITE=11u;
const ALTERNATE=12u;
const SEQUOIA=13u;
const FAN=14u;
const CYPRESS=15u;
const THREE=16u;
const YEW=17u;
const SWIVEL=2.399963;

var<private> phase:f32;
var<private> bend:f32;
var<private> peak:f32;
var<private> fan:bool;
var<private> cypress:bool;
var<private> spur:bool;
var<private> awl:bool;
var<private> feather:bool;
// Long shoots without side twigs that hang next to each other, as a bunya pine's do.
var<private> ropes:bool;
var<private> axis:vec3f;
var<private> side:vec3f;
var<private> face:vec3f;

fn leader(t:f32)->vec3f{
    return vec3f(p.span*(bend*t+select(0.085,0.24,p.shoot_type==RANKS)*sin(PI*t)),
        peak*t,p.span*select(0.21*t*t-0.07*t,-0.34*t*t,fan));
}
fn blade(root:vec3f,az:f32,tilt:f32,reach:f32,age:f32){
    let dir=radial(side,face,az)*cos(tilt)+axis*sin(tilt);
    let tip=root+dir*reach;
    let mid=mix(root,tip,0.51)+axis*reach*select(0.035,-0.13,awl);
    let light=0.23+0.49*age+0.18*dir.z+jitter()*0.18;
    let radius=p.radius*(0.92+0.13*rnd());
    needle(root,mid,tip,radius,light,!spur);
}
fn twig(a:vec3f,b:vec3f,main:bool,start:f32,end:f32){
    let k=p.shoot_type;
    let size=p.blade_length;
    let run=length(b-a);
    axis=normalize(b-a);
    side=side_of(axis);
    face=cross(side,axis);
    // The shoots of a low shrub are thinner in proportion, and still green.
    let girth=min(1.0,p.shoot_length/0.3);
    let r=select(0.0024,0.0037,main)*(1.0-0.46*end)*select(1.0,0.48,fan)*girth;
    let green=fan||k==SEQUOIA||(awl && (p.traits&8192u)!=0u)||girth<1.0;
    stem(a,b,r,green&&(!main||end>0.46));
    if end==1.0 && (k==WHORL||spur||k==FIR||k==YEW) {bud(b,axis,r*1.6);}
    let density=p.pairs/select(14.0,6.0,k==WHORL||spur);
    let angle=phase+start*19.0;
    if feather {
        let spacing=p.radius*select(select(2.5,1.68,k==COASTAL),3.62,k==OPPOSITE);
        let n=max(1.0,round(run*min(1.4,density)/spacing));
        for(var i=0.0;i<n;i+=1.0){
            let t=(i+0.46+jitter()*0.1)/n;
            let age=mix(start,end,t);
            if age<0.054 {continue;}
            let root=mix(a,b,t);
            let reach=size*(0.59+0.42*pow(max(0.0,sin(PI*age)),0.72))*(1.0+0.09*jitter());
            let pitch=p.rise+0.51*pow(age,6.0)+select(0.07,0.15,k==OPPOSITE)*jitter();
            let roll=select(select(0.13,0.185,k==YEW),0.29,k==COASTAL)*jitter();
            let az=(i%2.0)*PI+roll;
            blade(root,az,pitch,reach,age);
            if k==OPPOSITE {blade(root,PI-az,pitch,reach*(0.95+0.13*jitter()),age);}
        }
        return;
    }
    if fan {
        let n=max(1.0,round(run*min(density,1.6)/select(0.0035,size,k==THREE)));
        for(var i=0.0;i<n;i+=1.0){
            let root=mix(a,b,(i+0.35)/n);
            let pair=i%2.0==1.0;
            for(var j=0.0;j<select(2.0,3.0,k==THREE);j+=1.0){
                var az=j*PI+select(0.0,PI/2.0,pair);
                var tilt=select(select(0.8,1.07,pair),0.98,cypress)+p.rise*0.65;
                if k==THREE {az=(i+2.0*j)*PI/3.0; tilt=0.64+p.rise*0.59;}
                blade(root,az,tilt,size*select(1.0,0.81,pair&&!cypress)*(1.0+jitter()*0.09),end);
            }
        }
        return;
    }
    if k==WHORL||spur {
        var n=max(1.0,round(run*56.0*min(1.65,density)));
        if k==WHORL {n=select(2.0,select(0.0,1.0,end==1.0),main);}
        for(var i=0.0;i<n;i+=1.0){
            var t=1.0-(n-i-1.0)*0.56;
            if spur {t=(i+0.48+0.2*jitter())/n;}
            var socket=mix(a,b,t);
            var count=3.0*p.tuft;
            if k==WHORL {count=clamp(round(p.pairs*3.75+3.0*jitter()),10.0,30.0);}
            let roll=angle+i*SWIVEL;
            let centre=select(axis,normalize(radial(side,face,roll)+axis*0.62),spur);
            if k==LARCH {
                let peg=socket+centre*(0.0045+0.002*rnd());
                stem(socket,peg,0.0016,false);
                socket=peg;
            }
            let u=side_of(centre);
            let v=cross(u,centre);
            for(var j=0.0;j<count;j+=1.0){
                let theta=roll+(j+0.19*jitter())*2.0*PI/count;
                let lean=select(0.23,0.46,spur)+p.rise+0.14*jitter()+0.25*(j%2.0);
                let dir=radial(u,v,theta)*cos(lean)+centre*sin(lean);
                let tip=socket+dir*size*(0.73+0.35*rnd());
                let mid=mix(socket,tip,0.46)+axis*size*0.09;
                needle(socket,mid,tip,p.radius,0.42+0.22*dir.z+0.24*jitter(),!spur);
            }
        }
        if k==WHORL {return;}
    }
    var spacing=p.radius*1.07;
    if k==RANKS {spacing=0.006;}else if ropes {spacing=0.0075;}else if awl {spacing=0.0033;}else if spur {spacing=0.008;}else if k==FIR {spacing=0.00265;}
    let sites=max(1.0,round(run*min(density,1.6)/spacing));
    for(var i=0.0;i<sites;i+=1.0){
        let t=(i+0.55+0.23*jitter())/sites;
        let age=mix(start,end,t);
        if age<select(0.065,0.03,k==RANKS) || (spur && age<0.68){continue;}
        let root=mix(a,b,t);
        let reach=size*(0.75+0.32*rnd())*(1.0-0.18*pow(age,8.0));
        if k==FIR {
            let bank=0.15+0.52*jitter()+0.3*age;
            blade(root,select(bank,PI-bank,i%2.0==1.0),p.rise+0.28*age+0.13*jitter(),reach,age);
            if (p.traits&32u)!=0u && rnd()<0.47 {
                let az=PI/2.0+0.66*jitter();
                let tilt=p.rise+0.47+0.19*jitter();
                blade(mix(a,b,t-0.28/sites),az,tilt,reach*0.7,age);
            }
        }else if k==RANKS {
            let bank=select(0.09,0.83,p.sapling==0u && i%2.0==1.0)+0.13*jitter();
            for(var j=0;j<2;j++){
                let tilt=0.045+p.rise+0.25*age+0.057*jitter();
                let width=reach*(0.81+0.15*sin(3.14*age)+0.055*jitter());
                blade(root,select(bank,PI-bank,j==1),tilt,width,age);
            }
        }else{
            let sweep=select(select(select(0.075,0.04,spur),0.48,awl),0.17,k==SEQUOIA);
            let az=angle+i*SWIVEL+0.12*jitter();
            let tilt=sweep+p.rise+0.22*age+0.13*jitter();
            blade(root,az,tilt,reach,age);
        }
    }
}

fn lateral(fork:vec3f,end:vec3f,k:u32){
    // Tiny pressed leaves need more, shorter twigs to show.
    let short_scales=awl&&p.blade_length<0.00699;
    if !fan && p.shoot_type!=SEQUOIA && !short_scales {twig(fork,end,false,0.0,1.0); return;}
    var base=fork;
    let n=select(3u,2u,fan&&k>=4u);
    for(var m=0u;m<n;m++){
        var socket=mix(fork,end,0.21+0.24*f32(m));
        var tip=mix(socket,end,0.62);
        if fan {
            socket=mix(fork,end,0.2+0.21*f32(m)+0.04*jitter());
            tip=mix(socket,end,0.49+0.31*rnd());
            let spread=select(1.0,-1.0,m%2u==1u)*(0.15+0.075*rnd());
            tip.x+=(end.y-fork.y)*spread;
            tip.y-=(end.x-fork.x)*spread;
            tip.z+=p.span*0.036*jitter();
        }else{
            tip.x+=select(-1.0,1.0,m%2u==1u)*(0.024+rnd()*0.035);
            tip.y+=0.016+rnd()*0.037;
            tip.z+=0.031*jitter();
        }
        twig(base,socket,false,0.0,0.5);
        twig(socket,tip,false,0.0,1.0);
        base=socket;
    }
    twig(base,end,false,0.5,1.0);
}
fn branchlet(tile:u32){
    let k=p.shoot_type;
    let size=p.blade_length;
    let s=p.span;
    cypress=k==CYPRESS||k==THREE;
    fan=k==FAN||cypress;
    spur=k==SPUR||k==LARCH;
    awl=k==AWL||k==SEQUOIA;
    feather=(k>=COASTAL&&k<=ALTERNATE)||k==YEW;
    ropes=k==LANCE&&p.laterals==0u;
    bend=p.leaf_bend+jitter()*select(0.16,0.085,k==RANKS);
    peak=0.96*p.shoot_length-size*select(select(1.0,0.4,k==RANKS),1.05,k==WHORL);
    phase=rnd()*PI*2.0;
    if k==RANKS||ropes {
        const ROWS=array<f32,5>(-1.0,0.0,1.0,-0.45,0.5);
        for(var strand=0u;strand<select(3u,5u,ropes);strand++){
            let row=ROWS[strand];
            var last=vec3f(0);
            var extent=1.0;
            if row!=0.0 {extent=0.67+0.19*rnd();}
            let spread=0.64+0.08*jitter();
            let pitch=0.19*jitter();
            for(var i=1;i<=4;i++){
                let t=f32(i)/4.0;
                var node=leader(t);
                node.y*=extent;
                node.x+=row*s*spread*t*(1.5-0.5*t);
                node.z+=s*t*(pitch-0.37*t);
                twig(last,node,row==0.0,t-0.25,t);
                last=node;
            }
        }
        return;
    }
    var count=p.laterals;
    if k==OPPOSITE {count/=2u;}else if count>0u {count+=u32(rnd()*2.0);}
    var a=vec3f(0);
    var start=0.0;
    for(var i=0u;i<=count;i++){
        var t=1.0;
        if i<count {t=0.1+0.72*(f32(i)+0.42+0.17*jitter())/f32(count);}
        let node=leader(t);
        twig(a,node,true,start,t);
        a=node;
        start=t;
        if i==count {break;}
        let bank=select(1.0,-1.0,(i+tile)%2u==1u);
        let sideways=max(s*0.12,s*0.93-size*select(0.75,0.88,k==WHORL));
        let x=node.x*0.62+bank*sideways*(0.74+0.24*rnd())*(1.0-0.31*t*t);
        let y=node.y+(peak-node.y)*(select(0.25,0.42,cypress)+0.32*rnd());
        let dz=jitter();
        var tip=vec3f(x,y,node.z+s*select(0.36*dz+0.08,0.09*dz-0.14,fan));
        if cypress {tip.z+=(f32(i%3u)-1.0)*0.56*s;}
        if k==OPPOSITE {
            for(var hand=-1.0;hand<=1.0;hand+=2.0){
                var delta=tip-node;
                delta.x*=hand*(0.91+0.15*jitter());
                delta.y*=0.78+0.37*jitter();
                delta.z*=hand;
                let arch=s*(0.06+0.106*rnd());
                var last=node;
                for(var j=1;j<=4;j++){
                    let at=f32(j)/4.0;
                    let q=node+delta*at+vec3f(0,arch*sin(PI*at),0);
                    twig(last,q,false,at-0.25,at);
                    last=q;
                }
            }
            continue;
        }
        var n=3u;
        if k==WHORL {n=0u;}else if feather {n=select(1u,2u,k==COASTAL);}
        else if fan {n=6u;}else if awl {n=4u;}else if k==FIR||(spur&&size>=0.03) {n=2u;}
        var last=node;
        var previous=0.0;
        for(var j=0u;j<=n;j++){
            var at=1.0;
            if j<n {at=0.22+0.59*(f32(j)+0.35+0.14*jitter())/f32(n);}
            let fork=mix(node,tip,at);
            twig(last,fork,false,previous,at);
            if j<n {
                let flank=bank*select(-1.0,1.0,j%2u==1u);
                let reach=select(0.48,0.32,fan)+select(0.22,0.32,fan)*rnd();
                var end=mix(fork,tip,reach);
                end.x+=flank*(tip.y-node.y)*(0.135+0.08*rnd());
                end.y-=flank*(tip.x-node.x)*0.16;
                end.z+=select(select(0.31,0.048,fan),0.24,cypress)*s*jitter();
                lateral(fork,end,j);
            }
            last=fork;
            previous=at;
        }
    }
}
