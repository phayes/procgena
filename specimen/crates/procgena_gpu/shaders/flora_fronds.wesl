// TreeGen's fan pleats, feather fronds, radial scales and terminal rosettes.
// A blade's parent is always the axis supplying its sampled origin.
import package::flora_common::{p,axes,tag,UP,PI,unit,rng,signed,radial,reserve,Point,emit,vertices,voxel,deposit_leaf};
import package::flora_limb::axis_at;
import package::flora_spray::{blade,carrier,grower,record_card,roll_about};
import package::flora_sprig_fans::DRY;
import package::flora_trim::stays;

fn fan(id:u32,base:vec3f,dir:vec3f,side:vec3f,size:f32,shade:f32,dry:bool,tint:f32){
    if !stays(grower,base) {return;}
    if p.sprigs!=0u {
        // One of the models is a withered leaf.
        let hue=select(vec3f(shade*tint),vec3f(1.32,0.57,0.42)*tint*0.76,dry);
        deposit_leaf(base);
        record_card(id,base,dir,side,size,select(id%DRY,DRY,dry),hue);
        return;
    }
    let normal=unit(cross(side,dir));
    let variant=id%4u;
    let cols=select(select(16u,8u,p.lod>1u),select(48u,96u,p.close!=0u),p.lod==0u);
    let rows=select(select(3u,2u,p.lod>1u),select(5u,8u,p.close!=0u),p.lod==0u);
    let start=reserve(cols*rows*6u);
    deposit_leaf(base);
    tag(11u,id,carrier,1.0);
    for(var i=0u;i<cols*rows*6u;i++){
        let d=array<vec2u,6>(vec2u(0,0),vec2u(1,0),vec2u(1,1),vec2u(0,0),vec2u(1,1),vec2u(0,1))[i%6u];
        let q=i/6u;
        let t=0.002+0.998*f32(q/cols+d.y)/f32(rows);
        let a=3.04*(f32(q%cols+d.x)/f32(cols)-0.5);
        let x=sin(a);let y=cos(a);
        let ridge=sin(a*(p.s.fingers+f32(variant)));
        let fold=select(0.024,0.043,p.close!=0u)*ridge*ridge+0.18*x*x;
        let split=max(0.001,p.s.split);
        let f=max(0.0,(t-1.0+split)/split);
        let hang=select(select(0.073,0.045,p.s.windmill!=0u),0.167,p.s.washingtonia!=0u);
        var pos=base+size*t*(dir*(0.11+y*0.76)+side*x*select(0.76,0.49,dry)+normal*fold);
        pos.y-=size*(t*t*(0.16+p.droop*0.28)+f*f*hang*(1.0+sin(19.0*a+f32(variant))));
        let n=unit(normal+UP*0.46*t+side*(0.33*x+0.36*sin(a*2.0*(p.s.fingers+f32(variant)))));
        let colour=select(vec3f(shade*tint*(0.67+t*0.46)),vec3f(1.32,0.57,0.42)*tint*(0.55+0.32*t),dry);
        let uv=(vec2f(f32(variant%2u),f32(variant/2u))+vec2f(0.5+0.495*t*x,0.18+0.758*t*y))*0.5;
        emit(start+i,2u,id,Point(pos,n,colour,uv,2u));
        if start+i<arrayLength(&vertices) {vertices[start+i].padding.x=voxel(pos);}
    }
}

fn palm(id:u32,state:ptr<function,u32>){
    let w=p.s;
    let origin=axis_at(id,0.0);
    let tip=axis_at(id,1.0);
    let a=axes[id].flower_angle;
    let u=axes[id].light;
    let first=axes[id].leaf_base;
    let size=p.leaf_size*p.height*0.1;
    if w.traveller!=0u {
        let dir=unit(vec3f(sin(a),cos(a),axes[id].cluster.x));
        let side=unit(vec3f(cos(a),-sin(a),axes[id].cluster.y));
        let span=size*(10.54-2.56*u+1.18*signed(state));
        let light=1.06+0.18*signed(state);
        blade(state,first,tip,dir,side,span,p.leaf_width,origin,light,0u,vec3f(0));
        return;
    }
    if w.fan!=0u {
        let skirt=select(select(select(0.0,0.217,w.doum!=0u),0.129,w.windmill!=0u),0.302,w.washingtonia!=0u);
        let rank=max(0.0,(u-skirt)/(1.0-skirt));
        let dry=axes[id].bells!=0u;
        let direction=unit(tip-origin);
        var side=roll_about(radial(a+0.5*PI),direction,0.65*signed(state));
        let dir=unit(direction+UP*select(0.36+0.17*rank-p.droop*0.35,-0.212,dry));
        side=unit(side-dir*dot(side,dir));
        let span=size*select(7.73,7.56,w.doum!=0u)*(1.0+0.11*signed(state));
        if w.pleated!=0u && w.organ!=10u {
            fan(first,tip,dir,side,span,0.86+rank*0.32,dry,1.0+0.22*signed(state)*p.variation);
        } else {
            blade(state,first,tip,dir,side,span,p.leaf_width,origin,0.84+0.31*rank,0u,vec3f(0));
        }
        return;
    }
    let horizontal=radial(a);
    let lateral=vec3f(-horizontal.z,0,horizontal.x);
    let wax=w.wax!=0u;
    let fern=w.tree_fern!=0u;
    for(var i=0u;i<2u*w.pairs;i++){
        let side=select(-1.0,1.0,i%2u!=0u);
        let total=f32(w.pairs);
        let m=f32(i/2u);
        var t:f32;
        var dir:vec3f;
        var across:vec3f;
        var span:f32;
        var shade:f32;
        if w.feather!=0u && !wax {
            let h=(m+0.5)/total;
            t=w.pinna_start+(0.992-w.pinna_start)*(h+0.14*(side+signed(state))/total);
            let k=min(axes[id].segments-1u,u32(t*f32(axes[id].segments)));
            let along=unit(axes[id].points[k+1u].xyz-axes[id].points[k].xyz);
            let normal=unit(cross(lateral,along));
            let bank=w.pitch+w.scatter*signed(state)-0.43*p.droop*t;
            let sweep=select(0.26+0.89*h*h,0.18+0.59*h,fern);
            dir=unit(lateral*side*cos(bank)+normal*sin(bank)+along*sweep);
            across=unit(along-dir*dot(along,dir));
            let envelope=pow(sin(PI*h),select(0.62,0.75,fern));
            span=size*select(0.62+2.47*envelope,0.48+4.68*envelope,fern)*(1.0+signed(state)*0.088);
            shade=0.81+u*0.33;
        } else {
            t=0.105+select(0.891,0.89,wax)*(m+rng(state))/total;
            let j=signed(state);
            let y=select(0.26-p.droop*(1.3-t)+j*0.17,u*1.1-1.72*p.droop-t*0.3+j*0.19,wax);
            dir=unit(radial(a+side*select(1.22-0.88*t,1.49-0.91*t,wax))+UP*y);
            across=horizontal+UP*select(0.16,0.19,wax);
            let envelope=pow(sin(PI*t),select(0.68,0.63,wax));
            span=size*select(0.98+2.8*envelope,0.63+2.67*envelope,wax)*(1.0+signed(state)*select(0.16,0.13,wax));
            shade=select(0.78,0.77,wax)+0.35*u;
        }
        blade(state,first+i,axis_at(id,t),dir,across,span,p.leaf_width,origin,shade,0u,vec3f(0));
    }
}

