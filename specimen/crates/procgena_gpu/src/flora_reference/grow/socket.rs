//! Sockets where limbs and surface roots grow out of the trunk.
//!
//! Both blend their first rings into the trunk's position, normal, tint and
//! bark coordinates. The trunk must be the first strip in the wood surface.

use std::f64::consts::TAU;

use glam::{DQuat, DVec3, Vec3};

use super::Trunk;
use crate::flora_reference::rng::Rng;
use crate::flora_reference::{Plan, Recipe, Surface};

/// Where a scaffold branch leaves the trunk, in the transported trunk frame.
pub(super) struct Junction {
    /// The first branch ring clear of the trunk.
    pub(super) k: usize,
    /// Rings added to the strip for the collar.
    pub(super) extra: usize,
    /// Centre on the bark, radius of influence and outward direction.
    pub(super) focus: [f64; 7],
    /// The branch's first point, on the trunk's axis.
    origin: DVec3,
    /// Unit direction of the branch.
    direction: DVec3,
    /// Unit axes along the trunk, out of the bark and around the trunk.
    tangent: DVec3,
    out: DVec3,
    across: DVec3,
    /// Trunk radius at the socket.
    trunk_radius: f64,
    /// Climb along the trunk per unit of outward travel.
    rise: f64,
    /// Distance between trunk rows.
    pitch: f64,
    /// Fractional trunk rows of the branch's origin and its exit.
    row: f64,
    centre: f64,
    /// Angle of the branch around the trunk.
    angle: f64,
}

/// Locates the first unobstructed ring of a scaffold branch. Works in the
/// transported trunk frame so the attachment also follows a leaning tree.
pub(super) fn junction(
    trunk: &Trunk,
    wood: &Surface,
    t: f64,
    points: &[DVec3],
    radius: f64,
) -> Option<Junction> {
    if t <= 0.05 || t >= 0.97 {
        return None;
    }
    let path = &trunk.path;
    let last = (path.len() - 1) as f64;
    let row = t * last;
    let i = (row.round() as usize).clamp(1, path.len() - 2);
    let chord = path[i + 1] - path[i - 1];
    if chord.length_squared() < 1e-12 {
        return None;
    }
    let tangent = chord.normalize();

    // The side count need not be divisible by 2 or 4, so round to a column.
    let sides = trunk.sides as f64;
    let radial = |s: f64| {
        let column = s.round() as usize;
        read(&wood.pos, i * (trunk.sides + 1) + column) - path[i]
    };
    let x = radial(0.0);
    let r = (x.length()
        + radial(sides / 2.0).length()
        + radial(sides / 4.0).length()
        + radial(3.0 * sides / 4.0).length())
        / 4.0;
    if radius > 0.95 * r || radius < 0.06 * r || x.length_squared() < 1e-12 || !r.is_finite() {
        return None;
    }
    let x = x.normalize();
    let y = tangent.cross(x);
    if y.length_squared() < 1e-12 {
        return None;
    }
    let y = y.normalize();

    let origin = points[0];
    let furthest = ((points.len() - 1) as f64 * 0.6) as usize;
    for (k, &point) in points.iter().enumerate().take(furthest + 1).skip(1) {
        let d = point - origin;
        let out = d - tangent * d.dot(tangent);
        if out.length() < r + 1.3 * radius {
            continue;
        }
        let out = out.normalize();
        let direction = d.normalize();
        let sine = direction.dot(out);
        if sine < 0.27 {
            return None;
        }
        let rise = direction.dot(tangent) / sine;
        let pitch = chord.length() / 2.0;
        let centre = row + r * rise / pitch;
        if centre + 1.7 * radius / (pitch * sine) >= last {
            return None;
        }
        let exit = origin + direction * (r / sine);
        return Some(Junction {
            k,
            extra: 5,
            focus: [exit.x, exit.y, exit.z, radius * 2.25, out.x, out.y, out.z],
            origin,
            direction,
            tangent,
            out,
            across: tangent.cross(out),
            trunk_radius: r,
            rise,
            pitch,
            row,
            centre,
            angle: out.dot(y).atan2(out.dot(x)),
        });
    }
    None
}

