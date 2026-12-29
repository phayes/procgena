// Places flower spikes and bells: bellflowers, foxglove, clary, bugloss, mullein, comfrey,
// gentian and primulas. After ProcThreeTree 2.31.0, plants/countries/cz-spires.js. See
// flora/LICENSE-TreeGen.
//
// This draws random numbers in the same order as ProcThreeTree, so that equal seeds give equal
// plants.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around, Piece, Sample};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, begin_stem, end_layout, radial, shift, turned, flattened, power, tube, bead,
    bead_as, blade, blade_tipped, blade_with, own, Own, Whim, CONE, RIBBED, count_at, buds, dry, drift, leaf_colour, petal_colour,
    core_colour};
import package::flora_plan_values::spires as n;

// Forms, in the order of plan-cz-spires.mjs.
const PATULA=0u;
const PEACH=1u;
const FOXGLOVE=2u;
const CLARY=3u;
const VIPER=4u;
const MULLEIN=5u;
const COMFREY=6u;
const GENTIAN=7u;
const COWSLIP=8u;
const OXLIP=9u;
fn is(form:u32) -> bool {return count_at(n::FORM)==form;}
fn primula() -> bool {return is(COWSLIP) || is(OXLIP);}

fn stalk_colour() -> vec3f {
    return mix(leaf_colour(),colour_at(n::STALK_TINT),select(0.21,0.67,is(MULLEIN)));
}
fn stem(a:vec3f,b:vec3f,w:f32,end:f32) {tube(a,b,w,end,stalk_colour(),select(5u,4u,is(CLARY)));}

// Leaves -----------------------------------------------------------------------------------

// The numbers of these surfaces in `flora_plan_own`.
const SPIRE_LEAF=134u;
const SPIRE_BELL=135u;

fn foliage(base:vec3f,angle:f32,scale:f32,slope:f32) {
    let side=radial(angle);
    let long=number(n::BLADE_LENGTH)*scale*vary(0.48);
    let width=number(n::BLADE_WIDTH)*scale*vary(0.48);
    let rise=long*(slope+0.36*rand());
    let colour=leaf_colour()*vary(1.25);
    let petiole=number(n::PETIOLE);
    let root=shift(base,side,long*petiole,rise*petiole);
    if petiole>0.0 {stem(base,root,width*0.093,width*0.071);}

    let reach=long*(1.0-petiole);
    let lift=rise*(1.0-petiole);
    let gentian=is(GENTIAN);
    let arch=long*select(0.17,0.26,gentian || is(COMFREY));
    if petiole>0.0 || gentian {
        own(SPIRE_LEAF,select(18u,10u,gentian),select(4u,8u,gentian),false,Own(vec4f(root,reach),vec4f(side,width),
            vec4f(lift,arch,angle,0.0),vec4f(0.0),colour,vec3f(0.0),0.0));
        return;
    }
    blade_with(root,UP,side,reach,width,lift,arch,colour,word(n::LEAF),Whim(angle,0.43*sin(angle),false,vec3f(0.0)));
}

// A puckered or pleated leaf with a continuous midrib. a: its foot and length. b: the way it
// grows, and half its width. c: how far its tip rises, how high it arches, and its direction.
fn spire_leaf(q:Piece,row:u32,column:u32) -> Sample {
    let gentian=is(GENTIAN);
    let cols=select(4u,8u,gentian);
    let t=f32(row)/select(18.0,10.0,gentian);
    let u=f32(column)/f32(cols);
    let x=2.0*u-1.0;
    let edge=abs(x);
    let flare=select(select(-0.86,-0.12,gentian),0.97,primula());
    let w=q.b.w*(0.014+power(sin(PI*t),select(0.49,0.83,gentian))*(1.0+flare*(t-0.5)));

    let rib=column*2u==cols || (gentian && column%2u==0u);
    var pleat=0.22*edge+0.091*sin(17.0*t+q.c.z+5.0*x)*edge;
    if gentian {pleat=0.36*x*x+select(0.041,-0.055,rib);}
    let tooth=select(1.0-0.09*edge,1.0,gentian || row%2u==1u);
    let middle=shift(q.a.xyz,q.b.xyz,q.a.w*t,q.c.x*t+4.0*q.c.y*t*(1.0-t));
    var pos=shift(middle,cross(q.b.xyz,UP),w*x*tooth,w*(pleat+0.27*t*x*sin(q.c.z)));
    if is(MULLEIN) || is(CLARY) {pos-=q.b.xyz*(w*edge*power(1.0-t,4.0));}
    let light=0.72+0.39*t+select(0.084*sin(f32(row+column)),0.47,rib);
    return Sample(pos,vec2f(u,t),q.colour*light);
}

