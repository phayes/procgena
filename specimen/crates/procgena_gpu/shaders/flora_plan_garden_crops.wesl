// Places the sunflower, rapeseed, the strawberry and gourds. After `sunflower`, `rapeseed`,
// `strawberry` and `vine` in plants/crop-geometry.js of ProcThreeTree 2.31.0. See
// flora/LICENSE-TreeGen. The toothed leaflets of the strawberry are our own.
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, rand, state, vary, around};
import package::flora_plan_brush::{begin_layout, begin_stem, end_layout, count_at, radial, shift, buds, ripe, dry, blade,
    blade_with, Whim};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_herb::{ink, either_way};
import package::flora_plan_growth::{golden, own_leaf};
import package::flora_plan_crop_parts::{green, yield_colour, begin_crop, stand, tube, bead, stem, stalk, along, Arc,
    tendril, Coil, produce, broad, pod, blossom, BERRY, CUCUMBER, SQUASH, MELON, PUMPKIN, ZERO};
import package::flora_plan_values::garden_crops as n;

// Forms, in the order of plan-crops.mjs.
const SUNFLOWER=0u;
const RAPESEED=1u;
const STRAWBERRY=2u;
const COURGETTE=3u;
const GHERKIN=4u;
const PUMPKIN_VINE=5u;
const WATERMELON=6u;

// Sunflower ---------------------------------------------------------------------------------

fn sunflower(i:u32,phase:f32) {
    let top=shift(ZERO,radial(f32(i)*TURN),0.16*f32(i),0.85*vary(0.08));
    begin_stem(i,ZERO,top);
    tube(ZERO,top,0.014,0.008,green,9u);
    for(var j=0u;j<14u;j++) {
        let k=f32(j);
        let node=top*(0.12+0.059*k);
        let side=radial(phase+k*TURN);
        let foot=shift(node,side,0.067,0.05);
        tube(node,foot,0.005,0.003,green,6u);
        broad(foot,side,(0.21-0.007*k)*vary(0.48),0.098-0.003*k,0.007*k-0.077,0.03,n::LEAF);
    }
    if !buds() {sunflower_head(top,unit(vec3f(0.65*sin(phase),select(0.31,-0.62,ripe()),1.0)));}
}
fn sunflower_head(top:vec3f,axis:vec3f) {
    // Green bracts overlap behind the rays.
    bead(top,axis,0.088,0.024,green,18u,6u);
    for(var j=0u;j<26u;j++) {
        let side=around(axis,f32(j)*TURN);
        let k=f32(j%3u);
        blade(top-axis*0.012+side*0.052,axis,side,0.058*vary(0.48),0.0125,-0.006-0.012*k,0.012,green*(0.92+0.07*k),word(n::BRACT));
    }

    // Two rows of rays. The longer ones behind show between those in front.
    let face=top+axis*0.014;
    for(var j=0u;j<46u;j++) {
        let back=j%2u==1u;
        let side=around(axis,f32(j)*TAU/46.0+0.05*(vary(0.48)-1.0));
        let long=select(0.079,0.092,back)*vary(0.48);
        let rise=0.085*(vary(0.48)-1.0)+select(0.008,-0.004,back);
        let colour=yield_colour*(0.92+0.16*(vary(0.48)-0.86));
        let torsion=1.6*(vary(0.48)-1.0);
        blade_with(face+axis*select(0.002,-0.004,back)+side*0.07,axis,side,long,0.0135,rise,0.013,colour,word(n::PETAL),
            Whim(0.0,torsion,true,yield_colour*0.88));
    }

    // Florets in a spiral: open ones outside, a dark ring, and closed greenish ones in the middle.
    bead(face,axis,0.079,0.016,ink(0x3b220cu),22u,8u);
    for(var j=0u;j<330u;j++) {
        let t=sqrt((f32(j)+0.5)/330.0);
        let side=around(axis,golden(j));
        let at=face+side*(0.079*t)+axis*(0.017*sqrt(1.0-t*t)-0.004*exp(-12.0*t*t));
        let open=t>0.8;
        var c=ink(0x43260eu);
        var size=0.0037;
        if open {
            c=select(ink(0xc4710fu),ink(0xe39b1cu),j%3u==0u);
            size=0.0044;
        } else if t<0.34 {
            c=ink(0x6d6a2au);
            size=0.0031;
        }
        let light=0.8+0.4*f32((618u*j)%1000u)/1000.0;
        bead(at,unit(axis+side*select(0.1,0.42,open)),size,select(0.0062,0.0085,open),c*light,4u,3u);
    }
}

