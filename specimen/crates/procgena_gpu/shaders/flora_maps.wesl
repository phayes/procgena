import package::texture_flaky::paint_flaky;
import package::texture_encrusted::paint_encrusted;
import package::texture_aggregate::paint_aggregate;
import package::texture_outcrop::paint_outcrop;
import package::texture_breccia::paint_breccia;
import package::texture_weathered_marble::paint_weathered_marble;
import package::texture_jointed::paint_jointed;
import package::texture_veined_ore::paint_veined_ore;
import package::texture_glacial::paint_glacial;
import package::texture_crystals::paint_crystals;
import package::texture_needle_litter::paint_needle_litter;
import package::texture_grained::paint_grained;
import package::texture_striated::paint_striated;
import package::texture_spalled::paint_spalled;
import package::texture_pumice::paint_pumice;
import package::texture_cliff::paint_cliff;
import package::texture_bark::paint_bark_finish;
import package::texture_rock::paint_rock;
import package::texture_facets::paint_facets;
import package::texture_end::paint_end;
import package::texture_stem::paint_stem;
import package::texture_litter::paint_litter;
import package::texture_moss::paint_moss;
import package::texture_cap::paint_cap;
import package::texture_metal::paint_metal;
import package::texture_soil::paint_soil;
import package::texture_snow::paint_snow;
import package::flora_paint_common::{p, Texel};
import package::flora_bark::paint_bark;
import package::flora_broadleaf::paint_leaves;
import package::flora_fern_maps::fern_surface;
import package::flora_nature::nature_pixel;
import package::flora_cactus_skin::{cactus_pixel, find_threads};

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
    if all(id.xy<vec2u(p.size)){write_pixel(id.xy,paint_bark(id.xy,0.0));}
}

// The tunnels of moth larvae in bark: how much of each pixel they cover, one byte each, on a
// square picture that covers the whole map.
@group(0) @binding(7) var<storage,read> tunnels:array<u32>;
// Its width, as in flora_maps/barks.rs.
const TUNNEL_SIZE=1024u;

@compute @workgroup_size(8,8)
fn tunnelled_bark(@builtin(global_invocation_id) id:vec3u){
    if any(id.xy>=vec2u(p.size)){return;}
    // The pixel of the picture under the centre of this one.
    let at=(2u*id.xy+1u)*TUNNEL_SIZE/(2u*p.size);
    let i=at.y*TUNNEL_SIZE+at.x;
    let ink=unpack4x8unorm(tunnels[i/4u])[i%4u];
    write_pixel(id.xy,paint_bark(id.xy,ink));
}
@compute @workgroup_size(8,8)
fn broadleaf(@builtin(global_invocation_id) id:vec3u){
    if all(id.xy<vec2u(p.size)){write_pixel(id.xy,paint_leaves(id.xy));}
}
@compute @workgroup_size(8,8)
fn needles(@builtin(global_invocation_id) id:vec3u){
    if any(id.xy>=vec2u(p.size)){return;}
    let tile=id.xy/(p.size/2u);
    if p.blooms!=0u && tile.y==1u {write_pixel(id.xy,paint_leaves(id.xy));return;}
    var background=Texel(vec4f(p.leaf,0.0),vec3f(239.0/255.0,sqrt(p.leaf_roughness),0.0),0.05);
    if p.close!=0u && all(tile==vec2u(1)){background=Texel(vec4f(0),vec3f(0),0.0);}
    write_pixel(id.xy,background);
}
@compute @workgroup_size(8,8)
fn nature_atlas(@builtin(global_invocation_id) id:vec3u){
    if all(id.xy<vec2u(p.size)){write_pixel(id.xy,nature_pixel(id.xy));}
}

@compute @workgroup_size(8,8)
fn cactus_atlas(@builtin(global_invocation_id) id:vec3u,@builtin(workgroup_id) square:vec3u,
    @builtin(local_invocation_index) lane:u32){
    if lane==0u {find_threads(8u*square.xy);}
    workgroupBarrier();
    if all(id.xy<vec2u(p.size)){write_pixel(id.xy,cactus_pixel(id.xy));}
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
        if p.pattern != 0u {
            // Map levels apply after differentiation. Raising the contrast of
            // triplanar height blending must not amplify the normal slopes.
            texel.a = select(0.5, 0.5 + (texel.a-p.height_center)*p.height_contrast, p.ridges > 0.0);
            texel.r = 1.0 + p.occlusion_bias - (1.0-texel.r)*p.occlusion_strength;
            texel.g = p.roughness + (texel.g-p.roughness)*p.roughness_variation;
        }
    }
    textureStore(normal,at,vec4f(n,1));
    if p.pack_height != 0u {texel.b = texel.a;}
    textureStore(orm,at,texel);
    textureStore(detail,at,vec4f(n.xy,texel.g,texel.r));
}

// Each surface kernel can be compiled on demand and tuned independently.
fn surface_uv(pixel: vec2u) -> vec2f {
    return (vec2f(pixel) + 0.5) / f32(p.size);
}

@compute @workgroup_size(8,8)
fn surface_cliff(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_cliff(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_spalled(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_spalled(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_pumice(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_pumice(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_grained(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_grained(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_striated(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_striated(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_glacial(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_glacial(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_crystals(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_crystals(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_needle_litter(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_needle_litter(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_weathered_marble(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_weathered_marble(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_jointed(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_jointed(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_veined_ore(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_veined_ore(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_breccia(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_breccia(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_encrusted(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_encrusted(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_aggregate(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_aggregate(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_outcrop(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_outcrop(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_flaky(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_flaky(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_bark_finish(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_bark_finish(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_rock(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_rock(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_facets(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_facets(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_end(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_end(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_stem(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_stem(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_litter(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_litter(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_moss(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_moss(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_cap(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_cap(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_metal(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_metal(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_soil(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_soil(surface_uv(id.xy)));
    }
}

@compute @workgroup_size(8,8)
fn surface_snow(@builtin(global_invocation_id) id:vec3u) {
    if all(id.xy < vec2u(p.size)) {
        write_pixel(id.xy, paint_snow(surface_uv(id.xy)));
    }
}
