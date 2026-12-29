// Places berry plants: strawberry, cloudberry, cranberry, raspberry, blackberry, gooseberry and
// currants. They grow, flower and fruit as in ProcThreeTree 2.31.0, nature/edible.js. See
// flora/LICENSE-TreeGen. These are our own: the toothed and lobed leaves, the separate drupelets of
// raspberries and blackberries, the stalks of single currants, the feet of blackberry canes on the
// ground, the places of a strawberry's seeds, and the cloudberry shoots that end in a flower or fruit.
import package::surface::{PI, UP};
import package::flora_plan_data::{around, pieces, rand, state, STEP};
import package::flora_plants_plan::{next, TAU, TURN};
import package::flora_plan_brush::{begin_layout, begin_stem, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, hair, straight_hair, stem, ball, stamens,
    BARK, PETAL, FRUIT};
import package::flora_plan_growth::{base, accent, beyond, shaped, upright, toothed_upright, lobed_fan, begin_tube,
    begin_strand, mark, REACH, bulb, on_bulb, petals, receptacle, Ring};
import package::flora_plan_looks::{WHITE, PLAIN, DRUPELET, STRAWBERRY, STRIPED, SHADED};
import package::flora_plan_values::berries as n;

// Forms, in the order of plan-berries.mjs.
const WOODBERRY=0u;
const CLOUDBERRY=1u;
const CRANBERRY=2u;
const RASPBERRY=3u;
const BLACKBERRY=4u;
const GOOSEBERRY=5u;
const REDCURRANT=6u;

fn form() -> u32 {return count_at(n::FORM);}

// Fruit -------------------------------------------------------------------------------------

fn fruit_calyx(at:vec3f,axis:vec3f,r:f32,leaves:u32,size:f32,width:f32,bend:f32,phase:f32) {
    for(var j=0u;j<leaves;j++) {
        let dir=polar(f32(j)*TAU/f32(leaves)+phase,1.0,0.0);
        shaped(at,dir,axis,size*r,width*r,base(),1.5,1.5+bend,n::CALYX);
    }
}

// The drupelets of a raspberry or blackberry around `centre`, whose radius is `r` and half its
// height `h`. Random numbers for them don't change those of the rest of the plant.
const DRUPELETS=30u;
fn drupelets(centre:vec3f,r:f32,h:f32,colour:vec3f,phase:f32) {
    let after=state;
    ball(centre,UP,0.86*r,h,colour,6u,10u,FRUIT);
    for(var j=0u;j<DRUPELETS;j++) {
        let z=2.0*(f32(j)+0.5)/f32(DRUPELETS)-1.0;
        let reach=r*sqrt(1.0-z*z)*(0.92+0.12*z)*0.78;
        let size=0.34*r;
        ball(centre+polar(f32(j)*TURN+phase,reach,h*z),UP,size,1.08*size,varied(colour,0.32),3u,5u,FRUIT);
    }
    state=after;
}

