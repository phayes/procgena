import package::flora_continuation::maple_crown;
// Woody growth: the trunk, its roots and the crown of main limbs.
//
// `trunk` must finish before any `crown` invocation starts. Each `crown`
// invocation then builds one main limb with everything that grows from it.
//
// The reference grows the whole tree from one random stream. Mulberry32 adds a
// constant to its state on every draw, so an invocation jumps straight to its
// place in that stream by counting the draws made before it.
import package::flora_common::{p, axes, rng, signed, UP, PI, radial, unit};
import package::flora_limb::{DRAW,Limb,limb,axis_at,mark_spray,clear_spray};
import package::flora_basal::{trunk,leader};
import package::flora_scaffold::{Bough,scaffold,gum_radius};
import package::flora_architecture::{branch_reach,branch_rise,branch_arch,fork_lift,shoot_step};
import package::flora_special::{special,pruned,fracture};
import package::flora_shrub::{shrub_main,cane_main};

// Builds main limb `i` with its forks and shoots. Axes are packed from the
// start of the limb's block in growth order, and the unused rest is cleared.
// `p.stride` must be at least `1 + forks * (1 + shoots + ceil(shoots * buds))`
// for trees and `2 + 6 * forks` for Salal.
fn crown(i: u32) {
    // A dispatch rounded up to whole workgroups has invocations to spare.
    if i >= p.branches {
        return;
    }
    var state = axes[0].bud_seed;
    let offset = signed(&state) * PI;
    state = branch_state(i,state,offset);

    let u = (f32(i) + 0.5 + signed(&state) * 0.32) / f32(p.branches);
    var level = u;
    var angle = offset;
    if p.s.whorls != 0u {
        let tier = fir_tier(i);
        level = u + (tier.x - u) * 0.2;
        angle += tier.y + signed(&state) * 0.22;
    } else {
        angle += f32(i) * 2.39996 + signed(&state) * 0.44;
    }

    let first = p.s.first + i * p.stride;
    var next = first;
    if p.s.continuation!=0u {
        next=maple_crown(i);
    } else if p.s.cane!=0u {
        next = cane_main(first,i,angle,&state);
    } else if p.bush != 0u {
        next = shrub_main(first, i, angle, &state);
    } else {
        var bough=Bough();
        if p.s.arms!=0u {
            bough=scaffold(i,angle,&state);
            angle=bough.direction;
        }
        next = special(first,i,u,angle,offset,&state);
        if next==0u {
            next = tree_main(first, i, u, level, angle, bough, &state);
        }
    }
    for (var id = next; id < first + p.stride; id++) {
        // The foliage pass also reads the parent and level of unused axes.
        axes[id].parent = 0u;
        axes[id].level = 0u;
        axes[id].segments = 0u;
        clear_spray(id);
    }
}

