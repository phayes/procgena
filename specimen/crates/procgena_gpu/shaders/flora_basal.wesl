import package::flora_continuation::maple_stems;
// Root fans, stem groups and primary leaders from grow.js and
// plants/australian-trees.js. Each leader is an actual parent in the rig.
import package::flora_common::{p,axes,UP,PI,signed,rng,radial,unit};
import package::flora_scaffold::grow_arms;
import package::flora_limb::{Limb,limb,axis_at,mark_spray};

fn roots(first:u32,state:ptr<function,u32>)->u32 {
    let w=p.s;
    let h=p.height;
    var next=first;
    if w.habit==9u {
        var seeds=p.seed+719u;
        for(var i=0u;i<17u;i++){
            let a=f32(i)*2.39996;
            let size=h*(0.092+0.092*rng(&seeds));
            let d=radial(a)*size-UP*size*(0.26+0.51*rng(&seeds));
            let r=p.radius*(0.19+0.24*rng(&seeds));
            let root=next;
            limb(next,state,Limb(0u,0.019,axis_at(0u,0.019),d,r,13u,9u,1u,-0.04,0.11));
            next++;
            for(var q=0u;q<5u;q++){
                let az=a+select(-1.0,1.0,q%2u==1u)*(0.38+0.91*rng(&seeds));
                var step=radial(az)*size*(0.21+0.45*rng(&seeds));
                step.y=-size*rng(&seeds)*0.42;
                let t=0.42+0.13*f32(q);
                limb(next,state,Limb(root,t,axis_at(root,t),step,p.radius*(0.084-0.011*f32(q)),6u,5u,2u,-0.085,0.0));
                next++;
            }
        }
    }
    let count=select(select(9u,5u,w.palm!=0u),0u,w.cane!=0u);
    for(var i=0u;i<count;i++){
        let a=(f32(i)+0.16*signed(state))*PI*2.0/f32(count);
        let t=select(0.015,0.002,w.wax!=0u)+select(0.026,0.004,w.wax!=0u)*rng(state);
        let d=radial(a)*(p.radius*(1.72+p.flare+signed(state)*0.48))-UP*(p.radius*(h/10.0)*0.63);
        limb(i+1u,state,Limb(0u,t,axis_at(0u,t),d,p.radius*(0.24+p.flare*0.21),8u,10u,1u,-0.06,0.0));
    }
    if w.grey_mangrove!=0u && w.habit!=9u {
        for(var ray=0u;ray<17u;ray++){
            let a=f32(ray)*2.39996+0.17*signed(state);
            let reach=h*p.spread*(0.65+0.46*rng(state));
            for(var i=0u;i<10u;i++){
                let d=radial(a+0.105*signed(state));
                let base=d*(p.radius*1.4+reach*(f32(i)+rng(state))/10.0);
                let height=h*(0.025+0.054*rng(state));
                let x=signed(state);
                let delta=vec3f(0.09*x,1.0,0.09*signed(state))*height;
                let radius=h*(0.0021+0.0011*rng(state));
                limb(next,state,Limb(0u,0.0,base,delta,radius,4u,5u,2u,0.0,0.22));
                next++;
            }
        }
    }
    if w.stilt!=0u {
        for(var i=0u;i<15u;i++){
            let t=0.076+f32(i%5u)*0.044;
            let base=axis_at(0u,t);
            let foot=radial(f32(i)*2.4)*h*(0.052+0.036*f32(i%3u))-UP*0.008*h;
            limb(next,state,Limb(0u,t,base,foot-base,p.radius*(0.41+0.05*f32(i%4u)),8u,6u,1u,0.036,0.62));
            next++;
        }
    }
    if w.mangrove!=0u {
        for(var i=0u;i<11u;i++){
            let t=0.17+0.35*rng(state);
            let top=axis_at(0u,t);
            let a=f32(i)*2.39996+0.33*signed(state);
            let span=h*p.spread*(0.27+0.32*rng(state));
            let root=next;
            let r=p.radius*(0.31+0.15*rng(state));
            limb(root,state,Limb(0u,t,top,radial(a)*span-UP*(top.y+0.04),r,14u,8u,1u,0.21,0.42));
            next++;
            for(var side=-1;side<=1;side+=2){
                let q=0.4+0.31*rng(state);
                let origin=axis_at(root,q);
                let az=a+f32(side)*(0.56+0.52*rng(state));
                let step=radial(az)*span*(0.4+0.29*rng(state))-UP*(origin.y+0.04);
                limb(next,state,Limb(root,q,origin,step,p.radius*0.16,9u,6u,2u,0.12,0.4));
                next++;
            }
        }
    }
    if w.bald!=0u {
        for(var i=0u;i<14u;i++){
            let a=2.0*PI*f32(i)/14.0+signed(state)*0.21;
            let base=radial(a)*p.radius*(2.2+2.8*rng(state));
            let size=p.radius*(0.57+1.47*rng(state));
            let x=0.08*signed(state);
            let step=vec3f(x,size,0.08*signed(state));
            limb(next,state,Limb(0u,0.0,base,step,p.radius*0.24,7u,8u,1u,0.0,0.0));
            next++;
        }
    }
    return next;
}

