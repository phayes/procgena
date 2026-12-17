// Where an impostor quad's corners go for a camera. It needs no bindings
// and no engine: the caller passes the camera and the impostor.

import super::layout::{view_basis, view_cell, view_direction};

/// The baked object's bounding sphere and atlas layout.
struct ImpostorParams {
    /// Centre of the bounding sphere, in the object's own coordinates.
    center: vec3<f32>,
    /// Radius of the bounding sphere.
    radius: f32,
    /// Views along each side of the atlas.
    frames: u32,
    /// The lowest viewer elevation baked, in degrees; -90 is the whole sphere.
    lowest_elevation: f32,
}

/// The camera an impostor is drawn for, in world coordinates.
struct ImpostorCamera {
    /// Where the camera is.
    position: vec3<f32>,
    /// The unit direction opposite to the one the camera looks along.
    backward: vec3<f32>,
    /// Whether the projection is orthographic, as for directional shadows.
    /// Orthographic cameras see along `backward` everywhere, and their
    /// `position` is not used.
    orthographic: bool,
    /// Whether the camera draws a light's shadows for another camera. See
    /// `surface_depth`.
    shadow: bool,
    /// Takes world positions into the camera's clip space.
    clip_from_world: mat4x4<f32>,
}

/// One corner of the quad for this view: where it is in the object's
/// coordinates, its quad position (see `quad_uv`), and the view's axes.
struct Corner {
    position: vec3<f32>,
    uv: vec2<f32>,
    basis: mat3x3<f32>,
}

/// Places quad corner `corner` (each of x and y is -1 or 1) of the impostor
/// `params` describes, for `camera`: facing the nearest baked view of the
/// camera, and wide enough to cover the bounding sphere as the camera sees
/// it (see `quad_margin`).
///
/// `local_from_world` takes world positions into the object's coordinates.
/// `world_offset` is how far the object is drawn from where its transform
/// puts it, in world units, such as a sway in the wind; pass zero for none.
/// The offset itself is not added to the corner.
fn impostor_corner(
    camera: ImpostorCamera,
    params: ImpostorParams,
    corner: vec2<f32>,
    local_from_world: mat4x4<f32>,
    world_offset: vec3<f32>,
) -> Corner {
    var to_view: vec3<f32>;
    if camera.orthographic {
        to_view = (local_from_world * vec4<f32>(camera.backward, 0.0)).xyz;
    } else {
        let eye = camera.position - world_offset;
        to_view = (local_from_world * vec4<f32>(eye, 1.0)).xyz - params.center;
    }
    let cell = view_cell(to_view, params.frames, params.lowest_elevation);
    let basis = view_basis(view_direction(cell, params.frames, params.lowest_elevation));

    let across = corner * quad_margin(to_view, basis[2], params.radius, camera.orthographic);
    var out: Corner;
    out.position = params.center + (basis[0] * across.x + basis[1] * across.y) * params.radius;
    out.uv = quad_uv(cell, across);
    out.basis = basis;
    return out;
}

/// How far the quad reaches from the bounding sphere's centre, in radii,
/// for a viewer at `to_view` from the centre, in the object's coordinates,
/// and a quad facing unit direction `facing`. `orthographic` views pass
/// their view axis, pointing towards the viewer, as `to_view`.
///
/// The result covers the sphere's outline as the viewer sees it, cast onto
/// the quad's plane, but never reaches more than `MAX_QUAD_MARGIN` radii. A
/// viewer inside the sphere or nearly on it, or one looking at a view far
/// from its own, such as from well below the lowest elevation baked, needs
/// more, and sees the impostor cut off at the quad's edges.
fn quad_margin(to_view: vec3<f32>, facing: vec3<f32>, radius: f32, orthographic: bool) -> f32 {
    // How wide the sphere looks from the viewer, and how far the quad is
    // turned from facing the viewer, both as angles. The outline reaches
    // furthest on the side turned away from the viewer.
    let to_view_length = length(to_view);
    var seen = 0.0;
    if !orthographic {
        seen = asin(min(radius / max(to_view_length, 1e-20), 1.0));
    }
    let tilt = acos(clamp(dot(to_view, facing) / max(to_view_length, 1e-20), -1.0, 1.0));
    return 1.0 / max(cos(seen + tilt), 1.0 / MAX_QUAD_MARGIN);
}

/// The most an impostor quad reaches from the bounding sphere's centre, in
/// radii; see `quad_margin`. Must stay under half `QUAD_CELL_STRIDE`.
const MAX_QUAD_MARGIN: f32 = 6.0;

/// The quad position an impostor quad passes to its fragments: the atlas
/// cell it faces, and where on that view's square it is, with -1 to 1
/// spanning the bounding sphere, x to the right and y up. Both fit in one
/// `vec2` that interpolates exactly across the quad, since the cell is the
/// same at every corner; `quad_cell` and `quad_across` take it apart.
fn quad_uv(cell: vec2<u32>, across: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(cell) * QUAD_CELL_STRIDE + QUAD_CELL_STRIDE * 0.5 + across;
}

/// The atlas cell of a quad position; see `quad_uv`.
fn quad_cell(uv: vec2<f32>) -> vec2<u32> {
    return vec2<u32>(max(floor(uv / QUAD_CELL_STRIDE), vec2<f32>(0.0)));
}

/// Where on the view's square a quad position is; see `quad_uv`.
fn quad_across(uv: vec2<f32>) -> vec2<f32> {
    return uv - vec2<f32>(quad_cell(uv)) * QUAD_CELL_STRIDE - QUAD_CELL_STRIDE * 0.5;
}

/// The room each cell has in a quad position, more than twice as wide as
/// any quad reaches (`MAX_QUAD_MARGIN`).
const QUAD_CELL_STRIDE: f32 = 16.0;
