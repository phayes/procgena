//! The same cluster skeleton feeds free-standing specimens and tree slots.
//! Profile parameters follow procgena_fruit::mesh. The shader samples each
//! body, calyx, petal and dome in its item's local frame.
use super::{Specimen, plan::*};
use glam::{Quat, Vec3, Vec4};
use procgena_fruit::*;
use std::f32::consts::{PI, TAU};
type Attachment = ([u32; 2], Vec3, Quat, f32);

pub fn plan(spec: &Specimen, out: &mut Plan) -> Result<(), String> {
    let o = if spec.kind == "flower" {
        spec.options::<FlowerRecipe>()?
    } else {
        spec.options::<FruitRecipe>()?
    };
    let (seed, level) = (o.default_seed, o.game_level);
    let f = Fruit::new(o, seed, 0).map_err(|e| e.to_string())?;
    cluster(out, &f, level, None)
}

pub fn cluster(
    out: &mut Plan,
    f: &Fruit,
    d: ClusterDetail,
    attachment: Option<Attachment>,
) -> Result<(), String> {
    let o = f.options();
    let s = f.skeleton();
    let (_, origin, q, scale) = attachment.unwrap_or(([0; 2], Vec3::ZERO, Quat::IDENTITY, 1.));
    let world = |p: Vec3| origin + q * (p * scale);
    let tag = |p, i| attachment.map_or([p, i as u32], |a| a.0);
    let catkin = o.cluster.kind == ClusterKind::Catkin;
    let flat = !catkin && o.size < d.flat_item_size;
    let stride = if flat {
        1
    } else {
        d.item_stride.max(1) as usize
    };
    let sides = match d.item_detail {
        ItemDetail::Full => 6,
        ItemDetail::Simple => 3,
        ItemDetail::Minimal => 1,
    };
    let face = if o.facing == Facing::Outward {
        Vec3::Y
    } else {
        Vec3::Z
    };
    let up = match o.facing {
        Facing::Hang => Vec3::NEG_Y,
        Facing::Up => Vec3::Y,
        Facing::Outward => Vec3::Z,
    };
    let stalk = rgba(o.cluster.stalk_color).truncate().to_array();
    let tube = |out: &mut Plan, tag, points: &[Vec3], radius| {
        let start = out.data.len();
        out.tube(tag, points, radius, sides, stalk, face);
        // Transport frames in cluster space before rotating the slot.
        if out.data.len() > start {
            for row in out.data[start + 1..].as_chunks_mut::<2>().0 {
                row[0] = v(
                    world(Vec4::from_array(row[0]).truncate()),
                    row[0][3] * scale,
                );
                row[1] = if sides == 1 {
                    v(q * Vec4::from_array(row[1]).truncate(), 0.)
                } else {
                    (q * Quat::from_array(row[1])).to_array()
                };
            }
        }
    };
    if d.stalks {
        let mut used = vec![false; s.stalks.len()];
        for i in s.items.iter().step_by(stride) {
            let mut at = i.stalk;
            while let Some(j) = at {
                if used[j] {
                    break;
                }
                used[j] = true;
                at = s.stalks[j].parent;
            }
        }
        for (i, a) in s.stalks.iter().enumerate().filter(|(i, _)| used[*i]) {
            tube(out, tag(1, i), &a.points, a.radius);
        }
    }
    for (k, item) in s.items.iter().step_by(stride).enumerate() {
        let at = world(item.origin);
        let rot = q * item.orientation;
        let size = item.size * d.item_scale * scale;
        if size <= 0. {
            continue;
        }
        let m = (o.maturity + item.variation.maturity).clamp(0., 1.);
        let jitter = item.variation.shape;
        let hue = |c| turn_hue(rgba(c), item.variation.hue);
        let id = tag(2, k * stride);
        if out.count > 4_000_000 {
            return Err("Cluster exceeds the preview geometry budget".into());
        }
        match &o.item {
            ItemShape::Fruit(a) => {
                let size = size * (0.3 + 0.7 * m);
                let h = size * a.elongation * (1. + 0.15 * jitter[2]);
                let c = turn_hue(
                    rgba(a.unripe_color).lerp(rgba(a.color), m),
                    item.variation.hue,
                );
                if flat {
                    let t = k as f32 * 0.618034;
                    let (u, w) = face.any_orthonormal_pair();
                    let (sn, cs) = (TAU * (2. * t).fract()).sin_cos();
                    let n = Quat::from_axis_angle(u * cs + w * sn, 0.6 * t.fract()) * face;
                    let axis = item.orientation * Vec3::Y;
                    let along = (axis - n * n.dot(axis)).normalize_or(n.any_orthonormal_vector());
                    out.patch(DISC, id, [6, 1], END);
                    out.data.extend([
                        v(at + rot * Vec3::Y * h * 0.5, 0.),
                        v(q * along * h * 0.5, 0.),
                        v(q * n.cross(along) * size * 0.5, 0.),
                        c.to_array(),
                    ]);
                    continue;
                }
                let (seg, rings) = match d.item_detail {
                    ItemDetail::Full => (a.segments, a.rings),
                    ItemDetail::Simple => (
                        a.segments.min((a.segments / 2).max(6)),
                        a.rings.min((a.rings / 2).max(4)),
                    ),
                    ItemDetail::Minimal => (a.segments.min(5), a.rings.min(3)),
                };
                let stem = if !catkin && sides > 1 {
                    a.stem_length * size
                } else {
                    0.
                };
                let dip = a.top_dimple * 0.25 * h;
                out.patch(BERRY, id, [seg, rings], START | END);
                out.data.extend([
                    v(at, size * 0.5),
                    rot.to_array(),
                    [h, stem, dip, a.bottom_taper],
                    [
                        a.lobes as f32,
                        PI * jitter[0],
                        (a.lobe_depth * (1. + 0.5 * jitter[1])).clamp(0., 0.95),
                        0.,
                    ],
                    c.to_array(),
                    hue(a.blush_color).to_array(),
                    v(
                        q * (face + up).normalize(),
                        (a.blush_amount * item.variation.blush).clamp(0., 1.) * m,
                    ),
                ]);
                if stem > 0. {
                    let (sn, cs) = item.variation.stem_turn.sin_cos();
                    let points = [0., 0.25, 0.5, 0.75, 1.].map(|t| {
                        item.origin
                            + item.orientation
                                * ((Vec3::new(cs, 0., sn)
                                    * a.stem_curve
                                    * 0.3
                                    * stem
                                    * (PI * t).sin()
                                    + Vec3::Y * t * (stem + dip))
                                    / scale)
                    });
                    tube(out, id, &points, a.stem_radius * size / scale);
                }
                if a.calyx && d.item_detail == ItemDetail::Full {
                    out.patch(SEPALS, id, [5, 0], 0);
                    out.data.extend([
                        v(at + rot * Vec3::Y * (stem + h + 0.01 * size), size * 0.15),
                        rot.to_array(),
                        rgb(stalk, 0.),
                    ]);
                }
            }
            ItemShape::Flower(a) => {
                let open = (m * 2.).min(1.);
                let fade = (m * 2. - 1.).max(0.);
                let tint = |c| {
                    hue(a.bud_color)
                        .lerp(hue(c), open)
                        .lerp(hue(a.fade_color), fade)
                };
                let petal = tint(a.petal_color);
                if catkin {
                    let (seg, rings) = match d.item_detail {
                        ItemDetail::Full => (6, 4),
                        ItemDetail::Simple => (4, 3),
                        ItemDetail::Minimal => (4, 2),
                    };
                    let r = size * (0.5 + 0.5 * open);
                    out.patch(BERRY, id, [seg, rings], START | END);
                    out.data.extend([
                        v(at, r * 0.5),
                        rot.to_array(),
                        [1.4 * r, 0., 0., 0.],
                        [0.; 4],
                        petal.to_array(),
                        petal.to_array(),
                        [0.; 4],
                    ]);
                    continue;
                }
                let full = d.item_detail == ItemDetail::Full;
                let star = flat || d.item_detail == ItemDetail::Minimal;
                let n = a.petal_count;
                let centre = a.center_size * size * 0.5;
                for r in 0..if full && !star { a.rings } else { 1 } {
                    let factor = (1. - 0.15 * r as f32).max(0.3) * size;
                    let length = a.petal_length * factor * (0.55 + 0.45 * open);
                    let width = a.petal_width * factor * (0.6 + 0.4 * open);
                    let segments = if full {
                        a.petal_segments
                    } else {
                        a.petal_segments.min(2)
                    };
                    let base = tint(a.base_color);
                    let disc = if a.center_size > 0. {
                        base.lerp(rgba(a.center_color), open)
                    } else {
                        base
                    };
                    let cover = (width * n as f32 / (TAU * (centre * 0.8 + 0.55 * length))).min(1.);
                    let style = if flat {
                        2.
                    } else if star {
                        1.
                    } else {
                        0.
                    };
                    for j in 0..if star { 1 } else { n } {
                        let wobble = TAU * ((j as f32 + jitter[2]) * 0.618034).fract();
                        let angle = if star {
                            0.
                        } else {
                            (TAU * j as f32 + PI * r as f32 + 0.2 * TAU * jitter[0] * wobble.sin())
                                / n as f32
                        };
                        let len = if star {
                            length
                        } else {
                            length * (1. + 0.25 * jitter[1] * wobble.cos())
                        };
                        if flat {
                            out.patch(PETAL, id, [1, 1], END);
                        } else if star {
                            out.patch(PETAL, id, [2 * n, 1], END);
                        } else {
                            out.patch(PETAL, id, [2, segments], 0);
                        }
                        out.data.extend([
                            v(at, angle),
                            rot.to_array(),
                            [len, width, centre * 0.8, 0.01 * size * r as f32],
                            [a.cup, a.curl, 0.08 - a.notch * 0.3, 0.1 * r as f32],
                            [open, fade, style, cover * 0.55],
                            base.to_array(),
                            petal.to_array(),
                            disc.to_array(),
                        ]);
                    }
                }
                if !star && centre > 0. {
                    let radius = centre * (0.5 + 0.5 * open);
                    out.patch(BERRY, id, if full { [8, 2] } else { [6, 1] }, END);
                    let col = rgba(a.center_color).to_array();
                    out.data.extend([
                        v(at, radius),
                        rot.to_array(),
                        [0.35 * radius, 0., 0., 0.],
                        [0., 0., 0., 1.],
                        col,
                        col,
                        [0.; 4],
                    ]);
                }
            }
        }
    }
    Ok(())
}
pub(crate) fn rgba(hex: u32) -> Vec4 {
    let channel = |shift: u32| {
        let c = ((hex >> shift) & 0xff) as f32 / 255.0;
        if c < 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    Vec4::new(channel(16), channel(8), channel(0), 1.0)
}

/// Turns a linear RGBA colour around the colour wheel by `turns` of a
/// whole turn, keeping its brightness and saturation. Alpha is kept.
fn turn_hue(color: Vec4, turns: f32) -> Vec4 {
    if turns == 0.0 {
        return color;
    }
    let (r, g, b) = (color.x, color.y, color.z);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let chroma = max - min;
    if chroma <= 0.0 {
        return color;
    }

    // Hue in sixths of a turn, then turned and wrapped.
    let hue = if max == r {
        ((g - b) / chroma).rem_euclid(6.0)
    } else if max == g {
        (b - r) / chroma + 2.0
    } else {
        (r - g) / chroma + 4.0
    };
    let hue = (hue + turns * 6.0).rem_euclid(6.0);

    // Back to red, green and blue at the same value and chroma.
    let x = chroma * (1.0 - (hue % 2.0 - 1.0).abs());
    let (r, g, b) = match hue as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = max - chroma;
    Vec4::new(r + m, g + m, b + m, color.w)
}
