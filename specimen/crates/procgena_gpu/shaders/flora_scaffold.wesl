// Native Australian crown scaffolds and eucalyptus leader competition.
// The trunk pass chooses leader weights and assigns fork sites. Each
// parallel bough invocation then reads only its own preallocated slot.
import package::flora_common::{p,axes,UP,PI,signed,rng,radial};
import package::flora_limb::{Limb,limb,axis_at};

struct Bough {
    id:u32, t:f32, direction:f32, reach:f32, rise:f32, edge:f32, radius:f32,
    // Whether this is the highest limb of its leader, on a gum.
    last:bool,
}

fn bole_radius(t:f32)->f32 {
    let split=min(0.9,p.start/p.s.stem);
    let crown=max(0.0,(t-split)/(1.0-split));
    return (0.99-0.26*t)*(1.0-0.965*pow(crown,0.87));
}

fn gum_radius(radius:f32,t:f32,level:u32,end:f32)->f32 {
    let collar=select(1.0,1.0+0.28*exp(-15.0*t),level<3u);
    let exponent=select(select(1.45,1.28,level==2u),1.12,level==1u);
    let floor_radius=clamp(p.tip_radius,0.01,0.5);
    let taper=floor_radius+(1.0-floor_radius)*pow(1.0-t,exponent);
    return radius*mix(collar*taper,1.0,end);
}

struct Leader {id:u32,angle:f32,weight:f32,count:u32}

fn gum_arms(first:u32,state:ptr<function,u32>) {
    let w=p.s;
    let h=p.height;
    let span=h*p.spread;
    let split=min(0.85,p.start/w.stem);
    var crown=p.seed+31543u;
    let phase=rng(&crown)*2.0*PI;
    let gap=(0.17+0.17*rng(&crown))*2.0*PI;
    // At most 16 primary stems, eight unequal arms and one offset leader.
    var leaders:array<Leader,25>;
    leaders[0]=Leader(0u,phase,select(0.9,0.36,w.basal!=0u),0u);
    let count=min(w.arms+u32(3.0*rng(&crown))-1u,p.branches-1u);
    var n=1u;
    for(var k=0u;k<count;k++){
        let rank=f32(k)/f32(count);
        let angle=phase+gap*0.5+(2.0*PI-gap)*(f32(k)+0.5+0.39*signed(&crown))/f32(count);
        let j=signed(&crown);
        let t=select(split+(1.0-split)*(0.56*rank+0.1*(j+1.0)*select(0.28,1.0,k!=0u)),
            0.012+0.042*(f32(k)+0.24*(j+1.0))/f32(count),w.basal!=0u);
        let base=axis_at(0u,t);
        let strength=0.59+0.57*rng(&crown);
        var d=radial(angle)*span*w.reach*strength*(1.21-0.31*rank);
        let far=w.reach*strength*(1.21-0.31*rank);
        let top=w.stem-w.drop*(1.18-0.58*rank+0.51*signed(&crown))
            +select(0.0,0.1*strength-0.38*max(0.0,far-0.42),w.basal!=0u);
        d.y=max(h*0.075,h*top-base.y);
        d.x+=p.lean*d.y;
        let radius=select(min(0.69*strength,bole_radius(t)*0.73),0.41+0.25*strength,w.basal!=0u);
        limb(first+k,state,Limb(0u,t,base,d,p.radius*radius,18u,16u,1u,-0.076*w.bend,0.073));
        leaders[n]=Leader(first+k,angle,strength,0u);
        n++;
    }
    if w.basal==0u && p.branches>=4u {
        let t=split+(1.0-split)*(0.44+0.24*rng(&crown));
        let base=axis_at(0u,t);
        let angle=phase+PI+0.82*signed(&crown);
        var d=radial(angle)*span*(0.092+0.088*rng(&crown));
        d.y=h*(0.85+0.05*rng(&crown))-base.y;
        d.x+=p.lean*d.y;
        let radius=min(0.47,bole_radius(t)*0.73);
        limb(first+count,state,Limb(0u,t,base,d,p.radius*radius,13u,16u,1u,-0.096*w.bend,0.044));
        leaders[0].weight=0.5;
        leaders[n]=Leader(first+count,angle,0.9+0.66*rng(&crown),0u);
        n++;
    }
    for(var k=1u;k<w.stems;k++){
        leaders[n]=Leader(w.first-w.stems+k,phase+f32(k)*2.4,0.9,0u);
        n++;
    }

    // A stronger leader gets more boughs. The two passes keep the order
    // and final count on each leader independent of thread scheduling.
    for(var i=0u;i<p.branches;i++){
        var slot=0u;
        for(var k=1u;k<n;k++){
            if (f32(leaders[k].count)+0.52)/leaders[k].weight <
                    (f32(leaders[slot].count)+0.52)/leaders[slot].weight {slot=k;}
        }
        let id=w.first+i*p.stride;
        axes[id].parent=slot;
        axes[id].ordinal=leaders[slot].count;
        leaders[slot].count++;
    }
    for(var i=0u;i<p.branches;i++){
        let id=w.first+i*p.stride;
        let slot=axes[id].parent;
        let arm=leaders[slot];
        let order=axes[id].ordinal;
        // The highest lateral takes over where its leader tapers out, so that no limb ends
        // above its own leaves as a bare spike.
        let last=order+1u==arm.count;
        var u=0.97;
        if !last {u=(f32(order)+0.5+0.26*signed(&crown))/(f32(arm.count)-0.3);}
        let stem=axes[arm.id].level==0u;
        let start=select(select(0.32,0.24,w.fill!=0u),split+0.22*(1.0-split),stem);
        let t=start+(1.0-start)*u;
        let base=axis_at(arm.id,t);
        let sign=select(-1.0,1.0,(order+slot)%2u==1u);
        let heading=arm.angle+sign*(select(0.86+0.51*(1.0-u),0.3,last)+0.42*signed(&crown));
        let direction=select(clamp(heading,phase+gap*0.28,phase+2.0*PI-gap*0.28),heading,stem);
        let reach=span*select(0.43,0.29,stem)*select(1.0,0.58,last)*(1.11-0.44*u+0.25*signed(&crown))*(0.72+0.28*arm.weight);
        let out=base.xz-vec2f(p.lean*base.y,0);
        let edge=min(1.0,length(out)/max(span,1e-7));
        // Each lateral rises less the further out it ends, so that none leaves the dome.
        let end=min(1.0,length(out+0.9*reach*radial(direction).xz)/max(span,1e-7));
        let available=max(h*0.026,h*(0.95-0.36*pow(end,1.5))-base.y);
        let rise=min(available,reach*(0.36+0.68*p.lift+0.33*signed(&crown)));
        let parent=select(gum_radius(axes[arm.id].radius,t,1u,axes[arm.id].end),p.radius*bole_radius(t),stem);
        axes[id].radius=parent*(0.38+0.1*arm.weight)/1.28;
        axes[id].parent=arm.id;
        axes[id].t=t;
        // A main limb has at most 21 segments. Keep its precomputed
        // direction outside that range for other limbs' fracture decisions.
        axes[id].points[144]=vec4f(direction,reach,rise,edge);
        axes[id].points[143].x=f32(last);
    }
}

