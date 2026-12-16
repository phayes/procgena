import package::flora_paint_common::{p, Texel, rand, surface_noise, cells};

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
            let step_height=clamp(d*350.0,-1.0,1.0)*(1.0-smoothstep(0.0,0.31,abs(d)));
            result+=taper*vec3f(step_height-0.42*broken-0.32*seam,seam,broken);
        }
    }
    return result;
}

fn paint_cliff(uv:vec2f)->Texel {
    let bend=vec2f(surface_noise(uv,13.0),surface_noise(uv+0.28,14.0));
    let grit=vec2f(surface_noise(uv,83.0),surface_noise(uv+0.31,97.0));
    let dust=vec2f(surface_noise(uv,343.0),surface_noise(uv+0.36,491.0));
    let q=uv+p.groove_scale*(0.013*bend+0.006*grit+0.002*dust);
    let fault=slips(q,2.0,732u);
    let joint=slips(q+0.005*bend,5.0,1732u);
    let flakes=slips(q+0.004*grit,14.0,2732u);
    let chips=slips(q+0.003*dust,39.0,5232u);
    // Intact rock bridges sections of the fault. Smaller lateral cracks
    // follow angular flake boundaries in the more eroded patches.
    let intact=surface_noise(q,9.0)+0.45*bend.y+0.24*grit.y;
    let fracture=0.36+0.80*smoothstep(-0.32,0.26,intact);
    let main_cut=fracture*(1.55*fault+0.73*joint);
    let split=p.cracks*(main_cut+0.39*flakes+0.19*chips);
    let count=max(3u,u32(round(32.0/p.groove_scale)));
    let gap=cells(q+0.005*bend,count,count);
    let damage=smoothstep(0.03,0.39,split.z+0.18*grit.y);
    let spall=smoothstep(0.09,0.47,bend.y+0.51*grit.x+0.36*damage);
    let edge=spall*exp(-16.0*gap);
    // Confine flaking to weathered pockets and the shoulders of faults.
    // Hairline seams can continue across the intact planes.
    let pocket=smoothstep(0.06,0.45,surface_noise(q+0.36,8.0)+0.37*damage);
    let shelf=pocket*(smoothstep(-0.09,0.27,flakes.x+0.43*chips.x+0.24*grit.x+0.48*bend.y)-0.4);
    let plane=p.cracks*main_cut.x;
    let relief=plane+mix(0.23,0.81,pocket)*(split.x-plane);
    let line=saturate(2.8*split.y+0.26*split.z+0.38*edge);
    let block=surface_noise(q+0.16,3.0)+0.58*surface_noise(q,6.0);
    let slab=bend.x+0.53*surface_noise(q,27.0)+0.27*surface_noise(q,53.0);
    let fragments=surface_noise(q,177.0)+0.62*grit.y+0.65*dust.y;
    let pits=smoothstep(0.29,0.61,fragments+0.38*bend.y);
    let h=0.51+0.92*block+0.23*slab+0.275*relief+0.059*shelf-0.034*edge
        +p.grain*(0.058*fragments+0.047*dust.x)-0.11*p.scars*pits;
    let stain=0.64*surface_noise(q+0.25,7.0)+0.58*surface_noise(q+0.32,3.0)+0.42*bend.y+0.23*grit.x;
    let exposed=smoothstep(0.03,0.54,stain+0.32*block+0.25*fragments+0.78*relief+0.22*shelf+p.coverage-0.27);
    let fleck=smoothstep(0.61,0.82,grit.x+0.64*dust.x+0.56*stain);
    let oxide=smoothstep(0.09,0.47,-stain+0.42*grit.x-0.62*relief);
    let rust=p.bark*vec3f(1.09,1.0,0.91);
    let rock=mix(mix(p.bark,rust,p.weathering*oxide),p.accent,exposed*p.weathering);
    // Freshly broken facets expose pale minerals, while oxide and
    // debris collect on the downthrown side of the same break.
    let shoulder=saturate(1.7*split.z+0.34*pocket);
    let facet=0.52*flakes.x+0.69*chips.x+0.24*grit.x+0.13*fragments;
    let fresh=smoothstep(0.15,0.32,facet+0.23*plane)*(0.22+0.78*shoulder);
    let debris=smoothstep(0.08,0.39,-plane)*smoothstep(-0.08,0.32,-facet+0.32*bend.x+0.19*fragments);
    let mineral=mix(rock,p.accent,fresh*0.65);
    let stone=mix(mineral,p.highlight,fleck*sqrt(p.lichen));
    let tone=0.051*(h-0.5)+0.056*slab+0.026*stain-0.19*line+0.032*shelf+0.051*relief
        +0.091*fresh-0.094*debris+0.061*shoulder*clamp(facet,-0.55,0.55)
        +p.grain*(0.117*fragments+0.18*dust.x)-0.24*p.scars*pits;
    let rough=p.roughness-0.074*block-0.079*slab-0.035*shelf+0.16*line+0.077*dust.y-0.045*exposed;
    let ao=0.978-0.40*line-0.048*split.z-0.07*p.scars*pits;
    return Texel(vec4f(saturate(stone+p.contrast*tone),1.0),vec3f(saturate(ao),saturate(rough),0.0),h*p.ridges);
}