// Peltate leaves radiate from the terminal point of a pioneer shoot.
fn trumpet(id:u32,state:ptr<function,u32>){
    let tip=axis_at(id,1.0);
    let phase=rng(state)*2.0*PI;
    for(var i=0u;i<axes[id].leaf_count;i++){
        let a=phase+2.4*f32(i);
        let dir=unit(radial(a)+UP*(0.73-0.24*f32(i)+0.18*signed(state)-p.s.sag));
        let size=p.height*0.1*p.leaf_size*(1.69+0.28*signed(state));
        blade(state,axes[id].leaf_base+i,tip,dir,radial(a+0.5*PI),size,p.leaf_width,
            axes[id].cluster,axes[id].light,0u,vec3f(0));
    }
}

fn scales(id:u32,state:ptr<function,u32>){
    let count=axes[id].leaf_count;
    for(var i=0u;i<count;i++){
        let t=(f32(i)+rng(state))/f32(count);
        let base=axis_at(id,t);
        let dir=unit(axis_at(id,min(1.0,t+0.02))-base);
        let n=unit(cross(dir,select(UP,vec3f(1,0,0),abs(dir.y)>0.95)));
        let normal=roll_about(n,dir,f32(i)*2.4+select(0.15,0.042,p.s.monkey!=0u)*signed(state));
        let size=p.height*0.1*p.leaf_size*(1.06+0.2*signed(state));
        blade(state,axes[id].leaf_base+i,base,unit(dir+normal*0.84),cross(dir,normal),size,p.leaf_width,axes[id].cluster,axes[id].light,0u,vec3f(0));
    }
}

fn rosette(id:u32,state:ptr<function,u32>){
    let w=p.s;
    let tip=axis_at(id,1.0);
    let base_size=p.height*0.1*p.leaf_size;
    let quiver=w.quiver!=0u;
    let cabbage=w.cabbage+w.tuft!=0u;
    var a=axes[id].flower_angle;
    if w.dragon!=0u {a=rng(state)*2.0*PI;}
    for(var i=0u;i<w.rosette;i++){
        let age=f32(i)/f32(w.rosette);
        let angle=a+f32(i)*select(2.39996,2.4,w.dragon!=0u);
        let dry=w.dragon==0u && !quiver && age>select(0.87,0.91,cabbage) && w.habit!=6u;
        var polar=select(select(1.72,1.85,cabbage),1.42,quiver)*sqrt(age)+p.droop*0.39+0.092*sin(7.0*angle);
        if w.dragon!=0u {polar=(1.0-age)*1.837+p.droop+0.16*signed(state);}
        var dir=radial(angle)*sin(polar)+UP*cos(polar);
        if w.dragon==0u {dir=unit(dir+radial(a)*axes[id].light);}
        if cabbage {dir=unit(dir-UP*0.81*pow(age,1.7));}
        if dry {dir=unit(dir-UP*(1.04+1.7*age));}
        let j=signed(state);
        var size=base_size*(select(select(2.15,3.51,cabbage),1.98,quiver)+0.42*j)*select(1.0,select(0.8,1.11,cabbage),dry);
        if w.dragon!=0u {size=base_size*(2.12+0.46*j);}
        let shade=select(1.29-0.63*age,0.72+age*0.54,w.dragon!=0u);
        blade(state,axes[id].leaf_base+i,tip,dir,radial(angle+0.5*PI),size,p.leaf_width,tip,shade,u32(dry),vec3f(0));
    }
}
