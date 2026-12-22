// Fills the shared instanced renderer's inputs from copies that were placed
// on the GPU: a mesh record and a culling input for each. Runs once per group
// of copies whenever a Batch changes or moves.

/// Mirrors Bevy's `MeshUniform`.
struct Record {
    /// Rows of the matrix from the copy's coordinates to the World.
    world_from_local: array<vec4<f32>, 3>,
    previous_world_from_local: array<vec4<f32>, 3>,
    /// The inverse transpose of its first three columns, one after another.
    normals_a: array<vec4<f32>, 2>,
    normals_b: f32,
    flags: u32,
    lightmap_uv_rect: vec2<u32>,
    first_vertex_index: u32,
    current_skin_index: u32,
    material_and_lightmap_slot: u32,
    tag: u32,
    morph_descriptor_index: u32,
    metadata_index: u32,
}

/// Mirrors `PlaceUniform` in `src/instanced/render/place.rs`.
struct Group {
    /// What every record holds besides its transform.
    record: Record,
    /// Rows of the Batch's own transform.
    world_from_batch: array<vec4<f32>, 3>,
    /// The slot's bounding sphere: centre in `xyz`, radius in `w`.
    bounds: vec4<f32>,
    /// Rows of the transform from the slot's coordinates to a copy's.
    copy_from_slot: array<vec4<f32>, 3>,
    /// The size of a copy whose own transform has a scale of 1.
    size: f32,
    slot: u32,
    /// The group's first copy among those placed, and how many it has.
    first: u32,
    count: u32,
    /// Where its records start.
    start: u32,
    /// How many `hidden` cells there are.
    hidden: u32,
    /// The flag of a record whose transform doesn't mirror.
    upright_flag: u32,
}

/// One copy as placement leaves it. See `PlacedCopies`.
struct Placed {
    axis_x: vec4<f32>,
    axis_y: vec4<f32>,
    axis_z: vec4<f32>,
    cell: vec2<i32>,
    spot: vec2<i32>,
    gradient: vec2<f32>,
    radius: f32,
    clearance: i32,
}

/// Mirrors `Copy` in `instanced_cull.wesl`.
struct Copy {
    sphere: vec4<f32>,
    origin: vec4<f32>,
    slot: u32,
    record: u32,
}

@group(0) @binding(0) var<uniform> group: Group;
@group(0) @binding(1) var<storage, read> placed: array<Placed>;
@group(0) @binding(2) var<storage, read> hidden: array<vec2<i32>>;
@group(0) @binding(3) var<storage, read_write> records: array<Record>;
@group(0) @binding(4) var<storage, read_write> copies: array<Copy>;

/// `v` turned by the first three columns of a matrix given by its rows.
fn turn(rows: array<vec4<f32>, 3>, v: vec3<f32>) -> vec3<f32> {
    return vec3(dot(rows[0].xyz, v), dot(rows[1].xyz, v), dot(rows[2].xyz, v));
}

fn is_hidden(cell: vec2<i32>) -> bool {
    for (var i = 0u; i < group.hidden; i++) {
        if all(hidden[i] == cell) {
            return true;
        }
    }
    return false;
}

/// The largest factor that the matrix with these columns stretches any
/// direction by, or a little more if they aren't at right angles. Mirrors
/// `largest_scale` in `src/instanced/render.rs`.
fn largest_scale(x: vec3<f32>, y: vec3<f32>, z: vec3<f32>) -> f32 {
    let xy = abs(dot(x, y));
    let yz = abs(dot(y, z));
    let zx = abs(dot(z, x));
    let sums = vec3(dot(x, x) + xy + zx, dot(y, y) + xy + yz, dot(z, z) + yz + zx);
    return sqrt(max(sums.x, max(sums.y, sums.z)));
}

@compute @workgroup_size(64)
fn place(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= group.count {
        return;
    }
    let copy = placed[group.first + id.x];
    let index = group.start + id.x;

    // The transform from the slot's coordinates to the World.
    let rows = group.world_from_batch;
    let own = mat3x3(copy.axis_x.xyz, copy.axis_y.xyz, copy.axis_z.xyz);
    let own_at = vec3(copy.axis_x.w, copy.axis_y.w, copy.axis_z.w);
    let slot = group.copy_from_slot;
    let x = turn(rows, own * vec3(slot[0].x, slot[1].x, slot[2].x));
    let y = turn(rows, own * vec3(slot[0].y, slot[1].y, slot[2].y));
    let z = turn(rows, own * vec3(slot[0].z, slot[1].z, slot[2].z));
    let at = turn(rows, own * vec3(slot[0].w, slot[1].w, slot[2].w) + own_at)
        + vec3(rows[0].w, rows[1].w, rows[2].w);

    // Its mesh record.
    var record = group.record;
    record.world_from_local = array(
        vec4(x.x, y.x, z.x, at.x),
        vec4(x.y, y.y, z.y, at.y),
        vec4(x.z, y.z, z.z, at.z),
    );
    record.previous_world_from_local = record.world_from_local;
    let determinant = dot(x, cross(y, z));
    let normal_x = cross(y, z) / determinant;
    let normal_y = cross(z, x) / determinant;
    let normal_z = cross(x, y) / determinant;
    record.normals_a = array(
        vec4(normal_x, normal_y.x),
        vec4(normal_y.yz, normal_z.xy),
    );
    record.normals_b = normal_z.z;
    if determinant < 0.0 {
        record.flags &= ~group.upright_flag;
    }
    records[index] = record;

    // Its culling input. A hidden copy is outside every view.
    let centre = x * group.bounds.x + y * group.bounds.y + z * group.bounds.z + at;
    let scale = largest_scale(
        turn(rows, copy.axis_x.xyz),
        turn(rows, copy.axis_y.xyz),
        turn(rows, copy.axis_z.xyz),
    );
    var radius = group.bounds.w * largest_scale(x, y, z);
    if is_hidden(copy.cell) {
        radius = -3e38;
    }
    copies[index] = Copy(vec4(centre, radius), vec4(at, group.size * scale), group.slot, index);
}
