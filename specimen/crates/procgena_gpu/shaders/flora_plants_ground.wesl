// Fern moss, and the herbs, large ferns and tropical plants without a plan, from
// nature/{carpets,paramo,epiphytes,ecuador-ferns,canopy}.js of TreeGen 2.17.2. See
// flora/LICENSE-TreeGen.
import package::flora_common::{UP, PI, radial};
import package::flora_plants_forms as f;
import package::flora_plants_surfaces::{attach, base, accent, TURN, phase, rand, jitter, vary, form, count, width, detail, tube, bead, lamina, ribbon};

const ZERO=vec3f(0);

fn moss(i:u32) {
    let a=f32(i)*TURN+phase;
    let q=sqrt(f32(i)/f32(count()));
    // Skip one random number. The ones after it decide the shape of the moss.
    _=rand();
    let foot=radial(a)*q*0.579;
    let h=(1.0-0.25*q)*(0.68+0.32*rand());
    let c=base*vary(0.59);
    attach(7u,foot,foot+UP*h);
    for(var j=0u;j<9u;j++){ribbon(lamina(foot,radial(a+f32(j)*TURN),UP,0.55,0.267,0.118,0.055,c),5u,2u);}
    var prev=foot;
    for(var j=0u;j<29u;j++){
        let t=(f32(j)+0.8)/30.0;
        let pos=foot+radial(a+0.33*sin(3.0*t+f32(i)))*1.65*t+UP*h*(t+0.25*sin(t*PI));
        tube(prev,pos,0.024*(1.0-0.9*(t-1.0/30.0)),0.024*(1.0-0.9*t),c,5u);
        prev=pos;
        let size=0.36*(1.0-t*t);
        var b=lamina(pos,radial(a+select(-1.06,1.06,j%2u==1u)),UP,size,0.071,0.064*(1.0-0.62*t),size*0.29,mix(c,accent,0.23+0.59*t));
        b.fold=0.51;
        ribbon(b,select(9u,15u,detail()),2u);
    }
}

// A rosette of narrow leaves, with a flower head on a long stalk above every fifth leaf.
fn heads(i:u32) {
    let d=radial(phase+f32(i)*TURN);
    let t=f32(i)/f32(count());
    let root=d*0.13*sqrt(t);
    let tip=root+UP*0.43*(0.86+rand()*0.28);
    attach(3u,root,tip);
    var b=lamina(root,d,UP,0.48*(1.0-t*0.91),0.43*(1.46*t-0.24),width(),0.12,base*vary(0.23));
    b.flare=-0.72;b.fold=0.51;b.twist=jitter()*0.52;
    ribbon(b,12u,4u);
    if i%5u==0u {
        let end=tip+d*0.23+UP*0.39;
        tube(root,end,0.003,0.002,base,6u);
        let size=select(0.024,0.042,form()==f::PAEPALANTHUS);
        bead(end,UP,size,0.036,1.0,accent,3u,select(8u,11u,detail()),select(5u,7u,detail()));
    }
}

// One frond of a large fern, with its leaflets in two rows.
fn frond(i:u32) {
    let g=form();
    let low=g==f::LOPHOSORIA;
    let red=g==f::BRASILIENSE;
    let fans=g==f::MACROPHYLLUM;
    let trunk=radial(phase)*0.023+UP*select(0.056,0.188,low);
    if i==0u {tube(ZERO,trunk,0.039,0.031,base,7u);}

    // The arching stalk.
    let a=phase+f32(i)*TURN;
    let t=(f32(i)+0.5)/f32(count());
    let theta=select(0.056,-0.274,low)+t*select(1.389,1.44,low);
    let len=select(0.796,0.827,low)*(0.91+0.14*rand());
    let axis=radial(a)*len*cos(theta)+UP*len*sin(theta);
    attach(11u,trunk,trunk+axis);
    let c=select(base,accent,(red && t>0.812) || (fans && t>0.887));
    var prev=trunk;
    for(var j=1u;j<=17u;j++){
        let u=f32(j)/17.0;
        let tip=trunk+axis*u+UP*len*0.769*u*(1.0-u);
        tube(prev,tip,0.006-0.0049*(u-1.0/17.0),0.006-0.0049*u,select(c,vec3f(0.034,0.019,0.01),fans),5u);
        prev=tip;
    }

    // The leaflets.
    let pairs=select(select(28u,19u,low),7u,fans);
    for(var j=0u;j<2u*pairs;j++){
        let side=select(-1.0,1.0,j%2u==1u);
        let u=(f32(j/2u)+0.48+0.236*side)/f32(pairs);
        let s=0.201+0.796*u;
        let d=radial(a+side*(1.418-0.555*u));
        let l=width()*select(1.05,0.864,fans)*sqrt(1.0-pow(u,1.87))*select(1.0,1.31-0.54*u,low);
        let root=trunk+axis*s+UP*len*0.769*s*(1.0-s);
        var b=lamina(root,d,UP,l,select(-0.127,-0.257,fans)*l,select(select(0.021,0.018,red),0.063,fans),l*0.197,c);
        b.fold=0.245;b.power=select(0.711,0.48,fans);b.flare=select(0.039,0.62,fans);
        ribbon(b,select(6u,19u,low),2u);
    }
}

// A leaf of a prayer plant that stands on a cane, and with the first leaf the cane itself.
fn cane_leaf(i:u32) {
    let height=0.56;
    if i==0u {
        var prev=ZERO;
        for(var j=1u;j<=32u;j++){
            let t=f32(j)/32.0;
            let tip=vec3f(0.046*t*t,height*t,0.0);
            tube(prev,tip,0.021*(1.28-0.49*(t-1.0/32.0)),0.021*(1.28-0.49*t),base*(0.89+0.138*sin(73.0*t)),8u);
            prev=tip;
        }
    }

    // The leaf stalk.
    let t=(f32(i)+0.37)/f32(count());
    let d=radial(phase+f32(i)*TURN);
    let l=(0.89+rand()*0.21)*(1.0-0.3*pow(t,5.0));
    let start=vec3f(0.046*height*1.5,height*(0.12+0.88*t),0.0);
    let at=start+d*0.09*(0.75-0.59*t)*l+UP*0.09*(0.62+0.75*t)*l;
    tube(start,at,width()*0.064,width()*0.046,base*vary(0.28),7u);

    // The blade.
    let len=l*0.47;
    let rise=len*(1.52*t-0.48);
    var b=lamina(at,d,UP,len*(1.0-0.64*t),rise,width()*l,len*0.235,base*vary(0.28));
    b.twist=jitter()*0.39;b.fold=0.33;b.curve=jitter()*0.082;
    b.flare=0.035;b.ripple=0.074;b.power=0.75;
    attach(7u,start,at+d*b.reach+UP*rise);
    ribbon(b,select(14u,24u,detail()),select(6u,10u,detail()));
}

fn ground(i:u32) {
    switch form() {
        case f::PAEPALANTHUS,f::SYNGONANTHUS:{heads(i);}
        case f::VEITCHIANA:{cane_leaf(i);}
        default:{frond(i);}
    }
}
