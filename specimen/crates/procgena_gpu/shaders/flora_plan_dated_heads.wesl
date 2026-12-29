// The buds, flowers and seed heads of the herbs of `flora_plan_dated_herbs`. After ProcThreeTree
// 2.31.0, plants/herb.js. See flora/LICENSE-TreeGen.
//
// This draws random numbers in the same order as ProcThreeTree, so that equal seeds give equal
// plants. Lengths are in metres.
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, ray, around};
import package::flora_plan_brush::{tube, bead, blade, count_at, on, power, buds, leaf_colour, petal_colour, core_colour};
import package::flora_plan_herb::ink;
import package::flora_plan_season::{day, opened, is_open, budding, resting, spent, shut};
import package::flora_plan_herb_heads::{BRUSH, PEA, LIP, BUTTON, SPIRE, ONION, THIMBLE, BEARD, SENNA, BELLS, PHLOX, VERVAIN,
    OBEDIENT, TRUMPET, CLUB, PLUME, BUTTONS, AXILLARY, RAY, DAISY, SMOKE, FLAT, GLOBE, CORYMB, FUZZ, FROST, BERGAMOT, Top,
    top_at, golden, twig, green_twig, ball, beside, is, flower, grow_smoke, grow_globe, grow_flat, grow_rays, grow_floret,
    grow_floret_tuft, grow_spike, grow_buttons, grow_spires, grow_thimble, grow_trumpets, grow_bells, grow_wands};
import package::flora_plan_values::herbs as n;

// Heads at the tip of a stem ---------------------------------------------------------------

// The angle of the plant's first stem, which its pods go by. Set it before growing any heads.
var<private> pod_angle:f32;
fn begin_heads(first_angle:f32) {pod_angle=first_angle;}

// The pods of milkweeds. They split in autumn and let out silky seeds, which are gone by winter.
fn grow_pods(at:vec3f) {
    let start=pod_angle;
    let large=number(n::PODDED)==2.0;
    let split=day()>=270.0 || day()<80.0 || (on(n::OPEN_GROUND) && resting());
    if !split {
        if !large {
            ball(at,UP,0.012,0.048,petal_colour());
            return;
        }
        // Small warts cover the large ones.
        let middle=at+UP*0.095;
        bead(middle,UP,0.047,0.105,ink(0xadba60u),12u,9u);
        for(var i=0u;i<48u;i++) {
            let t=(f32(i)+0.5)/24.0-1.0;
            let axis=ray(golden(i));
            bead(middle+axis*(0.046*sqrt(1.0-t*t))+UP*(0.105*t),axis,0.006,0.009,ink(0x829345u),5u,3u);
        }
        return;
    }
    let size=select(1.0,2.0,large);
    for(var side=-1.0;side<=1.0;side+=2.0) {
        blade(at,UP,ray(start+1.57*side),0.023*size,0.009*size,0.075*size,0.018*size,ink(0x996d42u),word(n::HUSK));
        if day()<270.0 || day()>=315.0 {continue;}
        for(var i=0u;i<17u;i++) {
            let k=f32(i);
            let out=ray(start+golden(i));
            if large {
                blade(at+vec3f(0.016*side,0.108,0.0),UP,out,0.032+0.003*k,0.007,0.095+0.025*sin(k),0.014,
                    2.0*ink(0xfcf6dcu),word(n::BASIC));
            } else {
                blade(at+UP*0.026,UP,out,0.014+0.001*k,0.001,0.055+0.017*sin(k),0.012,ink(0xfcf6dcu),word(n::BASIC));
            }
        }
    }
}

// A round head of narrow tubes, as bergamot has.
fn grow_bergamot(at:vec3f,r:f32) {
    ball(at,UP,0.61*r,0.5*r,core_colour());
    if spent() {return;}
    let tips=petal_colour();
    for(var k=0u;k<44u;k++) {
        let t=f32(k)/44.0;
        let out=ray(golden(k));
        let root=at+out*(0.43*r)+UP*(0.18*r);
        let tip=root+out*(0.021*t)+UP*(0.029-0.017*t);
        tube(root,tip,0.001,0.0021,tips,5u);
        blade(tip,UP,out,0.009,0.002,0.006,0.0,tips,word(n::BASIC));
    }
}

