//! Transport the radial frame without introducing a twist at vertical bends.
use super::*;
use crate::flora_reference::{bark::Bark, noise::Noise};

pub(super) struct Cap {
    rim: usize,
    sides: usize,
    center: DVec3,
    dir: DVec3,
    u: DVec3,
    v: DVec3,
    phase: f64,
    tile: f64,
}
impl Cap {
    pub(super) fn emit(self, plan: &mut Plan) {
        let wood = &mut plan.wood;
        let start = wood.count();
        for i in self.rim..=self.rim + self.sides {
            let pos = Vec3::from_array(wood.pos[i]).as_dvec3();
            let offset = pos - self.center;
            let colour = Vec3::from_array(wood.tint[i]).as_dvec3();
            wood.vertex(
                pos,
                self.dir,
                self.phase + offset.dot(self.u) / self.tile,
                self.phase + offset.dot(self.v) / self.tile,
                colour,
            );
            plan.skin.push(plan.skin[i]);
        }
        for i in 1..self.sides - 1 {
            wood.tri(start, start + i, start + i + 1);
        }
    }
}

fn unit(v: DVec3, fallback: DVec3) -> DVec3 {
    if v.length_squared() < 1e-12 {
        fallback
    } else {
        v.normalize()
    }
}

impl Growth<'_> {
    pub(super) fn limb(&mut self, limb: Limb) -> Axis {
        let p = self.p;
        let Limb {
            origin,
            radius,
            level,
            t,
            parent,
            end,
            ..
        } = limb;
        let trunk = level == 0;
        let sides = match (trunk, p.bush, p.close) {
            (false, _, _) => limb.sides,
            (true, true, true) => 28,
            (true, true, false) => 16,
            (true, false, true) => 104,
            (true, false, false) => 64,
        };
        let sides = ((sides as f64 * p.ring_res).round() as usize).max(3);
        let (axis_points, phase) = path::path(p, &mut self.rng, &limb, false);
        let segments = (((axis_points.len() - 1) as f64 * p.curve_res).round() as usize).max(2);
        let sampled: Vec<_>;
        let points = if segments + 1 == axis_points.len() {
            &axis_points
        } else {
            sampled = (0..=segments)
                .map(|i| sample(&axis_points, i as f64 / segments as f64))
                .collect();
            &sampled
        };
        let circumference = 2. * PI * radius;
        let loops = (circumference / (0.91 * p.bark_scale)).round().max(1.);
        let tile = if p.bark_type == "ringed" {
            2.8 * p.bark_scale
        } else {
            (1.14 * p.bark_scale).min((circumference * 1.6).max(0.15))
        };
        let bands = matches!(p.bark_type.as_str(), "paper" | "ringed");
        let plan = &mut self.plan;
        let wood = &mut plan.wood;
        let join = if level == 1 && parent == 0 && t > 0. {
            socket::junction(&self.trunk, wood, t, points, radius)
        } else {
            None
        };
        let extra = join.as_ref().map_or(0, |j| j.extra);
        let start = wood.count();
        let id = plan.grids.len();
        plan.links.push([parent as f32, t as f32, extra as f32]);
        plan.grids.push([segments + extra, sides, level]);
        plan.skin.resize(start + extra * (sides + 1), 0.);
        for _ in 0..extra {
            for s in 0..=sides {
                let i = wood.count();
                wood.vertex(origin, UP, 0., 0., UP);
                if s > 0 {
                    wood.quad(i - 1, i, i + sides + 1, i + sides);
                }
            }
        }
        let tip = if trunk {
            0.027
        } else {
            p.tip_radius.clamp(0.01, 0.5)
        };
        let mut axis = DVec3::X;
        let mut distance = 0.;
        let mut texture = trunk.then(|| (Noise::new(p.seed + 13), Bark::new(p, p.seed + 13)));
        for i in 0..=segments {
            let t = i as f64 / segments as f64;
            let dir = unit(
                points[(i + 1).min(segments)] - points[i.saturating_sub(1)],
                UP,
            );
            if i > 0 {
                distance += points[i].distance(points[i - 1]);
            }
            if axis.dot(dir).abs() > 0.98 {
                axis = UP;
            }
            axis = unit(axis - dir * axis.dot(dir), DVec3::X);
            let other = unit(dir.cross(axis), DVec3::Z);
            let collar = if level == 1 || level == 2 {
                1. + 0.28 * (-t * 15.).exp()
            } else {
                1.
            };
            let exponent = if !trunk {
                0.86
            } else if !p.fir && !p.bush {
                0.89
            } else {
                0.76
            };
            let rad = radius * collar * (tip + (1. - tip) * (1. - t).powf(exponent));
            let rad = radius * end + rad * (1. - end);
            let flare = if trunk {
                p.flare * (-20. * t).exp()
            } else {
                0.
            };
            for s in 0..=sides {
                let f = s as f64 / sides as f64;
                let a = s as f64 * 2. * PI / sides as f64;
                let n = axis * a.cos() + other * a.sin();
                let fluting = 0.029 * (13. * a + 5. * t + phase).sin()
                    + 0.019 * (9. * a - 6. * t + phase).sin();
                let ripple = if trunk {
                    0.012 * (23. * a + (9. * t + phase).sin() * 2. + (41. * t).sin()).sin()
                        + 0.007 * (29. * a + t * 25. + phase).sin()
                        + 0.003 * (a * 44. + 12. * t).cos()
                } else {
                    0.
                };
                let k = if bands && trunk { 0.31 } else { 1. } * (ripple + fluting)
                    + 1.
                    + 0.056 * (5. * a + 3. * t).sin()
                    + 0.035 * (3. * a - 2. * t).cos()
                    + flare * (1. + if p.bush { 0.56 } else { 0.35 } * (9. * a + 2. * t).cos());
                let mut u = f * loops + phase;
                let mut v = distance / tile + phase;
                let mut relief = 0.;
                let mut stain = 0.;
                if let Some((noise, bark)) = &mut texture {
                    let drift = noise.noise(f, t, 5, 11) - 0.5;
                    u += 0.12 * drift + 0.14 * (9. * t + phase).sin();
                    v += if bands { 0.055 } else { 0.78 }
                        * (0.16 * drift + 0.073 * (3. * a + 4. * t).cos());
                    relief = (0.019 * p.bark_scale).min(rad * 0.065) * bark.sample(u, v).relief;
                    stain = noise.noise(f, t, 8, 6) - 0.5;
                }
                let upper = if p.bark_transition < 1. {
                    let x = ((points[i].y / p.height + 0.062 * stain - p.bark_transition + 0.052)
                        / 0.126)
                        .clamp(0., 1.);
                    x * x * (3. - 2. * x)
                } else {
                    0.
                };
                let age = upper.max(((level as f64 + t) * 0.44).min(1.) * p.twig_smooth);
                plan.skin.push(age as f32);
                let mut ring = points[i] + n * (k * rad + relief * (1. - age));
                ring.y = if trunk && i == 0 && !p.bush {
                    0.
                } else {
                    ring.y.max(0.)
                };
                let moss = p.weathering
                    * (1. - ring.y / (p.height * 0.21)).max(0.)
                    * (0.6 + 0.4 * (a * 4. + phase + t * 15.).sin());
                let ao = (0.6 + 0.4 * (t * 7.).min(1.))
                    * (0.68 + 0.32 * (ring.y / (0.06 * p.height)).min(1.));
                let tint = ao * (1. + stain * 0.49);
                let colour = DVec3::new(1. - 0.52 * moss, 1. + 0.09 * moss, 1. - 0.45 * moss)
                    * tint
                    * (DVec3::ONE
                        + (p.young - DVec3::ONE) * age * if upper > 0.001 { 1. } else { 0.38 });
                let slope = 0.12 * (5. * a + 3. * t).sin()
                    + 0.1 * (13. * a + 5. * t + phase).cos()
                    + flare * 0.39 * (9. * a + 2. * t).sin();
                let normal = (n
                    + axis * (-slope * a.sin())
                    + other * (slope * a.cos())
                    + dir * if trunk { 0.065 + flare * 0.38 } else { 0.05 })
                .normalize();
                let b = wood.count();
                wood.vertex(ring, normal, u, v, colour);
                if i > 0 && s > 0 {
                    wood.quad(b - sides - 2, b - sides - 1, b, b - 1);
                }
            }
        }
        let cap = !trunk && tip > 0.027;
        plan.tip_caps.resize(id + 1, false);
        plan.tip_caps[id] = cap;
        if cap {
            let dir = unit(points[segments] - points[segments - 1], UP);
            let u = unit(
                axis - dir * axis.dot(dir),
                unit(DVec3::X - dir * dir.x, DVec3::Z),
            );
            self.caps.push(Cap {
                rim: start + (extra + segments) * (sides + 1),
                sides,
                center: points[segments],
                phase,
                dir,
                u,
                v: unit(dir.cross(u), UP),
                tile,
            });
        }
        if let Some(joint) = join {
            plan.fork_focus.get_or_insert(joint.focus);
            socket::fit_junction(
                &self.trunk,
                wood,
                &joint,
                start,
                sides,
                points,
                tile,
                &mut plan.joints,
            );
        }
        if trunk {
            self.trunk = Trunk {
                path: points.clone(),
                sides,
                loops,
            };
        }
        Axis {
            id,
            points: axis_points,
        }
    }
}