// Flowers ----------------------------------------------------------------------------------

// Directions around a bell, starting from its lower side.
struct Ring {across:vec3f, down:vec3f}
fn ring(axis:vec3f) -> Ring {
    let across=unit(cross(axis,UP));
    return Ring(across,cross(axis,across));
}
fn at_angle(r:Ring,a:f32) -> vec3f {return r.across*sin(a)+r.down*cos(a);}

// A bell with pointed lobes. a: its foot, and the size of the flower. b: its axis.
fn spire_bell(q:Piece,row:u32,column:u32) -> Sample {
    let sides=number(n::BELL_SIDES);
    let last=row+1u==count_at(n::RINGS);
    let u=f32(column)/sides;
    let a=TAU*u;
    let z=number(n::RING_AT0+row);
    let ridge=cos(number(n::COUNT)*a);
    let open=is(PATULA) || is(PEACH);

    var h=z;
    var radius=number(n::RING_WIDE0+row)*(1.0+0.05*ridge);
    if last {
        let lobe=power(0.5+0.5*ridge,select(0.68,1.51,is(PATULA) || is(GENTIAN)));
        h+=lobe*(1.0-z);
        radius+=lobe*select(select(0.042,0.083,is(PEACH)),0.38,is(PATULA));
        if is(FOXGLOVE) {h+=0.146*power(cos(a),5.0);}
        if is(VIPER) {h-=0.148*cos(a);}
    }
    let pos=q.a.xyz+q.b.xyz*(h*q.a.w)+at_angle(ring(q.b.xyz),a)*(q.a.w*radius);

    var c=q.colour*(0.65+0.46*z+0.11*ridge);
    if open {c=mix(c,q.tip,0.52*power(1.0-z,3.0));}
    if row==0u {c*=0.44;}
    if is(COMFREY) && last {c=mix(c,q.tip,0.68);}
    return Sample(pos,vec2f(u,z),c);
}

// A point on the wall of a bell, between the ring `index` and the next, for its markings.
fn wall(base:vec3f,axis:vec3f,r:f32,index:u32,a:f32,t:f32) -> vec3f {
    let z=mix(number(n::RING_AT0+index),number(n::RING_AT0+index+1u),t);
    var width=mix(number(n::RING_WIDE0+index),number(n::RING_WIDE0+index+1u),t);
    width*=select(1.0,0.948,is(FOXGLOVE))+0.05*cos(number(n::COUNT)*a);
    return base+axis*(r*z)+at_angle(ring(axis),a)*(width*r);
}