// Rapeseed ----------------------------------------------------------------------------------

// The main stem, from which the others branch off.
var<private> main_stem:Arc;

fn rapeseed(i:u32,count:u32,a:f32,out:vec3f) {
    if i==0u {
        let top=shift(ZERO,out,0.03,0.84);
        begin_stem(i,ZERO,top);
        main_stem=stem(ZERO,top,0.0125,0.0042,green,out*0.01,12u);
        // Lobed lower leaves on stalks, and narrow leaves above them that clasp the stem.
        for(var j=0u;j<12u;j++) {
            let t=f32(j)/11.0;
            let side=radial(a+1.0+f32(j)*TURN);
            let node=along(main_stem,0.05+0.66*t);
            let foot=shift(node,side,0.07*(1.0-t)+0.006,0.045*(1.0-t));
            tube(node,foot,0.005*(1.0-0.6*t),0.0032,green*1.15,5u);
            let long=(0.27-0.15*t)*vary(0.4);
            broad(foot,side,long,0.078-0.05*t,0.075-0.1*(1.0-t)*rand(),0.035,select(n::UPPER_LEAF,n::LEAF,t<0.62));
        }
        if !buds() {raceme(top,0.004,a,out);}
        return;
    }
    let foot=along(main_stem,0.36+0.46*f32(i-1u)/f32(max(1u,count-1u)));
    let top=shift(foot,out,0.2-0.09*f32(i)/f32(count),max(0.2,0.86-foot.y)*vary(0.28)-0.09);
    begin_stem(i,foot,top);
    let path=stem(foot,top,0.0062,0.0032,green,out*0.026,6u);
    broad(along(path,0.12),radial(a-0.4),0.105*vary(0.6),0.02,0.045,0.014,n::UPPER_LEAF);
    broad(along(path,0.45),radial(a+1.3),0.105*vary(0.6),0.02,0.045,0.014,n::UPPER_LEAF);
    if !buds() {raceme(top,0.016,a,out);}
}
// Buds on top, open flowers below them, and pods at the foot. An old plant only has pods.
fn raceme(foot:vec3f,lean:f32,a:f32,out:vec3f) {
    let top=shift(foot,out,lean,0.15*vary(0.4));
    let path=stem(foot,top,0.003,0.0014,green,out*0.004,4u);
    let old=ripe() || dry();
    let pods=select(7u,16u,old);
    for(var k=0u;k<pods;k++) {
        let node=along(path,f32(k)/f32(pods)*select(0.42,0.95,old));
        let side=radial(a+f32(k)*TURN);
        let tip=shift(node,side,0.019,0.007);
        tube(node,tip,0.0011,0.0009,green,4u);
        pod(tip,unit(UP+side*0.75),side,select(0.05-0.004*f32(k),0.052,old)*vary(0.4),0.0024,green*1.25,n::POD);
    }
    if old {return;}
    for(var k=0u;k<11u;k++) {
        let t=f32(k)/11.0;
        let node=along(path,0.45+0.5*t);
        let side=radial(a+f32(k)*TURN);
        let at=shift(node,side,0.027*(1.0-0.6*t),0.012);
        tube(node,at,0.0011,0.0009,green,3u);
        let axis=unit(UP+side*(1.1*(1.0-0.6*t)));
        let size=0.0155*vary(0.3);
        for(var q=0u;q<4u;q++) {
            blade(at,axis,around(axis,0.5*PI*f32(q)+f32(k)),size,0.42*size,0.1*size,0.14*size,yield_colour*vary(0.3),word(n::PETAL));
        }
        bead(at,axis,0.16*size,0.34*size,ink(0xc9c04au),4u,3u);
    }
    for(var k=0u;k<9u;k++) {
        bead(shift(top,radial(f32(k)*TURN),0.0026*sqrt(f32(k)),0.004-0.0011*f32(k)),UP,0.0022,0.0042,
            mix(green*1.35,yield_colour,0.25),5u,3u);
    }
}

