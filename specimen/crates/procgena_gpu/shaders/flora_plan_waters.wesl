// Places water lilies, reeds, floating plants and seaweed. After ProcThreeTree 2.31.0,
// nature/{pond,water,sheets}.js. See flora/LICENSE-TreeGen.
import package::surface::{PI, UP};
import package::flora_plan_data::{number, rand, around};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, stem, ball, hair, stamens, stamens_within,
    next_hoop, on_hoop, BARK, LEAF, PETAL, FRUIT};
import package::flora_plan_growth::{base, accent, beyond, begin_tube, mark, REACH, begin_net, knot, begin_strand,
    tilted_hair, bulb, saucer, Saucer, shaped, shaped_as, upright, Turn, receptacle, petals_marked, Ring};
import package::flora_plan_looks::{CAPSULE, FLOAT};
import package::flora_plan_values::waters as n;

// Forms, in the order of plan-waters.mjs.
const LILY=0u;
const LOTUS=1u;
const NOUCHALI=2u;
const WHITE_LOTUS=3u;
const DUCKWEED=4u;
const HYACINTH=5u;
const HORNWORT=6u;
const CATTAIL=7u;
const BULRUSH=8u;
const VICTORIA=9u;
const SAGITTARIA=10u;
const HYDROCLEYS=11u;
const THALIA=12u;
const WATER_LETTUCE=13u;
const EELGRASS=14u;
const LETTUCE=15u;
const WRACK=16u;

const WHITE=vec3f(1.0);
fn gold() -> vec3f {return ink(0xf4bd2cu);}

// A straight tube whose radius changes evenly from `r` to `s`.
fn rod(a:vec3f,b:vec3f,r:f32,s:f32,colour:vec3f,rows:u32,cols:u32) {
    begin_tube(rows,cols,colour,BARK);
    for(var j=0u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        mark(j,mix(a,b,t),b-a,mix(r,s,t));
    }
}
// A stalk that rises by `rise` and leans outwards along `a` by `lean`, with the power `bend` of its
// length.
struct Reed {foot:vec3f, a:f32, rise:f32, lean:f32, bend:f32}
fn reed_at(o:Reed,t:f32) -> vec3f {return beyond(o.foot,o.a,o.lean*power(t,o.bend),o.rise*t);}
fn draw_reed(o:Reed,r:f32,s:f32,colour:vec3f,rows:u32,cols:u32,material:u32) {
    new_limb(o.foot,reed_at(o,1.0));
    begin_tube(rows,cols,colour,material);
    for(var j=0u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        mark(j,reed_at(o,t),reed_at(o,min(1.0,t+REACH))-reed_at(o,max(0.0,t-REACH)),mix(r,s,t));
    }
}
// Green sepals around a flower, whose petals start with the angles of `outer`.
fn sepals(at:vec3f,axis:vec3f,r:f32,colour:vec3f,phase:f32,count:u32,width:f32,outer:Ring) {
    for(var i=0u;i<count;i++) {
        shaped(at,around(axis,phase+(f32(i)+0.5)*TAU/f32(count)),axis,0.8*r,width*r,colour,outer.foot+0.12,outer.tip+0.15,
            n::SEPAL);
    }
}

// Water lilies ------------------------------------------------------------------------------

fn lily_flower(at:vec3f,r:f32,phase:f32) {
    let f=count_at(n::FORM);
    let star=f==NOUCHALI;
    let cup=f==LOTUS;
    let c=accent();
    var fade=mix(c,WHITE,select(0.7,0.4,star));
    if cup {fade=mix(c,ink(0xfff6eau),0.62);}
    receptacle(at,UP,r,0.1,base());
    var rings=array<Ring,3>(Ring(8u,1.08,1.45,1.0,0.23,0u),Ring(8u,0.8,1.08,0.95,0.22,1u),Ring(8u,0.55,0.72,0.8,0.17,2u));
    if star {
        rings=array<Ring,3>(Ring(8u,0.95,1.3,1.0,0.13,0u),Ring(8u,0.7,0.95,0.98,0.13,1u),Ring(7u,0.46,0.62,0.88,0.11,2u));
    }
    if cup {
        rings=array<Ring,3>(Ring(6u,1.25,1.5,0.96,0.3,0u),Ring(5u,1.02,1.02,1.0,0.33,1u),Ring(5u,0.86,0.5,0.86,0.3,2u));
    } else {
        sepals(at,UP,r,base(),phase,4u,select(0.17,0.12,star),rings[0]);
    }
    for(var i=0u;i<3u;i++) {petals_marked(at,UP,r,select(fade,c,cup || star),phase,rings[i],n::PETAL,0.97*fade);}

    if cup {
        // The flat-topped seed cone stands in the ring of stamens.
        begin_tube(6u,12u,ink(0xd6c447u),LEAF);
        for(var j=0u;j<=6u;j++) {
            let t=f32(j)/6.0;
            var w=0.07+0.15*t;
            if t>0.84 {w=1.3*(1.0-t)+0.004;}
            mark(j,at+UP*(0.3*r*min(1.0,1.2*t)),select(UP,vec3f(0.0),t>0.84),r*w);
        }
        for(var k=0u;k<9u;k++) {
            ball(at+polar(f32(k)*TURN,0.052*r*sqrt(f32(k)),0.302*r),UP,0.015*r,0.012*r,ink(0x7d8a35u),2u,4u,FRUIT);
        }
    }
    let anther=select(ink(0xf8cf4au),mix(gold(),c,0.35),star);
    stamens_within(at+UP*(0.02*r),UP,select(46u,58u,cup),r*select(0.44,0.36,cup),r*select(0.5,0.32,cup),gold(),anther,
        0.026*r,select(0.12,0.24,cup),select(0.92,1.05,cup));
}

