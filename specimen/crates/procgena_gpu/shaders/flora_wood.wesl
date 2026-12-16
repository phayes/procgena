// Growth paths keep their original stations. Render detail samples these
// stations, without moving the attachment used by a child or its leaf spray.
import package::flora_common::{skin_tag,tag,bone,grid_size,p,axes,vertices,Point,UP,PI,unit,emit,reserve,trunk_samples};
import package::flora_socket::{sample_path,trunk_cols,trunk_rows,junction,collar,roots,reserve_roots,quad};
import package::flora_bark::relief;
import package::flora_paint_common::noise;

fn safe(v:vec3f,fallback:vec3f)->vec3f {
    return select(fallback,unit(v),dot(v,v)>1e-12);
}
struct Ring {
    center:vec3f, axis:vec3f, other:vec3f, dir:vec3f,
    t:f32, radius:f32, flare:f32, distance:f32,
}

fn fluting(a:f32,t:f32,phase:f32) -> f32 {
    return 0.029*sin(13.0*a+5.0*t+phase)+0.019*sin(9.0*a-6.0*t+phase);
}

fn profile(a:f32,t:f32) -> f32 {
    return 1.0+0.056*sin(5.0*a+3.0*t)+0.035*cos(3.0*a-2.0*t);
}

fn sample_ring(id:u32,r:Ring,f:f32)->Point {
    let level=axes[id].level;
    let stem=level==0u;
    let phase=axes[id].phase;
    let a=f*2.0*PI;
    let t=r.t;
    let n=r.axis*cos(a)+r.other*sin(a);
    var ripple=0.0;
    if stem {
        ripple=0.012*sin(23.0*a+2.0*sin(9.0*t+phase)+sin(41.0*t))
            +0.007*sin(29.0*a+t*25.0+phase)+0.003*cos(a*44.0+12.0*t);
    }
    let k=select(1.0,0.31,p.bands!=0u && stem)*(ripple+fluting(a,t,phase))+profile(a,t)
        +r.flare*(1.0+select(0.35,0.56,p.bush!=0u)*cos(9.0*a+2.0*t));
    let circumference=2.0*PI*axes[id].radius;
    let loops=max(1.0,floor(circumference/(0.91*p.bark_scale)+0.5));
    let tile=select(min(1.14*p.bark_scale,max(circumference*1.6,0.15)),2.8*p.bark_scale,p.ringed!=0u);
    var uv=vec2f(f*loops,r.distance/tile)+phase;
    var stain=0.0;
    var displacement=0.0;
    if stem {
        let drift=noise(vec2f(f,t),5u,11u)-0.5;
        uv.x+=0.12*drift+0.14*sin(9.0*t+phase);
        uv.y+=select(0.78,0.055,p.bands!=0u)*(0.16*drift+0.073*cos(3.0*a+4.0*t));
        stain=noise(vec2f(f,t),8u,6u)-0.5;
        displacement=min(0.019*p.bark_scale,r.radius*0.065)*relief(uv);
    }
    let upper=select(smoothstep(p.bark_transition-0.052,p.bark_transition+0.074,r.center.y/p.height+0.062*stain),0.0,p.bark_transition>=1.0);
    let age=max(upper,min(1.0,(f32(level)+t)*0.44)*p.twig_smooth);
    var pos=r.center+n*(k*r.radius+displacement*(1.0-age));
    pos.y=select(max(0.0,pos.y),0.0,stem && t==0.0 && p.bush==0u);
    let moss=p.weathering*max(0.0,1.0-pos.y/(p.height*0.21))*(0.6+0.4*sin(4.0*a+phase+t*15.0));
    let ao=(0.6+0.4*min(t*7.0,1.0))*(0.68+0.32*min(1.0,pos.y/(0.06*p.height)));
    let colour=(1.0+vec3f(-0.52,0.09,-0.45)*moss)*ao*(1.0+stain*0.49)*(1.0+(p.young-1.0)*age*select(0.38,1.0,upper>0.001));
    let slope=0.12*sin(5.0*a+3.0*t)+0.1*cos(13.0*a+5.0*t+phase)+r.flare*0.39*sin(9.0*a+2.0*t);
    let normal=unit(n+r.axis*(-slope*sin(a))+r.other*(slope*cos(a))+r.dir*select(0.05,0.065+r.flare*0.38,stem));
    return Point(pos,normal,colour,uv,1u);
}