// Strawberry --------------------------------------------------------------------------------

// One of our own leaflets. Its tip is `length` further along the level direction `side` than its
// foot, and `rise` higher. For `outer`, see `toothed_half`.
fn strawberry_leaflet(at:vec3f,side:vec3f,length:f32,rise:f32,outer:f32,colour:vec3f) {
    // The leaf takes the first random number for its fold, and how far it bends over is the second.
    // Only one of them counts for the rest of the plant.
    let kept=state;
    rand();
    let after=state;
    let bend=atan(0.2+0.16*either_way());
    state=kept;
    let start=atan2(rise,length)+bend;
    own_leaf(at,side*cos(start)+UP*sin(start),sqrt(length*length+rise*rise)*cos(bend),2.0*bend,outer,colour,n::LEAFLET);
    state=after;
}

fn strawberry(i:u32,count:u32,a:f32,out:vec3f) {
    let t=(f32(i)+0.4)/f32(count);
    let root=shift(ZERO,out,0.068,0.012);
    let long=(0.11+0.476*t)*vary(0.48);
    let hand=shift(root,out,long,(0.652-0.453*t)*vary(0.32));
    begin_stem(i,root,hand);
    if i==0u {tube(ZERO,UP*0.052,0.078,0.047,green*0.73,10u);}
    stalk(root,hand,0.012,0.006,green,0.07);
    for(var k=-1.0;k<=1.0;k+=1.0) {
        let side=radial(a+1.26*k);
        let foot=shift(hand,side,0.035,0.018);
        tube(hand,foot,0.006,0.004,green,6u);
        let size=select(0.304,0.365,k==0.0)*vary(0.48);
        // `radial` goes round the other way than `outer` counts.
        strawberry_leaflet(foot,side,size,0.122-0.211*t,-k,green*vary(0.64));
    }
    if buds() || i%3u!=0u {return;}

    // Two berries, and a third that is still a flower on every second stalk.
    let fork=shift(root,out,0.35,0.28*vary(0.48));
    stalk(root,fork,0.01,0.006,green*1.22,0.11);
    for(var k=0u;k<3u;k++) {
        let side=radial(a+0.54*(f32(k)-1.0));
        var radii=array<f32,3>(0.081,0.064,0.046);
        let r=radii[k]*vary(0.36);
        var tip=fork+side*(0.483-0.094*f32(k));
        if k==2u && i%2u==0u {
            tip.y+=0.156;
            stalk(fork,tip,0.006,0.003,green,0.046);
            blossom(tip,unit(UP+out*0.91),0.098,ink(0xfffefau),word(n::PETAL));
            continue;
        }
        tip.y=2.28*r+0.025+0.048*rand();
        stalk(fork,tip,0.006,0.004,green,0.066);
        let axis=unit(UP-side*0.3);
        var unripe=array<f32,3>(0.0,0.084,0.83);
        produce(tip-axis*(1.056*r),axis,r,1.21*r,mix(yield_colour,ink(0xf0dc88u),select(unripe[k],0.0,ripe())),BERRY);
        for(var j=0u;j<8u;j++) {
            blade(tip,axis,around(axis,f32(j)*TURN),0.85*r,0.019,0.008,0.015,green,word(n::BRACT));
        }
    }
}

// Gourds ------------------------------------------------------------------------------------

