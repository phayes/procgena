// Places the sedges, rushes and grasses of wet places. After ProcThreeTree 2.31.0,
// plants/countries/cz-wetlands.js. See flora/LICENSE-TreeGen.
//
// This draws random numbers in the order of the original.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around};
import package::flora_plants_plan::{limb, attach, straight as rod, TAU, TURN, STEM, BLADE, FLOWER, FLOWER_STALK};
import package::flora_plan_brush::{begin_layout, end_layout, radial, shift, power, bead, blade_with, Whim, count_at,
    drift, fade, buds, leaf_colour, petal_colour};
import package::flora_plan_grass::{head_count, strip3};
import package::flora_plan_values::wetland as n;

// Forms, in the order of plan-cz-wetlands.mjs.
const BOHEMIAN=0u;
const SLENDER=1u;
const TUSSOCK=2u;
const COTTON=3u;
const CLUB=4u;
const WOOD=5u;
const RUSH=6u;
const REED=7u;
const BENT=8u;
const MARSH=9u;
fn is(form:u32) -> bool {return count_at(n::FORM)==form;}

var<private> leaf_count:u32;
var<private> leaf:vec3f;
var<private> stalk:vec3f;
var<private> tips:vec3f;
var<private> straw:vec3f;
var<private> husk:vec3f;
var<private> pale:vec3f;
var<private> wind:f32;
var<private> phase:f32;

fn ribbon(base:vec3f,a:f32,reach:f32,rise:f32,arch:f32,half:f32,colour:vec3f) {
    var dir=radial(a)*reach;
    dir.x+=wind*rise;
    let long=length(dir);
    dir=unit(dir);
    let twist=(rand()-0.5)*select(1.54,0.28,is(WOOD));
    blade_with(base,UP,dir,long,half,rise,arch,colour,word(n::LEAF),Whim(a,twist,false,vec3f(0.0)));
    if !is(WOOD) {return;}

    // Hairs along the edges of wood-rush leaves.
    let edge=cross(dir,UP);
    for(var j=1u;j<=8u;j++) {
        let t=f32(j)/11.0;
        let middle=shift(base,dir,long*t,rise*t+arch*4.0*t*(1.0-t));
        let side=select(1.0,-1.0,j%2u==1u)*half*power(sin(PI*t),0.39)*(1.21-0.61*t);
        let start=shift(middle,edge,side*0.86,0.21*half+side*sin(twist*t*t));
        rod(start,shift(start,edge,side,0.013),0.00036,0.00005,pale,3u,BLADE);
    }
}

// The round shoot of a rush, with a brown sheath at its foot.
fn rush_shoot(root:vec3f,end:vec3f,colour:vec3f,fertile:bool) {
    let sheath=0.13+0.21*rand();
    let girth=number(n::SIZE)*vary(0.75);
    let bend=vec3f(root.x-end.x+wind*end.y,0.0,root.z-end.z)*0.23;
    var last=mix(root,end,sheath)+bend*(4.0*sheath*(1.0-sheath));
    rod(root,last,girth*1.37,girth*1.07,husk*(0.53+0.79*sheath),5u,STEM);
    let taper=select(0.94,0.14,fertile);
    for(var k=1u;k<=5u;k++) {
        let t=sheath+f32(k)/5.0*(1.0-sheath);
        let next=mix(root,end,t)+bend*(4.0*t*(1.0-t));
        let low=f32(k-1u)/5.0;
        let high=f32(k)/5.0;
        rod(last,next,girth*(1.0-taper*low*low*low),girth*(1.0-taper*high*high*high),colour,6u,STEM);
        last=next;
    }
}

// The tuft ---------------------------------------------------------------------------------

// The broad fibrous trunk of tussock-sedge, made of old leaf bases. Returns where the leaf on
// top of it starts.
fn trunk(root:vec3f,a:f32,age:f32,odd:bool) -> vec3f {
    let foot=root*(1.15+0.75*rand());
    var top=root*1.45;
    top.y=0.19*(1.0-0.9*age)*(0.8+0.4*rand());
    top.x+=wind*top.y;
    var fibre=mix(husk,straw,0.35*rand());
    fibre*=vary(2.2);
    rod(foot,top,0.0085,0.006,fibre,3u,BLADE);
    if odd {
        let out=radial(a+rand()-0.5);
        let start=shift(top,out,0.012,-0.02);
        let middle=shift(start,out,0.035,-0.35*start.y);
        let reach=0.045+0.03*rand();
        let end=shift(start,out,reach,-start.y*(0.75+0.23*rand()));
        strip3(start,middle,end,0.002,0.0045,0.0008,cross(out,UP),fibre*1.2,BLADE);
    }
    return top;
}