// A round leaf with veins that meet above the stalk. Floating ones have a notch that runs in to the
// same point, and the others are like bowls.
fn pad(middle:vec3f,a:f32,r:f32,colour:vec3f,floating:bool,toothed:bool) {
    begin_net(16u,72u,LEAF,!floating);
    for(var j=0u;j<=16u;j++) {
        let t=f32(j)/16.0;
        for(var i=0u;i<select(72u,73u,floating);i++) {
            let u=f32(i)/72.0;
            var angle=TAU*u+a;
            var lip=1.0;
            if floating {
                angle=(TAU-0.3)*u+a+0.15;
                let gap=max(0.0,1.0-9.0*min(u,1.0-u));
                lip=1.0-0.1*gap*gap;
            }
            let teeth=select(0.0,0.028*sin(24.0*angle)*power(t,8.0),toothed);
            var y=0.016*t*t*(1.0+sin(3.0*angle))+0.012*t*sin(7.0*angle);
            if !floating {y=0.27*power(t,1.6)+(0.035*sin(5.0*angle)+0.02*sin(11.0*angle))*t*t;}
            let veins=power(abs(cos(11.0*(angle-a))),14.0)*(1.0-0.6*t);
            knot(beyond(middle,angle,r*(0.006+0.994*t)*lip*(1.0+0.018*sin(5.0*angle)+teeth),r*y),
                colour*(0.92+0.13*t+0.13*veins));
        }
    }
}
fn bowed(a:vec3f,b:vec3f,angle:f32,t:f32) -> vec3f {return mix(a,b,t)-polar(angle,0.03*sin(PI*t),0.0);}
fn water_lilies(phase:f32,f:u32) {
    let w=number(n::WIDTH);
    let star=f==NOUCHALI;
    let white=f==WHITE_LOTUS;
    let floating=f!=LOTUS;
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=f32(i)*TURN+phase;
        let r=w*(0.78+0.29*rand());
        var middle=vec3f(0.0);
        if floating {middle=polar(a,sqrt(f32(i)+0.55)*w*select(1.34,1.17,star || white),0.012+0.012*rand());}
        else {middle=polar(a,sqrt(f32(i))*w*1.34,0.29+0.43*rand());}
        let c=varied(base(),0.28);
        let foot=polar(a,sqrt(f32(i))*w*0.9,0.0);
        new_limb(select(foot,middle,floating),middle);
        if !floating {
            begin_tube(6u,6u,base(),BARK);
            for(var j=0u;j<=6u;j++) {
                let t=f32(j)/6.0;
                mark(j,bowed(foot,middle,a,t),bowed(foot,middle,a,min(1.0,t+REACH))-bowed(foot,middle,a,max(0.0,t-REACH)),
                    0.0085-0.003*t);
            }
        }
        pad(middle,a,r,c,floating,white);
    }

    let r=0.72*w;
    if floating {
        var at=UP*0.05;
        if star {at=polar(phase,0.03,0.3);}
        new_limb(vec3f(0.0),at);
        if star {rod(vec3f(0.0),at,0.05*w,0.03*w,mix(base(),ink(0x7a5a3cu),0.35),5u,7u);}
        lily_flower(at,r*select(select(1.02,1.2,white),1.05,star),phase);
        return;
    }
    let a=phase+0.7;
    let at=polar(a,0.03,0.8);
    new_limb(polar(a,0.03,0.0),at);
    begin_tube(6u,7u,base(),BARK);
    for(var j=0u;j<=6u;j++) {
        let t=f32(j)/6.0;
        let ahead=min(1.0,t+REACH);
        let behind=max(0.0,t-REACH);
        mark(j,polar(a,0.03+0.03*sin(PI*t),0.8*t),polar(a,0.03*(sin(PI*ahead)-sin(PI*behind)),0.8*(ahead-behind)),
            0.012-0.003*t);
    }
    lily_flower(at,1.02*r,phase);

    // One closed bud waits on a lower stalk.
    let foot=polar(phase+3.4,0.06,0.0);
    let bud=polar(phase+3.4,0.15,0.62);
    new_limb(foot,bud);
    stem(foot,bud,0.009,0.007,base(),7u);
    for(var k=0u;k<6u;k++) {
        let inner=k>2u;
        upright(bud,phase+f32(k)*TAU/3.0+select(0.0,1.0,inner),0.155,0.062,mix(accent(),base(),select(0.0,0.4,inner)),
            0.62,-0.55,n::BUD);
    }
}

