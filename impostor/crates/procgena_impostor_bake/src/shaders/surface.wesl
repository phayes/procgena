// The surface an impostor shows at one fragment of its quad: the three
// baked views nearest the camera's ray, each marched along that ray to the
// depth it stores, and blended there. It needs no bindings and no engine:
// the caller passes the camera, the impostor, its atlas textures and their
// sampler.
//
// The quad faces the nearest view, and each fragment's quad position says
// which view that is and where on its square the fragment lies. Its
// screen-space derivatives give the view's axes and size in the world, so
// the object's transform is never needed: impostors placed with any
// transform draw the same surface.

import super::layout::{view_basis, view_direction, view_grid};
import super::place::{ImpostorCamera, ImpostorParams, quad_across, quad_cell};

/// What an impostor shows at one fragment.
struct ImpostorSurface {
    /// Base colour, linear.
    color: vec3<f32>,
    /// How much of the fragment the object covers, 0 to 1. Cut the fragment
    /// out below one half.
    coverage: f32,
    /// The surface's unit normal in the world.
    world_normal: vec3<f32>,
    /// Where the surface is in the world, in front of or behind the quad.
    world_position: vec3<f32>,
    /// The bounding sphere's radius in the world.
    world_radius: f32,
    /// How long the blended normal was before it was made unit length, up
    /// to 1: shorter where the surfaces it stands for face different ways.
    /// 1 where the object doesn't cover the fragment.
    normal_length: f32,
    /// The atlas cell of the view that weighs most in the blend, where on
    /// its square it found the surface (see `view_across`), and the mip
    /// level the views were read at: what `impostor_material` reads the
    /// material by.
    view_cell: vec2<u32>,
    view_across: vec2<f32>,
    level: f32,
}

/// One baked view's contribution to a fragment, in the object's
/// coordinates.
struct ViewSample {
    color: vec3<f32>,
    coverage: f32,
    normal: vec3<f32>,
    position: vec3<f32>,
    /// Where on the view's square it found the surface, -1 to 1 over the
    /// bounding sphere, x to the right and y up.
    across: vec2<f32>,
    /// Whether the view can tell what the ray meets. When it can't, the
    /// rest is its best guess, if it has one, or nothing.
    known: bool,
}

