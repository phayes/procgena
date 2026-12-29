// Places low herbs of the New Zealand mountains: silver mountain daisy, vegetable sheep,
// edelweiss, snow gentian, Campbell Island daisy, mountain foxglove, harebell and woodrose. After
// ProcThreeTree 2.31.0, nature/new-zealand-alpine.js. See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{number, rand, around, state, STEP, Piece, Sample};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, flattened, power, count_at};
import package::flora_plan_herb::{ink, lit, felt, back, polar, either_way, varied, new_limb, herb, closed_herb, Herb,
    Spot, spot, sheet, sheet_with, upright_sheet, Curve, BOW, LEAN, CURL, SWAY, along, draw_stalk, petiole, stem, ball,
    ball_as, hair, straight_hair, stamens, daisy, Daisy, corolla, BARK, LEAF, PETAL, FRUIT};
import package::flora_plan_herb_shapes as f;
import package::flora_plan_values::alpines as n;

// Forms, in the order of plan-nz-alpines.mjs.
const SEMICORDATA=0u;
const EXIMIA=1u;
const GRANDICEPS=2u;
const CORYMBIFERA=3u;
const SPECIOSUM=4u;
const MACROPHYLLA=5u;
const ALBOMARGINATA=6u;
const TAYLORII=7u;

fn base() -> vec3f {return p.leaf_colour;}
fn accent() -> vec3f {return lit(p.tip_colour);}
fn count() -> u32 {return count_at(n::COUNT);}
fn width() -> f32 {return number(n::WIDTH);}

// Surfaces ----------------------------------------------------------------------------------

// The numbers of these surfaces in `flora_plan_own`.
const WOOL_LOBE=174u;
const MAT=175u;
const FELT_BRACT=176u;
const TUBER=177u;

fn alpine_sample(q:Piece,row:u32,column:u32) -> Sample {
    let at=spot(q,row,column);
    switch q.data>>24u {
        case WOOL_LOBE:{return wool_lobe(q,at);}
        case MAT:{return mat(q,at);}
        case FELT_BRACT:{return felt_bract(q,at);}
        default:{return tuber(q,at);}
    }
}

// The dark ground below a cushion of rosettes. a.x: its radius. a.y: where its waves start.
fn mat(q:Piece,at:Spot) -> Sample {
    let a=(at.u%1.0)*TAU;
    let r=1.0-at.t;
    let pos=polar(a,q.a.x*r*(1.0+0.05*sin(3.0*a+q.a.y)),mat_height(a,r,q.a.y));
    return Sample(pos,vec2f(at.u,at.t),q.colour*(0.62+0.1*at.t));
}
fn mat_height(a:f32,r:f32,phase:f32) -> f32 {
    return 0.013*(1.0-r*r*r)+0.003*sin(5.0*r*cos(a)+phase)*(1.0-r);
}

// A thick bract with a blunt end. a: its foot and length. b: its direction and width. c: its
// upper side, and how thick it is.
fn felt_bract(q:Piece,at:Spot) -> Sample {
    let side=unit(cross(q.b.xyz,q.c.xyz));
    let over=unit(cross(side,q.b.xyz));
    let start=0.5-0.5*cos(0.08*PI);
    let y=0.5-0.5*cos(PI*(0.08+0.92*at.t))-start*(1.0-at.t);
    let a=(at.u%1.0)*TAU;
    let s=sin(a);
    let w=max(0.85*(1.0-y)*(1.0-y),(0.84+0.24*y)*sqrt(max(0.0,1.0-power(y,6.0))))+0.004;
    let depth=q.c.w*(0.25+0.75*sqrt(min(1.0,w)))*select(1.0,0.55,s>0.0);
    let pos=q.a.xyz+q.b.xyz*(q.a.w*y)+over*(-0.12*q.a.w*y*y)+side*(cos(a)*w*q.b.w)+over*(min(3.0*w,1.0)*depth*s);
    return Sample(pos,vec2f(at.u,at.t),q.colour*((0.86+0.16*y+0.12*s)*(0.98+0.05*y)));
}

// A warty tuber. a: its middle and radius. b.x: its height, and b.y: its number.
fn tuber(q:Piece,at:Spot) -> Sample {
    let g=(at.u%1.0)*TAU;
    let t=at.t;
    let wart=sin(5.0*g+q.b.y+9.0*t)*sin(7.0*t*PI+3.0*g);
    let pos=q.a.xyz+polar(g,q.a.w*t*(1.0+0.07*sin(3.0*g+q.b.y)),0.0)
        +UP*(q.b.x*sqrt(max(0.0,1.0-power(t,2.4)))*(1.0+0.16*wart));
    return Sample(pos,vec2f(at.u,t),q.colour*(1.0-0.3*t+0.3*wart));
}

