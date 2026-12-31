// Crown grammars that do not follow the usual fork and shoot pattern.
import package::flora_common::{p,axes,signed,rng,radial,unit,UP,PI};
import package::flora_basal::{leader,leader_count,leads_stem,frond_leader,has_blade};
import package::flora_tree_ferns::{fern_frond,fern_parts};
import package::flora_limb::{limb,Limb,axis_at,mark_spray};

fn pollard(first:u32,id:u32,u:f32,a:f32,state:ptr<function,u32>)->u32 {
    let h=p.height;
    let t=0.75+0.239*u;
    let d=radial(a)*h*(0.12+0.147*u)+UP*h*(0.14+0.07*signed(state));
    limb(first,state,Limb(id,t,axis_at(id,t),d,p.radius*0.51,9u,12u,1u,-0.041,0.69));
    let tip=axis_at(first,1.0);
    var next=first+1u;
    for(var q=0u;q<6u;q++){
        var delta=radial(a+f32(q)*2.39996)*h*(0.044+0.066*rng(state));
        delta.y=h*(0.132+0.164*rng(state));
        let shoot=next;
        limb(next,state,Limb(first,1.0,tip,delta,p.radius*0.13,7u,6u,2u,0.045,0.0));
        mark_spray(next,tip,1.07,2.44);
        next++;
        for(var j=0u;j<4u;j++){
            let at=0.42+f32(j)*0.146;
            let twig=radial(f32(j)*2.4+a)*0.045*h+UP*0.051*h;
            limb(next,state,Limb(shoot,at,axis_at(shoot,at),twig,0.037*p.radius,4u,4u,3u,0.0,0.0));
            mark_spray(next,tip,1.05,0.93);
            next++;
        }
    }
    return next;
}

fn broken(first:u32,id:u32,u:f32,a:f32,state:ptr<function,u32>)->u32 {
    let h=p.height;
    let t=p.start+(1.0-p.start)*u;
    var d=radial(a)*h*p.spread*(0.081+0.317*rng(state))*(1.0-0.59*u);
    d.y=h*(0.018+0.091*rng(state));
    let r=p.radius*(0.46-0.33*u);
    limb(first,state,Limb(id,t,axis_at(id,t),d,r,8u,10u,1u,0.024,0.49));
    for(var j=0u;j<4u;j++){
        let splinter=unit(d)*r*(0.72+1.95*rng(state))+radial(f32(j)*1.57)*r*0.41;
        limb(first+1u+j,state,Limb(first,0.964,axis_at(first,0.964),splinter,r*0.168,3u,4u,2u,0.0,0.0));
    }
    return first+5u;
}

