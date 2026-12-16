import package::flora_paint_common::{p, Texel, rand, surface_noise};

// Each discontinuity has a finite strike length. Uplift fades into
// the parent rock at the ends and on either side of the slip plane.
// Return displacement, fissure darkness and width of the crushed zone.
fn slips(uv:vec2f, frequency:f32, salt:u32)->vec3f {
    let n=max(2,i32(round(frequency/p.groove_scale)));
    let at=fract(uv)*f32(n);
    var result=vec3f(0.0);
    for(var y=-1;y<=1;y++){
        for(var x=-1;x<=1;x++){
            let offset=vec2i(x,y);
            let cell=(vec2i(at)+offset+vec2i(n))%vec2i(n);
            let k=u32(cell.x+cell.y*n)*5u+salt;
            let center=vec2f(rand(p.seed,k),rand(p.seed,k+1u));
            let delta=fract(at)-vec2f(offset)-center;
            let theta=rand(p.seed,k+2u)*6.2831853;
            let axis=normalize(vec2f(cos(theta),sin(theta)*p.aspect));
            let along=dot(delta,axis);
            let d=dot(delta,vec2f(-axis.y,axis.x));
            let strength=0.38+0.76*rand(p.seed,k+3u);
            let taper=strength*(1.0-smoothstep(0.20,0.51+0.34*rand(p.seed,k+4u),abs(along)));
            let broken=exp(-15.0*abs(d));
            let seam=exp(-abs(d)*410.0/sqrt(frequency));
            // The rock rolls over some faults while others have a steep scarp.
            let width=0.012+0.101*rand(p.seed+1u,k);
            let step_height=clamp(d/width,-1.0,1.0)*(1.0-smoothstep(0.0,0.41,abs(d)));
            result+=taper*vec3f(step_height-0.53*broken-0.19*seam,seam,broken);
        }
    }
    return result;
}

// Neighbouring fragments tilt and settle independently. Only their
// difference in level produces a step at a shared boundary.
fn fragments_at(uv:vec2f,frequency:f32,salt:u32)->vec2f {
    let n=max(2,i32(round(frequency/p.groove_scale)));
    let at=fract(uv)*f32(n);
    var near=vec2f(8.0,0.0);
    var next=near;
    for(var y=-1;y<=1;y++){
        for(var x=-1;x<=1;x++){
            let offset=vec2i(x,y);
            let cell=(vec2i(at)+offset+vec2i(n))%vec2i(n);
            let k=u32(cell.x+cell.y*n)*3u+salt;
            let center=vec2f(rand(p.seed,k),rand(p.seed,k+1u));
            let delta=fract(at)-vec2f(offset)-center;
            let slope=2.0*center-1.0;
            let site=vec2f(dot(delta,delta),rand(p.seed,k+2u)-0.5+dot(delta,slope));
            next=select(next,site,site.x<next.x);
            next=select(next,near,site.x<near.x);
            near=select(near,site,site.x<near.x);
        }
    }
    let gap=next.x-near.x;
    let drop=abs(near.y-next.y);
    let height=mix(0.5*(near.y+next.y),near.y,smoothstep(0.0,0.15,gap));
    return vec2f(height,drop*exp(-22.0*gap));
}

