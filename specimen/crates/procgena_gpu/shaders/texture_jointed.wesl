import package::flora_paint_common::{p, Texel, noise, rand, cells};

// Each shared boundary has separate offsets at its top and bottom. The
// half-cell limit keeps boundaries ordered even at the narrow end of a slab.
fn joint_at(i:u32, row:u32, cols:u32, t:f32)->f32 {
    let key=row*cols+i%cols;
    return f32(i)+0.96*(mix(rand(p.seed+17u,key),rand(p.seed+91u,key),t)-0.5);
}

// Intersect bedding with a family of joints. Each face tilts
// independently and tapers into its neighbours where the edge has worn.
fn paint_jointed(uv:vec2f)->Texel {
    let scale=1.0/p.groove_scale;
    let rows=u32(round(5.0*scale));
    let cols=u32(round(7.0*scale));
    let grain=noise(uv,241u,241u)-0.5;
    let chips=noise(uv,93u,93u)-0.5;
    let wear=noise(uv,27u,31u)-0.5;
    let chip_offset=(0.006*chips+0.003*grain+0.012*wear)*p.weathering;
    let q=uv+vec2f(chip_offset,chip_offset*0.24);
    let bed=q.y*f32(rows)+0.58*noise(uv.yx,rows,1u)
        +0.086*noise(uv,4u,5u)+0.08*noise(uv,2u,9u);
    let row=u32(floor(bed+f32(rows)))%rows;
    let t=fract(bed);
    let drift=(0.018*noise(uv,3u,4u)+0.013*noise(uv,13u,16u)+0.006*noise(uv,49u,41u));
    let joint=fract(q.x+drift)*f32(cols)+rand(p.seed+48u,row)+f32(cols);
    let i=u32(joint);
    let left=joint_at(i,row,cols,t);
    let right=joint_at(i+1u,row,cols,t);
    let col=select(select(i,i+1u,joint>=right),i-1u,joint<left);
    let lo=joint_at(col,row,cols,t);
    let hi=joint_at(col+1u,row,cols,t);
    let key=row*cols+col%cols;
    let x=(joint-lo)/(hi-lo);
    let edge=min(min(x,1.0-x),1.35*min(t,1.0-t));
    let tilt=(rand(p.seed+83u,key)-0.5)*(x-0.5)
        +(rand(p.seed+87u,key)-0.5)*(t-0.5);
    let face=0.42*(rand(p.seed+92u,key)-0.5)+0.87*tilt;
    let broad=noise(uv,4u,4u)-0.5;
    let worn=mix(0.22+0.56*noise(uv,8u,7u),1.0,smoothstep(0.0,0.16*p.weathering+0.01,edge));
    let ridge=noise(uv,cols,rows)-0.5;

    // Cross fractures branch through the ledges, with intermittent
    // mineral deposits where the fractures meet.
    let skew=vec2f(q.x-q.y,q.y)+0.032*vec2f(noise(uv,9u,8u),noise(uv,5u,9u));
    let web=cells(skew,cols,rows+3u);
    let fine=cells(q+vec2f(0.02*wear,0.0),cols*2u,rows*2u);
    let vein=1.0-smoothstep(0.0,0.038,web);
    let thread=1.0-smoothstep(0.0,0.056,fine);
    let seam=1.0-smoothstep(0.0,0.018,edge);
    let fractures=p.cracks*(0.85*vein+0.52*thread+1.35*seam);
    let mineral=fractures*(max(0.0,0.52+1.27*wear+0.86*chips+grain+0.52*ridge));
    let ledge=smoothstep(0.18,0.68,web+0.62*wear+0.15*chips);
    let h=0.52+face*worn+0.34*broad+0.16*ridge+0.149*(ledge-0.34)
        +0.082*wear+0.034*chips+0.021*p.grain*grain
        -0.068*fractures-0.036*(1.0-worn);
    let tone=0.36*face+0.13*broad+0.14*ridge+0.15*wear+0.14*chips+0.19*p.grain*grain;
    let rgb=p.bark*(1.0+p.contrast*tone)+p.accent*mineral*p.coverage*1.56;
    let ao=1.0-0.19*fractures-0.042*(1.0-worn);
    return Texel(vec4f(rgb,1.0),vec3f(ao,p.roughness-tone*0.52+0.065*fractures,0.0),h*p.ridges);
}
