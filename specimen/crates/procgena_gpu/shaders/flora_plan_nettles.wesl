// Dead-nettles, woundworts and their kin: square stems with leaves in opposite pairs, and
// whorls of two-lipped flowers around the upper nodes. After ProcThreeTree 2.31.0,
// plants/countries/uk-nettles.js. See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around, Piece, Sample};
import package::flora_plan_values::nettles as n;
import package::flora_plan_own::{NETTLE_LEAF, NETTLE_CALYX, NETTLE_LIP};
import package::flora_plan_brush::{on, count_at, buds, dry, fade, drift, leaf_colour, petal_colour, core_colour, radial, shift,
    power, tube, bead, blade, blade_twisted, own, Own, begin_layout, begin_stem, end_layout};
import package::flora_plants_plan::{js_round, TAU, TURN};

fn faded(at:u32) -> vec3f {return mix(colour_at(at),colour_at(n::STRAW),fade());}
fn stalk_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STALK),select(0.37,0.0,dry()));}
fn calyx_colour() -> vec3f {return mix(stalk_colour(),core_colour(),number(n::CALYX_CORE));}

// A leaf at the angle `angle` around the stem, at the height `t` of its shoot.
fn foliage(node:vec3f,angle:f32,scale:f32,t:f32) {
    let dir=radial(angle);
    let length=number(n::BLADE_LENGTH)*scale;
    let width=number(n::BLADE_WIDTH)*scale;
    let petiole=length*number(n::PETIOLE)*(1.0-0.62*t);
    let base=shift(node,dir,petiole,petiole*(0.19+0.36*t));
    // Dry leaves hang.
    let slope=0.68*t-0.42+0.66*(rand()-0.5)-select(0.0,0.57,dry());
    let rise=max(-0.89*base.y,length*slope);
    let colour=leaf_colour()*((0.72+0.45*t)*vary(0.74));
    tube(node,base,0.0018,0.001,stalk_colour(),4u);

    if on(n::PALMATE) {
        var lobes=0;
        if t<0.46 {lobes=2;} else if t<0.93 {lobes=1;}
        for(var j=-lobes;j<=lobes;j++) {
            let f=1.0-0.2*f32(abs(j));
            blade_twisted(base,UP,radial(angle+f32(j)*0.47),length*f,width*f,rise*f,length*0.15,colour,
                word(n::LOBE),0.24*f32(j));
        }
        return;
    }
    let twist=(rand()-0.5)*1.38;
    let teeth=number(n::TEETH)-number(n::TEETH_LESS)*t;
    own(NETTLE_LEAF,count_at(n::LEAF_ROWS),6u,false,
        Own(vec4f(base,length),vec4f(dir,width),vec4f(rise,twist,teeth,0.0),vec4f(0.0),colour,vec3f(0.0),0.0));
}

fn open_flower(mouth:vec3f,angle:f32,r:f32,pattern:f32) {
    let dir=radial(angle);
    let across=cross(dir,UP);
    let hood=number(n::HOOD);
    let tips=petal_colour();
    let clustered=on(n::CLUSTERED);
    blade(mouth,UP,dir,0.54*r,0.27*r,hood*r*0.41,hood*r*0.83,tips,word(n::HOOD_PETAL));
    let stamens=count_at(n::STAMENS);
    for(var side=-1.0;side<=1.0;side+=2.0) {
        blade(mouth,UP,radial(angle+side*0.83),0.34*r,0.119*r,-0.08*r,0.02*r,tips,word(n::SIDE_PETAL));
        for(var k=0u;k<stamens;k++) {
            let out=select(0.43-0.13*f32(k),0.62,stamens==1u);
            let anther=shift(mouth,dir,out*r,hood*r*0.61)+across*(side*(0.058+0.056*f32(k))*r);
            tube(mouth,anther,0.021*r,0.012*r,faded(n::PALE),3u);
            bead(anther,dir,0.037*r,0.056*r,colour_at(n::POLLEN),select(4u,3u,clustered),2u);
        }
    }

    // The lower lip, with the marks that lead insects in.
    let shade=select(tips,faded(n::PALE),on(n::SPOTTED));
    let ink=select(core_colour(),faded(n::PALE),on(n::SPIKE));
    own(NETTLE_LIP,select(8u,5u,clustered),select(8u,4u,clustered),true,
        Own(vec4f(mouth,r),vec4f(dir,pattern),vec4f(0.0),vec4f(0.0),shade,ink,0.0));
}