// Keep u and azimuth on the rachis for the paired pinnae in flora_leaves.
fn palm(first:u32,i:u32,u:f32,a:f32,state:ptr<function,u32>)->u32 {
    let w=p.s;
    let h=p.height;
    let id=frond_leader(i);
    var angle=a;
    var dry=false;
    if w.fern.grows!=0u {
        fern_frond(first,i,a,state);
        if i<leader_count() {fern_parts(i,a,state);}
        return first+1u;
    }
    if w.traveller!=0u {
        let side=select(-1.0,1.0,i%2u==0u);
        angle=side*(0.025+1.41*u+0.043*signed(state));
        let t=0.992-0.083*u;
        let d=unit(vec3f(sin(angle),cos(angle),signed(state)*0.14));
        let span=h*(0.359-0.147*u+0.019*signed(state))*p.spread/0.568;
        // Broad clasping sheaths narrow into a stalk that runs on as the midrib.
        limb(first,state,Limb(id,t,axis_at(id,t),d*span,p.radius*(0.47-0.12*u),10u,7u,1u,0.041,0.2));
        angle+=side*(u*p.droop+0.15*signed(state));
        // Traveller's Tree uses the wood stream for blade tilt and roll.
        let tilt=signed(state)*0.21;
        axes[first].cluster=vec3f(tilt,0.85*signed(state),0.0);
    } else if w.fan!=0u {
        let doum=w.doum!=0u;
        let skirt=select(select(select(0.0,0.217,doum),0.129,w.windmill!=0u),0.302,w.washingtonia!=0u);
        dry=u<skirt && w.habit!=6u;
        let rank=max(0.0,(u-skirt)/(1.0-skirt));
        let t=select(0.951+0.048*u,0.91+0.089*u,doum);
        let j=signed(state);
        var tilt=select(-0.81+2.19*rank,-1.12+2.61*rank,doum)+0.53*(p.lift-0.52)-0.44*(p.droop-0.26)+0.154*j;
        if dry {tilt=-1.35+0.65*u/skirt+0.087*j;}
        let dir=radial(a)*cos(tilt)+UP*sin(tilt);
        let stalk=dir*h*p.spread*(0.326+0.132*rng(state))*select(1.0,0.46,doum);
        limb(first,state,Limb(id,t,axis_at(id,t),stalk,p.radius*select(0.126,0.094,doum),9u,6u,1u,select(0.086,-0.028,dry),0.44));
    } else if w.wax!=0u || w.feather!=0u {
        let wax=w.wax!=0u;
        let t=select(0.96+0.039*u,0.976+0.024*u,wax);
        let pitch=mix(w.low,w.high,u)+0.72*(p.lift-0.54)-0.42*(p.droop-0.41);
        let j=signed(state);
        let elevation=select(pitch+0.124*j,(u-0.38)*2.25+(p.lift-0.5)*0.9+j*0.12,wax);
        let r=signed(state);
        let span=h*p.spread*select((1.02-0.29*u*u*u)*(1.0+0.086*r),1.02+0.08*r-0.18*u,wax);
        let d=(radial(a)*cos(elevation)+UP*sin(elevation))*span;
        let arch=select(w.rachis_arch*(0.69+0.76*p.droop)*(1.0-0.82*u*u),(0.1+0.32*p.droop)*(1.0-0.75*u),wax);
        limb(first,state,Limb(id,t,axis_at(id,t),d,p.radius*select(w.stalk,0.24,wax),22u,7u,1u,arch,select(0.055,0.0,wax)));
    } else {
        let span=h*p.spread*(1.04-0.49*u)*(0.89+0.17*signed(state));
        let t=0.914+0.086*u;
        let d=radial(a)*span+UP*h*p.lateral*((u-0.54)*0.44+p.lift*0.22-p.droop*0.16);
        limb(first,state,Limb(id,t,axis_at(id,t),d,p.radius*0.24,18u,7u,1u,0.18+0.18*p.droop,0.0));
    }
    if has_blade(i) {
        mark_spray(first,select(axes[first].points[0].xyz,axes[first].cluster,w.traveller!=0u),u,1.0);
        axes[first].flower_angle=angle;
        axes[first].bells=u32(dry);
    }
    return first+1u;
}