impl Junction {
    /// Converts an offset around the limb into a fractional trunk row and
    /// column.
    fn footprint(&self, trunk: &Trunk, offset: DVec3) -> (f64, f64) {
        let vertical = offset.dot(self.tangent) - self.rise * offset.dot(self.out);
        let bend = (1.47 * offset.dot(self.across) / self.trunk_radius)
            .clamp(-0.96, 0.96)
            .asin();
        let stretch = if vertical < 0.0 { 1.68 } else { 1.38 };
        let sag = self.rise * self.trunk_radius * (1.0 - bend.cos());
        let row = self.centre + (vertical * stretch - sag) / self.pitch;
        (
            row.clamp(0.0, trunk.path.len() as f64 - 1.001),
            (self.angle + bend) * trunk.sides as f64 / TAU,
        )
    }

    /// Continues the trunk's UVs down the sides of the collar. Rolls the
    /// chart over the lip rather than stretching a single texel along it.
    fn project(
        &self,
        trunk: &Trunk,
        wood: &Surface,
        point: DVec3,
        surface_point: DVec3,
    ) -> [f64; 2] {
        let offset = point - self.origin;
        let side = offset.dot(self.across);
        let height = offset.dot(self.tangent);
        let bend = side.atan2(offset.dot(self.out));
        let vertical = height - self.rise * self.trunk_radius;
        let roll = point.distance(surface_point) * 0.31 / side.hypot(vertical).max(0.001);
        let row = (self.row + (height - roll * vertical) / self.pitch)
            .clamp(0.0, trunk.path.len() as f64 - 1.001);
        let angle = self.angle + bend - roll * side / self.trunk_radius;
        Patch::locate(trunk, row, angle * trunk.sides as f64 / TAU).uv(trunk, wood)
    }
}

/// Reshapes the first `joint.k + joint.extra` rows of a branch strip into a
/// collar that meets the trunk. The ring at the end of the collar is kept.
#[allow(
    clippy::too_many_arguments,
    reason = "the strip layout and its outputs belong to the caller"
)]
pub(super) fn fit_junction(
    trunk: &Trunk,
    wood: &mut Surface,
    joint: &Junction,
    start: usize,
    sides: usize,
    points: &[DVec3],
    tile_height: f64,
    joints: &mut Vec<[f32; 4]>,
) {
    let rows = joint.k + joint.extra;
    for s in 0..=sides {
        let end = start + rows * (sides + 1) + s;
        let tip = read(&wood.pos, end);
        let normal = read(&wood.nor, end);
        let tint = read(&wood.tint, end);
        let [end_u, end_v] = wood.uv[end];
        let offset = tip - points[joint.k];
        let (row, col) = joint.footprint(trunk, offset);
        let base = Patch::locate(trunk, row, col).sample(wood);

        // Leave the root just under the bark, then bend from the trunk tangent
        // plane into the original branch tangent. Keep the distal ring
        // untouched.
        let r = offset.length();
        let root = base.pos - base.normal * (0.09 * r);
        let a = base.pos.lerp(tip, 0.57);
        let a = a + base.normal * (0.09 * r - (a - base.pos).dot(base.normal));
        let len = tip.distance(root);
        let b = tip - joint.direction * (0.38 * len).min(1.22 * r);

        for j in 0..=rows {
            let id = start + j * (sides + 1) + s;
            let t = j as f64 / rows as f64;
            let f = 1.0 - t;
            let w = smoothstep(t, 0.12, 0.93);
            let point = root * (f * f * f)
                + a * (3.0 * t * f * f)
                + b * (3.0 * t * t * f)
                + tip * (t * t * t);
            wood.pos[id] = point.as_vec3().to_array();
            wood.nor[id] = base
                .normal
                .lerp(normal, w)
                .normalize_or_zero()
                .as_vec3()
                .to_array();
            wood.tint[id] = base.tint.lerp(tint, w).as_vec3().to_array();
            wood.uv[id] = [end_u, (f64::from(end_v) - f * len / tile_height) as f32];

            // Project the first part of the strip into the parent grain.
            let [u, v] = joint.project(trunk, wood, point, base.pos);
            let mix = 1.0 - smoothstep(t, 0.06, 0.55);
            joints.push([id as f32, u as f32, v as f32, mix as f32]);
        }
    }
}

/// A point inside one triangle of the trunk mesh.
struct Patch {
    corners: [usize; 3],
    weights: [f64; 3],
    /// Whole turns around the trunk, unwrapped from the column.
    turn: f64,
}

/// Trunk attributes interpolated at a [`Patch`].
struct Sample {
    pos: DVec3,
    normal: DVec3,
    tint: DVec3,
}