fn bell(base:vec3f,axis:vec3f,r:f32,colour:vec3f) {
    let core=core_colour();
    let sides=ring(axis);
    own(SPIRE_BELL,count_at(n::RINGS)-1u,count_at(n::BELL_SIDES),true,Own(vec4f(base,r),vec4f(axis,0.0),vec4f(0.0),
        vec4f(0.0),colour,core,0.0));
    if is(PATULA) || is(PEACH) {
        let style=base+axis*(r*select(0.77,0.58,is(PATULA)));
        tube(base,style,0.035*r,0.021*r,core,5u);
        for(var i=0u;i<3u;i++) {
            tube(style,style+axis*(r*0.141)+at_angle(sides,TAU*f32(i)/3.0)*(r*0.089),0.025*r,0.018*r,core,4u);
        }
    }
    if is(VIPER) {
        for(var i=0u;i<4u;i++) {
            let side=at_angle(sides,(f32(i)-1.5)*0.88);
            let tip=base+axis*(r*(1.19+0.116*f32(i%2u)))+side*(0.32*r);
            tube(base+axis*(0.12*r),tip,0.019*r,0.012*r,core,4u);
            bead(tip,axis,0.032*r,0.053*r,colour_at(n::ANTHER),4u,2u);
        }
    }
    if is(GENTIAN) {
        let style=base+axis*(0.684*r);
        tube(base,style,0.03*r,0.014*r,colour_at(n::STYLE),4u);
        bead(style,axis,0.044*r,0.071*r,colour_at(n::STIGMA),5u,3u);
        for(var i=0u;i<18u;i++) {
            let at=wall(base,axis,r,1u+i/6u,f32(i)*TURN,0.34+0.32*sin(f32(i)*8.0));
            bead(at,axis,0.016*r,0.025*r,core,4u,2u);
        }
    }
    if is(FOXGLOVE) {
        // Veins that wander along the inside.
        for(var i=-4.0;i<=4.0;i+=1.0) {
            let a=0.361*i;
            var last=wall(base,axis,r,1u,a,0.33+0.21*sin(i));
            for(var j=1u;j<=6u;j++) {
                let bend=0.094*sin(f32(j)*1.94+i*5.0);
                let point=wall(base,axis,r,(j+1u)/2u,a+bend,select(1.0,0.45,j%2u==1u));
                tube(last,point,0.008*r,0.005*r,core,3u);
                last=point;
            }
        }
    }
}

// The flower of clary, with a sickle-shaped upper lip.
fn lips(base:vec3f,axis:vec3f,r:f32,colour:vec3f) {
    let throat=base+axis*(0.41*r);
    let vertical=flattened(UP,axis);
    tube(base,throat,0.08*r,0.137*r,colour,7u);
    tube(throat,throat+axis*(0.054*r),0.137*r,0.019*r,colour*0.55,7u);
    blade(throat+vertical*(0.111*r),vertical,axis,0.531*r,0.172*r,0.169*r,0.307*r,colour,word(n::HOOD_PETAL));
    for(var j=-1.0;j<=1.0;j+=1.0) {
        blade_tipped(throat-vertical*(0.104*r),vertical,turned(axis,vertical,j*0.65),select(0.236,0.421,j==0.0)*r,
            0.134*r,-0.052*r,-0.083*r,colour,word(n::LIP_PETAL),core_colour());
    }
}

// A flower with five spreading petals.
fn open_face(base:vec3f,axis:vec3f,r:f32,colour:vec3f) {
    let mullein=is(MULLEIN);
    let cowslip=is(COWSLIP);
    let core=core_colour();
    let centre=base+axis*(select(0.76,0.19,mullein)*r);
    if mullein {
        tube(base,centre,0.17*r,0.136*r,colour,5u);
    } else {
        // An inflated calyx with green ribs.
        let shoulder=base+axis*(0.375*r);
        let pale=mix(leaf_colour(),colour_at(n::CALYX),select(0.13,0.54,cowslip));
        let width=r*select(0.179,0.287,cowslip);
        tube(base,shoulder,0.086*r,width,pale,5u);
        tube(shoulder,base+axis*(0.624*r),width,0.139*r,pale,5u);
        tube(shoulder,centre,0.098*r,0.144*r,colour,8u);
        for(var i=0u;i<5u;i++) {
            blade(base,around(axis,f32(i)*0.4*PI),axis,0.711*r,0.047*r,0.147*r,width*0.66,leaf_colour(),word(n::SEPAL));
        }
    }
    bead(centre,axis,r*select(0.118,0.213,mullein),0.073*r,core,7u,3u);
    if !mullein {bead(centre+axis*(0.074*r),axis,0.045*r,0.027*r,colour,6u,3u);}

    for(var j=0u;j<5u;j++) {
        let a=f32(j)*TAU/5.0;
        let dir=around(axis,a);
        var long=select(0.59,0.376,cowslip);
        if mullein {long=1.0-0.16*cos(a);}
        blade_with(centre,axis,dir,r*long,r*long*0.472,select(0.114,0.279,cowslip)*r,r*select(-0.018,0.08,mullein),
            colour,word(n::PETAL),Whim(f32(j),0.0,false,vec3f(0.0)));
        if mullein {
            let filament=centre+dir*(0.242*r)+axis*(r*(0.326+0.061*f32(j%2u)));
            tube(centre,filament,0.094*r,0.063*r,core,5u);
            bead(filament,dir,0.062*r,0.084*r,colour_at(n::ORANGE),5u,3u);
        } else if cowslip {
            blade(centre+axis*(0.024*r),axis,dir,0.206*r,0.054*r,0.155*r,-0.018*r,core,word(n::MARK));
        }
    }
}