// Vegetable sheep ---------------------------------------------------------------------------

// One woolly skin covers many soft lobes. Every lobe has its own piece of the skin, which has to
// know the lobes around it. They follow from the seed, so that each invocation can find them.
const DOME=vec3f(0.52,0.36,0.52);
const SUNK=0.07;
const SOFT=0.0045;
const MOST_NEAR=128u;

struct Lobe {at:vec3f, r:f32, high:f32, tone:f32, spin:f32}

fn core(d:vec3f,phase:f32) -> vec3f {
    let g=atan2(d.z,d.x);
    let flat_part=d.x*d.x+d.z*d.z;
    let steep=min(1.0,1.6*sqrt(flat_part));
    let swell=1.0+steep*steep*(0.05*sin(3.0*g+phase)+0.035*sin(5.0*g+2.0*phase+3.0*d.y)+0.03*sin(7.0*d.y+2.0*g));
    let q=d/DOME;
    return d*(swell/sqrt(dot(q,q)));
}
fn facing(at:vec3f) -> vec3f {return normalize(at/(DOME*DOME));}

// Leaves the random numbers of the plant as they were.
fn lobe(i:u32,phase:f32) -> Lobe {
    let before=state;
    state=p.seed+STEP*(1u+6u*i);
    // An even spiral over the dome.
    let y=1.0-1.2*(f32(i)+0.5)/f32(count());
    let wide=sqrt(max(0.0,1.0-y*y));
    let turn=rand()*TAU;
    let shift=polar(turn,0.02*rand(),0.0);
    let at=core(normalize(polar(phase+f32(i)*TURN,wide*DOME.x,y*DOME.y)+shift),phase);
    let r=width()*(0.82+0.5*rand());
    let high=0.031+0.024*rand();
    let tone=0.35+0.35*rand();
    let spin=rand()*TAU;
    state=before;
    return Lobe(at,r,high,tone,spin);
}

// The lobe that is drawn, and all that are close to it.
var<private> own_lobe:Lobe;
var<private> near:array<Lobe,MOST_NEAR>;
var<private> near_count:u32;
fn find_near(i:u32,phase:f32) {
    own_lobe=lobe(i,phase);
    near_count=0u;
    for(var k=0u;k<count();k++) {
        let o=lobe(k,phase);
        if distance(o.at,own_lobe.at)<0.26 && near_count<MOST_NEAR {
            near[near_count]=o;
            near_count++;
        }
    }
}

// A point of the skin, how far the lobe lies below it there, and how pale the wool is.
struct Skin {at:vec3f, under:f32, tone:f32}
fn swelling(o:Lobe,at:vec3f) -> f32 {
    let d=at-o.at;
    return o.high*(1.0-1.05*dot(d,d)/(o.r*o.r))/SOFT;
}
fn skin(x:f32,y:f32,phase:f32) -> Skin {
    let axis=facing(own_lobe.at);
    let at=core(normalize(own_lobe.at+around(axis,own_lobe.spin)*x+around(axis,own_lobe.spin+0.5*PI)*y),phase);
    var sum=0.0;
    var tone=0.0;
    for(var k=0u;k<near_count;k++) {
        let e=exp(swelling(near[k],at));
        sum+=e;
        tone+=e*near[k].tone;
    }
    let top=SOFT*log(sum);
    let under=top-SOFT*swelling(own_lobe,at);
    var pos=at+facing(at)*(top-0.3*under);
    pos.y=max(0.0,pos.y+SUNK);
    return Skin(pos,under,tone/sum);
}

// extra: the number of the lobe. a.x: the phase of the plant.
fn wool_lobe(q:Piece,at:Spot) -> Sample {
    if at.row==0u && at.column==0u {find_near(u32(q.extra),q.a.x);}
    let s=skin((2.0*at.u-1.0)*0.082,(2.0*at.t-1.0)*0.082,q.a.x);
    return Sample(s.at,vec2f(at.u,at.t),mix(q.colour,q.tip,s.tone)*(1.06-0.2*min(1.0,s.under/0.02)));
}

