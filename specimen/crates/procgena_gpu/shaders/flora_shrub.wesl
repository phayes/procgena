import package::flora_common::{p,axes,rng,signed,UP,PI,radial,unit};
import package::flora_basal::leader;
import package::flora_buds::FLAT_BRANCHES;
import package::flora_limb::{DRAW,Limb,limb,axis_at,mark_spray};

// Random draws that `limb` takes for the short stem between a trunk and an outer cane.
const LINK_DRAWS: u32 = 13u;

fn flip(i:u32)->f32 {return select(-1.0,1.0,i%2u==0u);}

// Relative distance of shrub cane `i` from the centre, squared.
fn shrub_u(i: u32) -> f32 {
    return (f32(i) + 0.45) / f32(p.branches);
}

// Radius in metres of the patch that spaced stems rise from, or 0 if they share one base.
fn patch_radius() -> f32 {
    return p.s.stem_spacing * sqrt(f32(p.branches) / PI);
}

// How far spaced stems, from 0 for one crowded base to 1, grow as separate plants. Those
// lean any way instead of outwards.
fn apart() -> f32 {
    return saturate(p.s.stem_spacing / 0.2);
}

// Grows a shrub's cane and returns the first free axis after it. Outer canes
// first get a short stem that joins them to the trunk, unless the stems are spaced.
fn shrub_main(first: u32, i: u32, around: f32, state: ptr<function, u32>) -> u32 {
    let h = p.height;
    let spaced = p.s.stem_spacing > 0.0;
    // A random stream for spaced stems alone, so that other shrubs keep their shapes.
    var own = p.seed + 7919u * (i + 1u);
    let a = around + apart() * PI * signed(&own);
    let u = shrub_u(i);
    let reach = sqrt(u) * h * p.spread;
    let w=p.s;
    let low=w.architecture==1u;
    let arch=w.architecture==2u;
    let upright=w.architecture==3u;
    let vase=w.architecture==4u;
    let hedge=w.architecture==7u;
    let distance=select(select(select(select(0.28,0.53,hedge),0.16,arch),0.09,vase),0.68,low);
    var origin = radial(a) * (reach * distance);
    origin.y = -0.008 * h;
    origin.x += p.lean * h * 0.12;
    var delta = radial(a) * (reach * (0.58 + p.irregularity * signed(state) * 0.17));
    delta.y = h * (0.72 - (1.0 - p.lift) * u * 0.94 + 0.064 * signed(state)) - origin.y;
    if w.boxwood!=0u || w.flower==14u || w.flower==11u || w.flower==9u || w.flower==6u {
        delta.y=h*(0.74-0.41*u+0.035*signed(state));
    }
    if hedge {
        origin.z*=0.46;
        delta=vec3f(1.56*reach*cos(a),h*(0.68+0.04*signed(state))-origin.y,0.41*reach*sin(a));
    } else if low {delta*=1.94;delta.y=h*(0.35-0.29*u+0.046*signed(state));}
    else if arch {delta*=1.34;delta.y=h*(0.77-0.48*u+0.06*signed(state)-0.071*f32(w.pilu));}
    else if vase {delta*=1.21;delta.y=h*(0.71-0.11*u+0.09*signed(state));}
    else if upright {delta*=0.47;delta.y=h*(0.78-0.21*u+0.08*signed(state));}
    else if w.architecture==5u {delta.y=h*(0.63*sqrt(1.0-0.93*u)+0.024*signed(state));}
    else if w.architecture==6u {delta*=1.12;delta.y=h*(0.71-0.17*floor(3.0*u)+0.04*signed(state));}
    if !hedge {
        if w.boxwood!=0u {delta.y=h*(0.73-0.21*u*u+0.055*signed(state))-origin.y;}
        if w.rosemary!=0u {delta*=1.22;delta.y=h*(0.86-0.36*u+0.128*signed(state))-origin.y;}
        if w.sage!=0u {delta*=1.18;delta.y=h*(0.74-0.32*u+0.19*signed(state))-origin.y;}
        if w.dwarf!=0u {delta*=1.19;delta.y=h*(0.39-0.28*u+0.083*signed(state))-origin.y;}
    }
    if spaced {
        // Stems stand evenly over the patch, moved a little out of line.
        let foot = radial(around) * max(reach * distance, sqrt(u) * patch_radius());
        origin = vec3f(foot.x, origin.y, foot.z);
        origin.x += 0.35 * p.s.stem_spacing * signed(&own);
        origin.z += 0.35 * p.s.stem_spacing * signed(&own);

        // Each has a lean and a height of its own.
        let far = h * p.spread * (0.55 + 0.35 * signed(&own));
        let tall = h * (0.62 + 0.2 * signed(&own));
        delta = mix(delta, radial(a) * far + UP * tall, apart());
    }
    let radius=p.radius*(select(select(0.3,0.55,w.flower==19u),0.72,w.gugal!=0u)+0.18*signed(state));

    var next = first;
    if w.caudex!=0u {
        origin=axis_at(0u,0.98-0.38*u);
        delta.y=max(0.13*h,delta.y-origin.y);
    } else if u > 0.24 {
        if spaced {
            // `branch_state` counts the draws of the stem left out here.
            *state += LINK_DRAWS * DRAW;
        } else {
            let joint = axis_at(0u, 0.16);
            limb(next, state, Limb(
                0u, 0.16, joint, origin - joint,
                radius * 1.3, 4u, 5u, 1u, 0.03, 0.6,
            ));
            next++;
        }
    }
    if w.wand != 0u {
        return wand(next, origin, delta, radius, &own);
    }
    let cane_id = next;
    next++;
    limb(cane_id, state, Limb(
        0u, 0.0, origin, delta,
        radius, 10u, 7u, 1u, select(select(select(-0.046,0.04,low),-0.22,vase),select(0.48,0.36,w.pilu!=0u),arch), 0.0,
    ));

    for (var k = 0u; k < p.forks; k++) {
        let v = (f32(k) + 0.72 + 0.2 * signed(state)) / f32(p.forks);
        let fork_t = p.start + (1.0 - p.start) * v;
        let angle = a - flip(k) * (1.38 - 0.83 * v + 0.43 * signed(state));
        var fork_delta = radial(angle)
            * (h * p.spread * (0.67 - 0.5 * v + 0.15 * signed(state)));
        fork_delta.y = h
            * (0.012 + 0.23 * p.lift + 0.074 * signed(state) - 0.115 * u + 0.08 * v);
        let fork_origin = axis_at(cane_id, fork_t);
        if hedge {fork_delta.z*=0.46;}
        if low {fork_delta*=1.3;fork_delta.y=h*(0.043+0.062*v);}
        if arch {fork_delta.y+=h*(0.16-0.35*v)*u;}
        if upright {fork_delta*=0.57;fork_delta.y+=0.126*h;}
        if vase {fork_delta.y+=h*0.055;}
        if w.architecture==6u {fork_delta.y*=0.47;}
        if w.boxwood!=0u && !hedge {
            let y=0.5+0.39*cos(PI*u)+0.105*(v-0.5);
            let span=p.spread*0.86*sqrt(max(0.0,1.0-(y-0.5)*(y-0.5)*4.0));
            fork_delta=radial(a-flip(k)*(0.21+0.32*u))*h*span+UP*y*h-fork_origin;
        }
        // The foliage pass expects the first shoot right after its fork. It
        // swaps the two to spray the shoot first.
        let fork_id = next;
        next++;
        limb(fork_id, state, Limb(
            cane_id, fork_t, fork_origin, fork_delta,
            radius * (0.56 - 0.35 * v), 6u, 5u, 2u, select(select(select(0.11,0.015,low),0.29,w.flower==13u),0.36,arch), 0.0,
        ));

        for (var m = 0u; m < w.shrub_shoots; m++) {
            let t = select(0.9*f32(m+1u)/f32(w.shrub_shoots),0.18+0.18*f32(m),w.shrub_shoots==5u);
            let shoot_origin = axis_at(fork_id, t);
            var shoot_delta = radial(angle + f32(m) * 2.4)
                * (h * (0.092 + 0.048 * signed(state)));
            shoot_delta.y = h * (0.066 + 0.082 * p.lift + 0.076 * signed(state) - 0.063 * u);
            if w.flower==13u {shoot_delta.y*=1.0-1.75*f32(m)/4.0;}
            if w.berries>0u && m>=3u {shoot_delta*=1.33;}
            if w.flower==21u && m==4u {shoot_delta*=1.62;}
            if w.boxwood!=0u && !hedge {shoot_delta*=0.58;}
            if low {shoot_delta.y+=0.052*h;}
            if arch {shoot_delta.y-=0.055*h*v;}
            if hedge {shoot_delta.z*=0.55;}
            limb(next, state, Limb(
                fork_id, t, shoot_origin, shoot_delta,
                max(radius * 0.14, 0.0004), 3u, 3u, 3u, 0.04, 0.0,
            ));
            let light = 0.68 + 0.3 * v + 0.15 * signed(state);
            var mult=1.26;
            if w.flower==8u {mult=0.6;}
            if w.flower==21u {mult=select(0.64,0.19,m==4u);}
            if w.flower==22u {mult=select(0.0,0.24,m==0u);}
            mark_spray(next,shoot_origin,light,max(0.00001,mult*select(1.0,0.43,p.sparse!=0u)));
            // The outer shoots may flower. The foliage pass decides, because
            // the chance comes from the leaf stream.
            axes[next].bells=m+1u;
            axes[next].flower_angle = angle;
            next++;
            if m == 0u {
                // The fork carries leaves too, lit like its first shoot.
                mark_spray(fork_id, fork_origin, light, 0.97);
            }
        }
    }
    return next;
}


