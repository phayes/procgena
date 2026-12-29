// Paints the leaves, petals and skins of crops into the plain panels of their texture. After
// `cropFinish` in plants/crop-surfaces.js of ProcThreeTree 2.31.0. See flora/LICENSE-TreeGen.
//
// The meshes repeat these panels over each leaf and fruit, whose own colours multiply them. The small
// cells between the veins of a leaf are placed at random in another way than in ProcThreeTree.
import package::flora_paint_common::{PI, Texel, p, noise, cells};

// Values of `Paint::crop_form`, in the order of `CROP_FORMS` in flora_maps/profile.rs. The first ten
// have straight nerves, and the veins of the next four spread from the stalk.
const LEEK=9u;
const ONION=10u;
const PUMPKIN=11u;
const WATERMELON=12u;
const CUCUMBER=13u;
const COURGETTE=14u;
const CABBAGE=15u;
const LETTUCE=16u;
const BEET=17u;
const CARROT=18u;
const RADISH=19u;
const EGGPLANT=20u;
const PEPPER=21u;
const TOMATO=22u;
const SUNFLOWER=23u;
const STRAWBERRY=24u;
const RAPESEED=25u;
const SOY=26u;
const BEAN=27u;
const PEA=28u;
const PEANUT=29u;
const POTATO=30u;

// A point of the texture before it is packed. `warm` makes it redder and less blue, and `tint`
// multiplies its colour.
struct Finish {shade:f32, warm:f32, relief:f32, roughness:f32, tint:vec3f}
fn finish(shade:f32,warm:f32,relief:f32,roughness:f32) -> Finish {
    return Finish(shade,warm,relief,roughness,vec3f(1.0));
}

// The panels are 0 for leaves and stems, 1 for petals and 3 for fruit, roots, husks and pods.
fn crop_panel(panel:u32,uv:vec2f) -> Texel {
    var f:Finish;
    switch panel {
        case 0u:{f=leaf_finish(uv);}
        case 1u:{f=petal_finish(uv);}
        default:{f=skin_finish(uv);}
    }
    let pigment=vec3f(f.shade+f.warm,f.shade,f.shade-f.warm)*f.tint;
    return Texel(vec4f(saturate(pigment),1.0),vec3f(245.0/255.0,saturate(f.roughness),0.0),f.relief);
}

// Noise around 0.
fn soft(uv:vec2f,w:u32,h:u32) -> f32 {return noise(uv,w,h)-0.5;}
fn smooth_step(x:f32) -> f32 {return smoothstep(0.0,1.0,x);}
fn power(x:f32,e:f32) -> f32 {return pow(max(0.0,x),e);}

// Leaves -----------------------------------------------------------------------------------

fn leaf_finish(uv:vec2f) -> Finish {
    // The lowest strip clothes the stems: fine ribs with a scatter of hairs.
    if (uv.y-0.055)/0.89<0.03 {
        let rib=soft(uv,34u,5u);
        let hair=power(noise(uv,128u,128u),6.0);
        return finish(0.9+0.2*rib+0.22*hair,0.03*rib,0.02*rib+0.012*hair,0.4+0.45*p.roughness);
    }
    if p.crop_form<=ONION {return nerved_finish(uv);}
    return veined_finish(uv);
}

// A blade with nerves along it and a strong keel.
fn nerved_finish(uv:vec2f) -> Finish {
    let grain=soft(uv,161u,132u);
    let mottle=soft(uv,9u,12u);
    let detail=soft(uv,39u,44u);
    let streak=soft(uv,90u,3u);
    let nerve=power(abs(cos(PI*(17.0*uv.x+0.05*mottle))),9.0);
    let fine=abs(cos(PI*(71.0*uv.x+0.2*detail)));
    let keel=exp(-52.0*abs(uv.x-0.5));
    return finish(0.87+0.1*mottle+0.07*nerve+0.045*fine+0.1*streak+0.18*keel+0.04*grain,0.03*detail+0.05*mottle,
        0.022*nerve+0.007*fine-0.05*keel+0.006*grain,0.34+0.46*p.roughness+0.08*detail);
}