fn eximia(phase:f32) {
    let red=ink(0x96504fu);
    let rust=ink(0x8a5a45u);
    let straw=ink(0xd8b878u);
    new_limb(vec3f(0.0),vec3f(0.0,DOME.y,0.0));
    state+=6u*count()*STEP;
    for(var i=0u;i<count();i++) {
        herb(WOOL_LOBE,8u,8u,FRUIT,Herb(vec4f(phase,0.0,0.0,0.0),vec4f(0.0),vec4f(0.0),vec4f(0.0),base(),accent(),f32(i)));

        // Dull red flower heads sit in loose drifts on a few of the lobes.
        var heads=0u;
        if i%11u==2u {heads=16u;} else if i%7u==5u {heads=3u;}
        if heads>0u {find_near(i,phase);}
        for(var k=0u;k<heads;k++) {
            let a=f32(k)*TURN+f32(i);
            let q=0.07*rand();
            let x=q*cos(a)+0.01*either_way();
            let y=q*sin(a)+0.01*either_way();
            let s=skin(x,y,phase);
            if s.at.y<0.04 || s.under>0.004 {continue;}
            let axis=facing(s.at-UP*SUNK);
            let r=0.0048;
            ball(s.at,axis,r*0.75,r*0.6,select(rust,red,k%3u!=0u),2u,5u,FRUIT);
            for(var j=0u;j<6u;j++) {
                let dir=around(axis,f32(j)*TURN+f32(k));
                straight_hair(s.at+(dir*0.2+axis*0.35)*r,s.at+(dir*1.05+axis*1.1)*r,0.0021,select(straw,red,j%3u!=0u),0.4,PETAL);
            }
        }
    }
}

// Silver mountain daisy ---------------------------------------------------------------------

fn semicordata(phase:f32) {
    let gold=ink(0xf6b81du);
    for(var k=0u;k<2u;k++) {
        // A smaller rosette stands beside the first.
        let first=k==0u;
        let crown=select(polar(phase+2.3,0.24,0.0),vec3f(0.0),first);
        let size=select(0.72,1.0,first);
        let leaves=select(u32(floor(0.62*f32(count())+0.5)),count(),first);
        for(var i=0u;i<leaves;i++) {
            let q=1.0-f32(i)/f32(leaves);
            let a=phase+f32(k)+f32(i)*TURN;
            let long=0.37*size*(0.62+0.38*sin(PI*min(1.0,0.25+0.6*q))+0.06*either_way());
            let slope=0.1+0.92*power(q,1.2)+0.07*either_way();
            let end=slope+0.25+0.45*q;
            let w=width()*size*(0.75+0.3*q);
            let at=crown+polar(a,0.03*q,0.05*(1.0-q));
            let twist=0.12*either_way();
            let tint=varied(base(),0.14);
            let dir=polar(a,1.0,0.0);
            new_limb(at,at+polar(a,long*sin(slope),long*cos(slope)));
            sheet_with(at,dir,UP,long,w,tint,slope,end,f::SATIN,twist,0.0,vec3f(0.0));
            if 10u*i<7u*leaves {
                sheet_with(at,dir,UP,long,w*0.98,back(),slope,end,f::SATIN_BACK,twist,0.0,vec3f(0.0));
            }
        }
    }

    for(var i=0u;i<5u;i++) {
        let crown=select(vec3f(0.0),polar(phase+2.3,0.24,0.0),i>3u);
        let a=phase+1.4+f32(i)*TURN;
        let h=0.36+0.09*rand();
        let top=crown+polar(a,0.1+0.07*rand(),h);
        let foot=crown+polar(a,0.02,0.0);
        new_limb(foot,top);
        let path=petiole(foot,top,0.0062,felt(),0.05,0.85,8u,7u);
        for(var k=0u;k<8u;k++) {
            upright_sheet(along(path,0.22+0.09*f32(k)),a+f32(k)*TURN,0.06-0.003*f32(k),0.0055,mix(base(),felt(),0.5),
                0.15,0.7,f::STALK_SCALE);
        }
        let axis=normalize(polar(a,0.5,1.0)+polar(1.3,0.35,0.0));
        daisy(top+axis*0.006,axis,0.043+0.006*rand(),Daisy(44u,0.055,accent(),gold,ink(0xd98d12u),mix(base(),felt(),0.6),
            0.33,0.12,60u,0.16,0.12,3u,2u,true));
    }
}

// South Island edelweiss --------------------------------------------------------------------

