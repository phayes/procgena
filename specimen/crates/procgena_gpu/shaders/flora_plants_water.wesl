// The sedges and other plants of wet ground without a plan, from nature/{water,marsh,
// madagascar-water}.js of TreeGen 2.17.2. See flora/LICENSE-TreeGen.
import package::flora_common::{UP, PI, radial, unit};
import package::flora_plants_forms as f;
import package::flora_plants_surfaces::{attach, base, accent, TURN, TAU, phase, rand, jitter, vary, form, count, width, detail, tube, bead, blade, lamina, ribbon};

// One leaf on its stalk, for African reed and lace plant. The leaves of lace plant are only a
// net of veins.
fn stalked_leaf(i:u32) {
    let lace=form()==f::LACE_PLANT;
    let a=phase+TURN*f32(i);
    let d=radial(a);
    let w=width();
    let l=0.66+0.34*rand();
    let foot=d*sqrt(f32(i)/f32(count()))*0.31;
    let end=foot+UP*l+d*0.21+radial(phase)*0.063*sin(7.0+f32(i));
    attach(3u,foot,end);

    let root=foot*0.46;
    let at=mix(root,end,select(0.61,0.11,lace));
    tube(root,at,select(0.039,0.011,lace),0.008,base,7u);
    var b=lamina(at,d,UP,0.33,l*select(0.25,0.84,lace),w,0.12,base*vary(0.3));
    b.flare=-0.29;b.ripple=0.15;b.twist=jitter()*0.41;
    if !lace {
        ribbon(b,18u,8u);
        return;
    }
    for(var j=0u;j<16u;j++){
        let t=f32(j)/16.0;
        let centre=at+d*b.reach*t+UP*(b.rise*t+0.48*t*(1.0-t));
        let side=b.side*w*sin(PI*t);
        tube(centre-side,centre+side,0.002,0.002,base,4u);
        for(var k=0u;k<7u;k++){
            let x=f32(k)/3.0-1.0;
            let v=t+1.0/16.0;
            let tip=at+d*b.reach*v+UP*(b.rise*v+0.48*v*(1.0-v))+b.side*w*sin(PI*v)*x;
            tube(centre+side*x,tip,0.0026,0.0024,base,4u);
        }
    }
}

struct Reed {foot:vec3f, d:vec3f, h:f32, bend:f32}
fn reed_point(b:Reed,t:f32) -> vec3f {
    return b.foot+b.d*t*t+UP*b.h*t*(1.0-b.bend*pow(t,5.0));
}

// One upright stem of a papyrus or other sedge, a horsetail or a glasswort.
fn reed(i:u32) {
    let g=form();
    let a=phase+TURN*f32(i);
    let d=radial(a);
    let w=width();
    let q=sqrt((f32(i)+0.5)/f32(count()));
    let joint=g==f::HORSETAIL;
    let papyrus=g==f::PAPYRUS || g==f::UMBRELLA_SEDGE || g==f::GIGANTEUS;
    let h=(0.78+0.28*rand())*(1.0-0.21*q);
    let foot=d*q*select(0.177,0.32,joint);
    let b=Reed(foot,d*q*select(0.234,0.374,papyrus),h,0.092);
    let top=reed_point(b,1.0);
    attach(3u,foot,top);

    // The stem.
    let r=select(select(0.009,w,joint),0.0091,papyrus);
    let n=select(12u,19u,detail());
    var prev=foot;
    var radius=r;
    for(var k=1u;k<=n;k++){
        let t=f32(k)/f32(n);
        let tip=reed_point(b,t);
        let size=r*(1.0-0.45*t);
        tube(prev,tip,radius,size,base*(0.58+t*0.52),select(5u,8u,detail()));
        radius=size;prev=tip;
    }

    if papyrus {
        // A head of threads, some of which fork at the end, over four short leaves.
        let m=select(86u,21u,g==f::UMBRELLA_SEDGE);
        for(var j=0u;j<m;j++){
            let angle=a+f32(j)*TURN;
            let k=f32(j)/f32(m);
            let len=w*(1.0-0.65*k)*(0.77+0.25*rand());
            var leaf=lamina(top,radial(angle),UP,len,w*(1.19*k-0.54),select(0.0022,0.013,g==f::UMBRELLA_SEDGE),len*(0.23+0.21*rand()),select(base,accent,j%3u==0u));
            leaf.curve=0.05*jitter();
            ribbon(leaf,select(8u,12u,detail()),2u);
            if j%4u==0u {
                let pt=top+leaf.dir*len+UP*leaf.rise+leaf.side*leaf.curve;
                for(var k2=0u;k2<3u;k2++){
                    ribbon(lamina(pt,radial(angle+0.62*(f32(k2)-1.0)),UP,0.034,0.026,0.0043,0.0034,accent),3u,2u);
                }
            }
        }
        for(var j=0u;j<4u;j++){blade(top,a+f32(j)*1.57,w,-0.25,0.014,0.071,base);}
    } else if joint {
        // A dark band and a ring of thin branches at each joint.
        for(var j=1u;j<=10u;j++){
            let t=f32(j)/11.0;
            let pt=reed_point(b,t);
            tube(pt,reed_point(b,t+0.012),w,w*0.91,accent*0.55,8u);
            for(var k=0u;k<9u;k++){
                let side=radial(a+TAU*f32(k)/9.0);
                tube(pt,pt+side*0.118*(1.0-t)+UP*0.098,0.002,0.0004,base,4u);
            }
        }
    } else {
        // Side branches of six beads.
        for(var k=0u;k<9u;k++){
            let t=0.1+f32(k)*0.098;
            let pt=reed_point(b,t);
            let tip=pt+radial(a+TURN*f32(k))*0.17+UP*0.138;
            for(var j=0u;j<6u;j++){
                bead(mix(pt,tip,f32(j)/5.0),unit(tip-pt),w*0.86,0.034,1.0,mix(base,accent,t),1u,6u,4u);
            }
        }
    }
}

fn water(i:u32) {
    switch form() {
        case f::LACE_PLANT,f::MAURITIANUS:{stalked_leaf(i);}
        default:{reed(i);}
    }
}
