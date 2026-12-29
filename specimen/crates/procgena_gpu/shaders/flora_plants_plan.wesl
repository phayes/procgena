// Places the stems, leaves and flowers of a planned plant. After ProcThreeTree 2.31.0,
// plants/wild-plan.js. See flora/LICENSE-TreeGen.
//
// A single invocation walks through the whole plan, because every random number follows from
// the ones drawn before it. It only notes down pieces, and `flora_plan_surfaces` shapes them.
// Lengths are in metres on a plant of catalogue height until a piece is drawn.
import package::flora_common::{p, bone};
import package::surface::{PI, UP, unit};
import package::flora_plan_data as d;
import package::flora_plan_data::{word, number, colour_at, plan_scale, state, rand, vary, ray, around, plane,
    on_plane, stem_point, Piece, Stem, pieces, stems, STEP};

const TAU=6.28318530717959;
const TURN=2.39996322972865;
// Classes of `flora_rig`.
const STEM=3u;
const BLADE=7u;
const FLOWER=9u;
const FLOWER_STALK=10u;

var<private> next:u32;
var<private> limb:u32;

fn js_round(x:f32) -> f32 {return floor(x+0.5);}
fn in_bud() -> bool {return (word(d::PLANT_FLAGS)&d::IN_BUD)!=0u;}

// Pieces -----------------------------------------------------------------------------------

fn put(piece:Piece) {
    if next<arrayLength(&pieces) {pieces[next]=piece;}
    next++;
}
fn sheet(at:vec3f,dir:vec3f,axis:vec3f,length:f32,width:f32,pitch:f32,droop:f32,roll:f32,colour:vec3f,record:u32,class_of:u32) {
    put(Piece(vec4f(at,length),vec4f(dir,width),vec4f(axis,pitch),vec4f(droop,roll,0.0,0.0),colour,record,d::SHEET,limb,class_of,0u,vec3f(0.0),0.0));
}
fn tube4(a:vec3f,b:vec3f,c:vec3f,e:vec3f,points:u32,r0:f32,r1:f32,colour:vec3f,sides:u32,steps:u32,class_of:u32) {
    put(Piece(vec4f(a,r0),vec4f(b,r1),vec4f(c,0.0),vec4f(e,0.0),colour,points|(sides<<8u)|(steps<<16u),d::TUBE,limb,class_of,0u,vec3f(0.0),0.0));
}
fn tube3(a:vec3f,b:vec3f,c:vec3f,r0:f32,r1:f32,colour:vec3f,sides:u32,steps:u32,class_of:u32) {
    tube4(a,b,c,c,3u,r0,r1,colour,sides,steps,class_of);
}
fn straight(a:vec3f,b:vec3f,r0:f32,r1:f32,colour:vec3f,sides:u32,class_of:u32) {
    tube4(a,b,b,b,2u,r0,r1,colour,sides,1u,class_of);
}
fn twig(a:vec3f,b:vec3f,r0:f32,r1:f32,colour:vec3f) {
    straight(a,b,r0,r1,colour,3u,FLOWER_STALK);
}
fn ribbon(at:vec3f,dir:vec3f,axis:vec3f,length:f32,width:f32,rise:f32,arch:f32,twist:f32,phase:f32,colour:vec3f,record:u32,class_of:u32) {
    put(Piece(vec4f(at,length),vec4f(dir,width),vec4f(axis,rise),vec4f(arch,twist,phase,0.0),colour,record,d::RIBBON,limb,class_of,0u,vec3f(0.0),0.0));
}
// Leaves a flower with its random numbers, and passes over them. `own` is the number that its
// parts may use, see `procgena_flora::plan::Spread::Own`.
fn bloom(at:vec3f,axis:vec3f,spin:f32,size:f32,record:u32,open:bool) {bloom_with(at,axis,spin,size,record,open,0.0);}
fn bloom_with(at:vec3f,axis:vec3f,spin:f32,size:f32,record:u32,open:bool,own:f32) {
    let r=size*number(record+d::FLOWER_R);
    put(Piece(vec4f(at,spin),vec4f(axis,r),vec4f(0.0),vec4f(f32(open),own,0.0,0.0),vec3f(0.0),record,d::FLOWER,limb,FLOWER,state,vec3f(0.0),0.0));
    state+=STEP*word(record+select(d::FLOWER_CLOSED,d::FLOWER_OPEN,open)+2u);
}

// Leaves -----------------------------------------------------------------------------------

// A flat leaf. `pitch` and `stand` can differ from the record's.
fn blade(at:vec3f,dir:vec3f,axis:vec3f,leaf:u32,size:f32,pitch:f32) {
    let colour=colour_at(leaf+d::LEAF_COLOUR)*vary(0.42);
    let rise=pitch+(rand()-0.5)*number(leaf+d::LEAF_STIR);
    let droop=number(leaf+d::LEAF_DROOP)*vary(0.5);
    let roll=(rand()-0.5)*number(leaf+d::LEAF_ROLL);
    sheet(at,dir,axis,number(leaf+d::LEAF_LEN)*size,number(leaf+d::LEAF_WIDTH)*size,rise,droop,roll,colour,
        word(leaf+d::LEAF_SHEET),BLADE);
}
fn usual_pitch(leaf:u32) -> f32 {return number(leaf+d::LEAF_PITCH);}