fn bloom(base:vec3f,axis:vec3f,closed:bool,scale:f32) {
    let r=number(n::SIZE)*vary(0.34)*scale;
    let colour=petal_colour()*vary(0.81);
    let leaf=leaf_colour();
    let bud=closed || buds();
    let belled=count_at(n::RINGS)>0u;
    let calyx=select(select(0.142,0.27,is(MULLEIN)),0.156,primula());
    bead(base-axis*(calyx*r*0.31),axis,calyx*r,calyx*r,leaf,5u,2u);
    if !bud && !dry() && belled {bead(base+axis*(0.151*r),axis,0.149*r,0.046*r,colour*0.41,8u,2u);}
    if belled && !is(VIPER) {
        for(var j=0u;j<5u;j++) {
            blade(base,around(axis,f32(j)*0.4*PI),axis,select(0.28,0.162,is(PEACH))*r,0.072*r,
                select(0.221,0.354,is(GENTIAN) || is(PEACH))*r,0.081*r,leaf,word(n::SEPAL));
        }
    }
    if dry() {
        bead_as(base+axis*(r*0.17),axis,calyx*r,r*0.226,core_colour(),5u,3u,RIBBED);
    } else if bud {
        var shade=mix(colour,leaf,0.32);
        if is(VIPER) {shade=mix(core_colour(),leaf,0.19);}
        bead_as(base+axis*(r*0.27),axis,calyx*r,r*0.363,shade,5u,3u,CONE);
    } else if belled {
        bell(base,axis,r,colour);
    } else if is(CLARY) {
        lips(base,axis,r,colour);
    } else {
        open_face(base,axis,r,colour);
    }
}

// Stems ------------------------------------------------------------------------------------

struct Spire {angle:f32, extent:f32, height:f32, curve:f32}
fn stem_at(s:Spire,t:f32) -> vec3f {
    let bow=sin(PI*t);
    var at=radial(s.angle)*(s.extent*(select(0.159,0.052,primula())+0.391*t+0.087*bow));
    at.y+=s.height*t;
    at+=radial(s.angle+0.5*PI)*(s.curve*bow);
    if drift()>0.0 {at.x=at.x*(1.0-0.26*t)+drift()*t*t;}
    at.x+=p.lean*at.y;
    return at;
}

// Nodding flowers from one point on top of a bare stem.
fn umbel(head:vec3f,angle:f32) {
    let cowslip=is(COWSLIP);
    let count=select(7u,9u,cowslip);
    for(var j=0u;j<count;j++) {
        let t=f32(j)/f32(count-1u);
        let dir=radial(angle+sin(f32(j)*TURN)*select(2.24,1.36,cowslip));
        let elbow=shift(head,dir,0.039,0.064+0.07*t);
        let base=shift(elbow,dir,0.069-0.042*t,0.089*t-0.054);
        stem(head,elbow,0.0054,0.004);
        stem(elbow,base,0.004,0.0034);
        // The capsules stand upright.
        let pitch=select(select(-0.89,-1.45,cowslip)+t*1.69,1.7,dry());
        bloom(base,unit(dir+UP*pitch),j+1u==count,1.0);
    }
}