fn grandiceps(phase:f32) {
    let radius=0.135;
    let cream=lit(mix(p.tip_colour,ink(0xfbf6dcu),0.7));
    // The upright inner leaves show their shaded backs, so they start out cooler.
    let cool=mix(base(),ink(0x9cc4e2u)*1.2,0.46);
    let warm=ink(0xa5761cu);

    // The mat bends as one.
    new_limb(vec3f(0.0),vec3f(0.0,0.02,0.0));
    closed_herb(MAT,4u,22u,FRUIT,Herb(vec4f(radius,phase,0.0,0.0),vec4f(0.0),vec4f(0.0),vec4f(0.0),
        mix(base(),ink(0x8d8f7cu),0.4),vec3f(0.0),0.0));
    for(var i=0u;i<count();i++) {
        let q=sqrt((f32(i)+0.4)/f32(count()));
        let a=phase+f32(i)*TURN;
        let at=polar(a+0.04*either_way(),radius*q,mat_height(a,q,phase)-0.001);
        let axis=normalize(polar(a,0.6*q*q+0.12*either_way(),1.0));
        let size=width()*(0.75+0.45*rand());
        let tint=varied(base(),0.22);
        let high=size*(0.35+0.4*rand());
        for(var k=0u;k<11u;k++) {
            let t=f32(k)/10.0;
            let long=size*(1.0-0.5*t);
            let slope=1.3-1.1*t;
            sheet(at+axis*(high*t),around(axis,f32(k)*TURN+f32(i)),axis,long,long*0.36,mix(tint,cool,t),slope,slope+0.42,f::WOOLLY);
        }
    }

    for(var i=0u;i<15u;i++) {
        let a=phase+0.5+f32(i)*TURN;
        let q=sqrt((f32(i)+0.4)/15.0);
        let h=0.026+0.016*rand();
        let foot=polar(a,radius*0.88*q,0.004);
        let top=polar(a,radius*0.98*q,h+mat_height(a,q,phase));
        new_limb(foot,top);
        let path=petiole(foot,top,0.0021,mix(base(),back(),0.4),0.05,0.95,4u,5u);
        let axis=normalize(polar(a,0.5*q,1.0)+polar(1.3,0.3,0.0));
        let r=0.0165*(0.85+0.3*rand());
        let bracts=7u+u32(floor(4.0*rand()));
        for(var k=0u;k<9u;k++) {
            upright_sheet(along(path,0.25+0.08*f32(k)),f32(k)*TURN+f32(i),0.0085,0.0085*0.36,mix(base(),back(),0.25),
                0.75,1.17,f::WOOLLY);
        }

        // Thick felted bracts of uneven lengths.
        for(var k=0u;k<bracts;k++) {
            let g=f32(k)*TAU/f32(bracts)+0.22*either_way();
            let out=around(axis,g);
            let dir=normalize(out+axis*(0.08+0.2*either_way()));
            let long=r*(0.55+0.45*rand());
            let wide=r*(0.25+0.05*rand());
            closed_herb(FELT_BRACT,6u,8u,PETAL,Herb(vec4f(top+out*(r*0.22),long),vec4f(dir,wide),vec4f(axis,r*0.25),vec4f(0.0),
                varied(cream,0.3),vec3f(0.0),0.0));
        }

        // Small flower heads, each a cushion of its own.
        let heads=9u+u32(floor(4.0*rand()));
        ball(top+axis*(r*0.02),axis,r*0.44,r*0.12,mix(warm,cream,0.3),4u,9u,FRUIT);
        for(var k=0u;k<heads;k++) {
            let s=sqrt((f32(k)+0.3)/f32(heads));
            let size=r*(0.115+0.02*rand());
            let out=around(axis,f32(k)*TURN);
            let c=top+out*(r*0.42*s)+axis*(r*(0.24-0.12*s*s));
            let lean=normalize(axis+out*(0.5*s));
            ball_as(c,lean,size,size*0.9,varied(ink(0xf0b51eu),0.35),4u,7u,FRUIT,f::WARM_HEART,warm);
            for(var j=0u;j<9u;j++) {
                let dir=normalize(around(lean,f32(j)*TURN+f32(k))*(0.95*sqrt((f32(j)+0.3)/9.0))+lean);
                straight_hair(c+dir*(size*0.8),c+dir*(size*1.35),size*0.42,
                    select(ink(0xe9a41cu),ink(0xffd23au),j%3u!=0u),0.2,PETAL);
            }
        }
    }
}