fn grow_leaves() {
    let tussock=is(TUSSOCK);
    let size=number(n::SIZE);
    for(var i=0u;i<leaf_count;i++) {
        limb=i;
        let a=phase+f32(i)*TURN;
        let outer=sqrt((f32(i)+rand())/f32(leaf_count));
        let age=power(outer,2.6);
        var root=radial(a)*(p.spread*outer*number(n::ROOT));
        let reach=p.spread*(0.039+power(outer,1.6)*(0.29+0.46*rand()))*number(n::SHRINK);
        let rise=number(n::RISE)*(0.65+0.41*rand())*(1.0-age*number(n::SINK));
        var colour=leaf*vary(1.23);
        attach(root,shift(root,radial(a),reach,rise));
        if is(RUSH) {
            var tip=shift(root,radial(a),reach,rise);
            tip.x+=wind*rise;
            rush_shoot(root,tip,colour,false);
            continue;
        }

        // Old leaves form a skirt of straw below the living ones.
        if tussock || is(COTTON) {
            if age>0.52+0.16*rand() {
                colour=mix(colour,husk,0.27+age*0.54);
            } else if tussock {
                root=trunk(root,a,age,i%2u==1u);
            }
            if tussock && age>0.52 {
                root*=1.3;
                root.y=0.1+0.07*rand();
            }
        }
        if is(BENT) && i%12u==0u {
            let end=radial(a)*(0.83*p.spread);
            rod(vec3f(0.0),end,0.0024,0.0013,stalk,4u,STEM);
            for(var j=1u;j<=4u;j++) {
                ribbon(end*(f32(j)/4.0),a+f32(j)*TURN,0.071,0.068,0.024,size,colour);
            }
        }

        // Spent leaves lie down over the trunk and trail to the ground.
        let spent=tussock && age>0.46 && i%6u>0u;
        let turned=a+0.94*(rand()-0.5);
        var arch=number(n::ARCH)*outer*vary(1.39);
        if spent {arch*=0.1+0.3*rand();}
        let half=size*vary(0.72);
        var lift=rise;
        if tussock {lift-=root.y;}
        if spent {lift=0.012-root.y;}
        ribbon(root,turned,reach*select(1.0,0.5,spent),lift,arch,half,colour);
    }
}

// Flower heads -----------------------------------------------------------------------------

// A round group of scales that point outwards.
fn globe(base:vec3f,radius:f32,colour:vec3f) {
    let bohemian=is(BOHEMIAN);
    let count=select(60u,94u,bohemian);
    bead(base,UP,radius*0.63,radius*0.69,colour*0.66,7u,4u);
    for(var j=0u;j<count;j++) {
        let y=2.0*(f32(j)+0.5)/f32(count)-1.0;
        let angle=f32(j)*TURN;
        var dir=radial(angle)*sqrt(1.0-y*y);
        dir.y=y;
        let lobes=select(0.96+0.1*cos(angle*3.0)+0.12*y*y,1.0,bohemian);
        let tip=base+dir*(radius*lobes*vary(select(0.35,0.61,bohemian)));
        rod(base+dir*(radius*0.48),tip,radius*select(0.2,0.13,bohemian),radius*select(0.08,0.023,bohemian),
            colour*vary(1.0),3u,FLOWER);
    }
}