// Share of wands that fork once, and that flower.
const WAND_FORKS: f32 = 0.3;
const WAND_FLOWERS: f32 = 0.3;

// Grows a long stem with a short leafy branch at each of its joints, left and right in
// turn, and one at its tip. Some stems fork once, into a second stem with half as many.
// Returns the first free axis after them.
fn wand(first: u32, origin: vec3f, delta: vec3f, radius: f32, state: ptr<function, u32>) -> u32 {
    let forked = p.forks >= 2u && rng(state) < WAND_FORKS;
    let flowers = rng(state) < WAND_FLOWERS;
    let turn = select(-1.0, 1.0, rng(state) < 0.5) * (0.6 + 0.5 * rng(state));
    let count = 1u + p.forks + select(0u, 1u + p.forks / 2u, forked);

    var stem = first;
    var along = delta;
    for (var j = 0u; j < count; j++) {
        // Each stem comes first, as joint 0, and then its branches.
        let second = j > p.forks;
        let joint = select(j, j - p.forks - 1u, second);
        let joints = select(p.forks, p.forks / 2u, second);
        var l = Limb(0u, 0.0, origin, delta, radius, max(2u, joints), 7u, 1u, 0.1, 0.0);
        if joint == 0u {
            stem = first + j;
            if second {
                // Fork off low down, at an angle to the first stem.
                let heading = atan2(delta.z, delta.x) + turn;
                along = 0.75 * (radial(heading) * length(delta.xz) + UP * delta.y);
                l = Limb(first, 0.3, axis_at(first, 0.3), along, 0.75 * radius, max(2u, joints), 5u, 2u, 0.1, 0.0);
            }
        } else {
            // The lowest branch grows close to the ground.
            let t = (f32(joint) - 0.6) / (f32(joints) - 0.6);
            let base = axis_at(stem, t);
            let ahead = unit(base - axis_at(stem, max(0.0, t - 0.5 / f32(joints))));
            let side = unit(cross(along, UP)) * select(-1.0, 1.0, joint % 2u == 1u);
            var way = unit(0.65 * ahead + side * (0.85 + 0.25 * signed(state)) + UP * (0.18 + 0.2 * signed(state)));
            if joint == joints {
                way = unit(ahead + 0.25 * UP);
            }
            let size = p.s.blade_length * mix(FLAT_BRANCHES.x, FLAT_BRANCHES.y, rng(state));
            l = Limb(stem, t, base, way * size, max(0.3 * radius, 0.0006), 3u, 3u, 3u, 0.04, 0.0);
        }
        limb(first + j, state, l);

        // The flowers open on the last few branches of the first stem.
        if joint > 0u {
            let light = 0.76 + 0.26 * l.t + 0.1 * signed(state);
            mark_spray(first + j, l.origin, light, 1.26);
            axes[first + j].flower_angle = atan2(l.delta.z, l.delta.x);
            axes[first + j].bells = select(0u, 4u, flowers && !second && joint + 3u >= joints);
        }
    }
    return first + count;
}