// The class of fruit in `flora_rig`.
const FRUIT_CLASS=16u;
// A fruit that hangs from `at`, except that of the cloudberry, which stands on it.
fn fruit(at:vec3f,r:f32,phase:f32) {
    let first=next;
    fruit_parts(at,r,phase);
    for(var j=first;j<min(next,arrayLength(&pieces));j++) {pieces[j].class_of=FRUIT_CLASS;}
}
fn fruit_parts(at:vec3f,r:f32,phase:f32) {
    let f=form();
    let ripe=power(rand(),5.0);
    let unripe=select(ink(0xd3cf7au),ink(0xb52b38u),f==BLACKBERRY);
    let c=mix(accent(),unripe,0.75*ripe);
    if f==CLOUDBERRY {
        let centre=at+UP*(0.55*r);
        bulb(centre,UP,0.62*r,0.6*r,c*0.85,4u,7u,PETAL,PLAIN,vec3f(0.0));
        for(var j=0u;j<17u;j++) {
            let y=1.0-1.62*(f32(j)+0.4)/17.0;
            let out=polar(f32(j)*TURN,sqrt(1.0-y*y),y);
            bulb(centre+out*(0.58*r),UP,0.37*r,0.37*r,varied(c,0.3),4u,6u,PETAL,DRUPELET,ink(0xffe3a0u));
        }
        fruit_calyx(at,-UP,r,5u,1.2,0.26,0.5,phase);
        return;
    }

    var tall=1.04;
    if f==WOODBERRY {tall=1.25;} else if f==BLACKBERRY {tall=1.2;}
    let h=r*tall;
    let centre=at-UP*(0.94*h);
    if f==RASPBERRY || f==BLACKBERRY {
        drupelets(centre,r,h,c,phase);
        // Skip the random numbers that ProcThreeTree uses for the brightness of every corner of
        // its fruit.
        state+=77u*STEP;
        fruit_calyx(at,UP,r,5u,1.25,0.24,0.3,phase);
    } else if f==WOODBERRY {
        bulb(centre,UP,r,h,c,7u,11u,PETAL,STRAWBERRY,vec3f(0.0));
        for(var j=0u;j<26u;j++) {
            let y=1.0-2.0*(f32(j)+0.7)/27.0;
            // The seeds sit a little inside the skin.
            let seed=0.98*on_bulb(y,f32(j)*TURN,r,h,7u,11u,STRAWBERRY);
            ball(centre+seed,UP,0.055*r,0.085*r,ink(0xf2c96cu),2u,4u,FRUIT);
        }
        fruit_calyx(at,UP,r,8u,0.95,0.22,0.35,phase);
    } else {
        if f==GOOSEBERRY {bulb(centre,UP,r,h,c,6u,16u,PETAL,STRIPED,vec3f(0.0));}
        else {bulb(centre,UP,r,h,c,5u,7u,PETAL,SHADED,vec3f(0.0));}
        ball(centre-UP*(1.03*h),UP,0.2*r,0.2*r,ink(0x6b4a35u),2u,5u,BARK);
    }
}

// Leaves ------------------------------------------------------------------------------------

// A leaf with a leaflet at its end and `pairs` more beside it, on a stalk that starts at `at`
// along the angle `d`. `size` is the length of the largest leaflet.
struct Compound {
    pairs:u32,
    // How steeply the stalk rises, and how far each leaflet bends over.
    rise:f32, droop:f32,
    // Whether all leaflets spread from the end of the stalk, and the length of the stalks that
    // hold them apart there, as a share of `size`.
    palmate:bool, apart:f32,
}
fn compound(at:vec3f,d:f32,size:f32,colour:vec3f,o:Compound) {
    let length=size*select(0.6+0.42*f32(o.pairs),0.72,o.palmate);
    let lift=polar(d,cos(o.rise),sin(o.rise));
    hair(at,petiole(at,lift,length,0.5),petiole(at,lift,length,1.0),0.06*size,colour,2u,0.4,BARK);
    let end=petiole(at,lift,length,1.0);
    let held=petiole(at,lift,length,0.98);
    leaflet(seat(end,held,d,size,1.0,o.apart,colour),d,size,colour,o.droop,0.0);
    for(var j=0u;j<o.pairs;j++) {
        for(var s=-1.0;s<=1.0;s+=2.0) {
            let k=0.86-0.17*f32(j);
            if o.palmate {
                let a=d+s*(1.05+0.85*f32(j));
                leaflet(seat(end,held,a,size,0.3,o.apart,colour),a,k*size,colour,o.droop,s);
            } else {
                let node=petiole(at,lift,length,0.96-0.44*f32(j+1u)/f32(o.pairs));
                leaflet(node,d+1.05*s,k*size,colour,o.droop,s);
            }
        }
    }
}
fn petiole(at:vec3f,lift:vec3f,length:f32,t:f32) -> vec3f {return at+lift*(length*t)-UP*(0.16*length*t*t);}
fn seat(end:vec3f,held:vec3f,a:f32,size:f32,reach:f32,apart:f32,colour:vec3f) -> vec3f {
    if apart==0.0 {return end;}
    let at=beyond(end,a,apart*size*reach,0.0);
    straight_hair(held,at,0.045*size,colour,0.2,BARK);
    return at;
}
fn leaflet(at:vec3f,a:f32,length:f32,colour:vec3f,droop:f32,outer:f32) {
    let foot=1.1+0.25*either_way();
    let tip=1.1+droop+0.2*either_way();
    toothed_upright(at,a,length,colour,foot,tip,outer,n::OWN_LEAF);
}

