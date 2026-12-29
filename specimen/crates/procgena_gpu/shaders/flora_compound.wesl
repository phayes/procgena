// Cutouts from TreeGen foliage.js and maps.js. Evaluate the nearest row or
// finger for this texel. All measurements are in the card's own coordinates.
import package::flora_paint_common::{p,PI};
// `vein` is 1 on a pale, raised vein, and below 0 in a dark groove.
struct Sample {inside:bool, vein:f32}
fn arc(t:f32, power:f32)->f32 {return pow(max(0.0,sin(PI*saturate(t))),power);}

// The bit of `p.traits` for leaves with very many small leaflets. Those along each side
// stalk join into one strip, with grooves in place of the gaps between them.
const JOINED: u32 = 268435456u;
const GROOVE: f32 = -1.6;

// Where on its side stalk a strip starts and ends, as fractions of the stalk's length, and
// how many rows of points it has: one more in the middle if the stalk is curved. Keep the
// count in step with `src/flora/sprigs.rs`.
const JOINED_ENDS = vec2f(0.03, 0.98);
fn joined_rows() -> u32 {
    return select(2u, 3u, p.curve > 0.0);
}

fn joined_row(j: u32) -> f32 {
    return mix(JOINED_ENDS.x, JOINED_ENDS.y, f32(j) / f32(joined_rows() - 1u));
}

// Half the width of a strip at fraction `t` of its side stalk, in distances between pairs.
fn joined_width(t: f32) -> f32 {
    var wide = 0.35;
    if (p.traits & 65536u) != 0u && p.pairs == 2.0 {
        wide = 0.2;
    }
    return wide * (1.0 - 0.6 * t);
}

fn on_strip(t: f32, d: f32) -> bool {
    return t > JOINED_ENDS.x && t < JOINED_ENDS.y && d < joined_width(t);
}