// Woody suckers carry both blades and terminal fruit on the sampled path.
fn cane_main(first:u32,i:u32,a:f32,state:ptr<function,u32>)->u32 {
    let h=p.height;
    let w=p.s;
    let sumac=w.sumac!=0u;
    let spread=sqrt((f32(i)+0.5)/f32(p.branches));
    let reach=p.spread*spread*(0.79+0.12*signed(state));
    let rise=0.77-0.24*spread*spread+0.09*signed(state);
    let radius=p.radius*(select(0.33,0.84,sumac)+0.12*signed(state));
    let run=select(select(0.04,0.104,w.choke!=0u),0.17,sumac)*spread*h;
    var parent=leader(i);
    var stem=first;
    var foot=radial(a)*max(run,spread*patch_radius())-UP*0.009*h;
    if w.stem_spacing>0.0 {
        parent=0u;
        *state+=LINK_DRAWS*DRAW;
    } else {
        limb(first,state,Limb(parent,0.12,axis_at(parent,0.12),radial(a)*run-UP*0.009*h,radius,4u,5u,1u,-0.06,0.94));
        parent=first;
        foot=axis_at(first,1.0);
        stem=first+1u;
    }
    limb(stem,state,Limb(parent,select(1.0,0.0,w.stem_spacing>0.0),foot,radial(a)*(h*reach-run)+UP*h*rise,radius,10u,8u,1u,select(0.055,0.19,w.elder+w.ninebark>0u),0.23));
    if w.sumac+w.bare+w.choke==0u {mark_spray(stem,axis_at(stem,0.0),1.19,1.0);axes[stem].flower_angle=a;}
    var next=stem+1u;
    let shoots=select(select(select(4u,2u,w.bare!=0u),3u,w.sumac+w.elder>0u),7u,w.service!=0u);
    for(var k=0u;k<p.forks;k++){
        let t=select(0.22,0.58,sumac)+select(0.76,0.4,sumac)*(f32(k)+0.5)/f32(p.forks);
        let phi=a-flip(k)*(1.02+0.75*signed(state));
        let base=axis_at(stem,t);
        let j=signed(state);
        let y=select(h*(0.17+0.1*j),h*(0.84+0.09*j)-base.y,sumac);
        let step=radial(phi)*h*select(0.123,0.22,sumac)*(0.94+0.36*signed(state))+UP*y;
        let fork=next;
        limb(fork,state,Limb(stem,t,base,step,radius*select(0.45-0.21*t,0.6-0.13*t,sumac),6u,6u,2u,select(select(0.08,0.32,sumac),0.23,w.elder!=0u),0.21));
        mark_spray(fork,base,1.19,1.0);axes[fork].flower_angle=phi;next++;
        for(var m=0u;m<shoots;m++){
            let az=phi+2.39996*f32(m)+signed(state);
            let at=0.31+0.68*(f32(m)+0.5)/f32(shoots);
            let d=radial(az)*h*select(0.078,0.11,sumac)+UP*h*(0.071+0.049*signed(state));
            limb(next,state,Limb(fork,at,axis_at(fork,at),d,radius*select(0.105,0.27,sumac),4u,4u,3u,select(0.045,0.32,sumac),0.0));
            mark_spray(next,axis_at(next,0.0),1.19,1.0);axes[next].flower_angle=az;
            next++;
        }
    }
    return next;
}
