// Adapt the preview's normalized bake cube to the common Voxlets walk.
// The grid is local to each placement, including affine scale and shear.
import package::scene::Instance;

fn instance(x:vec3f, y:vec3f, z:vec3f, origin:vec3f, side:u32) -> Instance {
    var item: Instance;
    let cof = mat3x3f(cross(y,z), cross(z,x), cross(x,y));
    let inv = transpose(cof) * (1. / dot(x, cof[0]));
    item.inv = mat4x4f(vec4f(inv[0],0), vec4f(inv[1],0), vec4f(inv[2],0), vec4f(inv * -origin,1));
    item.model = mat4x4f(vec4f(x,0),vec4f(y,0),vec4f(z,0),vec4f(origin,1));
    item.flags = 1u;
    item.dims = vec3u(side);
    item.edge = 1. / f32(side);
    return item;
}
