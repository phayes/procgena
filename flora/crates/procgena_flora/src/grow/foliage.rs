//! Sprays retain a petiole frame and an atlas tile per blade.
use super::*;

impl Settings {
    fn donor(&self) -> &str {
        if self.leaf_source == "native" {
            &self.species
        } else {
            &self.leaf_source
        }
    }
    pub fn conifer(&self) -> bool {
        self.donor() == "Douglas Fir" && self.shape == "needle"
    }
    pub fn native_fir(&self) -> bool {
        self.fir && self.conifer()
    }
    pub fn width(&self) -> f64 {
        self.leaf_width.unwrap_or(match self.donor() {
            "Northern Red Oak" => 0.37,
            "Douglas Fir" | "Silver Birch" => 0.4,
            "Salal" => 0.39,
            _ => 0.35,
        }) * (1. - (1. - self.leaf_age) * 0.24)
    }
}

#[derive(Clone, Copy)]
struct Site {
    base: DVec3,
    dir: DVec3,
    side: DVec3,
    size: f64,
    width: f64,
    cluster: DVec3,
    tint: f64,
    parent: usize,
    t: f64,
    flower: Option<u32>,
}

fn rotate(v: DVec3, axis: DVec3, angle: f64) -> DVec3 {
    if axis.length_squared() < 1e-12 {
        return v;
    }
    DQuat::from_axis_angle(axis, angle) * v
}

