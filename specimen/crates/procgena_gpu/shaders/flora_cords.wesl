// Conifer shoots made of thin cords wrapped in tiny scales: the hanging whipcords of a
// silver pine and the flat, fern-like sprays of a kawaka. From ProcThreeTree's
// new-zealand/giants-models.js.
import package::flora_paint_common::{p,PI};
import package::flora_shoot::{rnd,jitter,stem,needle};

// Whether shoot `tile` starts to the left at its `i`th fork.
fn flipped(i:u32,tile:u32)->f32 {return select(1.0,-1.0,(i+tile)%2u==1u);}

// A point on the growing end of a cord, and the angle it is heading in.
struct Tip {at:vec3f, heading:f32, ended:bool}

// Grows a cord on by one part of about `run`, with pairs of scales pressed to it.
// The first part of the shoot is bare wood.
fn cord_part(tip:Tip,part:f32,order:f32,bare:bool)->Tip {
    let run=part*(0.9+0.2*rnd());
    var b=tip.at+run*vec3f(sin(tip.heading),cos(tip.heading),0.22*jitter()-0.06);
    b.x=clamp(b.x,-0.95*p.span,0.95*p.span);
    b.y=clamp(b.y,0.0,0.98*p.shoot_length);
    let long=distance(tip.at,b);
    if long<0.004 {return Tip(tip.at,tip.heading,true);}
    stem(tip.at,b,0.0019-0.0003*order,!bare);
    if bare {return Tip(b,tip.heading,false);}

    // Alternate the pairs between the flanks and the faces of the cord.
    let size=p.blade_length;
    let axis=(b-tip.at)/long;
    let flank=normalize(vec3f(axis.y,-axis.x,0.0));
    let face=cross(flank,axis);
    let pairs=max(1.0,round(long/(size*1.25)));
    for(var i=0.0;i<pairs;i+=1.0){
        let root=mix(tip.at,b,(i+0.3)/pairs);
        let side=select(flank,face,i%2.0==1.0)*size;
        for(var s=-1.0;s<=1.0;s+=2.0){
            let end=root+axis*size*0.95+side*s*0.42;
            let mid=mix(root,end,0.5)+side*s*0.14;
            needle(root,mid,end,p.radius,0.32+0.16*order+0.22*rnd(),true);
        }
    }
    return Tip(b,tip.heading,false);
}

// Long, thin cords that fork a few times at a narrow angle.
fn whipcord(tile:u32){
    var main=Tip(vec3f(0),0.05*jitter(),false);
    let reach=0.97*p.shoot_length;
    let parts=p.laterals+1u;
    for(var k=0u;k<parts;k++){
        main=cord_part(main,reach/f32(parts),0.0,k==0u);
        if main.ended {return;}
        if k+1u<parts {
            let s=flipped(k,tile);
            let turn=s*(0.52+0.14*jitter());
            let left=reach*(1.0-f32(k+1u)/f32(parts));
            side_cord(Tip(main.at,main.heading+turn,false),left*0.88,tile);
            main.heading-=s*0.1;
        }
        main.heading+=0.07*jitter()-0.12*main.heading;
    }
}
// A cord that leaves the main one, with two short ones of its own.
fn side_cord(start:Tip,reach:f32,tile:u32){
    var tip=start;
    for(var k=0u;k<3u;k++){
        tip=cord_part(tip,reach/3.0,1.0,false);
        if tip.ended {return;}
        if k<2u {
            let s=flipped(k,tile);
            let turn=s*(0.52+0.14*jitter());
            let twig=cord_part(Tip(tip.at,tip.heading+turn,false),reach*(1.0-f32(k+1u)/3.0)*0.8,2.0,false);
            if !twig.ended {_=jitter();}
            tip.heading-=s*0.1;
        }
        tip.heading+=0.07*jitter()-0.12*tip.heading;
    }
}