// Snow gentian ------------------------------------------------------------------------------

fn corymbifera(phase:f32) {
    let bronze=ink(0x9a5a34u);
    let dark=ink(0x4e2b2cu);
    let green=ink(0xc4d768u);
    for(var i=0u;i<count();i++) {
        let q=1.0-f32(i)/f32(count());
        let a=phase+f32(i)*TURN;
        let long=0.085*(0.75+0.35*rand());
        let foot=polar(a,0.006,0.012*(1.0-q));
        new_limb(foot,foot+polar(a,long*0.7,long*0.7));
        sheet_with(foot,polar(a,1.0,0.0),UP,long,0.0105,base(),0.45+0.55*q,1.45+0.35*q,f::BRONZE_LEAF,
            0.2*either_way(),0.0,vec3f(0.0));
    }

    let path=Curve(SWAY,vec4f(0.0,0.005,0.0,0.0046),vec4f(polar(phase,1.0,0.0),0.0),vec4f(0.008,0.2,0.0,0.0),
        vec4f(0.0036/0.0046,0.0,0.0,0.0));
    new_limb(path.a.xyz,along(path,1.0));
    draw_stalk(path,dark,8u,8u,BARK);
    for(var k=0u;k<5u;k++) {
        for(var s=0u;s<2u;s++) {
            let long=0.058-0.005*f32(k);
            upright_sheet(along(path,0.2+0.185*f32(k)),phase+f32(k)*1.57+f32(s)*PI,long,long*0.14,base(),0.35,1.15,f::BRONZE_PAIR);
        }
    }

    // Branches rise from the upper leaf pairs and end on one broad dome.
    let hub=along(path,0.93);
    for(var k=0u;k<54u;k++) {
        let q=sqrt((f32(k)+0.3)/54.0);
        let a=phase+f32(k)*TURN;
        let at=polar(a,0.06*q*1.02,0.262-0.075*power(q,2.4)+0.01*either_way());
        let foot=hub+polar(a,0.003,-0.05*q-0.004);
        let joint=at-normalize(polar(a,0.35*q,1.0))*0.017;
        if k%2u==0u {stem(foot,joint,0.0016,0.0011,mix(dark,base(),0.4),4u);}
        else {straight_hair(foot,joint,0.0024,mix(dark,base(),0.55),0.3,BARK);}

        // The calyx keeps every cup on its stalk.
        let axis=normalize(polar(a+0.25*either_way(),0.95*q,1.0)+polar(1.3,0.24,0.0));
        draw_stalk(Curve(BOW,vec4f(joint,0.0013),vec4f(axis*0.009,0.0),vec4f(0.0),vec4f(0.0045/0.0013,0.0,0.0,0.0)),
            mix(base(),bronze,0.3),2u,6u,BARK);
        for(var j=0u;j<5u;j++) {
            sheet(joint+axis*0.005,around(axis,f32(j)*TAU/5.0+f32(k)),axis,0.011,0.0021,mix(base(),bronze,0.25),0.35,0.5,f::SEPAL_POINTED);
        }
        let cup=joint+axis*0.006;
        if k%9u==7u {
            ball_as(cup+axis*0.007,axis,0.0042,0.0095,accent(),5u,8u,PETAL,f::FLUTED_BUD,vec3f(0.0));
            continue;
        }

        let spin=rand()*TAU;
        let r=0.0152+0.002*rand();
        for(var j=0u;j<5u;j++) {
            sheet(cup,around(axis,spin+f32(j)*TAU/5.0),axis,r*1.3,r*0.5,accent(),0.3,1.28+0.16*either_way(),f::GENTIAN_PETAL);
        }
        stem(cup,cup+axis*(r*0.85),0.0014,0.0011,green,5u);
        for(var j=0u;j<5u;j++) {
            let tip=cup+axis*(r*0.88)+around(axis,spin+((f32(j)+0.5)*TAU)/5.0)*(r*0.36);
            straight_hair(cup+axis*(r*0.2),tip,0.0008,green,0.0,BARK);
            straight_hair(tip-axis*0.00088,tip+axis*0.00132,0.0014,ink(0x57504au),0.2,BARK);
        }
    }
}

// Campbell Island daisy ---------------------------------------------------------------------