// The midrib of a compound leaf, with its leaflets.
struct Rachis {
    at:d::Plane,
    leaf:u32,
    size:f32,
    girth:f32,
}
// One leaflet, or one side branch of a leaf that is divided twice. `side` is -1, 0 or 1.
fn pinna(r:Rachis,y:f32,side:f32,grow:f32) {
    let length=r.at.length;
    let root=on_plane(r.at,0.0,y,0.0);
    let ahead=unit(on_plane(r.at,0.0,y+0.02*length,0.0)-root);
    let across=unit(on_plane(r.at,0.02*length,y,0.0)-root);
    let angle=side*number(r.leaf+d::LEAF_ANGLE);
    let dir=unit(ahead*cos(angle)+across*sin(angle));
    let normal=unit(cross(across,ahead));
    let leaflet=word(r.leaf+d::LEAF_LEAFLET);
    let colour=colour_at(r.leaf+d::LEAF_RACHIS_COLOUR);

    if word(r.leaf+d::LEAF_RANK)>1u {
        let tip=root+dir*(length*number(r.leaf+d::LEAF_BRANCH)*grow);
        tube4(root,tip,tip,tip,2u,0.6*r.girth,0.3*r.girth,colour,3u,1u,STEM);
        let inner=word(r.leaf+d::LEAF_INNER);
        let lateral=unit(cross(dir,normal));
        for(var j=1u;j<=inner;j++) {
            let at=mix(root,tip,f32(j)/f32(inner));
            if j==inner {
                blade(at,dir,normal,leaflet,r.size*grow,usual_pitch(leaflet));
                continue;
            }
            for(var s=-1.0;s<=1.0;s+=2.0) {
                blade(at,unit(dir*cos(s)+lateral*sin(s)),normal,leaflet,0.8*r.size*grow,usual_pitch(leaflet));
            }
        }
        return;
    }
    let stalk=number(leaflet+d::LEAF_STALK)*r.size;
    let foot=root+dir*stalk;
    if stalk>0.0 {tube4(root,foot,foot,foot,2u,0.6*r.girth,0.4*r.girth,colour,3u,1u,STEM);}
    blade(foot,dir,normal,leaflet,r.size*grow,usual_pitch(leaflet));
}
fn compound(base:vec3f,a:f32,leaf:u32,size:f32,usual:f32) {
    let length=number(leaf+d::LEAF_LEN)*size;
    let pitch=usual+(rand()-0.5)*0.3;
    let droop=number(leaf+d::LEAF_DROOP)*vary(0.4);
    let roll=(rand()-0.5)*number(leaf+d::LEAF_ROLL);
    let at=plane(base,ray(a),UP,length,pitch,droop,roll);
    let girth=number(leaf+d::LEAF_RACHIS)*sqrt(size);
    tube4(base,on_plane(at,0.0,0.35*length,0.0),on_plane(at,0.0,0.7*length,0.0),on_plane(at,0.0,length,0.0),4u,
        girth,0.5*girth,colour_at(leaf+d::LEAF_RACHIS_COLOUR),4u,5u,STEM);

    let r=Rachis(at,leaf,size,girth);
    if word(leaf+d::LEAF_TERNATE)!=0u {
        pinna(r,0.995*length,-1.0,1.0);
        pinna(r,0.995*length,1.0,1.0);
        pinna(r,length,0.0,1.08);
        return;
    }
    let pairs=word(leaf+d::LEAF_PAIRS);
    let start=number(leaf+d::LEAF_START);
    for(var j=0u;j<pairs;j++) {
        let t=f32(j)/f32(pairs);
        let y=length*(start+(0.96-start)*t);
        let grow=select(0.62+0.55*sin(PI*(0.18+0.72*t)),1.0,word(leaf+d::LEAF_EVEN)!=0u);
        pinna(r,y,-1.0,grow);
        pinna(r,y,1.0,grow);
    }
    pinna(r,length,0.0,1.0);
}
// `lower` turns the leaf towards the ground.
fn leaf_at(base:vec3f,a:f32,leaf:u32,scale:f32,lower:f32) {
    let size=scale*vary(0.34);
    var root=base;
    var pitch=usual_pitch(leaf);
    let petiole=number(leaf+d::LEAF_PETIOLE);
    if petiole>0.0 {
        var l=petiole*size;
        let uneven=number(leaf+d::LEAF_UNEVEN);
        if uneven!=0.0 {l*=vary(uneven);}
        let rise=number(leaf+d::LEAF_STAND)-lower+(rand()-0.5)*number(leaf+d::LEAF_SCATTER);
        let arch=number(leaf+d::LEAF_ARCH);
        let at=plane(base,ray(a),UP,l,rise+arch,2.0*arch,0.0);
        root=on_plane(at,0.0,l,0.0);
        let girth=number(leaf+d::LEAF_GIRTH);
        tube3(base,on_plane(at,0.0,0.5*l,0.0),root,girth,0.7*girth,colour_at(leaf+d::LEAF_STALK_COLOUR),4u,4u,STEM);
    } else {
        pitch-=lower;
    }
    switch word(leaf+d::LEAF_FORM) {
        case d::FAN:{
            let n=word(leaf+d::LEAF_FAN);
            let leaflet=word(leaf+d::LEAF_LEAFLET);
            for(var k=0u;k<n;k++) {
                let turned=f32(k)*TAU/f32(n);
                blade(root,ray(a+turned),UP,leaflet,size*(0.82+0.18*cos(turned)),usual_pitch(leaflet));
            }
        }
        case d::COMPOUND:{compound(root,a,leaf,size,pitch);}
        default:{blade(root,ray(a),UP,leaf,size,pitch);}
    }
}