fn leaflet(x:f32,v:f32,side:f32,variant:f32)->Sample{
    let pairs=max(1.0,p.pairs);
    let single=pairs==1.0;
    let terminal=p.terminal!=0u;
    let divided=p.pinnae>0.0;
    if (p.traits&65536u)==0u {
        let last=select(0.745,0.69,terminal);
        let start=select(0.13,0.37,single);
        let step=select((last-start)/max(1.0,pairs-1.0),0.46,single);
        let row=(v-start-x*select(0.141,0.28,single)-0.015*x*x)/step+0.045*side;
        let id=clamp(round(row),0.0,pairs-1.0);
        let age=id/max(1.0,pairs-1.0);
        let reach=(0.91-0.28*age*age)*(0.96+0.037*sin(id*29.0+variant+side));
        let t=saturate((x-0.01)/reach);
        let sec=t*p.pinnae+0.14*side;
        let d=abs(row-id);
        let bifoliate=(p.traits&1024u)!=0u;
        let width=select(select(0.42,0.45,divided),0.66,bifoliate)*arc(t,select(0.61,0.34,divided));
        let serration=select(1.0,1.0-0.67*pow(abs(sin(PI*sec)),6.0),divided);
        let base=select(last,0.48,single);
        let mid=terminal && x<select(0.156,0.374,single)*arc((v-base)/(0.97-base),0.65);
        let stalk=x<0.028 && v>0.0 && v<select(select(last+0.026,0.82,terminal),start+0.02,bifoliate);
        let vein=0.78*exp(-d*24.0)+0.35*exp(-abs(sin(PI*sec+3.0*d))*8.0);
        if divided && (p.traits&JOINED)!=0u && !mid && !stalk {
            let groove=pow(abs(sin(PI*sec)),6.0)*smoothstep(0.03,0.08,d);
            return Sample(x>0.01 && on_strip(t,d),mix(vein,GROOVE,groove));
        }
        return Sample(stalk||mid||(x<reach && d<width*serration),select(vein,exp(-x*47.0),mid||stalk));
    }
    if (p.traits&131072u)!=0u {
        let start=select(0.115,0.43,single);
        let pitch=select(0.79/pairs,0.49,single);
        let row=(v-start-x*0.048)/pitch-side*0.046;
        let d=abs(row-clamp(round(row),0.0,pairs-1.0));
        let t=x/(0.84+0.06*sin(2.3*round(row)+side+variant));
        let blade=t<1.0 && d<0.39*arc(t,0.48);
        let tip=terminal && x<0.142*arc((v-0.899)/0.098,0.5);
        let end=select(start+pitch*(pairs-1.0+0.046),0.928,terminal);
        return Sample(blade||tip||(x<0.039 && v<end),select(exp(-d*19.0),exp(-x*43.0),tip));
    }
    let start=select(p.first_pair,0.334,single);
    let end=select(p.last_pair,start,single);
    let pitch=select((end-start)/max(1.0,pairs-1.0),0.45,single);
    let along=(v-start-p.rise*x-0.023*x*x-0.011*x*sin(12.0*v+variant+2.4*side))/pitch-p.stagger*side*0.5;
    let i=clamp(round(along),0.0,pairs-1.0);
    let age=i/max(1.0,pairs-1.0);
    let span=select(0.936-0.257*age*age,0.61+0.3*age,(p.traits&262144u)!=0u);
    let t=x/(span*(0.976+0.024*sin(4.8*i+variant+side)));
    let row=along-i-p.curve*t*(1.0-t);
    let d=abs(row);
    let axis=x<0.024 && v>0.003 && v<end+select(0.023+pitch*p.stagger*0.5,0.15,terminal);
    let tip_base=end+select(0.014,p.petiolule,p.petiolule>0.0);
    let apex=saturate((v-tip_base)/(0.975-tip_base));
    let tip_width=p.terminal_width*arc(apex,0.64)*(0.87+0.24*apex);
    let tip=terminal && x<tip_width*(1.0-p.tooth*(1.0-fract(8.0*apex)));
    if axis || tip {return Sample(true,exp(-x*54.0)+0.32*exp(-abs(sin(23.0*apex-13.0*x))*9.0));}
    if t>=1.0 || d>=0.69 {return Sample(false,0.0);}
    if (p.traits&524288u)!=0u {
        let count=p.pinnae-round(2.0*age);
        let lobe=(count+0.72)*t-d*1.77+0.09*sin(7.0*t+side+i);
        let center=abs(lobe-round(lobe));
        let reach=0.416+0.066*sin(4.0*round(lobe)+variant+i);
        let w=0.31*(1.0-pow(d/reach,3.0));
        let rib=0.095*(1.0-pow(t,6.0));
        return Sample(d<rib || (lobe>0.5 && lobe<count-0.5 && center<w),0.81*exp(-d*21.0)+0.5*exp(-center*17.0));
    }
    if divided {
        let fine=(p.traits&1048576u)!=0u;
        let alternate=(p.traits&2097152u)!=0u;
        let long_form=(pairs==3.0 && p.pinnae>=10.0)||fine;
        let sweep=select(0.72,1.65+0.42*sin(11.0*t+i+side),long_form);
        let cell=t*(p.pinnae+0.42)-sweep*d-0.27-select(0.0,0.4,alternate&&row>0.0);
        let dist=abs(cell-round(cell));
        var width=select(0.451,0.21,pairs==2.0);
        if long_form {width=0.348+0.045*sin(2.7*round(cell)+i+variant);}
        if fine {width=0.33+0.053*sin(7.0*cell+side+variant);}
        let fraction=d/(width*(1.0-0.37*t*t));
        let w=(0.35+0.042*sin(4.0*cell+i+variant))*arc(fraction,0.53);
        let rib=d<select(0.048,0.021,long_form) && t*p.pinnae<p.pinnae-select(0.65,0.43,alternate);
        let vein=0.71*exp(-d*26.0)+0.52*exp(-dist*19.0);
        if (p.traits&JOINED)!=0u {
            let groove=smoothstep(0.3,0.42,dist)*smoothstep(0.02,0.06,d);
            return Sample(on_strip(t,d),mix(vein,GROOVE,groove));
        }
        return Sample(rib||(cell> -0.48 && cell<p.pinnae-0.5 && fraction<1.0 && dist<w),vein);
    }
    let edge=1.0-p.tooth*(1.0-fract(8.0*t+0.22*variant));
    let blade=max(0.0,t-p.petiolule)/(1.0-p.petiolule);
    let width=p.slender*arc(blade,select(0.68,0.37,(p.traits&4194304u)!=0u));
    let inside=d<width*edge || (t<p.petiolule && d<0.026);
    return Sample(inside,0.91*exp(-d*31.0)+0.37*exp(-abs(sin(22.0*t-6.0*d+0.3*side))*9.0));
}

fn palmate(across:f32,f:f32,stem:bool)->Sample{
    let y=(f-0.19)*1.54;
    let angle=atan2(across,y);
    let half_count=max(0.5,(p.fingers-1.0)*0.5);
    let interval=1.26/half_count;
    let finger=clamp(round(angle/interval+half_count),0.0,2.0*half_count)-half_count;
    let delta=angle-finger*interval;
    let reach=1.18-0.288*abs(finger)/half_count;
    let radius=length(vec2f(across,y));
    let t=radius*cos(delta)/reach;
    let d=radius*abs(sin(delta));
    var width=0.18*p.finger_width*pow(2.0/half_count,0.65)*arc(t,0.89)*(0.86+t*0.22);
    if (p.traits&256u)!=0u {width*=1.0+p.tooth*(fract(15.0*t+0.24*finger)-0.72);}
    if (p.traits&8388608u)!=0u {
        let q=fract(14.0*t+0.16*sign(across)+0.19*finger);
        width*=(0.42+1.26*t)*(1.0+p.tooth*(0.66*q+0.34*fract(q*3.0)-0.66));
    }
    if p.petiolule>0.0 {width=min(width,0.012+0.39*interval*radius*saturate((t-p.petiolule)*8.0));}
    return Sample(stem||(t>0.0&&t<1.0&&d<width),exp(-d*94.0)+0.36*exp(-abs(sin(26.0*t-d*15.0))*8.0));
}