// The long silky hairs of a prairie smoke in seed.
fn grow_silk(at:vec3f) {
    for(var i=0u;i<56u;i++) {
        let length=0.032*rand();
        let rise=0.035+0.025*rand();
        blade(at,UP,ray(golden(i)),length,0.0008,rise,0.012,select(ink(0xf1d7c7u),ink(0xce8991u),i%3u!=0u),word(n::BASIC));
    }
}

// A daisy that opens one ray after the other. A coneflower has fewer rays below a tall cone.
fn grow_opening_daisy(at:vec3f,r:f32,colour:vec3f) {
    let side=ray(6.28*rand());
    let drop=number(n::DROP);
    let cone=on(n::CONED);
    var rise=select(4.0,12.0,cone);
    if on(n::TALL_LEAF) {
        rise=1.65;
    } else if drop==0.0 {
        if count_at(n::RAYS)==24u {rise=0.35+0.32*rand();} else {rise=0.5+rand();}
    }
    let axis=unit(side+UP*rise);
    if cone {
        bead(at+axis*(0.72*r),axis,0.29*r,0.82*r,core_colour(),12u,5u);
    } else {
        bead(at,axis,0.32*r,r*select(0.2,0.56,drop!=0.0),core_colour(),12u,5u);
    }

    let most=select(number(n::RAYS),7.0,cone);
    let rays=u32(ceil(most*min(1.0,1.7*opened())));
    let places=select(most,f32(rays),cone || on(n::OPEN_GROUND));
    let length=r*select(select(0.8,0.5,drop!=0.0),0.29,cone);
    let width=r*select(select(0.2,0.1,most>15.0),0.105,cone);
    for(var k=0u;k<rays;k++) {
        let dir=around(axis,f32(k)*2.0*PI/places);
        var tip=drop;
        if drop==0.0 {tip=0.32*(rand()-0.7);}
        blade(at+dir*(0.2*r),axis,dir,length,width,r*tip,0.11*r,colour,word(n::FLOWER));
    }
}

// Many small flowers or seeds on their own stalks.
fn grow_dated_florets(at:vec3f,r:f32,colour:vec3f,count:u32) {
    let leaf=leaf_colour();
    let flat=is(CORYMB) || is(FUZZ);
    let frost=is(FROST);
    if frost {bead(at,UP,0.95*r,0.57*r,colour_at(n::INVOLUCRE),9u,4u);}
    let w=r*select(0.87,0.84,frost)/sqrt(f32(count));
    for(var j=0u;j<count;j++) {
        let t=(f32(j)+0.5)/f32(count);
        let dir=around(UP,golden(j)+0.18*rand());
        let z=select(number(n::DOME)*(1.0-t),0.55-0.3*t,frost);
        let end=at+dir*(r*sqrt(t))+UP*(r*(z+0.1*rand()));
        let c=colour*(0.75+0.52*rand());
        let joint=mix(at,end,0.55)-UP*select(0.0,0.25*r,flat);
        twig(at,joint,0.11*w,leaf);
        twig(joint,end,0.09*w,leaf);
        if spent() && on(n::OPEN_GROUND) {
            bead(end,UP,0.8*w,1.1*w,c,5u,3u);
        } else if on(n::HOODED) {
            grow_hoods(end,w,c);
        } else {
            grow_floret(end,w,j,c);
        }
    }
}
// The flower of a butterfly milkweed: five raised hoods with a fine horn in each, and petals
// that bend down.
fn grow_hoods(at:vec3f,w:f32,colour:vec3f) {
    let core=core_colour();
    bead(at,UP,w,0.77*w,colour,5u,2u);
    for(var k=0u;k<5u;k++) {
        let out=around(UP,1.2552*f32(k));
        let hood=at+out*(0.42*w)+UP*(0.65*w);
        bead(hood,UP,0.21*w,0.39*w,core,5u,3u);
        tube(hood,hood+UP*(0.59*w)-out*(0.25*w),0.105*w,0.00006,core,3u);
    }
    for(var k=0u;k<5u;k++) {
        let side=around(UP,1.257*f32(k));
        blade(at,UP,side,1.21*w,0.42*w,-0.85*w,0.46*w,colour,word(n::FLOWER));
        bead(at+UP*(0.74*w)+side*(0.42*w),UP,0.25*w,0.4*w,core,4u,2u);
    }
}

