use super::*;

fn tiers(p: &Settings) -> Vec<(f64, f64)> {
    let mut out = vec![];
    let mut rand = Rng::new(p.seed + 2639);
    while out.len() < p.branches {
        let start = out.len();
        let count = (p.branches - start).min(4 + (3. * rand.next_f64()) as usize);
        let phase = 2. * PI * rand.next_f64();
        for i in 0..count {
            let f = (i as f64 + 0.5) / count as f64;
            let t = (start as f64 + count as f64 * (0.38 + 0.19 * f + 0.09 * rand.next_f64()))
                / p.branches as f64;
            out.push((t, phase + i as f64 * 2. * PI / count as f64));
        }
    }
    out
}

fn cap(radius: f64, t: f64, tip: f64) -> f64 {
    radius * (1. + 0.28 * (-15. * t).exp()) * (tip + (1. - tip) * (1. - t).powf(0.86)) * 0.9 / 1.28
}
fn sign(i: usize) -> f64 {
    if i.is_multiple_of(2) { 1. } else { -1. }
}

impl Growth<'_> {
    pub(super) fn crown(&mut self, trunk: &Axis) {
        let p = self.p;
        let h = p.height;
        let lateral = h * p.lateral;
        let swept = p.habit == "windswept";
        let tiers = if p.native_fir() { tiers(p) } else { vec![] };
        let offset = self.r() * PI;
        for i in 0..p.branches {
            let u = (i as f64 + 0.5 + self.r() * 0.32) / p.branches as f64;
            let (level, a) = if let Some(&(tier, angle)) = tiers.get(i) {
                (u + (tier - u) * 0.2, angle + offset + self.r() * 0.22)
            } else {
                (u, i as f64 * 2.39996 + offset + self.r() * 0.44)
            };
            if p.bush {
                self.shrub(trunk, i, a);
                continue;
            }
            let t = p.start + (0.986 - p.start) * level;
            let origin = trunk.at(t);
            let profile = if p.fir {
                (1. - u).powf(0.82)
            } else {
                (1. - u).powf(0.43) * (0.99 + 0.195 * (PI * u).sin()) * (1.21 + (1.05 - 1.21) * u)
            };
            let reach = h * p.spread * profile * (0.87 + (0.11 + 0.28 * p.irregularity) * self.r());
            let rise = if p.fir {
                h * (0.025 + (p.lift - 0.14) * 0.16 + 0.022 * self.r())
            } else {
                self.r(); // generic rise, replaced for oak
                (h - origin.y) * (p.lift * (0.26 + 0.92 * u) + 0.1 * self.r())
            };
            let length = reach.hypot(rise * p.lateral);
            let mut delta = radial(a) * (reach * 0.77) + UP * (rise * 0.83);
            if swept {
                delta.x += reach * 0.56;
            }
            let radius = p.radius * (0.48 - 0.405 * u) * if p.fir { 0.44 } else { 1.04 };
            let arch = if p.fir {
                -0.09
            } else {
                0.094 - 0.123 * u - 0.012 + 0.087 * self.r()
            };
            let main = self.limb(Limb {
                parent: 0,
                t,
                origin,
                delta,
                radius,
                segments: 12,
                sides: if p.close { 24 } else { 16 },
                level: 1,
                arch,
                end: 0.,
            });
            for f in 0..p.forks {
                let v = (f as f64 + 0.6 + self.r() * 0.31) / p.forks as f64;
                let start = if p.fir { 0.17 } else { 0.35 };
                let t = start + (1. - start) * v;
                let angle = if p.native_fir() {
                    if f + 1 == p.forks {
                        self.r() * 0.12
                    } else {
                        0.48 + (1. - v) * 0.82 + self.r() * 0.21
                    }
                } else {
                    0.32 + (1. - v) * 1.19 + self.r() * 0.35
                };
                let phi = a - sign(f) * angle;
                let extension = if p.fir {
                    lateral * (0.012 + 0.096 * (1. - u))
                } else {
                    (lateral * 0.046).max(length * (0.21 + 0.17 * (1. - v)))
                } * (0.98 + 0.28 * self.r());
                let mut delta = radial(phi)
                    * (extension
                        * if p.fir {
                            1.
                        } else if p.narrow {
                            0.42
                        } else {
                            0.87
                        });
                delta.y = if p.fir {
                    extension * (0.1 + self.r() * 0.18)
                } else {
                    self.r(); // generic fork lift
                    extension * (0.15 + 0.68 * u + 0.54 * self.r() * 0.95 + 0.17 * (v * PI).sin())
                };
                if p.native_fir() {
                    delta.y +=
                        extension * (0.26 * v - 0.26 + 0.24 * (8. * f as f64 + a * 1.43).sin());
                }
                if swept {
                    delta.x += extension * 0.64;
                }
                let fork_rad = (radius * (0.46 - 0.26 * v)).min(cap(radius, t, p.tip_radius));
                let arch = -0.047 + self.r() * 0.13;
                let branch = self.limb(Limb {
                    parent: main.id,
                    t,
                    origin: main.at(t),
                    delta,
                    radius: fork_rad,
                    segments: 6,
                    sides: 7,
                    level: 2,
                    arch,
                    end: 0.,
                });
                let cluster = branch.at(0.59);
                let light = 0.68 + 0.39 * self.rng.next_f64() + 0.27 * u;
                let seed = p.seed + 104729 * (i as u32 + 1) + 4441 * (f as u32 + 1);
                let extra =
                    (p.shoots as f64 * p.buds + Rng::new(seed ^ 0x52ca2b).next_f64()) as usize;
                for m in 0..p.shoots + extra {
                    // Additional buds never advance the two original streams.
                    let added = m >= p.shoots;
                    let slot = if added {
                        ((m - p.shoots) * 5 + seed as usize) % p.shoots
                    } else {
                        m
                    };
                    let saved = added.then(|| {
                        let bud = seed + 199 * (m as u32 + 1);
                        (
                            std::mem::replace(&mut self.rng, Rng::new(bud)),
                            std::mem::replace(&mut self.leaf, Rng::new(bud + 893)),
                        )
                    });
                    let t = (slot as f64 + if added { 0.39 } else { 0.88 } + self.r() * 0.115)
                        / p.shoots as f64;
                    let heading = phi
                        + sign(m)
                            * if p.native_fir() {
                                if m + 1 == p.shoots {
                                    self.r() * 0.12
                                } else {
                                    0.62 + 0.46 * (1. - t) + self.r() * 0.25
                                }
                            } else {
                                1.2 + self.r() * 0.95
                            };
                    let len = (0.029 * lateral + 0.28 * extension)
                        * (1. + 0.42 * self.r())
                        * if p.fir { 0.18 + 0.69 * (1. - u) } else { 1. };
                    let mut delta = radial(heading) * (len * if p.narrow { 0.56 } else { 1. });
                    delta.y = len * (0.48 + 0.8 * self.r() - p.droop * 1.8);
                    if p.native_fir() {
                        delta.y = delta.y * 0.73 + len * (0.21 * t - 0.19);
                    }
                    if !p.fir {
                        delta.y += len * -0.08 * (0.38 + 0.62 * v) * (1. - 0.63 * u);
                        delta.y += len * (u * 0.39 - 0.175);
                    }
                    if swept {
                        delta.x += len * 0.64;
                    }
                    let want = if p.conifer() {
                        0.009 * (h / 13.).min(1.)
                    } else {
                        0.0011 * (h / 10.)
                    };
                    let shoot = self.limb(Limb {
                        parent: branch.id,
                        t,
                        origin: branch.at(t),
                        delta,
                        radius: want.max(radius * 0.061).min(cap(fork_rad, t, p.tip_radius)),
                        segments: 3,
                        sides: 3,
                        level: 3,
                        arch: if p.native_fir() { -0.055 } else { 0.16 },
                        end: if p.conifer() { 0.49 } else { 0. },
                    });
                    self.spray(&shoot, cluster, light, 1.);
                    if let Some((rng, leaf)) = saved {
                        self.rng = rng;
                        self.leaf = leaf;
                    }
                }
            }
        }
    }

    fn shrub(&mut self, trunk: &Axis, i: usize, a: f64) {
        let p = self.p;
        let h = p.height;
        let u = (i as f64 + 0.45) / p.branches as f64;
        let distance = u.sqrt() * h * p.spread;
        let mut origin = radial(a) * (distance * 0.28);
        origin.y = -0.008 * h;
        origin.x += p.lean * h * 0.12;
        let mut delta = radial(a) * (distance * (0.58 + p.irregularity * self.r() * 0.17));
        delta.y = h * (0.72 - (1. - p.lift) * u * 0.94 + 0.064 * self.r()) - origin.y;
        let radius = p.radius * (0.3 + 0.18 * self.r());
        if u > 0.24 {
            self.limb(Limb {
                parent: 0,
                t: 0.16,
                origin: trunk.at(0.16),
                delta: origin - trunk.at(0.16),
                radius: radius * 1.3,
                segments: 4,
                sides: 5,
                level: 1,
                arch: 0.03,
                end: 0.6,
            });
        }
        let cane = self.limb(Limb {
            parent: 0,
            t: 0.,
            origin,
            delta,
            radius,
            segments: 10,
            sides: 7,
            level: 1,
            arch: -0.046,
            end: 0.,
        });
        for k in 0..p.forks {
            let v = (k as f64 + 0.72 + 0.2 * self.r()) / p.forks as f64;
            let t = p.start + (1. - p.start) * v;
            let start = cane.at(t);
            let angle = a - sign(k) * (1.38 - 0.83 * v + 0.43 * self.r());
            let mut delta = radial(angle) * (h * p.spread * (0.67 - 0.5 * v + 0.15 * self.r()));
            delta.y = h * (0.012 + 0.23 * p.lift + 0.074 * self.r() - 0.115 * u + 0.08 * v);
            let fork = self.limb(Limb {
                parent: cane.id,
                t,
                origin: start,
                delta,
                radius: radius * (0.56 - 0.35 * v),
                segments: 6,
                sides: 5,
                level: 2,
                arch: 0.11,
                end: 0.,
            });
            for m in 0..5 {
                let t = 0.18 + 0.18 * m as f64;
                let origin = fork.at(t);
                let mut delta = radial(angle + m as f64 * 2.4) * (h * (0.092 + 0.048 * self.r()));
                delta.y = h * (0.066 + 0.082 * p.lift + 0.076 * self.r() - 0.063 * u);
                let shoot = self.limb(Limb {
                    parent: fork.id,
                    t,
                    origin,
                    delta,
                    radius: (radius * 0.14).max(0.0004),
                    segments: 3,
                    sides: 3,
                    level: 3,
                    arch: 0.04,
                    end: 0.,
                });
                let light = 0.68 + 0.3 * v + 0.15 * self.r();
                let sparse = p.variant == "sparse";
                self.spray(
                    &shoot,
                    origin,
                    light,
                    if sparse { 0.43 * 1.26 } else { 1.26 },
                );
                if m == 0 {
                    self.spray(&fork, start, light, 0.97);
                }
                if p.shape == "bloom"
                    && p.density > 0.
                    && m >= 3
                    && self.leaf.next_f64() < 0.48 * p.density * if sparse { 0.48 } else { 1. }
                    && p.organ == "native"
                {
                    self.bells(&shoot, angle, h * p.leaf_size * 0.1, light);
                }
            }
        }
    }
}
