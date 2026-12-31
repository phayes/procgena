import package::flora_boughs::limb_crooked;
// Woody growth: the trunk, its roots and the crown of main limbs.
//
// `trunk` must finish before any `crown` invocation starts. Each `crown`
// invocation then builds one main limb with everything that grows from it.
//
// The reference grows the whole tree from one random stream. Mulberry32 adds a
// constant to its state on every draw, so an invocation jumps straight to its
// place in that stream by counting the draws made before it.
import package::flora_common::{p, axes, rng, signed, UP, PI, RISING, radial, unit};
import package::flora_limb::{DRAW,Limb,limb,axis_at,mark_spray,size_spray,clear_spray};
import package::flora_shell::{crown_shell,shell_point,trim_to_shell,point_scale};
import package::flora_basal::{trunk,leader,leader_count,leads_stem};
import package::flora_scaffold::{Bough,scaffold,gum_radius};
import package::flora_architecture::{branch_reach,branch_rise,branch_arch,fork_lift,shoot_step};
import package::flora_special::{special,pruned,fracture};
import package::flora_drawn_crowns::drawn_limb;
import package::flora_tree_ferns::{first_part,part_count,part_draws,FROND_DRAWS};
import package::flora_shrub::{shrub_main,shrub_draws,cane_main};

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
    if p.s.drawn != 0u {
        let start = p.s.first + i * p.stride;
        clear_axes(drawn_limb(start, i, state), start + p.stride);
        return;
    }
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
    if p.s.fern.grows!=0u && i<leader_count() {
        // A damaged plant may lose the frond that these grow with.
        clear_axes(first_part(i),first_part(i+1u));
    }
    if p.s.cane!=0u {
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
    clear_axes(next, first + p.stride);
}

