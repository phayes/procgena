// TreeGen nature/texture.js. Nature plants share four opaque tiles.
// Their colours come from the mesh and the maps supply relief and grain.
import package::flora_paint_common::{p, Texel, PI, noise, cells, rand};

// The bit of `p.traits` for plants with the toothed or lobed leaves of `flora_leaf_halves.wesl`.
const FOLDED_LEAVES: u32 = 134217728u;
// The bit of `p.traits` for plants whose stems hide under small overlapping leaves.
const SCALE_STEMS: u32 = 2147483648u;

// Bits of `p.tissue`, as in flora_maps/profile.rs. Waxy skins, fleshy leaves and orchid petals
// have only a faint fine grain, and the petals of satin plants fainter pleats than others.
const WAXY:u32=1u;
const SATIN:u32=2u;
// Large leaves with strong side veins, leaves whose lobes each have the whole tile, and glossy
// leaves.
const BROAD:u32=4u;
const DIVIDED:u32=8u;
const GLOSSY:u32=16u;
// Living stones, whose faces have dark channels, sea lettuce, and orchids with dark spots.
const STONES:u32=32u;
const LETTUCE:u32=64u;
const FRECKLED:u32=128u;
// Cushions of close packed woolly rosettes.
const WOOLLY:u32=256u;
fn is(bit:u32)->bool {return (p.tissue&bit)!=0u;}

// Rosettes along each side of the tile.
const ROSETTES:i32=30;
// The brightness and height of close packed rosettes, soft tufts with a slightly darker heart.
fn rosettes(uv:vec2f)->vec2f {
    let across=ROSETTES+2;
    let at=uv*f32(ROSETTES)+1.0;
    let cell=vec2i(floor(at));

    // The distances to the two nearest hearts.
    var nearest=9.0;
    var second=9.0;
    for(var y=max(0,cell.y-2);y<=min(across-1,cell.y+2);y++) {
        for(var x=max(0,cell.x-2);x<=min(across-1,cell.x+2);x++) {
            let k=u32(2*(y*across+x));
            let stray=0.5*(vec2f(rand(p.seed+29u,k),rand(p.seed+29u,k+1u))-0.5);
            let heart=vec2f(f32(x)+0.5*f32(y%2),f32(y)+0.5)+stray;
            let d=distance(heart,at);
            second=min(second,max(nearest,d));
            nearest=min(nearest,d);
        }
    }

    let seam=min(1.0,(second-nearest)*2.2);
    let pit=max(0.0,1.0-nearest*3.6);
    return vec2f(0.85+0.11*seam-0.09*pit,0.4+0.17*seam-0.07*pit);
}

