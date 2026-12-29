import package::flora_continuation::shoot_count;
import package::flora_drawn_crowns::headed;
import package::flora_common::{p,axes,next_word,rng};
import package::flora_form::{FLOWERS_ALONG,FLOWERS_INSIDE,WHOLE_HEADS};
import package::flora_limb::axis_at;
import package::flora_trim::{is_added,is_pruned,is_regrown,near_cut};

fn group_size() -> u32 {
    if p.arrangement==0u && p.s.opposite!=0u && p.s.gum_leaf!=0u {return 2u;}
    if p.arrangement==0u && p.s.ginkgo!=0u {return 4u;}
    if p.arrangement == 2u { return 2u; }
    if p.arrangement == 3u { return max(1u, p.whorl_size); }
    return 1u;
}

// How far leaves of a flat spray tilt up or down and roll, at most.
const FLAT_TILT:f32=0.22;
const FLAT_ROLL:f32=0.35;

// Where each leaf of a flat spray grows, as a share of the gap between two leaves.
const FLAT_RANK:f32=0.75;

// Lengths of the shortest and longest branch with a flat spray, in leaf lengths.
const FLAT_BRANCHES:vec2f=vec2f(1.5,2.3);

// Angle of leaf `i` of `count` in a flat spray, from the direction of its branch. Leaves
// grow left and right in turn, and the last one points ahead.
fn flat_angle(i:u32,count:u32)->f32 {
    if i+1u==count {return 0.0;}
    return select(-1.25,1.25,i%2u==0u);
}

// Usual thickness of a shrub's canes, as a share of the recipe's radius.
fn cane_share()->f32 {
    return select(select(0.3,0.55,p.s.flower==19u),0.72,p.s.gugal!=0u);
}

// Radius in metres of a leafy shoot at its base, on a shrub's cane of radius `cane`.
fn shoot_radius(cane:f32)->f32 {
    if p.s.wand!=0u {return max(0.42*cane,0.0006);}
    return max(cane*select(0.14,0.19,p.s.gugal!=0u),0.0004)*p.s.twigs;
}

// Whether axis `id` is a shrub's fork, a leafy shoot on one, or a low side shoot at the foot
// of a cane.
const FORK:u32=0u;
const SHOOT:u32=1u;
const SKIRT:u32=2u;
fn shrub_part(id:u32)->u32 {
    if axes[id].bells!=0u {return SHOOT;}
    return select(FORK,SKIRT,axes[id].leaf_start>0.0);
}

// How many times their usual leaves twigs have at the clipped surface of a pruned plant.
const CROWDED:f32=1.55;

// A single off-by-one shifts every subsequent spray. Split the operands
// before rounding the original JavaScript half-integer threshold.
fn spray_count(id:u32,multiple:f32,word:u32) -> u32 {
    var density=vec2f(p.density_hi,p.density_lo)*multiple;
    // Twigs that broke out after a cut set their own number of leaves.
    if p.bush!=0u && !is_added(id) {
        let part=shrub_part(id);
        let k=p.s.flower;
        if part==FORK {density=vec2f(p.fork_hi,p.fork_lo);}
        else if part==SHOOT && k!=8u && k!=19u && k!=20u && k!=21u && k!=22u && p.s.gugal==0u {
            density=vec2f(p.shrub_hi,p.shrub_lo);
        }
    }
    // Twigs grow denser behind a clipped surface, except for the buds that break there.
    let bud=is_added(id) && !is_regrown(id);
    if is_pruned() && !bud && near_cut(axis_at(id,1.0)) {density*=CROWDED;}
    let hi=bitcast<f32>(bitcast<u32>(density.x)&0xfffff000u);
    let lo=(density.x-hi)+density.y;
    let jitter=0.75+f32(word>>22u)/2048.0;
    let tail=f32(word&0x3fffffu)/8589934592.0;
    let product=hi*jitter;
    let whole=floor(product);
    let fraction=(product-whole-0.5)+(lo*jitter+density.x*tail);
    return u32(whole)+u32(fraction>=0.0);
}