/// The surface at the fragment of an impostor quad at `world_position`
/// whose quad position is `uv`, as `impostor_corner` placed them for
/// `camera`. `params` describes the impostor; `albedo_atlas` holds its
/// colour and coverage, `normal_atlas` its normals, and channel
/// `depth_channel` (0 for red to 3 for alpha) of `depth_atlas` its depth:
/// the normal atlas's alpha (3) for a freshly finished impostor, or the red
/// of a texture of its own (0). All are the same size with every mip
/// level, sampled with `atlas_sampler`, which must filter linearly.
///
/// Fragment shaders only. Call it in uniform control flow, before any
/// `discard`: it uses screen space derivatives.
fn impostor_surface(
    camera: ImpostorCamera,
    params: ImpostorParams,
    albedo_atlas: texture_2d<f32>,
    normal_atlas: texture_2d<f32>,
    depth_atlas: texture_2d<f32>,
    depth_channel: u32,
    atlas_sampler: sampler,
    world_position: vec3<f32>,
    uv: vec2<f32>,
) -> ImpostorSurface {
    let frames = params.frames;
    let f = f32(frames);
    let radius = params.radius;
    let center = params.center;
    let cell = quad_cell(uv);
    let across = quad_across(uv);

    // How the world position moves across the view's square, to the right
    // and up.
    let dp_x = dpdx(world_position);
    let dp_y = dpdy(world_position);
    let da_x = dpdx(across);
    let da_y = dpdy(across);
    let det = da_x.x * da_y.y - da_x.y * da_y.x;
    let safe_det = select(det, 1e-20, abs(det) < 1e-20);
    let along_x = (dp_x * da_y.y - dp_y * da_x.y) / safe_det;
    let along_y = (dp_y * da_x.x - dp_x * da_y.x) / safe_det;
    let right = normalize(along_x);
    let up = normalize(along_y);
    let world_basis = mat3x3<f32>(right, up, cross(right, up));

    // The drawn view's axes in the object's coordinates, and so the
    // object's turn and size in the world. The square spans the bounding
    // sphere's radius from its middle to each side.
    let object_basis = view_basis(view_direction(cell, frames, params.lowest_elevation));
    let world_from_object = world_basis * transpose(object_basis);
    let object_from_world = transpose(world_from_object);
    let scale = length(along_x) / radius;

    // Where the fragment lies on the quad, in the object's coordinates, and
    // where the object's centre is in the world.
    let on_quad = center + (object_basis[0] * across.x + object_basis[1] * across.y) * radius;
    let world_center = world_position - world_from_object * (on_quad - center) * scale;

    // Mip levels follow how fast the quad crosses the atlas: a whole view
    // of the atlas, 1 / frames of it, spans 2 across the square.
    let duv_x = vec2<f32>(da_x.x, -da_x.y) * (0.5 / f);
    let duv_y = vec2<f32>(da_y.x, -da_y.y) * (0.5 / f);

    // The camera's ray through the fragment, in the object's coordinates.
    // Orthographic cameras look along their own axis.
    var ray: vec3<f32>;
    if camera.orthographic {
        ray = -normalize(object_from_world * camera.backward);
    } else {
        ray = normalize(object_from_world * (world_position - camera.position));
    }

    var out: ImpostorSurface;
    out.coverage = 0.0;
    out.world_radius = radius * scale;
    out.color = vec3<f32>(0.0);
    out.world_normal = world_basis[2];
    out.world_position = world_position;
    out.normal_length = 1.0;
    out.view_cell = cell;
    out.view_across = across;
    out.level = 0.0;

    // Where the ray is inside the bounding sphere, as distances along it
    // from `on_quad`. A ray that misses the sphere misses the object.
    let from_center = on_quad - center;
    let middle = -dot(from_center, ray);
    let reach = middle * middle - dot(from_center, from_center) + radius * radius;
    if reach <= 0.0 {
        return out;
    }
    let span = vec2<f32>(middle - sqrt(reach), middle + sqrt(reach));

    // The atlas mip level the views are marched at, from how fast the quad
    // crosses the atlas, up to the atlas's smallest level.
    let atlas_size = f32(textureDimensions(normal_atlas).x);
    let footprint = max(length(duv_x), length(duv_y)) * atlas_size;
    let last_level = f32(textureNumLevels(normal_atlas) - 1u);
    let level = clamp(log2(max(footprint, 1e-8)), 0.0, last_level);

    // The three views around the direction from the object towards the
    // camera, weighted by where it falls in the triangle between them. The
    // whole object uses the same three, so their silhouettes agree across
    // it; the march still follows each fragment's own ray.
    var to_view = -ray;
    if !camera.orthographic {
        to_view = object_from_world * (camera.position - world_center);
    }
    let grid = view_grid(to_view, frames, params.lowest_elevation);
    let base = floor(grid);
    let t = grid - base;
    var corners: array<vec2<f32>, 3>;
    var weights: vec3<f32>;
    if t.x >= t.y {
        corners = array(base, base + vec2<f32>(1.0, 0.0), base + vec2<f32>(1.0, 1.0));
        weights = vec3<f32>(1.0 - t.x, t.x - t.y, t.y);
    } else {
        corners = array(base, base + vec2<f32>(0.0, 1.0), base + vec2<f32>(1.0, 1.0));
        weights = vec3<f32>(1.0 - t.y, t.y - t.x, t.x);
    }

    // What each view shows along the ray, blended.
    var samples: array<ViewSample, 3>;
    var cells: array<vec2<u32>, 3>;
    for (var i = 0u; i < 3u; i += 1u) {
        let corner = vec2<u32>(clamp(corners[i], vec2<f32>(0.0), vec2<f32>(f - 1.0)));
        let start = on_quad + ray * span.x;
        let end = on_quad + ray * span.y;
        cells[i] = corner;
        samples[i] = view_sample(
            params, albedo_atlas, normal_atlas, depth_atlas, depth_channel, atlas_sampler, corner, start,
            end, level, duv_x, duv_y,
        );
    }
    let blended = blend_views(weights, samples);

    out.coverage = blended.coverage;
    out.view_cell = cells[blended.heaviest];
    out.view_across = samples[blended.heaviest].across;
    out.level = level;
    if blended.weight > 0.0 {
        out.color = blended.color / blended.weight;
        out.world_normal = normalize(world_from_object * blended.normal);
        out.world_position = world_center + world_from_object * (blended.position / blended.weight - center) * scale;
        out.normal_length = blended.normal_length;
    }
    return out;
}

