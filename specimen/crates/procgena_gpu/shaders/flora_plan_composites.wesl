// Marigolds, chamomile, zinnias and other daisies: flower heads with a disc of tiny florets and
// rings of petals around it. After ProcThreeTree 2.31.0, plants/countries/uk-composites.js. See
// flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around, Piece, Sample};
import package::flora_plan_values::composites as n;
import package::flora_plan_own::PAINTED_RAY;
import package::flora_plan_brush::{on, count_at, buds, dry, fade, drift, leaf_colour, petal_colour, core_colour, radial, shift,
    beside, power, BALL, CONE, RIBBED, tube, bead, bead_as, blade, blade_tipped, blade_with, Whim, own, Own, begin_layout,
    begin_stem, end_layout};
import package::flora_plants_plan::{TAU, TURN};

fn stalk_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STALK),0.24);}
fn gold_colour() -> vec3f {return mix(colour_at(n::GOLD),colour_at(n::STRAW),fade());}

// The outer seeds of a marigold, which curl in towards the middle.
fn curled_seeds(centre:vec3f,axis:vec3f,phase:f32,r:f32) {
    for(var j=0.0;j<12.0;j+=1.0) {
        let dir=around(axis,phase+PI*j/6.0);
        var last=centre+dir*(0.24*r);
        for(var k=1.0;k<=5.0;k+=1.0) {
            let arc=0.72*k;
            let next=centre+dir*(r*(0.24+0.111*sin(arc)))+axis*(0.134*r*(1.0-cos(arc)));
            tube(last,next,0.05*r,(0.055-0.008*k)*r,stalk_colour(),5u);
            last=next;
        }
    }
}

// A flower head on a stem, or on a side branch with `lateral`.
fn head(base:vec3f,angle:f32,size:f32,lateral:bool) {
    let leaf=leaf_colour();
    let tips=petal_colour();
    let core=core_colour();
    let gold=gold_colour();
    let phase=TAU*rand();
    let axis=unit(UP+radial(angle)*((0.32+0.76*rand())*select(1.0,0.61,on(n::CHAMOMILE))));
    let r=size*vary(0.24);
    let closed=buds() || (!dry() && lateral && phase<0.97);
    let disc=number(n::DISC);
    // A dry fleabane has a tuft of hairs instead of the disc.
    let tuft=dry() && on(n::FLEABANE);
    let dome=select(number(n::RELIEF),0.44,tuft);
    let centre=base+axis*(0.23*r);

    // The green cup below.
    bead(base+axis*(0.1*r),axis,0.32*r,0.19*r,leaf,9u,4u);
    for(var j=0.0;j<10.0;j+=1.0) {
        blade_tipped(base,axis,around(axis,phase+0.1*TAU*j),r*select(disc+0.14,0.27,closed),0.125*r,
            r*select(0.21,0.59,closed),-0.084*r,leaf,word(n::BRACT),stalk_colour());
    }
    if closed {
        bead_as(centre,axis,0.296*r,0.42*r,mix(leaf,tips,0.23),10u,6u,RIBBED);
        return;
    }

    // A spiral of florets on the disc, with a ring of pollen.
    let down=colour_at(n::DOWN);
    bead_as(centre,axis,disc*r,dome*r,select(core,down,tuft),14u,6u,select(BALL,CONE,on(n::CHAMOMILE)));
    let florets=number(n::FLORETS);
    let small=r*disc/sqrt(florets);
    for(var j=0.0;j<florets;j+=1.0) {
        let t=sqrt((j+0.5)/florets);
        let dir=around(axis,phase+TURN*j);
        let point=centre+dir*(disc*r*t)+axis*(r*dome*sqrt(1.0-t*t));
        if tuft {
            blade(point,axis,dir,0.23*r,0.48*small,r*(0.66-0.42*t),0.08*r,down,word(n::HAIR));
            continue;
        }
        let ring=!dry() && t>0.71 && t<0.91;
        bead(point,axis,0.97*small,small*select(0.89,1.44,ring),select(core*(0.75+0.46*t),gold,ring),5u,3u);
    }
    if dry() {
        if on(n::CALENDULA) {curled_seeds(centre,axis,phase,r);}
        return;
    }

    let mum=on(n::MUM);
    let zinnia=on(n::ZINNIA);
    let helenium=on(n::HELENIUM);
    var colour=tips;
    if zinnia {colour=mix(colour,colour_at(select(n::AMBER,n::WINE,phase<3.0)),0.69);}
    if on(n::CALENDULA) || helenium {colour=mix(colour,gold,0.82*power(phase/TAU,3.0));}
    let rim=select(gold,colour_at(n::IVORY),zinnia && phase>4.8);
    let layers=number(n::LAYERS);
    for(var k=0.0;k<layers;k+=1.0) {
        let tier=k/layers;
        let rays=number(n::COUNT)-select(0.0,2.0*k,mum);
        for(var j=0.0;j<rays;j+=1.0) {
            let wave=sin(phase+TURN*j+k);
            let a=phase+(j+0.48*k+0.04*wave)*TAU/rays;
            let dir=around(axis,a);
            let start=centre+dir*(0.68*r*disc)+axis*(0.126*r*tier);
            let length=r*(1.0-0.68*disc-tier*select(0.19,0.93,mum))*(1.0+0.079*wave);
            var rise=0.02;
            if mum {rise=-0.11+0.85*tier;}
            if on(n::CHAMOMILE) {rise=-0.26;}
            rise+=0.093*wave-0.32*fade();
            var tint=colour*(0.95+0.1*wave);
            let width=r*number(n::RAY_WIDTH);
            if on(n::FLEABANE) {
                blade_with(start,axis,dir,length,width*(1.0-0.35*tier),r*rise,0.059*r,tint,word(n::THIN_RAY),
                    Whim(a,0.31*wave,false,vec3f(0.0)));
                continue;
            }
            if mum {tint=mix(tint,core,tier*tier);}
            if helenium {rise-=0.36;}
            if zinnia {rise+=0.29*tier;}
            let wide=zinnia || helenium;
            own(PAINTED_RAY,select(6u,7u,wide),select(4u,8u,wide),true,Own(vec4f(start,length),
                vec4f(dir,width*(1.0-0.36*tier)),vec4f(axis,rise*r),vec4f(phase+j,0.0,0.0,0.0),tint,select(tint,rim,wide),0.0));
        }
    }
}