fn raceme(s:Spire) {
    let spread=is(PATULA);
    let fox=is(FOXGLOVE);
    let count=select(select(5u,6u,spread),13u,fox);
    for(var j=0u;j<count;j++) {
        let i=f32(j);
        let t=i/f32(count-1u);
        let dir=radial(s.angle+select(i*TURN,sin(i*TURN)*1.04,fox)+0.27*sin(5.0*i+s.angle));
        let root=stem_at(s,1.0-(1.0-t)*select(0.351,0.422,spread)*(1.0-0.24*t));
        let reach=select(select(0.061,0.039,fox),0.174-0.132*t,spread)*vary(0.48);
        let lift=select(0.021-0.007*cos(i*5.0),0.271*(1.0-t)+0.018,spread);
        let joint=shift(root,dir,reach*0.49,lift*0.55+select(0.018,-0.009,spread));
        let base=shift(root,dir,reach,lift);
        stem(root,joint,0.002,0.0016);
        stem(joint,base,0.0016,0.0013);
        blade(root,UP,dir,0.046,0.005,0.029,0.009,leaf_colour(),word(n::BRACT));

        var pitch=select(-0.75+0.89*t,-0.98+t*0.61,fox);
        if spread {pitch=0.37+rand();}
        bloom(base,unit(dir+UP*pitch),j+1u==count,1.0-0.13*t);
        if spread && j%2u==0u {
            let fork=radial(s.angle+i*TURN+1.32);
            let tip=shift(joint,fork,0.074,0.113-0.074*t);
            stem(joint,tip,0.0014,0.0014);
            bloom(tip,unit(fork+UP*1.24),j==4u,0.91);
        }
    }
}

// Flowers in the axils of paired leaves.
fn whorls(s:Spire) {
    let gentian=is(GENTIAN);
    let levels=select(7u,3u,gentian);
    for(var j=0u;j<levels;j++) {
        let t=f32(j)/f32(levels-1u);
        let a=s.angle+f32(j)*0.5*PI;
        let root=stem_at(s,1.0-(1.0-t)*select(0.44,0.298,gentian)*(1.0-t*0.32));
        for(var k=0u;k<2u;k++) {
            foliage(root,a+f32(k)*PI,select(0.18-0.09*t,0.53-0.25*t,gentian),0.42);
        }
        let count=select(count_at(n::COUNT),4u,gentian && j<2u);
        for(var i=0u;i<count;i++) {
            let dir=radial(a+TAU*f32(i)/f32(count)+rand()*0.15);
            let base=shift(root,dir,select(0.008,0.028,gentian),0.006);
            stem(root,base,0.0026,0.0026);
            let pitch=select(0.13,1.63,gentian)+rand()*select(0.48,1.09,gentian);
            let closed=!gentian && (j+1u==levels || (i+j*3u)%7u==0u);
            bloom(base,unit(dir+UP*pitch),closed,1.0-0.102*t);
        }
        if gentian && j+1u==levels {bloom(root,unit(UP+radial(a)*0.09),true,1.0);}
    }
}

// Curled sprays that shorten towards the top.
fn coils(s:Spire) {
    let comfrey=is(COMFREY);
    let clusters=select(13u,4u,comfrey);
    let count=select(5u,8u,comfrey);
    let rise=select(0.029,0.082,comfrey);
    for(var i=0u;i<clusters;i++) {
        let t=f32(i)/f32(clusters-1u);
        let a=s.angle+f32(i)*TURN;
        let dir=radial(a);
        let side=cross(dir,UP);
        let root=stem_at(s,1.0-(1.0-t)*select(0.493,0.34,comfrey));
        let long=select(0.067-t*0.042,0.122,comfrey)*(1.0+0.13*sin(a));
        var last=shift(root,dir,long*0.47,rise);
        let girth=select(0.0028,0.004,comfrey);
        stem(root,last,girth,girth);
        foliage(root,a,select(0.35-0.21*t,0.358,comfrey),select(0.74,0.22,comfrey));
        for(var j=0u;j<count;j++) {
            let u=f32(j+1u)/f32(count);
            let joint=shift(root,dir,long*(0.47+0.67*sin(2.18*u)),rise+long*(0.44*u-0.56*u*u));
            stem(last,joint,0.0023,0.0023);
            last=joint;
            let pitch=select(0.76+0.37*cos(f32(j+i)),-2.43,comfrey);
            let axis=unit(shift(dir,side,select(-0.83,0.83,j%2u==1u),pitch));
            let base=joint+axis*select(0.008,0.014,comfrey);
            stem(joint,base,0.0016,0.0016);
            let closed=j+select(2u,3u,comfrey)>=count || (!comfrey && i+1u==clusters);
            bloom(base,axis,closed,1.1-0.35*u);
        }
    }
}