// Flat ribbed pads with a low upturned rim, and one large flower.
fn royal_lily(phase:f32) {
    let wall=ink(0x8d5a43u);
    let green=ink(0xa9b45cu);
    let span=2.6*number(n::WIDTH);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TAU/f32(count);
        let r=span*(0.76+0.24*rand());
        let reach=span*(1.76+0.25*rand());
        let middle=polar(a,reach,0.012*rand());
        let c=varied(base(),0.28);
        new_limb(middle,middle);
        begin_net(24u,72u,LEAF,true);
        for(var j=0u;j<=24u;j++) {
            let t=f32(j)/24.0;
            let edge=saturate(7.0*(t-6.0/7.0));
            let level=saturate(7.0*t/6.0);
            for(var k=0u;k<72u;k++) {
                let q=TAU*f32(k)/72.0;
                let notch=1.0-0.035*power(cos(q),60.0);
                // Thirteen main veins fork towards the rim in a paler green net.
                let vein=power(abs(cos(6.5*q)),24.0)*(1.0-0.5*level)+0.4*power(abs(cos(13.0*q+0.5)),24.0)*level;
                knot(beyond(middle,q+a,r*(0.004+0.996*level+0.012*edge)*notch,r*(0.012*level*level+0.095*edge)+0.02),
                    mix(mix(c,green,0.45*vein),wall,0.7*edge)*(0.94+0.1*level));
            }
        }
    }

    let at=UP*0.06;
    new_limb(vec3f(0.0),at);
    stem(vec3f(0.0),at,0.05,0.045,base(),7u);
    let calyx=ink(0x7c5145u);
    receptacle(at,UP,0.86,0.08,calyx);
    var rings=array<Ring,4>(Ring(12u,1.25,1.55,1.0,0.17,0u),Ring(12u,0.86,1.2,0.98,0.16,1u),
        Ring(10u,0.5,0.75,0.92,0.15,2u),Ring(8u,0.24,0.26,0.8,0.13,3u));
    sepals(at,UP,0.86,calyx,phase,4u,0.2,rings[0]);
    for(var i=0u;i<4u;i++) {petals_marked(at,UP,0.86,accent(),phase,rings[i],n::PETAL,vec3f(0.0));}
    stamens(at,UP,40u,0.3,0.36,ink(0xe8b04fu),ink(0xc4577au),0.022,0.2);
}

// Small and floating plants -----------------------------------------------------------------

fn duckweed(phase:f32) {
    // Two to four fronds bud from one another. The clusters drift together.
    let w=number(n::WIDTH);
    for(var i=0u;i<count_at(n::COUNT);i++) {
        var spot=polar(f32(i)*TURN+phase,sqrt(f32(i)+1.5*rand())*w*1.32,0.0);
        spot.x+=0.22*either_way();
        spot.z+=0.22*either_way();
        let fronds=2u+u32(floor(2.6*rand()));
        let facing=TAU*rand();
        new_limb(spot,spot);
        for(var k=0u;k<fronds;k++) {
            let d=facing+f32(k)*TAU/f32(max(3u,fronds))+0.3*either_way();
            let r=w*(0.98-0.13*f32(k))*(0.9+0.2*rand());
            let at=beyond(spot,d,0.86*r,0.0);
            let c=mix(base(),accent(),0.12+0.5*rand());
            let level=0.04*rand();
            begin_net(2u,12u,LEAF,true);
            for(var j=0u;j<=2u;j++) {
                let t=0.5*f32(j);
                for(var u=0u;u<12u;u++) {
                    let q=TAU*f32(u)/12.0;
                    let pos=at+polar(d,r*t*cos(q),0.0)+polar(d+0.5*PI,r*t*(0.7+0.07*cos(q))*sin(q),0.0);
                    knot(vec3f(pos.x,level+0.16*w*(1.0-t*t),pos.z),c*(1.04-0.16*t));
                }
            }
        }
    }
}

fn float_at(a:f32,reach:f32,rise:f32,t:f32) -> vec3f {return polar(a,0.05+reach*power(t,0.8),0.02+rise*power(t,1.2));}
fn hyacinth(phase:f32) {
    let pale=mix(base(),ink(0xa9bf5du),0.45);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let q=(f32(i)+0.5)/f32(count);
        let a=phase+f32(i)*TURN;
        let reach=0.16+0.27*q;
        let rise=0.5-0.26*q+0.05*either_way();
        let end=float_at(a,reach,rise,1.0);
        new_limb(vec3f(0.0),end);
        // The stalk swells into a smooth float just above the water.
        begin_net(12u,9u,LEAF,true);
        for(var j=0u;j<=12u;j++) {
            let t=f32(j)/12.0;
            next_hoop(j,float_at(a,reach,rise,t),
                float_at(a,reach,rise,min(1.0,t+REACH))-float_at(a,reach,rise,max(0.0,t-REACH)));
            let far=(t-0.27)/0.29;
            let r=0.015+(0.045+0.022*q)*power(1.0-far*far,0.75);
            let c=mix(pale,base(),saturate(1.6*t-0.5))*(0.86+0.18*t);
            for(var k=0u;k<9u;k++) {knot(on_hoop(TAU*f32(k)/9.0,r),c);}
        }
        upright(end,a+0.35*either_way(),0.25,0.158,base(),0.5+0.7*q,0.75+0.7*q,n::LEAF);
    }

    let lilac=mix(accent(),WHITE,0.22);
    let violet=ink(0x6347bdu);
    for(var s=0u;s<2u;s++) {
        let a=phase+2.2+2.6*f32(s);
        let foot=polar(a,0.03,0.0);
        let tip=polar(a,select(0.08,0.2,s>0u),select(0.93,0.72,s>0u));
        new_limb(foot,tip);
        rod(foot,tip,0.018,0.01,base(),7u,7u);
        let flowers=select(13u,8u,s>0u);
        for(var k=0u;k<flowers;k++) {
            let t=f32(k)/f32(flowers);
            let d=a+f32(k)*TURN;
            let at=beyond(mix(foot,tip,1.0-0.36*t),d,0.026,0.0);
            let axis=normalize(polar(d,0.86,0.5));
            let r=0.115*(0.72+0.35*sin(PI*min(1.0,t+0.2)));
            let across=polar(d+0.5*PI,1.0,0.0);
            let high=cross(across,axis);
            // Six lobes open flat. The upper one carries the yellow eye.
            for(var j=0u;j<6u;j++) {
                let q=f32(j)*TAU/6.0;
                let first=j==0u;
                shaped_as(at,high*cos(q)+across*sin(q),axis,r,r*select(0.29,0.38,first),lilac,0.6,1.5,
                    select(n::PETAL,n::EYE,first),Turn(0.0,0.0,violet));
            }
        }
    }
}

