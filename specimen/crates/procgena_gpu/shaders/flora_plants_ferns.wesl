// After ProcThreeTree 2.31.0, plants/fern-geometry.js. See flora/LICENSE-TreeGen.
// Frond and crozier paths are shared with Western Sword Fern.
import package::flora_common::{p, UP, PI, unit};
import package::flora_order::{claim, counting};
import package::flora_fern::{Frond, Crozier, frond_point, frond_tangent, crozier_point, blade_tile, STRAW};
import package::flora_plants_forms as f;
import package::flora_plants_surfaces::{attach, base, accent, STEP, TURN, TAU, phase, state, rand, vary, form, count, width, variant, spread, tube, part, sample_at, Sample, quad};

const BRONZE=vec3f(0.28744,0.11954,0.0331);
const CHARCOAL=vec3f(0.03955,0.02029,0.01444);
const PURPLE=vec3f(0.14703,0.02217,0.05448);
const SMALL=0u;
const ROUND=1u;
const SAW=2u;
const FAN=3u;
var<private> panel_id:u32;
fn christmas() -> bool {return p.plant[7].y==1u;}
fn cinnamon() -> bool {return p.plant[7].y==2u;}
// Whether the fern looks as on a day of the year.
fn dated() -> bool {return (p.plant[7].w&1u)!=0u;}
// Whether it then grows all its fronds anew each year.
fn renewed() -> bool {return (p.plant[7].w&2u)!=0u;}
// Whether it then has spores.
fn has_spores() -> bool {return (p.plant[7].w&4u)!=0u;}
fn maiden() -> bool {return form()==f::DELTA || form()==f::PEDATUM;}
fn strap() -> bool {return form()==f::NEST || form()==f::TONGUE;}
fn lobed() -> bool {return form()==f::BLUE || form()==f::PAW;}
fn fine() -> bool {
    switch form() {
        case f::LADY,f::COPPER,f::PAINTED,f::LEATHER,f::BRACKEN,f::ROYAL: {return true;}
        default:{return false;}
    }
}
fn stipe() -> f32 {return bitcast<f32>(p.plant[1].w);}
fn age(i:u32,n:u32) -> f32 {return (f32(i)+0.28)/f32(n);}
fn opening(i:u32,n:u32) -> f32 {
    let juvenile=!cinnamon() && !renewed() && n>5u && i==n/4u && variant()!=3u;
    return saturate(p.unfurl*select(select(1.0,0.35+0.59*age(i,n),variant()==4u),0.25,juvenile));
}
fn pairs(open:f32) -> u32 {return max(3u,u32(floor(0.5+f32(p.plant[3].x)*(0.69+0.31*open))));}
fn noise() -> f32 {return (2.0*rand()-1.0)*p.variation;}