fn spike(s:Spire) {
    for(var j=0u;j<47u;j++) {
        let t=f32(j)/46.0;
        let root=stem_at(s,0.54+0.46*t);
        let dir=radial(s.angle+f32(j)*TURN);
        let base=shift(root,dir,0.014-0.009*t,0.014);
        stem(root,base,0.0021,0.0021);
        bloom(base,unit(dir+UP*(0.21+0.46*t)),t>0.82 || j%4u==0u,1.0);
        bead(base+UP*0.003,dir,0.0046,0.0058,leaf_colour()*1.35,5u,3u);
    }
}

fn stem_leaves(s:Spire) {
    let nodes=count_at(n::NODES);
    let gentian=is(GENTIAN);
    let sage=is(CLARY);
    let pairs=sage || gentian;
    let mullein=is(MULLEIN);
    for(var j=0u;j<nodes;j++) {
        let i=f32(j);
        let t=(i+0.92+0.08*sin(i*TURN+s.angle))/f32(nodes);
        let level=t*select(select(0.57,0.463,mullein),0.386,sage);
        let root=stem_at(s,level);
        let a=s.angle+i*select(TURN,0.5*PI,pairs)+0.21*cos(i+s.angle);
        let scale=select(0.98,0.95,gentian)-select(select(0.49,0.69,mullein),0.28,gentian)*t;
        foliage(root,a,scale,0.06+0.52*t);
        if pairs {foliage(root,a+PI,scale,0.06+0.52*t);}
        if is(COMFREY) {
            // The leaf runs down the stem as a narrow wing.
            let below=stem_at(s,max(0.0,level-0.09))-root;
            blade(root,radial(a),below,1.0,0.002,0.0,0.014*scale,leaf_colour(),word(n::WING));
        }
    }
}

fn grow_spires() {
    let count=begin_layout();
    if count==0u {return;}
    let phase=rand()*TAU;
    for(var i=0u;i<count;i++) {
        var s:Spire;
        s.angle=phase+f32(i)*TURN+0.26*rand();
        s.extent=p.spread*sqrt((f32(i)+0.37)/f32(count));
        s.height=number(n::STATURE)*(select(0.958,0.747,i>0u)+select(0.042,0.25,i>0u)*rand());
        s.curve=0.39*s.extent*p.variation*(2.0*rand()-1.0);
        begin_stem(i,stem_at(s,0.0),stem_at(s,1.0));

        let radius=number(n::GIRTH);
        for(var j=0u;j<8u;j++) {
            let t=f32(j);
            stem(stem_at(s,t/8.0),stem_at(s,(t+1.0)/8.0),radius*(1.0-t/16.0),radius*(1.0-(t+1.0)/16.0));
        }
        if is(VIPER) {
            let bristle=mix(leaf_colour(),colour_at(n::BRISTLE),0.67);
            for(var j=0u;j<74u;j++) {
                let t=f32(j+1u)/75.0;
                let side=radial(s.angle+f32(j)*TURN);
                let start=stem_at(s,t)+side*(radius*(0.84-0.42*t));
                tube(start,shift(start,side,0.004,0.005),0.00093,0.00014,bristle,3u);
            }
        }

        // Primulas have one rosette, at the first stem.
        let basal=select(count_at(n::BASAL),13u,primula() && i==0u);
        for(var j=0u;j<basal;j++) {
            let t=f32(j)/f32(basal);
            foliage(stem_at(s,0.016),s.angle+f32(j)*TURN,1.0-0.29*t,0.012+0.67*t);
        }
        stem_leaves(s);
        if primula() {umbel(stem_at(s,1.0),s.angle);}
        else if is(CLARY) || is(GENTIAN) {whorls(s);}
        else if is(COMFREY) || is(VIPER) {coils(s);}
        else if is(MULLEIN) {spike(s);}
        else {raceme(s);}
    }
    end_layout();
}
