import package::flora_paint_common::{p, Texel, cells, surface_noise, stretched_noise, rand};

struct Fracture {
    edge:f32,
    corner:f32,
    lift:f32,
}

// The closest site sets the slab level. The next two mark its cracked
// edges and the corners where three slabs meet.
fn sample_fracture(uv:vec2f,n:u32)->Fracture {
    let dim=vec2i(i32(n));
    let at=fract(uv)*vec2f(dim);
    var nearest=8.0;
    var second=8.0;
    var third=8.0;
    var lift=0.0;
    for (var y=-1;y<=1;y++) {
        for (var x=-1;x<=1;x++) {
            let offset=vec2i(x,y);
            let cell=(vec2i(at)+offset+dim)%dim;
            let k=u32(cell.y)*256u+u32(cell.x);
            let xy=vec2f(rand(p.seed+13u,k),rand(p.seed+13u,(k+8117u)&65535u));
            let delta=vec2f(offset)+xy-fract(at);
            let d=dot(delta,delta);
            third=min(third,max(second,d));
            second=min(second,max(nearest,d));
            lift=select(lift,xy.x-0.5,d<nearest);
            nearest=min(nearest,d);
        }
    }
    let distances=sqrt(vec2f(second,third))-sqrt(nearest);
    return Fracture(distances.x,distances.y,lift);
}

// Dissolved grains leave tapered pits. Keep the full radius within
// the cell so no neighbour search is needed.
fn pit_depth(uv:vec2f, erosion:f32)->f32 {
    let n=max(2u,u32(round(20.0/p.groove_scale)));
    let at=fract(uv)*f32(n);
    let k=(u32(at.y)*n+u32(at.x))*5u;
    let center=0.24+0.52*vec2f(rand(p.seed,k),rand(p.seed,k+1u));
    let d=fract(at)-center;
    let size=0.055+0.112*rand(p.seed,k+2u);
    let shear=0.88*(rand(p.seed,k+3u)-0.5);
    let shape=vec2f(1.39*(d.x+shear*d.y),d.y);
    let radius=length(shape)/size;
    let strength=smoothstep(0.32,0.95,rand(p.seed,k+4u)+erosion);
    return strength*(1.0-smoothstep(0.22,1.25,radius));
}

