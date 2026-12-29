// Places flowers of glades and banks: pinks, creeping buttercup and cinquefoil, columbine,
// pasque flower and spurge. After ProcThreeTree 2.31.0, plants/countries/cz-glades.js. See
// flora/LICENSE-TreeGen.
//
// This draws random numbers in the same order as ProcThreeTree, so that equal seeds give equal
// plants.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around, Piece, Sample};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, begin_stem, end_layout, radial, shift, turned, power, tube, bead, bead_as,
    blade, blade_tipped, blade_twisted, own, Own, RIBBED, count_at, buds, gone_over, drift, fade, leaf_colour, petal_colour,
    core_colour};
import package::flora_plan_values::glades as n;

// Forms, in the order of plan-cz-glades.mjs.
const CLUSTERED=0u;
const MAIDEN=1u;
const BUTTERCUP=2u;
const CINQUEFOIL=3u;
const COLUMBINE=4u;
const PASQUE=5u;
const SPURGE=6u;
fn is(form:u32) -> bool {return count_at(n::FORM)==form;}
fn is_pink() -> bool {return is(CLUSTERED) || is(MAIDEN);}
fn is_runner() -> bool {return is(BUTTERCUP) || is(CINQUEFOIL);}

fn stem_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STALK_TINT),0.32);}
fn straw() -> vec3f {return colour_at(n::STRAW);}
fn silk() -> vec3f {return colour_at(n::SILK);}
fn some() -> f32 {return vary(0.52);}
fn stalk(a:vec3f,b:vec3f,r:f32) {stalk_to(a,b,r,0.76*r);}
fn stalk_to(a:vec3f,b:vec3f,r:f32,end:f32) {tube(a,b,r,end,stem_colour(),5u);}

// Surfaces ---------------------------------------------------------------------------------

// The numbers of these surfaces in `flora_plan_own`.
const LOBED_FAN=142u;
const GLADE_PETAL=143u;
const SPUR=144u;
const PASQUE_TEPAL=145u;

fn glade_sample(q:Piece,row:u32,column:u32) -> Sample {
    let t=f32(row)/f32(q.data&255u);
    let u=f32(column)/f32((q.data>>8u)&255u);
    let uv=vec2f(u,t);
    let x=2.0*u-1.0;
    switch q.data>>24u {
        case LOBED_FAN:{return lobed_fan(q,t,x,column,uv);}
        case GLADE_PETAL:{return glade_petal(q,t,x,row,column,uv);}
        case SPUR:{return spur(q,t,x,uv);}
        default:{return pasque_tepal(q,t,x,column,uv);}
    }
}

// A leaflet with three scalloped lobes. a: its foot, and its scale. b: its direction, how steep
// it is, the angle it spans on each side, and how deep it is cut.
fn lobed_fan(q:Piece,t:f32,x:f32,column:u32,uv:vec2f) -> Sample {
    let scale=q.a.w;
    let steps=select(6u,8u,is_runner());
    let a=x*q.b.z;
    let wave=cos(x*PI*3.0);
    let cut=0.5*(1.0-wave);
    var tooth=0.0;
    if is_runner() {tooth=0.085*f32(column%2u)+select(0.0,0.15,column%4u==2u);}
    let reach=scale*(0.012+t)*(1.0-q.b.w*cut*cut-tooth)*(1.0-0.26*x*x*x*x*x*x);
    let y=number(n::BLADE_LENGTH)*reach*(cos(a)+0.17*sin(a)*sin(a));
    let z=number(n::BLADE_WIDTH)*reach*sin(a);
    var pos=shift(q.a.xyz,radial(q.b.x),y,q.b.y*y+z*0.45*sin(7.0*q.b.x))+radial(q.b.x+0.5*PI)*z;
    pos.y+=number(n::BLADE_LENGTH)*scale*(0.17*sin(PI*t)+0.067*t*wave);
    let light=0.74+0.29*t+0.13*wave+select(0.0,0.24,column%steps==steps/2u);
    return Sample(pos,uv,q.colour*light);
}