fn nature_pixel(pixel:vec2u)->Texel {
    let tile=u32(pixel.x>=p.size/2u)+2u*u32(pixel.y>=p.size/2u);
    let uv=fract((vec2f(pixel)+0.5)*2.0/f32(p.size));
    let q=abs(uv.x-0.5)*2.0;
    let grain=noise(uv,89u,101u)-0.5;
    let warp=noise(uv,6u,9u)-0.5;
    let cloud=noise(uv,12u,19u)-0.5;
    var elevation=0.49+0.083*grain+0.15*cloud+0.23*warp;
    var shade=0.943+0.087*cloud+0.072*grain+0.096*warp;
    let waxy=is(WAXY);
    switch tile {
        case 0u:{
            let fibre=noise(uv+vec2f(0.017*warp,0.0),43u,5u);
            let crack=max(0.0,0.35-fibre)*select(1.0,0.6,waxy);
            if waxy {elevation-=0.1*fibre+0.17*warp+0.08*cloud;}
            elevation+=0.24*fibre-0.36*crack;
            shade+=0.11*(fibre-0.55)-crack*0.3;
        }
        case 1u:{
            if is(LETTUCE) {
                let fleck=noise(uv,42u,41u)-0.5;
                elevation+=0.13*fleck;
                shade+=0.11*fleck+0.16*warp;
                break;
            }
            let ribs=f32(6u+p.seed%8u);
            let coord=select(uv.y*ribs-q*0.98-q*q*0.42,uv.x*18.0+0.13*sin(7.0*uv.y),p.parallel_ribs!=0u);
            var rib=exp(-q*58.0)+pow(max(0.0,cos(2.0*PI*coord)),12.0)*0.54;
            // Leaves that fold at their veins have them in their mesh.
            if (p.traits&FOLDED_LEAVES)!=0u {rib=0.0;}
            let network=exp(-cells(uv,27u,33u)*16.0);
            if waxy {elevation-=0.16*warp+0.09*cloud;}
            elevation+=select(select(0.74,0.4,waxy),0.12,is(DIVIDED))*(0.26*rib+0.108*network);
            shade+=p.veins*(0.124*rib+0.047*network-0.032);
            if is(BROAD) {
                let vein=exp(-q*(25.0+36.0*uv.y))+rib*0.67*(1.0-q*0.72)+0.42*network;
                shade+=p.veins*(0.19*vein+0.13*warp-0.054);
                elevation+=select(0.18,0.09,waxy)*vein;
            }
            if (p.traits&FOLDED_LEAVES)!=0u {elevation=mix(0.5,elevation,0.4);}
        }
        case 2u:{
            let soft=select(1.0,0.35,is(SATIN));
            let pleat=sin(uv.x*95.0+5.0*uv.y+warp)*select(soft,0.1,waxy);
            if waxy {
                elevation-=0.17*warp+0.11*cloud;
                shade+=0.045-0.06*warp;
            }
            elevation+=pleat*0.097+grain*select(0.07*soft,0.012,waxy);
            shade+=0.045*pleat-0.048*pow(1.0-uv.y,3.0);
            if is(FRECKLED) {
                let freckles=max(0.0,noise(uv,34u,31u)-0.61)*pow(1.0-uv.y,2.0);
                shade-=freckles*0.4;
            }
        }
        default:{
            if is(STONES) {
                let channel=cells(uv+vec2f(0.019*cloud,0.0),28u,9u);
                let dark=min(1.0,4.0*channel)*saturate((uv.y-0.53)*6.0);
                shade+=0.11*cloud-dark*(0.33-0.18*grain);
                elevation-=0.054*dark;
            } else if is(WOOLLY) {
                let wool=rosettes(uv+vec2f(0.012*cloud,0.012*warp));
                shade=wool.x+0.16*grain;
                elevation=wool.y+0.16*grain;
            } else if waxy {
                elevation=0.5+0.06*grain+0.04*cloud;
                shade=0.97+0.05*grain+0.05*cloud;
            } else if (p.traits&SCALE_STEMS)!=0u {
                // Rows of scales, each row moved by half a scale, with a pale rounded rim.
                let row=uv.y*12.0;
                let y=fract(row);
                let x=abs((fract(uv.x*2.0+0.5*(floor(row)%2.0))-0.5)*2.0);
                let edge=0.25+0.6*(1.0-x*x);
                let rim=max(0.0,1.0-abs(y-edge)*7.0);
                shade+=0.34*y-0.12-0.62*rim*select(-0.35,1.0,y>edge);
                elevation=0.45+0.3*(1.0-y)+0.12*grain-0.25*rim;
            } else {
                elevation+=0.22*grain;
                shade+=0.11*grain;
            }
        }
    }
    let height=saturate(0.5+(elevation-0.5)*(p.veins/0.74));
    let pigment=vec4f(shade,shade+0.015*cloud,shade-0.02*warp,1.0);
    let gloss=select(0.0,0.24,is(GLOSSY) && tile==1u);
    let orm=vec3f((205.0+height*55.0)/255.0,max(0.16,p.roughness-gloss+0.082*grain+0.11*cloud),0.0);
    return Texel(saturate(pigment),saturate(orm),height);
}