// Marks the axes from `next` up to but not including `end` as unused.
fn clear_axes(next: u32, end: u32) {
    for (var id = next; id < end; id++) {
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
    if p.bush!=0u {return shrub_draws();}
    if w.palm!=0u {
        if w.fern.grows!=0u {return vec2u(2u+FROND_DRAWS,0u);}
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
    if w.joshua+w.tuft!=0u {return vec2u(32u,0u);}
    let tier=u32(w.whorls==0u && (w.tiers>0u || w.layered!=0u || w.kapok!=0u));
    let arch=u32(w.arms!=0u || w.envelope!=0u || (p.fir==0u && w.redwood==0u && w.silver==0u && w.ginkgo==0u && w.stone==0u && w.kapok==0u && w.larch==0u && w.patula==0u && w.chain==0u && w.willow==0u && w.umbrella==0u));
    let rise=u32(w.oak+w.silver+w.birch+w.aspen+w.ginkgo+w.larch+w.dawn+w.giant+w.redwood+w.bald+w.umbrella+w.olive+w.baobab+w.grandidier+w.swiss+w.patula+w.ghaf+w.banyan+w.poinciana+w.kapok+w.jack+w.bristle+w.yellowwood+w.palo+w.pohutukawa+w.silk+w.kauri+w.high_crown+w.guanacaste+w.mangrove+w.redbud+w.chain+w.babul+w.jujube+w.andean_oak+w.quadrijuga+w.fig+w.cork+w.floss+w.sea_grape+w.argan+w.apple+w.rhodo+w.black_pine+w.white_pine+w.deodar>0u)+2u*w.orange;
    let fork_draws=25u+w.oak+w.yew+w.silk+w.grandidier+w.kauri+w.high_crown+w.guanacaste+w.stone+w.kapok+w.poinciana+w.banyan+w.umbrella
        +u32(w.arms!=0u)+u32(w.plates>0.0)+9u*(6u*w.babul+3u*w.jujube);
    let shoot_draws=14u+w.patula+w.larch+w.silver+w.dawn+w.jujube+w.willow+w.gum_crown+u32(w.plates>0.0)+15u*(w.silver+w.willow);
    return vec2u(41u+tier+arch+rise-u32(w.arms!=0u),fork_draws+shoot_draws*p.shoots);
}

// The stream of a fig's prop roots, which keeps them apart from its limbs.
var<private> props:u32;

// Draws from `props` for the roots under one limb: its age, the roots fused with the first
// one, and three rootlets.
fn prop_draws(age:f32)->u32 {
    return 1u+34u*fused_roots(age)+60u;
}

// How many younger roots have fused with a prop root. `age` is from 0 to 1.
fn fused_roots(age:f32)->u32 {
    return select(2u,3u,age>0.5);
}

fn branch_state(i:u32,start:u32,offset:f32)->u32 {
    let w=p.s;
    props=p.seed+6131u;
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
    if !damage && !shortened && w.bristle+w.banyan+w.arms+w.joshua+w.tuft+w.andean+w.crown_stems+w.fern.grows==0u {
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
        if w.tuft!=0u && k<leader_count() {continue;}
        state+=DRAW*(draws.x-2u+tip_draws(k));
        if w.joshua+w.tuft!=0u {
            let count=1u+u32(rng(&state)*f32(p.forks)*0.72);
            state+=DRAW*21u*count;
            continue;
        }
        if is_dead_limb(k,u) {
            state+=DRAW*23u;
            continue;
        }
        if w.banyan!=0u && u<0.67 {
            state+=DRAW*139u;
            var peek=props;
            props+=DRAW*prop_draws(rng(&peek));
        }
        var forks=p.forks;
        if w.gum_crown!=0u {forks=gum_forks(&state);}
        state+=DRAW*draws.y*forks;
    }
    return state;
}

// Whether limb `i` of a bristlecone pine is dead, `u` of the way up the crown. The first limb of
// each stem stays alive if there are several.
fn is_dead_limb(i:u32,u:f32)->bool {
    return p.s.bristle!=0u && !leads_stem(i) && (i%4u==0u || (i%3u==0u && u>0.64));
}

// Draws that limb `i` takes for its heading along an outer stem, for the leafy twigs around
// the tip of the stem that it ends, and for the parts around a tree fern's stem.
fn tip_draws(i:u32)->u32 {
    let w=p.s;
    if w.fern.grows!=0u {return part_draws(i);}
    if w.andean+w.crown_stems==0u {return 0u;}
    let n=leader_count();
    let side=u32(w.crown_stems!=0u && i%n!=0u);
    return side+13u*tip_twigs(i);
}

// Number of leafy twigs that limb `i` adds around the tip of its stem.
fn tip_twigs(i:u32)->u32 {
    let n=leader_count();
    if i+n<p.branches {return 0u;}
    if p.s.andean!=0u {return 9u;}
    return select(0u,5u,p.s.crown_stems!=0u && i%n==0u);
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
            // Climb to the far side each time, so that the boughs do not wind around a
            // narrow crown like a staircase.
            let place = (k % 2u) * ((count + 1u) / 2u) + k / 2u;
            return vec2f(t, phase + f32(place) * 2.0 * PI / f32(count));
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

// Grows the aerial roots of a banyan's main limb and returns the first free axis after
// them. One has reached the ground and thickened into a prop. The others still hang.
fn prop_roots(first:u32,main_id:u32,state:ptr<function,u32>)->u32 {
    let h=p.height;
    var own=props;
    var next=first;
    let anchor=0.44+0.43*rng(state);
    for(var k=0u;k<4u;k++){
        var t=anchor;
        if k>0u {t=0.42+0.57*rng(state);}
        let top=axis_at(main_id,t);
        var drop=top.y;
        if k>0u {drop*=0.23+rng(state)*0.68;}
        let dx=signed(state);
        let foot=top+vec3f(dx*h*0.012,-drop,h*signed(state)*0.012);
        if k>0u {
            limb(next,state,Limb(main_id,t,top,foot-top,p.radius*0.035,10u,6u,1u,0.0,0.0));
            next++;
            continue;
        }

        // Props thicken with age, and later roots fuse with the first one.
        let age=rng(&own);
        let girth=p.radius*(0.12+0.24*age*age);
        limb(next,state,Limb(0u,0.0,foot,top-foot,girth,10u,10u,1u,0.0,0.55));
        axes[next].landing=RISING;
        next++;
        for(var q=0u;q<fused_roots(age);q++){
            let way=radial(6.3*rng(&own));
            let side=foot+way*(girth*(1.0+0.7*rng(&own)));
            let size=girth*(0.42+0.3*rng(&own));
            limb(next,&own,Limb(0u,0.0,side,top-side,size,10u,7u,1u,0.0,0.5));
            axes[next].landing=RISING;
            next++;
        }

        // Thin rootlets run out from the foot and slip under the soil.
        for(var q=0u;q<3u;q++){
            let way=radial(2.1*f32(q)+1.5*rng(&own));
            var start=foot+way*(0.6*girth);
            start.y=girth*(0.25+0.35*rng(&own));
            let step=way*(girth*(1.5+1.9*rng(&own)))-UP*(1.1*start.y);
            let size=girth*(0.13+0.1*rng(&own));
            limb(next,&own,Limb(0u,0.0,start,step,size,5u,6u,2u,-0.12,0.3));
            next++;
        }
    }
    return next;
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
    var heading=a;
    let count=leader_count();
    let highest=i+count>=p.branches;

    // Each stem of a tree that branches from the ground ends in a limb of its own. The outer
    // stems clothe the side they lean to, and the first one fills the top.
    let many=w.crown_stems!=0u;
    let slot=i%count;
    let order=i/count;
    let outer=many && slot!=0u;
    let ends=many && highest;
    // Place of a side limb on its own stem, staggered between the stems.
    let stagger=fract(f32(slot)*0.618034+f32(order)*0.38);
    let rung=(f32(order)+stagger)/f32(max(1u,(p.branches-1u)/count));
    if outer {
        heading=axes[parent].flower_angle+select(1.0,-1.0,order%2u==1u)*select(0.7,0.25,ends)+0.35*signed(state);
    }

    var main_t=p.start+(0.986-p.start)*select(tier,0.33+0.67*tier,w.bottle!=0u);
    if w.grandidier!=0u {main_t=0.74+0.21*p.start+u*(0.25-0.21*p.start);}
    if many {
        let low=max(p.start,0.1);
        main_t=low+(0.88-low)*rung;
    }
    if ends || (highest && w.andean!=0u) {main_t=0.985;}
    var main_origin=axis_at(parent,main_t);
    let taper=point_scale(main_origin.y);
    let room=axis_at(0u,1.0).y-main_origin.y;
    let envelope=branch_reach(u,tier,heading);
    var reach=bough.reach;
    if w.arms==0u {reach=h*p.spread*envelope*(0.87+(0.11+0.28*p.irregularity)*signed(state));}
    if w.spired!=0u {reach=min(reach,0.006*h+0.5*room);}
    var rise=branch_rise(main_origin.y,u,tier,heading,reach,state);
    rise*=1.0-0.52*w.dome*pow(1.0-u,1.4);
    if w.spired!=0u {
        // Stay below the leader, twigs included, or the top splits into many equal tips.
        let youngest=min(rise,1.3*room)+(1.0-taper)*reach*select(0.7,0.2,w.deodar!=0u);
        rise=min(youngest,max(rise*taper,0.8*room));
    }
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
    let shell=crown_shell();
    let round=w.dome>0.0;
    if round {
        var place=u;
        if outer {place=select(0.1+0.62*rung,0.5+0.34*stagger,ends);}
        else if many {place=select(0.5+0.38*rung,0.9,ends);}
        let goal=shell_point(shell,heading,place,reach/(h*p.spread*envelope));
        main_delta=mix(main_delta,goal-main_origin,w.dome);
    }
    if w.quadrijuga!=0u && highest {
        // This limb carries its stem on, so it must not turn back over the crown.
        let last=axes[parent].segments;
        let ahead=unit(axes[parent].points[last].xyz-axes[parent].points[last-3u].xyz);
        main_delta+=ahead*max(0.0,0.75*length(main_delta)-dot(main_delta,ahead));
    }
    if round {main_delta=trim_to_shell(shell,main_origin+main_delta,1.0)-main_origin;}
    let main_arch=branch_arch(u,state);
    let main_limb=Limb(parent,main_t,main_origin,main_delta,radius,12u,select(16u,24u,p.close!=0u),1u,main_arch,0.0);
    if w.crook>0.0 {limb_crooked(main_id,state,main_limb);}
    else {limb(main_id,state,main_limb);}
    var next=main_id+1u;
    if is_dead_limb(i,u) {
        let prong=radial(a-0.6)*h*0.089+UP*h*(0.12+0.08*signed(state));
        limb(next,state,Limb(main_id,0.68,axis_at(main_id,0.68),prong,min(radius*0.38,cap(radius,0.68,p.tip_radius)),7u,6u,2u,-0.07,0.0));
        return next+1u;
    }
    // Leafy twigs clothe the tip of the stem, which would end as a bare spike.
    let twigs=tip_twigs(i);
    for(var k=9u-twigs;k<9u;k++){
        let around=radial(f32(k)*2.4+0.5*signed(state));
        let twig=around*(h*(0.045+0.02*rng(state)))+UP*(h*(0.02+0.022*rng(state)));
        let t=0.8+0.022*f32(k);
        limb(next,state,Limb(parent,t,axis_at(parent,t),twig,radius*0.11,3u,4u,3u,0.0,0.0));
        mark_spray(next,main_origin,1.0,1.3);
        next++;
    }
    if w.organ==4u {mark_spray(main_id,main_origin,1.19,1.0);}
    if w.banyan!=0u && u<0.67 {next=prop_roots(next,main_id,state);}
    var forks=p.forks;
    if w.gum_crown!=0u {forks=gum_forks(state);}
    var fork_start=0.17;
    if w.andean+w.kauri+w.high_crown+w.guanacaste+w.jack+w.stone+w.kapok+w.grandidier+w.silk+w.fever>0u {fork_start=0.61;}
    else if w.umbrella+w.willow+w.baobab+w.poinciana+w.black_pine>0u {fork_start=0.5;}
    else if w.oak+w.gum+w.olive+w.banyan>0u {fork_start=0.35;}
    if w.fork_start>=0.0 {fork_start=w.fork_start;}
    if w.cherry!=0u {fork_start=0.66;}
    if w.sassafras!=0u {fork_start=0.57;}
    if w.arms!=0u {fork_start=select(0.43,0.19,w.fill!=0u);}
    if w.gum_crown!=0u {fork_start=select(select(0.36,0.3,w.fill!=0u),0.04,bough.last);}
    // The limb that ends a leaning stem is leafy from its base.
    if w.andean!=0u && highest {fork_start=0.08;}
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
        extension *= taper * (0.98 + 0.28 * signed(state));
        // The last fork of a short limb must not shoot far past its neighbours.
        if w.spired!=0u && fir && f+1u==forks {extension=min(extension,0.5*span);}
        let fork_width = select(select(select(0.87,0.66,w.yew!=0u),0.42,p.narrow!=0u),1.0,fir);
        let fork_origin=axis_at(main_id,fork_t);
        var fork_delta=radial(phi)*extension*fork_width;
        fork_delta.y=fork_lift(u,v,heading,f,forks,extension,fork_origin.y,edge,ends && !outer,state);
        if w.mountain!=0u {fork_delta.x+=extension*0.32;}
        if swept {fork_delta.x+=extension*0.64;}
        if w.spired!=0u && fork_delta.y>0.0 {fork_delta.y*=0.25+0.75*taper;}
        if round {
            // A steep fork would outgrow its shoots and lift a lone tuft over the crown.
            fork_delta*=min(1.0,1.25*extension/max(length(fork_delta),1e-6));
            let limit=select(0.95,0.84,w.sea_grape!=0u || many);
            fork_delta=trim_to_shell(shell,fork_origin+fork_delta,limit)-fork_origin;
            // A rosette on a sagging twig would hang below the crown on its own.
            if w.parasol!=0u {fork_delta.y=max(fork_delta.y,0.15*extension);}
        }
        var fork_radius=min(radius*(0.46-0.26*v),cap(radius,fork_t,p.tip_radius));
        if w.gum_crown!=0u {
            fork_radius=gum_radius(radius,fork_t,1u,0.0)*select(0.42,0.66,f+1u==forks)/1.28;
        }
        var fork_arch=0.23;
        if w.willow==0u {fork_arch=-0.047+signed(state)*0.13;}
        let fork_id = next;
        next++;
        let fork_limb = Limb(
            main_id, fork_t, fork_origin, fork_delta,
            fork_radius, 6u, 7u, 2u, fork_arch, 0.0,
        );
        if w.crook > 0.0 {limb_crooked(fork_id, state, fork_limb);}
        else {limb(fork_id, state, fork_limb);}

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
        if w.spired!=0u && fir && f+2u>=forks && extension>1.1*f32(p.shoots)*p.shoot_length {
            // Shoots stand far apart on the long outer forks of a tall conifer. Clothe the
            // wood between them, or the last sprays float beside the crown.
            mark_spray(fork_id,cluster,light,0.9);
            size_spray(fork_id,0.9*taper,0.04);
            axes[fork_id].bud_seed=p.seed+72911u*(i+1u)+577u*f-893u;
        }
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
            let shoot_origin=axis_at(fork_id,t);
            var delta=shoot_step(u,v,t,shoot_angle,lateral,extension,shoot_origin.y,taper,state);
            // Taken before the shell trims the shoot, as its thickness follows its full length.
            let full=length(delta.xz);
            if round && w.willow==0u {
                let limit=select(1.0,0.88,w.sea_grape!=0u || many);
                delta=trim_to_shell(shell,shoot_origin+delta,limit)-shoot_origin;
            }
            if round && w.parasol!=0u {delta.y=max(delta.y,0.0);}
            let conifer = p.conifer != 0u;
            let want = select(0.0011 * (h / 10.0), 0.009 * min(h / 13.0, 1.0), conifer);
            var shoot_radius = min(
                max(want, radius * 0.061),
                cap(fork_radius, t, p.tip_radius),
            );
            if w.gum_crown!=0u {
                let len=full/select(1.0,0.56,p.narrow!=0u);
                shoot_radius=min(0.002+0.005*min(1.0,len),gum_radius(fork_radius,t,2u,0.0)*select(0.36,0.24,added));
            }
            let shoot = Limb(
                fork_id, t, shoot_origin, delta,
                shoot_radius, select(3u,8u,w.willow+w.silver>0u), 3u, 3u,
                select(select(select(0.16,-0.055,native_fir),0.21,w.silver!=0u),0.024,w.willow!=0u), select(0.0, 0.49, conifer),
            );
            if w.crook > 0.0 {limb_crooked(next, state, shoot);}
            else {limb(next, state, shoot);}
            // Only the last two shoots of a fork carry a parasol of large leaves.
            if w.parasol==0u || m+2u>=p.shoots {
                mark_spray(next, cluster, light, w.spray*(0.4+0.6*taper));
                size_spray(next,taper,0.0);
            }
            axes[next].bud_seed = bud;
            next++;
            if added {
                *state = saved;
            }
        }
    }
    return next;
}
