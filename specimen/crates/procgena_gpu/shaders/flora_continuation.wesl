// Procgena bigleaf maple. A growing tip carries its local frame into
// the next branch order. Thin shoots turn more with each section, so a
// long leader can bend back into the light without a symmetric envelope.
//
// Each stem owns a separate crown workgroup. Recover the breadth-first
// PCG draw indices of the original growth stream without a host skeleton.
import package::flora_common::{p,axes,UP,PI,unit};
import package::flora_limb::{axis_at,clear_spray,mark_spray};
import package::flora_trim::WHOLE;
import package::streams::{qmul,axis_angle,rand,ranged,reset,counter};
import package::noise::derive;

const BRANCH_SALT=0x5e5af2f0u; // tree.skeleton.branches
const STEM_SALT=0x5efa0932u; // tree.skeleton.stems
const X=vec3f(1,0,0);
const Z=vec3f(0,0,1);
// A path has at most 6 sections. Store its rotations beyond the position
// range so fork and leaf placement can interpolate the same local frames.
const FRAMES=8u;

fn turn(q:vec4f,v:vec3f)->vec3f {
    return v+2.0*cross(q.xyz,cross(q.xyz,v)+q.w*v);
}
fn slerp(a:vec4f,b:vec4f,t:f32)->vec4f{
    let d=dot(a,b);
    let end=select(b,-b,d<0.0);
    if abs(d)>0.9995 {return normalize(mix(a,end,t));}
    let angle=acos(abs(d));
    return normalize(a*sin((1.0-t)*angle)+end*sin(t*angle));
}
fn rotation(id:u32,t:f32)->vec4f{
    let n=axes[id].segments;
    let x=t*f32(n);
    let k=min(n,u32(x));
    // Preserve the reversed orientation interpolation in skeleton::place.
    return slerp(axes[id].points[FRAMES+min(n,k+1u)],axes[id].points[FRAMES+k],fract(x));
}
fn tilt(q:vec4f,bend:f32,twist:f32,limit:f32)->vec4f {
    let right=turn(q,X);
    let up=turn(q,UP);
    let forward=turn(q,Z);
    var x=atan2(-forward.y,forward.z);
    let y=asin(clamp(forward.x,-1.0,1.0));
    var z=atan2(-up.x,right.x);
    if abs(forward.x)>=0.9999999 {x=atan2(up.z,up.y);z=0.0;}
    x+=ranged(-bend,bend);
    z+=ranged(-bend,bend);
    let xy=qmul(axis_angle(X,x),axis_angle(UP,y));
    var result=normalize(qmul(qmul(xy,axis_angle(Z,z)),axis_angle(UP,twist)));
    let dir=turn(result,UP);
    let angle=acos(clamp(dot(up,dir),-1.0,1.0));
    if angle>limit {
        result=qmul(axis_angle(unit(cross(dir,up)),angle-limit),result);
    }
    return result;
}
fn slot_order(n:u32)->array<u32,16>{
    var order:array<u32,16>;
    for(var i=0u;i<n;i++){order[i]=i;}
    for(var j=n;j>1u;j--){
        let k=min(j-1u,u32(rand()*f32(j)));
        let tmp=order[j-1u];
        order[j-1u]=order[k];
        order[k]=tmp;
    }
    return order;
}
fn taper(rank:u32,t:f32)->f32 {
    return 1.0-t*select(select(0.6,1.0,rank==3u),0.61,rank==0u);
}
fn path(id:u32,parent:u32,rank:u32,t:f32,origin:vec3f,initial:vec4f,radius:f32,n:u32){
    let total=p.height;
    let remainder=total*(1.0-p.start);
    let distances=vec4f(total*p.start,vec3f(1.91,1.46,0.99)*(remainder/4.36));
    let step=distances[rank]/f32(n);
    let bends=vec4f(p.bend,p.irregularity,p.irregularity*0.26/0.34,p.irregularity*0.5);
    let twist=select(0.0,p.twist,rank==0u);
    axes[id].parent=parent;
    axes[id].t=t;
    axes[id].segments=n;
    axes[id].radius=radius;
    axes[id].level=rank;
    axes[id].sides=vec4u(16,12,7,3)[rank];
    axes[id].phase=2.0*PI*fract(f32(id)*0.618034);
    axes[id].tint_foot=vec3f(1.0);
    axes[id].tint_tip=vec3f(1.0);
    axes[id].end=0.0;
    axes[id].reach=1.0;
    axes[id].saw.state=WHOLE;
    clear_spray(id);
    var q=initial;
    var pt=origin;
    for(var i=0u;i<=n;i++){
        axes[id].points[i]=vec4f(pt,0.0);
        axes[id].points[i+FRAMES]=q;
        if i==n {break;}
        let r=max(0.0001,radius*taper(rank,f32(i)/f32(n)));
        let amount=bends[rank]*max(1.0,sqrt(0.1/r));
        pt+=turn(q,UP)*step;
        q=tilt(q,amount,twist,0.8*asin(min(step/r,1.0)));
    }
}
fn base_id(i:u32)->u32{
    return select(0u,p.s.first-p.s.stems+i,i!=0u);
}
fn maple_stems(){
    let n=p.s.stems;
    reset(derive(p.seed,STEM_SALT));
    let phase=rand();
    let order=slot_order(n);
    for(var i=0u;i<n;i++){
        reset(derive(p.seed,STEM_SALT));
        counter=n+2u*i;
        var point=vec3f(0);
        var frame=vec4f(0,0,0,1);
        if n>1u {
            let az=2.0*PI*(phase+(f32(order[i])+ranged(-0.5,0.5))/f32(n));
            let spread=sqrt(rand());
            let heading=axis_angle(UP,az);
            frame=qmul(heading,axis_angle(X,p.s.stem_angle*spread));
            point=turn(heading,Z)*(p.radius*spread);
        }
        reset(derive(p.seed,BRANCH_SALT));
        counter=12u*i;
        path(base_id(i),0u,0u,0.0,point,qmul(axis_angle(Z,-p.lean),frame),p.radius,6u);
    }
}
fn shoot_count()->u32{return 1u+u32(round(4.0*p.density));}
fn child(id:u32,parent:u32,rank:u32,t:f32,az:f32,tip:bool){
    var frame=rotation(parent,t);
    var r=axes[parent].radius*taper(rank-1u,t);
    var sections=axes[parent].segments;
    if !tip {
        let angle=select(55.0,50.0,rank==3u)*2.0*p.spread*PI/180.0;
        frame=qmul(frame,qmul(axis_angle(UP,az),axis_angle(X,angle)));
        r*=select(0.6,0.67,rank==3u);
        sections=select(5u,3u,rank==3u);
    }
    path(id,parent,rank,t,axis_at(parent,t),frame,r,sections);
}
// A rank consumes two bend draws per section and three draws per side
// child (azimuth, permutation and two offsets). A final shoot also uses
// one tip-size draw plus four draws per lateral card.
fn maple_crown(i:u32)->u32{
    let first=p.s.first+i*p.stride;
    let n=p.s.stems;
    let nf=p.forks;
    let ns=p.shoots;
    let bough_draws=12u+3u*(nf-1u);
    let fork_draws=10u+3u*(ns-1u);
    let twig_draws=6u+1u+4u*(shoot_count()-1u);
    let second=n*(12u+bough_draws);
    let third=second+n*(nf*fork_draws+2u);
    reset(derive(p.seed,BRANCH_SALT));
    counter=n*12u+i*bough_draws;
    child(first,base_id(i),1u,1.0,0.0,true);
    let offset=rand();
    let slots=slot_order(nf-1u);
    var next=first+1u;
    for(var f=0u;f<nf;f++){
        var t=1.0;
        var a=0.0;
        if f>0u {
            counter=n*12u+i*bough_draws+12u+nf-1u+2u*(f-1u);
            t=0.3+(f32(f-1u)+rand())*0.7/f32(nf-1u);
            a=2.0*PI*(offset+(f32(slots[f-1u])+ranged(-0.5,0.5))/f32(nf-1u));
        }
        let fork=next;
        next++;
        counter=second+(i*nf+f)*fork_draws+2u*(i+min(f,1u));
        child(fork,first,2u,t,a,f==0u);
        let base=rand();
        let order=slot_order(ns-1u);
        let start=counter;
        for(var j=0u;j<ns;j++){
            var u=1.0;
            var az=0.0;
            if j>0u {
                counter=start+2u*(j-1u);
                u=0.1+(f32(j-1u)+rand())*0.9/f32(ns-1u);
                az=2.0*PI*(base+(f32(order[j-1u])+ranged(-0.5,0.5))/f32(ns-1u));
            }
            let prev=i*nf+f;
            // First shoot inherits the fork's segment count (6 or 5).
            counter=third+(prev*ns+j)*twig_draws+4u*(prev+min(j,1u))+2u*(i+min(f+j,1u));
            child(next,fork,3u,u,az,j==0u);
            axes[next].bud_seed=counter;
            mark_spray(next,axis_at(fork,0.59),0.96,1.0);
            next++;
        }
    }
    return next;
}
