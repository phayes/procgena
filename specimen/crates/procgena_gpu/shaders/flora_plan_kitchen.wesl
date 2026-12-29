// Places kitchen herbs: basil, chives, coriander, dill, mint, parsley, sage and thyme. After
// ProcThreeTree 2.31.0, nature/edible.js. See flora/LICENSE-TreeGen.
import package::surface::{PI, UP};
import package::flora_plan_data::{number, rand};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, hair, straight_hair, ball, BARK, LEAF,
    PETAL, FRUIT};
import package::flora_plan_growth::{base, accent, beyond, upright, fan, begin_tube, begin_strand, mark, REACH,
    tilted_hair, saucer, Saucer, speck};
import package::flora_plan_looks::WHITE;
import package::flora_plan_values::kitchen as n;

// Forms, in the order of plan-kitchen.mjs.
const BASIL=0u;
const CHIVES=1u;
const CORIANDER=2u;
const DILL=3u;
const MINT=4u;
const PARSLEY=5u;
const SAGE=6u;
const THYME=7u;

fn form() -> u32 {return count_at(n::FORM);}

// Umbels ------------------------------------------------------------------------------------

// Spokes with small open flowers, whose outer rays curve up to one level dome. `size` and
// `head` are the radii of a flower and of the group on each ray, as shares of `r`.
struct Umbel {rays:u32, each:u32, size:f32, head:f32}
fn umbel(at:vec3f,r:f32,o:Umbel,colour:vec3f,heart:vec3f) {
    for(var k=0u;k<o.rays;k++) {
        let q=sqrt((f32(k)+0.4)/f32(o.rays));
        let out=polar(f32(k)*TURN,q,0.0);
        let tip=at+out*r+UP*(r*(0.72-0.24*q*q));
        tilted_hair(at,0.5*(at+tip)+out*(0.12*r),tip,0.017*r,base(),2u,0.3,BARK,f32(k));
        for(var j=0u;j<o.each;j++) {
            let s=r*o.head*sqrt((f32(j)+0.2)/f32(o.each));
            let out_there=sqrt(f32(j)/f32(o.each));
            speck(beyond(tip,f32(j)*TURN,s,0.05*r-0.16*s),normalize(polar(f32(j)*TURN,0.4*out_there,1.0)),
                r*o.size*select(1.0,0.75+0.45*out_there,o.size>0.05),varied(colour,0.3),heart,f32(j));
        }
    }
}

// Leaves ------------------------------------------------------------------------------------

fn plume_axis(at:vec3f,a:f32,length:f32,t:f32) -> vec3f {
    return at+polar(a,1.0,0.0)*(length*(0.92*t-0.12*t*t))+UP*(length*(0.72*t-0.6*t*t));
}
// A leaf as fine as hair, which divides twice along a soft arch.
fn plume(at:vec3f,a:f32,length:f32,colour:vec3f) {
    begin_strand(3u,0.0042,colour,0.6,BARK,plume_axis(at,a,length,0.0),plume_axis(at,a,length,1.0),0.0);
    for(var j=0u;j<=3u;j++) {mark(j,plume_axis(at,a,length,f32(j)/3.0),UP,0.0);}
    for(var k=0u;k<8u;k++) {
        for(var side=-1.0;side<=1.0;side+=2.0) {
            let t=0.24+0.095*f32(k);
            let node=plume_axis(at,a,length,t);
            let d=a+side*(1.15-0.5*t);
            let l=0.46*length*sin(PI*(0.12+0.8*t));
            let end=node+polar(d,1.0,0.22+0.25*either_way())*l;
            straight_hair(node,end,0.0028,colour,0.4,LEAF);
            for(var j=0u;j<6u;j++) {
                let s=0.3+0.13*f32(j);
                let root=mix(node,end,s);
                let tip=root+polar(d+select(-0.75,0.75,j%2u==1u),1.0,0.5*either_way())*(0.42*l*(1.15-s));
                tilted_hair(root,0.5*(root+tip),tip,0.0027,1.1*colour,1u,0.5,LEAF,rand());
            }
        }
    }
}

// Three times three leaflets with lobes, on branched stalks.
fn spray(at:vec3f,a:f32,size:f32) {
    for(var k=-1;k<=1;k++) {
        let e=a+1.05*f32(k);
        let node=at+polar(e,select(0.62,1.05,k==0),0.28)*size;
        straight_hair(at,node,0.0045,base(),0.3,BARK);
        for(var j=-1;j<=1;j++) {
            let side=f32(j);
            let foot=beyond(node,e+1.1*side,size*select(0.12,0.24,j==0),0.0);
            let colour=varied(base(),0.3);
            let tilt=1.45+0.45*either_way();
            fan(foot,e+0.95*side,size*select(0.72,0.92,j==0),colour,tilt,n::WEDGE);
        }
    }
}

// Stems -------------------------------------------------------------------------------------

struct Stem {i:f32, a:f32, q:f32, h:f32, reach:f32}
fn stem_at(s:Stem,t:f32) -> vec3f {
    let flop=select(1.0,1.0-0.42*s.q*t,form()==CHIVES);
    return polar(s.a+0.16*sin(5.0*t+s.i),s.reach*(0.19+0.81*power(t,1.56)),s.h*t*flop);
}