// A ring of flowers. `level` runs from 0 at the lowest whorl to 1 at the tip.
fn whorl(node:vec3f,angle:f32,scale:f32,level:f32,top:bool) {
    let size=number(n::SIZE)*scale;
    let flowers=js_round(number(n::COUNT)*(1.0-0.36*level*level*level));
    let clustered=on(n::CLUSTERED);
    for(var j=0.0;j<flowers;j+=1.0) {
        let a=angle+0.5*PI+TAU*(j+0.36*rand())/flowers;
        let dir=radial(a);
        let r=size*vary(0.6);
        let base=shift(node,dir,r*number(n::REACH),r*(select(0.2,0.59,clustered)+0.37*(j%2.0)));
        let axis=unit(dir+UP*(0.38+0.69*rand()+0.61*level));
        let throat=base+axis*(0.43*r);
        let chance=rand();
        let closed=chance<select(0.09,0.36,clustered)+0.43*level*level*level || buds() || top;
        tube(node,base,0.105*r,0.13*r,stalk_colour(),4u);
        own(NETTLE_CALYX,2u,10u,false,
            Own(vec4f(base,r),vec4f(axis,number(n::TOOTH)),vec4f(0.0),vec4f(0.0),calyx_colour(),vec3f(0.0),0.0));
        if closed || dry() {
            let colour=select(mix(calyx_colour(),petal_colour(),0.36),core_colour(),dry());
            bead(throat,axis,0.135*r,select(0.28,0.09,dry())*r,colour,5u,3u);
            continue;
        }
        let mouth=throat+axis*(0.38*r);
        tube(throat,mouth,0.127*r,0.172*r,petal_colour(),6u);
        open_flower(mouth,a,r,j);
    }
}

// A stem, or a side shoot of one.
struct Shoot {
    root:vec3f, angle:f32,
    reach:f32, height:f32, bend:f32, scale:f32,
    lateral:bool,
    pairs:u32, tiers:u32, nodes:u32,
    last:vec3f,
}
fn sprout(root:vec3f,angle:f32,reach:f32,height:f32,lateral:bool) -> Shoot {
    let bend=(rand()-0.5)*height*0.16*p.variation;
    let pairs=select(count_at(n::PAIRS),5u,lateral);
    let tiers=select(count_at(n::TIERS),3u,lateral);
    let nodes=pairs+select(0u,tiers,on(n::SPIKE));
    return Shoot(root,angle,reach,height,bend,select(1.0,0.74,lateral),lateral,pairs,tiers,nodes,root);
}
fn girth(s:Shoot,j:u32) -> f32 {
    return select(0.0045,0.007,on(n::CREEPING))*s.scale*(1.0-0.54*f32(j)/f32(s.nodes));
}
struct Node {at:vec3f, turned:f32}
// Grows a shoot from its last node to the node `j`, with the leaves and flowers there.
fn grow_node(shoot:ptr<function,Shoot>,j:u32) -> Node {
    let s=*shoot;
    let spike=on(n::SPIKE);
    let creeping=on(n::CREEPING);
    let below=f32(s.tiers)-1.0;
    let level=(f32(j)-f32(s.nodes)+below)/below;
    let top=j==s.nodes;
    var index=f32(j);
    if !top {index+=(rand()-0.5)*select(0.61,0.31,s.lateral)*p.variation;}
    var t=1.0-power(1.0-index/f32(s.nodes),1.35);
    if spike {
        if j<=s.pairs {t=0.72*index/f32(s.pairs);}
        else {t=1.0-0.214*power((f32(s.nodes)-index)/below,1.52);}
    }
    let dir=radial(s.angle);
    let bow=sin(PI*t);
    let travel=s.reach*(t+select(0.106,0.31,creeping)*bow);
    var node=shift(s.root,dir,travel,s.height*select(t,power(t,1.52),creeping))+cross(dir,UP)*(s.bend*bow);
    node.x+=p.lean*s.height*t+drift()*t*t*s.scale;
    tube(s.last,node,girth(s,j-1u),girth(s,j),stalk_colour(),4u);
    (*shoot).last=node;

    let a=s.angle+f32(j)*0.5*PI+0.29*(rand()-0.5);
    let size=s.scale*(1.0-select(0.59,1.52,spike)*power(t,4.0))*vary(0.45);
    let flowering=j+s.tiers>s.nodes;
    for(var k=0u;k<2u;k++) {
        let away=a+f32(k)*PI;
        if spike && flowering {
            blade(node,UP,radial(away),0.017*s.scale,0.004,0.009,0.003,leaf_colour(),word(n::BRACT));
        } else {
            foliage(node,away,max(0.19,size),t);
        }
    }
    if flowering {whorl(node,a,s.scale*(1.0-0.3*level*level*level),level,top);}
    return Node(node,a);
}

fn grow_stem(root:vec3f,angle:f32,reach:f32,height:f32) {
    var stem=sprout(root,angle,reach,height,false);
    let chance=number(n::SHOOTS);
    for(var j=1u;j<=stem.nodes;j++) {
        let node=grow_node(&stem,j);
        if chance==0.0 || (j!=3u && !(j==4u && on(n::SHOOTS_TWICE))) {continue;}
        if chance<1.0 {
            let lucky=rand()<chance;
            if !lucky {continue;}
        }
        let tall=(height-node.at.y)*(0.56+0.36*rand());
        var side=sprout(node.at,node.turned+select(PI,0.0,j==3u),0.37*p.spread,tall,true);
        for(var m=1u;m<=side.nodes;m++) {grow_node(&side,m);}
    }
}

