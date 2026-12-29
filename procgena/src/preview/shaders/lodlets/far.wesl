// Draws far meshes, which replace the voxels of many plants at once.
import package::lodlets::gbuffer::{Stored, store};
import lodlets::draw::far::{FarCorner, far_corner, far_surface};

@vertex
fn vertex(@builtin(instance_index) instance: u32, @builtin(vertex_index) index: u32) -> FarCorner {
    return far_corner(instance, index);
}

@fragment
fn camera(in: FarCorner) -> Stored { return store(far_surface(in), 0.0); }