// Low plants --------------------------------------------------------------------------------

fn low_stalk(foot:vec3f,out:vec3f,h:f32,reach:f32,t:f32) -> vec3f {return foot+UP*(h*t)+out*(0.6*reach*t*t);}

// Where the leafy part of each shoot of a cloudberry starts and ends. The shoot goes on from there to
// its flower or fruit.
const MOST_SHOOTS=16u;
struct Leafy {foot:vec3f, end:vec3f}
var<private> leafy:array<Leafy,MOST_SHOOTS>;

fn low(phase:f32) {
    let cloud=form()==CLOUDBERRY;
    let green=mix(base(),ink(0x9a7a4au),0.25);
    let count=count_at(n::COUNT);
    let leaves=count*select(2u,1u,cloud);
    for(var i=0u;i<leaves;i++) {
        let a=phase+f32(i)*TURN;
        let q=sqrt((f32(i)+0.3)/f32(leaves));
        let reach=select(0.55,0.72,cloud)*q;
        let foot=polar(a,0.5*reach,0.0);
        let h=select(0.58,0.52,cloud)*(1.0-0.35*q)*(0.82+0.3*rand());
        let out=polar(a,1.0,0.0);
        let end=low_stalk(foot,out,h,reach,1.0);
        new_limb(foot,end);
        begin_tube(4u,5u,green,BARK);
        for(var j=0u;j<=4u;j++) {
            let t=0.25*f32(j);
            let ahead=low_stalk(foot,out,h,reach,min(1.0,t+REACH))-low_stalk(foot,out,h,reach,max(0.0,t-REACH));
            mark(j,low_stalk(foot,out,h,reach,t),ahead,select(0.011,0.014,cloud)*(1.0-0.35*t));
        }
        if !cloud {
            let d=a+0.5*either_way();
            compound(end,d,0.225,base(),Compound(1u,1.25,0.75,true,0.0));
            continue;
        }
        leafy[min(i,MOST_SHOOTS-1u)]=Leafy(foot,end);
        for(var k=0u;k<2u;k++) {
            let root=low_stalk(foot,out,h,reach,select(0.55,1.0,k==1u));
            let d=a+select(2.3,0.0,k==1u);
            let node=beyond(root,d,0.12,0.08);
            stem(root,node,0.011,0.009,green,7u);
            let tilt=1.3+0.2*either_way();
            lobed_fan(node,d,0.25*select(0.85,1.0,k==1u)*0.93,base(),tilt,0.01,n::OWN_LEAF);
        }
    }

    // A strawberry has more stalks for its flowers and fruit. Each shoot of a cloudberry bears
    // one at its top.
    for(var i=0u;i<count;i++) {
        let a=phase+select(1.1,0.0,cloud)+f32(i)*TURN;
        let r=0.62*sqrt((f32(i)+0.4)/f32(count));
        let high=select(0.42,0.8,cloud)+select(0.34,0.14,cloud)*rand();
        let out=polar(a,1.0,0.0);
        var foot=polar(a,0.7*r,0.0);
        var top=polar(a,r+0.06,high);
        if cloud {
            let shoot=leafy[min(i,MOST_SHOOTS-1u)];
            foot=shoot.end;
            top=foot+out*0.05+UP*(high-foot.y);
            begin_stem(i,shoot.foot,top);
        } else {
            new_limb(foot,top);
        }
        begin_tube(5u,5u,green,BARK);
        for(var j=0u;j<=5u;j++) {
            let t=f32(j)/5.0;
            let t0=max(0.0,t-REACH);
            let t1=min(1.0,t+REACH);
            let ahead=(top-foot)*(t1-t0)+out*(0.05*(sin(PI*t1)-sin(PI*t0)));
            mark(j,mix(foot,top,t)+out*(0.05*sin(PI*t)),ahead,0.0095);
        }
        if i%4u==1u {
            let axis=normalize(polar(a,0.3,1.0));
            receptacle(top,axis,0.105,0.2,base());
            for(var k=0u;k<5u;k++) {
                let dir=around(axis,phase+(f32(k)+0.5)*TAU/5.0);
                shaped(top,dir,axis,0.8*0.105,0.18*0.105,base(),1.17,1.55,n::SEPAL);
            }
            petals(top,axis,0.105,WHITE,phase,Ring(5u,1.05,1.4,1.0,0.42,0u),n::OPEN_PETAL);
            stamens(top,UP,18u,0.034,0.03,ink(0xefc33cu),ink(0xefc33cu),0.004,0.2);
            continue;
        }
        if cloud {fruit(top,0.105,phase); continue;}
        for(var k=0u;k<2u;k++) {
            let tip=beyond(top,a+2.6*f32(k),0.09,-0.03-0.08*f32(k));
            hair(top,0.5*(top+tip)+UP*0.05,tip,0.009,green,2u,0.2,BARK);
            fruit(tip,0.056*select(1.0,0.8,k==1u),phase);
        }
    }
}

