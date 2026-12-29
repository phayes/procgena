// The outline of a tree's crown: a rounded shell that limbs spread out to and stay inside
// of, and the point that conifers narrow to.
import package::flora_common::{p, axes, radial};
import package::flora_limb::axis_at;

// Centre, sizes and strength of the rounded outline. The trunk must be finished first.
struct Shell {
    axis: vec3f,
    middle: f32,
    top: f32,
    wide: f32,
    depth: f32,
}

fn crown_shell() -> Shell {
    let flat = p.s.flat > 0.0;
    let foot = p.height * p.start;
    let top = p.height * 0.965;
    let middle = foot + (top - foot) * select(0.4, 0.68, flat);
    let centre = u32(floor(0.7 * f32(axes[0].segments) + 0.5));
    return Shell(axes[0].points[centre].xyz, middle, top, p.height * p.spread, 1.5 * (middle - foot));
}

// Where a limb at height fraction `u` ends, when it grows towards `angle`. `jitter` moves
// the end in or out.
fn shell_point(shell: Shell, angle: f32, u: f32, jitter: f32) -> vec3f {
    let spread = clamp(jitter, 0.84, 1.08);
    if p.s.flat > 0.0 {
        let out = shell.wide * 0.86 * spread * pow(1.0 - u, 0.6);
        let end = shell.axis + radial(angle) * out;
        return vec3f(end.x, shell.top * (0.85 + 0.1 * u), end.z);
    }

    // The lowest limb stands alone, so it stays shorter. The highest ones close over the
    // middle.
    let s = min(0.97, 1.4 * u - 0.42);
    let peak = max(0.0, (u - 0.75) / 0.25);
    let k = 0.77 * spread * (1.0 - 0.24 * pow(1.0 - u, 7.0)) * (1.0 - peak) + 0.9 * peak;
    let out = shell.wide * sqrt(1.0 - s * s) * k * (1.0 - 0.55 * peak);
    let end = shell.axis + radial(angle) * out;
    return vec3f(end.x, shell.middle + s * k * select(shell.depth, shell.top - shell.middle, s > 0.0), end.z);
}

// Moves a point outside the shell back to it. `limit` is the share of the shell's size to
// stay within.
fn trim_to_shell(shell: Shell, point: vec3f, limit: f32) -> vec3f {
    let centre = vec3f(shell.axis.x, shell.middle, shell.axis.z);
    let offset = point - centre;
    let tall = select(shell.depth, shell.top - shell.middle, offset.y > 0.0);
    let far = length(offset / vec3f(shell.wide, tall, shell.wide));
    if far <= limit {
        return point;
    }
    return centre + offset * (limit / far);
}

// How much of their usual size the limbs, twigs and leaves at height `y` have, so that the
// crown of a conifer closes in a point.
fn point_scale(y: f32) -> f32 {
    if p.s.spired == 0u {
        return 1.0;
    }
    return min(1.0, 0.16 + (axis_at(0u, 1.0).y - y) / (p.s.taper_band * p.height));
}