fn weed_at(foot:vec3f,a:f32,phase:f32,i:f32,l:f32,t:f32) -> vec3f {
    return beyond(foot,a,0.24*t*t,l*t)+polar(phase,0.05*sin(6.0*t+i)*t,0.0);
}
fn hornwort(phase:f32) {
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let l=0.62+0.38*rand();
        let foot=polar(a,0.26*sqrt(f32(i)/f32(count)),0.0);
        let k=f32(i);
        new_limb(foot,weed_at(foot,a,phase,k,l,1.0));
        begin_tube(14u,5u,mix(base(),ink(0x8a7a4au),0.3),BARK);
        for(var j=0u;j<=14u;j++) {
            let t=f32(j)/14.0;
            mark(j,weed_at(foot,a,phase,k,l,t),
                weed_at(foot,a,phase,k,l,min(1.0,t+REACH))-weed_at(foot,a,phase,k,l,max(0.0,t-REACH)),0.0052*(1.0-0.6*t));
        }
        // Whorls of stiff forked threads crowd together towards the growing tip.
        for(var j=0u;j<32u;j++) {
            let t=1.0-power(1.0-f32(j+1u)/32.0,1.28);
            let at=weed_at(foot,a,phase,k,l,t);
            let size=0.088*(0.8+0.3*sin(PI*t))*(1.0-0.62*power(t,8.0))*(0.68+0.3*l);
            let tint=mix(base(),accent(),0.15+0.7*t*t);
            for(var w=0u;w<9u;w++) {
                let d=a+0.35*f32(j)+f32(w)*TAU/9.0+0.1*either_way();
                let lift=0.35+1.1*power(t,6.0)+0.12*either_way();
                let fork=at+polar(d,0.52,0.364*lift)*size;
                tilted_hair(at,0.5*(at+fork),fork,0.0042,tint,1u,0.3,BARK,0.8);
                for(var s=-1.0;s<=1.0;s+=2.0) {
                    let end=fork+polar(d+0.36*s,0.55,0.55*lift)*size;
                    tilted_hair(fork,0.5*(fork+end),end,0.0036,1.08*tint,1u,0.7,BARK,0.8);
                }
            }
        }
    }
}

// Reeds and other plants of the edge --------------------------------------------------------

fn cattail(phase:f32) {
    let w=number(n::WIDTH);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let l=0.7+0.3*rand();
        let foot=polar(a,0.2*sqrt(f32(i)/f32(count)),0.0);
        let o=Reed(foot,a,l,0.06,2.0);
        draw_reed(o,0.72*w,0.3*w,base(),9u,6u,BARK);

        // A velvety brown cylinder, with the thin spike of male flowers above.
        let first=0.76+0.03*either_way();
        begin_net(10u,16u,PETAL,true);
        for(var j=0u;j<=10u;j++) {
            let t=0.1*f32(j);
            next_hoop(j,reed_at(o,first+0.13*t),
                reed_at(o,first+0.13*min(1.0,t+REACH))-reed_at(o,first+0.13*max(0.0,t-REACH)));
            let r=0.0145*power(min(1.0,5.0*sin(PI*(0.03+0.94*t))),0.6);
            for(var k=0u;k<16u;k++) {knot(on_hoop(TAU*f32(k)/16.0,r),accent()*(0.94+0.12*t));}
        }
        begin_tube(4u,6u,ink(0xb59a5du),PETAL);
        for(var j=0u;j<=4u;j++) {
            let t=0.25*f32(j);
            mark(j,reed_at(o,first+0.13+0.11*t),
                reed_at(o,first+0.13+0.11*min(1.0,t+REACH))-reed_at(o,first+0.13+0.11*max(0.0,t-REACH)),0.0056*(1.0-0.8*t*t*t));
        }
        for(var j=0u;j<5u;j++) {
            let long=0.72+0.3*rand();
            let start=0.06+0.07*rand();
            let end=0.18+0.4*rand()+select(0.0,0.5,j==4u);
            shaped_as(foot,polar(a+f32(j)*TURN,1.0,0.0),UP,long,0.0135,base(),start,end,n::LEAF,
                Turn(1.6*either_way(),0.0,vec3f(0.0)));
        }
    }
}

fn bulrush(phase:f32) {
    let w=number(n::WIDTH);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let l=0.7+0.3*rand();
        let o=Reed(polar(a,0.17*sqrt(f32(i)/f32(count)),0.0),a,l,0.17,2.0);
        draw_reed(o,0.72*w,0.3*w,base(),7u,6u,BARK);
        // Small spikelets on uneven rays sit just below the tip.
        let node=reed_at(o,0.94);
        for(var k=0u;k<7u;k++) {
            let d=a+f32(k)*TURN;
            var reach=0.012;
            if k>=3u {reach=0.022+0.034*rand();}
            let end=beyond(node,d,reach,0.012+0.75*reach-select(0.0,0.03,k>4u));
            if k>2u {hair(node,0.5*(node+end)+UP*0.012,end,0.0026,base(),2u,0.2,BARK);}
            bulb(end,normalize(polar(d,0.8,select(1.0,0.1,k>4u))),0.0062,0.0145,varied(accent(),0.5),3u,5u,FRUIT,CAPSULE,
                vec3f(0.0));
        }
    }
}