// Whether measured flowers open on shoot `id`, the `m`th on its fork. `roll` is a random number
// from 0 to 1. Those at the end of a shoot need one of the last three, and most open where
// light reaches the outside of the crown. ProcThreeTree 2.31.0 src/plants/shrub-blooms.js,
// `shrubBloom`.
fn measured_opens(id:u32,m:u32,roll:f32)->bool {
    let w=p.s;
    if (w.flower_flags&FLOWERS_ALONG)==0u && m<2u && w.flower!=20u {return false;}
    let tip=axis_at(id,1.0);
    let exposed=length(tip/vec3f(p.spread*1.15,1.0,p.spread*1.15))/p.height;
    let reach=select(saturate(3.0*(exposed-0.4)),1.0,(w.flower_flags&FLOWERS_INSIDE)!=0u);
    return roll<w.flower_odds*reach*(p.density/1.15)*select(1.0,0.46,p.sparse!=0u);
}

// Native flowers have independent runs at the end of their parent spray.
// Count the actual branches in the run before assigning a stable leaf id.
fn shrub_cluster(id:u32,state:ptr<function,u32>)->u32 {
    let w=p.s;
    if w.shrub_flowers==0u || axes[id].bells==0u {return 0u;}
    let k=w.flower;
    let m=axes[id].bells-1u;
    if w.flower_odds>0.0 {return select(0u,w.shrub_flowers,measured_opens(id,m,rng(state)));}
    let outer=k<=3u || (k>=15u && k<=18u) || k==23u;
    if (outer && m<3u) || (k==14u && m<2u) {return 0u;}
    let sparse=select(1.0,select(0.48,0.45,k==3u),p.sparse!=0u);
    var odds=0.26;
    switch k {
        case 1u,2u:{odds=0.48;}
        case 3u:{odds=0.81;}
        case 4u:{odds=0.18;}
        case 5u:{odds=0.88;}
        case 7u:{odds=0.085;}
        case 10u:{odds=0.1;}
        case 11u:{odds=0.87;}
        case 13u:{odds=0.78;}
        case 14u:{odds=0.55;}
        case 18u:{odds=0.32;}
        case 19u:{odds=0.137;}
        case 20u:{odds=0.48;}
        default:{}
    }
    if k>=4u && k!=14u && (k<18u || k>20u) {odds*=(0.34+axes[id].t)*w.frequency;}
    let opens=rng(state)<odds*p.density*sparse;
    // Whole wands flower or not, which their growth has already decided.
    return select(0u,w.shrub_flowers,opens || w.wand!=0u);
}