// A loose ball of long silky hairs around a small flower head.
fn silk(base:vec3f,long:f32,axis:vec3f) {
    let middle=base+axis*(long*0.38);
    let white=tips*1.5;
    bead(middle,axis,long*0.33,long*0.34,white*0.86,8u,5u);
    for(var j=0u;j<270u;j++) {
        let z=1.0-1.72*(f32(j)+0.5)/270.0;
        let dir=around(axis,f32(j)*TURN)*sqrt(1.0-z*z)+axis*z;
        let reach=long*(0.28+0.27*rand());
        let root=middle+dir*(long*0.15);
        let across=around(dir,6.28*rand());
        strip3(root,root+dir*(reach*0.55),shift(root,dir,reach,-0.1*reach),long*0.016,long*0.017,long*0.002,
            across,white*vary(0.5),FLOWER);
    }
}
// The same head in bud: slim, with a few short green hairs.
fn silk_bud(base:vec3f,long:f32,axis:vec3f) {
    let middle=base+axis*(long*0.38);
    bead(middle,axis,long*0.15,long*0.3,stalk,8u,5u);
    for(var j=0u;j<40u;j++) {
        let z=1.0-1.72*(f32(j)+0.5)/40.0;
        let dir=around(axis,f32(j)*TURN)*sqrt(1.0-z*z)+axis*z;
        let reach=long*0.3;
        let root=middle+dir*(long*0.15);
        let across=around(dir,6.28*rand());
        strip3(root,root+dir*(reach*0.55),shift(root,dir,reach,-0.1*reach),long*0.016,long*0.017,long*0.002,
            across,stalk,FLOWER);
    }
}
// The head of cottongrass, above dark scales.
fn cotton_head(base:vec3f,long:f32,axis:vec3f) {
    if buds() {silk_bud(base,long,axis);} else {silk(base,long,axis);}
    for(var j=0u;j<7u;j++) {
        let dir=around(axis,f32(j)*TURN);
        strip3(base,base+dir*(long*0.13),base+dir*(long*0.17)+axis*(long*0.16),long*0.02,long*0.045,long*0.004,
            around(axis,f32(j)*TURN+1.57),husk,FLOWER);
    }
}

// Rays that fork twice. They carry tight egg-shaped spikelets, or small flowers with six points.
fn spray(base:vec3f,long:f32,a:f32) {
    let club=is(CLUB);
    let rays=select(6u,10u,club);
    for(var j=0u;j<rays;j++) {
        let f=(f32(j)+0.5)/f32(rays);
        let angle=a+TURN*f32(j);
        var reach=long*select(0.59,0.84,club)*f;
        if buds() {reach*=0.37;}
        let fork=shift(base,radial(angle),reach,long*(0.78-0.42*f)*vary(0.66));
        rod(base,fork,0.0017,0.001,stalk,3u,FLOWER_STALK);
        for(var k=0u;k<select(3u,6u,club);k++) {
            let out=long*(0.08+0.19*rand());
            let end=shift(fork,radial(angle+TURN*f32(k)),out,long*(0.044+0.19*rand()));
            rod(fork,end,0.0009,0.0005,stalk,3u,FLOWER_STALK);
            for(var m=0u;m<4u;m++) {
                let axis=unit(UP+radial(f32(m)*TURN+f32(k))*(0.36+f32(m)*0.53));
                let shade=tips*vary(1.0);
                if club {
                    let tip=end+axis*0.004;
                    rod(end,tip,0.0013,0.0025,shade,4u,FLOWER);
                    rod(tip,tip+axis*0.003,0.0025,0.0003,shade,4u,FLOWER);
                    continue;
                }
                let heart=end+axis*0.0051;
                rod(end,heart,0.002,0.0027,select(pale,husk,fade()>0.0),4u,FLOWER);
                for(var q=0u;q<6u;q++) {
                    let point=heart+around(axis,f32(q)*PI/3.0)*select(0.0045,0.001,buds());
                    rod(heart,point+axis*0.003,0.0021,0.00012,shade,3u,FLOWER);
                }
            }
        }
    }
}

fn sedge_spike(base:vec3f,axis:vec3f,long:f32,radius:f32,male:bool) {
    let slender=is(SLENDER);
    var colour=tips;
    if !male {colour=mix(tips,stalk,select(0.12,0.36,slender));}
    rod(base,base+axis*long,radius*0.76,radius*0.57,colour,5u,FLOWER);
    let count=select(12u,39u,slender);
    for(var j=0u;j<count;j++) {
        let node=base+axis*(long*f32(j)/f32(count));
        let edge=node+around(axis,TURN*f32(j))*(radius*vary(0.54));
        let tip=edge+axis*(long*select(0.16,0.063,slender));
        rod(node,tip,radius*0.69,radius*0.13,select(tips,colour,j%4u>0u)*vary(1.0),3u,FLOWER);
        if !buds() && j%4u==0u && (male || !slender) {
            rod(tip,tip+axis*0.0037,0.00056,0.00019,pale,3u,FLOWER);
        }
    }
}