// Flower heads -----------------------------------------------------------------------------

// The line that carries a head: a stem or a side branch.
struct Path {
    arm:bool, stem:Stem,
    foot:vec3f, middle:vec3f, tip:vec3f,
}
var<private> path:Path;
fn point(t:f32) -> vec3f {
    if !path.arm {return stem_point(path.stem,t);}
    if t<0.5 {return mix(path.foot,path.middle,2.0*t);}
    return mix(path.middle,path.tip,2.0*t-1.0);
}

var<private> head:u32;
fn h(field:u32) -> f32 {return number(head+field);}
fn count(field:u32) -> u32 {return word(head+field);}
fn stalk_colour() -> vec3f {return colour_at(head+d::HEAD_COLOUR);}
// Whether the next flower is open. Uses a random number unless the plant is in bud.
fn opens(closed:f32) -> bool {
    if in_bud() {return false;}
    return rand()>closed;
}
fn flower() -> u32 {return word(head+d::HEAD_FLOWER);}

// Bends a stalk from the stem to its flower. Hanging flowers get a crook.
fn pedicel(node:vec3f,a:f32,length:f32,rise:f32,size:f32,open:bool) {
    let nod=h(d::HEAD_NOD);
    let girth=h(d::HEAD_STALK_GIRTH)*sqrt(size);
    let dir=ray(a);
    var tip:vec3f;
    var axis:vec3f;
    if nod!=0.0 {
        let crown=node+dir*(0.42*length)+UP*(length*(0.8+0.2*rise));
        tip=crown+dir*(0.42*length)-UP*(0.3*nod*length);
        tube4(node,node+dir*(0.14*length)+UP*(0.52*length),crown,tip,4u,girth,0.7*girth,stalk_colour(),4u,8u,FLOWER_STALK);
        axis=unit(dir*h(d::HEAD_FACE)-UP*nod);
    } else {
        tip=node+dir*(length*cos(rise))+UP*(length*sin(rise));
        if length>1e-5 {
            let middle=mix(node,tip,0.5)-UP*(0.09*length);
            if length<0.009 {
                tube3(node,middle,tip,girth,0.75*girth,stalk_colour(),3u,1u,FLOWER_STALK);
            } else {
                tube3(node,middle,tip,girth,0.75*girth,stalk_colour(),4u,3u,FLOWER_STALK);
            }
        }
        let tilt=select(rise,h(d::HEAD_TILT),count(d::HEAD_TILTED)!=0u);
        axis=unit(dir*cos(tilt)+UP*sin(tilt));
    }
    bloom(tip,axis,a,size,flower(),open);
}

fn single(line:vec3f,a:f32,size:f32) {
    var top=point(1.0);
    var axis:vec3f;
    let nod=h(d::HEAD_NOD);
    if nod!=0.0 {
        let l=h(d::HEAD_CROOK);
        let crown=top+ray(a)*(0.5*l)+UP*(0.7*l);
        let end=top+ray(a)*(1.15*l)+UP*(l*(0.7-0.7*nod));
        let girth=number(d::PLANT_GIRTH);
        tube3(top,crown,end,0.7*girth,0.55*girth,colour_at(head+d::HEAD_CROOK_COLOUR),5u,7u,FLOWER_STALK);
        top=end;
        axis=unit(ray(a)*h(d::HEAD_FACE)-UP*nod);
    } else {
        axis=unit(line+ray(a)*(h(d::HEAD_LEAN)*vary(1.1)));
    }
    bloom(top,axis,rand()*6.28,size,flower(),!in_bud());
}

