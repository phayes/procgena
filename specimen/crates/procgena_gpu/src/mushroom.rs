//! Each profile is sampled only along its meridian. The GPU revolves it,
//! applies the original seeded lobes and 3D noise, then places each member.
use super::{Specimen, plan::*};
use glam::{Quat, Vec2, Vec3};
use procgena_mushroom::*;
use std::f32::consts::{FRAC_PI_2, TAU};
pub fn plan(spec: &Specimen, out: &mut Plan) -> Result<(), String> {
    let m = Mushroom::new(spec.options::<MushroomPreset>()?).map_err(|e| e.to_string())?;
    let d = &m.options().game_level;
    let solid = d.shape == BodyShape::Solid;
    let mat = &m.options().material;
    out.materials.roughness = Some(mat.roughness);
    out.materials.projection = [mat.cap_texture_size, mat.stem_texture_size];
    out.materials.stem_average = mat
        .stem_texture
        .as_deref()
        .and_then(stem_texture_average)
        .unwrap_or([1.; 3]);
    out.materials.pattern_colour = rgb(
        linear_from_hex(&mat.pattern_colour).unwrap_or([1.; 3]),
        mat.pattern_strength,
    );
    let pattern = match mat.pattern {
        Pattern::None => 0.,
        Pattern::Speckle => 1.,
        Pattern::Cracks => 2.,
        Pattern::Spots => 3.,
    };
    out.materials.pattern = [
        pattern,
        mat.pattern_scale / m.options().size,
        if mat.gills { mat.gill_lines as f32 } else { 0. },
        mat.gill_strength,
    ];
    let tex = |part, set: &str| {
        format!(
            "mushroom/{}",
            texture_path(
                part,
                set,
                TextureSize::Size512,
                TextureMap::Color,
                TextureCompression::Bc7
            )
        )
    };
    out.materials.surface = mat.cap_texture.as_ref().map(|s| tex(TexturePart::Cap, s));
    out.materials.secondary = mat.stem_texture.as_ref().map(|s| tex(TexturePart::Stem, s));
    let even = |n: u32| (0..=n).map(|j| j as f32 / n as f32).collect::<Vec<_>>();
    for part in 1..=3 {
        for (index, member) in m.members().iter().enumerate() {
            let body = &m.bodies()[member.variant as usize];
            let s = body.shape();
            let c = &body.options().material;
            let col = |v: &str| linear_from_hex(v).unwrap_or([0.5; 3]);
            let mut sheet =
                |zone: u32,
                 stations: &[f32],
                 flags: u32,
                 colors: [&str; 2],
                 profile: &dyn Fn(f32) -> (Vec3, Quat, Vec2, f32)| {
                    let sides = if part == 1 { d.cap_sides } else { d.stem_sides };
                    let spots = if zone == 0 && d.paint_warts {
                        &s.warts[..]
                    } else {
                        &[]
                    };
                    out.patch(
                        MUSHROOM,
                        [part, index as u32],
                        [sides, stations.len() as u32 - 1],
                        flags | SECOND_DIAGONAL,
                    );
                    let ann = s.annulus.as_ref();
                    out.data.extend([
                        v(member.translation, member.scale),
                        member.rotation.to_array(),
                        [
                            zone as f32,
                            s.radius,
                            s.cap_roughness,
                            s.roughness_frequency,
                        ],
                        [
                            s.lobes,
                            s.lobe_depth,
                            s.lobe_phase,
                            f32::from_bits(s.noise_seed),
                        ],
                        s.asymmetry,
                        [
                            s.stem_roughness,
                            s.stem_height / s.neck_radius * 0.5,
                            ann.map_or(0., |a| a.raggedness),
                            ann.map_or(0., |a| a.inner),
                        ],
                        rgb(col(colors[0]), spots.len() as f32),
                        rgb(col(colors[1]), TAU * s.radius / sides as f32),
                        rgb(col(&c.wart), if c.gills { c.gill_strength } else { 0. }),
                        [
                            c.gill_lines as f32,
                            f32::from(c.cap_texture.is_some()),
                            f32::from(c.stem_texture.is_some()),
                            0.,
                        ],
                    ]);
                    out.data.extend(spots.iter().map(|w| v(w.centre, w.radius)));
                    let start = stations[0];
                    let span = stations[stations.len() - 1] - start;
                    for &t in stations {
                        let (origin, q, p, h) = profile(t);
                        let (a, _, before, _) = profile((t - span * 0.001).max(start));
                        let (b, _, after, _) = profile((t + span * 0.001).min(start + span));
                        let delta = after - before;
                        let along = q.inverse() * (b - a);
                        out.data.extend([
                            v(origin, h),
                            q.to_array(),
                            [p.x, p.y, (t - start) / span, 0.],
                            [delta.x, delta.y + along.y, 0., 0.],
                        ]);
                    }
                };
            if part == 1 {
                let cap = |p: Vec2| (s.cap_origin, s.cap_rotation, p, 0.);
                let top = s.top.stations(d.cap_segments);
                sheet(0, &top, END, [&c.cap_rim, &c.cap_centre], &|t| {
                    cap(s.top.at(t))
                });
                let a = s.underside.at(s.underside.length());
                let b = s.top.at(0.);
                if a != b {
                    sheet(1, &[0., 1.], 0, [&c.cap_rim; 2], &|t| cap(a.lerp(b, t)));
                }
                let mut under = s.underside.stations((d.cap_segments / 2).max(1));
                if !solid {
                    under.retain(|&t| t >= s.underside.corners()[1]);
                }
                sheet(
                    2,
                    &under,
                    if solid { START } else { 0 },
                    [&c.underside; 2],
                    &|t| cap(s.underside.at(t)),
                );
            } else if part == 2 {
                let stem = |t: f32, r: f32, down: f32| {
                    (
                        s.stem_centre(t),
                        s.stem_frame(t),
                        Vec2::new(s.stem_radius(t) * r, -down),
                        t,
                    )
                };
                sheet(
                    3,
                    &even(d.stem_segments),
                    0,
                    [&c.stem_base, &c.stem_top],
                    &|t| stem(t, 1., 0.),
                );
                if let Some(depth) = s.bottom_depth {
                    sheet(
                        4,
                        &even((d.stem_segments / 3).max(2)),
                        START,
                        [&c.stem_base; 2],
                        &|t| {
                            let (r, y) = (t * FRAC_PI_2).sin_cos();
                            stem(0., r, depth * y.max(0.))
                        },
                    );
                }
                if solid {
                    sheet(5, &[0., 1.], START | FLIP, [&c.stem_top; 2], &|t| {
                        stem(1., t, 0.)
                    });
                }
            } else if let Some(a) = &s.annulus
                && d.annulus
            {
                let st = a.profile.stations((d.stem_segments / 3).clamp(1, 4));
                for flags in [0, FLIP].into_iter().take(if solid { 2 } else { 1 }) {
                    sheet(6, &st, flags, [&c.annulus; 2], &|t| {
                        (s.stem_centre(a.at), s.stem_frame(a.at), a.profile.at(t), 0.)
                    });
                }
            }
        }
    }
    Ok(())
}