/// An impostor's material: how its surface reflects light, each 0 to 1.
struct ImpostorMaterial {
    roughness: f32,
    reflectance: f32,
    metallic: f32,
    occlusion: f32,
}

/// The material where `surface` is, from the impostor's material texture
/// `material_atlas`, sampled with `atlas_sampler`, which must filter
/// linearly. `surface` is what `impostor_surface` gave for the same
/// impostor `params` describes, and `material_atlas` must hold every mip
/// level of its material.
///
/// Reads one view, the one that weighs most in the blend, at the place it
/// found the surface, and at the mip level that lines up with the colour
/// the views were read at. Any shader stage may call it.
fn impostor_material(
    params: ImpostorParams,
    material_atlas: texture_2d<f32>,
    atlas_sampler: sampler,
    surface: ImpostorSurface,
) -> ImpostorMaterial {
    // Material level m lines up with colour level m + 1.
    let last_level = f32(textureNumLevels(material_atlas) - 1u);
    let level = clamp(surface.level - 1.0, 0.0, last_level);
    let at = cell_uv(params.frames, material_atlas, surface.view_cell, surface.view_across, level);
    let stored = textureSampleLevel(material_atlas, atlas_sampler, at, level);
    return ImpostorMaterial(stored.r, stored.g, stored.b, stored.a);
}

/// Three views blended by `blend_views`. `color`, `normal` and `position`
/// are sums weighted by blend weight and coverage, in the object's
/// coordinates: divide them by `weight` for the blended values.
struct Blend {
    /// How much of the fragment the blended views cover, 0 to 1.
    coverage: f32,
    /// The sum of the weights `color`, `normal` and `position` were summed
    /// with. Zero when no view saw anything, and the sums are zero too.
    weight: f32,
    /// Which of the three samples weighs most among those blended, by blend
    /// weight times coverage. The first of them when none covers anything.
    heaviest: u32,
    /// The length of the blended normal, `normal / weight`, up to 1. 1 when
    /// `weight` is zero.
    normal_length: f32,
    // The vectors come last: Naga's Metal output packs a three-component
    // vector followed by a scalar, and can't then multiply it by a matrix.
    color: vec3<f32>,
    normal: vec3<f32>,
    position: vec3<f32>,
}