impl Patch {
    /// Finds the same triangle as the trunk mesh. Unwraps before
    /// interpolation so a socket crossing the cylindrical UV seam doesn't
    /// smear the grain.
    fn locate(trunk: &Trunk, row: f64, col: f64) -> Self {
        let sides = trunk.sides as f64;
        let mut turn = (col / sides).floor();
        let mut col = col - sides * turn;
        // A tiny negative column rounds up to a full turn. Start the next turn
        // instead, so the far corner stays inside the trunk.
        if col >= sides {
            col = 0.0;
            turn += 1.0;
        }
        let stride = trunk.sides + 1;
        let a = row as usize * stride + col as usize;
        let u = col.fract();
        let v = row.fract();
        let b = a + if u > v { 1 } else { stride };
        Self {
            corners: [a, b, a + stride + 1],
            weights: [1.0 - u.max(v), (u - v).abs(), u.min(v)],
            turn,
        }
    }

    fn sample(&self, wood: &Surface) -> Sample {
        let [a, b, c] = self.corners;
        let [wa, wb, wc] = self.weights;
        let mix = |values: &[[f32; 3]]| {
            read(values, a) * wa + read(values, b) * wb + read(values, c) * wc
        };
        Sample {
            pos: mix(&wood.pos),
            normal: mix(&wood.nor).normalize_or_zero(),
            tint: mix(&wood.tint),
        }
    }

    fn uv(&self, trunk: &Trunk, wood: &Surface) -> [f64; 2] {
        let [a, b, c] = self.corners.map(|corner| wood.uv[corner].map(f64::from));
        let [wa, wb, wc] = self.weights;
        [
            a[0] * wa + b[0] * wb + c[0] * wc + self.turn * trunk.loops,
            a[1] * wa + b[1] * wb + c[1] * wc,
        ]
    }
}

/// Grows roots along the ground from the foot of the trunk's flare.
pub(super) struct Roots {
    rng: Rng,
    relief: Rng,
    forks: Rng,
    /// Roots traced so far.
    index: usize,
    /// The root in the current group of three that stays low.
    shallow: usize,
}

/// One root or fork to sweep along the ground.
struct Run {
    base: DVec3,
    direction: DVec3,
    length: f64,
    width: f64,
    /// Keeps the crest close to the ground.
    low: bool,
    /// Distance from the base to the edge of the trunk.
    foot: f64,
    fork: bool,
}

/// A cross section of a root.
struct Section {
    centre: DVec3,
    half_width: f64,
    height: f64,
}

impl Roots {
    pub(super) fn new(p: &Recipe) -> Self {
        Self {
            rng: Rng::new(p.seed ^ 0x4f1b_bcdd),
            relief: Rng::new(p.seed ^ 0x221b_1097),
            forks: Rng::new(p.seed ^ 0x02c3_59b1),
            index: 0,
            shallow: 0,
        }
    }

    /// Keeps the seeded direction and the exposure bias of the original
    /// anchors, but not their Y coordinates. A height-based attachment can
    /// otherwise leave the entire root above ground on a tall tree with a
    /// slender stem.
    pub(super) fn trace(&mut self, p: &Recipe, trunk: &Trunk, plan: &mut Plan, points: &[DVec3]) {
        let r = p.radius;
        let amount = p.surface_roots;
        let delta = (points[points.len() - 1] - points[0]).with_y(0.0);
        let load = (delta.length() / r).clamp(1.0, 4.8);
        let (direction, radius) = collar(trunk, &plan.wood, delta.normalize_or_zero(), r);
        let start = (r * 0.38).min(radius * 0.35);
        let foot = radius - start;
        if self.index.is_multiple_of(3) {
            self.shallow = self.index + (self.relief.next_f64() * 3.0) as usize;
        }
        let low = self.index == self.shallow;
        let major = self.index.is_multiple_of(2);
        self.index += 1;

        // The draws below share one stream, so their order matters.
        let reach = if major {
            0.86 + self.rng.next_f64() * 1.09
        } else {
            0.07 + self.rng.next_f64() * 0.71
        };
        let stub = (0.05 + self.rng.next_f64() * 0.17) * p.flare.min(1.0);
        let length = foot + r * load * (stub + amount * reach);
        let width = r
            * if major { 0.51 } else { 0.37 }
            * (0.86 + self.rng.next_f64() * 0.28)
            * (0.89 + 0.17 * p.flare);
        let run = Run {
            base: direction * start,
            direction,
            length,
            width,
            low,
            foot,
            fork: false,
        };
        let sections = sweep(&run, &mut self.rng, p, trunk, plan);

        if major && amount > 0.0 {
            // This exact centre ring is kept by every reduced mesh. Start the
            // fork inside it and let the fork emerge as more root is exposed.
            let mid = sections.len() / 2;
            let turn = if self.forks.next_f64() < 0.5 {
                1.0
            } else {
                -1.0
            };
            let angle = turn * (0.43 + self.forks.next_f64() * 0.58);
            let along = (sections[mid + 1].centre - sections[mid - 1].centre).normalize_or_zero();
            let span = length * (0.23 + 0.245 * self.forks.next_f64()) * (0.15 + 0.85 * amount);
            let fork = Run {
                base: sections[mid].centre,
                direction: DQuat::from_rotation_y(angle) * along,
                length: span,
                width: sections[mid].half_width * 0.73 * amount.sqrt(),
                low,
                foot: 0.0,
                fork: true,
            };
            sweep(&fork, &mut self.forks, p, trunk, plan);
        }
    }
}