// Cranberry ---------------------------------------------------------------------------------

fn runner(a:f32,i:f32,reach:f32,t:f32) -> vec3f {
    let wave=sin(6.0*t+i);
    return polar(a+0.45*sin(3.0*t+i),0.05+reach*t,0.04+0.05*wave*wave);
}
fn cranberry(phase:f32) {
    let bark=ink(0x8a5138u);
    for(var i=0u;i<2u*count_at(n::COUNT);i++) {
        let a=phase+f32(i)*TURN;
        let reach=1.3+0.55*rand();
        new_limb(runner(a,f32(i),reach,0.0),runner(a,f32(i),reach,1.0));
        begin_tube(7u,4u,bark,BARK);
        for(var j=0u;j<=7u;j++) {
            let t=f32(j)/7.0;
            let ahead=runner(a,f32(i),reach,min(1.0,t+REACH))-runner(a,f32(i),reach,max(0.0,t-REACH));
            mark(j,runner(a,f32(i),reach,t),ahead,0.012);
        }

        // Short leafy shoots rise from the runners.
        for(var k=0u;k<6u;k++) {
            let root=runner(a,f32(i),reach,0.12+0.15*f32(k));
            let lean=polar(a+f32(k)*TURN,0.15,0.0);
            let h=0.2+0.17*rand();
            hair(root,root+UP*(0.5*h)+0.25*lean,root+UP*h+lean,0.012,mix(base(),bark,0.4),2u,0.3,BARK);
            for(var j=0u;j<10u;j++) {
                let t=0.12+0.88*f32(j)/9.0;
                upright(root+UP*(h*t)+lean*(t*t),f32(i)+f32(j)*TURN,0.115,0.027,
                    mix(base(),accent(),select(0.0,0.12,j>7u)),1.05-0.5*power(t,6.0),1.5,n::CRANBERRY_LEAF);
            }
            if (i+k)%5u>2u {continue;}
            let out=0.1+0.04*rand();
            let at=beyond(root+UP*(0.9*h)+lean*0.81,a+f32(k)*TURN,out,0.02-0.05*rand());
            let from_at=root+UP*(0.6*h)+lean*0.36;
            hair(from_at,0.5*(from_at+at)+UP*0.05,at,0.007,ink(0xa4543fu),2u,0.9,BARK);
            fruit(at,0.052,phase);
        }
    }
}

// Canes and bushes --------------------------------------------------------------------------

struct Shoot {i:f32, a:f32, q:f32, h:f32}
fn cane_at(s:Shoot,t:f32) -> vec3f {
    switch form() {
        // Long canes rise, arch over and run back down towards the ground.
        // Taller ones start higher, which is taken away at the foot.
        case BLACKBERRY:{
            let foot=s.h*1.12*sin(0.12)-0.08;
            return polar(s.a+0.35*sin(2.0*t+s.i),0.05+(0.55+0.5*s.q)*t,
                s.h*1.12*sin(min(PI,0.12+t*(1.75+0.6*s.q)))-0.08-foot*(1.0-t));
        }
        case RASPBERRY:{return polar(s.a,0.13*s.q+0.27*s.q*t*t,s.h*t-0.1*s.q*t*t*t*t);}
        default:{
            return polar(s.a+0.12*sin(4.0*t+s.i),0.04+0.5*s.q*power(t,1.25),s.h*t*(1.0-0.13*s.q*t));
        }
    }
}