fn grow_nettles() {
    let count=begin_layout();
    if count==0u {return;}
    let creeping=on(n::CREEPING);
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let angle=phase+TURN*f32(i)+0.35*rand();
        let radius=p.spread*sqrt((f32(i)+0.13)/f32(count));
        let root=radial(angle)*(radius*select(0.16,0.32,creeping));
        begin_stem(i,root,root+UP*number(n::STATURE));
        if creeping && i>0u {
            // Runners root again where the flowering shoots turn upright.
            let joint=radial(angle+0.18)*(0.19*radius)+UP*0.023;
            tube(vec3f(0.0),joint,0.007,0.006,stalk_colour(),4u);
            tube(joint,root,0.006,0.007,stalk_colour(),4u);
            foliage(joint,angle+0.5*PI,0.66,0.08);
            foliage(joint,angle-0.5*PI,0.66,0.08);
        }
        var height=number(n::STATURE);
        if i>0u {height*=0.63+0.33*rand();}
        grow_stem(root,angle,radius*select(0.32,0.25,creeping)*vary(0.38),height);
    }
    end_layout();
}

// Surfaces ---------------------------------------------------------------------------------

// A toothed leaf. a: its foot and length. b: the way it grows, and half its width. c: how far
// its tip rises, how far it is twisted, and how deep its teeth are.
fn nettle_leaf(q:Piece,row:u32,column:u32) -> Sample {
    let v=f32(row)/number(n::LEAF_ROWS);
    let x=f32(column)/3.0-1.0;
    let narrow=on(n::NARROW);
    let edge=1.0-q.c.z*f32(row%2u);
    let blunt=power(sin(PI*v),select(0.48,0.71,narrow));
    let half=q.b.w*(0.018+blunt*(1.0+select(1.17,0.27,narrow)*(0.5-v)))*edge;

    let length=q.a.w;
    let back=select(0.23*x*x*power(1.0-v,4.0),0.0,narrow || row==0u);
    let curl=(0.23*x+q.c.y*v+number(n::WRINKLE)*sin(34.0*v+4.0*x))*x;
    let pos=shift(q.a.xyz,q.b.xyz,length*(v-back),q.c.x*v+0.19*length*sin(PI*v)+half*curl)
        +cross(q.b.xyz,UP)*(half*x);

    var c=q.colour*(0.75+0.32*v+select(0.05*cos(3.0*f32(row)),0.17,column==3u));
    if on(n::SPOTTED) && v>0.09 && v<0.88 && abs(x)<0.31+0.12*sin(27.0*v) {
        c=mix(c,mix(leaf_colour(),colour_at(n::SILVER),0.71*(1.0-fade())),0.84);
    }
    return Sample(pos,vec2f(f32(column)/6.0,v),c);
}

// The calyx, a cup with five sharp teeth. a: its foot, and the size of the flower. b: its
// axis, and the length of its teeth.
fn nettle_calyx(q:Piece,row:u32,column:u32) -> Sample {
    let tooth=row==2u && column%2u==1u;
    let length=select(select(0.0,0.018,row==2u),q.b.w,tooth);
    let width=select(0.09,0.15+0.016*f32(column%2u)+0.46*length,row>0u);
    let r=q.a.w;
    let foot=q.a.xyz+q.b.xyz*select(0.0,0.43*r,row>0u);
    let pos=foot+q.b.xyz*(length*r)+around(q.b.xyz,0.2*PI*f32(column))*(width*r);
    return Sample(pos,vec2f(0.1*f32(column),0.5*f32(row)),q.colour*(0.74+0.22*f32(row)));
}

// The lower lip. a: the mouth of the flower, and its size. b: the way it opens, and its number
// in the whorl, which moves its spots. `tip` is the colour of the marks.
fn nettle_lip(q:Piece,row:u32,column:u32) -> Sample {
    let clustered=on(n::CLUSTERED);
    let v=f32(row)/select(8.0,5.0,clustered);
    let x=2.0*f32(column)/select(8.0,4.0,clustered)-1.0;
    let r=q.a.w;
    let single=on(n::SPOTS);
    let notch=select(0.0,0.14*power(v,5.0),on(n::NOTCHED) && x==0.0);
    let fall=select(-0.53*v+0.11*v*v*v+0.04*x*x,-0.29*v,single);
    let pos=shift(q.a.xyz,q.b.xyz,r*(0.59*v-notch),r*fall)
        +cross(q.b.xyz,UP)*(x*r*(0.12+0.21*v)*(0.52+0.57*power(sin(PI*v),0.38)));

    let i=f32(column);
    let j=f32(row);
    let streak=on(n::STREAKED) && column%2u==1u && v<0.77;
    var speck=v>0.09 && v<0.81 && sin(13.0*i+3.0*j+q.b.w)*cos(4.0*i+j)>0.35;
    if single {speck=x==0.0 && row==3u;}
    var pigment=select(0.0,0.26,on(n::SPOTTED) && row<6u);
    if streak || speck {pigment=1.0;}
    return Sample(pos,vec2f(0.5*x+0.5,v),mix(q.colour,q.tip,pigment));
}