fn foliage(base:vec3f,angle:f32,factor:f32,incline:f32) {
    let dir=radial(angle);
    let length=number(n::BLADE_LENGTH)*factor*vary(0.34);
    let half=number(n::BLADE_WIDTH)*factor;
    let shade=leaf_colour()*vary(0.54);
    let shape=word(n::LEAF);
    if on(n::CHAMOMILE) {
        // Four pairs of threads, each with three smaller ones.
        let tip=shift(base,dir,0.88*length,length*incline);
        tube(base,tip,0.0025,0.0011,shade,3u);
        for(var i=1.0;i<=4.0;i+=1.0) {
            let joint=mix(base,tip,0.19*i);
            for(var side=-1.0;side<=1.0;side+=2.0) {
                let a=angle+side*(1.29-0.14*i);
                let end=beside(joint,a,length*(0.43-0.056*i),0.19*length);
                tube(joint,end,0.0019,0.001,shade,3u);
                for(var fork=-1.0;fork<=1.0;fork+=1.0) {
                    blade(mix(joint,end,select(0.54,1.0,fork==0.0)),UP,radial(a+0.83*fork),0.158*length,half,0.11*length,
                        0.023*length,shade,shape);
                }
            }
        }
        return;
    }
    if on(n::MUM) {
        // Five rounded lobes at the end of a short stalk.
        let joint=shift(base,dir,0.21*length,0.35*incline*length);
        tube(base,joint,0.0028,0.002,shade,4u);
        for(var i=-2.0;i<=2.0;i+=1.0) {
            let t=abs(i);
            blade(joint,UP,radial(angle+0.64*i),length*(0.8-0.19*t),half*(0.48-0.062*t),length*incline*(0.67-0.16*t),
                0.11*length,shade,shape);
        }
        return;
    }
    blade_with(base,UP,dir,length,half,length*incline,0.21*length,shade,shape,
        Whim(angle,0.58*sin(angle),false,vec3f(0.0)));
}

struct Stalk {angle:f32, spread:f32, height:f32, curve:f32}
fn along(s:Stalk,t:f32) -> vec3f {
    let bow=sin(PI*t);
    let chamomile=on(n::CHAMOMILE);
    let reach=select(0.1+0.47*t+0.076*bow,0.17+0.6*sin(0.5*PI*t),chamomile);
    var at=radial(s.angle)*(s.spread*reach)+radial(s.angle+0.5*PI)*(s.curve*bow);
    at.y=s.height*select(t,power(t,1.7),chamomile);
    at.x+=p.lean*at.y+drift()*t*t;
    return at;
}
fn girth(t:f32) -> f32 {return select(0.0046,0.0057,on(n::CHAMOMILE))*(1.0-0.51*t);}

