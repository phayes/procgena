import package::flora_continuation::taper;
// Growth paths keep their original stations. Render detail samples these
// stations, without moving the attachment used by a child or its leaf spray.
import package::flora_common::{skin_tag,tag,bone,ring_sides,curve_segments,p,axes,vertices,Point,UP,PI,unit,emit,reserve,trunk_samples,rng,SHOOT_SPRIGS};
import package::flora_socket::{sample_path,trunk_cols,trunk_rows,junction,collar,roots,reserve_roots,quad};
import package::texture_bark::relief;
import package::flora_form::curve;
import package::flora_scaffold::bole_radius;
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
    var k=select(1.0,0.31,p.bands!=0u && stem)*(ripple+fluting(a,t,phase))+profile(a,t)
        +r.flare*(1.0+select(0.56,0.35,p.grounded!=0u)*cos(9.0*a+2.0*t));
    if stem {
        let w=p.s;
        if w.olive+w.cork+w.bristle+w.andean+w.argan>0u {
            k+=0.16*sin(6.0*a+12.0*t)+0.083*cos(4.0*a-7.0*t);
        }
        if w.buttress!=0u && t<0.29 {
            let ridge=pow(0.5+0.5*cos(7.0*a+0.55*sin(10.0*t)),12.0);
            k+=ridge*select(1.6+2.25*p.flare,1.74,w.buttress==2u)*pow(1.0-t/0.29,2.6);
        }
        if w.tingle!=0u {
            let ridge=pow(0.5+0.5*cos(6.0*a+0.48*sin(10.0*t)),3.0);
            k+=p.flare*(0.53+ridge)*pow(max(0.0,1.0-t*3.5),2.0);
        }
        if w.yew+w.coast+w.cypress>0u {
            k+=select(0.064,0.149,w.yew!=0u)*sin(8.0*a+1.57*t+0.31*sin(13.0*t))*(1.0-0.6*t);
        }
    }
    let circumference=2.0*PI*axes[id].radius;
    let loops=max(1.0,floor(circumference/(0.91*p.bark_scale)+0.5));
    let tile=select(min(1.14*p.bark_scale,max(circumference*1.6,0.15)),2.8*p.bark_scale,p.ringed!=0u);
    var uv=vec2f(f*loops,r.distance/tile)+phase;
    var stain=0.0;
    var displacement=0.0;
    if stem {
        let drift=noise(vec2f(f,t),5u,11u)-0.5;
        let warp=select(1.0,0.18,p.s.continuation!=0u);
        uv.x+=warp*(0.12*drift+0.14*sin(9.0*t+phase));
        uv.y+=warp*select(0.78,0.055,p.bands!=0u)*(0.16*drift+0.073*cos(3.0*a+4.0*t));
        stain=noise(vec2f(f,t),8u,6u)-0.5;
        displacement=min(0.019*p.bark_scale,r.radius*0.065)*relief(uv);
    }
    let upper=select(smoothstep(p.bark_transition-0.052,p.bark_transition+0.074,r.center.y/p.height+0.062*stain),0.0,p.bark_transition>=1.0);
    let age=max(upper,min(1.0,(f32(level)+t)*0.44)*p.twig_smooth);
    // Trace the lightning scar down the bole, including both sides of the UV seam.
    var split=0.0;
    if stem && p.s.habit==3u {
        let scar=a+1.27+0.28*sin(t*13.0)+0.13*sin(t*59.0);
        split=max(0.0,1.0-abs(atan2(sin(scar),cos(scar)))/0.24);
    }
    var pos=r.center+n*((k-0.42*split)*r.radius+displacement*(1.0-age));
    if p.s.habit!=9u {
        pos.y=select(max(0.0,pos.y),0.0,stem && t==0.0 && p.grounded!=0u);
    }
    let moss=p.weathering*max(0.0,1.0-pos.y/(p.height*0.21))*(0.6+0.4*sin(4.0*a+phase+t*15.0));
    let ao=(0.6+0.4*min(t*7.0,1.0))*(0.68+0.32*min(1.0,pos.y/(0.06*p.height)));
    var colour=(1.0+vec3f(-0.52,0.09,-0.45)*moss)*ao*(1.0+stain*0.49)*(1.0+(p.young-1.0)*age*select(0.38,1.0,upper>0.001));
    if p.s.babul!=0u && level==3u && axes[id].segments==2u {colour=vec3f(8.6,9.1,9.0)*(0.56+0.44*t);}
    if split>0.04 {colour=vec3f(1.64,1.24,0.56)*select(1.0,0.096,split>0.76);}
    if p.s.habit==2u {colour*=0.59+0.31*cos(a*8.0+t*7.0)+0.18*sin(t*93.0);}
    if stem && p.s.royal!=0u && t>0.86 {colour*=vec3f(0.37,0.73,0.23);}
    let slope=0.12*sin(5.0*a+3.0*t)+0.1*cos(13.0*a+5.0*t+phase)+r.flare*0.39*sin(9.0*a+2.0*t);
    let normal=unit(n+r.axis*(-slope*sin(a))+r.other*(slope*cos(a))+r.dir*select(0.05,0.065+r.flare*0.38,stem));
    return Point(pos,normal,colour,uv,1u);
}

