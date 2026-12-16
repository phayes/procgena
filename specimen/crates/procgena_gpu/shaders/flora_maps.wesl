import package::flora_paint_common::{p, Texel, noise};
import package::flora_bark::paint_bark;
import package::flora_broadleaf::paint_leaves;
import package::flora_needles::paint_needles;
import package::flora_fern_maps::fern_surface;

// Keep heights signed until both the normal and cavity passes have read them.
@group(0) @binding(0) var colour: texture_storage_2d<rgba8unorm,write>;
@group(0) @binding(1) var fields: texture_storage_2d<rgba16float,write>;
@group(0) @binding(2) var field: texture_2d<f32>;
@group(0) @binding(3) var normal: texture_storage_2d<rgba8unorm,write>;
@group(0) @binding(4) var orm: texture_storage_2d<rgba8unorm,write>;
@group(0) @binding(5) var detail: texture_storage_2d<rgba8unorm,write>;

fn write_pixel(at:vec2u, t:Texel) {
    textureStore(colour, at, t.albedo);
    textureStore(fields, at, vec4f(t.orm, t.height));
}

// Use distinct entry points. A conifer atlas needs a much larger kernel
// than the other painters and should never affect their register pressure.
@compute @workgroup_size(8,8)
fn bark(@builtin(global_invocation_id) id:vec3u){
    if all(id.xy<vec2u(p.size)){write_pixel(id.xy,paint_bark(id.xy));}
}
@compute @workgroup_size(8,8)
fn broadleaf(@builtin(global_invocation_id) id:vec3u){
    if all(id.xy<vec2u(p.size)){write_pixel(id.xy,paint_leaves(id.xy));}
}
@compute @workgroup_size(8,8)
fn needles(@builtin(global_invocation_id) id:vec3u){
    if all(id.xy<vec2u(p.size)){write_pixel(id.xy,paint_needles(id.xy));}
}
@compute @workgroup_size(8,8)
fn fern_atlas(@builtin(global_invocation_id) id:vec3u){
    if any(id.xy>=vec2u(p.size)){return;}
    var pixel:Texel;
    if p.close != 0u {pixel=fern_surface(id.xy);}
    write_pixel(id.xy,pixel);
}

fn elevation(at:vec2i) -> f32 {
    return textureLoad(field, at & vec2i(i32(p.size)-1), 0).a;
}
@compute @workgroup_size(8,8)
fn finish_maps(@builtin(global_invocation_id) id:vec3u){
    if any(id.xy >= vec2u(p.size)){ return; }
    let at=vec2i(id.xy);
    let x=vec2i(1,0);
    let y=vec2i(0,1);
    let scale=f32(p.size)*select(0.008,0.009,p.foliage!=0u);
    let dx=(elevation(at-x)-elevation(at+x))*scale;
    let dy=(elevation(at-y)-elevation(at+y))*scale;
    let n=(128.0+127.0*normalize(vec3f(dx,dy,1.0)))/255.0;
    var texel=textureLoad(field,at,0);
    if p.foliage==0u {
        let steps=vec3i(1,max(2,i32(p.size>>8u)),max(4,i32(p.size>>6u)));
        var occlusion=0.0;
        for(var k=0u;k<3u;k++){
            let d=steps[k];
            let near=(elevation(at-d*x)+elevation(at+d*x)+elevation(at-d*y)+elevation(at+d*y))*0.25;
            occlusion+=saturate(((near-texel.a)*f32(p.size)*0.013)/f32(d))*0.22;
        }
        texel.r*=1.0-occlusion;
        // TreeGen stores the unscaled bark elevation in ORM alpha.
        texel.a=0.23+0.61*texel.a/max(p.ridges,0.0001);
    }
    textureStore(normal,at,vec4f(n,1));
    if p.pack_height != 0u {texel.b = texel.a;}
    textureStore(orm,at,texel);
    textureStore(detail,at,vec4f(n.xy,texel.g,texel.r));
}

// Continuous, periodic coordinates for terrain, cut wood and mineral surfaces.
// Pattern numbers match paint_buffer. Normal and cavity share this elevation.
@compute @workgroup_size(8,8)
fn surface(@builtin(global_invocation_id) id:vec3u) {
    if any(id.xy>=vec2u(p.size)){return;}
    let uv=(vec2f(id.xy)+0.5)/f32(p.size);
    let width=u32(round(12.0/p.groove_scale));
    let warp=noise(uv,4u,5u)-0.5;
    let at=uv+vec2f(warp,noise(uv,5u,4u)-0.5)*0.06;
    let cloud=noise(at,width,width);
    let grit=noise(at,7u*width,7u*width);
    let dust=noise(uv,241u,243u);
    let ridge=abs(2.0*cloud-1.0);
    var h=0.16+0.24*warp+0.48*ridge+0.25*grit+0.10*dust;
    var base=p.bark;
    var metal=0.0;
    switch p.pattern {
        case 3u: { // cut wood
            let radius=length(at-0.5);
            let ring=pow(0.5+0.5*cos(radius*f32(width)*16.0),6.0);
            h=0.65-0.24*ring+0.10*grit;
            base*=1.0-0.35*ring;
        }
        case 4u: { // raised warts
            let spots=smoothstep(0.72,0.79,cloud+0.13*(grit-0.5));
            base=mix(base,vec3f(0.99,0.93,0.78),spots);
            h=0.22+0.54*spots+0.09*grit;
        }
        case 5u: {
            h=0.25+0.4*noise(at,width*6u,3u)+0.12*grit;
        }
        case 6u: {h=0.58+0.2*warp+0.06*dust;}
        case 7u: {h=0.3+0.33*cloud+0.26*grit+0.13*dust;}
        case 8u: {
            let blade=noise(at,width,width*4u);
            h=0.18+0.38*smoothstep(0.42,0.55,blade)+0.23*grit;
            base*=mix(vec3f(0.7,0.66,0.5),vec3f(1.4,1.1,0.84),cloud);
        }
        case 9u: {h=0.13+0.52*cloud+0.18*grit+0.17*dust;}
        case 10u: {metal=1.0;h=0.49+0.07*noise(uv,width,231u);}
        case 11u,12u: {
            let vein=1.0-smoothstep(0.0,0.075,ridge);
            base=mix(base,vec3f(select(0.22,1.0,p.pattern==11u)),vein*0.62);
            h=0.52+0.03*grit+0.05*vein;
        }
        default: {}
    }
    let colour=base*(0.77+0.42*h+p.weathering*warp);
    write_pixel(id.xy,Texel(vec4f(colour,1.0),vec3f(1.0,p.roughness+0.11*(grit-0.5),metal),h*p.ridges));
}