const DRAW=0x6d2b79f5u;
fn prepare_leaves() {
    var stream=p.seed+893u;
    var total=0u;
    var ordinal=0u;
    let w=p.s;
    let bloom=w.organ==1u && p.bush==0u && w.axillary==0u && w.cane==0u && w.bloom_scale==1.0;
    let words=select(6u,8u,group_size()==1u)+u32(bloom || w.organ==2u || w.organ==3u)+w.gum_leaf;
    for(var i=0u;i<p.axis_count;i++){
        axes[i].ordinal=ordinal;
        if axes[i].segments>0u {ordinal++;}
        if p.grounded!=0u && p.surface_roots>0.0 && i<=9u && i%2u==1u {ordinal++;}
        var id=i;
        if p.bush!=0u && w.cane==0u {
            // The fork is dressed immediately after its first shoot.
            if axes[i].spray>0.0 && i+1u<p.axis_count && axes[i+1u].parent==i {id=i+1u;}
            else if axes[i].level>=2u && axes[i].parent+1u==i && axes[i-1u].spray>0.0 {id=i-1u;}
        }
        let multiplier=axes[id].spray;
        if multiplier<=0.0 {continue;}
        let level=axes[id].level;
        if w.continuation!=0u {
            axes[id].leaf_base=total;
            let n=select(0u,shoot_count(),p.density>0.0);
            axes[id].leaf_count=n;
            total+=n;
            continue;
        }
        let bud=axes[id].bud_seed;
        var state=select(stream,bud+893u,bud!=0u && id!=0u);
        axes[id].leaf_base=total;
        axes[id].leaf_seed=state;
        var count=0u;
        var extras=0u;
        let special=w.habit!=5u;
        if w.palm!=0u {
            count=select(2u*w.pairs,1u,w.fan+w.traveller>0u);
            if w.fern.dead>0u && axes[id].bells!=0u {count=2u*w.fern.dead_pairs;}
            state+=DRAW*select(count*6u,select(5u,3u,w.pleated!=0u),w.fan+w.traveller>0u);
        } else if headed() {
            count=w.rosette;
            state+=DRAW*(1u+9u*count);
        } else if w.trumpet!=0u {
            count=u32(floor(f32(select(6u,w.parasol,w.parasol!=0u))*p.density*p.spacing+0.5));
            state+=DRAW*(1u+5u*count);
        } else if special && (w.monkey!=0u || (w.parana!=0u && p.conifer==0u)) {
            count=u32(floor(p.density*p.spacing*f32(axes[id].segments)*select(6.0,8.0,w.monkey!=0u)+0.5));
            state+=DRAW*count*6u;
        } else if special && w.joshua+w.quiver+w.dragon+w.tuft!=0u {
            count=w.rosette;
            state+=DRAW*(count*(4u+w.dragon)+w.dragon);
        } else if w.cane!=0u {
            if p.density>0.0 {
                let n=select(select(13.0,12.0,w.sumac!=0u),5.0,w.elder+w.service!=0u);
                count=select((1u+w.elder)*max(2u,u32(floor(p.density*n+0.5))),0u,w.bare!=0u);
                let planes=select(2u,1u,p.close!=0u);
                state+=DRAW*(6u*count+count/(1u+w.elder));
                let chance=select(select(select(select(0.71,0.77,w.sumac!=0u),0.62,w.choke!=0u),-0.08,w.elder!=0u),0.97,p.close!=0u && w.choke+w.ninebark!=0u);
                if p.organ_native!=0u && (w.bare!=0u || rng(&state)*2.0-1.0<chance) {extras=planes*select(1u,8u,w.bare!=0u);}
                state+=DRAW*(extras*3u+(1u+w.bare)*(extras/planes));
                if w.organ==11u && extras>0u {
                    // `flora_blooms.wesl` places these flowers, with random numbers of their own.
                    state-=DRAW*extras*3u;
                    extras=0u;
                }
            }
        } else {
            let clustered=(w.organ==4u || w.organ==5u) && special && p.bush==0u;
            if !clustered || level==3u {
                // Only some of Gugal's shoots carry leaves.
                let leafy=w.gugal==0u || rng(&state)<select(0.64,0.26,p.sparse!=0u);
                if leafy {
                    count=spray_count(id,multiplier,next_word(&state));
                    axes[id].leaf_seed=state;
                    state+=DRAW*(2u+words*count);
                }
            }
            if p.bush!=0u {
                extras=shrub_cluster(id,&state);
                state+=DRAW*extras*select(6u,3u,w.flower==1u);
            } else if clustered && (w.organ==4u || level<3u || (id-axes[id].parent)%2u==1u) {
                let n=select(6u,17u,w.organ==5u);
                let each=select(f32(axes[id].segments+1u)*1.43,2.0,w.organ==5u);
                extras=n*u32(floor(p.density*each+0.5));
                state+=DRAW*(extras*select(6u,5u,w.organ==5u)+(extras/n)*3u);
            } else if special && w.tree_flowers>0u && level==3u && w.organ!=10u && !clustered {
                let odds=select(select(select(0.19,0.26,w.organ==7u)*p.density,select(select(0.95,0.72,w.silk!=0u),0.6,w.banksia!=0u),w.organ==8u),w.organ_density,w.axillary!=0u);
                if rng(&state)<odds {extras=w.tree_flowers;}
                state+=DRAW*extras*5u;
            }
        }
        // Twigs that broke out after a cut are too young to flower.
        if is_added(id) {extras=0u;}
        // Whole heads need to know which shoots of a fork may carry them.
        if w.palm==0u && (w.flower_flags&WHOLE_HEADS)==0u {axes[id].bells=extras;}
        axes[id].leaf_count=count;
        total+=count+extras;
        if bud==0u || id==0u {stream=state;}
    }
}