// Number of wood draws before the first fork, then per fork. A normal
// limb advances by the same amount at each rank. The variable grammars
// below need only their count draws, never another copy of the geometry.
fn branch_draws()->vec2u {
    let w=p.s;
    if w.cane!=0u {
        let shoots=select(select(select(4u,2u,w.bare!=0u),3u,w.sumac+w.elder>0u),7u,w.service!=0u);
        return vec2u(49u,22u+15u*shoots);
    }
    if p.bush!=0u {
        let extra=u32(w.architecture!=0u)+u32(w.boxwood>0u || w.flower==14u || w.flower==11u || w.flower==9u || w.flower==6u)
            +u32(w.architecture!=7u)*(w.boxwood+w.rosemary+w.sage+w.dwarf);
        return vec2u(36u+extra,23u+13u*w.shrub_shoots);
    }
    if w.palm!=0u {
        if w.traveller!=0u {return vec2u(39u,0u);}
        if w.fan!=0u {return vec2u(32u,0u);}
        if w.wax!=0u || w.feather!=0u {return vec2u(71u,0u);}
        return vec2u(58u,0u);
    }
    if w.habit==5u {return vec2u(31u+6u*(24u+4u*13u),0u);}
    if w.coast!=0u {return vec2u(54u,32u+9u*17u);}
    if w.monkey!=0u {return vec2u(68u,28u);}
    if w.norfolk!=0u {return vec2u(52u,36u);}
    if w.parana!=0u {return vec2u(51u,114u);}
    if w.quiver!=0u {return vec2u(1u+18u*select(7u,15u,p.forks>=6u),0u);}
    if w.dragon!=0u {return vec2u(60u*p.forks-1u,0u);}
    if w.joshua!=0u {return vec2u(32u,0u);}
    let tier=u32(w.whorls==0u && (w.tiers>0u || w.layered!=0u || w.kapok!=0u));
    let arch=u32(w.arms!=0u || w.envelope!=0u || (p.fir==0u && w.redwood==0u && w.silver==0u && w.ginkgo==0u && w.stone==0u && w.kapok==0u && w.larch==0u && w.patula==0u && w.chain==0u && w.willow==0u && w.umbrella==0u));
    let rise=u32(w.oak+w.silver+w.birch+w.aspen+w.ginkgo+w.larch+w.dawn+w.giant+w.redwood+w.bald+w.umbrella+w.olive+w.baobab+w.grandidier+w.swiss+w.patula+w.ghaf+w.banyan+w.poinciana+w.kapok+w.jack+w.bristle+w.yellowwood+w.palo+w.pohutukawa+w.silk+w.kauri+w.high_crown+w.guanacaste+w.mangrove+w.redbud+w.chain+w.babul+w.jujube+w.andean_oak+w.quadrijuga+w.fig+w.cork+w.floss+w.sea_grape+w.argan+w.apple+w.rhodo+w.black_pine+w.white_pine+w.deodar>0u)+2u*w.orange;
    let fork_draws=25u+w.oak+w.yew+w.silk+w.grandidier+w.kauri+w.high_crown+w.guanacaste+w.stone+w.kapok+w.poinciana+w.banyan+w.umbrella
        +u32(w.arms!=0u)+9u*(6u*w.babul+3u*w.jujube);
    let shoot_draws=14u+w.patula+w.larch+w.silver+w.dawn+w.jujube+w.willow+w.gum_crown+15u*(w.silver+w.willow);
    return vec2u(41u+tier+arch+rise-u32(w.arms!=0u),fork_draws+shoot_draws*p.shoots);
}

fn branch_state(i:u32,start:u32,offset:f32)->u32 {
    let w=p.s;
    let draws=branch_draws();
    let step=draws.x+draws.y*p.forks;
    if w.cane!=0u {return start+DRAW*i*step;}
    if p.bush!=0u {
        var total=i*step;
        for(var k=0u;k<i;k++){
            if (f32(k)+0.45)/f32(p.branches)>0.24 && w.caudex==0u {total+=13u;}
        }
        return start+DRAW*total;
    }
    if w.habit==5u && w.palm==0u {return start+DRAW*i*step;}
    let damage=w.habit>=1u && w.habit<=4u;
    let shortened=w.palm!=0u && (w.habit==5u || w.habit==6u);
    if !damage && !shortened && w.bristle+w.banyan+w.loop_root+w.arms+w.joshua==0u {
        return start+DRAW*i*step;
    }
    var state=start;
    for(var k=0u;k<i;k++){
        let u=(f32(k)+0.5+0.32*signed(&state))/f32(p.branches);
        let jitter=signed(&state);
        var a=offset+f32(k)*2.39996+0.44*jitter;
        if pruned(k,u) {continue;}
        if damage && w.whorls!=0u {a=offset+fir_tier(k).y+0.22*jitter;}
        if w.arms!=0u {
            if w.gum_crown!=0u {
                if damage {a=axes[w.first+k*p.stride].points[144].x;}
            } else if damage {
                a=scaffold(k,a,&state).direction;
            } else {
                let slot=k%(w.stems+w.arms);
                state+=DRAW*(3u+u32(slot!=0u && slot<=w.arms));
            }
        }
        if fracture(k,u,a) {
            state+=DRAW*71u;
            continue;
        }
        state+=DRAW*(draws.x-2u);
        if w.joshua!=0u {
            let count=1u+u32(rng(&state)*f32(p.forks)*0.72);
            state+=DRAW*21u*count;
            continue;
        }
        if w.bristle!=0u && (k%4u==0u || (k%3u==0u && u>0.64)) {
            state+=DRAW*23u;
            continue;
        }
        if w.loop_root!=0u && u<0.38 {state+=DRAW*37u;}
        if w.banyan!=0u && u<0.67 {state+=DRAW*139u;}
        var forks=p.forks;
        if w.gum_crown!=0u {forks=gum_forks(&state);}
        state+=DRAW*draws.y*forks;
    }
    return state;
}

fn gum_forks(state:ptr<function,u32>)->u32 {
    return max(1u,u32(floor(f32(p.forks)*(0.69+0.12*signed(state))+0.5)));
}

