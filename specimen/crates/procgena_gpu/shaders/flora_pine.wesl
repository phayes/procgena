// pine.js and spruce.js. Distances are metres throughout, including the
// dimensions from each needle donor. A pine fascicle shares one socket.
import package::flora_paint_common::{p,PI};
import package::flora_shoot::{rnd,jitter,stem,bud,needle,side_of,radial};

fn pine_branch(a:vec3f,b:vec3f,leader:bool,start:f32,end:f32,bare_base:f32){
    let l=p.shoot_length;
    let size=p.blade_length;
    let short=size<0.07;
    let bristlecone=size<=0.03;
    let radius=min(0.005,l*0.011)*select(0.57,1.0-0.48*start,leader);
    stem(a,b,radius,false);
    let axis=normalize(b-a);
    if end==1.0 {bud(b,axis,radius*1.38);}
    let bare=select(0.09,bare_base,leader);
    if end<=bare {return;}
    let low=max(0.0,(bare-start)/(end-start));
    let side=side_of(axis);
    let front=cross(side,axis);
    let density=(0.52+0.059*p.pairs)*select(select(630.0,970.0,short),5400.0,bristlecone)*select(1.0,1.54,p.tip_spray!=0u);
    let sites=max(1.0,round(length(b-a)*(1.0-low)*density/p.tuft));
    let turn=rnd()*2.0*PI;
    let fall=min(0.27,size*0.56+0.18*p.weep);
    for(var i=0.0;i<sites;i+=1.0){
        let t=low+(1.0-low)*(i+0.5+0.35*jitter())/sites;
        let base=mix(a,b,t);
        let age=mix(start,end,t);
        let az=turn+i*2.39996+0.21*jitter();
        let slope=clamp(p.rise*0.92+0.31*age+0.44*pow(age,4.0)+0.2*jitter(),0.16,1.44);
        let reach=size*(0.72+0.36*rnd())*(1.0-0.13*pow(age,7.0));
        let splay=select(0.12,0.31,bristlecone)+0.19*rnd();
        for(var k=0.0;k<p.tuft;k+=1.0){
            let angle=(k+0.25*jitter())*2.0*PI/p.tuft;
            let theta=az+cos(angle)*splay;
            let up=slope+sin(angle)*splay*0.69;
            var d=radial(side,front,theta)*cos(up)+axis*sin(up);
            d.z-=p.weep*(1.0-age*0.63);
            d=normalize(d);
            var tip=base+d*reach*(0.92+0.13*rnd());
            tip.y=max(0.018*l,tip.y);
            var mid=mix(base,tip,0.5)+axis*reach*fall*(0.55-age*0.22);
            mid.z+=reach*fall*0.42;
            if !short {tip.z-=reach*fall*(0.52-age*0.26);}
            let light=0.06+0.52*age+0.24*d.z+0.29*jitter()+select(0.0,0.02,leader);
            needle(base,mid,tip,0.00083,light,!short);
        }
    }
}
fn pine(){
    let l=p.shoot_length;
    let size=p.blade_length;
    let tip=l*0.965-size*1.07;
    let lean=p.span*(p.leaf_bend+0.19*jitter());
    let forks=select(clamp(round(l/(size*1.75)),3.0,7.0),1.0,size<=0.03);
    var n=select(3.0,0.0,size/l>0.2);
    if p.tip_spray==0u {n=forks+floor(rnd()*3.0);}
    var bare=select(0.19,0.09,size<0.07);
    if size<=0.03 {bare=0.028;}else if p.tip_spray!=0u {bare=0.23+0.29*rnd();}
    let phase=rnd()*PI*2.0;
    var origin=vec3f(0);
    var start=0.0;
    for(var i=0.0;i<=n;i+=1.0){
        let j=floor(i/3.0);
        var t=1.0;
        if i<n {
            if p.tip_spray!=0u {t=0.41+i*0.061+0.025*jitter();}
            else {t=0.13+0.54*(j+0.32+0.17*(i%3.0)+0.07*jitter())/ceil(n/3.0);}
        }
        let node=vec3f(lean*t+0.085*p.span*sin(PI*t),tip*t,p.span*0.16*t*t);
        pine_branch(origin,node,true,start,t,bare);
        if t<1.0 {
            let a=phase+(i%3.0)*2.0*PI/3.0+j*2.4+0.27*jitter();
            let across=max(p.span*0.32,p.span*0.98-size*0.63);
            let x=cos(a)*across*(0.83+0.16*rnd());
            let y=tip*(t+(1.0-t)*(0.32+0.52*rnd()));
            pine_branch(node,vec3f(x,y,sin(a)*p.span*0.45+p.span*0.14),false,0.0,1.0,bare);
        }
        origin=node;
        start=t;
    }
}
fn spruce_twig(a:vec3f,b:vec3f,order:u32,fresh:f32,terminal:bool){
    let axis=normalize(b-a);
    let side=side_of(axis);
    let face=cross(side,axis);
    let r=select(select(0.001,0.0017,order==1u),0.0032-0.0019*fresh,order==0u);
    stem(a,b,r,false);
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
