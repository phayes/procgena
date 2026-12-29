// Places the pieces of a plant that grows in tiers: opposite leaves on upright stems, with
// flowers in tiers above them. After ProcThreeTree 2.31.0, plants/countries/uk-mints.js. See
// flora/LICENSE-TreeGen.
//
// This draws random numbers in the same order as ProcThreeTree, so that equal seeds give equal
// plants. Lengths are fractions of the plant's height.
import package::flora_common::p;
import package::surface::{PI, UP};
import package::flora_plan_data as d;
import package::flora_plan_data::{word, number, colour_at, state, rand, vary, around, stems};
import package::flora_plants_plan::{next, limb, in_bud, attach, straight, ribbon, bloom, bloom_with, TAU, TURN, STEM, BLADE, FLOWER_STALK};

var<private> tiers:u32;
fn t_number(field:u32) -> f32 {return number(tiers+field);}
fn t_word(field:u32) -> u32 {return word(tiers+field);}
fn stem_colour() -> vec3f {return colour_at(d::PLANT_STEM_COLOUR);}
fn core_colour() -> vec3f {return colour_at(d::PLANT_CORE_COLOUR);}

fn way(a:f32) -> vec3f {return around(UP,a);}
fn beside(at:vec3f,a:f32,reach:f32,rise:f32) -> vec3f {return at+way(a)*reach+UP*rise;}
fn cube(x:f32) -> f32 {return x*x*x;}

// A leaf on its stalk. `rise` is how far its tip is above its foot, compared with its length.
fn leaf_at(node:vec3f,a:f32,leaf:u32,scale:f32,rise:f32) {
    let length=number(leaf+d::TIER_LEAF_LEN)*scale*vary(0.5);
    let width=number(leaf+d::TIER_LEAF_WIDTH)*scale*vary(0.32);
    let stalk=length*number(leaf+d::TIER_LEAF_PETIOLE);
    let foot=beside(node,a,stalk,stalk*number(leaf+d::TIER_LEAF_STAND));
    let girth=0.47*number(d::PLANT_GIRTH)*scale;
    straight(node,foot,girth,0.77*girth,stem_colour(),4u,STEM);

    var colour=colour_at(d::PLANT_LEAF_COLOUR)*(vary(0.93)*number(leaf+d::TIER_LEAF_GAIN));
    colour=mix(colour,core_colour(),number(leaf+d::TIER_LEAF_CORE));
    // Faded leaves hang, but not into the ground.
    let hang=max(-0.81*foot.y,length*(rise-0.31*number(d::PLANT_FADE)));
    ribbon(foot,way(a),UP,length,width,hang,length*number(leaf+d::TIER_LEAF_ARCH),1.85*(rand()-0.5),a,colour,
        word(leaf+d::TIER_LEAF_BLADE),BLADE);
}

// The flowers of one tier. `front` keeps one of them open, in the middle of the plant.
fn tier(node:vec3f,a:f32,level:u32,scale:f32,front:bool) {
    let t=f32(level)/(t_number(d::TIERS_N)-1.0);
    let top=level+1u==u32(t_number(d::TIERS_N));
    let r=t_number(d::TIERS_SIZE)*scale*(1.0-0.31*pow(t,5.0));
    let collar=t_word(d::TIERS_COLLAR);
    if collar!=0u {bloom(node,UP,a,r,collar,true);}

    let side=t_word(d::TIERS_SIDE);
    let chance=t_number(d::TIERS_CLOSED+select(1u,0u,top));
    let low=t_number(d::TIERS_LIFT);
    let more=t_number(d::TIERS_LIFT+1u);
    let flower=t_word(d::TIERS_FLOWER);
    for(var half=0u;half<2u;half++) {
        let turned=a+f32(half)*PI;
        if side==0u {
            let joint=beside(node,turned,0.23*r,0.17*r);
            straight(node,joint,0.077*r,0.068*r,stem_colour(),4u,FLOWER_STALK);
            let facing=select(a+0.5*PI,phase,t_word(d::TIERS_FACING)==1u)+select(-0.24,0.24,half==1u);
            let closed=rand()<chance;
            let grown=r*vary(0.5);
            let lift=low+more*rand();
            bloom_with(joint,UP,facing,grown,flower,!in_bud() && (front || !closed),lift);
            continue;
        }
        for(var k=0u;k<side;k++) {
            let closed=rand()<chance;
            let lift=low+more*rand();
            let angle=turned+(f32(k)-0.5*f32(side-1u))*PI/f32(side)+0.34*(rand()-0.5);
            let grown=r*vary(0.76);
            let kept=front && half==0u && k==side/2u;
            bloom_with(node,UP,angle,grown,flower,!in_bud() && (kept || !closed),lift);
        }
    }
}

// The angle at which the first stem stands, which some flowers all look towards.
var<private> phase:f32;