/// Blends three views' samples with blend weights `weights`, which sum to
/// one.
///
/// Only the views that can tell what the ray meets are blended, weighted
/// among themselves, so a view that can't never thins the object. When none
/// can, their best guesses are blended. Each view is weighted by its
/// coverage too, so the background never darkens or bends the result.
fn blend_views(weights: vec3<f32>, samples: array<ViewSample, 3>) -> Blend {
    // The heaviest of each group, as below.
    var heaviest = vec2<u32>(0u);
    var heaviest_weight = vec2<f32>(-1.0);
    // Index 0 of each pair sums the views that can tell, index 1 the
    // others.
    var views = vec2<f32>(0.0);
    var coverages = vec2<f32>(0.0);
    var colors = array<vec3<f32>, 2>(vec3<f32>(0.0), vec3<f32>(0.0));
    var normals = array<vec3<f32>, 2>(vec3<f32>(0.0), vec3<f32>(0.0));
    var positions = array<vec3<f32>, 2>(vec3<f32>(0.0), vec3<f32>(0.0));
    for (var i = 0u; i < 3u; i += 1u) {
        let seen = samples[i];
        let k = select(1u, 0u, seen.known);
        let weight = weights[i] * seen.coverage;
        views[k] += weights[i];
        coverages[k] += weight;
        colors[k] += weight * seen.color;
        normals[k] += weight * seen.normal;
        positions[k] += weight * seen.position;
        if weight > heaviest_weight[k] {
            heaviest_weight[k] = weight;
            heaviest[k] = i;
        }
    }

    // The views that can tell, if any can.
    let k = select(1u, 0u, views[0] > 0.0);
    var out: Blend;
    out.heaviest = heaviest[k];
    out.normal_length = 1.0;
    if coverages[k] > 0.0 {
        out.normal_length = min(length(normals[k] / coverages[k]), 1.0);
    }
    out.coverage = coverages[k] / max(views[k], 1e-6);
    out.weight = coverages[k];
    out.color = colors[k];
    out.normal = normals[k];
    out.position = positions[k];
    return out;
}

/// What the view in atlas cell `cell` shows along the camera's ray from
/// `start` to `end`, where it enters and leaves the bounding sphere, in the
/// object's coordinates. The view's depth is marched at mip `level`;
/// `duv_x` and `duv_y` are the quad's atlas derivatives, which pick the mip
/// level of the colour and normal at the surface found.
fn view_sample(
    params: ImpostorParams,
    albedo_atlas: texture_2d<f32>,
    normal_atlas: texture_2d<f32>,
    depth_atlas: texture_2d<f32>,
    depth_channel: u32,
    atlas_sampler: sampler,
    cell: vec2<u32>,
    start: vec3<f32>,
    end: vec3<f32>,
    level: f32,
    duv_x: vec2<f32>,
    duv_y: vec2<f32>,
) -> ViewSample {
    var out: ViewSample;
    let basis = view_basis(view_direction(cell, params.frames, params.lowest_elevation));

    // A view seen from nearly edge-on, or from behind, can't tell.
    out.known = false;
    let facing = dot(normalize(end - start), basis[2]);
    if facing > -0.05 {
        return out;
    }

    // The ray across the view: where it is on the view's square, and its
    // height towards the view's camera, -1 to 1 over the bounding sphere.
    // Both change linearly along the ray, since the view is orthographic.
    let entry = vec3<f32>(square(params, start, basis), height(params, start, basis));
    let exit = vec3<f32>(square(params, end, basis), height(params, end, basis));
    let marched = march_view(
        albedo_atlas, depth_atlas, depth_channel, atlas_sampler, params.frames, cell, entry, exit, level,
    );

    // Where the ray meets the surface, or the view's best guess.
    out.known = marched.hit >= 0.0 || !marched.blocked;
    var s = marched.hit;
    if marched.hit < 0.0 {
        if marched.guess < 0.0 {
            return out;
        }
        s = marched.guess;
    }

    let at = cell_uv(params.frames, normal_atlas, cell, mix(entry.xy, exit.xy, s), level);
    let albedo = textureSampleGrad(albedo_atlas, atlas_sampler, at, duv_x, duv_y);
    let stored = textureSampleGrad(normal_atlas, atlas_sampler, at, duv_x, duv_y);
    out.color = albedo.rgb;
    out.coverage = albedo.a;
    out.normal = stored.xyz * 2.0 - 1.0;
    out.position = mix(start, end, s);
    out.across = mix(entry.xy, exit.xy, s);
    return out;
}