fn umbel(node:vec3f,axis:vec3f,a:f32,size:f32,closed:f32) {
    let even=count(d::HEAD_EVEN)!=0u;
    var n=h(d::HEAD_N);
    if !even {n*=vary(0.25);}
    n=js_round(n);
    let hub=h(d::HEAD_HUB)*size;
    if hub>0.0 {
        put(Piece(vec4f(node,hub),vec4f(axis,0.0),vec4f(0.0),vec4f(0.0),stalk_colour(),0u,d::KNOB,limb,FLOWER_STALK,0u,vec3f(0.0),0.0));
    }
    let bracts=count(d::HEAD_BRACTS);
    if bracts!=0u {bloom(node,axis,a,size,bracts,true);}

    let low=h(d::HEAD_LOW);
    let sag=h(d::HEAD_SAG);
    let girth=h(d::HEAD_GIRTH);
    for(var k=0u;k<u32(n);k++) {
        let t=(f32(k)+0.5)/n;
        let tilt=low+(1.0-low)*pow(1.0-t,h(d::HEAD_PACK));
        let e=0.5*PI*tilt;
        let dir=unit(around(axis,a+f32(k)*TURN)*cos(e)+axis*sin(e));
        let l=h(d::HEAD_REACH)*size*vary(h(d::HEAD_LOOSE));
        var tip=node+dir*l;
        var face=dir;
        if sag!=0.0 {
            tip.y-=sag*l*(1.0-tilt);
            face=unit(dir-UP*sag);
        } else {
            face=unit(dir+axis*h(d::HEAD_UP));
        }
        if count(d::HEAD_STALKLESS)==0u {
            let middle=mix(node,tip,0.5)+UP*(l*select(-0.04,0.18,sag!=0.0));
            tube3(node,middle,tip,girth,0.7*girth,stalk_colour(),3u,select(2u,4u,sag!=0.0),FLOWER_STALK);
        }
        let grown=size*vary(0.2);
        bloom(tip,face,a+f32(k),grown,flower(),opens(closed));
    }
}

fn raceme(a:f32,size:f32) {
    let n=u32(max(2.0,js_round(h(d::HEAD_N)*(0.5+0.5*size)*vary(0.15))));
    let from_t=h(d::HEAD_FROM);
    let whorl=count(d::HEAD_WHORL);
    let one_sided=h(d::HEAD_ONE_SIDED);
    let bract=count(d::HEAD_BRACT);
    for(var k=0u;k<n;k++) {
        var t=f32(k)/f32(n);
        if whorl>1u {t=f32(k/whorl)/f32((n+whorl-1u)/whorl);}
        let node=point(from_t+(1.0-from_t)*select(pow(t,0.88),t,count(d::HEAD_EVEN)!=0u));
        var angle=a+f32(k)*TURN;
        if one_sided!=0.0 {
            angle=a+select(-1.0,1.0,k%2u==1u)*one_sided*rand();
        } else if whorl>1u {
            angle=a+f32(k%whorl)*TAU/f32(whorl)+f32(k/whorl)*0.7+0.25*rand();
        }
        let bud=t>1.0-h(d::HEAD_BUDS) || in_bud();
        let grow=size*(1.0-h(d::HEAD_TAPER)*t)*select(1.0,0.8-0.4*max(0.0,t-0.7),bud);
        if bract!=0u {blade(node,ray(angle),UP,bract,size*(1.0-0.6*t),usual_pitch(bract));}
        let length=h(d::HEAD_LEN)*size*(1.0-h(d::HEAD_SHRINK)*t)*vary(0.3);
        pedicel(node,angle,length,select(h(d::HEAD_RISE),h(d::HEAD_BUD_RISE),bud),grow,!bud);
    }
}

// Stalks of different lengths that all reach the same flat or gently domed top.
fn corymb(a:f32,size:f32) {
    let top=point(1.0);
    let arms=count(d::HEAD_ARMS);
    let n=u32(h(d::HEAD_N));
    let reach=h(d::HEAD_REACH)*size;
    let cluster=h(d::HEAD_CLUSTER)*size;
    let girth=h(d::HEAD_GIRTH);
    for(var k=0u;k<arms;k++) {
        let t=sqrt((f32(k)+0.4)/f32(arms));
        let angle=a+f32(k)*TURN;
        let node=point(1.0-h(d::HEAD_DEPTH)*t);
        let out=reach*t*vary(0.25);
        let hub=top+ray(angle)*out+UP*(reach*(h(d::HEAD_LIFT)-h(d::HEAD_DOME)*t*t)*vary(0.12));
        let middle=node+ray(angle)*(0.42*t*distance(node,hub))+UP*(0.4*(hub.y-node.y));
        tube3(node,middle,hub,girth,0.7*girth,stalk_colour(),4u,3u,FLOWER_STALK);
        for(var j=0u;j<n;j++) {
            let q=sqrt((f32(j)+0.3)/f32(n));
            let b=angle+f32(j)*TURN;
            let round=select(q,q*q,count(d::HEAD_BULGES)!=0u);
            let tip=hub+ray(b)*(cluster*q)+UP*(cluster*(0.75-h(d::HEAD_BULGE)*round)*vary(0.2));
            twig(hub,tip,0.55*girth,0.4*girth,stalk_colour());
            let axis=unit(ray(b)*(h(d::HEAD_TILT)*vary(1.0))+UP);
            let grown=size*vary(0.2);
            bloom(tip,axis,b,grown,flower(),opens(h(d::HEAD_CLOSED)));
        }
    }
}