// A limb of a monterey cypress, shaped by the wind. `sheltered` keeps some leaves on it
// wherever it points.
fn monterey(first:u32,id:u32,u:f32,a:f32,sheltered:bool,state:ptr<function,u32>)->u32 {
    let h=p.height;
    let e=p.s.exposure;
    let wind=radial(p.s.wind);
    let t=p.start+u*(0.97-p.start);
    let base=axis_at(id,t);
    let windward=max(0.0,-dot(radial(a),wind));
    let damage=e*windward*(1.15-0.4*u);
    let width=h*p.spread*(0.67+0.37*e)*(1.0-0.68*u);
    let reach=width*(0.82+p.irregularity*0.28*signed(state))*(1.0-0.58*damage);
    var arm=radial(a)*reach+wind*width*e*(0.44-0.32*windward);
    let crown=h*(0.54+0.41*u-e*(0.045+0.16*u)+0.065*signed(state));
    arm.y=max(0.04*h,(crown-base.y)*(0.31+0.72*p.lift)*(1.0-0.54*damage));
    let radius=p.radius*(0.58-0.42*u);
    let arch=0.08*signed(state)-0.085;
    limb(first,state,Limb(id,t,base,arm,radius,16u,select(16u,26u,p.close!=0u),1u,arch,0.09));
    var next=first+1u;
    for(var f=0u;f<p.forks;f++){
        let q=(f32(f)+0.52+0.32*signed(state))/f32(p.forks);
        let at=0.36+0.63*q;
        let origin=axis_at(first,at);
        let phi=a+select(-1.0,1.0,f%2u==1u)*(1.28-0.74*q+0.4*signed(state));
        let burn=damage+e*max(0.0,-dot(wind,radial(phi)))*0.23;
        let vigour=clamp(1.3-1.58*burn+0.22*signed(state),select(0.0,0.3,sheltered),1.0);
        let len=h*p.spread*(0.21+0.13*signed(state))*(0.52+0.48*vigour);
        var d=radial(phi)*len+wind*e*len*0.74;
        d.y=(crown-origin.y+0.05*h*signed(state))*(0.38+0.57*vigour);
        let fork=next;
        let arc=0.13*signed(state);
        limb(fork,state,Limb(first,at,origin,d,radius*(0.49-q*0.32),8u,8u,2u,arc,0.0));
        next++;
        let tint=0.72+0.36*u+0.18*signed(state);
        for(var k=0u;k<9u;k++){
            let v=0.41+(f32(k)+0.55+0.3*signed(state))*0.065;
            let az=phi+2.4*f32(k)+signed(state)*0.49;
            let span=h*(0.067+0.032*signed(state))*(0.22+0.78*vigour);
            var shoot=radial(az)*span+wind*span*e*0.52;
            shoot.y=span*(0.55+signed(state)*0.63-0.32*e);
            limb(next,state,Limb(fork,v,axis_at(fork,v),shoot,radius*0.053,4u,3u,3u,0.08,0.0));
            mark_spray(next,axis_at(fork,0.75),tint,vigour*1.14);
            next++;
        }
    }
    return next;
}

// A thick arm from fraction `t` along axis `id`, with one or more stubs that each end in a
// head of sword leaves.
fn tufted_arm(first:u32,id:u32,t:f32,a:f32,u:f32,state:ptr<function,u32>)->u32 {
    let h=p.height;
    let cabbage=p.s.cabbage!=0u;
    let span=h*p.spread*(1.15-0.82*u)*(0.88+0.33*signed(state));
    var delta=radial(a)*span+UP*h*(select(0.053,0.15,cabbage)+p.lift*0.19+0.089*signed(state));
    if p.swept!=0u {delta.x+=span*0.43;}
    limb(first,state,Limb(id,t,axis_at(id,t),delta,p.radius*select(0.655,0.497,cabbage),9u,9u,1u,select(-0.17,-0.093,cabbage),0.78));
    let count=1u+u32(rng(state)*f32(p.forks)*0.72);
    for(var i=0u;i<count;i++){
        let at=1.0-f32(i)*0.73/f32(count);
        let angle=a+f32(i)*2.4;
        var step=radial(angle)*h*(0.044+0.1*rng(state));
        step.y=h*(0.098+select(0.17,0.109,cabbage)*rng(state));
        let stub=first+1u+i;
        limb(stub,state,Limb(first,at,axis_at(first,at),step,p.radius*select(0.417,0.298,cabbage),6u,7u,2u,-0.09,0.77));
        mark_spray(stub,axis_at(stub,1.0),0.29,1.0);axes[stub].flower_angle=angle;
    }
    return first+1u+count;
}