struct Segment {
    root:vec3f, axis:vec3f, normal:vec3f, across:vec3f,
    len:f32, span:f32, tint:vec3f, style:u32, roll:f32, tile:u32,
}
// Whether a segment of this length is one of the broad lobes of Sensitive Fern.
fn winged(style:u32,len:f32) -> bool {return form()==f::SENSITIVE && style==ROUND && len>0.03;}
fn segment_point(s:Segment,j:u32,rows:u32,u:f32) -> Sample {
    let fan=s.style==FAN;
    let round_tip=s.style==ROUND;
    let saw=s.style==SAW;
    let angle=dot(s.root,vec3f(31.0,57.0,-23.0));
    let twist=p.variation*sin(angle);
    let step=f32(j)/f32(rows);
    let t=select(step,0.5-0.5*cos(PI*step),round_tip);
    let x=2.0*u-1.0;
    var span=0.025+pow(max(0.0,sin(PI*t)),select(select(0.62,0.54,saw),0.37,round_tip))*(1.19-0.46*t)*select(1.0,0.81,saw&&j%2u==1u);
    var notch=0.0;
    if fan {
        span=0.05+0.88*sin(1.77*t);
        notch=0.31*x*x*t+0.108*pow(0.5+0.5*cos(x*4.0*PI),3.0)*pow(t,4.0);
    }
    if winged(s.style,s.len) {
        // The lobe keeps its full width down to its foot, and has a wavy edge.
        span=sqrt(max(0.0004,1.0-pow(t,2.6)))*(0.78+0.5*pow(1.0-t,7.0)+0.16*sin(PI*t));
        span*=1.0+0.1*sin(9.0*PI*t+1.0)*abs(x);
    }
    if s.style==SMALL {span*=1.0+0.12*sin(f32(j)*PI*0.92+x*1.74+s.roll*4.0);}
    if christmas() && j>0u && j<rows {span=sqrt(span)*select(1.0,1.85,x>0.0 && j==2u);}
    let edge=s.span*x*span*(1.0+0.078*twist*sin(9.0*t+x));
    let q=s.root+s.axis*(s.len*(t-notch)+edge*(select(0.14,-0.04,fan)*x+0.09*s.roll))
        +s.across*(s.len*0.069*sin(t*PI)*sin(s.roll*8.0)+edge)
        +s.normal*(s.len*(0.061*sin(PI*t)-0.072*t*t)+edge*(s.roll+0.15*x+twist*(0.54*t-0.11)));
    var c=s.tint*((0.74+0.37*t)*(0.96-0.084*x*x+0.04*sin(13.0*t+s.roll)));
    if christmas() && u==0.0 {c*=1.13;}
    c*=vec3f(1.0+0.16*twist,1.0,1.0-0.18*twist);
    if form()==f::PAINTED && variant()!=3u {
        c=mix(mix(c,base,0.48*t*t),PURPLE,0.43*pow(1.0-t,3.0));
    }
    let normal=unit(cross(s.across+s.normal*(s.roll+0.3*x+twist*(0.54*t-0.11)),s.axis));
    return sample_at(q,normal,c,s.tile,u,t*(0.93+0.07*cos(angle)));
}
fn segment(root:vec3f,axis:vec3f,normal:vec3f,len:f32,w:f32,c:vec3f,style:u32,roll:f32) {
    var rows=select(select(5u,6u,style==ROUND),10u,style==SAW);
    var cols=select(2u,12u,style==FAN);
    if winged(style,len) {
        rows=12u;
        cols=4u;
    }
    let s=Segment(root,axis,normal,unit(cross(axis,normal)),len,w,c,style,roll,blade_tile(panel_id));
    panel_id++;
    part(13u);
    var first=claim(6u*rows*cols);
    if counting {return;}
    for(var j=0u;j<rows;j++) {
        var a=segment_point(s,j,rows,0.0);
        var d=segment_point(s,j+1u,rows,0.0);
        for(var i=1u;i<=cols;i++){
            let x=f32(i)/f32(cols);
            let b=segment_point(s,j,rows,x);
            let e=segment_point(s,j+1u,rows,x);
            quad(first,a,b,e,d);
            first+=6u;
            a=b;
            d=e;
        }
    }
}