// Pairs of side veins, and how far they sweep towards the tip.
fn venation() -> vec2f {
    switch p.crop_form {
        case SUNFLOWER:{return vec2f(7.0,0.3);}
        case CABBAGE:{return vec2f(6.0,0.32);}
        case LETTUCE:{return vec2f(7.0,0.3);}
        case BEET:{return vec2f(8.0,0.2);}
        case RAPESEED,RADISH:{return vec2f(6.0,0.2);}
        case SOY,PEA:{return vec2f(7.0,0.2);}
        case BEAN,PEPPER:{return vec2f(6.0,0.26);}
        case PEANUT:{return vec2f(8.0,0.16);}
        case POTATO,EGGPLANT:{return vec2f(6.0,0.24);}
        case TOMATO:{return vec2f(6.0,0.22);}
        default:{return vec2f(7.0,0.23);}
    }
}

// The shape of the strawberry's leaflets, which are our own: `strawberryLeaflet` in
// flora/tools/plan-crops.mjs. Change both together.
const LEAFLET_HALF=0.36;
const LEAFLET_VEINS=11.0;
const LEAFLET_TOOTH=0.17;
const LEAFLET_BARE=0.32;
const LEAFLET_TIP=0.72;
const LEAFLET_CLIMB=0.32;
const LEAFLET_POINT=0.8;

// Where a side vein of such a leaflet leaves the middle and where it ends, both as the distance
// from the foot and from the middle. `v` is its number as a share of all, from the foot on. This
// follows `toothed_half` in `flora_leaf_halves.wesl`.
fn leaflet_vein(v:f32) -> vec3f {
    let t=v+LEAFLET_CLIMB*sin(PI*v)*(1.0-0.4*v);
    let widest=1.0/(1.0+LEAFLET_TIP);
    let half=LEAFLET_HALF*t*power(1.0-t,LEAFLET_TIP)/(widest*power(1.0-widest,LEAFLET_TIP));
    // It runs into the gap below a tooth.
    let deep=LEAFLET_TOOTH*smoothstep(0.6*LEAFLET_BARE,LEAFLET_BARE+0.15,t)*max(half,0.6*LEAFLET_HALF);
    return vec3f(min(v,t-LEAFLET_POINT*half),t-LEAFLET_POINT*deep,max(0.002,half-deep));
}
// The place on such a leaflet that uses this part of the texture: how far it is from the foot, how
// far from the middle to the edge, and the number of the vein there, which isn't whole between two.
fn on_leaflet(uv:vec2f) -> vec3f {
    // As `on_sheet` in `flora_leaf_halves.wesl` lays it out, inside the picture's margin.
    let inner=(uv-0.055)/0.89;
    let along=saturate((inner.y-0.5)/0.441);
    let aside=abs(inner.x-0.5)/0.45;
    var low=0.0;
    var high=1.0;
    for(var i=0u;i<10u;i++) {
        let v=0.5*(low+high);
        let vein=leaflet_vein(v);
        if mix(vein.x,vein.y,min(1.0,aside/vein.z))<along {low=v;} else {high=v;}
    }
    return vec3f(along,min(1.0,aside/leaflet_vein(low).z),LEAFLET_VEINS*0.5*(low+high));
}