fn paint_cliff(uv:vec2f)->Texel {
    let bend=vec2f(surface_noise(uv,13.0),surface_noise(uv+0.28,14.0));
    let grit=vec2f(surface_noise(uv,83.0),surface_noise(uv+0.31,97.0));
    let dust=vec2f(surface_noise(uv,343.0),surface_noise(uv+0.36,491.0));
    let q=uv+p.groove_scale*(0.012*bend+0.004*grit+0.0018*dust);
    let fault=slips(q,2.0,732u);
    let joint=slips(q+0.005*p.groove_scale*bend,5.0,1732u);
    let flakes=slips(q+0.004*p.groove_scale*grit,14.0,2732u);
    let chips=slips(q+0.003*p.groove_scale*dust,39.0,5232u);

    // Intact rock bridges sections of the fault. Smaller lateral cracks
    // follow angular flake boundaries in the more eroded patches.
    let intact=surface_noise(q,9.0)+0.45*bend.y+0.24*grit.y;
    let fracture=0.36+0.80*smoothstep(-0.32,0.26,intact);
    let main_cut=fracture*(1.22*fault+0.82*joint);
    let split=p.cracks*(main_cut+0.44*flakes+0.26*chips);
    let blocks=fragments_at(q+0.004*p.groove_scale*bend,8.0,2019u);
    let rubble=fragments_at(q+0.002*p.groove_scale*grit,29.0,5669u);
    let damage=smoothstep(0.03,0.39,split.z+0.18*grit.y);
    let spall=smoothstep(0.09,0.47,bend.y+0.51*grit.x+0.36*damage);
    let edge=(0.33+0.67*spall)*(1.24*blocks.y+0.72*rubble.y);

    // Confine flaking to weathered pockets and the shoulders of faults.
    // Hairline seams can continue across the intact planes.
    let pocket=smoothstep(-0.17,0.46,surface_noise(q+0.36,8.0)+0.37*damage);
    let shelf=pocket*(smoothstep(-0.09,0.27,flakes.x+0.43*chips.x+0.24*grit.x+0.48*bend.y)-0.4);
    let plane=p.cracks*main_cut.x;
    let relief=plane+mix(0.38,0.84,pocket)*(split.x-plane);
    let line=saturate(1.79*split.y+0.31*split.z+1.04*edge);
    let block=surface_noise(q+0.16,3.0)+0.58*surface_noise(q,6.0);
    let slab=bend.x+0.53*surface_noise(q,27.0)+0.27*surface_noise(q,53.0);
    let fragments=surface_noise(q,177.0)+0.62*grit.y+0.65*dust.y;
    let pits=smoothstep(0.29,0.61,fragments+0.38*bend.y);
    // Large blocks carry smaller chips. Both project farther in eroded areas.
    let heave=(0.54+0.73*pocket)*(0.199*blocks.x+0.076*rubble.x);
    let h=0.528+0.92*block+0.21*slab+0.221*relief+0.060*shelf-0.037*edge+heave
        +p.grain*(0.046*fragments+0.027*dust.x)-0.089*p.scars*pits;

    let stain=0.64*surface_noise(q+0.25,7.0)+0.58*surface_noise(q+0.32,3.0)+0.42*bend.y+0.39*grit.x;
    let exposed=smoothstep(0.03,0.54,stain+0.32*block+0.25*fragments+0.16*relief+0.28*shelf+0.84*heave+p.coverage-0.27);
    let fleck=smoothstep(0.56,0.79,grit.x+0.89*dust.x-0.57*stain);
    let oxide=smoothstep(0.09,0.44,-stain+0.44*grit.x-0.24*relief);
    let rust=p.bark*vec3f(1.073,0.985,0.865);
    let rock=mix(mix(p.bark,rust,p.weathering*oxide),p.accent,exposed*p.weathering);

    // Freshly broken facets expose pale minerals, while oxide and
    // debris collect on the downthrown side of the same break.
    let shoulder=saturate(1.7*split.z+0.34*pocket);
    let facet=0.52*flakes.x+0.69*chips.x+0.24*grit.x+0.13*fragments;
    let fresh=smoothstep(0.15,0.32,facet+0.23*plane)*(0.18+0.82*shoulder);
    let debris=smoothstep(0.08,0.39,-plane)*smoothstep(-0.08,0.32,-facet+0.32*bend.x+0.19*fragments);
    let mineral=mix(rock,p.accent,fresh*0.31);

    // Weathered patches gather in the streaks of oxide. Fracture dust
    // mutes the warm stone colour at an open edge.
    let crust=smoothstep(0.34,0.72,0.74*grit.x+0.47*fragments-0.67*stain);
    let stone=mix(mineral,p.highlight,saturate((0.91*fleck+0.62*crust)*sqrt(p.lichen)));
    let dust_colour=mix(p.bark,p.accent,0.6)*vec3f(0.72,0.79,0.85);
    let tone=0.005*(h-0.5)+0.042*slab+0.024*stain-0.156*line+0.028*shelf+0.015*relief
        +0.030*fresh-0.040*debris+0.026*shoulder*clamp(facet,-0.55,0.55)
        +p.grain*(0.138*fragments+0.139*dust.x)-0.21*p.scars*pits;
    let pigment=saturate(mix(stone+p.contrast*tone,dust_colour,0.51*line));
    let rough=p.roughness-0.71*dot(pigment-p.bark,vec3f(0.3,0.6,0.1));
    let ao=0.978-0.48*line-0.058*split.z-0.07*p.scars*pits;
    return Texel(vec4f(pigment,1.0),vec3f(saturate(ao),saturate(rough),0.0),h*p.ridges);
}