struct Simple {
    frond:Frond, az:f32, tint:vec3f, factor:f32, fingers:f32, section:u32,
}
fn simple_point(b:Simple,v:f32,u:f32) -> Sample {
    let t=(f32(b.section)+v)/3.0;
    let along=stipe()+(1.0-stipe())*t;
    let mid=frond_point(b.frond,along);
    let tangent=frond_tangent(b.frond,along);
    let n=unit(cross(tangent,b.frond.side));
    let x=sign(u-0.5)*pow(abs(2.0*u-1.0),1.62);
    let a=abs(x);
    let wave=(33.0+4.0*sin(b.az))*t+b.az+2.3*x+0.9*sin(14.0*t+b.az);
    let ripple=sin(wave)+0.27*sin(1.84*wave+6.0*x);
    var cut=1.0;
    if lobed() {
        let lobe=pow(0.5+0.5*cos(TAU*(b.fingers*t+0.058*sin(7.0*t)+0.138*sign(x))),0.82);
        let finger=select(lobe*saturate((0.84-t)*7.0)*saturate(t*12.0),0.0,form()==f::PAW && sin(b.az*2.6)>0.24);
        cut=(0.224+0.91*finger)*(0.95+0.24*sin(b.az+t*14.0+3.0*x));
    }
    let heart=select(select(1.0,0.59+0.85*t,form()==f::NEST),1.34-0.6*t,form()==f::TONGUE);
    let span=width()*b.factor*cut*heart*(0.012+pow(max(0.0,sin(PI*t)),select(0.53,0.33,form()==f::TONGUE)));
    let edge=span*x*(1.0+0.046*ripple+0.055*sin(11.0*t+2.0*b.az+x));
    let drift=select(select(0.0,-0.57*span*a*pow(1.0-t,8.0),form()==f::TONGUE),(0.58+0.85*t)*abs(edge),lobed());
    let bend=0.24*x+0.32*sin(b.az+along*4.0)+0.065*cos(wave);
    let q=mid+b.frond.side*edge+n*(edge*bend+span*(0.14*a*a*ripple+select(0.0,0.023*(1.0-t),x==0.0)))+tangent*drift;
    var c=b.tint*((0.63+0.52*sqrt(t))*(1.0+0.04*ripple-0.07*a));
    let flush=sin(8.0*t+b.az+1.7*x)*select(0.58,0.38,lobed());
    c*=vec3f(1.0+0.22*flush,1.0,1.0-0.18*flush);
    if x==0.0 {
        if form()==f::NEST {c=mix(c,CHARCOAL,0.9*pow(1.0-t,0.75));}
        else {c=mix(c,accent,0.22*(1.0-t));}
    }
    let panel=select(b.section,3u,b.section==2u);
    return sample_at(q,unit(n-b.frond.side*(bend+0.24*x)),c,panel,0.5+sign(sin(b.az))*x*0.5,v);
}

fn simple(fr:Frond,az:f32,col:vec3f,scale:f32) {
    var fingers=p.plant[3].x;
    if form()==f::PAW {fingers=u32(max(1.0,2.0+floor(0.5+1.54*noise())));}
    let rows=select(24u,fingers*6u+6u,lobed());
    var first=claim(6u*3u*rows*12u);
    part(13u);
    if counting {return;}
    for(var section=0u;section<3u;section++){
        let b=Simple(fr,az,col,scale,f32(fingers),section);
        for(var j=0u;j<rows;j++){
            let lo=f32(j)/f32(rows);
            let hi=f32(j+1u)/f32(rows);
            var a=simple_point(b,lo,0.0);
            var d=simple_point(b,hi,0.0);
            for(var i=1u;i<=12u;i++){
                let u=f32(i)/12.0;
                let e=simple_point(b,lo,u);
                let h=simple_point(b,hi,u);
                quad(first,a,e,h,d);
                first+=6u;
                a=e;
                d=h;
            }
        }
    }
}

fn feather(root:vec3f,dir:vec3f,n:vec3f,len:f32,c:vec3f,style:u32,divisions:u32,w:f32) {
    let along=unit(cross(n,dir));
    var prev=root;
    for(var j=1u;j<=5u;j++) {
        let t=f32(j)*0.2;
        let node=root+dir*(t*len)+n*(0.062*len*sin(t*PI));
        tube(prev,node,mix(0.0024,0.00058,t-0.2),mix(0.0024,0.00058,t),select(c,PURPLE,form()==f::PAINTED),3u);
        prev=node;
    }
    for(var k=0u;k<2u*divisions;k++){
        let flank=select(-1.0,1.0,k%2u==1u);
        let j=f32(k/2u);
        let t=(j+0.44+0.15*flank+0.105*sin(j*TURN+root.x*41.0))/f32(divisions);
        let node=root+dir*(t*len)+n*(0.062*len*sin(t*PI));
        let angle=j*TURN+flank*1.18+root.y*11.0;
        let axis=unit(along*flank+dir*(0.32+0.54*t+0.08*sin(angle)));
        let span=min(0.47*len,w)*(1.0-0.43*t)*(0.67+0.33*sin(PI*sqrt(t)))*(1.0+0.091*sin(angle));
        var col=c*(0.88+0.23*t+0.07*cos(angle));
        if form()==f::PAINTED {col=mix(col,PURPLE,0.25*pow(1.0-t,3.0));}
        segment(node,axis,n,span,len/f32(divisions)*select(0.5,0.49,style==ROUND),col,style,0.17*flank+0.18*sin(angle));
    }
    segment(root+dir*0.9*len+n*(0.062*len*sin(0.9*PI)),dir,n,len*0.21,len*0.079,c,SMALL,0.0);
}

