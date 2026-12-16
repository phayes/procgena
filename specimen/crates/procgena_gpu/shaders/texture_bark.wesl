// Periodic treatments from ProcThreeTree's bark-patterns.js.
import package::flora_bark::{bark_fields, sample_bark, BarkSample, structure_period, cut, ridge, finish_bark};
import package::flora_paint_common::{p, Texel, noise, cells, PI};

// Texture recipes and species use the same sculpted fields.
fn treatment()->u32 {return select(p.pattern,p.bark_type,p.pattern==0u);}

struct Fractures {
    across:f32, along:f32, forks:f32, width:f32, checks:f32, rough:f32,
}
fn fracture_profile(kind:u32)->Fractures {
    switch kind {
        case 25u:{return Fractures(16.0,6.0,23.0,0.245,0.28,0.93);}
        case 26u:{return Fractures(10.0,7.0,23.0,0.235,0.91,1.22);}
        case 35u:{return Fractures(13.0,5.0,16.0,0.29,0.24,0.83);}
        case 32u:{return Fractures(13.0,5.0,32.0,0.29,0.64,1.8);}
        case 31u:{return Fractures(17.0,3.0,34.0,0.19,0.24,0.83);}
        default:{return Fractures(14.0,7.0,32.0,0.235,0.88,1.22);}
    }
}
fn fractured(base: BarkSample) -> BarkSample {
    var s = base;
    let kind=treatment();
    let diamond=kind==35u;
    let block=kind==26u;
    let shag=kind==31u;
    let net=kind==25u || diamond;
    let profile=fracture_profile(kind);
    let columns=structure_period(profile.across);
    let rows=structure_period(profile.along);
    let forks=structure_period(profile.forks);
    let rough=profile.rough;
    let checks=profile.checks;
    let pos = s.position;
    let splinter = noise(pos, 83u, 14u) - 0.5;
    let ragged = rough * (0.15 * s.chip + 0.078 * s.grit + 0.16 * splinter);
    let bend = noise(pos, columns, rows) - 0.5;
    let lean = select(select(0.0,2.0*pos.y,net),3.0*pos.y,diamond);
    let axis = pos.x * f32(columns) + 0.94 * bend + ragged + lean + 0.33 * s.grain;
    let gap = abs(axis - round(axis));
    let width = profile.width
        * (1.13 + 0.78 * s.grain + 0.52 * s.chip + 0.6 * splinter);
    let opening = saturate(0.78 + 1.55 * (s.face - 0.5) + 0.75 * s.chip);
    let seam = cut(gap, width) * opening;
    let lip = cut(gap - width, width) * opening;
    let fork = pos.x * f32(forks) - lean + 1.54 * s.grain - 0.83 * bend + ragged;
    let branch = cut(ridge(fork), select(0.41,0.53,diamond))
        * saturate(select(0.54, 0.8, net) - 1.23 * (s.face - 0.5) + 0.62 * s.chip);
    let transverse = noise(pos + vec2f(0.0, 0.016 * bend), columns, select(32u,19u,block))
        + 0.097 * s.grit + 0.09 * splinter;
    let check = cut(transverse - 0.48, select(0.105,0.15,block))
        * saturate(select(0.64,0.82,block) + 1.08 * s.chip - 0.63 * s.grain);
    let split = max(max(seam, select(0.63, 0.97, net) * branch), checks * check);
    let chips = cut(splinter + 0.19 * s.grit, 0.127) * saturate(0.5 + s.grain + s.chip);
    s.groove = saturate(2.0 * p.cracks * saturate(split + select(0.2,0.42,kind==32u)*chips));
    let lift = select(0.18,0.43,shag)*lip + 0.23 * splinter + 0.19 * bend + 0.17 * rough * s.chip;
    s.relief = s.scar + lift + 0.18 * (s.face - 0.5) - 0.64 * s.groove;
    s.stain = 0.17 * s.grain + 0.12 * s.drift + 0.12 * splinter
        + select(0.0,0.23*(transverse-0.5),block);
    s.fleck = select(check*checks,lip,shag);
    return s;
}

fn field_noise(pos: vec2f, w: f32, h: f32) -> f32 {
    return noise(pos, structure_period(w), structure_period(h));
}