fn leader(i:u32)->u32 {
    let w=p.s;
    if w.stems>1u {
        let slot=i%w.stems;
        return select(0u,w.first-w.stems+slot,slot!=0u);
    }
    if w.doum!=0u {return w.first-5u+(i%4u)+(i%4u)/2u;}
    var count=w.canes;
    if w.birch+w.alder+w.grey_mangrove+w.mountain+w.acai+w.andean>0u {count=3u;}
    let k=i%count;
    return select(0u,w.first-count+k,k>0u);
}

fn native_leaders(first:u32,state:ptr<function,u32>) {
    let w=p.s;
    let h=p.height;
    var next=first;
    if w.grey_mangrove!=0u {
        let phase=signed(state)*PI;
        for(var i=0u;i<2u;i++){
            let d=radial(phase+2.87*f32(i))*h*p.spread*0.45+UP*h*(0.52+0.065*signed(state));
            limb(next,state,Limb(0u,0.115,axis_at(0u,0.115),d,p.radius*0.71,15u,12u,1u,-0.12,0.0));
            next++;
        }
    }
    for(var k=1u;k<w.canes;k++){
        let a=f32(k)*2.4+0.2*signed(state);
        let step=radial(a)*h*p.spread*(0.29+0.24*rng(state))+UP*h*w.stem*(1.0-0.53*f32(k)/f32(w.canes));
        limb(next,state,Limb(0u,0.01,axis_at(0u,0.01),step,p.radius*0.84,16u,9u,1u,-0.11,0.82));
        next++;
    }
    if w.birch+w.alder+w.mountain+w.acai+w.andean>0u {
        for(var i=0u;i<2u;i++){
            let a=select(0.27,3.26,i==1u);
            if w.river+w.himalayan>0u {
                let t=select(0.021,0.04,w.river!=0u);
                var d=radial(a+select(0.29,0.56,w.river!=0u)*signed(state))*h*p.spread*select(0.51,0.68,w.river!=0u);
                d.y=h*(0.62+0.19*signed(state)); d.x+=p.lean*h;
                limb(next,state,Limb(0u,t,axis_at(0u,t),d,p.radius*select(0.79,0.69,w.river!=0u),21u,14u,1u,0.082,0.0));
            } else {
                let az=a+0.34*signed(state);
                var d=radial(az)*h*p.spread*(0.42+0.08*signed(state));
                let j=signed(state);
                d.y=h*select(select(0.81+0.09*j,0.55+0.12*j,w.mountain+w.andean>0u),0.54+0.1*j,w.acai!=0u);d.x+=h*p.lean;
                if w.quadrijuga!=0u {
                    d*=0.78+0.4*rng(state);
                    let t=0.095+0.22*rng(state);
                    limb(next,state,Limb(0u,t,axis_at(0u,t),d,p.radius*0.8,22u,15u,1u,-0.048,0.0));
                } else {
                    limb(next,state,Limb(0u,0.017,axis_at(0u,0.017),d,p.radius*0.79,24u,16u,1u,-0.038,select(0.0,0.78,w.acai!=0u)));
                }
            }
            next++;
        }
    }
    if w.doum!=0u {
        let a=signed(state)*PI;
        for(var sign=-1;sign<=1;sign+=2){
            let d=radial(a)*h*p.spread*0.42*f32(sign)+UP*h*(0.22+0.035*signed(state));
            let arm=next;
            limb(arm,state,Limb(0u,0.95,axis_at(0u,0.95),d,p.radius*0.72,12u,10u,1u,-0.075,0.78));
            next++;
            for(var side=-1;side<=1;side+=2){
                let step=radial(a+f32(side)*1.21)*h*p.spread*0.39*f32(sign)+UP*h*(0.203+0.073*signed(state));
                limb(next,state,Limb(arm,0.97,axis_at(arm,0.97),step,p.radius*0.53,9u,8u,1u,-0.06,0.81));
                next++;
            }
        }
    }
    grow_arms(next,state);
}

fn trunk() {
    let w=p.s;
    var state=p.seed;
    var stems=p.seed^0x518836e7u;
    let phase=rng(&stems);
    if w.continuation!=0u {
        maple_stems();
        _ = roots(10u,&state);
        return;
    }
    for(var i=0u;i<w.stems;i++){
        let id=select(0u,w.first-w.stems+i,i>0u);
        var d=vec3f(p.height*p.lean*select(1.0,0.14,p.bush!=0u),p.height*w.stem,0.0);
        if w.coast!=0u {d+=radial(w.wind)*p.height*0.24*w.exposure;}
        var origin=vec3f(0);
        if w.stems>1u {
            let a=2.0*PI*(phase+(f32(i)+0.5*signed(&stems))/f32(w.stems));
            let f=sqrt(rng(&stems));
            let tilt=w.stem_angle*f;
            origin=radial(a)*p.radius*f;
            d+=radial(a)*d.y*sin(tilt);
            d.y*=cos(tilt);
        }
        let tip=select(select(0.0,0.42,w.caudex!=0u),0.62,w.habit==5u);
        limb(id,&state,Limb(0u,0.0,origin,d,p.radius,select(24u,36u,i==0u),select(16u,32u,i==0u),0u,0.0,tip));
    }
    let next=roots(10u,&state);
    native_leaders(next,&state);
    axes[0].bud_seed=state;
    if w.joshua!=0u && w.habit!=5u {mark_spray(0u,axis_at(0u,1.0),0.0,1.0);}
}