// A petal of a pink, buttercup or cinquefoil. a: the middle of the flower, and its size. b: its
// axis, and the angle of the petal. c: the direction of the flower, and the number of the petal.
fn glade_petal(q:Piece,t:f32,x:f32,row:u32,column:u32,uv:vec2f) -> Sample {
    let r=q.a.w;
    let a=q.b.w;
    let index=u32(q.c.y);
    let pink=is_pink();
    let maiden=is(MAIDEN);
    let cinquefoil=is(CINQUEFOIL);

    let size=1.0+0.05*sin(3.0*a+q.c.x);
    var edge=0.353*x*x;
    if pink {edge=0.216*x*x+f32(column%2u)*(0.105+0.03*cos(7.0*x));}
    if cinquefoil {edge+=0.224*(1.0-abs(x))*(1.0-abs(x));}
    let cube=t*t*t;
    let reach=t*(size-edge*cube);
    let span=select(0.523,0.474,pink)*x*(0.025+t*(1.32-0.47*cube));
    let lift=select(0.17,0.48,is(BUTTERCUP))+0.13*x*x+0.033*cos(a+9.0*x)+0.083*sin(PI*t+a)+0.056*x
        -select(0.0,0.57*t,fade()>0.0);
    let pos=q.a.xyz+around(q.b.xyz,a)*(r*reach)+around(q.b.xyz,a+0.5*PI)*(r*span)+q.b.xyz*(r*t*lift);

    var c=q.colour*(0.61+0.47*t+0.115*cos(16.0*x)-0.16*x*x);
    let low=1.0-t;
    if pink {
        c=mix(c,silk(),0.62*low*low*low*low);
        if maiden && row==3u {c=mix(c,q.tip,0.96);}
        if maiden && row==4u+(column+index)%2u && column%3u==1u {c=mix(c,silk(),0.86);}
    } else {
        c=mix(c,q.tip,0.85*low*low);
        if !cinquefoil && row==4u {c=mix(c,silk(),0.23*(1.0-x*x));}
    }
    return Sample(pos,uv,c);
}

// The hollow spur of a columbine petal, whose tip is hooked. a: the middle of the flower, and
// its size. b: its axis. c: the side that the petal is on. d: a quarter turn further.
fn spur(q:Piece,t:f32,x:f32,uv:vec2f) -> Sample {
    let bend=PI*max(0.0,(t-0.68)/0.32);
    let reach=1.13-3.04*min(t,0.68)-0.18*sin(bend);
    let width=0.031+0.286*power(1.0-t,1.28);
    let a=x*PI;
    let middle=0.305+0.094*(1.0-t)+0.167*(1.0-cos(bend));
    let pos=q.a.xyz+q.b.xyz*(q.a.w*(reach+width*cos(a)*sin(bend)))
        +q.c.xyz*(q.a.w*(middle+width*cos(a)*cos(bend)))+q.d.xyz*(q.a.w*width*sin(a));
    let c=q.colour*(0.72+0.18*cos(4.0*a)+0.26*t);
    return Sample(pos,uv,mix(c,silk(),0.57*power(1.0-t,9.0)));
}

// A tepal of pasque flower, which turns out at its end. a, b: as for a spur. c: the side that it
// is on, and 1 for every second one. d: a quarter turn further.
fn pasque_tepal(q:Piece,t:f32,x:f32,column:u32,uv:vec2f) -> Sample {
    let r=q.a.w;
    let bow=max(0.0,sin(PI*t));
    let width=0.425*x*(0.05+power(bow,0.57));
    let reach=0.088+0.48*sin(t*2.12)+0.39*power(t,8.0)-0.14*x*x*bow;
    let pos=q.a.xyz+q.b.xyz*(r*(1.57*t-0.24*power(t,9.0)))+q.c.xyz*(r*(reach+0.038*q.c.w))+q.d.xyz*(r*width);
    let c=q.colour*(0.62+0.52*t+0.19*cos(8.0*x));
    return Sample(pos,uv,mix(c,silk(),select(0.19,0.019,column%3u>0u)*(1.0-t)));
}

// Leaves -----------------------------------------------------------------------------------

fn fan(base:vec3f,angle:f32,scale:f32,rise:f32,arc:f32,cut:f32,colour:vec3f) {
    own(LOBED_FAN,select(3u,4u,scale>0.65),select(18u,24u,is_runner()),false,Own(vec4f(base,scale),
        vec4f(angle,rise,arc,cut),vec4f(0.0),vec4f(0.0),colour,vec3f(0.0),0.0));
}