// An umbel whose stalks each carry a small flat umbel.
fn double_umbel(axis:vec3f,a:f32,size:f32) {
    let node=point(1.0);
    let n=u32(max(3.0,js_round(f32(count(d::HEAD_ARMS))*(0.45+0.55*size))));
    let bracts=count(d::HEAD_BRACTS);
    if bracts!=0u {bloom(node,axis,a,1.0,bracts,true);}
    let small=u32(h(d::HEAD_N));
    let reach=h(d::HEAD_REACH)*size;
    let cluster=h(d::HEAD_CLUSTER)*size;
    let girth=h(d::HEAD_GIRTH);
    let radiate=h(d::HEAD_RADIATE);
    for(var k=0u;k<n;k++) {
        let t=sqrt((f32(k)+0.35)/f32(n));
        let tilt=t*h(d::HEAD_OPEN)*select(1.0,0.5,in_bud());
        let away=around(axis,a+f32(k)*TURN);
        let tip=node+(away*sin(tilt)+axis*cos(tilt))*(reach*(1.0+h(d::HEAD_FLAT)*(1.0/cos(tilt)-1.0))*vary(0.1));
        tube3(node,mix(node,tip,0.5)-axis*(0.05*reach),tip,girth,0.6*girth,stalk_colour(),3u,2u,FLOWER_STALK);
        let face=unit(axis+away*(0.35*t));
        for(var j=0u;j<small;j++) {
            let q=sqrt((f32(j)+0.2)/f32(small));
            let out=around(face,f32(j)*TURN+f32(k));
            let at=tip+out*(cluster*q)+face*(cluster*(0.55-0.25*q*q));
            if j%2u==0u {twig(tip,at,0.45*girth,0.35*girth,stalk_colour());}
            bloom(at,unit(face+out*(0.35*q)),f32(j),size*vary(0.2),flower(),!in_bud());
            // Large cleft petals look outwards from the edge.
            if radiate>0.0 && t>0.68 && q>0.55 && dot(out,away)>0.25 && !in_bud() {
                let record=count(d::HEAD_RADIATE_SHEET);
                sheet(at,out,face,radiate*size*vary(0.2),radiate*size*number(record+d::SHEET_W),0.2,0.25,0.0,
                    colour_at(d::PLANT_PETAL_COLOUR),record,FLOWER);
            }
        }
    }
}

fn cyme(a:f32,size:f32) {
    let n=u32(max(1.0,js_round(h(d::HEAD_N)*vary(0.3))));
    for(var k=0u;k<n;k++) {
        let angle=a+f32(k)*TAU/f32(n)+0.6*rand();
        let node=point(1.0-h(d::HEAD_STAGGER)*f32(k));
        let length=h(d::HEAD_LEN)*size*vary(0.5)*select(1.0,0.7,k==0u);
        let rise=h(d::HEAD_RISE)+select(0.0,0.4,k==0u);
        let grown=size*vary(0.15);
        var open=!in_bud();
        if open && k>1u {open=rand()>h(d::HEAD_CLOSED);}
        pedicel(node,angle,length,rise,grown,open);
    }
}

// The point at `q` of an arm of a panicle that bends over under its own weight.
fn bough(node:vec3f,angle:f32,l:f32,e:f32,fall:f32,q:f32) -> vec3f {
    return node+ray(angle)*(l*cos(e)*q)+UP*(l*(sin(e)*q-fall*q*q));
}
fn panicle(a:f32,size:f32) {
    let arms=count(d::HEAD_ARMS);
    let from_t=h(d::HEAD_FROM);
    let stir=h(d::HEAD_STIR);
    let girth=h(d::HEAD_GIRTH);
    let bare=h(d::HEAD_BARE);
    for(var k=0u;k<arms;k++) {
        let t=f32(k)/f32(arms);
        var place=t;
        if stir!=0.0 {place=saturate(t+stir*(rand()-0.5)/f32(arms));}
        let node=point(from_t+(1.0-from_t)*place);
        let angle=a+f32(k)*TURN;
        let l=h(d::HEAD_REACH)*size*(1.0-h(d::HEAD_TAPER)*t)*vary(0.3);
        var e=h(d::HEAD_RISE);
        if stir!=0.0 {e*=vary(stir);}

        // The arm, which may arch.
        let falls=h(d::HEAD_FALL)!=0.0;
        let fall=h(d::HEAD_FALL)*(1.0-0.8*t);
        let tip=bough(node,angle,l,e,fall,1.0);
        if falls {
            tube4(node,bough(node,angle,l,e,fall,0.33),bough(node,angle,l,e,fall,0.67),tip,4u,girth,0.6*girth,
                stalk_colour(),4u,4u,FLOWER_STALK);
        } else {
            let middle=mix(node,tip,0.5)+UP*(l*select(-0.06,0.12,h(d::HEAD_SAG)!=0.0));
            tube3(node,middle,tip,girth,0.6*girth,stalk_colour(),4u,4u,FLOWER_STALK);
        }

        let m=u32(max(1.0,js_round(h(d::HEAD_N)*(1.0-0.4*t))));
        for(var j=0u;j<m;j++) {
            let last=j==m-1u;
            let u=select(bare+(1.0-bare)*(f32(j)+1.0)/f32(m),1.0,m==1u);
            var at=mix(node,tip,u);
            if falls {at=bough(node,angle,l,e,fall,u);}
            let length=h(d::HEAD_LEN)*size*select(1.0,0.3,last)*vary(0.4);
            let grown=size*vary(0.15);
            pedicel(at,angle+select(2.4*f32(j),0.0,last),length,h(d::HEAD_LIFT),grown,opens(h(d::HEAD_CLOSED)));
        }
    }
}