fn duck_potato(phase:f32) {
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let q=(f32(i)+0.5)/f32(count);
        let h=0.5+0.2*rand()-0.18*q;
        let o=Reed(polar(a,0.08*sqrt(q),0.0),a,h,0.1+0.27*q,1.7);
        draw_reed(o,0.014,0.007,base(),7u,6u,LEAF);
        // Two long pointed lobes run back past the stalk of the arrowhead.
        upright(reed_at(o,1.0),a+0.3*either_way(),0.27,0.082,base(),0.45+0.6*q,0.85+0.7*q,n::LEAF);
    }
    for(var s=0u;s<3u;s++) {
        let a=phase+1.1+2.1*f32(s);
        let o=Reed(polar(a,0.03,0.0),a,0.93-0.13*f32(s),0.06+0.07*f32(s),2.0);
        draw_reed(o,0.012,0.006,base(),7u,6u,BARK);
        for(var k=0u;k<9u;k++) {
            let tier=f32(k/3u);
            let d=a+f32(k)*TAU/3.0+0.6*tier;
            let node=reed_at(o,1.0-0.09*tier);
            let axis=normalize(polar(d,0.8,0.62));
            let end=beyond(node,d,0.052+0.012*tier,0.042);
            stem(node,end,0.0034,0.003,base(),4u);
            receptacle(end,axis,0.058,0.2,base());
            petals_marked(end,axis,0.058,accent(),phase,Ring(3u,0.75,1.5,1.0,0.56,0u),n::PETAL,ink(0x7a1f3cu));
            stamens(end,axis,14u,0.018,0.02,gold(),gold(),0.0022,0.2);
        }
    }
}

fn runner_at(d:f32,at:vec3f,t:f32) -> vec3f {return polar(d-0.25*(1.0-t),length(at)*t,0.005+(at.y-0.005)*t);}
fn water_poppy(phase:f32) {
    let count=2u*count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let d=phase+f32(i)*TURN;
        let reach=0.14+0.34*sqrt(f32(i)/f32(count))*(1.7+0.25*either_way());
        let at=polar(d,reach,0.006+0.012*rand());
        let heading=d+0.9*either_way();
        let size=0.115+0.045*rand();
        let c=varied(mix(base(),ink(0x83ae35u),0.2+0.3*rand()),0.28);
        new_limb(vec3f(0.0),at);
        begin_tube(4u,4u,base(),BARK);
        for(var j=0u;j<=4u;j++) {
            let t=0.25*f32(j);
            mark(j,runner_at(d,at,t),runner_at(d,at,min(1.0,t+REACH))-runner_at(d,at,max(0.0,t-REACH)),0.0028);
        }
        begin_net(10u,44u,LEAF,true);
        for(var j=0u;j<=10u;j++) {
            let t=0.1*f32(j);
            for(var k=0u;k<44u;k++) {
                let a=TAU*f32(k)/44.0;
                let r=size*t*(1.0-0.28*power(-cos(a),9.0));
                knot(at+polar(heading,1.12*r*cos(a),size*(0.07*t*(1.0-t)+0.018*t*sin(3.0*a+f32(i))))
                    +polar(heading+0.5*PI,0.94*r*sin(a),0.0),c*(0.88+0.2*t+0.05*power(cos(7.0*a),6.0)));
            }
        }
        if i%5u!=0u {continue;}

        let top=beyond(at,d+1.2,0.07,0.19+0.05*rand());
        new_limb(at,top);
        begin_tube(4u,5u,base(),BARK);
        for(var j=0u;j<=4u;j++) {
            let t=0.25*f32(j);
            let ahead=min(1.0,t+REACH);
            let behind=max(0.0,t-REACH);
            mark(j,mix(at,top,t)+polar(d,0.02*sin(PI*t),0.0),
                (top-at)*(ahead-behind)+polar(d,0.02*(sin(PI*ahead)-sin(PI*behind)),0.0),0.0068);
        }
        let axis=normalize(polar(d+1.2,0.28,1.0));
        let ring=Ring(3u,0.8,1.35,1.0,0.62,0u);
        receptacle(top,axis,0.155,0.09,base());
        sepals(top,axis,0.155,base(),phase,3u,0.18,ring);
        petals_marked(top,axis,0.155,accent(),phase,ring,n::PETAL,ink(0xf2b92au));
        stamens(top,axis,26u,0.036,0.048,ink(0x74304au),ink(0x5b2338u),0.0034,0.2);
    }
}

fn spray_at(foot:vec3f,d:f32,reach:f32,drop:f32,t:f32) -> vec3f {
    return beyond(foot,d,reach*sin(1.45*min(1.0,1.25*t)),0.06*sin(0.8*PI*t)-drop*t*t);
}
fn alligator_flag(phase:f32) {
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let q=(f32(i)+0.5)/f32(count);
        let h=0.34+0.2*rand()-0.08*q;
        let o=Reed(polar(a,0.09*sqrt(q),0.0),a,h,0.05+0.14*q,2.0);
        draw_reed(o,0.0095,0.0055,base(),6u,6u,LEAF);
        let facing=a+0.25*either_way();
        upright(reed_at(o,1.0),facing,0.3+0.05*rand(),0.072,base(),0.12+0.5*q,0.42+0.7*q,n::LEAF);
    }
    let bract=mix(accent(),ink(0xd9c8d8u),0.4);
    let violet=mix(accent(),ink(0x6a35a5u),0.5);
    for(var s=0u;s<3u;s++) {
        let a=phase+0.6+2.2*f32(s);
        let o=Reed(polar(a,0.03,0.0),a,0.93-0.08*f32(s),0.07*(f32(s)+0.4),2.0);
        draw_reed(o,0.0066,0.0036,base(),8u,5u,BARK);
        for(var k=0u;k<9u;k++) {
            let d=a+f32(k)*TURN;
            let foot=reed_at(o,1.0-0.021*f32(k));
            let reach=0.1+0.05*rand();
            let drop=0.12+0.08*rand();
            begin_strand(6u,0.0035,base(),0.4,BARK,foot,spray_at(foot,d,reach,drop,1.0),0.0);
            for(var j=0u;j<=6u;j++) {mark(j,spray_at(foot,d,reach,drop,f32(j)/6.0),UP,0.0);}
            // Each angle of the stalk holds a pair of bracts.
            for(var j=0u;j<7u;j++) {
                let at=spray_at(foot,d,reach,drop,0.36+0.64*f32(j)/6.0);
                let side=d+select(-1.1,1.1,j%2u==1u);
                for(var w=0.35;w>-0.5;w-=0.7) {upright(at,side+w,0.024,0.0066,bract,1.5,2.2,n::PETAL);}
                if j%2u==0u {
                    saucer(beyond(at,side,0.012,-0.004),normalize(polar(side,1.0,0.1)),0.0125,violet,
                        Saucer(4u,0.7,0.45,0.0,ink(0xf0e2ffu)));
                }
            }
        }
    }
}