fn maidenhair(fr:Frond,col:vec3f,open:f32) {
    let northern=form()==f::PEDATUM;
    let arms=select(6u,8u,northern);
    let m=select(5u,10u,northern);
    for(var k=0u;k<arms;k++){
        let side=select(-1.0,1.0,k%2u==1u);
        let t=(f32(k)+0.5)/f32(arms);
        let root=frond_point(fr,select(0.31+0.62*t,0.96,northern));
        let dir=select(unit(fr.side*side+fr.outward*(0.36+t*0.65)),fr.outward*cos(side*t*1.82)+fr.side*sin(side*t*1.82),northern);
        let len=select(0.34,0.44,northern)*(1.0-0.33*t)*open;
        let across=unit(cross(UP,dir));
        let rise=select(0.17,-0.08,northern);
        var prev=root;
        for(var j=1u;j<=9u;j++){
            let u=f32(j)/9.0;
            let node=root+dir*len*u+UP*len*(0.132*sin(PI*u)+rise*u)+across*0.14*side*len*u*u;
            tube(prev,node,mix(0.0023,0.0006,u-1.0/9.0),mix(0.0023,0.0006,u),CHARCOAL,4u);
            prev=node;
        }
        for(var j=0u;j<2u*m;j++){
            let flank=select(-1.0,1.0,j%2u==1u);
            let u=(f32(j/2u)+0.71+0.18*flank)/f32(m);
            let node=root+dir*len*u+UP*len*(0.132*sin(PI*u)+rise*u)+across*0.14*side*len*u*u;
            let axis=unit(across*flank+dir*(0.48+0.61*u));
            let angle=f32(j/2u)*TURN+f32(k);
            let size=len*select(0.208,0.115,northern)*(1.14-0.39*u)*(1.0+0.11*cos(angle));
            let stem=node+axis*size*0.54;
            tube(node,stem,0.0013,0.00052,CHARCOAL,3u);
            segment(stem,axis,UP,size,size*select(0.77,0.57,northern)*p.frond_width,col,FAN,0.3*sin(angle));
        }
    }
}