// A head of the radius `r`, for plants with buds, flowers or seed.
fn grow_dated_head(at:vec3f,r:f32) {
    let tips=petal_colour();
    if budding() {
        let aster=on(n::RAISED);
        ball(at,UP,r*select(0.29,0.68,aster),0.43*r,select(leaf_colour(),ink(0x9c9d69u),aster));
        return;
    }
    if is(BERGAMOT) {
        grow_bergamot(at,r);
        return;
    }
    if spent() {
        if on(n::PODDED) {
            grow_pods(at);
            return;
        }
        if is(FUZZ) {
            ball(at,UP,0.83*r,0.38*r,ink(0xbd9b74u));
            return;
        }
        if is(RAY) || is(FROST) || is(FLAT) {
            ball(at,UP,0.58*r,0.49*r,tips);
            return;
        }
    }

    let colour=tips*(0.82+0.36*rand());
    if buds() {
        ball(at,UP,0.25*r,0.36*r,leaf_colour());
        return;
    }
    switch count_at(n::FORM) {
        case SMOKE:{
            // Flowers on one side of the plant set seed before the others.
            if spent() || (on(n::SEEDED) && at.z>0.0) {grow_silk(at);} else {grow_smoke(at,r,colour);}
        }
        case GLOBE:{grow_globe(at,r,colour);}
        case DAISY:{grow_opening_daisy(at,r,colour);}
        case FLAT:{grow_flat(at,r,colour);}
        case RAY:{grow_rays(at,r,colour);}
        default:{
            let satellite=on(n::SATELLITE) && r==number(n::SATELLITE);
            grow_dated_florets(at,r,colour,select(count_at(n::FLORETS),48u,satellite));
        }
    }
}

// The head of a stem with side branches, or of one of these, and smaller ones around it.
fn grow_dated_crown(s:Top) {
    let jointed=select(0u,5u,on(n::JOINTED));
    let satellites=select(0u,3u,on(n::SATELLITE));
    var radius=number(n::RADIUS);
    grow_dated_head(s.end,radius);

    // One loop for all the smaller heads, as the Metal compiler repeats the code of a head for
    // every call.
    for(var j=0u;j<jointed+satellites+count_at(n::CLUSTER);j++) {
        var tip:vec3f;
        radius=number(n::RADIUS);
        if j<jointed {
            tip=beside(s.end,s.a+golden(j),0.025,0.012*sin(golden(j)));
            green_twig(top_at(s,0.94),tip,0.0015);
            if j>0u {
                ball(tip,UP,0.005,0.007,leaf_colour());
                continue;
            }
        } else if j<jointed+satellites {
            tip=beside(s.end,s.a+golden(j-jointed),0.137,-0.056-0.045*rand());
            twig(top_at(s,0.87),tip,0.0035,colour_at(n::PEDUNCLE));
            radius=number(n::SATELLITE);
        } else {
            let i=j-jointed-satellites;
            let reach=select(0.044,0.032+0.005*f32(i),on(n::CLUSTERED));
            tip=beside(s.end,s.a+golden(i),reach,0.044*(rand()-0.6));
            green_twig(top_at(s,0.82),tip,0.0009);
        }
        grow_dated_head(tip,radius);
    }
}

// Heads along the top of a stem ------------------------------------------------------------

// Feathery flowers from the top of the stem down. On a blazing star, only some are open at a
// time.
fn grow_brush(s:Top) {
    let leaf=leaf_colour();
    let tips=petal_colour();
    let wand=on(n::WAND);
    var top=opened();
    if wand {top*=0.62+0.17*rand();}
    for(var k=0u;k<76u;k++) {
        let t=f32(k)/76.0;
        let base=top_at(s,1.0-number(n::SPIKE)*(1.0-t));
        let a=s.a+golden(k);
        let w=number(n::RADIUS)*(1.0-0.28*t);
        let at=base+ray(a)*(0.68*w);
        if spent() && resting() {
            if k%3u==0u {bead(base,UP,0.47*w,0.62*w,tips,5u,3u);}
            continue;
        }
        if on(n::FADES) && t>opened() {
            tube(base,at,0.29*w,0.36*w,leaf,5u);
            bead(at,UP,0.56*w,0.64*w,ink(0xbba080u),5u,3u);
            continue;
        }
        let bud=!spent() && (wand || !on(n::FADES)) && t<1.0-top;
        tube(base,at,0.29*w,0.36*w,select(tips,leaf,bud),5u);
        if !bud {
            grow_floret_tuft(at,a,select(22u,14u,wand));
        } else if wand {
            bead(at,UP,0.73*w,0.88*w,leaf,5u,3u);
        } else {
            bead(at,UP,0.42*w,0.55*w,0.46*tips,5u,3u);
        }
    }
}