// Advance the radial basis through every station, even when the output
// grid drops a ring. The bark seam then stays fixed as detail changes.
fn transport(id:u32,row:u32,rows:u32,previous:Ring) -> Ring {
    let level=axes[id].level;
    let stem=level==0u;
    let tip=select(clamp(p.tip_radius,0.01,0.5),0.027,stem);
    let exponent=select(0.86,select(0.89,0.76,p.bush!=0u || p.fir!=0u),stem);
    let t=f32(row)/f32(rows);
    let center=sample_path(id,t);
    let before=sample_path(id,f32(max(row,1u)-1u)/f32(rows));
    let after=sample_path(id,f32(min(rows,row+1u))/f32(rows));
    let dir=safe(after-before,UP);
    var axis=select(previous.axis,vec3f(1,0,0),row==0u);
    if abs(dot(axis,dir))>0.98 {axis=UP;}
    axis=safe(axis-dir*dot(axis,dir),vec3f(1,0,0));
    let other=safe(cross(dir,axis),vec3f(0,0,1));
    let swelling=select(1.0,1.0+0.28*exp(-15.0*t),level==1u || level==2u);
    let radius=axes[id].radius*mix(swelling*(tip+(1.0-tip)*pow(1.0-t,exponent)),1.0,axes[id].end);
    return Ring(center,axis,other,dir,t,radius,select(0.0,p.flare*exp(-20.0*t),stem),
        previous.distance+distance(before,center));
}

fn prepare_trunk(lane:u32) {
    let rows=trunk_rows();
    let cols=trunk_cols();
    var ring:Ring;
    for(var row=0u;row<=rows;row++){
        ring=transport(0u,row,rows,ring);
        for(var col=lane;col<=cols;col+=32u){
            trunk_samples[row*(cols+1u)+col]=sample_ring(0u,ring,f32(col)/f32(cols));
        }
    }
}

fn grid_point(id:u32,ring:Ring,row:u32,col:u32,cols:u32) -> Point {
    if id==0u {return trunk_samples[row*(cols+1u)+col];}
    return sample_ring(id,ring,f32(col)/f32(cols));
}

fn station(i:u32,total:u32,steps:u32) -> u32 {
    return (2u*i*total+steps)/(2u*steps);
}

var<workgroup> strip_start:u32;