fn pinnae(fr:Frond,az:f32,old:f32,col:vec3f,scale:f32,open:f32,fertile:bool) {
    let g=form();
    let m=pairs(open);
    for(var j=0u;j<2u*m;j++){
        let flank=select(-1.0,1.0,j%2u==1u);
        let k=f32(j/2u);
        let stagger=0.12*sin(k*TURN+flank+az);
        let v=1.0-pow(1.0-(k+0.47+0.135*flank+stagger)/f32(m),select(1.25,1.08,fine()));
        let u=stipe()+(1.0-stipe())*v;
        let root=frond_point(fr,u);
        let axis=frond_tangent(fr,u);
        let n=unit(cross(axis,fr.side));
        let pitch=select(select(0.21,0.48,g==f::ROYAL),0.41,g==f::SWORD)+0.7*stagger;
        let dir=unit(fr.side*flank+axis*(pitch+0.45*v*v)+n*(0.16*sin(az+v*6.0)+0.55*stagger));
        let sin_v=max(0.0,sin(PI*v));
        var shape=(0.55+0.48*pow(sin_v,0.67))*(1.0-0.86*pow(v,4.0));
        if g==f::OSTRICH {shape=pow(sin_v,0.58)*(0.48+0.94*v);}
        if g==f::BRACKEN || g==f::LEATHER || (g==f::SENSITIVE && !fertile) {shape=1.32-1.19*v;}
        if g==f::DEER {shape=pow(sin_v,0.43);}
        let contracted=christmas() && v>0.69 && old<0.48;
        var len=max(0.006,select(1.0,0.53,contracted)*width()*scale*shape*vary(0.14));
        // The tips are only short while they have spores.
        let spores=contracted && has_spores();
        if contracted && dated() && !spores {len/=0.53;}
        var c=col*((0.83+0.25*v)*(1.0+0.076*sin(k*TURN+flank)));
        if g==f::PAINTED {c=mix(c,base,0.28*sin_v*sin_v);}
        if spores {c=mix(c,BRONZE,0.48);}
        if fertile && (g!=f::ROYAL || v>0.58) {
            if g==f::SENSITIVE {
                for(var b=0u;b<5u;b++){
                    segment(root+dir*f32(b)*0.014,dir,n,0.019,0.011,vec3f(0.093,0.037,0.013),ROUND,0.2);
                }
            } else if g==f::ROYAL {
                feather(root,dir,n,len*0.57,BRONZE,ROUND,5u,0.026);
            } else {
                segment(root,dir,n,len*select(0.31,0.58,g==f::DEER),select(0.008,0.014,g==f::OSTRICH),select(BRONZE,c,g==f::DEER),SMALL,0.0);
            }
        } else if fine() {
            let cuts=select(select(select(7u,6u,g==f::LADY),10u,g==f::BRACKEN),5u,g==f::ROYAL);
            let w=select(select(0.045,0.036,g==f::LADY),0.056,g==f::ROYAL || g==f::BRACKEN);
            let style=select(SMALL,ROUND,g==f::COPPER || g==f::ROYAL || g==f::LEATHER);
            feather(root,dir,n,len,c,style,cuts,w*scale*(0.56+0.44*shape));
        } else {
            var w=0.015;
            switch g {
                case f::SENSITIVE:{w=0.034;}
                case f::SWORD:{w=select(0.013,0.023,christmas());}
                case f::DEER:{w=0.018;}
                case f::BOSTON:{w=0.016;}
                default:{}
            }
            segment(root,dir,n,len,w*scale*(0.56+0.44*shape),c,select(ROUND,SAW,g==f::SWORD || g==f::OSTRICH),0.33*sin(u*7.0+az+0.65*flank));
        }
    }
}