// Buds or fruit along a spike.
fn grow_shut_spike(s:Top) {
    let tips=petal_colour();
    for(var j=0u;j<16u;j++) {
        let out=ray(s.a+golden(j));
        let base=top_at(s,1.0-number(n::SPIKE)*f32(j)/16.0);
        let at=base+out*select(0.026,0.009,is(BUTTON))+UP*0.016;
        green_twig(base,at,0.0013);
        if spent() && is(PEA) {
            blade(at,UP,out,0.032,0.006,0.024,0.004,tips,word(n::BASIC));
        } else {
            ball(at,UP,0.006,0.009,tips);
        }
    }
}

// The wide white tubes of a foxglove beardtongue, in pairs.
fn grow_white_tubes(s:Top) {
    let tips=petal_colour();
    for(var j=0u;j<12u;j++) {
        let t=f32(j)/12.0;
        let a=s.a+golden(j);
        let base=top_at(s,1.0-number(n::SPIKE)*t);
        let at=beside(base,a,0.037+0.064*t,0.021+0.034*rand());
        green_twig(base,at,0.0014);
        for(var side=-1.0;side<=1.0;side+=2.0) {
            let axis=ray(a+0.49*side);
            let mouth=at+axis*0.042+UP*0.005;
            tube(at,mouth,0.009,0.016,tips,10u);
            for(var lip=-1.0;lip<=1.0;lip+=2.0) {
                blade(mouth,UP,axis,select(0.011,0.006,lip>0.0),0.007,0.006*lip,0.0,tips,word(n::FLOWER));
            }
        }
    }
}

// Arms with many small heads, which arch over if `wide`.
fn grow_goldenrod(s:Top,wide:bool) {
    let tips=petal_colour();
    for(var j=0u;j<24u;j++) {
        let t=f32(j)/24.0;
        let out=ray(s.a+golden(j));
        let base=top_at(s,1.0-number(n::SPIKE)*(1.0-t));
        var reach=0.235*(1.0-0.86*t);
        if !wide {reach=(0.044+0.019*rand())*(1.0-0.68*power(t,5.0));}
        var last=base;
        for(var k=1u;k<=10u;k++) {
            let u=f32(k)/10.0;
            let rise=select((0.063+0.056*t)*u,reach*u*(1.35-1.59*u),wide);
            let at=base+out*(reach*u)+UP*rise;
            green_twig(last,at,0.001);
            bead(at+UP*0.008,UP,number(n::RADIUS)*(0.42+0.32*rand()),0.011,tips,5u,3u);
            last=at;
        }
    }
}

// Three slim spires with long stamens.
fn grow_slim_spires(s:Top) {
    let tips=petal_colour();
    let base=top_at(s,1.0-number(n::SPIKE));
    for(var j=0u;j<3u;j++) {
        var tip=s.end;
        if j>0u {tip=beside(base,s.a+golden(j),0.049,0.19+0.065*rand());}
        green_twig(base,tip,0.0018);
        for(var k=0u;k<80u;k++) {
            let u=f32(k)/80.0;
            let w=number(n::RADIUS)*(1.0-0.76*u);
            let out=ray(golden(k));
            let floret=mix(base,tip,0.32+0.68*u)+out*(0.55*w);
            bead(floret,UP,0.64*w,w,tips,4u,2u);
            if is_open() {twig(floret,floret+out*w+UP*0.004,0.00045,tips);}
        }
    }
}