fn foliage(base:vec3f,angle:f32,scale:f32,rise:f32) {
    let long=scale*number(n::BLADE_LENGTH);
    let colour=leaf_colour()*vary(1.19);
    let columbine=is(COLUMBINE);
    let petiole=long*select(0.86,1.65,columbine);
    let joint=shift(base,radial(angle),petiole,petiole*rise);
    stalk(base,joint,0.0027*scale);
    if is(CINQUEFOIL) {
        for(var j=-2.0;j<=2.0;j+=1.0) {
            let size=scale*(1.0-0.062*j*j);
            blade_twisted(joint,UP,radial(angle+j*1.03),size*number(n::BLADE_LENGTH),size*number(n::BLADE_WIDTH),
                long*(0.06+0.12*j),long*0.14,colour,word(n::LEAFLET),j*0.34);
        }
        return;
    }

    // Buttercup has a middle leaflet with a long stalk. Columbine branches again.
    for(var k=-1.0;k<=1.0;k+=1.0) {
        let a=angle+k*1.32;
        var reach=long*select(0.156,0.47,k==0.0);
        if columbine {reach=long*1.13;}
        let fork=shift(joint,radial(a),reach,reach*(0.11+0.13*k));
        stalk(joint,fork,scale*0.0019);
        if !columbine {
            fan(fork,a,scale*select(0.83,1.0,k==0.0),0.24*k,1.59,0.43,colour);
            continue;
        }
        for(var j=-1.0;j<=1.0;j+=1.0) {
            let b=a+j*1.17;
            let end=fork+radial(b)*(long*0.25);
            stalk(fork,end,scale*0.0013);
            fan(end,b,scale*0.69,0.15*j,2.03,0.35,colour);
        }
    }
}

// A finely divided leaf.
fn ruff(base:vec3f,angle:f32,long:f32,width:f32,rise:f32) {
    let end=shift(base,radial(angle),long,rise);
    stalk(base,end,0.0034);
    for(var i=0u;i<5u;i++) {
        let j=f32(i);
        let start=mix(base,end,0.23+0.14*j);
        for(var sign=-1.0;sign<=1.0;sign+=2.0) {
            let side=radial(angle+sign*(0.79-0.076*j));
            for(var k=-1.0;k<=1.0;k+=1.0) {
                blade_twisted(start,UP,turned(side,UP,0.28*k),width*(1.26-0.14*j),0.0067,rise*0.23,0.013,leaf_colour(),
                    word(n::FROND),k*0.56);
            }
        }
    }
}

// Flowers ----------------------------------------------------------------------------------

fn anthers(base:vec3f,axis:vec3f,r:f32,count:u32,lift:f32,spread:f32) {
    let colour=select(silk(),petal_colour(),is_runner());
    for(var k=0u;k<count;k++) {
        let end=base+axis*(r*(lift+0.055*f32(k%3u)))
            +around(axis,f32(k)*TURN)*(spread*r*(1.0-0.26*f32(k%2u)));
        tube(base,end,r*0.018,r*0.012,colour,3u);
        bead(end,axis,0.032*r,0.065*r,core_colour(),5u,3u);
    }
}

fn bloom(base:vec3f,angle:f32,rise:f32,shut:bool) {
    let axis=unit(radial(angle)+UP*rise);
    let r=number(n::SIZE)*vary(0.34);
    let colour=petal_colour()*vary(0.45);
    let pink=is_pink();
    let clustered=is(CLUSTERED);
    let runner=is_runner();
    let closed=shut || buds();
    let leaf=leaf_colour();
    let mouth=base+axis*select(0.0,r*1.21,pink);
    if pink {
        var husk=stem_colour();
        var tip=leaf;
        if clustered {
            husk=mix(colour_at(n::HUSK),straw(),fade());
            tip=straw()*0.52;
        }
        tube(base,mouth,0.186*r,0.139*r,husk,8u);
        for(var j=0u;j<5u;j++) {
            blade_tipped(base,axis,around(axis,f32(j)*TAU/5.0),0.3*r,0.159*r,r*select(0.68,1.15,clustered),-0.13*r,husk,
                word(n::SMALL),tip);
        }
    } else {
        let sepals=select(5u,10u,is(CINQUEFOIL));
        let cup=base-axis*(0.23*r);
        bead(cup,axis,0.19*r,0.26*r,stem_colour(),6u,3u);
        for(var j=0u;j<sepals;j++) {
            blade(cup,axis,around(axis,f32(j)*TAU/f32(sepals)+PI/5.0),r*select(0.62,0.23,closed),0.16*r,
                r*select(0.24,0.91,closed),-0.084*r,leaf,word(n::SEPAL));
        }
    }
    if closed || gone_over() {
        bead_as(mouth+axis*(0.27*r),axis,0.236*r,0.41*r,select(colour,straw(),gone_over()),7u,4u,RIBBED);
        return;
    }
    let count=count_at(n::COUNT);
    for(var j=0u;j<count;j++) {
        let a=f32(j)*TAU/f32(count)+0.025*cos(angle+f32(j)*TURN);
        own(GLADE_PETAL,select(6u,8u,pink),select(10u,14u,pink),true,Own(vec4f(mouth,r),vec4f(axis,a),
            vec4f(angle,f32(j),0.0,0.0),vec4f(0.0),colour,core_colour(),0.0));
    }
    bead_as(mouth,axis,0.147*r,0.243*r,select(silk(),stem_colour(),runner),9u,5u,RIBBED);
    anthers(mouth,axis,r,select(10u,18u,runner),select(0.33,0.22,runner),select(0.234,0.32,runner));
}