fn grow_arms(first:u32,state:ptr<function,u32>) {
    let w=p.s;
    if w.arms==0u {return;}
    if w.gum_crown!=0u {gum_arms(first,state);return;}
    let h=p.height;
    let phase=signed(state)*PI;
    let split=min(0.85,p.start/w.stem);
    for(var k=0u;k<w.arms;k++){
        let rank=f32(k)/f32(w.arms);
        let angle=phase+rank*2.0*PI+signed(state)*(0.22+0.24*p.irregularity);
        let t=select(split+(1.0-split)*rank*0.64,0.012+0.041*rank,w.basal!=0u);
        let base=axis_at(0u,t);
        let reach=p.spread*h*w.reach*(1.09-0.29*rank+signed(state)*0.19);
        let top=w.stem-w.drop*(1.14-0.87*rank+0.38*signed(state));
        let j=signed(state);
        let radius=select(0.58-0.29*rank+0.053*j,0.67+0.14*j,w.basal!=0u);
        var d=radial(angle)*reach;
        d.y=max(h*0.052,h*top-base.y);
        d.x+=p.lean*d.y;
        limb(first+k,state,Limb(0u,t,base,d,p.radius*radius,18u,16u,1u,select(-0.056,-0.118,w.basal!=0u)*w.bend,0.095));
        axes[first+k].flower_angle=angle;
    }
}

fn scaffold(i:u32,angle:f32,state:ptr<function,u32>)->Bough {
    let w=p.s;
    if w.gum_crown!=0u {
        let id=w.first+i*p.stride;
        let saved=axes[id].points[144];
        return Bough(axes[id].parent,axes[id].t,saved.x,saved.y,saved.z,saved.w,axes[id].radius,axes[id].points[143].x>0.0);
    }
    let split=min(0.85,p.start/w.stem);
    // Native scaffold limbs precede any extra user-defined trunks.
    let n=w.stems+w.arms;
    let slot=i%n;
    let arm=slot!=0u && slot<=w.arms;
    let id=select(0u,w.first-n+slot,slot>0u);
    let count=(p.branches-slot+n-1u)/n;
    let order=i/n;
    let u=(f32(order)+0.53+0.18*signed(state))/f32(count);
    let start=select(split+0.34*(1.0-split),select(0.38,0.22,w.fill!=0u),arm);
    let t=select(start+(1.0-start)*u,0.987,order+1u==count);
    let base=axis_at(id,t);
    let sign=select(-1.0,1.0,(order+slot)%2u==1u);
    var direction=angle;
    if arm {direction=axes[id].flower_angle+sign*(1.42-u+0.42*signed(state));}
    let span=p.height*p.spread;
    let reach=span*select(0.36,0.46,arm)*(1.25-0.45*u+signed(state)*(0.16+0.21*p.irregularity));
    let edge=min(1.0,length(base.xz-vec2f(p.lean*base.y,0)+radial(direction).xz*0.77*reach)/max(span,1e-7));
    let fall=select(select(0.29,0.32,w.basal!=0u),0.45,w.fill!=0u);
    let top=0.93-(1.0-p.start)*(fall*edge*edge+0.215*(1.0-u))+signed(state)*select(0.108,0.068,w.fill!=0u);
    let rise=(p.height*top-base.y)*(0.46+0.84*p.lift)*select(1.0,0.66+0.27*u,arm);
    let radius=select(0.39*p.radius,axes[id].radius*0.55,arm)*(1.26-0.74*t);
    return Bough(id,t,direction,reach,rise,edge,radius,false);
}