fn ferns(i:u32) {
    let n=max(1u,u32(floor(0.5+f32(count())*p.density*select(select(1.0,1.32,variant()==2u),0.55,variant()==1u))));
    if i>=n || p.density<=0.0 {return;}
    let g=form();
    let open=opening(i,n);
    let old=age(i,n);
    panel_id=0u;
    var draws=4u*i;
    for(var j=0u;j<i;j++){
        let o=opening(j,n);
        if o<=0.064 {continue;}
        if g==f::PAW {draws++;}
        if maiden() {panel_id+=select(60u,160u,g==f::PEDATUM);}
        if !strap() && !lobed() && !maiden() {
            let segments=2u*pairs(o);
            draws+=segments;
            panel_id+=segments*select(select(select(select(1u,15u,fine()),11u,g==f::ROYAL),13u,g==f::LADY),21u,g==f::BRACKEN);
        }
    }
    state=p.seed+STEP*(1u+draws);
    if variant()==3u {base=mix(base,STRAW,0.81); accent=mix(accent,STRAW,0.91);}
    var fertile=(g==f::DEER || g==f::ROYAL || g==f::OSTRICH) && i<u32(f32(n)*select(0.19,0.24,cinnamon()));
    if renewed() {
        fertile=has_spores() && i<select(u32(f32(n)*0.24),2u,g==f::SENSITIVE);
    } else if g==f::SENSITIVE {
        let sensitive_seed=rand();
        fertile=i==0u && sensitive_seed<0.45;
    }
    let az=phase+f32(i)*TURN+noise()*0.25;
    let d=vec3f(sin(az),0,cos(az));
    let side=vec3f(cos(az),0,-sin(az));
    let vigor=vary(0.115);
    let root=d*select(select(select(0.055,0.099,g==f::NEST),0.244,g==f::BRACKEN),0.23,g==f::SENSITIVE)*sqrt(old);
    let radius=select(select(select(0.86,0.75,fine()),0.54,maiden()),0.43,g==f::SENSITIVE);
    let reach=spread()*radius*select(select(0.14+0.86*pow(old,0.68),0.42+0.64*old,christmas()),0.19,fertile)*(0.25+0.75*open)*vigor;
    var slope=0.765;
    if g==f::BOSTON || g==f::DEER || g==f::TONGUE {slope=0.89;}
    if g==f::SWORD {slope=0.825;}
    if g==f::OSTRICH || g==f::ROYAL {slope=0.51;}
    if maiden() {slope=0.38;}
    if fertile {slope=0.15;}
    if g==f::SENSITIVE {slope=0.37;}
    let end=(select(0.899,0.72,christmas())-slope*old*min(1.04,p.frond_arch)*open)*vigor*(0.69+0.31*open);
    var lift=0.084+0.166*old;
    if g==f::DEER {lift=0.08+0.108*old;}
    if g==f::BOSTON {lift=0.16+0.198*old;}
    if maiden() {lift=0.108;}
    if fertile {lift=0.041;}
    let fr=Frond(root,d,side,reach,end,lift*p.frond_arch*open,0.124*noise());
    let fresh=select(select(0.025+0.29*pow(1.0-old,1.4),0.74,g==f::PAINTED),saturate(1.2-3.4*old),g==f::COPPER);
    let hue=sin(az*3.1)*p.variation*select(1.0,0.51,lobed());
    let col=mix(base,accent,fresh)*(1.06-0.21*old+0.32*noise())*vec3f(0.89+0.24*hue,1.0,1.13-0.27*hue);
    let stem=select(select(select(mix(base,accent,0.44),BRONZE,fertile && g!=f::DEER),PURPLE,g==f::PAINTED),CHARCOAL,maiden());
    let thick=select(select(0.0048,0.008,strap()),0.0025,maiden());
    let bare=(strap() || lobed()) && open>0.064;
    let rows=select(28u,max(3u,u32(ceil(28.0*stipe()))),bare);
    let top=frond_point(fr,1.0);
    attach(11u,root,top);
    var prev=root;
    var r=thick;
    for(var j=1u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        let q=frond_point(fr,t*select(1.0,stipe(),bare));
        let tip=thick*mix(1.0,select(0.19,0.68,bare),t);
        tube(prev,q,r,tip,stem,5u);
        r=tip;
        prev=q;
    }
    if open<0.99 {
        let axis=frond_tangent(fr,1.0);
        let rad=(0.012+0.048*(1.0-open))*select(1.0,0.68,maiden());
        let curl=Crozier(unit(cross(axis,side)),axis,rad);
        prev=top;
        r=rad*0.157;
        for(var j=1u;j<=38u;j++) {
            let t=f32(j)/38.0;
            let q=top+crozier_point(curl,t);
            let tip=rad*mix(0.157,0.094,t);
            tube(prev,q,r,tip,accent,6u);
            prev=q;
            r=tip;
        }
    }
    if open<=0.064 {return;}
    let scale=(0.25+0.75*open)*p.frond_width*vigor;
    if strap() || lobed() {simple(fr,az,col,scale);}
    else if maiden() {maidenhair(fr,col,open);}
    else {pinnae(fr,az,old,col,scale,open,fertile);}
}