/// Finds the foot of the actual flare in this root's sector, returning its
/// direction and distance. On a tree with buttresses this can be several times
/// the nominal trunk radius `r`, which is the fallback.
fn collar(trunk: &Trunk, wood: &Surface, direction: DVec3, r: f64) -> (DVec3, f64) {
    let mut best = f64::NEG_INFINITY;
    let mut foot = None;
    for i in 0..trunk.sides {
        let rim = read(&wood.pos, i).with_y(0.0);
        let radius = rim.length();
        let alignment = direction.dot(rim) / radius;
        if alignment < 0.97 {
            continue;
        }
        let score = radius + r * 5.0 * (alignment - 1.0);
        if score > best {
            best = score;
            foot = Some(rim);
        }
    }
    foot.map_or((direction, r), |foot| {
        (foot.normalize_or_zero(), foot.length())
    })
}

/// Fades the trunk's own normals, colour and grain over the emerging ridge,
/// for the vertex about to be added at `pos`.
fn blend(
    trunk: &Trunk,
    plan: &mut Plan,
    r: f64,
    start_angle: f64,
    pos: DVec3,
    normal: &mut DVec3,
    colour: &mut DVec3,
) {
    let path = &trunk.path;
    let mut i = 0;
    while i < path.len() - 2 && path[i + 1].y < pos.y {
        i += 1;
    }
    let t = ((pos.y - path[i].y) / (path[i + 1].y - path[i].y).max(0.0001)).clamp(0.0, 0.999);
    let centre = path[i].lerp(path[i + 1], t);
    // Measure from the root's own direction to keep its columns continuous.
    let offset = (centre.z - pos.z).atan2(pos.x - centre.x) - start_angle;
    let angle = start_angle + offset.sin().atan2(offset.cos());
    let patch = Patch::locate(trunk, i as f64 + t, angle * trunk.sides as f64 / TAU);
    let base = patch.sample(&plan.wood);
    let mix = 1.0 - smoothstep(pos.distance(base.pos) / r, 0.08, 0.94);
    if mix == 0.0 {
        return;
    }
    let [u, v] = patch.uv(trunk, &plan.wood);
    plan.joints
        .push([plan.wood.count() as f32, u as f32, v as f32, mix as f32]);
    *colour = colour.lerp(base.tint, mix);
    *normal = normal.lerp(base.normal, mix).normalize_or_zero();
}