// Height fraction and angle of main limb `i` within the fir's whorls.
fn fir_tier(i: u32) -> vec2f {
    var state = p.seed + 2639u;
    var start = 0u;
    while start < p.branches {
        let count = min(p.branches - start, 4u + u32(3.0 * rng(&state)));
        let phase = 2.0 * PI * rng(&state);
        if i < start + count {
            let k = i - start;
            state += DRAW * k;
            let f = (f32(k) + 0.5) / f32(count);
            let t = (f32(start) + f32(count) * (0.38 + 0.19 * f + 0.09 * rng(&state)))
                / f32(p.branches);
            return vec2f(t, phase + f32(k) * 2.0 * PI / f32(count));
        }
        state += DRAW * count;
        start += count;
    }
    return vec2f(0.0);
}

// Widest radius a child may have at `t` along a parent of the given radius.
fn cap(radius: f32, t: f32, tip: f32) -> f32 {
    return radius * (1.0 + 0.28 * exp(-15.0 * t))
        * (tip + (1.0 - tip) * pow(1.0 - t, 0.86)) * 0.9 / 1.28;
}

// Alternates children between the two sides of their parent.
fn flip(i: u32) -> f32 {
    return select(-1.0, 1.0, i % 2u == 0u);
}

// Grows a tree's main limb and returns the first free axis after it.
fn tree_main(
    main_id: u32,
    i: u32,
    u: f32,
    level: f32,
    a: f32,
    bough: Bough,
    state: ptr<function, u32>,
) -> u32 {
    let fir = p.fir != 0u;
    let native_fir = p.native_fir != 0u;
    let swept = p.swept != 0u;
    let h = p.height;
    let lateral = h * p.lateral;

    let w=p.s;
    var tier=level;
    if w.whorls==0u {
        if w.tiers>0u {tier=(floor(u*f32(w.tiers))+0.45+0.17*signed(state))/f32(w.tiers);}
        else if w.kapok!=0u {tier=(floor(u*4.0)+0.4+0.15*signed(state))/4.0;}
        else if w.layered!=0u {tier=(floor(u*6.0)+0.46+0.14*signed(state))/6.0;}
        if native_fir {tier=mix(u,tier,0.26);}
    }
    var parent=leader(i);
    var main_t=p.start+(0.986-p.start)*select(tier,0.33+0.67*tier,w.bottle!=0u);
    if w.grandidier!=0u {main_t=0.74+0.21*p.start+u*(0.25-0.21*p.start);}
    var main_origin=axis_at(parent,main_t);
    var heading=a;
    var reach=bough.reach;
    if w.arms==0u {reach=h*p.spread*branch_reach(u,tier,a)*(0.87+(0.11+0.28*p.irregularity)*signed(state));}
    var rise=branch_rise(main_origin.y,u,tier,a,reach,state);
    var radius=p.radius*select(0.48-0.405*u,0.46-0.2*u,w.grandidier!=0u || w.bottle!=0u)
        *select(select(1.0,1.04,w.oak+w.gum>0u),0.44,fir || w.redwood!=0u);
    var edge=0.0;
    if w.arms!=0u {
        let fork=bough;
        parent=fork.id;
        main_t=fork.t;
        main_origin=axis_at(parent,main_t);
        heading=fork.direction;
        reach=fork.reach;
        rise=fork.rise;
        edge=fork.edge;
        radius=fork.radius;
    }
    let span=length(vec2f(reach,rise*p.lateral));
    var main_delta=radial(heading)*(reach*select(0.77,0.96,w.umbrella!=0u))+UP*(rise*select(0.83,0.97,w.umbrella!=0u));
    if w.mountain!=0u || (w.andean!=0u && w.quadrijuga==0u) || w.bristle+w.sea_grape>0u {main_delta.x+=reach*select(0.3,0.48,w.mountain!=0u);}
    if w.snow_gum+w.lenga>0u {main_delta.x+=reach*select(0.58,0.43,w.snow_gum!=0u);}
    if swept || w.black_pine!=0u {main_delta.x+=reach*select(0.56,0.36,w.black_pine!=0u);}
    let main_arch=branch_arch(u,state);
    limb(main_id,state,Limb(parent,main_t,main_origin,main_delta,radius,12u,select(16u,24u,p.close!=0u),1u,main_arch,0.0));
    var next=main_id+1u;
    if w.bristle!=0u && (i%4u==0u || (i%3u==0u && u>0.64)) {
        let prong=radial(a-0.6)*h*0.089+UP*h*(0.12+0.08*signed(state));
        limb(next,state,Limb(main_id,0.68,axis_at(main_id,0.68),prong,min(radius*0.38,cap(radius,0.68,p.tip_radius)),7u,6u,2u,-0.07,0.0));
        return next+1u;
    }
    if w.organ==4u {mark_spray(main_id,main_origin,1.19,1.0);}
    if w.loop_root!=0u && u<0.38 {
        let top=axis_at(main_id,0.63);
        limb(next,state,Limb(main_id,0.63,top,radial(a)*h*0.16-UP*(top.y+0.04),p.radius*0.225,12u,7u,2u,0.11,0.52));
        next++;
    }
    if w.banyan!=0u && u<0.67 {
        for(var k=0u;k<4u;k++){
            var t=0.42+0.57*rng(state);
            if k==0u {t=0.44+0.43*(t-0.42)/0.57;}
            let top=axis_at(main_id,t);
            var drop=top.y;
            if k>0u {drop*=0.23+rng(state)*0.68;}
            let dx=signed(state);
            let delta=vec3f(dx*h*0.012,-drop,h*signed(state)*0.012);
            limb(next,state,Limb(main_id,t,top,delta,p.radius*select(0.035,0.2,k==0u),10u,select(6u,8u,k==0u),1u,0.0,select(0.0,0.65,k==0u)));
            next++;
        }
    }
    var forks=p.forks;
    if w.gum_crown!=0u {forks=gum_forks(state);}
    var fork_start=0.17;
    if w.andean+w.kauri+w.high_crown+w.guanacaste+w.jack+w.stone+w.kapok+w.grandidier+w.silk+w.pohutukawa>0u {fork_start=0.61;}
    else if w.umbrella+w.willow+w.baobab+w.poinciana+w.black_pine>0u {fork_start=0.5;}
    else if w.oak+w.gum+w.olive+w.banyan>0u {fork_start=0.35;}
    if w.cherry!=0u {fork_start=0.66;}
    if w.sassafras!=0u {fork_start=0.57;}
    if w.arms!=0u {fork_start=select(0.43,0.19,w.fill!=0u);}
    if w.gum_crown!=0u {fork_start=select(0.56,0.42,w.fill!=0u);}
    for (var f = 0u; f < forks; f++) {
        let v = (f32(f) + 0.6 + signed(state) * 0.31) / f32(forks);
        let fork_t = fork_start + (1.0 - fork_start) * v;
        var angle = 0.0;
        if w.gum_crown!=0u {
            angle=select(0.52+(1.0-v)*0.9,0.18,f+1u==forks)+signed(state)*select(0.37,0.22,f+1u==forks);
        } else if !native_fir {
            angle = 0.32 + (1.0 - v) * 1.19 + signed(state) * 0.35;
        } else if f + 1u == p.forks {
            angle = signed(state) * 0.12;
        } else {
            angle = 0.48 + (1.0 - v) * 0.82 + signed(state) * 0.21;
        }
        let phi = heading - flip(f) * angle;
        var extension = 0.0;
        if fir {
            extension = lateral * (0.012 + 0.096 * (1.0 - u));
        } else if w.arms!=0u {
            extension=max(lateral*0.057,span*(0.26+0.15*(1.0-v)));
        } else if w.cypress!=0u {
            extension=lateral*(0.015+0.049*(1.0-u));
        } else {
            let min_fork=lateral*select(0.046,0.009+0.047*(1.0-u),w.redwood+w.bald+w.larch>0u);
            extension=max(min_fork,span*(0.21+0.17*(1.0-v)));
        }
        extension *= 0.98 + 0.28 * signed(state);
        let fork_width = select(select(select(0.87,0.66,w.yew!=0u),0.42,p.narrow!=0u),1.0,fir);
        var fork_delta=radial(phi)*extension*fork_width;
        fork_delta.y=fork_lift(u,v,heading,f,extension,axis_at(main_id,fork_t).y,edge,state);
        if w.mountain!=0u {fork_delta.x+=extension*0.32;}
        if swept {fork_delta.x+=extension*0.64;}
        var fork_radius=min(radius*(0.46-0.26*v),cap(radius,fork_t,p.tip_radius));
        if w.gum_crown!=0u {
            fork_radius=gum_radius(radius,fork_t,1u,0.0)*select(0.42,0.66,f+1u==forks)/1.28;
        }
        var fork_arch=0.23;
        if w.willow==0u {fork_arch=-0.047+signed(state)*0.13;}
        let fork_id = next;
        next++;
        limb(fork_id, state, Limb(
            main_id, fork_t, axis_at(main_id, fork_t), fork_delta,
            fork_radius, 6u, 7u, 2u, fork_arch, 0.0,
        ));

        if w.babul+w.jujube!=0u {
            // Paired pale stipules on Babul and solitary woody spines
            // on Hingot and Ber Tree at three nodes along each fork.
            let len=h*select(select(0.006,0.013,w.hingot!=0u),0.009,w.babul!=0u);
            for(var node=0u;node<3u;node++){
                let at=0.33+0.24*f32(node);
                for(var side=select(1,-1,w.babul!=0u);side<=1;side+=2){
                    var spine=radial(phi+f32(side)*(1.15+0.16*signed(state)));
                    spine.y=0.3+0.5*signed(state);
                    limb(next,state,Limb(fork_id,at,axis_at(fork_id,at),spine*len,len*0.052,2u,4u,3u,0.0,0.0));
                    next++;
                }
            }
        }
        let cluster = axis_at(fork_id, 0.59);
        let light = 0.68 + 0.39 * rng(state) + 0.27 * u;
        if w.organ==4u || w.organ==5u {mark_spray(fork_id,cluster,light+0.18,1.0);}
        let seed = p.seed + 104729u * (i + 1u) + 4441u * (f + 1u);
        // Round the bud count up or down at random. Adding the draw to the
        // fraction alone keeps f32 rounding from exceeding the axis block.
        var extra_state = seed ^ 0x52ca2bu;
        let buds = f32(p.shoots) * p.buds;
        let round_up = fract(buds) + rng(&extra_state) >= 1.0;
        // Never let a rounded f32 bud fraction spill into the next main limb.
        let extra = min(p.extra, u32(buds) + select(0u, 1u, round_up));
        for (var m = 0u; m < p.shoots + extra; m++) {
            // Additional buds never advance the two original streams.
            let added = m >= p.shoots;
            let saved = *state;
            var slot = m;
            var bud = 0u;
            if added {
                slot = ((m - p.shoots) * select(5u,2u,p.shoots==5u) + seed % p.shoots) % p.shoots;
                bud = seed + 199u * (m + 1u);
                *state = bud;
            }
            var t = (f32(slot) + select(0.88, 0.39, added) + signed(state) * 0.115)
                / f32(p.shoots);
            if w.gum_crown!=0u {t=0.43+0.56*t;}
            if native_fir && w.pine!=0u {
                t=select(0.38*t+0.62*(f32(slot/2u)+select(0.76,0.34,added))/ceil(f32(p.shoots)*0.5),1.0,m+1u==p.shoots);
            }
            var turn = 0.0;
            if !native_fir {
                turn = 1.2 + signed(state) * 0.95;
            } else if m + 1u == p.shoots {
                turn = signed(state) * 0.12;
            } else {
                turn = 0.62 + 0.46 * (1.0 - t) + signed(state) * 0.25;
            }
            let shoot_angle=phi+flip(m)*turn;
            let delta=shoot_step(u,v,t,shoot_angle,lateral,extension,axis_at(fork_id,t).y,state);
            let conifer = p.conifer != 0u;
            let want = select(0.0011 * (h / 10.0), 0.009 * min(h / 13.0, 1.0), conifer);
            var shoot_radius = min(
                max(want, radius * 0.061),
                cap(fork_radius, t, p.tip_radius),
            );
            if w.gum_crown!=0u {
                let len=length(delta.xz)/select(1.0,0.56,p.narrow!=0u);
                shoot_radius=min(0.002+0.005*len,gum_radius(fork_radius,t,2u,0.0)*select(0.36,0.24,added));
            }
            limb(next, state, Limb(
                fork_id, t, axis_at(fork_id, t), delta,
                shoot_radius, select(3u,8u,w.willow+w.silver>0u), 3u, 3u,
                select(select(select(0.16,-0.055,native_fir),0.21,w.silver!=0u),0.024,w.willow!=0u), select(0.0, 0.49, conifer),
            ));
            mark_spray(next, cluster, light, w.spray);
            axes[next].bud_seed = bud;
            next++;
            if added {
                *state = saved;
            }
        }
    }
    return next;
}