// Independent trunk profiles from grow.js. Non-circular fluting and
// the displacement texture are evaluated on top of this radius.
fn stem_radius(t:f32,end:f32)->f32 {
    let w=p.s;
    let u=1.0-t;
    var r=0.027+0.973*pow(u,select(0.76,0.89,w.oak!=0u));
    if w.palm!=0u {r=0.93-0.29*t+0.13*cos(t*8.0)+0.038*sin(t*80.0);}
    if w.arms!=0u {r=bole_radius(t);}
    r=mix(r,1.0,end);
    if w.date!=0u {r=1.07-0.23*t+0.35*pow(t,10.0)+0.172*pow(u,9.0);}
    if w.desert_date!=0u {r=0.924-0.13*t+0.147*pow(t,8.0)+0.18*pow(u,8.0);}
    if w.tree_fern!=0u {r=0.91+0.36*pow(u,5.0)+select(0.57,0.34,w.silver_fern!=0u)*pow(t,8.0);}
    if w.fan!=0u && w.windmill==0u {r=1.04-0.28*t+0.149*pow(t,7.0)+0.18*pow(u,8.0);}
    if w.traveller!=0u {r=0.98-0.16*t+0.35*pow(t,5.0);}
    if w.coconut!=0u {r=0.87-0.22*t+0.36*pow(u,8.0)+0.178*pow(t,9.0);}
    if w.wine!=0u {r=1.17-0.21*t-0.37*pow(t,5.0);}
    if w.wax!=0u {r=1.0-0.34*t+0.14*pow(u,9.0)+0.12*pow(t,12.0);}
    if w.bristle!=0u {r=1.0-0.79*t-0.18*pow(t,5.0);}
    if w.kauri!=0u {r=(1.28-0.17*t)*(1.0-pow(t,9.0));}
    if w.royal!=0u {r=0.83+0.24*sin(1.23*PI*t)+0.21*pow(u,8.0)-0.168*smoothstep(0.74,0.84,t);}
    if w.quiver!=0u {r=1.18-0.62*t+0.23*pow(u,5.0);}
    if w.joshua!=0u {r=1.02-0.58*t+0.18*pow(u,5.0);}
    if w.yew!=0u {r=1.11-0.95*pow(t,0.81);}
    if w.bottle!=0u {r=curve(w.bole,t)*(1.0-0.98*pow(t,16.0));}
    if w.grandidier!=0u {r=(1.58-0.34*t)*(1.0-0.97*pow(t,18.0));}
    if w.windmill!=0u {r=0.76+0.29*t+0.04*cos(76.0*t);}
    if w.boab!=0u {r=(1.24+0.61*sin(PI*t*1.34))*(1.0-0.98*pow(t,8.0));}
    if w.baobab!=0u {r=(1.75-0.76*t+0.13*sin(PI*t*1.9))*(1.0-0.98*pow(t,10.0));}
    if w.floss!=0u {r=(1.0+0.54*sin(PI*min(1.0,t*1.8)))*(1.0-pow(t,1.56));}
    if w.dragon!=0u {r=(1.0-0.39*t)*(1.0-0.97*pow(t,12.0));}
    if w.giant!=0u {r=1.0-0.97*pow(t,1.9);}
    if w.redwood!=0u {r=1.0-0.97*pow(t,1.35);}
    return r;
}