fn paint_weathered_marble(uv:vec2f)->Texel {
    // Keep the shear integral so opposite edges join. Disturb the fracture
    // planes by only a few grains, leaving their long runs straight.
    let warp=vec2f(surface_noise(uv,15.0),surface_noise(uv+0.38,17.0))*0.009
        +vec2f(surface_noise(uv,96.0),surface_noise(uv+0.21,93.0))*0.004;
    let q=uv+warp*p.groove_scale;
    let n=max(2u,u32(round(5.0/p.groove_scale)));
    let slab=sample_fracture(q,n);
    let plane=slab.edge;
    let branch=cells(vec2f(q.x-q.y,q.y)+0.27,n+3u,n+1u);
    let crosscut=cells(vec2f(q.x,q.y+q.x)+0.53,n+3u,n);
    let wash=surface_noise(q,6.0);
    let cloud=surface_noise(q+0.26,11.0);
    let grit=surface_noise(q,165.0);
    let count=u32(round(512.0/p.groove_scale));
    let grain_id=vec2u(fract(uv)*f32(count));
    let dust=rand(p.seed,grain_id.y*count+grain_id.x)-0.5;
    let chips=surface_noise(q,54.0)+0.45*grit;
    let wear=p.weathering*smoothstep(-0.40,0.35,cloud+chips*0.48);
    let joint=p.cracks*smoothstep(-0.31,0.30,wash+0.32*cloud+0.28*chips);
    let split=p.scars*smoothstep(-0.13,0.31,surface_noise(q,8.0)+chips*0.34);
    let corner=joint*(1.0-smoothstep(0.093,0.206,slab.corner-0.10*chips+0.016*dust-0.027*grit));
    let width=0.016+0.021*wear+0.021*chips+0.007*dust;
    let cut=joint*(1.0-smoothstep(width*0.46,width+0.016,plane));

    // Change the dominant cleavage direction across mineral patches.
    let direction=smoothstep(-0.21,0.12,surface_noise(q+0.42,4.0));
    let fissure=split*mix(1.0-smoothstep(0.009,0.053,crosscut),
        1.0-smoothstep(0.011,0.054,branch),direction);
    let bevel=joint*(1.0-smoothstep(0.0,0.225,plane+0.026*grit-0.038*chips));
    let broken=saturate(corner+1.7*bevel*fissure);

    let pores=surface_noise(q+0.63,120.0)+0.38*grit;
    let porous=wear*smoothstep(-0.24,0.32,surface_noise(q+0.13,5.0)+0.56*chips);
    let hollow=pit_depth(q+0.0056*p.groove_scale*vec2f(grit,pores),0.62*porous+0.35*chips-0.20);
    let cavity=p.weathering*saturate(2.3*p.scars)*(0.51+0.49*wear)*hollow;
    let pits=porous*smoothstep(0.32,0.71,pores+0.31*chips+0.09*dust);
    let mineral=0.67*chips+0.61*pores-0.24*dust-0.29*grit;
    let stain=p.coverage*(0.28+0.57*wear+0.5*porous)*smoothstep(-0.15,0.65,mineral);

    // Cleavage splits into short parallel slivers around weakened edges.
    let vein=mix(crosscut,branch,direction);
    let splinter=smoothstep(0.05,0.30,bevel+0.58*chips+0.31*cloud)*p.scars
        *(1.0-smoothstep(0.005,0.031,abs(vein-0.084+0.028*grit)));
    let dark=saturate(0.95*cut+1.16*fissure+0.11*bevel+0.57*stain
        +0.93*pits+0.78*broken+1.39*cavity+0.93*splinter);
    let patina=p.weathering*smoothstep(-0.26,0.42,cloud+0.48*mineral+0.24*chips);
    let warm=mix(p.bark,p.highlight,wear*0.74);
    let ochre=p.coverage*smoothstep(-0.19,0.34,surface_noise(q+0.16,9.0)+0.55*chips);
    let earthy=warm-ochre*vec3f(0.084,0.113,0.148);
    let tone=mix(earthy,vec3f(dot(earthy,vec3f(0.3,0.6,0.1))-0.093),0.62*patina);
    let fleck=p.grain*(0.139*grit+0.030*dust-0.073*pores);

    // Mineral grains exposed by weathering leave pale facets and dark rims.
    let grains=u32(round(94.0/p.groove_scale));
    let facet=cells(q+0.19,grains,grains);
    let exposed=p.weathering*saturate(0.13+0.52*patina+0.60*stain+0.74*broken+0.41*bevel);
    let edge=1.0-smoothstep(0.035,0.15,facet+0.12*dust);
    let flake=smoothstep(0.31,0.49,facet+0.46*grit-0.26*pores);

    // Sheets of softer mineral wear away along the local cleavage.
    let strata=surface_noise(q+0.59,31.0);
    let layers=mix(stretched_noise(vec2f(q.y,q.x-q.y)+0.36,28.0,68.0),
        stretched_noise(vec2f(q.x,q.y+q.x)+0.57,25.0,71.0),direction);
    let seam=0.25*layers+0.44*chips+0.24*pores+0.09*dust-0.61*strata;
    let eroded=p.weathering*smoothstep(-0.41,0.33,0.39*cloud+0.38*chips+0.41*pores+0.54*bevel);
    let terrace=eroded*(smoothstep(-0.06,0.09,seam)-0.51);
    let abrasion=p.grain*(0.69*grit+0.40*pores+0.11*dust)*(1.12-0.35*dark);
    let etched=exposed*(0.22*edge-0.19*flake);
    let margin=plane+0.067*grit-0.074*chips;
    let lip=joint*smoothstep(0.0,0.073,margin)*(1.0-smoothstep(0.075,0.194,margin));
    let ledge=lip*(slab.lift+0.17+0.40*chips);
    let level=(slab.lift+0.13)*smoothstep(0.01,0.13,plane)*p.weathering;

    // Powder collects in the deepest cuts and softens the mineral contrast there.
    let variation=fleck+0.042*wash-0.025*cloud-0.035*strata+0.136*terrace+0.15*ledge+0.074*level;
    let rgb=mix(tone,p.accent,saturate(dark+etched))+p.contrast*(0.008+variation*(1.0-0.74*dark*dark));

    // Most hairlines are superficial. Only a few cuts open into deep seams.
    let worn=smoothstep(0.0,0.43,surface_noise(q+0.06,14.0)+0.19*chips+0.16*joint);
    let gash=mix(0.084,1.15,worn)*cut;
    let h=0.54+0.21*wash-0.095*cloud+0.094*surface_noise(q,19.0)-0.02*chips+0.042*level
        -0.127*gash-0.102*bevel-0.036*fissure-0.034*pits-0.184*broken+0.058*ledge-0.050*splinter
        -0.17*cavity+0.016*terrace+0.063*abrasion-0.026*strata;
    let ao=1.0-0.86*gash*joint-0.06*fissure-0.30*pits-0.018*bevel-0.68*broken-cavity-0.15*splinter;
    let rough=saturate(p.roughness+0.03*(wear-0.5)+0.038*ochre+0.175*(dark+etched)
        -0.58*fleck-0.060*terrace-0.031*grit-0.047*ledge+0.010*strata);
    return Texel(vec4f(saturate(rgb),1.0),vec3f(ao,rough,0.0),h*p.ridges);
}