// A nodding flower of columbine or pasque flower.
fn bell(base:vec3f,angle:f32,shut:bool) {
    let axis=unit(radial(angle)-UP*(1.07*vary(1.5)));
    let r=number(n::SIZE)*vary(0.31);
    let colour=petal_colour()*vary(0.62);
    if gone_over() {
        // The seed head stands upright. That of a pasque flower has long plumes.
        bead_as(base+UP*(0.61*r),UP,r*0.4,r*0.68,straw(),10u,6u,RIBBED);
        if is(COLUMBINE) {return;}
        for(var i=0u;i<38u;i++) {
            let j=f32(i);
            blade_twisted(base+UP*(0.61*r),UP,radial(j*TURN),r*1.03*sin(j*0.041),0.034*r,r*(1.75-j*0.036),0.37*r,silk(),
                word(n::PLUME),j);
        }
        return;
    }
    if shut || buds() {
        bead_as(base+axis*(0.61*r),axis,r*0.4,r*0.68,colour,10u,6u,RIBBED);
        return;
    }
    let columbine=is(COLUMBINE);
    let count=count_at(n::COUNT);
    for(var j=0u;j<count;j++) {
        let a=TAU*f32(j)/f32(count);
        let dir=around(axis,a);
        let side=around(axis,a+0.5*PI);
        if columbine {
            own(SPUR,12u,8u,true,Own(vec4f(base,r),vec4f(axis,0.0),vec4f(dir,0.0),vec4f(side,0.0),colour,vec3f(0.0),0.0));
            blade_twisted(base,axis,around(axis,a+PI/5.0),1.12*r,0.42*r,r*(0.75+0.21*sin(a)),-0.27*r,colour*1.19,
                word(n::PETAL_SEPAL),0.3*sin(a));
            continue;
        }
        own(PASQUE_TEPAL,9u,6u,true,Own(vec4f(base,r),vec4f(axis,0.0),vec4f(dir,f32(j%2u)),vec4f(side,0.0),colour,
            vec3f(0.0),0.0));
        for(var k=1u;k<=16u;k++) {
            let t=f32(k)/21.0;
            let ray=around(axis,a+0.36*sin(TURN*f32(k)));
            let start=base+axis*(r*1.57*t)+ray*(r*(0.086+0.48*sin(t*2.12)));
            blade(start,ray,axis,0.149*r,0.008*r,0.079*r,0.03*r,silk(),word(n::HAIR));
        }
    }
    let centre=base+axis*(r*select(0.51,0.81,columbine));
    tube(base,centre,0.11*r,0.14*r,stem_colour(),6u);
    anthers(centre,axis,r,23u,0.46,0.31);
}

fn nodding(top:vec3f,angle:f32,closed:bool) {
    let pasque=is(PASQUE);
    let reach=number(n::SIZE)*select(2.43,1.67,pasque);
    var last=top;
    let steps=select(7u,0u,gone_over());
    for(var j=1u;j<=steps;j++) {
        let t=f32(j)/7.0;
        let next=shift(top,radial(angle),reach*(0.5-0.5*cos(t*PI)),reach*(0.76*t+0.383*sin(PI*t)));
        stalk(last,next,select(0.0028,0.008,pasque));
        if pasque {
            for(var k=0u;k<10u;k++) {
                blade(mix(last,next,f32(k)/10.0),UP,radial(f32(k)*TURN),0.016,0.0011,0.014,0.005,silk(),word(n::HAIR));
            }
        }
        last=next;
    }
    bell(last,angle,closed);
}