// The ball of papery, pointed flowers of chives.
fn chive_head(tip:vec3f) {
    let middle=tip+UP*0.03;
    ball(middle,UP,0.028,0.026,0.8*accent(),3u,7u,PETAL);
    for(var k=0u;k<76u;k++) {
        let y=1.0-1.7*(f32(k)+0.5)/76.0;
        let a=f32(k)*TURN;
        let colour=mix(accent(),WHITE,0.35*rand());
        let foot=acos(y);
        let bent=foot+0.25*either_way();
        upright(middle+polar(a,sqrt(1.0-y*y),y)*0.017,a,0.048,0.0115,colour,foot,bent,n::PAPERY);
    }
}

fn coriander(s:Stem,flowering:bool) {
    let white=mix(accent(),WHITE,0.6);
    let heart=mix(accent(),ink(0xe6b8cfu),0.25);
    let tip=stem_at(s,1.0);
    if flowering {
        umbel(tip,0.1,Umbel(8u,10u,0.12,0.27),white,heart);
        // Side branches end in smaller umbels just below the first.
        for(var j=0u;j<2u;j++) {
            let node=stem_at(s,0.62+0.16*f32(j));
            let end=beyond(node,s.a+2.0+2.6*f32(j),0.11,0.2-0.04*f32(j));
            straight_hair(node,end,0.006,base(),0.4,BARK);
            umbel(end,0.075,Umbel(7u,8u,0.14,0.27),white,heart);
        }
    }
    let size=number(n::WIDTH)*1.1*(0.85+0.3*rand());
    if !flowering {spray(tip,s.a,size);}
    for(var j=0u;j<2u;j++) {
        let root=stem_at(s,0.08+0.05*f32(j));
        let d=s.a+f32(j)*TURN;
        let end=beyond(root,d,0.15+0.05*rand(),0.2+0.09*f32(j));
        hair(root,0.5*(root+end)+UP*0.03,end,0.006,base(),2u,0.3,BARK);
        spray(end,d,size);
    }
    if flowering {
        for(var j=0u;j<3u;j++) {plume(stem_at(s,0.46+0.17*f32(j)),s.a+1.0+2.4*f32(j),0.16,base());}
    }
}

fn dill(s:Stem) {
    umbel(stem_at(s,1.0),0.15,Umbel(19u,9u,0.05,0.15),accent(),0.75*accent());
    for(var j=0u;j<5u;j++) {
        let colour=mix(base(),ink(0x7fa35cu),0.3*rand());
        plume(stem_at(s,0.12+0.165*f32(j)),s.a+f32(j)*TURN,0.29-0.03*f32(j),colour);
    }
}

fn parsley(s:Stem) {
    let size=number(n::WIDTH)*1.18*(0.85+0.3*rand());
    spray(stem_at(s,1.0),s.a,size);
    let node=stem_at(s,0.6);
    let d=s.a+1.9;
    let end=beyond(node,d,0.13,0.12);
    hair(node,0.5*(node+end),end,0.006,base(),2u,0.3,BARK);
    spray(end,d,0.85*size);
}

// The leaves of basil, mint, sage and thyme, in crossed pairs up to `top` of the stem.
fn leaf_pairs(s:Stem,top:f32,flowering:bool) {
    let f=form();
    var pairs=6u;
    if f==THYME {pairs=11u;} else if f==MINT {pairs=8u;}
    for(var j=0u;j<pairs;j++) {
        let k=f32(j)/f32(pairs-1u);
        let t=top*select(0.16+0.84*k,0.12+0.88*k,f==THYME);
        let grow=0.65*sin(PI*min(1.0,0.22+0.72*(t/top)))+0.38;
        let closed=j==pairs-1u && (f!=SAGE || flowering);
        for(var side=0u;side<2u;side++) {
            let d=s.a+PI*f32(side)+0.5*PI*f32(j)+0.2*either_way();
            let at=stem_at(s,t);
            let open=select(0.95,0.55,closed)+0.2*either_way();
            if f==THYME {
                upright(at,d,0.058,0.0145,mix(base(),ink(0x9aa585u),0.35),open,open+0.3,n::LEAF);
                continue;
            }
            // How long the leaf is, how wide for that, how long its stalk is, and how far it bends.
            var o=vec4f(0.21,0.165,0.34,0.65);
            if f==BASIL {o=vec4f(0.215,0.31,0.2,1.05);} else if f==MINT {o=vec4f(0.17,0.2,0.08,0.65);}
            let length=grow*o.x;
            let foot=at+polar(d,0.8,0.45)*(length*o.z);
            straight_hair(at,foot,0.0062,base(),0.2,BARK);
            var colour=base();
            if f==BASIL {colour=mix(colour,accent(),0.35*power(t/top,3.0));}
            upright(foot,d,length,length*o.y,colour,open,open+o.w,n::LEAF);
        }
    }
}

