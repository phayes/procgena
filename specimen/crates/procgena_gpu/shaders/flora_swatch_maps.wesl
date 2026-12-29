// Paints the leaf and stem tissue of a fern or field plant that is modelled up close.
//
// The mesh samples only the last quarter of the map, see flora_fern_maps.wesl. The others hold
// copies of it, so that the smallest mip levels blend the tissue with itself.
import package::flora_fern_maps::fern_surface;
import package::flora_paint_common::p;

@group(0) @binding(0) var colour: texture_storage_2d<rgba8unorm,write>;
// Occlusion, roughness, nothing, and height.
@group(0) @binding(1) var fields: texture_storage_2d<rgba16float,write>;

@compute @workgroup_size(8,8)
fn swatch(@builtin(global_invocation_id) id:vec3u) {
    if any(id.xy>=vec2u(p.size)) {return;}
    let quarter=p.size/2u;
    let t=fern_surface(quarter+id.xy%quarter);
    textureStore(colour,id.xy,t.albedo);
    textureStore(fields,id.xy,vec4f(t.orm,t.height));
}