// Rays that fork between paired yellow bracts.
fn spurge_head(top:vec3f,angle:f32) {
    let r=number(n::SIZE);
    let leaf=leaf_colour();
    let tips=petal_colour();
    let bud=buds();
    let count=count_at(n::COUNT);
    for(var j=0u;j<count;j++) {
        let a=angle+TAU*f32(j)/f32(count);
        let reach=0.114*vary(0.88);
        let fork=shift(top,radial(a),reach,0.078*vary(0.92));
        stalk(top,fork,0.0022);
        blade(top,UP,radial(a),0.123,0.016,0.026,0.016,leaf,word(n::SMALL));
        for(var sign=-1.0;sign<=1.0;sign+=2.0) {
            let b=a+sign*1.19;
            blade(fork,UP,radial(b),r*1.42,r*0.72,r*0.57,-0.24*r,tips,word(n::SMALL));
            let end=shift(fork,radial(b),0.022,0.037);
            stalk(fork,end,0.0015);
            for(var side=-1.0;side<=1.0;side+=2.0) {
                blade(end,UP,radial(b+side*0.5*PI),r*select(1.13,0.56,bud),r*0.83,r*select(0.59,1.02,bud),-0.21*r,
                    tips*1.19,word(n::CUP));
            }
            let cup=end+UP*(0.24*r);
            bead(cup,UP,0.412*r,0.47*r,stem_colour(),6u,3u);
            if bud || gone_over() {continue;}
            for(var k=0u;k<4u;k++) {
                bead(shift(cup,radial(b+f32(k)*0.5*PI),0.39*r,0.26*r),UP,0.173*r,0.129*r,core_colour(),4u,2u);
            }
        }
    }
}

// The flowers at the end of a stem.
fn spray(top:vec3f,angle:f32) {
    if is(SPURGE) {
        spurge_head(top,angle);
    } else if is(PASQUE) || is(COLUMBINE) {
        nodding(top,angle,false);
    } else if !is(CLUSTERED) {
        bloom(top,angle,1.54,false);
    } else {
        let bract=mix(colour_at(n::BRACT),straw(),fade());
        for(var j=0u;j<9u;j++) {
            blade_tipped(top,UP,radial(angle+f32(j)*TURN),0.026,0.008,0.037,-0.009,bract,word(n::HEAD_BRACT),straw()*0.49);
        }
        let r=number(n::SIZE);
        for(var j=0u;j<6u;j++) {
            let a=angle+f32(j)*TURN;
            let end=shift(top,radial(a),r*0.32*sqrt(f32(j)),r*0.7*some());
            stalk(top,end,0.0019);
            bloom(end,a,2.84/f32(1u+j)*vary(1.84),j>=3u);
        }
    }
}

// The plant --------------------------------------------------------------------------------

struct Stalk {angle:f32, root:vec3f, reach:f32, height:f32, bow:f32}
fn stem_at(s:Stalk,t:f32) -> vec3f {
    let bend=sin(PI*t);
    var at=shift(s.root,radial(s.angle),s.reach*(t+0.21*bend),s.height*t)+radial(s.angle+0.5*PI)*(s.bow*bend);
    at.x+=p.lean*at.y+drift()*t*t;
    return at;
}

fn basal_leaves(s:Stalk) {
    let pink=is_pink();
    for(var j=0u;j<count_at(n::BASAL);j++) {
        let angle=s.angle+f32(j)*TURN;
        let scale=vary(0.85);
        if pink {
            blade_twisted(s.root,UP,radial(angle),number(n::BLADE_LENGTH)*scale,number(n::BLADE_WIDTH),0.044+0.18*rand(),
                0.062,leaf_colour(),word(n::BASAL_LEAF),sin(angle));
        } else if is(PASQUE) {
            ruff(s.root,angle,scale*number(n::BLADE_LENGTH),number(n::BLADE_WIDTH),0.114+rand()*0.24);
        } else {
            foliage(s.root,angle,scale,0.44+rand()*select(0.73,1.16,is_runner()));
        }
    }
}