fn speciosum(phase:f32) {
    let pale=mix(base(),felt(),0.4);
    for(var i=0u;i<count();i++) {
        let q=1.0-f32(i)/f32(count());
        let a=phase+f32(i)*TURN;
        let long=width()*(0.38+0.66*power(q,0.7))*(0.94+0.12*rand());
        let slope=0.42+0.92*power(q,0.6);
        let foot=polar(a,0.02,0.035+0.05*(1.0-q));
        new_limb(foot,foot+polar(a,long*sin(slope),long*cos(slope)));
        sheet_with(foot,polar(a,1.0,0.0),UP,long,long*0.4,base(),slope,slope+0.3+0.1*either_way(),f::PLEATED,0.0,0.0,pale);
    }

    for(var i=0u;i<6u;i++) {
        let a=phase+0.9+f32(i)*TURN;
        let h=0.31+0.1*rand();
        let foot=polar(a,0.03,0.04);
        let top=polar(a,0.1+0.14*sqrt(f32(i)/6.0),h);
        new_limb(foot,top);
        let path=petiole(foot,top,0.0095,pale,0.05,0.7,8u,7u);
        for(var k=0u;k<4u;k++) {
            upright_sheet(along(path,0.25+0.13*f32(k)),a+f32(k)*TURN,0.1-0.012*f32(k),0.017,mix(base(),pale,0.4),0.3,1.1,f::BRACT_FULL);
        }
        for(var k=0u;k<11u;k++) {
            let g=a+f32(k)*TURN;
            let part=f32(k)/11.0;
            let reach=select(0.055-0.028*part,0.004,k==10u);
            let at=along(path,0.7+0.3*f32(k)/10.0);
            let end=at+polar(g,reach,0.02+0.55*reach);
            stem(at,end,0.0032,0.0028,pale,5u);
            upright_sheet(at,g,0.05,0.007,mix(base(),pale,0.5),0.6,1.3,f::BRACT_LONG);
            let axis=normalize(polar(g,1.1*(1.0-part)+0.1,0.75));
            let r=0.027+0.004*rand();
            daisy(end+axis*0.005,axis,r,Daisy(26u,0.085,mix(accent(),ink(0xe3b9eau),0.45*rand()),ink(0x7a2a58u),
                ink(0x4a1838u),pale,0.34,0.13,22u,0.2,0.12,2u,2u,false));
        }
    }
}

// Mountain foxglove -------------------------------------------------------------------------

fn macrophylla(phase:f32) {
    let stalk=mix(base(),ink(0xa8a25cu),0.45);
    let lemon=ink(0xf3d64au);
    for(var i=0u;i<count();i++) {
        let q=sqrt((f32(i)+0.4)/f32(count()));
        let a=phase+f32(i)*TURN;
        let long=width()*(0.72+0.45*rand());
        let foot=polar(a,0.02+0.03*q,0.0);
        let at=polar(a,0.035+0.115*q,0.055-0.035*q+0.022*rand());
        new_limb(foot,at);
        petiole(foot,at,0.0021,stalk,0.12,0.62,4u,5u);
        let slope=0.75+0.45*q+0.15*either_way();
        upright_sheet(at,a+0.5*either_way(),long,long*0.44,base(),slope,slope+0.5,f::SCALLOPED);
    }

    for(var i=0u;i<4u;i++) {
        let a=phase+0.7+f32(i)*TURN;
        let foot=polar(a,0.03+0.03*sqrt(f32(i)),0.0);
        let path=Curve(CURL,vec4f(foot,0.0025),vec4f(a,0.6,0.0,0.0),vec4f(0.045,0.3-0.034*f32(i),0.0,0.0),
            vec4f(0.0017/0.0025,0.0,0.0,0.0));
        new_limb(foot,along(path,1.0));
        draw_stalk(path,stalk,9u,6u,BARK);
        for(var k=0u;k<3u;k++) {
            let at=along(path,min(1.0,0.46+0.27*f32(k)));
            for(var j=0u;j<3u;j++) {
                let long=0.036-0.009*f32(k);
                upright_sheet(at,a+f32(k)+f32(j)*TAU/3.0,long,long*0.36,base(),1.0,1.6,f::SCALLOPED);
            }
            if k==0u && i%2u==1u {continue;}
            let flowers=select(4u,5u,k==2u);
            for(var j=0u;j<flowers;j++) {
                let g=a+0.5+f32(k)+f32(j)*TAU/f32(flowers)+0.3*either_way();
                let reach=0.03+0.012*rand();
                let end=at+polar(g,reach,0.034+0.014*rand());
                petiole(at,end,0.0009,stalk,0.12,0.9,4u,4u);
                let axis=normalize(polar(g,1.0,0.12+0.35*rand()));
                foxglove(end,axis,stalk,lemon,k==2u && j+1u==flowers);
            }
        }
    }
}

