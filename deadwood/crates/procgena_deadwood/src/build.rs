//! End-fit assertions inspect the profiles returned by compute.
use crate::{DeadwoodOptions, EndKind, MAX_END_SHARE, Piece};

fn fit_ends(base: EndKind, tip: EndKind, r0: f32, r1: f32, length: f32) -> (EndKind, EndKind) {
    let options = DeadwoodOptions {
        ends: crate::EndsOptions { base, tip },
        length,
        diameter: 2.0 * r0,
        taper: r1 / r0,
        ..Default::default()
    };
    let piece = Piece::new(options).unwrap();
    let [a, b] = piece.limbs()[0].ends;
    (a.kind, b.kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DeadwoodRecipe, Piece};

    /// The length both ends of `ends` take up, for radii `r0` and `r1`.
    fn spans(ends: (EndKind, EndKind), r0: f32, r1: f32) -> f32 {
        ends.0.span(r0) + ends.1.span(r1)
    }

    #[test]
    fn ends_that_fit_are_unchanged() {
        let base = EndKind::Saw { tilt: 10.0 };
        let tip = EndKind::Axe { angle: 60.0 };
        assert_eq!(fit_ends(base, tip, 0.1, 0.1, 3.0), (base, tip));
    }

    #[test]
    fn long_ends_shrink_just_enough_to_fit() {
        let base = EndKind::Chainsaw {
            tilt: 30.0,
            step: 0.3,
        };
        let tip = EndKind::Snapped {
            jaggedness: 1.0,
            splinters: 5,
            one_sided: 1.0,
        };
        let (r0, r1, length) = (0.2, 0.18, 0.8);
        assert!(spans((base, tip), r0, r1) > MAX_END_SHARE * length);

        let fitted = fit_ends(base, tip, r0, r1, length);
        let used = spans(fitted, r0, r1);
        assert!(used <= MAX_END_SHARE * length, "{fitted:?} uses {used}");
        assert!(
            used > 0.99 * MAX_END_SHARE * length,
            "{fitted:?} shrank too far"
        );
        // Same shapes, gentler; the splinter count is kept.
        assert!(matches!(fitted.0, EndKind::Chainsaw { tilt, .. } if tilt < 30.0));
        assert!(matches!(
            fitted.1,
            EndKind::Snapped { jaggedness, splinters: 5, .. } if jaggedness < 1.0
        ));
    }

    #[test]
    fn ends_that_cannot_shrink_enough_become_flat_cuts() {
        // A natural tip always reaches one radius; on a stem shorter than
        // that it can't fit, and nor can an axe cut.
        let flat = EndKind::Saw { tilt: 0.0 };
        // The longer end, the tip, goes flat; the axe cut, opened as wide as
        // it goes, then fits.
        let fitted = fit_ends(
            EndKind::Axe { angle: 40.0 },
            EndKind::Taper {},
            0.1,
            0.1,
            0.1,
        );
        assert_eq!(fitted, (EndKind::Axe { angle: 150.0 }, flat));
        // On a stem too short for even that, both go flat.
        let fitted = fit_ends(
            EndKind::Axe { angle: 40.0 },
            EndKind::Taper {},
            0.1,
            0.1,
            0.02,
        );
        assert_eq!(fitted, (flat, flat));
        // A natural tip too long for the stem goes flat on its own.
        let fitted = fit_ends(flat, EndKind::Taper {}, 0.1, 0.1, 0.2);
        assert_eq!(fitted, (flat, flat));
        // A thin natural tip fits once a blunter axe cut makes room.
        let fitted = fit_ends(
            EndKind::Axe { angle: 40.0 },
            EndKind::Taper {},
            0.1,
            0.02,
            0.2,
        );
        assert!(
            matches!(fitted.0, EndKind::Axe { angle } if angle > 40.0),
            "{fitted:?}"
        );
        assert_eq!(fitted.1, EndKind::Taper {});
    }

    #[test]
    fn every_recipe_builds_with_any_end_shape() {
        let shapes = [
            EndKind::Saw { tilt: 45.0 },
            EndKind::Chainsaw {
                tilt: 30.0,
                step: 0.3,
            },
            EndKind::Axe { angle: 30.0 },
            EndKind::Snapped {
                jaggedness: 1.0,
                splinters: 24,
                one_sided: 1.0,
            },
            EndKind::Taper {},
        ];
        for recipe in DeadwoodRecipe::all() {
            for base in shapes {
                for tip in shapes {
                    let mut o = recipe.deadwood.clone();
                    o.ends = crate::EndsOptions { base, tip };
                    let piece = Piece::new(o);
                    assert!(piece.is_ok(), "{}: {base:?} {tip:?}", recipe.name);
                }
            }
        }
    }
}