// The dense leaves of spurge between two nodes, and the side shoots at two of them.
fn spurge_leaves(s:Stalk,last:vec3f,joint:vec3f,j:u32,t:f32,angle:f32) {
    for(var k=0u;k<4u;k++) {
        let base=mix(last,joint,0.25*f32(1u+k));
        let long=number(n::BLADE_LENGTH)*some();
        let width=number(n::BLADE_WIDTH)*some();
        blade_twisted(base,UP,radial(s.angle+f32(j*4u+k)*TURN),long,width,0.083*t,0.017,leaf_colour()*vary(0.92),
            word(n::SMALL),f32(k)*0.37);
    }
    if j!=6u && j!=9u {return;}
    let tip=shift(joint,radial(angle),0.134,0.17);
    stalk(joint,tip,0.003);
    for(var k=0u;k<18u;k++) {
        blade(mix(joint,tip,f32(k)/18.0),UP,radial(angle+f32(k)*TURN),0.059,0.004,0.071,0.012,leaf_colour(),word(n::TINY));
    }
}

// A side branch with one flower.
fn branch(s:Stalk,joint:vec3f,angle:f32,closed:bool) {
    let reach=p.spread*0.225*some();
    let end=shift(joint,radial(angle),reach,s.height*(0.23+0.146*rand()));
    let elbow=mix(joint,end,0.54)+radial(angle)*(0.024*sin(angle+s.angle));
    stalk(joint,elbow,0.0031);
    stalk(elbow,end,0.0023);
    if is(COLUMBINE) {
        nodding(end,angle,closed);
    } else {
        bloom(end,angle,0.48+rand()*1.31,closed);
    }
}

fn grow_glades() {
    let count=begin_layout();
    if count==0u {return;}
    let phase=rand()*TAU;
    let pink=is_pink();
    let nodes=count_at(n::NODES);
    let divided=is(COLUMBINE) || is(BUTTERCUP);
    for(var i=0u;i<count;i++) {
        var s:Stalk;
        s.angle=phase+f32(i)*TURN+rand()*0.43;
        let spread=p.spread*sqrt((f32(i)+0.16)/f32(count));
        s.height=number(n::STATURE);
        if i>0u {s.height*=0.641+0.34*rand();}
        s.root=radial(s.angle)*(spread*number(n::ROOT));
        s.bow=(rand()-0.5)*0.136;
        s.reach=spread*number(n::REACH);
        begin_stem(i,s.root,stem_at(s,1.0));
        if is_runner() {
            var middle=s.root*0.51+radial(s.angle+0.5*PI)*s.bow;
            middle.y=0.026;
            stalk(vec3f(0.0),middle,0.006);
            stalk(middle,s.root,0.005);
            foliage(middle,s.angle+0.5*PI,0.74,0.91);
        }
        basal_leaves(s);

        var last=s.root;
        for(var j=1u;j<=nodes;j++) {
            var t=1.0;
            if j<nodes {t=(f32(j)+0.43*(rand()-0.5))/f32(nodes);}
            let joint=stem_at(s,t);
            let angle=s.angle+f32(j)*select(TURN,0.5*PI,pink);
            let scale=(1.0-t*0.72)*some();
            let width=number(n::GIRTH)*(1.0-0.56*t);
            stalk_to(last,joint,width,width*0.94);
            if is(SPURGE) {spurge_leaves(s,last,joint,j,t,angle);}
            last=joint;
            if j==nodes {break;}
            if pink {
                for(var k=0u;k<2u;k++) {
                    let b=angle+f32(k)*PI;
                    blade_twisted(joint,UP,radial(b),number(n::BLADE_LENGTH)*scale*0.65,number(n::BLADE_WIDTH)*scale,
                        0.102*scale,0.022,leaf_colour(),word(n::STEM_LEAF),sin(b));
                }
            } else if is(PASQUE) && j==5u {
                for(var k=0u;k<4u;k++) {ruff(joint,s.angle+f32(k)*0.5*PI,0.139,0.054,0.14);}
            } else if divided && j<4u {
                foliage(joint,angle,scale*0.77,0.52);
            }
            if (divided || is(MAIDEN)) && (j==3u || j==4u) {branch(s,joint,angle,j==3u && i%2u==1u);}
        }
        spray(last,s.angle);
    }
    end_layout();
}