// A stem, or a side shoot with `lateral`.
struct Shoot {
    root:vec3f, angle:f32,
    reach:f32, height:f32, bend:f32,
    lateral:bool,
    last:vec3f,
}
fn sprout(root:vec3f,angle:f32,reach:f32,height:f32,lateral:bool) -> Shoot {
    return Shoot(root,angle,reach,height,0.14*(0.5-rand()),lateral,root);
}
fn along(s:Shoot,t:f32) -> vec3f {
    let bow=sin(PI*t);
    var at=beside(s.root,s.angle,s.reach*(t+0.22*bow),t*s.height)+way(s.angle+0.5*PI)*(s.bend*bow);
    at.x+=s.height*t*(p.lean+number(d::PLANT_DRIFT)*p.spread*t);
    return at;
}
fn pairs_on(s:Shoot) -> u32 {return select(t_word(d::TIERS_PAIRS),3u,s.lateral);}

// Where the next node of a shoot is.
struct Node {at:vec3f, turned:f32, t:f32}
// Grows a shoot as far as its node `j`, with the leaves and flowers there.
fn grow_node(s:ptr<function,Shoot>,j:u32,first:bool) -> Node {
    let pairs=pairs_on(*s);
    let level=i32(j)-i32(pairs);
    let scale=select(1.0,0.74,(*s).lateral);
    let stature=number(d::PLANT_STATURE);
    let gap=t_number(d::TIERS_GAP);
    var t:f32;
    if level<0 {
        t=stature*(f32(j)+0.42+0.37*rand())/(f32(pairs)+0.54);
    } else {
        t=stature+(1.0-stature)*(f32(level)+select(0.0,gap,level>0))/(t_number(d::TIERS_N)-1.0+gap);
    }
    let at=along(*s,t);
    let girth=number(d::PLANT_GIRTH)*scale*(1.0-0.55*t);
    let dark=level>0 && t_word(d::TIERS_DARK)!=0u;
    straight((*s).last,at,girth,girth,select(stem_colour(),core_colour(),dark),4u,STEM);
    (*s).last=at;

    let turned=(*s).angle+f32(j)*0.5*PI+0.47*rand();
    if level<i32(t_word(d::TIERS_LEAFY)) {
        let leaf=t_word(d::TIERS_LEAF);
        let size=scale*number(leaf+d::TIER_LEAF_SCALE)*(1.0-number(leaf+d::TIER_LEAF_TAPER)*cube(t));
        for(var k=0u;k<2u;k++) {
            let rise=0.29*t-0.24+0.63*(rand()-0.5);
            leaf_at(at,turned+f32(k)*PI,leaf,size,rise);
        }
    }
    if level>=0 {
        let front=first && !(*s).lateral && u32(level)==u32(t_number(d::TIERS_N))/2u;
        tier(at,turned,u32(level),scale,front);
    }
    return Node(at,turned,t);
}

fn has_shoots(i:u32) -> bool {
    // The order is that of `procgena_flora::plan::Shoots`.
    switch t_word(d::TIERS_SHOOTS) {
        case 1u:{return i==0u;}
        case 2u:{return i%2u==0u;}
        case 3u:{return true;}
        default:{return false;}
    }
}
fn grow_shoots(root:vec3f,angle:f32,reach:f32,height:f32,i:u32) {
    let tiers_here=u32(t_number(d::TIERS_N));
    var stem=sprout(root,angle,reach,height,false);
    let pairs=pairs_on(stem);
    for(var j=0u;j<pairs+tiers_here;j++) {
        let node=grow_node(&stem,j,i==0u);
        if !has_shoots(i) || j+3u!=pairs {continue;}
        for(var k=0u;k<2u;k++) {
            let away=0.254*p.spread*vary(0.5);
            let tall=0.79*height*(1.0-node.t)*vary(0.28);
            var side=sprout(node.at,node.turned+f32(k)*PI,away,tall,true);
            for(var m=0u;m<3u+tiers_here;m++) {grow_node(&side,m,false);}
        }
    }
}

fn grow_tiers() {
    state=p.seed;
    next=0u;
    tiers=word(d::PLANT_TIERS);
    let count=word(d::PLANT_STEMS);
    if count==0u {return;}
    phase=TAU*rand();
    let blown=number(d::PLANT_DRIFT)>0.0;
    let girth=number(d::PLANT_GIRTH);
    let rosette=t_word(d::TIERS_ROSETTE);
    let runners=t_word(d::TIERS_RUNNERS)!=0u;
    for(var i=0u;i<count;i++) {
        limb=i;
        let a=phase+f32(i)*TURN+0.31*rand();
        let spread=p.spread*sqrt(f32(i)/f32(count))*select(1.0,0.86,blown);
        let foot=way(a)*(spread*t_number(d::TIERS_FOOT));
        if runners && i>0u {
            let middle=beside(foot,a+PI,0.25*spread,0.029);
            straight(vec3f(0.0),middle,girth,girth,stem_colour(),4u,STEM);
            straight(middle,foot,girth,girth,stem_colour(),4u,STEM);
            leaf_at(middle,a+0.5*PI,t_word(d::TIERS_LEAF),0.47,0.24);
        }
        if rosette!=0u {
            for(var j=0u;j<8u;j++) {
                leaf_at(foot,a+f32(j)*TURN,rosette,1.0-0.046*f32(j),0.031+0.135*f32(j));
            }
        }

        var height=t_number(d::TIERS_HEIGHT);
        if i>0u {height*=0.66+0.32*rand();}
        attach(foot,foot+UP*height);
        grow_shoots(foot,a,spread*t_number(d::TIERS_REACH),height,i);
    }
    stems.pieces=next;
}