// Use an explicit stack for the repeated Y forks of dragon and quiver trees.
struct Fork {parent:u32,angle:f32,span:f32,radius:f32,amount:u32,jitter:f32}
fn rosettes(first:u32,id:u32,u:f32,a:f32,state:ptr<function,u32>)->u32 {
    let w=p.s;
    let h=p.height;
    let t=p.start+(select(select(0.986,0.994,w.joshua!=0u),1.0,w.quiver!=0u)-p.start)*u;
    let base=axis_at(id,t);
    if w.joshua!=0u {return tufted_arm(first,id,t,a,u,state);}
    var stack:array<Fork,16>;
    var top=1u;
    var next=first;
    let dragon=w.dragon!=0u;
    if dragon {
        let reach=h*p.spread*(1.0-0.794*u)*(0.704+0.094*signed(state)*p.irregularity);
        var delta=radial(a)*reach; delta.y=h*(0.418+0.384*pow(u,0.913)+(p.lift-0.5)*0.24)-base.y;
        // Cabbage trees carry a few large leaves on each upright branch end.
        if w.crown_rosette!=0u {delta.y=h*(0.58+0.22*u)-base.y;}
        if p.swept!=0u {delta.x+=reach*0.52;}
        limb(first,state,Limb(id,t,base,delta,p.radius*(0.49-0.24*u),9u,10u,1u,-0.084,0.64));
        next++;
        stack[0]=Fork(first,a+1.12,0.21,p.radius*0.21,p.forks,0.0);
        stack[1]=Fork(first,a-1.12,0.21,p.radius*0.21,p.forks,0.0);
        top=2u;
    } else {
        stack[0]=Fork(id,a,0.503*(1.0-0.75*u),p.radius*(0.41-0.12*u),select(4u,8u,p.forks>=6u),0.0);
    }
    while top>0u {
        top--;
        var b=stack[top];
        // Defer jitter until the child is visited so its sibling consumes
        // no draws before the entire left subtree is complete.
        if b.jitter!=0.0 {b.angle+=b.jitter*signed(state);}
        let at=select(1.0,t,b.parent==id);
        var d=radial(b.angle)*h*p.spread*b.span;
        let j=signed(state);
        d.y=select(h*(0.101+0.022*j+0.07*p.lift)*(0.814+0.16*log2(f32(b.amount))),h*(0.057+0.016*j+0.009*u),dragon);
        limb(next,state,Limb(b.parent,at,axis_at(b.parent,at),d,b.radius,select(5u,4u,dragon),select(7u,6u,dragon),select(1u,2u,dragon),select(-0.074,-0.065,dragon),select(0.67,0.68,dragon)));
        if b.amount>1u {
            let span=select(b.span*0.612,0.095,dragon);
            let radius=b.radius*select(0.72,0.68,dragon);
            let left=b.amount/2u;
            let angle=select(0.97,0.99,dragon);
            stack[top+1u]=Fork(next,b.angle-angle,span,radius,left,select(-0.27,0.55,dragon));
            stack[top]=Fork(next,b.angle+angle,span,radius,b.amount-left,select(0.27,0.55,dragon));
            top+=2u;
        } else {
            mark_spray(next,axis_at(next,1.0),0.24,1.0);
            axes[next].flower_angle=b.angle;
        }
        next++;
    }
    return next;
}