fn gourd_vine(i:u32,count:u32,a:f32,out:vec3f,f:u32) {
    let bush=f==COURGETTE;
    let melon=f==WATERMELON;
    let side=radial(a+0.5*PI);
    var reach=0.087;
    if !bush {reach=0.74*stand()*vary(0.36);}
    let end=shift(ZERO,out,reach,0.028);
    begin_stem(i,ZERO,end);
    let runner=stem(ZERO,end,0.022,0.012,green,side*select(0.17,0.018,bush),10u);

    // Leaves on both sides, with a tendril at every second one.
    let nodes=select(select(5u,7u,melon),1u,bush);
    var size=0.383;
    switch f {
        case COURGETTE:{size=0.442;}
        case WATERMELON:{size=0.269;}
        case PUMPKIN_VINE:{size=0.445;}
        default:{}
    }
    for(var j=0u;j<nodes;j++) {
        let root=along(runner,f32(j+1u)/f32(nodes));
        let turn=select(select(1.46,-1.46,j%2u==1u),0.0,bush)+(rand()-0.5)*select(0.68,0.39,bush);
        let dir=radial(a+turn);
        let t=select(0.18+0.66*f32(j+1u)/f32(nodes),(f32(i)+0.45)/f32(count),bush);
        let long=select(0.73*size,0.57*sqrt(t),bush)*vary(0.48);
        var hand=shift(root,dir,long,(0.68-0.33*t)*vary(0.84));
        if bush {hand.y+=0.11*sin(1.87*f32(i));}
        stalk(root,hand,select(0.014,0.026,bush),0.008,green,0.057);
        broad(hand,dir,size*vary(0.48),0.781*size,0.08-0.213*t,0.125,n::LEAF);
        if bush || j%2u==0u {continue;}
        let tip=tendril(root,Coil(dir*0.011,out*0.038,0.045,0.74,0.0034,0.0001),18u);
        if j==3u {blossom(tip,unit(UP+out*0.35),select(0.072,0.038,melon),ink(0xffbf0bu),word(n::PETAL));}
    }
    if buds() || i%select(2u,3u,bush)!=0u {return;}

    if bush {
        let axis=unit(radial(a+0.89)+UP*0.25);
        let h=0.386*vary(0.36);
        let centre=end+axis*(h+0.057)+UP*0.042;
        stalk(end,centre-axis*(0.88*h),0.022,0.016,green,0.02);
        produce(centre,axis,0.092,h,yield_colour*1.56,SQUASH);
        blossom(centre+axis*h,axis,0.103,ink(0xffae21u),word(n::PETAL));
    } else if f==GHERKIN {
        let root=along(runner,0.825);
        let axis=unit(radial(a+0.37)+UP*0.04);
        let h=0.227*vary(0.36);
        let centre=root+axis*(h+0.057)+UP*0.059;
        stalk(root,centre-axis*(0.88*h),0.022,0.016,green,0.02);
        produce(centre,axis,0.081,h,yield_colour*1.56,CUCUMBER);
    } else {
        let root=along(runner,0.79);
        let r=select(0.312,0.315,melon)*vary(0.52);
        var centre=root+side*0.314;
        centre.y=r*select(0.869,0.99,melon);
        if melon {
            produce(centre,out,r,1.32*r,yield_colour,MELON);
            stalk(root,centre-out*(1.25*r),0.015,0.009,green,0.041);
            return;
        }
        produce(centre,UP,r,0.93*r,yield_colour,PUMPKIN);
        let neck=shift(centre,out,0.057,1.19*r);
        stem(centre+UP*(0.7*r),neck,0.048,0.019,ink(0x6e7836u),out*0.032,5u);
        stem(root,neck,0.014,0.011,green,side*0.04,5u);
    }
}

fn grow_garden_crops() {
    let count=begin_layout();
    let phase=TAU*rand();
    begin_crop();
    let f=count_at(n::FORM);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let out=radial(a);
        switch f {
            case SUNFLOWER:{sunflower(i,phase);}
            case RAPESEED:{rapeseed(i,count,a,out);}
            case STRAWBERRY:{strawberry(i,count,a,out);}
            default:{gourd_vine(i,count,a,out,f);}
        }
    }
    end_layout();
}