// Leaves and seaweed of thin sheets ---------------------------------------------------------

// Spoon-shaped leaves, pleated from the foot to a scalloped rim.
fn water_lettuce(phase:f32) {
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let rank=f32(i)/f32(count);
        let a=phase+f32(i)*TURN;
        let length=(1.0-0.59*rank)*(0.92+0.15*rand());
        let tilt=0.13+1.32*rank+0.06*either_way();
        let axis=polar(a,cos(tilt),sin(tilt));
        let normal=polar(a,-sin(tilt),cos(tilt));
        let side=polar(a+0.5*PI,1.0,0.0);
        let tint=varied(mix(base(),accent(),0.17+0.38*rank),0.28);
        new_limb(vec3f(0.0),axis*length);
        begin_net(28u,36u,LEAF,false);
        for(var j=0u;j<=28u;j++) {
            let t=f32(j)/28.0;
            let wide=number(n::WIDTH)*(1.64-0.8*rank)*power(t,0.73)*(1.15-0.32*power(t,5.0));
            for(var k=0u;k<=36u;k++) {
                let x=f32(k)/18.0-1.0;
                let rib=cos(6.0*PI*x);
                knot(axis*(length*t*(1.0-(0.185*x*x+0.012*rib)*t*t*t))+side*(wide*x)
                    +normal*(wide*(0.45*x*x-0.38*t*t+0.055*rib)),tint*(0.52+0.64*t+0.12*rib));
            }
        }
    }
}

// One row of a ribbon with four squares across, which was begun as a net. `turn` twists it around
// its length.
struct Ribbon {side:vec3f, over:vec3f, power:f32, fold:f32, ripple:f32}
fn ribbon_row(o:Ribbon,middle:vec3f,t:f32,width:f32,turn:f32,tint:vec3f) {
    let w=width*(0.012+power(sin(PI*t),o.power));
    for(var i=0u;i<=4u;i++) {
        let x=0.5*f32(i)-1.0;
        let edge=abs(x);
        let lift=o.fold*x*x+x*sin(turn)+o.ripple*sin(17.0*t+5.0*x)*edge;
        knot(middle+o.side*(x*w*cos(turn))+o.over*(w*lift),
            tint*((0.59+0.54*sqrt(t))*(1.0-0.095*edge+0.05*cos(7.0*x+6.0*t))));
    }
}
fn eelgrass(phase:f32) {
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let l=0.66+0.34*rand();
        let foot=polar(a,0.31*sqrt(f32(i)/f32(count)),0.0);
        let twist=2.74*either_way();
        let tint=varied(base(),0.2);
        new_limb(foot,beyond(foot,a,0.21,l));
        let o=Ribbon(polar(a+0.5*PI,1.0,0.0),UP,0.32,0.26,0.1);
        begin_net(24u,4u,LEAF,false);
        for(var j=0u;j<=24u;j++) {
            let t=f32(j)/24.0;
            let middle=beyond(foot,a,0.21*t*t,l*t)+polar(phase,0.063*sin(7.0*t+f32(i))*t,0.0);
            ribbon_row(o,middle,t,number(n::WIDTH),twist*t,tint);
        }
    }
}

// Thin sheets that fan out from a narrow foot. Their folds grow towards a rounded margin.
fn sea_lettuce(phase:f32) {
    let count=u32(floor(1.7*f32(count_at(n::COUNT))+0.5));
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        rand();
        let k=sqrt(f32(i)/f32(count));
        let tint=varied(mix(base(),accent(),0.6*rand()),0.28);
        let root=polar(a,0.16*k,0.0);
        let facing=a+0.5*either_way();
        let size=number(n::WIDTH)*(1.8+1.2*rand())*(0.85+0.25*k);
        let spread=0.8+0.5*rand();
        let rise=1.5-1.2*k+0.25*either_way();
        let curl=0.3+0.5*rand();
        let waves=f32(2u+i%2u);
        let seed=2.3*f32(i)+phase;
        let side=polar(facing+0.5*PI,1.0,0.0);
        new_limb(root,root+polar(facing,cos(rise),sin(rise))*size);
        begin_net(16u,38u,LEAF,false);
        for(var j=0u;j<=16u;j++) {
            let t=power(f32(j)/16.0,0.85);
            let lift=rise-curl*t*t;
            let out=polar(facing,cos(lift),sin(lift));
            let normal=polar(facing,-sin(lift),cos(lift));
            for(var c=0u;c<=38u;c++) {
                let x=f32(c)/19.0-1.0;
                let angle=x*spread;
                let lobe=0.06*sin(5.0*x+seed)+0.035*sin(11.0*x-seed);
                let r=size*t*(0.78+0.22*cos(1.45*x)+lobe*t);
                let wave=sin(waves*PI*x+seed+1.2*t)*power(t,1.7)
                    +0.42*sin((2.0*waves+1.0)*PI*x-1.7*seed)*power(t,4.0)+0.35*sin(4.0*t+seed)*t;
                knot(root+side*(sin(angle)*r)+out*(cos(angle)*r+0.02*size)+normal*(0.15*size*wave),
                    mix(tint,accent(),0.55*t*t)*(0.5+0.72*t+0.08*wave));
            }
        }
    }
}