// Upright flowers at the tip and among the top leaves.
fn crown(axis:vec3f,a:f32,size:f32) {
    for(var k=0u;k<6u;k++) {
        let b=a+f32(k)*2.4;
        let at=point(select(0.89,1.0,k<3u))+ray(b)*0.006;
        let lean=unit(ray(b)*select(0.42,0.08,k==0u)+axis);
        bloom(at,lean,b,size*(0.85+0.25*rand()),flower(),!in_bud() && k!=4u);
    }
}

// Crowded umbels on stout stalks from the top leaf axils. The leafy tip grows on.
fn axils(a:f32,size:f32) {
    for(var k=0u;k<5u;k++) {
        let node=point(0.955-0.07*f32(k));
        let b=a+0.8+f32(k)*2.2;
        let length=0.05+0.007*f32(k);
        let tip=node+ray(b)*(0.8*length)+UP*(0.62*length);
        tube3(node,node+ray(b)*(0.36*length)+UP*(0.46*length),tip,0.0019,0.0015,stalk_colour(),4u,4u,FLOWER_STALK);
        let axis=unit(ray(b)*0.75+UP*select(0.15,0.65,k==0u));
        umbel(tip,axis,b,size,select(0.06,0.4,k==0u));
    }
}

// Rising arms of different lengths, each with dense clusters at several heights. The outer
// arms often overtop the middle. Their stalks are paler than the stem.
fn froth(a:f32,size:f32) {
    let arms=8u;
    let colour=mix(stalk_colour(),vec3f(0.545724461,0.577580440,0.246201327),0.6);
    for(var k=0u;k<arms;k++) {
        let node=point(1.0-0.115*f32(k)/f32(arms));
        let b=a+f32(k)*2.4;
        var l=0.05*size;
        var e=1.45;
        if k>0u {
            l=(0.065+0.08*rand())*size;
            e=0.4+0.65*rand();
        }
        let out=ray(b)*(l*cos(e));
        let rise=UP*(l*sin(e));
        tube3(node,node+0.5*out+rise*pow(0.5,1.3),node+out+rise,0.0013,0.0008,colour,4u,4u,FLOWER_STALK);
        for(var j=0u;j<4u;j++) {
            let c=b+f32(j)*2.4;
            let t=1.0-0.2*f32(j);
            let fork=node+out*t+rise*pow(t,1.3);
            var hub=fork;
            if j>0u {
                let away=(0.016+0.012*rand())*size;
                hub+=ray(c)*away+UP*(0.55*away);
                twig(fork,hub,0.0007,0.0005,colour);
            }
            let ball=0.0175*size*vary(0.5);
            for(var m=0u;m<11u;m++) {
                let y=1.0-1.15*(f32(m)+0.5)/11.0;
                let dir=ray(c+f32(m)*2.4)*sqrt(1.0-y*y)+UP*y;
                let at=hub+dir*(ball*vary(0.35));
                let grown=pow(size,0.3)*vary(0.3);
                bloom(at,unit(dir+UP*0.7),f32(m),grown,flower(),opens(select(0.08,0.43,j==0u)));
            }
        }
    }
}