// Spikes along the end of the stem. Those at the tip of slender tufted-sedge are male.
fn sedge_head(base:vec3f,axis:vec3f,long:f32,a:f32) {
    let slender=is(SLENDER);
    let count=select(14u,6u,slender);
    rod(base,base+axis*(long*0.92),0.0022,0.001,stalk,4u,FLOWER_STALK);
    for(var j=0u;j<count;j++) {
        let male=slender && j>=4u;
        let share=f32(j)/f32(count);
        let dir=around(axis,a+f32(j)*TURN);
        let node=base+axis*(long*power(share,0.87));
        let slope=select(0.28,0.13,slender)+rand()*select(0.61,0.23,slender);
        let direction=unit(axis+dir*(slope*(1.0-share)));
        let part=select(0.24-0.12*share,select(0.27,0.163,male),slender);
        let size=long*part*vary(0.52);
        sedge_spike(node,direction,size,select(select(0.0055,0.0051,slender),0.0034,male),male);
        if !slender && j<5u {sedge_spike(node+direction*(size*0.46),axis,size*0.72,0.0041,false);}
        if slender && j<3u {
            ribbon(node,a+f32(j)*TURN,0.12*vary(1.0),0.262/f32(j+1u),0.037,number(n::SIZE)*0.73,leaf);
        }
    }
}

fn panicle(base:vec3f,axis:vec3f,long:f32,a:f32) {
    let reed=is(REED);
    let marsh=is(MARSH);
    let tiers=count_at(n::TIERS);
    let branches=count_at(n::BRANCHES);
    let spikelets=count_at(n::SPIKELETS);
    var rachis=stalk;
    if is(BENT) {rachis=mix(stalk,tips,0.54);}
    rod(base,base+axis*(long*0.95),0.0014,0.00039,rachis,4u,FLOWER_STALK);
    for(var j=0u;j<tiers;j++) {
        let t=f32(j)/f32(tiers);
        let node=base+axis*(t*long);
        for(var k=0u;k<branches;k++) {
            // A branch hangs a little between its foot and its tip. In bud it lies along the stem.
            let angle=a+TURN*f32(j)+f32(k)*TAU/f32(branches)+0.74*rand();
            let reach=long*select(number(n::WIDTH),0.07,buds())*(1.0-0.88*t)*vary(1.0);
            let rise=long*min(1.0-t,select(0.31,0.268,reed)*vary(1.43));
            let end=node+axis*rise+around(axis,angle)*reach;
            let joint=mix(node,end,0.49)+axis*(reach*select(-0.076,-0.21,marsh));
            rod(node,joint,0.00079,0.00051,rachis,3u,FLOWER_STALK);
            rod(joint,end,0.00051,0.00021,rachis,3u,FLOWER_STALK);

            for(var m=0u;m<spikelets;m++) {
                let site=mix(end,joint,f32(m)/f32(spikelets-1u));
                let side=around(axis,angle+f32(m)*TURN);
                let direction=unit(axis+side*select(1.06,0.48,reed));
                let tip=site+direction*(select(0.013,0.0047,reed)*vary(1.0));
                var shade=tips*vary(1.0);
                if marsh {
                    rod(site,tip,0.00041,0.00024,rachis,3u,FLOWER_STALK);
                    for(var r=0u;r<3u;r++) {
                        let start=tip+direction*(f32(r)*0.0018);
                        let point=start+direction*0.0041+side*select(0.0019,-0.0019,r%2u==1u);
                        rod(start,point,0.0016,0.00026,select(shade,pale,r==2u),3u,FLOWER);
                    }
                } else if reed {
                    if m%3u>0u {shade=mix(shade,stalk,0.58);}
                    rod(site,tip,0.0018,0.00031,shade,4u,FLOWER);
                } else {
                    let neck=mix(site,tip,0.48);
                    rod(site,neck,0.00039,0.00021,rachis,3u,FLOWER_STALK);
                    rod(neck,tip,0.0023,0.00027,shade,4u,FLOWER);
                }
            }
        }
    }
}

// Flower stems -----------------------------------------------------------------------------

// The points of the current stem.
var<private> culm:array<vec3f,6>;
fn on_culm(t:f32) -> vec3f {
    let k=u32(floor(5.0*t));
    return mix(culm[k],culm[k+1u],5.0*t-f32(k));
}