// Advance the radial basis through every station, even when the output
// grid drops a ring. The bark seam then stays fixed as detail changes.
fn transport(id:u32,row:u32,rows:u32,previous:Ring) -> Ring {
    let level=axes[id].level;
    let stem=level==0u;
    let tip=select(clamp(p.tip_radius,0.01,0.5),0.027,stem);
    let gum=select(select(1.45,1.28,level==2u),1.12,level==1u);
    let exponent=select(0.86,gum,p.s.gum_crown!=0u);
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
    var scale=mix(swelling*(tip+(1.0-tip)*pow(1.0-t,exponent)),1.0,axes[id].end);
    if stem {scale=stem_radius(t,axes[id].end);}
    if p.s.continuation!=0u && (id==0u || id>=10u) {
        scale=max(0.005,taper(level,t));
    }
    if p.s.bald!=0u && id>=10u && id<10u+p.s.roots && level==1u && axes[id].segments==7u {
        let shoulder=0.48+0.17*sin(axes[id].phase);
        let crown=max(0.0,(t-0.77)/0.23);
        scale=(shoulder+(1.5-shoulder)*(1.0-t)*(1.0-t)+0.083*sin(11.0*t+axes[id].phase))*sqrt(max(0.035,1.0-crown*crown));
    }
    let radius=axes[id].radius*scale;
    return Ring(center,axis,other,dir,t,radius,select(0.0,p.flare*exp(-select(20.0,11.0,p.s.bald!=0u)*t),stem),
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

// Peel strips begin on cached trunk edges. Keep them in the trunk joint
// so adding a strip never renumbers limbs or shifts their growth streams.
fn peel(lane:u32,segments:u32,sides:u32){
    if p.s.peels==0u || segments<10u {return;}
    let paper=p.s.peel_kind==1u;
    let shag=p.s.peel_kind==2u;
    let fibre=p.s.peel_kind==3u;
    let cols=select(select(3u,1u,fibre),5u,paper);
    let rows=select(7u,10u,paper);
    if cols>=sides {return;}
    let stride=sides+1u;
    for(var i=lane;i<p.s.peels;i+=32u){
        var state=p.seed+80731u+0x6d2b79f5u*i*select(5u,6u,paper);
        let pick=rng(&state);
        let t=select(0.19+0.56*pick,p.bark_transition*(0.5+0.54*pick),p.bark_transition<1.0);
        let row=clamp(u32(floor(t*f32(segments)+0.5)),2u,segments-1u);
        let side=u32(rng(&state)*f32(sides-cols));
        let anchor=row*stride+side;
        let start=trunk_samples[anchor];
        var roll=select(0.47,1.35,shag);
        if paper {roll=3.6+1.72*rng(&state);}
        let f=select(select(select(3.75,2.2,fibre),1.9,shag),0.59,paper);
        let len=min(min(p.height*0.21,p.radius*(0.6+rng(&state))*f),p.height*t*0.86);
        let axis=unit(trunk_samples[anchor+stride].p-trunk_samples[anchor-stride].p);
        let fraction=select(select(0.66,0.89,paper),0.19,fibre)*(0.69+0.3*rng(&state));
        let colour=vec3f(1.16,0.95,0.73)*(0.72+0.55*rng(&state));
        let first=reserve(rows*cols*6u);
        tag(2u,0u,1u,smoothstep(0.0,0.16,f32(row)/f32(segments)));
        for(var k=0u;k<cols;k++){
            var before:array<Point,2>;
            for(var j=0u;j<=rows;j++){
                let q=f32(j)/f32(rows);
                var strip:array<Point,2>;
                for(var edge=0u;edge<2u;edge++){
                    let column=f32(k+edge);
                    let to=trunk_samples[anchor+k+edge];
                    let z=q*(0.93+0.07*sin(column*5.3+f32(i)));
                    let a=z*roll;
                    let width=fraction*(1.0-z*(0.23+0.1*sin(f32(j)*4.0+f32(i))));
                    let normal=unit(mix(start.n,to.n,width));
                    let offset=(1.0-cos(a))/roll*select(1.0,0.45,shag)+0.09*z+0.042*z*sin(PI*column/f32(cols));
                    var loc=mix(start.p,to.p,width)-axis*len*sin(a)/roll+normal*p.s.peel_lift*len*offset;
                    if p.s.habit!=9u {loc.y=max(0.001,loc.y);}
                    let uv=vec2f(mix(start.uv.x,to.uv.x,width),start.uv.y-len*z/p.bark_scale);
                    strip[edge]=Point(loc,unit(normal*cos(a)+axis*sin(a)),colour,uv,1u);
                }
                if j!=0u {
                    quad(first+6u*((j-1u)*cols+k),0u,before[0],strip[0],strip[1],before[1]);
                }
                before=strip;
            }
        }
    }
}

fn wood(id:u32,lane:u32){
    let level=axes[id].level;
    let stem=level==0u;
    let distant=p.factor<0.03;
    let segments=axes[id].segments;
    // Skip the shoot's wood when the sprig already includes the twig.
    let visible=segments>0u && !(distant && level>=3u) && !(p.sprigs==SHOOT_SPRIGS && level==3u);
    let root=p.grounded!=0u && id>=1u && id<=9u;
    let cols=select(ring_sides(axes[id].sides),trunk_cols(),id==0u);
    let rows=curve_segments(segments);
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
    if id==0u {peel(lane,rows,cols);}
    let start=strip_start;
    if root {
        roots(id,lane,start);
        return;
    }
    let ordinal=axes[id].ordinal;
    var kind=select(select(6u,5u,level==2u),4u,level==1u);
    let pinned=id>0u && id<10u+p.s.roots;
    if pinned {kind=1u;}
    if stem {kind=2u;}
    if !pinned && p.bush!=0u && level<=1u {kind=3u;}
    if lane==0u {
        var rest=0.0;
        for(var i=1u;i<=segments;i++){
            rest+=distance(axes[id].points[i-1u].xyz,axes[id].points[i].xyz);
        }
        let parent=axes[id].parent;
        bone(id+1u,select(parent+1u,0u,stem || pinned),kind,axes[id].points[0].xyz,
             axes[id].points[1].xyz,select(axes[parent].points[0].xyz,vec3f(0),stem || pinned),rest,axes[id].t);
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
            if id!=0u {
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
                    // Keep roots fixed in the ground as the tree sways.
                    let bend=select(smoothstep(0.0,select(0.35,0.16,stem),f32(row_id)/f32(h)),0.0,pinned);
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
    let rows=curve_segments(axes[id].segments);
    let cols=ring_sides(axes[id].sides);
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