// A cone of short twigs that carries on the line of an arching stem.
fn plume(axis:vec3f,a:f32,size:f32) {
    let foot=point(0.985);
    let way=unit(axis*0.8+UP*0.75);
    let long=0.115*size;
    let colour=colour_at(d::PLANT_LEAF_COLOUR);
    tube3(foot,foot+way*(0.5*long)+UP*(0.025*long),foot+way*long+UP*(0.1*long),0.0017,0.0007,colour,5u,4u,FLOWER_STALK);
    for(var k=0u;k<20u;k++) {
        let t=0.1+0.9*f32(k)/20.0;
        let ring=around(way,a+f32(k)*2.4);
        let reach=0.05*size*(1.0-0.86*t)*(0.8+0.4*rand());
        let node=foot+way*(long*t)+UP*(0.1*long*t*t);
        let tip=node+ring*reach+way*(0.75*reach);
        twig(node,tip,0.0007,0.0004,colour);
        let n=u32(max(2.0,js_round(11.0*(1.0-0.72*t))));
        for(var j=0u;j<n;j++) {
            let out=unit(around(way,f32(j)*2.4+f32(k))*0.8+ring*0.5+UP*0.3);
            let spot=mix(node,tip,0.25+0.75*(f32(j)+1.0)/f32(n))+out*0.0045;
            bloom(spot,out,f32(j),size*(0.85+0.3*rand()),flower(),opens(0.06));
        }
    }
}

fn pulpit(a:f32,size:f32) {
    let base=point(1.0);
    let front=ray(0.3*sin(a)+0.6);
    let colour=colour_at(d::PLANT_PETAL_COLOUR);
    for(var kind=d::SPATHE;kind<=d::HOOD;kind++) {
        put(Piece(vec4f(base,size),vec4f(front,0.0),vec4f(0.0),vec4f(0.0),colour,0u,kind,limb,FLOWER,0u,vec3f(0.0),0.0));
    }
    bloom(base,UP,0.0,size,flower(),true);
}

fn grow_head(record:u32,axis:vec3f,a:f32,size:f32) {
    head=record;
    // The order is that of `procgena_flora::plan::HeadType`.
    switch word(record+d::HEAD_TYPE) {
        case 0u:{single(axis,a,size);}
        case 1u:{umbel(point(1.0),axis,a,size,h(d::HEAD_CLOSED));}
        case 2u:{raceme(a,size);}
        case 3u:{corymb(a,size);}
        case 4u:{double_umbel(axis,a,size);}
        case 5u:{cyme(a,size);}
        case 6u:{panicle(a,size);}
        case 7u:{
            // Which ones are closed depends on their angle, so no random number is used.
            let open=sin(7.0*a)<=cos(PI*h(d::HEAD_BUDS));
            bloom(point(1.0),axis,a,size,flower(),open && !in_bud());
        }
        case 8u:{crown(axis,a,size);}
        case 9u:{axils(a,size);}
        case 10u:{froth(a,size);}
        case 11u:{plume(axis,a,size);}
        case 12u:{pulpit(a,size);}
        case 13u:{
            for(var k=0u;k<count(d::HEAD_STATIONS_COUNT);k++) {
                bloom(point(number(count(d::HEAD_STATIONS)+k)),UP,6.28*rand(),1.0,flower(),!in_bud());
            }
        }
        default:{}
    }
}

// The plant --------------------------------------------------------------------------------

fn attach(from_at:vec3f,to_at:vec3f) {
    var foot=plan_scale()*from_at;
    var tip=plan_scale()*to_at;
    if d::is_stretched() {
        foot=d::stretched(foot);
        tip=d::stretched(tip);
    }
    bone(limb+1u,0u,3u,foot,tip,vec3f(0.0),distance(foot,tip),0.0);
}

fn grow_basal(phase:f32,root:f32) {
    for(var k=0u;k<word(d::PLANT_BASAL_COUNT);k++) {
        let tuft=word(d::PLANT_BASAL)+k*d::BASAL_WORDS;
        let n=word(tuft+d::BASAL_N);
        let crowns=word(tuft+d::BASAL_CROWNS);
        let leaf=word(tuft+d::BASAL_LEAF);
        for(var i=0u;i<n;i++) {
            let a=phase+f32(k)+f32(i)*TURN+0.25*rand();
            let c=i%crowns;
            var at=vec3f(0.0);
            if crowns>1u {at=ray(phase+f32(c)*TURN)*(1.6*root*sqrt(f32(c)/f32(crowns)));}
            // Outer leaves lie lower than the young ones in the middle.
            let age=1.0-f32(i)/f32(n);
            at+=ray(a)*(number(tuft+d::BASAL_RING)*age);
            at.y=number(tuft+d::BASAL_LIFT);
            let reach=number(leaf+d::LEAF_PETIOLE)+number(leaf+d::LEAF_LEN);
            attach(at,at+unit(ray(a)+UP)*reach);
            leaf_at(at,a,leaf,0.72+0.34*age,number(tuft+d::BASAL_FAN)*(age-0.5));
            limb++;
        }
    }
}