/// Adds one root or fork to the wood and returns its cross sections.
///
/// The same root collar grows into a surface run as the amount increases. A
/// cross section has its seam on the ground and a rounded, raised crest.
fn sweep(run: &Run, rng: &mut Rng, p: &Recipe, trunk: &Trunk, plan: &mut Plan) -> Vec<Section> {
    let &Run {
        base,
        direction,
        length,
        width,
        low,
        foot,
        fork,
    } = run;
    let r = p.radius;
    let side = direction.cross(DVec3::Y);
    let phase = rng.next_f64() * TAU;
    let start_angle = (-direction.z).atan2(direction.x);
    let curve = (rng.next_f64() - 0.5) * 0.24;
    let drift = (rng.next_f64() - 0.5) * 0.43;
    let (segments, sides) = if fork {
        (8, 8)
    } else if p.surface_roots == 0.0 {
        (8, 10)
    } else if p.detail == "closeup" {
        (24, 16)
    } else {
        (16, 12)
    };
    plan.grids.push([segments, sides, if fork { 2 } else { 1 }]);
    plan.links.push([-1.0, 0.0, 0.0]);

    // Build the sections first so the normals follow the actual varying slope.
    let sections: Vec<Section> = (0..=segments)
        .map(|i| {
            let t = i as f64 / segments as f64;
            let d = length * t;
            let bend = t
                * (curve * (7.0 * t + phase).sin() + drift * t + 0.018 * (14.0 * t - phase).sin());
            let centre = base + direction * d + side * (length * bend);
            // The visible ridge subsides before it narrows to a point.
            let taper = 0.008 + 0.992 * (1.0 - 0.49 * t) * (1.0 - t.powi(5)).sqrt();
            let swell = 1.0 + 0.136 * (11.0 * t + phase).sin() + 0.064 * (19.0 * t - phase).sin();
            let shoulder = if fork {
                0.0
            } else {
                1.0 - smoothstep(d, 0.0, foot + r * 1.2)
            };
            // Bury the open first ring inside its parent, including slender
            // forks whose first section turns sharply across a broader root.
            let inlet = match (i, fork) {
                (0, true) => 0.38,
                (0, false) => 0.51,
                _ => 1.0,
            };
            let half_width = width * taper * swell * (1.0 + 0.59 * shoulder) * inlet;
            let (crest, lift) = if low {
                (0.25 + 0.065 * (13.0 * t + phase).sin(), 0.13)
            } else {
                (0.94 + 0.16 * (8.0 * t + phase).sin(), 1.38)
            };
            let height =
                half_width * (crest + lift * shoulder) * (1.0 - 0.99 * smoothstep(t, 0.54, 1.0));
            Section {
                centre,
                half_width,
                height,
            }
        })
        .collect();

    let paper = p.bark_type == "paper" || p.bark_type == "scroll";
    let stain = if paper { 0.82 } else { 0.23 };
    let mut distance = 0.0;
    for (i, section) in sections.iter().enumerate() {
        let t = i as f64 / segments as f64;
        let prev = &sections[i.saturating_sub(1)];
        let next = &sections[(i + 1).min(segments)];
        distance += section.centre.distance(prev.centre);
        let chord = next.centre - prev.centre;
        let slope = (prev.height - next.height) / chord.length();
        let tangent = chord.normalize_or_zero();
        let across = tangent.cross(DVec3::Y);
        let exposed = if fork {
            1.0
        } else {
            smoothstep((distance - foot) / r, -0.3, 1.9)
        };
        let earth = exposed * stain;
        for j in 0..=sides {
            let around = j as f64 / sides as f64;
            let a = TAU * j as f64 / sides as f64;
            // Only the top of a partly buried root is visible. Flatten the
            // underside so the outer edges make contact along the ground.
            let rise = (-a.cos()).max(0.0);
            let ridge =
                1.0 + 0.046 * (5.0 * a + t * 5.0 + phase).sin() + 0.034 * (3.0 * a - t * 8.0).cos();
            let pos = (section.centre - across * (a.sin() * section.half_width * ridge))
                .with_y(section.height * rise * ridge);
            let normal =
                (across * (-a.sin() * section.height)).with_y(-a.cos() * section.half_width);
            let mut normal = (normal + tangent * (slope * rise * normal.y)).normalize_or_zero();
            let shade = (0.24 + 0.65 * rise) * (1.0 - 0.36 * t);
            let mut colour =
                DVec3::new(1.0 - 0.88 * earth, 1.0 - earth, 1.0 - 1.065 * earth) * shade;
            if !fork && distance < foot + r {
                blend(trunk, plan, r, start_angle, pos, &mut normal, &mut colour);
            }
            let b = plan.wood.count();
            plan.wood.vertex(
                pos,
                normal,
                around + phase,
                distance / p.bark_scale + phase,
                colour,
            );
            if i > 0 && j > 0 {
                plan.wood.quad(b - sides - 2, b - sides - 1, b, b - 1);
            }
        }
    }
    sections
}

/// Reads one packed attribute at full precision.
fn read(values: &[[f32; 3]], i: usize) -> DVec3 {
    Vec3::from_array(values[i]).as_dvec3()
}

/// Hermite step from 0 at `min` to 1 at `max`.
fn smoothstep(x: f64, min: f64, max: f64) -> f64 {
    let t = ((x - min) / (max - min)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
