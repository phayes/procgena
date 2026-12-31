import package::flora_boughs::bend_crooked;
// Root fans, stem groups and primary leaders from grow.js and
// plants/australian-trees.js. Each leader is an actual parent in the rig.
import package::flora_common::{p,axes,UP,PI,FALLING,signed,rng,radial,unit};
import package::flora_scaffold::grow_arms;
import package::flora_limb::{Limb,limb,axis_at,mark_spray,size_spray};
import package::flora_drawn_crowns::FEROX;
import package::flora_ropes::grow_ropes;
import package::flora_tree_ferns::stain_stems;
import package::flora_shell::{crown_shell,trim_to_shell};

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
            axes[next].landing=FALLING;
            next++;
        }
        // Thinner roots close the cone. They have a stream of their own, so that the crown
        // does not depend on them.
        var own=p.seed+6151u;
        for(var i=0u;i<17u;i++){
            let t=0.09+0.2*rng(&own);
            let base=axis_at(0u,t);
            let way=radial(f32(i)*2.4+1.1+0.4*signed(&own));
            let foot=way*h*(0.034+0.075*rng(&own))-UP*0.008*h;
            limb(next,&own,Limb(0u,t,base,foot-base,p.radius*(0.26+0.16*rng(&own)),8u,6u,1u,0.03,0.7));
            axes[next].landing=FALLING;
            next++;
        }
    }
    if w.mangrove!=0u {
        for(var i=0u;i<11u;i++){
            let loops=w.loop_root!=0u;
            let t=select(0.17,0.09,loops)+select(0.35,0.24,loops)*rng(state);
            let top=axis_at(0u,t);
            let a=f32(i)*2.39996+0.33*signed(state);
            let span=h*p.spread*(0.27+0.32*rng(state));
            let root=next;
            let r=p.radius*(0.31+0.15*rng(state));
            limb(root,state,Limb(0u,t,top,radial(a)*span-UP*(top.y+0.04),r,14u,8u,1u,select(0.21,0.36,loops),0.42));
            axes[root].landing=FALLING;
            next++;
            for(var side=-1;side<=1;side+=2){
                let q=0.4+0.31*rng(state);
                let origin=axis_at(root,q);
                let az=a+f32(side)*(0.56+0.52*rng(state));
                let step=radial(az)*span*(0.4+0.29*rng(state))-UP*(origin.y+0.04);
                limb(next,state,Limb(root,q,origin,step,p.radius*0.16,9u,6u,2u,0.12,0.4));
                axes[next].landing=FALLING;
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
    let count=leader_count();
    let k=i%count;
    return select(0u,w.first-count+k,k>0u);
}

// Number of stems that share a tree's limbs between them, except for a doum palm's.
fn leader_count()->u32 {
    let w=p.s;
    if w.stems>1u {return w.stems;}
    return max(w.canes,w.crown_stems);
}

// Whether limb `i` is the first on one of several stems.
fn leads_stem(i:u32)->bool {
    let stems=leader_count();
    return stems>1u && i<stems;
}

// Whether frond `i` of a fan palm or a traveller's tree has a blade. A sparse plant has fewer
// blades.
fn has_blade(i:u32)->bool {
    let w=p.s;
    if w.traveller!=0u {return i<u32(floor(f32(p.branches)*min(1.0,p.density/1.45)+0.5));}
    return w.fan==0u || fract(f32(i)*0.754877666)<p.density/1.8;
}

// The share of a fan palm's fronds that hang dry below the others, unless it is pruned. The same
// numbers are in `palm` in `flora_special.wesl` and `flora_fronds.wesl`.
fn dry_share()->f32 {
    let w=p.s;
    return select(select(select(0.0,0.217,w.doum!=0u),0.129,w.windmill!=0u),0.302,w.washingtonia!=0u);
}

// Whether frond `i` is sure to stay and to be alive on a palm or a tree fern, of which some are
// pollarded, pruned or sparse. `leafy_branches` in the flora crate counts these.
fn keeps_frond(i:u32)->bool {
    let w=p.s;
    let low=select(dry_share(),0.28,w.habit==6u);
    let cut=w.habit==5u && i%3u!=0u;
    return !cut && f32(i)+0.18>=low*f32(p.branches) && has_blade(i);
}

// The stem that holds frond `i` of a palm or a tree fern. Fronds take turns. If that would leave
// a stem without living ones, the living fronds take turns among themselves.
fn frond_leader(i:u32)->u32 {
    let stems=leader_count();
    if stems<2u || !keeps_frond(i) {return leader(i);}
    var held=0u;
    var turn=0u;
    for(var k=0u;k<p.branches;k++){
        if !keeps_frond(k) {continue;}
        held|=1u<<(k%stems);
        turn+=u32(k<i);
    }
    return leader(select(turn,i,countOneBits(held)==stems));
}

// Foot of a slender stem that leans along `step`, `share` times as far from the middle as the
// stems of its tree are on average.
fn spaced_foot(step:vec3f,share:f32)->vec3f {
    // The outer stems stand in a ring, where many are closer to each other than to the middle.
    let outer=max(2.0,f32(leader_count())-1.0);
    let ring=p.s.stem_spacing/min(1.0,2.0*sin(PI/outer));
    return unit(vec3f(step.x,0.0,step.z))*(ring*share);
}

// Heading of slender stem `i`, counted from the second. The first two stand on opposite sides,
// `apart` radians from each other, and later pairs fill the gaps between them.
fn stem_heading(i:u32,apart:f32)->f32 {
    return apart*f32(i)+1.5*f32(i/2u);
}

// Several slender stems that rise from one collar. The outer ones lean over the ground, so
// that the crown is full to its skirt.
fn grow_stems(first:u32,state:ptr<function,u32>) {
    let w=p.s;
    let h=p.height;
    let turn=signed(state)*PI;
    for(var k=1u;k<w.crown_stems;k++){
        let heading=turn+f32(k)*2.0*PI/f32(w.crown_stems-1u)+0.3*signed(state);
        var step=radial(heading)*(h*p.spread*(0.4+0.24*rng(state)));
        step.y=h*w.stem*(0.68+0.27*rng(state));
        step.x+=h*p.lean;
        // The stems leave the ground a little apart.
        var foot=axis_at(0u,0.004)+spaced_foot(step,(1.6+2.6*rng(state))/2.9);
        foot.y=-0.01*h;
        let id=first+k-1u;
        limb(id,state,Limb(0u,0.004,foot,step,p.radius*(0.7+0.22*rng(state)),16u,12u,1u,0.1,0.0));
        axes[id].flower_angle=heading;
    }
}

// The upright leader that ends a conifer's crown in a point, with nine side shoots that join
// it to the last boughs.
fn grow_tip(first:u32) {
    let w=p.s;
    let h=p.height;
    var wood=p.seed+60493u;
    let lax=w.nod>0.1;
    // Scale leaves clasp the shoot, so a thin leader would show as a bare spike.
    let scaly=w.scaly!=0u;
    let size=h*(0.056+0.01*rng(&wood))*select(1.0,0.7,scaly);
    let step=radial(rng(&wood)*2.0*PI)*(size*w.nod)+UP*size;
    let top=axis_at(0u,1.0);
    limb(first,&wood,Limb(0u,0.97,axis_at(0u,0.97),step,max(p.radius*0.025,0.004),select(4u,7u,lax),4u,3u,w.nod*0.4,0.3));
    mark_spray(first,top,select(1.05,0.92,scaly),select(1.1,1.3,scaly));
    size_spray(first,select(0.36,0.72,scaly),0.0);
    axes[first].bud_seed=p.seed+60488u;

    let turn=rng(&wood)*2.0*PI;
    for(var i=0u;i<9u;i++){
        let t=f32(i)/9.0;
        let twig=radial(turn+f32(i)*2.39996)*(size*(0.46-0.36*t)*(0.9+0.2*rng(&wood)))
            +UP*(size*select(0.12,-0.08,lax));
        let low=i<3u;
        let parent=select(first,0u,low);
        let at=select(t-0.3,0.955+0.014*f32(i),low);
        let id=first+1u+i;
        limb(id,&wood,Limb(parent,at,axis_at(parent,at),twig,max(p.radius*0.012,0.002),3u,3u,3u,select(0.0,0.12,lax),0.3));
        mark_spray(id,top,select(1.02,0.9,scaly),0.55);
        size_spray(id,select(0.42-0.18*t,0.85-0.3*t,scaly),0.0);
        axes[id].bud_seed=p.seed+60488u+7919u*(i+1u);
    }
}

fn native_leaders(first:u32,state:ptr<function,u32>) {
    let w=p.s;
    let h=p.height;
    // The stems come last, where `leader` looks for them.
    var next=first+w.ropes;
    if w.crown_stems>1u {
        grow_stems(next,state);
        next+=w.crown_stems-1u;
    }
    grow_ropes(first,state);
    // Stems fork from the first one, unless the recipe spreads their feet over the ground.
    let outer=max(w.canes,1u)-1u;
    let spread=w.stem_spacing>0.0;
    let forked=w.grey_mangrove+w.birch+w.alder+w.mountain+w.acai+w.andean>0u;
    if w.grey_mangrove!=0u && outer>0u {
        let phase=signed(state)*PI;
        for(var i=0u;i<outer;i++){
            let d=radial(phase+stem_heading(i,2.87))*h*p.spread*0.45+UP*h*(0.52+0.065*signed(state));
            let t=select(0.115,0.0,spread);
            limb(next,state,Limb(0u,t,axis_at(0u,t)+spaced_foot(d,1.0),d,p.radius*0.71,15u,12u,1u,-0.12,0.0));
            next++;
        }
    }
    // The suckers of a clump.
    for(var k=1u;!forked && k<w.canes;k++){
        let a=f32(k)*2.4+0.2*signed(state);
        let step=radial(a)*h*p.spread*(0.29+0.24*rng(state))*w.splay+UP*h*w.stem*(1.0-0.53*f32(k)/f32(w.canes));
        let share=(1.9+0.8*f32(k))/(1.9+0.4*f32(w.canes));
        limb(next,state,Limb(0u,0.0,spaced_foot(step,share),step,p.radius*0.84,16u,9u,1u,-0.11,0.82));
        next++;
    }
    if w.birch+w.alder+w.mountain+w.acai+w.andean>0u {
        for(var i=0u;i<outer;i++){
            let a=0.27+stem_heading(i,2.99);
            if w.river+w.himalayan>0u {
                let t=select(select(0.021,0.04,w.river!=0u),0.0,spread);
                var d=radial(a+select(0.29,0.56,w.river!=0u)*signed(state))*h*p.spread*select(0.51,0.68,w.river!=0u);
                d.y=h*(0.62+0.19*signed(state)); d.x+=p.lean*h;
                limb(next,state,Limb(0u,t,axis_at(0u,t)+spaced_foot(d,1.0),d,p.radius*select(0.79,0.69,w.river!=0u),21u,14u,1u,0.082,0.0));
            } else {
                let az=a+0.34*signed(state);
                var d=radial(az)*h*p.spread*(0.42+0.08*signed(state));
                let j=signed(state);
                d.y=h*select(select(0.81+0.09*j,0.55+0.12*j,w.mountain+w.andean>0u),0.54+0.1*j,w.acai!=0u);d.x+=h*p.lean;
                if w.quadrijuga!=0u {
                    d*=0.78+0.4*rng(state);
                    let t=select(1.0,0.0,spread)*(0.095+0.22*rng(state));
                    let foot=axis_at(0u,t)+spaced_foot(d,1.0);
                    // A stem that reached the edge of the crown would turn there at a right
                    // angle. It ends inside, so that its last bough can carry on upwards.
                    if w.dome>0.0 {d=trim_to_shell(crown_shell(),foot+d,0.7)-foot;}
                    limb(next,state,Limb(0u,t,foot,d,p.radius*0.8,22u,15u,1u,-0.048,0.0));
                } else {
                    let palm=w.acai!=0u;
                    let t=select(0.017,0.0,palm || spread);
                    let foot=select(axis_at(0u,t),vec3f(0),palm)+spaced_foot(d,1.0);
                    limb(next,state,Limb(0u,t,foot,d,p.radius*0.79,24u,16u,1u,-0.038,select(0.0,0.78,palm)));
                }
            }
            next++;
        }
    }
    // One trunk forks into four crowns. Several full trunks have a crown each instead.
    if w.doum!=0u && w.stems<=1u {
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
    for(var i=0u;i<w.stems;i++){
        let id=select(0u,w.first-w.stems+i,i>0u);
        var d=vec3f(p.height*p.lean*select(1.0,0.14,p.bush!=0u),p.height*w.stem,0.0);
        if w.coast!=0u {d+=radial(w.wind)*p.height*0.24*w.exposure;}
        var origin=vec3f(0);
        if w.stems>1u {
            let a=2.0*PI*(phase+(f32(i)+0.5*signed(&stems))/f32(w.stems));
            let f=sqrt(rng(&stems));
            let tilt=w.stem_angle*f;
            // The feet fill one base, or a round patch with as much ground for each as the
            // spacing asks for.
            let patch_radius=select(p.radius,w.stem_spacing*sqrt(f32(w.stems)/PI),w.stem_spacing>0.0);
            origin=radial(a)*(patch_radius*f);
            d+=radial(a)*d.y*sin(tilt);
            d.y*=cos(tilt);
        }
        let tip=select(select(0.0,0.42,w.caudex!=0u),0.62,w.habit==5u);
        limb(id,&state,Limb(0u,0.0,origin,d,p.radius,select(24u,36u,i==0u),select(16u,32u,i==0u),0u,0.0,tip));
        bend_crooked(id);
    }
    var next=roots(10u,&state);
    if w.spired!=0u {
        grow_tip(next);
        next+=10u;
    }
    native_leaders(next,&state);
    if w.stems<=1u {
        for(var i=1u;i<leader_count();i++){bend_crooked(leader(i));}
    }
    if w.fern.grows!=0u {stain_stems();}
    axes[0].bud_seed=state;
    // Every trunk of these ends in a head of leaves.
    if w.drawn==FEROX || (w.joshua+w.tuft!=0u && w.habit!=5u) {
        for(var i=0u;i<leader_count();i++){
            let id=leader(i);
            mark_spray(id,axis_at(id,1.0),0.0,1.0);
        }
    }
}
