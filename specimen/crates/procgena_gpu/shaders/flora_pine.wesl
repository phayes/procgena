// pine.js and spruce.js. Distances are metres throughout, including the
// dimensions from each needle donor. A pine fascicle shares one socket.
import package::flora_paint_common::{p,PI};
import package::flora_shoot::{rnd,jitter,stem,bud,needle,side_of,radial};

// The directions along, across and out of one twig.
struct Twig {axis:vec3f, side:vec3f, front:vec3f}

// Adds a twig, with a bud at its end if it is the last one on its branch.
fn pine_twig(a:vec3f,b:vec3f,radius:f32,last:bool)->Twig {
    stem(a,b,radius,false);
    let axis=normalize(b-a);
    if last {bud(b,axis,radius*1.38);}
    let side=side_of(axis);
    return Twig(axis,side,cross(side,axis));
}

// Adds the needles of one bundle. `slope` is the angle between the bundle and the plane
// across the twig. Lax needles (`p.weep`) first follow the twig, then bend out and down.
fn fascicle(base:vec3f,twig:Twig,az:f32,slope:f32,splay:f32,size:f32,light:f32,sag:f32){
    for(var k=0.0;k<p.tuft;k+=1.0){
        let angle=(k+0.25*jitter())*2.0*PI/p.tuft;
        let theta=az+cos(angle)*splay;
        let up=slope+sin(angle)*splay*0.69;
        let d=radial(twig.side,twig.front,theta)*cos(up)+twig.axis*sin(up);
        var tip=base+d*size*(0.92+0.13*rnd());
        var mid=mix(base,tip,0.5)+twig.axis*size*0.1*sag;
        mid.z+=size*0.12*sag;
        tip.z-=size*0.4*sag;
        tip.y=max(0.018*p.shoot_length,tip.y);
        needle(base,mid,tip,0.00083,light+0.24*d.z+0.29*jitter(),sag>0.0);
    }
}

// How many needles to grow compared with an ordinary shoot.
fn fullness()->f32 {return 0.52+0.059*p.pairs;}

// A slim brush of short needles that last for many years, as on a bristlecone pine.
fn foxtail_brush(a:vec3f,b:vec3f,start:f32,last:bool){
    let radius=min(0.005,p.shoot_length*0.011)*select(1.0,0.8,start>0.0);
    let twig=pine_twig(a,b,radius,last);
    let sites=max(1.0,round(length(b-a)*fullness()*3400.0/p.tuft));
    let turn=rnd()*2.0*PI;
    for(var i=0.0;i<sites;i+=1.0){
        let t=(i+0.5+0.35*jitter())/sites;
        let age=mix(start,1.0,t);
        if age<0.05 {continue;}
        let slope=p.rise*0.92+0.31*age+select(0.0,0.44*pow(max(t,0.0),4.0),last)+0.2*jitter();
        let az=turn+i*2.39996+0.21*jitter();
        let splay=0.31+0.19*rnd();
        let size=p.blade_length*(0.72+0.36*rnd())*select(1.0,1.0-0.13*pow(max(t,0.0),7.0),last);
        fascicle(mix(a,b,t),twig,az,clamp(slope,0.1,1.44),splay,size,0.08+0.52*age,0.0);
    }
}

// One round tuft of straight needles at the end of a twig, whose older wood is bare.
fn tuft_brush(a:vec3f,b:vec3f,twig:Twig,size:f32,count:f32){
    let run=min(length(b-a)*0.8,size*0.5);
    let turn=rnd()*2.0*PI;
    for(var i=0.0;i<count;i+=1.0){
        let t=max(0.0,(i+0.5+0.35*jitter())/count);
        // The oldest needles bend back past the horizontal.
        let slope=-0.2+(0.75+0.55*p.rise)*pow(t,0.85)+0.42*pow(t,5.0)+0.7*p.weep+0.13*jitter();
        let az=turn+i*2.39996+0.3*jitter();
        let splay=0.035+0.05*rnd();
        let reach=size*(0.8+0.2*rnd());
        fascicle(b-twig.axis*run*(1.0-t),twig,az,min(1.5,slope),splay,reach,0.16+0.42*t,p.weep);
    }
}

// Several slim brushes that leave the older wood and curve up beside the leading one.
fn foxtail(tile:u32,tip:f32,lean:f32){
    let s=p.span;
    let size=p.blade_length;
    var origin=vec3f(0);
    for(var i=0u;i<=4u;i++){
        var t=1.0;
        if i<4u {t=0.14+0.62*(f32(i)+0.3*rnd())/4.0;}
        let node=pine_axis(t,tip,lean);
        foxtail_brush(origin,node,t*0.7,i==4u);
        if i<4u {
            let sign=select(1.0,-1.0,(i+tile)%2u==1u);
            let run=tip*(0.34+0.16*rnd())*(1.1-0.45*t);
            let out=sign*min(run*0.72,s*0.96-size-sign*node.x);
            let joint=node+vec3f(out*0.6,run*0.34,s*0.2*jitter());
            let end=node+vec3f(out,min(run*0.92,tip-node.y),joint.z*0.6);
            foxtail_brush(node,joint,0.25,false);
            foxtail_brush(joint,end,0.6,true);
        }
        origin=node;
    }
}

// Point at `t` along the leading twig, which ends at height `tip`.
fn pine_axis(t:f32,tip:f32,lean:f32)->vec3f {
    return vec3f(lean*t+0.085*p.span*sin(PI*t),tip*t,p.span*0.16*t*t);
}