// A loose group of fruit on short stalks, some with a flower.
fn truss(at:vec3f,d:f32,phase:f32) {
    let bramble=form()==BLACKBERRY;
    let end=beyond(at,d,0.11,select(-0.01,0.05,bramble));
    begin_strand(3u,0.0045,base(),0.3,BARK,at,end,0.0);
    for(var j=0u;j<=3u;j++) {
        let t=f32(j)/3.0;
        mark(j,mix(at,end,t)+UP*(0.03*sin(PI*t)),UP,0.0);
    }
    for(var k=0u;k<select(4u,5u,bramble);k++) {
        let node=beyond(end,d+f32(k)*TURN,select(0.008,0.032,k>0u),-0.012-0.014*f32(k));
        hair(end,0.5*(end+node)+UP*0.014,node,0.003,base(),2u,0.1,BARK);
        if k==3u {
            if rand()<0.6 {
                let axis=polar(d,0.7,0.7);
                receptacle(node,axis,0.024,0.12,base());
                petals(node,axis,0.024,WHITE,phase,Ring(5u,1.1,1.5,1.0,0.34,0u),n::SMALL_PETAL);
                stamens(node,axis,10u,0.009,0.009,ink(0xc9b765u),ink(0xc9b765u),0.0012,0.2);
                continue;
            }
        }
        fruit(node,select(0.0145,0.0165,bramble),phase);
    }
}

// The leaves, fruit and thorns of a raspberry or blackberry cane.
fn cane(s:Shoot,wood:vec3f,phase:f32) {
    let bramble=form()==BLACKBERRY;
    let nodes=select(11u,15u,bramble);
    for(var j=0u;j<nodes;j++) {
        let t=select(0.2,0.07,bramble)+select(0.79,0.95,bramble)*(f32(j)+0.5)/f32(nodes);
        let d=s.a+f32(j)*TURN;
        let size=select(0.098,0.135,bramble)*(0.8+0.35*rand())*(1.0-0.25*t*t*t*t);
        let pairs=select(select(1u,2u,j%3u==0u),select(1u,2u,j%5u==1u),bramble);
        let node=cane_at(s,t);
        compound(node,d,size,varied(base(),0.35),Compound(pairs,0.65,0.75,bramble,select(0.0,0.34,bramble)));
        if select(t>0.45 && j%2u==1u,t>0.5 && j%3u==u32(s.i)%3u,bramble) {truss(node,d+1.9,phase);}
    }
    let thorns=select(12u,26u,bramble);
    for(var j=0u;j<thorns;j++) {
        let at=cane_at(s,(f32(j)+0.6)/f32(thorns));
        straight_hair(at,at+polar(f32(j)*TURN,1.0,-0.45)*select(0.013,0.022,bramble),0.0075,
            mix(wood,ink(0xc98a6au),0.5),0.95,BARK);
    }
}

fn bush_leaf(at:vec3f,d:f32) {
    let r=select(0.086,0.06,form()==GOOSEBERRY)*(0.75+0.4*rand());
    let end=at+polar(d,0.62,0.4)*r;
    straight_hair(at,end,0.0036,base(),0.1,BARK);
    let tilt=1.72+0.34*either_way();
    lobed_fan(end,d,0.95*r,base(),tilt,-0.02,n::OWN_LEAF);
}

// The point at the share `t` along the curved stalk that a string of currants hangs on.
fn berry_stalk(at:vec3f,out:vec3f,t:f32) -> vec3f {
    return at+out*sin(1.5*t)+UP*(0.012*sin(PI*t)-0.15*t*t);
}
// The same point on the stalk as it is drawn, with straight pieces instead of a curve.
const BERRY_STALK_ROWS=4u;
fn on_berry_stalk(at:vec3f,out:vec3f,t:f32) -> vec3f {
    let row=min(floor(t*f32(BERRY_STALK_ROWS)),f32(BERRY_STALK_ROWS)-1.0);
    let step=1.0/f32(BERRY_STALK_ROWS);
    return mix(berry_stalk(at,out,row*step),berry_stalk(at,out,(row+1.0)*step),t*f32(BERRY_STALK_ROWS)-row);
}