// A broad leaf with side veins. Leaves of gourds use `uv.x` for the angle around the stalk and
// `uv.y` for the distance from it.
fn veined_finish(uv:vec2f) -> Finish {
    let f=p.crop_form;
    let palmate=f<=COURGETTE;
    let u=uv.x;
    var v=uv.y;
    // Read the noise in the flat layout of the leaf, so that it doesn't bend into rings.
    var flat=uv;
    if palmate {
        let angle=5.0*u-2.5;
        flat=0.5+0.49*v*vec2f(cos(angle),sin(angle));
    }
    let grain=soft(flat,161u,132u);
    let mottle=soft(flat,9u,12u);
    let detail=soft(flat,39u,44u);

    // How far it is from a main vein, and that vein, which is thinner towards the tip.
    var half=2.0*abs(u-0.5);
    var main=0.8*half;
    var thick=1.0-0.62*v;
    // The strawberry's leaflets only cover the upper half of the picture. The lower one is for stems.
    let ours=f==STRAWBERRY && v>0.49;
    var place=vec3f(0.0);
    if ours {
        place=on_leaflet(uv);
        v=place.x;
        half=place.y;
        main=0.8*abs(u-0.5)/(0.89*0.45*LEAFLET_HALF);
        thick=1.0-0.62*v;
    }
    if palmate {
        let lobe=5.0*u-2.5;
        half=2.0*abs(lobe-round(lobe));
        main=1.7*half*v;
        thick=2.3-0.9*v;
    }
    let rib=exp(-power(main/(0.03*thick),1.5));

    // Side veins leave each main vein at an angle and run out to the margin.
    let pairs=venation();
    var branch=pairs.x*(v-pairs.y*half*(0.8+0.42*half))+select(0.0,0.37,u<0.5)+0.16*mottle;
    if ours {branch=place.z;}
    if palmate {branch=6.2*v*(cos(0.52*half)-1.1*sin(0.52*half))+0.1*mottle;}
    let off=abs(branch-round(branch));
    let vein=exp(-power(off/(0.046*(1.25-0.75*half)),1.4))*(1.0-0.35*half);
    let twig=0.5*exp(-power(abs(cos(PI*(2.5*branch+half*select(9.0,5.0,palmate)+0.3*detail)))/0.12,2.0));

    // The smallest veins, around cells. The blade bulges between veins that sit in shallow furrows.
    let cell=cells(uv,select(26u,54u,palmate),select(34u,15u,palmate));
    let web=max(max(vein,0.4*(1.0-smooth_step(4.2*cell))),0.62*twig);
    let bulge=(1.0-(1.0-2.0*off)*(1.0-2.0*off))*(0.35+0.65*smooth_step(2.2*cell));

    // Pale patches along the main veins of some gourds, and small yellow spots.
    var silver=0.0;
    if f==COURGETTE {silver=0.3*smooth_step(4.5*soft(flat,23u,25u))*saturate(1.3-1.7*half);}
    if f==WATERMELON {silver=0.16*saturate(1.0-2.6*half);}
    let tender=f==CABBAGE || f==LETTUCE;
    let spot=select(power(noise(flat,47u,43u),9.0),0.0,tender);

    let waxy=f==CABBAGE || f==RAPESEED || f==PEA;
    let warm=(0.03*detail+0.05*mottle)*select(1.0,0.4,tender)+0.05*max(web,rib)+0.12*spot;
    return finish(0.78+0.15*mottle+0.05*grain+0.05*detail+0.09*bulge+0.08*web+0.2*vein+0.27*rib+silver-0.24*spot,warm,
        0.052*bulge-0.022*web-0.035*rib+0.009*grain+0.01*detail,
        select(0.3,0.2,waxy)+0.48*p.roughness+0.07*detail-0.05*bulge+0.08*web);
}

// Petals -----------------------------------------------------------------------------------

// Fine furrows that run out to the tip.
fn petal_finish(uv:vec2f) -> Finish {
    let furrow=soft(uv,26u,2u);
    let fine=soft(uv,92u,4u);
    let keel=exp(-34.0*abs(uv.x-0.36))+exp(-34.0*abs(uv.x-0.64));
    return finish(0.9+0.13*furrow+0.09*fine-0.06*keel,0.03*furrow,0.034*furrow+0.012*fine-0.03*keel,
        0.5+0.35*p.roughness);
}

// Fruit and roots --------------------------------------------------------------------------