/// What `march_view` found along a ray, as shares of the way from its
/// entry to its exit.
struct March {
    /// Where the ray first meets the surface the view saw, or -1 if it
    /// never does.
    hit: f32,
    /// Where the ray first passed under the edge of a nearer surface, or -1
    /// if it never did: the view's best guess when it can't tell.
    guess: f32,
    /// Whether the ray passed under the edge of a nearer surface. Unless it
    /// also met a surface, the view can't tell what the ray meets.
    blocked: bool,
}

/// Marches the ray from `entry` to `exit` across the view in atlas cell
/// `cell`, of an atlas with `frames` views along each side, at mip `level`,
/// reading depth from channel `depth_channel` of `depth_atlas`. Each end is
/// its place on the view's square and its height towards the view's
/// camera, all -1 to 1 over the bounding sphere (see `square` and
/// `height`).
///
/// Each view stores only the surface nearest its own camera, as a height
/// towards it. Finding where the ray first falls below that height lines
/// the three blended views up on the same surface, which is what keeps
/// their outlines from doubling.
fn march_view(
    albedo_atlas: texture_2d<f32>,
    depth_atlas: texture_2d<f32>,
    depth_channel: u32,
    atlas_sampler: sampler,
    frames: u32,
    cell: vec2<u32>,
    entry: vec3<f32>,
    exit: vec3<f32>,
    level: f32,
) -> March {
    // Step about one texel at a time across the view, so thin parts aren't
    // stepped over; far impostors march at a coarse mip in a few steps.
    let view_texels = f32(textureDimensions(depth_atlas).x) / f32(frames) * exp2(-level);
    let texels = length(exit.xy - entry.xy) * 0.5 * view_texels;
    let steps = u32(clamp(ceil(texels), f32(MIN_STEPS), f32(MAX_STEPS)));

    // Where the ray first comes down onto the stored surface inside the
    // view's silhouette.
    //
    // A ray that passes under the edge of a nearer surface (a jump, below)
    // is behind it, and the view can't tell what it meets there unless it
    // comes out and meets a surface further on.
    //
    // Uncovered texels hold the depth of the nearest covered one, which is
    // no surface at all, so a ray beside the silhouette passes through them
    // once it is below that depth. If it then crosses into the silhouette
    // it meets the side of the depth the view stores, not anything the view
    // saw, so this view shows nothing there; the views on that side of the
    // object show it instead.
    let across = length(exit.xy - entry.xy);
    var above = 0.0;
    var gap_above = 0.0;
    var out: March;
    out.hit = -1.0;
    out.guess = -1.0;
    out.blocked = false;
    var below = false;
    for (var i = 0u; i <= steps; i += 1u) {
        let s = f32(i) / f32(steps);
        let point = mix(entry, exit, s);
        let gap_here = gap(frames, depth_atlas, depth_channel, atlas_sampler, cell, point, level);
        if gap_here > 0.0 {
            below = false;
            above = s;
            gap_above = gap_here;
            continue;
        }
        if below {
            if !out.blocked && covers(frames, albedo_atlas, atlas_sampler, cell, point.xy, level) {
                break;
            }
            continue;
        }

        // Coming down from above. Where a nearer surface begins, the stored
        // depth jumps towards the camera, and the ray falls below it without
        // ever meeting it; a surface the ray meets rises no more steeply than
        // `jump_limit` allows. A jump plain across the whole step needs no
        // narrowing down. The best guess for a view that sees nothing else is
        // the nearer surface there.
        var crossing = s;
        var jump = false;
        if i > 0u {
            let rise = (point.z - gap_here) - (mix(entry.z, exit.z, above) - gap_above);
            jump = rise > jump_limit((s - above) * across);
            if !jump {
                // Find where the ray crosses the depth between the two
                // steps, since a ray grazing the silhouette may cross it
                // only briefly.
                let found = cross_depth(
                    frames, depth_atlas, depth_channel, atlas_sampler, cell, entry, exit, above, s, level,
                );
                crossing = found.at;
                jump = found.jump;
            }
        }
        if jump {
            below = true;
            out.blocked = true;
            if out.guess < 0.0 {
                out.guess = crossing;
            }
            continue;
        }

        // See whether the view saw the object where the ray crosses.
        if covers(frames, albedo_atlas, atlas_sampler, cell, mix(entry.xy, exit.xy, crossing), level) {
            out.hit = crossing;
            break;
        }
        below = true;
    }
    return out;
}