// The leaves of a stem, and those right below its flowers.
fn stem_leaves(a:f32,base:vec3f) {
    let nodes=count_at(n::NODES);
    let size=number(n::SIZE);
    for(var j=0u;j<nodes;j++) {
        let f=f32(j)/f32(nodes);
        let node=on_culm(0.094+f*0.819+0.064*rand());
        let scale=(1.0-f*0.47)*vary(0.92);
        let angle=a+f32(j)*select(PI,TAU/3.0,is(CLUB))+0.41*rand();
        let rise=number(n::NODE_RISE)*scale*vary(1.48);
        let arch=number(n::ARCH)*scale*vary(1.0);
        ribbon(node,angle,p.spread*number(n::NODE_REACH)*scale,rise,arch,size,leaf*vary(1.0));
    }
    for(var j=0u;j<count_at(n::BRACTS);j++) {
        let scale=1.0/(1.0+f32(j)*0.72);
        let reach=number(n::BRACT_REACH)*scale*vary(1.0);
        let rise=number(n::BRACT_RISE)*scale*vary(0.72);
        ribbon(base,a+f32(j)*TURN,reach,rise,0.049*vary(1.0),size*0.87,leaf);
    }
}

fn grow_heads() {
    let bohemian=is(BOHEMIAN);
    let count=head_count();
    for(var i=0u;i<count;i++) {
        limb=leaf_count+i;
        let a=phase+TURN*f32(i)+0.37*rand();
        let dir=radial(a);
        let outer=sqrt(f32(i)/f32(count));
        let root=dir*(p.spread*outer*number(n::STEM_ROOT));
        var tall=0.963;
        if i>0u {tall=0.69+rand()*0.286;}
        let long=number(n::PANICLE)*vary(0.68);
        let rise=tall-long-select(0.0,0.19,bohemian);
        let reach=p.spread*outer*number(n::STEM_REACH)*vary(0.97);
        let bend=radial(a+0.5*PI)*((rand()-0.5)*p.spread*0.19);
        for(var k=0u;k<6u;k++) {
            let t=f32(k)/5.0;
            var point=shift(root,dir,reach*t*(0.65+0.35*t),rise*t);
            point.x+=point.y*wind;
            culm[k]=point+bend*(4.0*t*(1.0-t));
        }
        let base=culm[5];
        let axis=unit(base-culm[4]);
        attach(root,base+axis*long);

        if is(RUSH) {
            let colour=leaf*vary(1.0);
            rush_shoot(root,base,colour,true);
            rod(base,base+axis*long,0.0026,0.00019,colour,6u,STEM);
            globe(base+dir*0.009,0.0125*vary(1.0),mix(tips,colour_at(n::CHESTNUT),0.72));
            continue;
        }
        let girth=number(n::GIRTH);
        for(var k=0u;k<5u;k++) {
            let thick=0.09*f32(k);
            rod(culm[k],culm[k+1u],girth*(1.0-thick),girth*(0.91-thick),stalk,count_at(n::SIDES),STEM);
        }
        stem_leaves(a,base);
        switch count_at(n::FORM) {
            case BOHEMIAN:{globe(base+axis*(long*0.32),long*0.51,tips);}
            case COTTON:{
                // The upper sheath is swollen.
                rod(on_culm(0.53),on_culm(0.68),0.0039,0.0083,stalk,6u,STEM);
                rod(on_culm(0.68),on_culm(0.717),0.0083,0.0034,straw,6u,STEM);
                cotton_head(base,long,axis);
            }
            case SLENDER,TUSSOCK:{sedge_head(base,axis,long,a);}
            case CLUB,WOOD:{spray(base,long,a);}
            default:{panicle(base,axis,long,a);}
        }
    }
}

fn grow_wetland() {
    leaf_count=begin_layout();
    if leaf_count==0u {return;}
    straw=colour_at(n::STRAW);
    leaf=leaf_colour();
    stalk=mix(leaf,colour_at(n::PALE_STALK),number(n::STALK_MIX));
    tips=select(petal_colour(),stalk,buds());
    husk=mix(colour_at(n::HUSK),straw,fade()*0.58);
    pale=mix(colour_at(n::PALE),stalk,select(0.18,0.83,buds()));
    phase=rand()*TAU;
    wind=p.lean+drift();
    grow_leaves();
    grow_heads();
    end_layout();
}