fn pine(tile:u32){
    let l=p.shoot_length;
    let s=p.span;
    let size=p.blade_length;
    let bristlecone=size<=0.03;
    let tip=l*0.965-size*select(1.0,1.07,bristlecone);
    let lean=s*(p.leaf_bend+0.19*jitter());
    let phase=rnd()*PI*2.0;
    if bristlecone {foxtail(tile,tip,lean);return;}

    // Longer needles leave room for fewer side twigs.
    let ratio=size/l;
    var laterals=select(select(4u,3u,ratio>0.2),2u,ratio>0.3);
    if p.tip_spray!=0u && ratio>0.3 {laterals=0u;}
    let each=round(68.0*fullness()/(1.0+0.22*f32(laterals)));
    let radius=min(0.005,l*0.011);
    var origin=vec3f(0);
    for(var i=0u;i<=laterals;i++){
        let last=i==laterals;
        var t=1.0;
        if !last {t=0.16+0.5*(f32(i)+0.4+0.15*jitter())/f32(laterals);}
        let node=pine_axis(t,tip,lean);
        let twig=pine_twig(origin,node,radius*(1.0-0.4*t),last);
        if last {
            tuft_brush(origin,node,twig,size,each);
            break;
        }

        // Alternate the side twigs, and let each end in a tuft of its own.
        let reach=size*(0.82+0.12*rnd());
        let sign=select(1.0,-1.0,(i+tile)%2u==1u);
        let across=max(s*0.3,s*0.97-reach);
        let x=node.x*0.5+sign*across*(0.86+0.14*rnd());
        let y=min(tip,node.y+across*(0.45+0.4*rnd()));
        let b=vec3f(x,y,node.z+s*0.34*sin(phase+2.4*f32(i)));
        tuft_brush(node,b,pine_twig(node,b,radius*0.57,true),reach,each);
        origin=node;
    }
}
fn spruce_twig(a:vec3f,b:vec3f,order:u32,fresh:f32,terminal:bool){
    let axis=normalize(b-a);
    let side=side_of(axis);
    let face=cross(side,axis);
    let r=select(select(0.001,0.0017,order==1u),0.0032-0.0019*fresh,order==0u);
    // Short needles hide little of the twigs, so keep the young ones green.
    stem(a,b,r,order>0u && p.blade_length<=0.0151);
    if terminal {bud(b,axis,select(0.0021,0.0014,order==2u));}
    let density=(1.0+p.pairs*0.02)*select(1.0,0.54,order==0u);
    let sites=max(2.0,round(length(b-a)*density/(select(0.00145,0.001,p.blade_length<=0.008)*p.tuft)));
    let phase=rnd()*6.28;
    for(var i=0.0;i<sites;i+=1.0){
        let t=(i+0.5+0.29*jitter())/sites;
        let root=mix(a,b,t);
        for(var k=0.0;k<p.tuft;k+=1.0){
            let angle=phase+i*2.39996+0.27*jitter()+k*6.283/p.tuft;
            let slope=clamp(p.rise*1.46+0.26*jitter()+0.52*pow(t,5.0),0.04,1.28);
            let dir=normalize(radial(side,face*p.thickness,angle))*cos(slope)+axis*sin(slope);
            let reach=mix(p.shortest,p.blade_length,0.15+0.7*rnd()+0.15*sin(3.14*t));
            let light=0.05+0.37*fresh+0.18*t+0.34*jitter()+dir.z*0.24;
            needle(root,root,root+dir*reach,0.00083,light,false);
        }
    }
}
fn spruce(tile:u32){
    let l=p.shoot_length;
    let s=p.span;
    let m=p.blade_length;
    let freq=select(clamp(0.54*l/m/32.0,0.21,0.64),0.95,m<=0.008);
    let count=clamp(round(p.pairs*(freq+0.15*rnd())),5.0,19.0);
    let reach=min(0.23*l,m);
    let leader=l*0.955-reach;
    let lean=s*(jitter()*0.19+p.leaf_bend);
    let curve=s*(0.065+rnd()*0.14)*select(-1.0,1.0,tile%2u==1u);
    var prev=vec3f(0);
    for(var i=0.0;i<=count;i+=1.0){
        var f=1.0;
        if i<count {f=0.065+0.81*(i+0.39+jitter()*0.32)/count;}
        let node=vec3f(lean*f+curve*sin(3.14*f),leader*f,s*0.14*f*f);
        spruce_twig(prev,node,0u,f,i==count);
        prev=node;
        if i==count {break;}
        let flank=select(-1.0,1.0,(u32(i)+tile)%2u==1u);
        let wide=(s*0.91-flank*node.x)*(1.0-0.68*f*f);
        let x=flank*max(s*0.1,wide-reach*0.74)*(0.62+0.38*rnd());
        let y=min(leader*(1.0-f)*0.85,s*(p.sweep+0.31+0.62*rnd()));
        let delta=vec3f(x,y,s*(0.44*jitter()+0.13));
        let forks=select(1.0,2.0,m<0.018)+floor(rnd()*select(3.0,2.0,m>=0.024));
        var last=node;
        for(var j=0.0;j<=forks;j+=1.0){
            var u=1.0;
            if j<forks {u=(j+0.6+0.22*jitter())/(forks+0.5);}
            let knot=node+delta*u+vec3f(x*0.12,-y*0.13,0)*sin(PI*u);
            spruce_twig(last,knot,1u,u*0.7+f*0.3,j==forks);
            last=knot;
            if j==forks {break;}
            let k=select(-1.0,1.0,j%2.0!=0.0)*flank;
            let off=vec3f(x*0.24-k*y*0.32,y*0.28+k*x*0.38,s*0.32*jitter());
            var tip=knot+off*(0.36+0.61*rnd());
            let lim=clamp(s*0.96-reach,s*0.4,s*0.84);
            tip.x=clamp(tip.x,-lim,lim);
            tip.y=min(leader,tip.y);
            spruce_twig(knot,tip,2u,0.65+0.35*f,true);
        }
    }
}
