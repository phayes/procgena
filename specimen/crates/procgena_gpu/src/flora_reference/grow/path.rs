//! The growth polygon drives attachment. Only the rendered bark is resampled.
use super::*;

pub(super) fn sample(points: &[DVec3], t: f64) -> DVec3 {
    let x = t * (points.len() - 1) as f64;
    let i = (x as usize).min(points.len() - 2);
    points[i] + (points[i + 1] - points[i]) * (x - i as f64)
}

// Three.js uses centripetal knots and extrapolates the two missing endpoints.
fn catmull(points: &[DVec3], t: f64) -> DVec3 {
    let x = t * (points.len() - 1) as f64;
    let i = (x as usize).min(points.len() - 2);
    let u = x - i as f64;
    let b = points[i];
    let c = points[i + 1];
    let a = if i == 0 { 2. * b - c } else { points[i - 1] };
    let d = points.get(i + 2).copied().unwrap_or(2. * c - b);
    let mut h = b.distance_squared(c).powf(0.25);
    if h < 1e-4 {
        h = 1.;
    }
    let knot = |s: f64| if s < 1e-4 { h } else { s };
    let left = knot(a.distance_squared(b).powf(0.25));
    let right = knot(c.distance_squared(d).powf(0.25));
    let m = ((b - a) / left - (c - a) / (left + h) + (c - b) / h) * h;
    let n = ((c - b) / h - (d - b) / (h + right) + (d - c) / right) * h;
    b + m * u + (-3. * b + 3. * c - 2. * m - n) * (u * u) + (2. * b - 2. * c + m + n) * (u * u * u)
}

fn resample(points: &[DVec3], segments: usize, smooth: f64) -> Vec<DVec3> {
    let length: f64 = points.windows(2).map(|p| p[0].distance(p[1])).sum();
    let mut i = 0;
    let mut walked = 0.;
    (0..=segments)
        .map(|j| {
            let t = j as f64 / segments as f64;
            let curve = catmull(points, t);
            if smooth >= 1. {
                return curve;
            }
            let target = t * length;
            while i + 2 < points.len() && walked + points[i].distance(points[i + 1]) < target {
                walked += points[i].distance(points[i + 1]);
                i += 1;
            }
            let frac =
                ((target - walked) / points[i].distance(points[i + 1]).max(1e-12)).clamp(0., 1.);
            points[i].lerp(points[i + 1], frac).lerp(curve, smooth)
        })
        .collect()
}

pub(super) fn path(p: &Settings, rng: &mut Rng, limb: &Limb, root: bool) -> (Vec<DVec3>, f64) {
    let Limb {
        origin,
        delta,
        level,
        segments,
        arch,
        ..
    } = *limb;
    let trunk = level == 0;
    let rough = p.twist * if trunk { 0.017 } else { 0.075 };
    let length = delta.length();
    let phase = signed(rng) * PI;
    let lateral = delta.cross(UP).normalize_or_zero();
    let noise = p.trunk_noise
        * match level {
            0 => 1.,
            1 => 0.35,
            _ => 0.,
        };
    let mut points = Vec::with_capacity(segments + 1);
    points.push(origin);
    for i in 1..=segments {
        let t = i as f64 / segments as f64;
        let mut pt = origin + delta * t;
        pt.y += length * arch * (t * PI).sin();
        pt += lateral * (length * rough * ((5. * t + phase).sin() - phase.sin()) * 0.65);
        if trunk {
            pt += radial(phase + 6. * t) * (length * p.bend * 0.098 * t);
        }
        let f = if trunk { p.bend } else { 1. } * length * rough * 0.32;
        pt += DVec3::new(signed(rng), signed(rng) * 0.6, signed(rng)) * f;
        if trunk {
            pt.x += length * ((8. * t + phase).sin() - phase.sin()) * 0.022 * p.bend;
        }
        if noise != 0. {
            let crook = length * noise * 0.085;
            let u = t * p.trunk_noise_scale;
            pt += radial(phase + 11. * u) * (crook * (7. * u + phase).sin());
            pt += lateral * (crook * 0.72 * ((13. * u + phase * 1.7).sin() - (phase * 1.7).sin()));
            pt.y += crook * 0.28 * (9. * u + phase * 0.6).sin();
        }
        points.push(pt);
    }
    if root {
        return (points, phase);
    }
    if level < 3 && p.trunk_smooth > 0. {
        let previous = points.clone();
        for i in 1..segments {
            let smoothed = previous[i] * 0.48 + previous[i - 1] * 0.26 + previous[i + 1] * 0.26;
            points[i] = previous[i].lerp(smoothed, p.trunk_smooth.min(1.));
        }
    }
    if trunk {
        let n = match (p.bush, p.close) {
            (true, true) => 16,
            (true, false) => 8,
            (false, true) => segments * 4,
            (false, false) => segments * 2,
        };
        points = resample(&points, n, p.trunk_smooth);
    }
    (points, phase)
}