// Bladderwrack: one strap that forks again and again, with a raised midrib and pairs of air
// bladders. The two arms of a fork start on the two halves of the edge that they grow from.
struct Arm {
    foot:vec3f, dir:vec3f, face:vec3f, end:vec3f, long:f32, twist:f32,
    // Half the width at the foot and further on, and how often the arm still forks.
    start:f32, w:f32, depth:u32, forks:u32,
}
struct Trihedron {along:vec3f, across:vec3f, normal:vec3f}
fn arm_at(o:Arm,t:f32) -> vec3f {
    return o.foot+(o.dir*(t-0.5*t*t)+o.end*(0.5*t*t)+o.face*(0.09*sin(PI*t)*t))*o.long;
}
fn arm_frame(o:Arm,t:f32) -> Trihedron {
    var along=o.dir;
    if t>0.0 {along=normalize(arm_at(o,min(1.0,t+0.01))-arm_at(o,max(0.0,t-0.01)));}
    let across=normalize(cross(along,o.face));
    let normal=cross(across,along);
    let q=o.twist*t*t;
    return Trihedron(along,across*cos(q)+normal*sin(q),normal*cos(q)-across*sin(q));
}
fn has_bladders(o:Arm) -> bool {return o.depth>0u && o.depth<3u;}
fn arm_width(o:Arm,t:f32) -> f32 {
    let k=min(1.0,2.6*t);
    let body=mix(o.start,o.w,k*k*(3.0-2.0*k));
    if o.depth==0u {return body*(1.0+0.3*sin(PI*min(1.0,1.2*t))*t)*sqrt(max(0.0004,1.0-power(t,9.0)));}
    let far=6.0*(t-0.62);
    return body*(1.0+0.45*t*t*t*t+select(0.0,0.24*exp(-far*far),has_bladders(o)));
}
// The colour follows the distance from the foot of the plant, and never jumps at a fork.
fn wrack_age(o:Arm,t:f32) -> f32 {return 0.25*(f32(3u-o.depth)+t);}
fn wrack_tone(o:Arm,t:f32,tint:vec3f) -> vec3f {return mix(tint,accent(),0.12+0.62*power(wrack_age(o,t),1.5));}
fn draw_arm(foot:vec3f,dir:vec3f,face:vec3f,lean:f32,long:f32,start:f32,w:f32,depth:u32,tint:vec3f) -> Arm {
    let side=normalize(cross(dir,face));
    let o=Arm(foot,dir,face,normalize(dir+side*lean),long,0.35*either_way(),start,w,depth,0u);
    let last=depth==0u;
    begin_net(10u,8u,LEAF,false);
    for(var j=0u;j<=10u;j++) {
        var t=0.1*f32(j);
        if last {t=1.0-power(1.0-t,1.6);}
        let q=arm_frame(o,t);
        let middle=arm_at(o,t);
        let half=arm_width(o,t);
        let free=select(min(1.0,min(4.0*t,4.0*(1.0-t))),min(1.0,3.0*t),last);
        for(var i=0u;i<=8u;i++) {
            let x=0.25*f32(i)-1.0;
            let ridge=1.0-x*x;
            let lift=0.2*ridge*ridge+0.1*sin(9.0*t+5.0*x)*x*x+select(0.0,0.22*t*ridge,last);
            knot(middle+q.across*(x*half)+q.normal*(w*free*lift),
                wrack_tone(o,t,tint)*(0.8+0.26*wrack_age(o,t)-0.12*free*ridge*ridge*ridge*ridge));
        }
    }
    if has_bladders(o) {
        let q=arm_frame(o,0.62);
        for(var s=-1.0;s<=1.0;s+=2.0) {
            ball(arm_at(o,0.62)+(q.across*0.68+q.along*0.12)*(s*w),q.along,0.68*w,0.98*w,
                1.35*mix(wrack_tone(o,0.62,tint),accent(),0.8),5u,7u,FRUIT);
        }
    }
    return o;
}
fn bladderwrack(phase:f32) {
    let count=count_at(n::COUNT);
    let w=0.68*number(n::WIDTH);
    // The arms on the way from the foot to the one that is drawn.
    var path:array<Arm,4>;
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TAU/f32(count)+0.4*either_way();
        let open=0.12+0.55*rand();
        let dir=polar(a,sin(open),cos(open));
        let foot=polar(a,0.025,0.0);
        let lean=0.25*either_way();
        let long=0.22+0.08*rand();
        let tint=varied(base(),0.28);
        new_limb(foot,foot+dir);
        path[0]=draw_arm(foot,dir,polar(a,-cos(open),sin(open)),lean,long,0.3*w,w,3u,tint);
        var level=0u;
        loop {
            let o=path[level];
            if o.forks==2u || o.depth==0u {
                if level==0u {break;}
                level--;
                continue;
            }
            let s=select(-1.0,1.0,o.forks==1u);
            path[level].forks++;
            let edge=arm_frame(o,1.0);
            let half=0.5*arm_width(o,1.0);
            let turn=s*(0.42+0.3*rand());
            let next_long=o.long*(0.76+0.2*rand());
            level++;
            path[level]=draw_arm(arm_at(o,1.0)+edge.across*(s*half),edge.along,edge.normal,turn,next_long,half,0.92*o.w,
                o.depth-1u,tint);
        }
    }
}