// The side shoots of a gooseberry or currant bush, with their leaves and fruit.
fn bush(s:Shoot,i:u32,wood:vec3f,phase:f32) {
    let goose=form()==GOOSEBERRY;
    let red=form()==REDCURRANT;
    let shoots=select(3u,4u,goose);
    for(var j=0u;j<shoots;j++) {
        let root=cane_at(s,0.3+0.62*f32(j)/f32(shoots));
        let d=s.a+f32(j)*TURN+0.5;
        let tip=beyond(root,d,0.15,0.14+0.05*rand());
        stem(root,tip,0.0055,0.003,wood,7u);
        for(var k=0u;k<3u;k++) {bush_leaf(mix(root,tip,0.35+0.32*f32(k)),d+f32(k)*TURN);}
        if goose {
            for(var k=0u;k<3u;k++) {
                let at=mix(root,tip,0.2+0.3*f32(k));
                straight_hair(at,at+polar(d+2.0+f32(k),0.8,0.5)*0.028,0.0055,ink(0xc9b28du),0.95,BARK);
            }
            if (i+j)%2u==1u {continue;}
            for(var k=0u;k<1u+j%2u;k++) {
                let node=mix(root,tip,0.45+0.3*f32(k));
                let at=beyond(node,d+1.2,0.012,-0.026);
                straight_hair(node,at,0.003,base(),0.0,BARK);
                fruit(at,0.0195,phase);
            }
            continue;
        }
        if (!red && (i+j)%2u==1u) || (red && j==2u && i%2u==1u) {continue;}

        // A string of berries hangs below the leaves, with the largest nearest to the twig.
        let many=select(6u,8u,red);
        let node=mix(root,tip,0.3);
        let out=polar(d+1.5,0.05,0.0);
        begin_strand(BERRY_STALK_ROWS,0.003,mix(base(),accent(),0.2),0.3,BARK,berry_stalk(node,out,0.0),berry_stalk(node,out,1.0),0.0);
        for(var k=0u;k<=BERRY_STALK_ROWS;k++) {mark(k,berry_stalk(node,out,f32(k)/f32(BERRY_STALK_ROWS)),UP,0.0);}
        for(var k=0u;k<many;k++) {
            let from_at=on_berry_stalk(node,out,0.3+0.7*f32(k)/f32(many-1u));
            let at=beyond(from_at,f32(k)*TURN,0.0135,-0.002);
            stem(from_at,at,0.0011,0.0009,mix(base(),accent(),0.2),4u);
            fruit(at,select(0.0145,0.0125,red)*(1.0-0.045*f32(k)),phase);
        }
    }
    bush_leaf(cane_at(s,1.0),s.a);
    bush_leaf(cane_at(s,0.97),s.a+2.4);
    bush_leaf(cane_at(s,0.93),s.a+4.4);
}

fn canes(phase:f32) {
    let f=form();
    let bramble=f==BLACKBERRY;
    let caned=bramble || f==RASPBERRY;
    let goose=f==GOOSEBERRY;
    var wood=ink(select(0x7a6350u,0x8a7560u,goose));
    if caned {wood=mix(base(),ink(select(0xa5784fu,0x7b3a3fu,bramble)),0.65);}
    let girth=select(select(0.0082,0.0072,goose),select(0.0088,0.0092,bramble),caned);

    let shoots=count_at(n::COUNT)+select(0u,4u,bramble);
    for(var i=0u;i<shoots;i++) {
        let q=sqrt((f32(i)+0.2)/f32(shoots));
        let h=select(0.8,0.84,caned)*(1.0-0.22*q)+0.14*rand();
        let s=Shoot(f32(i),phase+f32(i)*TURN,q,h);
        new_limb(cane_at(s,0.0),cane_at(s,1.0));
        begin_tube(17u,6u,wood,BARK);
        for(var j=0u;j<=17u;j++) {
            let t=f32(j)/17.0;
            mark(j,cane_at(s,t),cane_at(s,min(1.0,t+REACH))-cane_at(s,max(0.0,t-REACH)),girth*(1.0-0.66*t));
        }
        if caned {cane(s,wood,phase);} else {bush(s,i,wood,phase);}
    }
}

fn grow_berry_plants() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    switch form() {
        case WOODBERRY,CLOUDBERRY:{low(phase);}
        case CRANBERRY:{cranberry(phase);}
        default:{canes(phase);}
    }
    end_layout();
}