fn skin_finish(uv:vec2f) -> Finish {
    let grain=soft(uv,161u,132u);
    let mottle=soft(uv,7u,9u);
    let detail=soft(uv,39u,44u);
    let flecks=power(noise(uv,73u,97u),7.0);
    let warm=0.03*mottle;
    switch p.crop_form {
        case WATERMELON:{return melon_finish(uv,grain,mottle,detail);}
        case STRAWBERRY:{return berry_finish(uv,grain,mottle);}
        // A pale net and flecks over soft streaks.
        case PUMPKIN:{
            let streak=soft(uv,26u,3u);
            let net=power(1.0-abs(2.0*noise(uv,31u,27u)-1.0),12.0);
            return Finish(0.9+0.12*mottle+0.13*streak+0.2*flecks+0.04*grain,0.05*streak,
                0.02*streak+0.014*net+0.012*flecks+0.005*grain,0.34+0.26*p.roughness+0.12*net,
                vec3f(1.0,1.0+0.1*net,1.0+0.32*net+0.5*flecks));
        }
        case CUCUMBER,COURGETTE:{
            let lines=soft(uv,22u,2u);
            let wart=select(0.0,1.8*power(noise(uv,21u,25u),5.0),p.crop_form==CUCUMBER);
            return finish(0.84+0.2*lines+0.1*mottle+0.5*flecks+0.13*wart+0.05*grain,warm,
                0.07*wart+0.008*lines+0.006*flecks,0.3+0.3*p.roughness);
        }
        // Papery layers with dark lines, torn in places.
        case ONION:{
            let vein=soft(uv,17u,1u);
            let line=power(abs(cos(PI*(13.0*uv.x+0.3*vein))),22.0);
            let torn=smooth_step(9.0*(noise(uv,6u,5u)-0.62));
            return finish(0.92+0.2*vein-0.2*line+0.1*torn+0.03*grain,warm,-0.02*line+0.02*torn+0.01*vein,
                0.3+0.25*p.roughness+0.15*torn);
        }
        // Rings and cracks around a root.
        case BEET,CARROT,RADISH:{
            let ring=soft(uv,5u,46u);
            let crack=smooth_step(8.0*(noise(uv,9u,70u)-0.7));
            let smoother=p.crop_form==RADISH;
            let rough=select(1.0,0.35,smoother);
            return finish(0.93+rough*(0.15*ring-0.24*crack)+0.09*mottle+0.05*grain,warm,
                rough*(0.018*ring-0.024*crack)+0.005*grain,select(0.42,0.24,smoother)+0.35*p.roughness);
        }
        case EGGPLANT,PEPPER,TOMATO:{
            return finish(0.95+0.07*mottle+0.02*grain+0.05*flecks,warm,0.003*detail,0.12+0.2*p.roughness+0.05*mottle);
        }
        // Husks and pods: lengthwise nerves with a little fuzz.
        default:{
            let nerve=soft(uv,19u,3u);
            return finish(0.91+0.18*nerve+0.08*mottle+0.06*grain,warm,0.022*nerve+0.008*grain,0.4+0.42*p.roughness);
        }
    }
}

// Jagged dark bands with feathered edges over a finely netted pale ground.
fn melon_finish(uv:vec2f,grain:f32,mottle:f32,detail:f32) -> Finish {
    let jag=0.62*soft(uv,18u,17u)+0.42*soft(uv,42u,41u)+0.22*soft(uv,104u,96u);
    let wide=0.47+0.24*soft(uv,12u,5u);
    let band=2.0*abs(fract(10.0*uv.x+0.62*jag)-0.5);
    let dark=smooth_step(5.0*(wide-band)+0.5);
    let net=power(abs(cos(PI*(66.0*uv.x+1.6*jag+0.8*detail))),14.0)*(1.0-dark);
    return Finish(0.92+0.11*mottle+0.05*grain-0.17*net,0.03*mottle,0.004*detail,
        0.36+0.26*p.roughness+0.05*detail+0.08*(1.0-dark),1.0-dark*vec3f(0.7,0.52,0.6));
}

// Seeds in dimples, in rows that are shifted by half a step. The red of the flesh multiplies them.
fn berry_finish(uv:vec2f,grain:f32,mottle:f32) -> Finish {
    let row=9.0*uv.y;
    let j=floor(row);
    let x=(fract(3.0*uv.x+0.5*(j%2.0))-0.5)*1.25*max(0.2,sin(PI*uv.y));
    let y=row-j-0.5;
    let seed=smooth_step(24.0*(0.1-length(vec2f(1.25*x,0.52*y))));
    let pit=smooth_step(4.0*(0.34-length(vec2f(x,0.62*y))));
    return Finish(0.92-0.2*pit*(1.0-seed)+0.05*mottle+0.03*grain,0.03*mottle,0.05*seed-0.055*pit,
        0.2+0.2*p.roughness+0.2*seed,vec3f(1.0,1.0+3.4*seed,1.0+0.9*seed));
}