// A short tube opens into five broad lobes, the lower three longest.
fn foxglove(end:vec3f,axis:vec3f,stalk:vec3f,lemon:vec3f,closed:bool) {
    for(var e=0u;e<5u;e++) {
        sheet(end,around(axis,f32(e)*TAU/5.0),axis,0.0075,0.0017,stalk,0.25,0.45,f::SEPAL_BLUNT);
    }
    if closed {
        ball(end+axis*0.004,axis,0.0032,0.0048,mix(accent(),stalk,0.35),4u,6u,FRUIT);
        return;
    }
    let r=0.0135+0.0015*rand();
    draw_stalk(Curve(BOW,vec4f(end,0.0014),vec4f(axis*0.0068,0.0),vec4f(0.0),vec4f(0.0032/0.0014,0.0,0.0,0.0)),
        mix(accent(),lemon,0.2),2u,8u,PETAL);
    let mouth=end+axis*0.0062;
    let down=-flattened(UP,axis);
    let side=cross(down,axis);
    for(var e=0u;e<5u;e++) {
        let a=f32(e)*TAU/5.0;
        let dir=down*cos(a)+side*sin(a);
        let low=cos(a)>0.0;
        sheet(mouth+dir*0.0016,dir,axis,r*select(0.82,1.0,low),r*0.42,accent(),0.85,1.5,select(f::UPPER_LIP,f::LOWER_LIP,low));
    }
    ball(mouth+axis*0.0006,axis,0.0026,0.0012,ink(0xc7a92eu),2u,6u,FRUIT);
    stamens(mouth,axis,4u,0.0022,0.0042,lemon,ink(0xe0b23au),0.0005,0.2);
}

// New Zealand harebell ----------------------------------------------------------------------

fn albomarginata(phase:f32) {
    let wine=ink(0x8d5a3cu);
    let white=vec3f(1.0);
    for(var i=0u;i<6u;i++) {
        let c=polar(phase+f32(i)*TURN,0.052*sqrt(f32(i)),0.0);
        new_limb(c,c+UP*0.02);
        for(var k=0u;k<count();k++) {
            let q=1.0-f32(k)/f32(count());
            let a=f32(i)+f32(k)*TURN;
            let long=0.026*(0.72+0.45*rand());
            upright_sheet(c+polar(a,0.002,0.0),a,long,long*0.17,base(),0.55+0.6*q,1.3+0.35*q,f::RIMMED_LEAF);
        }
    }

    for(var i=0u;i<15u;i++) {
        let tuft=i%6u;
        let a=phase+0.4+f32(i)*TURN;
        let h=0.105+0.055*rand();
        let nods=i%5u==4u;
        let foot=polar(phase+f32(tuft)*TURN,0.052*sqrt(f32(tuft)),0.0)+polar(a,0.004,0.0);
        let path=Curve(LEAN,vec4f(foot,0.0007),vec4f(0.0,h,0.0,0.0),vec4f(polar(a,0.035,0.0),0.0),
            vec4f(0.0005/0.0007,0.0,select(0.0,0.014,nods),0.0));
        new_limb(foot,along(path,1.0));
        draw_stalk(path,mix(base(),wine,0.55),9u,4u,BARK);
        for(var k=0u;k<3u;k++) {
            upright_sheet(along(path,0.1+0.11*f32(k)),a+f32(k)*TURN,0.013,0.0015,base(),0.3,1.0,f::BRACT_LONG);
        }

        let top=along(path,1.0);
        let axis=normalize(select(polar(a,0.65,0.8)+polar(1.3,0.3,0.0),polar(a,0.7,-0.8),nods));
        ball(top+axis*0.0015,axis,0.0018,0.0032,mix(base(),wine,0.3),4u,7u,BARK);
        for(var k=0u;k<5u;k++) {
            sheet(top+axis*0.0035,around(axis,f32(k)*TAU/5.0),axis,0.0048,0.0008,base(),0.4,0.7,f::SEPAL_TINY);
        }
        if i%7u==6u {
            ball(top+axis*0.007,axis,0.0022,0.005,accent(),4u,7u,PETAL);
            continue;
        }
        let r=(0.0145+0.002*rand())*select(1.0,0.8,nods);
        let hue=mix(accent(),white,0.5*rand());
        corolla(top+axis*0.0035,axis,r,select(1u,2u,nods),ink(0xeef0c8u),hue,mix(hue,white,0.35));
        stem(top+axis*0.003,top+axis*0.0095,0.0006,0.0008,white,4u);
        for(var k=0u;k<3u;k++) {
            let at=top+axis*0.0093;
            straight_hair(at,at+axis*0.0012+around(axis,f32(k)*2.1)*0.002,0.0011,ink(0xf4eec0u),0.2,PETAL);
        }
    }
}