/// Where, between `above` and `below` along the ray from `entry` to `exit`
/// (see `march_view`), the ray crosses the depth view `cell` stores, given
/// that it is above it at `above` and not at `below`: the step is halved a
/// few times, then the crossing taken on the straight line between its
/// ends. Also says whether the stored depth jumps there (see `jump_limit`)
/// rather than holding a surface the ray meets.
fn cross_depth(
    frames: u32,
    depth_atlas: texture_2d<f32>,
    depth_channel: u32,
    atlas_sampler: sampler,
    cell: vec2<u32>,
    entry: vec3<f32>,
    exit: vec3<f32>,
    above: f32,
    below: f32,
    level: f32,
) -> Crossing {
    var high = above;
    var low = below;
    for (var i = 0u; i < REFINE_STEPS; i += 1u) {
        let middle = (high + low) * 0.5;
        if gap(frames, depth_atlas, depth_channel, atlas_sampler, cell, mix(entry, exit, middle), level) <= 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    let gap_high = gap(frames, depth_atlas, depth_channel, atlas_sampler, cell, mix(entry, exit, high), level);
    let gap_low = gap(frames, depth_atlas, depth_channel, atlas_sampler, cell, mix(entry, exit, low), level);
    var out: Crossing;
    out.at = mix(high, low, clamp(gap_high / max(gap_high - gap_low, 1e-6), 0.0, 1.0));

    // How far the stored depth rises across the narrowed step.
    let rise = (mix(entry.z, exit.z, low) - gap_low) - (mix(entry.z, exit.z, high) - gap_high);
    out.jump = rise > jump_limit((low - high) * length(exit.xy - entry.xy));
    return out;
}

/// Where `cross_depth` found the ray crossing the stored depth, as a share
/// of the way along it, and whether the depth jumps there.
struct Crossing {
    at: f32,
    jump: bool,
}

/// How far a point on the ray, given as its place on the view's square and
/// its height (see `march_view`), is above the surface view `cell` stores
/// there, in channel `depth_channel` of `depth_atlas`. Off the view's
/// square nothing is stored, so the point is above it.
fn gap(
    frames: u32,
    depth_atlas: texture_2d<f32>,
    depth_channel: u32,
    atlas_sampler: sampler,
    cell: vec2<u32>,
    point: vec3<f32>,
    level: f32,
) -> f32 {
    if any(abs(point.xy) > vec2<f32>(1.0)) {
        return 1.0;
    }
    let at = cell_uv(frames, depth_atlas, cell, point.xy, level);
    let stored = textureSampleLevel(depth_atlas, atlas_sampler, at, level)[depth_channel];
    return point.z - (stored * 2.0 - 1.0);
}

/// Whether view `cell` saw the object at `across` on its square, at mip
/// `level`: whether the texel there survives the impostor's cut-out.
fn covers(
    frames: u32,
    albedo_atlas: texture_2d<f32>,
    atlas_sampler: sampler,
    cell: vec2<u32>,
    across: vec2<f32>,
    level: f32,
) -> bool {
    let alpha = textureSampleLevel(albedo_atlas, atlas_sampler, cell_uv(frames, albedo_atlas, cell, across, level), level).a;
    return alpha >= 0.5;
}

/// The fewest and most steps `march_view` marches each view in, and how
/// many times it then halves the step that reached the surface.
const MIN_STEPS: u32 = 6u;
const MAX_STEPS: u32 = 16u;
const REFINE_STEPS: u32 = 3u;

/// The most the stored depth may rise across a stretch of `march_view`'s
/// march that moves `sideways` across the view's square, for the ray to be
/// meeting a surface rather than passing under the edge of a nearer one.
///
/// Filtering turns a jump in depth into a ramp one texel wide, far steeper
/// than any surface the view sees well, so the limit is a slope, plus the
/// depth's own rounding. Across a long stretch a small jump stays under it;
/// `cross_depth` tests again across the stretch it narrows down.
fn jump_limit(sideways: f32) -> f32 {
    return MAX_SLOPE * sideways + DEPTH_STEP;
}

/// The steepest stored surface `jump_limit` lets a ray meet, as height risen
/// per unit across the square: surfaces turned more than about 76° from the
/// view, which the view barely sees, count as edges.
const MAX_SLOPE: f32 = 4.0;

/// Two steps of the 8-bit depth the atlas stores, in height units.
const DEPTH_STEP: f32 = 4.0 / 255.0;

/// The height of `point`, in the object's coordinates, towards the camera
/// of the view with axes `basis`: -1 to 1 over the bounding sphere, as the
/// normal atlas stores depth.
fn height(params: ImpostorParams, point: vec3<f32>, basis: mat3x3<f32>) -> f32 {
    return dot(point - params.center, basis[2]) / params.radius;
}

/// Where `point`, in the object's coordinates, lies across the view with
/// axes `basis`: -1 to 1 over the bounding sphere, x to the right and y up.
fn square(params: ImpostorParams, point: vec3<f32>, basis: mat3x3<f32>) -> vec2<f32> {
    let offset = point - params.center;
    return vec2<f32>(dot(offset, basis[0]), dot(offset, basis[1])) / params.radius;
}

/// The atlas position in cell `cell` of `across`, a position across its
/// view as `square` gives it, for sampling at mip `level`, which must be no
/// more than the atlas's last level. The atlas has `frames` views along
/// each side and is as large as `atlas`, any of the impostor's full-size
/// textures.
///
/// Positions are kept half a texel inside the cell at that level and the
/// one above it, so filtering never reaches into the neighbouring view.
fn cell_uv(frames: u32, atlas: texture_2d<f32>, cell: vec2<u32>, across: vec2<f32>, level: f32) -> vec2<f32> {
    let f = f32(frames);
    let view_size = f32(textureDimensions(atlas).x) / f;
    let inset = 0.5 * exp2(floor(level) + 1.0) / view_size;
    let in_cell = vec2<f32>(across.x * 0.5 + 0.5, 0.5 - across.y * 0.5);
    return (vec2<f32>(cell) + clamp(in_cell, vec2<f32>(inset), vec2<f32>(1.0 - inset))) / f;
}

/// The depth to write for `surface` as `camera` sees it, for
/// `@builtin(frag_depth)`.
///
/// Shadow cameras write it a little farther from the light. The surface
/// blended for the light's view and the one blended for the camera's differ
/// slightly, by more than ordinary shadow bias covers, which would speckle
/// impostors with their own shadow.
fn surface_depth(camera: ImpostorCamera, surface: ImpostorSurface) -> f32 {
    var position = surface.world_position;
    if camera.shadow {
        var away: vec3<f32>;
        if camera.orthographic {
            away = -camera.backward;
        } else {
            away = normalize(position - camera.position);
        }
        position += away * surface.world_radius * SHADOW_OFFSET;
    }
    return view_depth(camera, position);
}

/// How far shadow cameras move impostor surfaces away from the light, as a
/// share of the bounding sphere's radius.
const SHADOW_OFFSET: f32 = 0.5;

/// The depth `world_position` has as `camera` sees it, for
/// `@builtin(frag_depth)`.
fn view_depth(camera: ImpostorCamera, world_position: vec3<f32>) -> f32 {
    let clip = camera.clip_from_world * vec4<f32>(world_position, 1.0);
    return clip.z / clip.w;
}