fn grow_composites() {
    let count=begin_layout();
    if count==0u {return;}
    let zinnia=on(n::ZINNIA);
    let stalk=stalk_colour();
    let nodes=count_at(n::NODES);
    let branches=count_at(n::BRANCHES);
    let size=number(n::SIZE);
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let angle=phase+TURN*f32(i)+0.22*rand();
        let spread=p.spread*sqrt((f32(i)+0.25)/f32(count));
        var height=number(n::STATURE);
        if i>0u {height*=0.67+0.32*rand();}
        let s=Stalk(angle,spread,height,0.21*p.spread*(rand()-0.5));
        begin_stem(i,along(s,0.0),along(s,1.0));
        for(var j=0u;j<nodes;j++) {
            let t=f32(j)/f32(nodes);
            let u=f32(j+1u)/f32(nodes);
            let base=along(s,t);
            let a=angle+f32(j)*select(TURN,0.5*PI,zinnia);
            tube(base,along(s,u),girth(t),girth(u),stalk,6u);
            if j>0u && t<select(0.91,0.76,on(n::CHAMOMILE) || zinnia) {
                let incline=0.04+0.57*t+0.26*sin(a)-0.34*fade();
                foliage(base,a,1.11-0.71*t,incline);
                if zinnia {foliage(base,a+PI,1.11-0.71*t,incline);}
            }

            // Side branches leave every second node, down from the last but one.
            if j+2u*branches<nodes || j+2u>nodes || (nodes-j)%2u!=0u {continue;}
            let reach=0.38*p.spread*vary(0.43);
            var end=base+radial(a)*reach;
            end.y=height*(t+(1.0-t)*(0.58+0.36*rand()));
            let elbow=mix(base,end,0.59)+radial(a)*(0.21*reach);
            tube(base,elbow,girth(t),girth(0.9),stalk,5u);
            tube(elbow,end,girth(0.9),girth(1.0),stalk,5u);
            foliage(elbow,a,0.57,0.52);
            if zinnia {foliage(elbow,a+PI,0.57,0.52);}
            if t<0.74 {foliage(mix(base,elbow,0.53),a+1.7,0.66,0.29);}
            head(end,a,0.84*size,true);
        }
        head(along(s,1.0),angle,size,i>0u && branches==0u);
    }
    end_layout();
}

// Surfaces ---------------------------------------------------------------------------------

// A petal with a rounded, scalloped or three-lobed end. a: its foot and length. b: the way it
// grows, and half its width. c: its upper side, and how far its tip rises. d.x: a number that
// makes it differ from others. `tip` is the colour of its rim.
fn painted_ray(q:Piece,row:u32,column:u32) -> Sample {
    let streaked=on(n::HELENIUM);
    let banded=on(n::ZINNIA);
    let curled=on(n::MUM);
    let wide=streaked || banded;
    let t=f32(row)/select(6.0,7.0,wide);
    let u=f32(column)/select(4.0,8.0,wide);
    let x=2.0*u-1.0;
    let phase=q.d.x;
    let span=q.b.w*(0.18+0.86*sin(t*select(2.57,2.04,banded)));
    let wave=cos(3.0*PI*x);
    let edge=select(-0.59*x*x-0.08*wave,0.26*wave-0.36*x*x,streaked);
    let fold=select(0.19,0.53,curled)*x*x+0.043*wave+0.18*x*t*sin(phase);
    let pos=q.a.xyz+q.b.xyz*(q.a.w*t+q.b.w*edge*power(t,4.0))+cross(q.b.xyz,q.c.xyz)*(span*x)
        +q.c.xyz*(q.c.w*t+q.a.w*select(0.18,-0.29,curled)*t*(1.0-t)+span*fold);

    var pigment=power(t,5.0);
    if streaked {pigment=power(0.5+0.5*cos(4.3*f32(column)+phase),3.0)*t+0.26*power(t,4.0);}
    if banded {pigment=max(0.0,6.0*(t-0.73+0.055*wave));}
    let shade=mix(q.colour,q.tip,min(1.0,pigment))*(0.63+0.49*t-0.05*x*x);
    return Sample(pos,vec2f(u,t),shade);
}