fn wood(id:u32,lane:u32){
    let level=axes[id].level;
    let stem=id==0u;
    let distant=p.factor<0.03;
    let segments=axes[id].segments;
    let visible=segments>0u && !(distant && level>=3u);
    let root=p.bush==0u && id>=1u && id<=9u;
    let cols=select(max(3u,grid_size(axes[id].sides,p.ring_res)),trunk_cols(),stem);
    let rows=max(2u,grid_size(segments,p.curve_res));
    let joint=junction(id,rows);
    let extra=select(0u,5u,joint.k!=0u);
    let step=sqrt(p.factor);
    let min_h=select(select(1u,select(3u,2u,distant),level==1u),select(9u,5u,distant),stem);
    let min_w=select(select(3u,5u,!distant && level==1u),select(8u,5u,distant),stem);
    let h=min(rows+extra,max(min_h,u32(floor(f32(rows+extra)*step+0.5))));
    let w=min(cols,max(min_w,u32(floor(f32(cols)*step+0.5))));
    let cap=!stem && p.cap_tips!=0u;
    let circumference=2.0*PI*axes[id].radius;
    let tile=select(min(1.14*p.bark_scale,max(circumference*1.6,0.15)),2.8*p.bark_scale,p.ringed!=0u);
    // Reserve once per axis. This keeps the original grid order within each
    // stable instance, independent of lane scheduling and workgroup order.
    if lane==0u && visible {
        if root {
            strip_start=reserve_roots(id);
        } else {
            strip_start=reserve(6u*h*w+select(0u,3u*(w-2u),cap));
        }
    }
    workgroupBarrier();
    if !visible {return;}
    let start=strip_start;
    if root {
        roots(id,lane,start);
        return;
    }
    let ordinal=axes[id].ordinal;
    var kind=select(select(6u,5u,level==2u),4u,level==1u);
    if stem {kind=2u;}
    if p.bush!=0u && level<=1u {kind=3u;}
    if lane==0u {
        var rest=0.0;
        for(var i=1u;i<=segments;i++){
            rest+=distance(axes[id].points[i-1u].xyz,axes[id].points[i].xyz);
        }
        let parent=axes[id].parent;
        bone(id+1u,select(parent+1u,0u,stem),kind,axes[id].points[0].xyz,
             axes[id].points[1].xyz,select(axes[parent].points[0].xyz,vec3f(0),stem),rest,axes[id].t);
    }
    for(var x=lane;x<w;x+=32u){
        let left=station(x,cols,w);
        let right=station(x+1u,cols,w);
        let cap_tri=cap && x>0u && x+1u<w;
        var a:Point;
        var b:Point;
        var ring:Ring;
        var row=0u;
        for(var y=0u;y<=h;y++){
            let index=station(y,rows+extra,h);
            let source=max(index,extra+joint.k)-extra;
            if !stem {
                while row<=source {
                    ring=transport(id,row,rows,ring);
                    row++;
                }
            }
            var c=grid_point(id,ring,source,right,cols);
            var d=grid_point(id,ring,source,left,cols);
            if index<extra+joint.k {
                let t=f32(index)/f32(extra+joint.k);
                c=collar(joint,c,ring.center,tile,t);
                d=collar(joint,d,ring.center,tile,t);
            }
            if y>0u {
                let first=start+6u*((y-1u)*w+x);
                let flare=stem && p.bush==0u && y==1u && p.flare>0.0;
                tag(select(kind,15u,flare),id,id+1u,1.0);
                quad(first,ordinal,a,b,c,d);
                // Both copies of a shared ring must use identical weights.
                for(var j=0u;j<6u;j++){
                    let row_id=select(y-1u,y,j==2u || j>=4u);
                    let bend=smoothstep(0.0,select(0.35,0.16,stem),f32(row_id)/f32(h));
                    tag(select(kind,15u,flare),id,id+1u,bend);
                    if first+j<arrayLength(&vertices){
                        vertices[first+j].padding=skin_tag;
                    }
                }
            }
            if y==h && cap_tri {
                let pts=array<Point,3>(sample_ring(id,ring,0.0),d,c);
                for(var j=0u;j<3u;j++){
                    var pt=pts[j];
                    pt.n=ring.dir;
                    pt.uv=vec2f(dot(pt.p-ring.center,ring.axis),dot(pt.p-ring.center,ring.other))/tile+axes[id].phase;
                    let dst=start+6u*h*w+3u*(x-1u)+j;
                    emit(dst,1u,ordinal,pt);
                    // Heartwood is tinted after the canopy pass.
                    if dst<arrayLength(&vertices) {vertices[dst].padding.x=0xffffffffu;}
                }
            }
            a=d;
            b=c;
        }
    }
}

// Use the actual mean of the original columns. With only three sides
// the asymmetric fluting can displace that mean from the growth path.
fn ring_mean(r:Ring, cols:u32, phase:f32) -> vec3f {
    var sum=vec3f(0);
    for(var col=0u;col<cols;col++){
        let a=2.0*PI*f32(col)/f32(cols);
        let k=fluting(a,r.t,phase)+profile(a,r.t);
        var pos=r.center+(r.axis*cos(a)+r.other*sin(a))*(k*r.radius);
        pos.y=max(0.0,pos.y);
        sum+=pos;
    }
    return sum/f32(cols);
}

// When a distant mesh omits the entire shoot, move the spray to its fork.
fn shoot_anchor(shoot:u32,t:f32) -> vec3f {
    let omitted=p.factor<0.03 && axes[shoot].level==3u;
    let id=select(shoot,axes[shoot].parent,omitted);
    let rows=max(2u,grid_size(axes[id].segments,p.curve_res));
    let cols=max(3u,grid_size(axes[id].sides,p.ring_res));
    let h=max(1u,u32(floor(f32(rows)*sqrt(p.factor)+0.5)));
    let x=select(t,axes[shoot].t,omitted)*f32(h);
    let left=station(u32(floor(x)),rows,h);
    let right=station(u32(ceil(x)),rows,h);
    var ring:Ring;
    var first:Ring;
    for(var i=0u;i<=right;i++){
        ring=transport(id,i,rows,ring);
        if i==left {first=ring;}
    }
    let phase=axes[id].phase;
    return mix(ring_mean(first,cols,phase),ring_mean(ring,cols,phase),fract(x));
}