// Giant kelp: long stalks bend over in the current, and every blade leaves its own float.
struct Kelp {foot:vec3f, a:f32, i:f32, l:f32, spread:f32, reach:f32, current:vec3f}
fn kelp_at(o:Kelp,t:f32) -> vec3f {
    let arch=saturate((t-0.8)/0.2);
    return beyond(o.foot,o.a,o.spread*sin(0.5*PI*t)+o.reach*power(arch,1.6),o.l*(t-0.1*arch*arch))
        +polar(o.a+0.5*PI,0.022*sin(9.0*t+2.0*o.i),0.0)+o.current*(0.05*t*t);
}
fn giant_kelp(phase:f32) {
    // A tangled cone of forked roots holds the plant.
    ball(UP*0.012,UP,0.05,0.034,0.62*base(),4u,9u,FRUIT);
    for(var i=0u;i<26u;i++) {
        let a=f32(i)*TURN;
        let foot=polar(a,0.03,0.045*rand());
        let q=a+0.7*either_way();
        let end=polar(q,0.085+0.045*rand(),0.0);
        begin_tube(3u,4u,base()*(0.62+0.25*rand()),BARK);
        for(var j=0u;j<=3u;j++) {
            let t=f32(j)/3.0;
            let ahead=min(1.0,t+REACH);
            let behind=max(0.0,t-REACH);
            mark(j,mix(foot,end,t)+UP*(0.022*sin(PI*t)),
                (end-foot)*(ahead-behind)+UP*(0.022*(sin(PI*ahead)-sin(PI*behind))),0.0075*(1.0-0.6*t));
        }
    }

    let count=count_at(n::COUNT);
    let current=polar(phase+0.8,1.0,0.0);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let l=0.76+0.24*rand();
        let spread=0.05+0.12*rand();
        let o=Kelp(polar(a,0.045*sqrt(f32(i)/f32(count)),0.02),a,f32(i),l,spread,0.15+0.14*rand(),current);
        new_limb(o.foot,kelp_at(o,1.0));
        begin_tube(19u,5u,mix(base(),accent(),0.4),BARK);
        for(var j=0u;j<=19u;j++) {
            let t=f32(j)/19.0;
            mark(j,kelp_at(o,t),kelp_at(o,min(1.0,t+REACH))-kelp_at(o,max(0.0,t-REACH)),0.0055*(1.0-0.5*t));
        }
        for(var j=1u;j<=20u;j++) {
            // Blades leave on alternating sides while the stalk slowly twists.
            let t=min(1.0,(f32(j)+0.4*either_way())/20.0);
            let side=a+1.9*t+f32(j%2u)*PI+0.45*either_way();
            let dir=polar(side,1.0,0.0);
            let out=normalize(polar(side,1.0,0.35));
            let float=kelp_at(o,t)+out*0.022;
            bulb(float,out,0.0105,0.023,accent(),5u,6u,FRUIT,FLOAT,vec3f(0.0));
            let long=(0.25-0.1*t*t*t)*(0.8+0.35*rand());
            let dip=0.3+0.5*rand();
            let swing=TAU*rand();
            let start=float+out*0.02;
            let lateral=polar(side+0.5*PI,1.0,0.0);
            let skin=varied(mix(base(),accent(),0.2+0.35*t),0.28);
            let axis=normalize(UP+lateral*(0.7*either_way()));
            let twist=0.9*either_way();
            let tint=varied(skin,0.2);
            let across=normalize(cross(dir,axis));
            let shape=Ribbon(across,normalize(cross(across,dir)),0.42,0.12,0.3);
            begin_net(11u,4u,LEAF,false);
            for(var row=0u;row<=11u;row++) {
                // Each blade lifts from its float, and then its free end sinks.
                let q=f32(row)/11.0;
                let wave=sin(6.0*q+swing)*q;
                let middle=start+dir*(long*(0.88*q-0.18*q*q))+UP*(long*(0.3*q-dip*q*q)+0.012*wave)
                    +current*(0.18*long*q*q)+lateral*(0.02*wave);
                ribbon_row(shape,middle,q,0.68*number(n::WIDTH),twist*q,tint);
            }
        }
    }
}

fn grow_waters() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    let f=count_at(n::FORM);
    switch f {
        case LILY,LOTUS,NOUCHALI,WHITE_LOTUS:{water_lilies(phase,f);}
        case DUCKWEED:{duckweed(phase);}
        case HYACINTH:{hyacinth(phase);}
        case HORNWORT:{hornwort(phase);}
        case CATTAIL:{cattail(phase);}
        case BULRUSH:{bulrush(phase);}
        case VICTORIA:{royal_lily(phase);}
        case SAGITTARIA:{duck_potato(phase);}
        case HYDROCLEYS:{water_poppy(phase);}
        case THALIA:{alligator_flag(phase);}
        case WATER_LETTUCE:{water_lettuce(phase);}
        case EELGRASS:{eelgrass(phase);}
        case LETTUCE:{sea_lettuce(phase);}
        case WRACK:{bladderwrack(phase);}
        default:{giant_kelp(phase);}
    }
    end_layout();
}