fn bark_structure(uv: vec2f) -> BarkSample {
    var s = bark_fields(uv);
    let pos = s.position;
    var channel = 0.0;
    var lift = 0.0;
    let kind=treatment();
    switch kind {
        case 19u,36u,39u,40u: {
            let iron=kind==40u;
            let box_bark=kind==36u;
            let stringy=kind==39u;
            let w=select(select(31.0,23.0,box_bark),17.0,iron);
            let h=select(select(3.0,8.0,box_bark),4.0,iron);
            let seam=cells(pos,structure_period(w),structure_period(h));
            let fibres=field_noise(pos+vec2f(0.002*s.grit,0.0),select(64.0,118.0,stringy),select(9.0,4.0,stringy));
            let tear=cut(ridge(3.0*pos.y+0.5*s.grain+0.1*s.chip),0.18);
            channel=cut(seam,select(select(0.2,0.24,box_bark),0.38,iron));
            if iron {
                channel=saturate(channel+0.3*cut(fibres-0.41,0.18)+0.26*tear);
                lift=0.26*s.face+0.12*s.chip;
                s.stain=-0.16+0.2*s.grain;
            } else if box_bark {
                channel=max(channel,0.65*tear);
                lift=0.16*s.chip+0.12*fibres;
                s.stain=0.1*s.grain+0.11*s.face;
            } else {
                let loose=cut(fibres-0.53,select(0.24,0.12,stringy));
                lift=select(0.29,0.49,stringy)*(fibres-0.5)+0.09*s.face;
                channel=saturate(channel*select(0.35,0.62,stringy)+0.37*loose);
                s.stain=select(0.14*s.face,0.31*s.grain+0.22*loose,stringy);
            }
        }
        case 20u: { // Fine grain
            let crack = cells(pos, structure_period(28.0), structure_period(9.0));
            let slit = field_noise(uv + vec2f(0.0, 0.01 * s.grain), 28.0, 118.0);
            let dash = saturate((slit - 0.78) * 8.0);
            channel = 0.39 * cut(crack, 0.16) * saturate(0.58 + 0.93 * s.drift) + 0.19 * dash;
            lift = 0.09 * s.grain + 0.051 * s.chip;
            s.stain = -0.2 * dash + 0.12 * s.grain + 0.19 * (s.face - 0.5);
        }
        case 21u, 28u, 29u: { // Banded
            let q = uv + vec2f(0.0, 0.016 * s.drift + 0.006 * s.grain + 0.002 * s.grit);
            let mark = field_noise(q, 21.0, 109.0);
            let dash = saturate((mark + 0.039 * s.grit - 0.703) * 9.0);
            let lip = cut(mark - 0.694, 0.091);
            let stripe = field_noise(q, 3.0, 31.0) - 0.5;
            channel = 0.38 * dash;
            let strength = 2.0 * p.cracks;
            lift = strength * 0.13 * lip + 0.12 * stripe + 0.06 * s.grain;
            s.stain = mix(0.55, 0.136, saturate(strength)) * stripe + strength * (0.17 * lip - 0.26 * dash);
            s.fleck = strength * lip;
        }
        case 22u: { // Four stages of peeling bark
            let flake = field_noise(pos, 26.0, 19.0) - 0.5;
            let age = field_noise(pos, 9.0, 6.0) + 0.21 * s.chip + 0.12 * s.grit + 0.34 * flake;
            let stage = saturate(age) * 3.99;
            let lip = cut(ridge(stage), 0.22);
            s.fleck = floor(stage) / 3.0;
            channel = 0.133 * lip;
            lift = 0.129 * s.fleck + 0.065 * lip;
            s.stain = 0.24 * (s.fleck - 0.5) + 0.12 * s.drift;
        }
        case 23u, 24u, 43u: { // Smooth and lenticel
            let q = pos + vec2f(0.0, -0.048 * s.grain - 0.012 * s.chip + 0.01 * s.drift);
            let lines = field_noise(q, select(24.0,10.0,kind==43u), 90.0);
            let pore = saturate((lines + 0.08 * s.grit - 0.7) * 8.0);
            let rim = cut(lines - 0.7, 0.092);
            let strength = select(select(1.0,0.68,kind==43u),0.17,kind==23u);
            lift = strength * (0.1 * rim + 0.071 * noise(q, 6u, structure_period(148.0)))
                + 0.065 * s.grain;
            channel = 0.46 * pore * strength;
            s.stain = 0.12 * s.drift - 0.22 * pore * strength;
        }
        case 25u, 26u, 31u, 32u, 35u, 44u: { return fractured(s); }
        case 30u,33u,34u,37u,38u,41u,42u:{
            let sheet=kind==30u;
            let long_strip=kind==37u || kind==41u;
            let pale=kind==42u;
            let lace=kind==38u;
            var pattern=field_noise(pos,select(select(8.0,6.0,sheet),21.0,long_strip),
                select(select(7.0,14.0,sheet),3.0,long_strip))+0.18*s.chip+0.07*s.grit;
            if lace {pattern=cells(pos,structure_period(9.0),structure_period(6.0))*0.48+0.3*s.face+0.14*s.grain;}
            let terrace=pattern*select(select(4.0,3.0,sheet),6.0,lace);
            let boundary=cut(ridge(terrace),select(0.2,0.37,sheet));
            let layer=saturate((floor(terrace)+0.5)/4.0);
            channel=boundary*select(select(0.115,0.39,long_strip),0.54,sheet);
            lift=select(select(0.062,0.18,long_strip),0.3,sheet)*layer+0.12*cut(ridge(terrace)-0.27,0.2);
            s.stain=(layer-0.45)*select(select(1.12,0.87,long_strip),0.32,pale);
            s.fleck=1.0-layer;
            if pale {
                let line=pos.x+0.32*sin(2.0*PI*pos.y)+0.085*sin(6.0*PI*pos.y)+0.4*s.grain;
                let track=cut(ridge(line),0.1)*saturate((noise(pos,structure_period(9.0),4u)-0.62)*10.0);
                s.stain-=track*0.73;
                channel+=track*0.24;
            }
        }
        default: { // Horizontal
            let line = field_noise(pos + vec2f(0.0, 0.012 * s.drift), 9.0, 57.0) + 0.09 * s.grit;
            channel = 0.74 * cut(line - 0.52, 0.16) * saturate(0.52 + 1.68 * s.grain + s.chip);
            lift = 0.085 * s.grain + 0.14 * s.chip;
            s.stain = 0.21 * s.drift - 0.13 * channel;
        }
    }
    s.groove = saturate(2.0 * p.cracks * channel);
    s.relief = s.scar + lift - 0.56 * s.groove + 0.1 * (s.face - 0.5);
    return s;
}

fn paint_bark_finish(uv: vec2f) -> Texel {
    let pixel = vec2u(fract(uv) * f32(p.size));
    return finish_bark(pixel, uv, bark_structure(uv));
}


// The same profile displaces trunk vertices and supplies the normal map.
fn relief(uv:vec2f)->f32 {
    if (p.pattern==0u && p.bark_type>=19u) || (p.pattern>=19u && p.pattern<=27u) {return bark_structure(uv).relief;}
    return sample_bark(uv).relief;
}
