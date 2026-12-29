// The succulents without a plan, from nature/arid.js, thicket.js and outcrops.js of TreeGen
// 2.17.2. See flora/LICENSE-TreeGen.
import package::flora_common::{UP, PI, radial, unit};
import package::flora_plants_forms as f;
import package::flora_plants_surfaces::{attach, base, accent, TURN, TAU, phase, rand, jitter, vary, form, count, width, detail, tube, bead, bloom, lamina, ribbon};

const ZERO=vec3f(0);
const WOOD=vec3f(0.181,0.082,0.044);
const STRAW=vec3f(0.855,0.658,0.319);

fn trailing(a:f32,h:f32,t:f32,i:u32) -> vec3f {
    return radial(a)*(0.045+0.22*sqrt(t)+0.06*sin(t*6.0+f32(i))*t)+UP*(1.0-h*t+0.066*sin(TAU*t));
}
fn sedum(i:u32,a:f32) {
    let w=width();
    let h=select(0.54+0.46*rand(),1.0,i==0u);
    var prev=trailing(a,h,0.0,i);
    attach(3u,prev,trailing(a,h,1.0,i));
    for(var j=1u;j<=14u;j++){
        let tip=trailing(a,h,f32(j)/14.0,i);
        tube(prev,tip,0.006,0.006,base,5u);
        prev=tip;
    }
    let n=h*61.0;
    for(var k=0u;f32(k)<n;k++){
        let pt=trailing(a,h,f32(k)/n,i);
        let dir=radial(f32(k)*TURN)*0.8-UP*0.6;
        let c=mix(base,accent,rand()*0.44);
        bead(pt+dir*w*0.79,dir,w*0.83,w*1.68,1.0,c*vary(0.28),3u,select(5u,9u,detail()),select(4u,6u,detail()));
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
fn thicket(i:u32,a:f32) {
    let g=form();
    let curved=g==f::PROCERA;
    let small=g==f::MONTAGNACII;
    let pendant=g==f::TROLLII;
    let zigzag=g==f::DECARYA;
    let bulb=g==f::LOPHOGONA || g==f::LEUCONEURA;
    let flowers=g==f::MILII || g==f::GEROLDII;
    let top=UP*select(0.056,0.173,curved);
    if i==0u {tube(ZERO,top,0.044,0.032,base,12u);}
    let q=(f32(i)+0.18)/f32(count());
    let start=top*(1.0-q*0.42);
    let h=(1.0-start.y)*(1.0-q*select(0.306,0.98,pendant)+0.11*jitter());
    let w=select(width(),0.51,g==f::THOR || g==f::EDMONSTONEI);
    let r=select(0.02,0.025,small);
    var prev=start;
    var size=r*1.14;
    let n=select(45u,64u,detail());
    for(var j=1u;j<=n;j++){
        let t=f32(j)/f32(n);
        let reach=w*(0.086+pow(q,0.54))*select(t,sin(1.64*t),curved);
        let sway=sin(t*PI*select(1.0,2.0,curved))*q*select(0.087,0.048,curved);
        let tip=start+radial(a)*reach+UP*(h*t+select(0.0,0.148*sin(t*PI)*q,pendant))+radial(a+PI*0.5)*(sway+select(0.0,0.028*sin(t*PI*8.0),zigzag));
        let radius=r*(1.14-0.43*t-0.67*pow(t,16.0));
        tube(prev,tip,size,radius,base,7u);
        prev=tip;size=radius;
        let angle=a+f32(j)*select(TURN,2.76,small);
        if g==f::STENOCLADA || g==f::COMOSA || g==f::THOR || g==f::EDMONSTONEI {
            if j%7u==0u {
                let end=tip+radial(angle)*0.14+UP*0.09;
                tube(tip,end,0.009,0.003,base,5u);
                for(var k=0u;k<3u;k++){tube(end,end+radial(angle+TURN*f32(k))*0.057+UP*0.073,0.004,0.0003,base,4u);}
            }
        } else if t>0.114 {
            let root=tip+radial(angle)*0.85*radius;
            let len=select(0.034,0.048,small);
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
    let a=phase+f32(i)*TURN;
    switch form() {
        case f::SEDUM:{sedum(i,a);}
        case f::VAOMBE,f::DIVARICATA,f::HAWORTHIOIDES,f::MACROCLADA,f::CAPITATA,f::ALBIFLORA,f::BELLATULA,f::RAUHII:{aloe(i);}
        case f::BEHARENSIS,f::TOMENTOSA,f::DAIGREMONTIANA,f::DELAGOENSIS,f::SYNSEPALA,f::BLOSSFELDIANA,f::FEDTSCHENKOI,f::ORGYALIS:{kalanchoe(i);}
        default:{thicket(i,a);}
    }
}