// Woodrose ----------------------------------------------------------------------------------

fn taylorii(phase:f32) {
    let dark=ink(0x3b211du);
    let cream=ink(0xe9d6b4u);
    // The warty tuber swells just above the soil.
    new_limb(vec3f(0.0),vec3f(0.0,0.02,0.0));
    for(var i=0u;i<6u;i++) {
        let r=0.034+0.016*rand();
        let at=polar(phase+f32(i)*TURN,0.062*sqrt(f32(i)/5.0),0.0);
        let high=0.013+0.007*rand();
        closed_herb(TUBER,6u,18u,FRUIT,Herb(vec4f(at,r),vec4f(high,f32(i),0.0,0.0),vec4f(0.0),vec4f(0.0),
            mix(ink(0x4b362au),base(),0.2*rand()),vec3f(0.0),0.0));
    }

    for(var i=0u;i<count();i++) {
        let a=phase+f32(i)*TURN;
        let q=sqrt((f32(i)+0.15)/f32(count()));
        let size=width()*(0.72+0.5*rand())*(1.1-0.25*q);
        let at=polar(a,0.1*q,0.006);
        let axis=normalize(polar(a,0.5*q,1.0));
        // Every third bud is closed, and every third half open.
        var open=1.0;
        if i%3u==0u {open=0.0;} else if i%3u==1u {open=0.55;}
        let h=size*2.1;
        let wide=size*(0.78+0.28*open);
        new_limb(at,at+axis*h);
        ball(at+axis*(h*0.36),axis,wide*0.72,h*0.42,mix(base(),dark,0.45),6u,10u,BARK);

        // Four tiers of overlapping scales.
        for(var k=0u;k<32u;k++) {
            let tier=k/8u;
            let g=(f32(k%8u)+0.5*f32(tier%2u))*(TAU/8.0)+0.12*either_way();
            let part=f32(tier)/3.0;
            let out=around(axis,g);
            let root=at+axis*(h*(0.02+0.13*f32(tier)))+out*(wide*(0.5+0.1*sin(PI*part)));
            let lean=0.42-0.12*part;
            let blush=mix(base(),accent(),0.12+0.75*part*rand()+0.15*part);
            let tint=varied(blush,0.5);
            let long=h*(0.42+0.26*part)*(0.9+0.2*rand());
            var end=-0.72-0.2*part;
            if open>0.0 {end=lean-0.35+0.95*open*(0.5+0.5*rand());}
            sheet_with(root,out,axis,long,wide*0.34,tint,lean+0.12*open,end,f::SCALY,0.3*either_way()*open,0.0,vec3f(0.0));
        }

        // Open buds show a crowd of pale flower spikes.
        if open==0.0 {continue;}
        for(var k=0u;k<17u;k++) {
            let s=sqrt((f32(k)+0.4)/17.0);
            let out=around(axis,f32(k)*TURN);
            let foot=at+axis*(h*0.55)+out*(wide*0.5*s);
            let dir=normalize(axis+out*(0.35*s));
            let long=h*(0.17+0.05*rand())*(1.0-0.25*s);
            ball_as(foot+dir*long,dir,wide*0.13,long,mix(cream,ink(0xc98d86u),0.65*rand()),7u,7u,FRUIT,f::FLOWER_SPIKE,vec3f(0.0));
        }
    }
}

fn grow_alpines() {
    begin_layout();
    let phase=rand()*TAU;
    switch count_at(n::FORM) {
        case SEMICORDATA:{semicordata(phase);}
        case EXIMIA:{eximia(phase);}
        case GRANDICEPS:{grandiceps(phase);}
        case CORYMBIFERA:{corymbifera(phase);}
        case SPECIOSUM:{speciosum(phase);}
        case MACROPHYLLA:{macrophylla(phase);}
        case ALBOMARGINATA:{albomarginata(phase);}
        default:{taylorii(phase);}
    }
    end_layout();
}