fn grow_leaves(stem:Stem,a:f32) {
    for(var k=0u;k<word(d::PLANT_LEAVES_COUNT);k++) {
        let rank=word(d::PLANT_LEAVES)+k*d::RANK_WORDS;
        let n=word(rank+d::RANK_N);
        let whorl=word(rank+d::RANK_WHORL);
        let low=number(rank+d::RANK_FROM);
        let jitter=number(rank+d::RANK_JITTER);
        let ranked=number(rank+d::RANK_RANKED);
        for(var j=0u;j<n;j++) {
            var step=(number(rank+d::RANK_TO)-low)*f32(j)/f32(max(1u,n-1u));
            if jitter!=0.0 {step*=1.0-jitter*rand();}
            let size=1.0-number(rank+d::RANK_TAPER)*step/max(0.01,1.0-low);
            var turned=f32(k)+f32(j)*select(TURN,0.5*PI,whorl==2u);
            if ranked!=0.0 {turned=select(-ranked,ranked,j%2u==1u);}
            turned+=number(rank+d::RANK_TWIST)*f32(j);
            for(var m=0u;m<whorl;m++) {
                let angle=a+turned+f32(m)*TAU/f32(whorl)+0.2*rand();
                leaf_at(stem_point(stem,low+step),angle,word(rank+d::RANK_LEAF),size,0.0);
            }
        }
    }
}

fn grow_arms(arms:u32,stem:Stem,a:f32) {
    let n=word(arms+d::ARMS_N);
    let e=number(arms+d::ARMS_RISE);
    let pair=word(arms+d::ARMS_PAIR)!=0u;
    let girth=number(d::PLANT_GIRTH);
    for(var j=0u;j<n;j++) {
        let low=number(arms+d::ARMS_FROM);
        let node=stem_point(stem,low+(number(arms+d::ARMS_TO)-low)*f32(j)/f32(max(1u,n-1u)));
        var angle=a+f32(j)*TURN;
        if pair {angle=a+f32(j)*PI+f32(j/2u)*0.5*PI;}
        angle+=0.3*rand();
        let l=number(arms+d::ARMS_LEN)*(1.0-number(arms+d::ARMS_TAPER)*f32(j)/f32(n))*vary(0.35);
        let tip=node+ray(angle)*(l*cos(e))+UP*(l*sin(e));
        let middle=node+ray(angle)*(0.62*l*cos(e))+UP*(0.42*l*sin(e));
        tube3(node,middle,tip,0.62*girth,0.4*girth,colour_at(d::PLANT_STEM_COLOUR),5u,5u,STEM);
        path=Path(true,stem,node,middle,tip);

        let leaves=word(arms+d::ARMS_LEAVES);
        let leaf=word(arms+d::ARMS_LEAF);
        for(var k=0u;k<leaves;k++) {
            leaf_at(point(0.2+0.6*f32(k)/f32(leaves)),angle+1.6+f32(k)*PI,leaf,0.5,0.0);
        }
        if leaves>0u {leaf_at(node,angle,leaf,0.62,0.0);}
        grow_head(word(d::PLANT_ARM_HEAD),unit(ray(angle)*(0.6*cos(e))+UP*sin(e)),angle,number(arms+d::ARMS_SIZE));
    }
}

fn grow_plan() {
    state=p.seed;
    next=0u;
    let height=number(d::PLANT_HEIGHT);
    let count=word(d::PLANT_STEMS);
    if count==0u {return;}
    let wide=height*p.spread;
    let phase=rand()*TAU;
    let root=number(d::PLANT_ROOT)*wide;
    let splay=number(d::PLANT_SPLAY)*wide;
    limb=count;
    grow_basal(phase,root);

    for(var i=0u;i<count;i++) {
        limb=i;
        let a=phase+f32(i)*TURN+0.3*rand();
        let q=sqrt((f32(i)+0.3)/f32(count));
        var tall=height*number(d::PLANT_STATURE);
        if i>0u {tall*=1.0-number(d::PLANT_UNEVEN)*rand();}
        let bow=(rand()-0.5)*number(d::PLANT_BOW)*tall;
        let stem=Stem(ray(a)*(root*q),splay*q*vary(0.3),ray(a),bow,ray(a+0.5*PI),tall,f32(i));
        stems.list[i]=stem;
        let girth=number(d::PLANT_GIRTH);
        put(Piece(vec4f(girth,girth*number(d::PLANT_FINE),0.0,0.0),vec4f(0.0),vec4f(0.0),vec4f(0.0),
            colour_at(d::PLANT_STEM_COLOUR),i,d::STEM,limb,STEM,0u,vec3f(0.0),0.0));
        attach(stem_point(stem,0.0),stem_point(stem,1.0));
        grow_leaves(stem,a);

        let sterile=word(d::PLANT_STERILE);
        let top=word(d::PLANT_HEAD);
        if top==0u || (sterile>0u && i%max(sterile,1u)==sterile-1u) {continue;}
        if word(d::PLANT_ARMS)!=0u {grow_arms(word(d::PLANT_ARMS),stem,a);}
        path=Path(false,stem,vec3f(0.0),vec3f(0.0),vec3f(0.0));
        grow_head(top,unit(stem_point(stem,1.0)-stem_point(stem,0.98)),a,1.0);
    }
    stems.pieces=next;
}