// A straight cord in a flat spray, with a pair of scales at even steps. On sprays with
// squared cords every second pair turns on to the two faces.
fn spray_cord(foot:vec3f,to:vec3f,radius:f32,age:f32){
    stem(bounded(foot),bounded(to),radius,true);
    let run=distance(foot,to);
    let axis=(to-foot)/run;
    let flank=normalize(vec3f(axis.y,-axis.x,0.0));
    let face=cross(flank,axis);
    let n=max(1.0,round(run/p.cord_gap));
    for(var i=0.0;i<n;i+=1.0){
        let t=(i+0.4)/n;
        let root=mix(foot,to,t);
        let reach=p.blade_length*(1.0-0.3*pow(t,4.0))*(0.95+0.1*rnd());
        let turned=p.square_cords!=0u&&i%2.0==1.0;
        for(var s=-1.0;s<=1.0;s+=2.0){
            let dir=select(flank,face,turned)*s*cos(p.cord_tilt)+axis*sin(p.cord_tilt);
            let tip=root+dir*reach;
            let mid=mix(root,tip,0.5)-axis*0.06*reach;
            let light=0.3+0.4*age*t+0.2*rnd()+select(0.0,0.12*s,turned);
            needle(bounded(root),bounded(mid),bounded(tip),p.radius,light,true);
        }
    }
}
// Keeps a point inside the picture.
fn bounded(q:vec3f)->vec3f {
    return vec3f(clamp(q.x,-0.985*p.span,0.985*p.span),clamp(q.y,0.0,0.99*p.shoot_length),q.z);
}
fn spray_axis(t:f32,bow:f32)->vec3f {
    return vec3f(p.span*bow*sin(PI*t),p.shoot_length*0.975*t,-0.2*p.span*t*t);
}

// A flat frond of scale leaves that divides twice. Side shoots alternate at even steps
// along one leader, and each carries a comb of short cords in the same plane.
fn fern_spray(tile:u32){
    let l=p.shoot_length;
    let s=p.span;
    let square=p.square_cords!=0u;
    let bow=0.06*jitter();
    var last=spray_axis(0.0,bow);
    let count=2u*p.laterals;
    for(var i=0u;i<count;i++){
        let t=0.05+0.87*(f32(i)+0.5)/f32(count);
        let node=spray_axis(t,bow);
        stem(last,node,0.0021*(1.15-t),t>0.45);
        last=node;

        // The outline is a long triangle, narrow again at the very base.
        let side=flipped(i,tile);
        let reach=s*0.98*pow(1.0-t,0.72)*min(1.0,0.62+2.6*t)*(0.9+0.16*rnd());
        let lean=p.cord_angle*(1.06-0.32*t)+0.08*jitter();
        var tip=node+reach*vec3f(side*sin(lean)*1.02,cos(lean)*1.15,0.1*jitter()-0.12);
        tip.y=min(tip.y,l*0.965);
        let run=distance(tip,node);
        let axis=(tip-node)/run;
        let flank=normalize(vec3f(axis.y,-axis.x,0.0));
        let pairs=max(1.0,round(p.cord_fingers*run/(s*1.1)));
        var foot=node;
        for(var k=0.0;k<pairs;k+=1.0){
            let u=0.12+0.78*(k+0.5)/pairs;
            let joint=mix(node,tip,u);
            spray_cord(foot,joint,0.0011,0.5);
            foot=joint;
            let long=run*select(0.27,0.36,square)*pow(1.0-u,0.55)*min(1.0,0.7+u);
            for(var hand=-1.0;hand<=1.0;hand+=2.0){
                let splay=p.cord_angle*0.92;
                var end=joint+long*(flank*hand*sin(splay)+axis*cos(splay));
                end.z+=0.05*long*jitter();
                spray_cord(joint,end,0.00075,0.9);
            }
        }
        spray_cord(foot,tip,0.0008,1.0);
    }
    spray_cord(last,spray_axis(1.0,bow),0.001,1.0);
}