// Bells that hang from a bent neck.
fn grow_nodding_onion(s:Top) {
    let tips=petal_colour();
    var hub=s.end;
    let radius=0.018+0.012*rand();
    for(var j=1u;j<=8u;j++) {
        let t=PI*f32(j)/8.0;
        let next=beside(s.end,s.a,radius*(1.0-cos(t)),radius*sin(t));
        green_twig(hub,next,0.002);
        hub=next;
    }
    for(var k=0u;k<34u;k++) {
        let axis=unit(ray(s.a+golden(k))-UP*(0.18+0.09*f32(k)));
        let neck=hub+axis*(0.032+0.008*rand());
        green_twig(hub,neck,0.0006);
        let rim=neck-UP*0.005;
        tube(neck,rim,0.002,0.004,tips,7u);
        flower(rim,-UP,0.005,6u,tips);
    }
}

// The closed heads of a blazing star without a spike.
fn grow_shut_buttons(s:Top) {
    for(var k=0u;k<4u;k++) {
        let at=top_at(s,1.0-0.092*f32(k));
        let hub=at+ray(s.a+golden(k))*select(0.0,0.014,k>0u);
        if k>0u {green_twig(at,hub,0.0016);}
        ball(hub,UP,0.01,0.013,petal_colour());
    }
}

// Buds or fruit on stalks along the upper part of the stem. Those of senna are long pods.
fn grow_shut_trumpets(s:Top) {
    let beard=is(BEARD);
    for(var k=0u;k<17u;k++) {
        let out=ray(s.a+golden(k));
        let base=top_at(s,0.69+0.019*f32(k));
        let neck=base+out*(select(0.12,0.026,beard)*(1.0-f32(k)/24.0))+UP*0.015;
        green_twig(base,neck,0.001);
        if !beard && spent() {
            blade(neck,UP,out,0.044,0.008,-0.133,0.012,ink(0x593825u),word(n::BASIC));
        } else {
            ball(neck,UP,0.005,0.008,petal_colour());
        }
    }
}

// Buds or fruit on stalks from the tip of the stem.
fn grow_shut_bells(s:Top) {
    let blue=is(BELLS);
    for(var k=0u;k<8u;k++) {
        let out=ray(s.a+golden(k));
        let base=top_at(s,0.83+0.02*f32(k));
        let reach=(0.023+0.045*rand())*select(0.66,0.72,blue);
        let neck=s.end+out*reach-UP*select(0.002*f32(k),0.016+0.004*f32(k),blue);
        if blue {
            let bend=mix(base,neck,0.6)+UP*0.032;
            green_twig(base,bend,0.0014);
            green_twig(bend,neck,0.0011);
        } else {
            green_twig(base,neck,0.0011);
        }
        ball(neck,UP,0.004,0.008,petal_colour());
    }
}

// Pods on the bare stem of a milkweed whose heads grow between its leaves.
fn grow_winter_pods(s:Top) {
    if !spent() || !resting() {return;}
    for(var j=0u;j<3u;j++) {
        let base=top_at(s,0.73+0.09*f32(j));
        let at=base+ray(s.a+golden(j))*0.064;
        green_twig(base,at,0.0025);
        grow_pods(at);
    }
}

// Grows the head of a stem without side branches. Returns false for other plants.
fn grow_dated_top(s:Top) -> bool {
    switch count_at(n::FORM) {
        case BRUSH:{grow_brush(s);}
        case PEA,LIP:{if shut() {grow_shut_spike(s);} else {grow_spike(s);}}
        case BUTTON:{if shut() {grow_shut_spike(s);} else {grow_buttons(s);}}
        case TRUMPET:{if shut() {grow_shut_spike(s);} else {grow_white_tubes(s);}}
        case SPIRE:{if on(n::SLIM) {grow_slim_spires(s);} else {grow_spires(s);}}
        case ONION:{grow_nodding_onion(s);}
        case THIMBLE:{if spent() {ball(s.end,UP,0.009,0.024,petal_colour());} else {grow_thimble(s);}}
        case BUTTONS:{grow_shut_buttons(s);}
        case BEARD,SENNA:{if shut() {grow_shut_trumpets(s);} else {grow_trumpets(s);}}
        case BELLS,PHLOX:{
            if !is_open() && (on(n::OPEN_GROUND) || on(n::WOODLAND)) {grow_shut_bells(s);} else {grow_bells(s);}
        }
        case VERVAIN,OBEDIENT:{grow_wands(s,!shut());}
        case CLUB:{grow_goldenrod(s,false);}
        case PLUME:{grow_goldenrod(s,true);}
        case AXILLARY:{grow_winter_pods(s);}
        default:{return false;}
    }
    return true;
}