// Young leaves of basil beside the older ones.
fn axils(s:Stem) {
    for(var j=1u;j<5u;j++) {
        for(var side=0u;side<2u;side++) {
            let d=s.a+PI*f32(side)+0.5*PI*f32(j);
            let at=beyond(stem_at(s,0.16+0.168*f32(j)),d,0.02,0.03);
            for(var turn=-0.7;turn<1.0;turn+=1.4) {
                upright(at,d+turn,0.095,0.03,mix(base(),accent(),0.4),0.4,1.3,n::AXIL);
            }
        }
    }
}

// The flowers of sage, with two lips, in whorls around the stem.
fn sage_flowers(s:Stem) {
    for(var j=0u;j<7u;j++) {
        let at=stem_at(s,0.68+0.052*f32(j));
        let size=0.036*(1.0-0.07*f32(j));
        for(var k=0u;k<5u;k++) {
            let d=s.a+0.6*f32(j)+f32(k)*TAU/5.0;
            straight_hair(at,at+polar(d,0.7,0.75)*0.017,0.0105,mix(base(),accent(),0.35),-0.3,BARK);
            let mouth=beyond(at,d,0.014,0.011);
            upright(mouth,d,size,0.24*size,accent(),0.55,1.9,n::UPPER_LIP);
            upright(mouth,d,0.85*size,0.36*size,mix(accent(),WHITE,0.22),1.35,2.7,n::LOWER_LIP);
        }
    }
}

// The small flowers of mint and thyme, in rings around the stem.
fn whorls(s:Stem) {
    let thyme=form()==THYME;
    let count=select(13u,5u,thyme);
    for(var j=0u;j<count;j++) {
        let k=f32(j)/f32(count);
        let at=stem_at(s,select(0.78+0.225*power(k,0.9),0.86+0.035*f32(j),thyme));
        let ring=select(0.0135,0.015,thyme)*(1.0-0.72*power(k,1.5));
        if !thyme {ball(at,UP,0.85*ring,0.009,mix(base(),accent(),0.4),2u,5u,FRUIT);}
        for(var i=0u;i<6u;i++) {
            let out=polar(s.a+0.7*f32(j)+f32(i)*TAU/6.0,0.95,0.35);
            saucer(at+out*ring,out,select(0.0115,0.015,thyme)*(1.0-0.45*k),varied(accent(),0.5),
                Saucer(4u,0.75,0.35,f32(i),0.75*accent()));
        }
    }
}

fn herb_stem(s:Stem,i:u32) {
    let f=form();
    switch f {
        case CHIVES:{if i%9u==0u {chive_head(stem_at(s,1.0));}}
        case CORIANDER:{coriander(s,i%2u==0u);}
        case DILL:{dill(s);}
        case PARSLEY:{parsley(s);}
        case BASIL:{
            leaf_pairs(s,1.0,false);
            axils(s);
        }
        default:{
            // Every third stem has no flowers.
            let flowering=i%3u!=2u;
            var top=1.0;
            if flowering {top=select(select(0.76,0.86,f==THYME),0.62,f==SAGE);}
            leaf_pairs(s,top,flowering);
            if flowering {
                if f==SAGE {sage_flowers(s);} else {whorls(s);}
            } else if f==SAGE {
                for(var j=0u;j<6u;j++) {
                    let k=f32(j);
                    upright(stem_at(s,1.0),s.a+k*TURN,0.1-0.008*k,0.0165,mix(base(),WHITE,0.12),0.85-0.11*k,1.45-0.14*k,
                        n::TUFT);
                }
            }
        }
    }
}

fn grow_kitchen_herbs() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    let f=form();
    let count=count_at(n::COUNT);
    var reaches=array<f32,8>(0.46,0.52,0.42,0.26,0.46,0.56,0.46,0.92);
    var girths=array<f32,8>(0.0125,number(n::WIDTH),0.0075,0.0062,0.0095,0.0075,0.0095,0.006);

    for(var i=0u;i<count;i++) {
        let q=sqrt((f32(i)+0.1)/f32(count));
        var h=(1.0-q*select(0.34,0.5,f==THYME))*(0.79+0.36*rand());
        if f==CORIANDER && i%2u==1u {h*=0.5;}
        if f==SAGE && i%3u==2u {h*=0.62;}
        let s=Stem(f32(i),phase+f32(i)*TURN,q,h,q*reaches[f]);

        var colour=ink(0x8b663fu);
        if f!=THYME {colour=mix(varied(base(),0.28),ink(0x8a5a55u),select(0.0,0.35,f==MINT));}
        new_limb(stem_at(s,0.0),stem_at(s,1.0));
        begin_tube(12u,select(4u,6u,f==CHIVES),colour,BARK);
        for(var j=0u;j<=12u;j++) {
            let t=f32(j)/12.0;
            let taper=select(0.62*t,0.995*power(t,7.0),f==CHIVES);
            mark(j,stem_at(s,t),stem_at(s,min(1.0,t+REACH))-stem_at(s,max(0.0,t-REACH)),girths[f]*(1.0-taper));
        }
        herb_stem(s,i);
    }
    end_layout();
}