impl Growth<'_> {
    pub(super) fn spray(&mut self, line: &Axis, cluster: DVec3, tint: f64, multiplier: f64) {
        let p = self.p;
        let conifer = p.conifer();
        let sprig = conifer && p.arrangement == "native";
        let count = (p.density / p.leaf_spacing
            * p.spacing
            * if p.fir {
                9.
            } else if p.bush {
                17.
            } else {
                19.
            }
            * multiplier
            * (1. + self.j() * 0.25))
            .round() as usize;
        #[expect(
            clippy::approx_constant,
            reason = "TreeGen uses exactly 6.28 for the seeded spray phase"
        )]
        let phase = self.leaf.next_f64() * 6.28;
        let group = match p.arrangement.as_str() {
            "opposite" => 2,
            "whorled" => p.whorl_size as usize,
            _ => 1,
        };
        let points = &line.points;
        let span = points[points.len() - 1] - points[0];
        let chord = span.normalize_or_zero();
        let u = chord
            .cross(if chord.y.abs() > 0.95 { DVec3::Z } else { UP })
            .normalize_or_zero();
        let v = chord.cross(u);
        let flank = rotate(u, chord, 0.37 * phase.sin());
        let normal = flank.cross(chord);
        let length = (p.shoot_length * 1.24).min(p.shoot_length * 0.86 + span.length() * 0.72)
            * (0.96 + 0.12 * phase.cos());
        let tint = tint * (1. + self.j() * if conifer { 0.09 } else { 0.21 });
        for i in 0..count {
            let along = if group == 1 {
                i as f64 + self.leaf.next_f64()
            } else {
                ((i / group) as f64 + 0.5) * count as f64 / count.div_ceil(group) as f64
            };
            let t = if sprig && i + 1 == count {
                1.
            } else {
                0.045 + (1. - 0.045) * along / count as f64
            };
            let base = line.at(t);
            let (dir, side, size) = if sprig {
                let k = (((points.len() - 1) as f64 * t) as usize).min(points.len() - 2);
                let tangent = (points[k + 1] - points[k])
                    .normalize_or_zero()
                    .lerp(chord, 0.36)
                    .normalize_or_zero();
                let sign = if (i % 2 == 1) ^ (phase.cos() < 0.) {
                    -1.
                } else {
                    1.
                };
                let sweep = if t == 1. {
                    self.j() * 0.07
                } else {
                    sign * (1.12 - 0.54 * t + 0.32 * self.j())
                };
                let lift = 0.31 * t - 0.53 * p.droop + self.j() * 0.37;
                let dir = (tangent + flank * sweep + normal * lift).normalize_or_zero();
                let side = rotate(
                    dir.cross(normal).normalize_or_zero(),
                    dir,
                    0.64 * (phase + i as f64 * 2.4).sin() + 0.24 * self.j(),
                );
                (
                    dir,
                    side,
                    length * if t == 1. { 1.06 } else { 0.83 + 0.11 * t } * (1. + 0.21 * self.j()),
                )
            } else {
                let angle = if group > 1 {
                    phase
                        + (i / group) as f64 * PI * 0.5
                        + (i % group) as f64 * 2. * PI / group as f64
                } else {
                    i as f64
                        * if p.arrangement == "alternate" {
                            PI
                        } else {
                            2.39996
                        }
                        + phase
                        + self.j()
                            * if p.arrangement == "native" {
                                0.45
                            } else {
                                0.072
                            }
                };
                if conifer {
                    let dir = (chord * (0.6 + 0.23 * self.j() + 0.45 * t)
                        + u * (angle.cos() * 0.8)
                        + v * (angle.sin() * 0.8)
                        - UP * (p.droop * (1. - t * 0.54)))
                        .normalize_or_zero();
                    let side = u * (-angle.sin()) + v * angle.cos();
                    let side = rotate(
                        (side - dir * side.dot(dir)).normalize_or_zero(),
                        dir,
                        self.j() * 0.79,
                    );
                    (dir, side, p.shoot_length * (1. + self.j() * 0.14))
                } else {
                    let dir =
                        (DVec3::new(angle.cos(), self.j() * 0.74 + 0.39 - p.droop, angle.sin())
                            + chord * 0.47)
                            .normalize_or_zero();
                    let side = rotate(
                        DVec3::new(-angle.sin(), 0., angle.cos()),
                        dir,
                        self.j() * 0.97,
                    );
                    let size = p.leaf_size
                        * (p.height / 10.)
                        * if p.bush { 1.56 } else { 1. }
                        * (1. + self.j() * 0.31)
                        * if p.fir { 1.36 } else { 1. };
                    (dir, side, size)
                }
            };
            self.blade(Site {
                base,
                dir,
                side,
                size,
                width: p.width() * if conifer { 0.92 } else { 1. },
                cluster,
                tint: if sprig {
                    tint * (0.91 + 0.16 * t)
                } else {
                    tint
                },
                parent: line.id,
                t,
                flower: None,
            });
        }
    }

    pub(super) fn bells(&mut self, shoot: &Axis, angle: f64, scale: f64, light: f64) {
        let tip = shoot.at(1.);
        let mut last = tip;
        for i in 0..10 {
            let t = (i + 1) as f64 / 10.;
            let point = tip
                + radial(angle) * (scale * 1.8 * t)
                + UP * (scale * (0.48 * (PI * t).sin() - 0.98 * t * t));
            let stalk = point - last;
            let site = Site {
                base: last,
                dir: stalk.normalize_or_zero(),
                side: radial(angle + PI * 0.5),
                size: stalk.length() * 1.1,
                width: 0.086,
                cluster: tip,
                tint: light,
                parent: shoot.id,
                t: 1.,
                flower: Some(1),
            };
            self.blade(site);
            last = point;
            let dir = (radial(angle + 2.4 * i as f64) - UP * 1.8).normalize();
            let cross = dir.cross(UP).normalize();
            for plane in 0..2 {
                self.blade(Site {
                    base: point,
                    dir,
                    side: rotate(cross, dir, plane as f64 * PI * 0.5),
                    size: scale * (0.84 - 0.28 * t),
                    width: 0.34,
                    tint: light * 1.26,
                    flower: Some(0),
                    ..site
                });
            }
        }
    }

    fn blade(&mut self, site: Site) {
        let Site {
            base,
            dir,
            side,
            size,
            mut width,
            cluster,
            tint,
            parent,
            t,
            flower,
        } = site;
        let p = self.p;
        let blossom = flower.is_some();
        let twig = p.conifer() && !blossom;
        let shoot_normal = side.cross(dir).normalize_or_zero();
        let n = if twig {
            (shoot_normal * 0.43 + UP * 0.77 + dir * 0.29).normalize_or_zero()
        } else {
            ((base + dir * (size * 0.58) - cluster).normalize_or_zero() + UP * 0.65 + dir * 0.32)
                .normalize_or_zero()
        };
        let shade = (0.945 + self.j() * if twig { 0.074 } else { 0.22 }) * tint;
        let ratio = if twig {
            0.25 + self.leaf.next_f64() * 0.23
        } else {
            self.leaf.next_f64() * 0.63 + 0.06
        } * p.variation;
        let bloom = p.shape == "bloom" && p.organ == "native";
        let colour = if bloom {
            DVec3::splat(shade * (1. + (ratio - 0.3) * 0.45))
        } else {
            let mean = (p.leaf_colour * 0.7 + p.tip_colour * 0.3).max(DVec3::splat(0.012));
            (p.leaf_colour.lerp(p.tip_colour, ratio) / mean).min(DVec3::splat(4.2)) * shade
        };
        let roll = self.leaf.next_f64();
        let curl = (roll * 2. - 1.) * 0.12 + 0.085;
        let index = self.plan.leaves as u32;
        let variant = if twig {
            (roll * if p.organ == "none" { 2. } else { 4. }) as u32
        } else if let Some(tile) = flower {
            2 + tile
        } else if bloom && !p.bush && self.leaf.next_f64() < 0.7 {
            width = 0.52;
            2 + index % 2
        } else if bloom || p.organ == "none" {
            index % 2
        } else {
            index % 4
        };
        let colour = match &self.autumn {
            Some(season) if !blossom && !(bloom && variant >= 2) => {
                season.tint(p, base, roll, colour, shade)
            }
            _ => colour,
        };
        let plan = &mut self.plan;
        plan.blades.push([parent as f32, t as f32]);
        plan.frames.push(crate::Blade {
            base: base.as_vec3().to_array(),
            dir: dir.as_vec3().to_array(),
            side: side.as_vec3().to_array(),
            normal: n.as_vec3().to_array(),
            size: size as f32,
            width: width as f32,
            curl: curl as f32,
            variant,
            twig,
            blossom,
        });
        let mesh = &mut plan.foliage;
        let start = mesh.count();
        for row in 0..p.rows() {
            let y = row as f64 / (p.rows() - 1) as f64;
            for x in [-1_f64, 0., 1.] {
                let mut pt = base + dir * (size * y) + side * (size * width * x);
                if twig {
                    let lift = width
                        * y
                        * (x.abs() * (0.32 + p.leaf_fold + p.leaf_cup * y) + p.leaf_twist * x);
                    pt += shoot_normal * (size * (lift - p.leaf_curl * y * y));
                } else {
                    if !blossom {
                        let lift = width
                            * (p.leaf_fold * x.abs()
                                + p.leaf_cup * x * x * (0.5 + y)
                                + p.leaf_twist * x * y)
                            - p.leaf_curl * y * y;
                        pt += n * (lift * size);
                    }
                    pt.y += size
                        * (x.abs() * width * (0.21 + 0.1 * y) - y * curl
                            + (PI * y).sin() * (0.087 + curl * 0.22));
                }
                let fold = (n
                    + side
                        * (x * (if twig { 0.29 } else { 0.41 } + p.leaf_fold + p.leaf_cup * y)
                            + p.leaf_twist * y)
                    + dir * ((y - 0.5) * 0.38))
                    .normalize_or_zero();
                mesh.vertex(
                    pt,
                    fold,
                    ((variant % 2) as f64 + 0.5 + x * 0.495) * 0.5,
                    ((variant / 2) as f64 + 0.005 + y * 0.99) * 0.5,
                    colour,
                );
            }
        }
        for row in 0..p.rows() - 1 {
            let i = start + row * 3;
            mesh.quad(i, i + 1, i + 4, i + 3);
            mesh.quad(i + 1, i + 2, i + 5, i + 4);
        }
        plan.leaves += 1;
    }
}
