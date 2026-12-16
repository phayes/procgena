//! The native planner supplies axis frames and the irregular boundaries
//! of the cuts. Radii, bark relief, vertex colours and topology are evaluated
//! in the compute pass. The same rim samples close the hollow and cut faces.
use super::{Specimen, plan::*};
use glam::Vec3;
use procgena_deadwood::*;
use std::f32::consts::TAU;

pub fn plan(spec: &Specimen, out: &mut Plan) -> Result<(), String> {
    let piece = Piece::new(spec.options::<DeadwoodRecipe>()?).map_err(|e| e.to_string())?;
    out.embed_depth = Some(piece.pose().burial);
    let o = piece.options();
    let d = o.game_level.sized_for(o);
    let main = piece
        .sweeps()
        .find(|(_, l)| l.is_main())
        .unwrap()
        .1
        .radius();
    let c = &o.material;
    out.materials.roughness = Some(c.roughness);
    let col = |s: &str| linear_from_hex(s).unwrap_or([0.4; 3]);
    let (weather, rot) = piece.decay_factors();
    out.materials.surface = c
        .bark_texture
        .as_deref()
        .map(super::recipe::surface)
        .transpose()?;
    out.materials.secondary = c
        .end_texture
        .as_deref()
        .map(super::recipe::surface)
        .transpose()?;
    let mut ribbons = Vec::new();
    for (i, l) in piece.sweeps() {
        if !l.is_main() && l.radius() < d.min_radius {
            continue;
        }
        let tag = [
            if l.is_main() {
                1
            } else if l.is_root() {
                3
            } else {
                2
            },
            i as u32,
        ];
        let (sides, rings, caps) = l.resolution(&d, main);
        if !l.is_main() && l.radius() < d.ribbon_radius {
            ribbons.push((tag, l, rings));
            continue;
        }
        let (ratio, rough) = l.hollow().unwrap_or_default();
        let mut surface =
            |rows, flags, zone: f32, sample: &dyn Fn(f32, f32) -> (f32, Vec3, f32, f32)| {
                out.patch(WOOD, tag, [sides, rows], flags);
                let [thick, cracks, plate] = l.bark();
                out.data.extend([
                    l.noise_seeds().map(f32::from_bits),
                    l.bumps(),
                    [thick, cracks, plate, zone],
                    [l.radius(), l.length(), ratio, rough],
                    rgb(col(&c.bark), weather),
                    rgb(col(&c.bark_weathered), rot),
                    rgb(col(&c.sapwood), f32::from(c.bark_texture.is_some())),
                    rgb(col(&c.heartwood), f32::from(c.end_texture.is_some())),
                    rgb(col(&c.rot), 0.),
                ]);
                for row in 0..=rows {
                    for j in 0..sides {
                        let theta = j as f32 / sides as f32 * TAU;
                        let (u, offset, rho, inner) = sample(row as f32 / rows as f32, theta);
                        let (origin, axis, _) = l.frame(u, theta);
                        out.data.extend([
                            v(origin, u),
                            v(axis, l.nominal_radius(u, theta)),
                            v(offset, rho),
                            [inner, 0., 0., 0.],
                        ]);
                    }
                }
            };
        surface(rings, FLIP, 0., &|t, a| (l.wall(t, a), Vec3::ZERO, 1., 0.));
        let cut = |end: usize, f: f32, a: f32, bark: bool| {
            let s = l.cut(end, a, f, bark);
            let (origin, axis) = l.plane(end);
            (
                s.wall,
                origin * (1. - s.rho) + axis * (s.height - s.rho * s.rim_height),
                s.rho,
                0.,
            )
        };
        for e in 0..2 {
            let flip = if e == 1 { FLIP } else { 0 };
            let wood = l.end_wood(e);
            if wood {
                surface(1, flip, 1., &|t, a| cut(e, t, a, true));
            }
            surface(
                caps,
                flip | if l.end_open(e) { 0 } else { END },
                if wood { 2. } else { 1. },
                &|t, a| cut(e, t, a, false),
            );
        }
        if let Some((lo, _)) = l.hollow_limit(0, 0.) {
            let hi = l.hollow_limit(1, 0.).unwrap().0;
            let n = ((hi - lo).abs() * rings as f32).ceil().max(1.) as u32;
            surface(n, 0, 3., &|t, a| {
                if t == 0. && l.end_open(0) {
                    return cut(0, 1., a, false);
                }
                if t == 1. && l.end_open(1) {
                    return cut(1, 1., a, false);
                }
                let u = l.hollow_limit(0, a).unwrap().0;
                (
                    u + (l.hollow_limit(1, a).unwrap().0 - u) * t,
                    Vec3::ZERO,
                    1.,
                    1.,
                )
            });
            for e in 0..2 {
                if let Some((u, Some(depth))) = l.hollow_limit(e, 0.) {
                    let (base, _, axis) = l.frame(u, 0.);
                    let dir = if e == 0 { -axis } else { axis };
                    surface(
                        (caps / 2).max(1),
                        END | if e == 0 { FLIP } else { 0 },
                        4.,
                        &|t, _| {
                            let rho = 1. - t;
                            (u, base * t + dir * depth * (1. - rho * rho).sqrt(), rho, 1.)
                        },
                    );
                }
            }
        }
    }
    for (i, (origin, q, size)) in piece.leaf_frames(d.leaf_share).enumerate() {
        if i == 0 {
            if !LEAF_TEXTURE_SETS.contains(&o.leaves.texture.as_str()) {
                return Err(format!("Unknown deadwood card {}", o.leaves.texture));
            }
            // The tree catalogue publishes the original branch and twig cards.
            out.materials.leaf = Some(format!(
                "tree/{}",
                leaf_texture_path(&o.leaves.texture, LeafMap::Color, TextureCompression::Bc7)
            ));
        }
        out.materials.cutoff = 0.5;
        out.patch(
            CARD,
            [4, i as u32],
            [1, if o.leaves.crossed { 2 } else { 1 }],
            0,
        );
        out.data.extend([
            v(origin, size),
            q.to_array(),
            rgb(col(&o.leaves.tint), 1.),
            [0.; 4],
        ]);
    }
    for (tag, l, rings) in ribbons {
        out.patch(RIBBON, tag, [1, rings], FLIP);
        out.data
            .push(rgb(col(&c.bark), f32::from(c.bark_texture.is_some())));
        for r in 0..=rings {
            let u = r as f32 / rings as f32;
            let (origin, across, tangent) = l.frame(u, 0.);
            out.data.extend([
                v(origin, l.nominal_radius(u, 0.)),
                v(across, u * l.length() / (TAU * l.radius())),
                v(tangent, 0.),
            ]);
        }
    }
    Ok(())
}