fn araucaria(first:u32,i:u32,u:f32,offset:f32,state:ptr<function,u32>)->u32 {
    let w=p.s;
    let h=p.height;
    let id=leader(i);
    let tier=f32(i/5u);
    let layers=ceil(f32(p.branches)*0.2);
    let phase=offset+f32(i)*2.0*PI/5.0;
    var next=first+1u;
    if w.monkey!=0u {
        let t=(tier+0.32)/layers;
        let a=phase+tier*0.54+signed(state)*p.irregularity*0.24;
        let at=p.start+(0.99-p.start)*t;
        let reach=h*p.spread*(1.0-pow(t,2.37))*(0.98+0.134*signed(state));
        var d=radial(a)*reach+UP*reach*(p.lift-0.49+0.35*u-p.droop*0.4);
        if p.swept!=0u {d.x+=reach*0.51;}
        limb(first,state,Limb(id,at,axis_at(id,at),d,p.radius*(0.19-0.11*u),21u,8u,1u,-0.22,0.0));
        mark_spray(first,axis_at(first,0.0),0.93,1.0);
        for(var k=0u;k<p.forks;k++){
            let q=0.23+0.72*f32(k)/f32(p.forks);
            let az=a+select(-1.0,1.0,k%2u==0u)*(0.993+0.27*signed(state));
            let step=(radial(az)+UP*(0.42+p.lift+0.34*signed(state)))*h*(0.044+0.068*(1.0-u));
            limb(next,state,Limb(first,q,axis_at(first,q),step,p.radius*0.065,8u,5u,2u,-0.19,0.0));
            mark_spray(next,axis_at(next,0.0),0.93+0.17*rng(state),1.0);
            next++;
        }
        return next;
    }
    let parana=w.parana!=0u;
    let t=(tier+0.48+signed(state)*select(0.1,0.35,parana))/layers;
    let a=phase+tier*0.69+signed(state)*p.irregularity*0.58;
    let at=p.start+(0.995-p.start)*t;
    let base=axis_at(id,at);
    let span=h*p.spread*select(pow(1.0-t,0.74),1.13-0.85*t,parana)*(1.0+0.09*signed(state));
    var step=radial(a)*span;
    if parana {step.y=(h*(0.831+t*0.1)-base.y)*(0.52+p.lift);}
    else {step.y=span*(p.lift-0.34+0.11*signed(state));}
    if p.swept!=0u {step.x+=span*0.45;}
    limb(first,state,Limb(id,at,base,step,p.radius*select(0.19,0.32,parana)*(1.0-0.64*t),15u,8u,1u,select(-0.067,-0.132,parana),0.0));
    for(var k=0u;k<p.forks;k++){
        let f=(f32(k)+0.72)/f32(p.forks);
        let q=select(f,0.54+0.46*f,parana);
        let origin=axis_at(first,q);
        for(var sign=-1;sign<=1;sign+=2){
            let reach=select(span*(0.31-0.21*f)+h*0.012,h*(0.04+0.092*(1.0-f)),parana);
            let az=a+f32(sign)*(0.51+0.69*(1.0-f)+0.12*signed(state));
            var d=radial(az)*reach;
            let j=signed(state);
            d.y=select(reach*(0.13-p.droop*0.61+0.33*j),h*(0.052+t*0.01+0.029*j)+(axis_at(first,1.0).y-origin.y)*0.59,parana);
            let line=next;
            limb(line,state,Limb(first,q,origin,d,p.radius*select(0.036,0.057,parana),5u,4u,2u,select(0.085,-0.12,parana),0.0));
            next++;
            if !parana {mark_spray(line,origin,0.78+0.32*f,1.15-0.4*t);continue;}
            for(var turn=-1;turn<=1;turn++){
                let theta=a+f32(sign)*0.86+f32(turn)*1.17+signed(state)*0.32;
                var twig=radial(theta)*h*(0.041+0.016*signed(state));
                twig.y=h*(0.025+0.015*signed(state));
                let v=select(0.7,1.0,turn==0);
                limb(next,state,Limb(line,v,axis_at(line,v),twig,p.radius*0.022,3u,3u,3u,-0.095,0.0));
                mark_spray(next,axis_at(next,0.0),0.82+0.36*f,1.0);
                next++;
            }
        }
    }
    return next;
}

fn pruned(i:u32,u:f32)->bool {
    let w=p.s;
    return w.palm!=0u && ((w.habit==5u && i%3u!=0u) || (w.habit==6u && u<0.28));
}

fn fracture(i:u32,u:f32,a:f32)->bool {
    let w=p.s;
    let rank=fract(f32(i)*0.754877666);
    return (w.habit==1u && rank<0.51) || (w.habit==2u && rank<0.75)
        || (w.habit==3u && (u>0.74 || sin(a)>0.51)) || (w.habit==4u && (cos(a)>0.22 || u>0.91));
}

// A zero result requests the ordinary woody crown. A nonzero result is the
// first unused axis after this branch (possibly first, for a pruned limb).
fn special(first:u32,i:u32,u:f32,a:f32,offset:f32,state:ptr<function,u32>)->u32 {
    let w=p.s;
    let id=leader(i);
    if w.habit==5u && w.palm==0u {return pollard(first,id,u,a,state);}
    if pruned(i,u) {return first;}
    if fracture(i,u,a) {return broken(first,id,u,a,state);}
    if w.coast!=0u {return monterey(first,id,u,a,leads_stem(i),state);}
    if w.palm!=0u {return palm(first,i,u,a,state);}
    if w.tuft!=0u {
        // The first limb of each stem is its head. Old stems carry one or two offsets below it.
        if i<leader_count() {return first;}
        return tufted_arm(first,id,0.62+0.2*u,a,0.7*u,state);
    }
    if w.quiver+w.dragon+w.joshua>0u {return rosettes(first,id,u,a,state);}
    if w.norfolk+w.parana+w.monkey>0u {return araucaria(first,i,u,offset,state);}
    return 0u;
}
