//! Which shaders make each kind of specimen.

use crate::flora_maps;

/// The text of every shader that grows, meshes or paints a specimen of
/// `kind`, such as `"stone"` or `"flora"`: this crate's own and those of
/// the generator crates it runs. Empty for a kind this crate doesn't make,
/// such as an Ecotope.
///
/// Hash it into the key of anything kept from a specimen, such as a saved
/// picture or impostor, so that editing one of these shaders makes the
/// old result stale while results of other kinds stay valid. Kinds that
/// name textures include the texture painter's shaders; add the textures'
/// own settings to the key as well
/// ([`texture_fingerprint`](flora_maps::texture_fingerprint)).
#[must_use]
pub fn kind_shaders(kind: &str) -> Vec<&'static str> {
    // The shaders that grow and mesh the specimen.
    let mut shaders: Vec<&'static str> = match kind {
        "flora" => vec![
            crate::flora::SOURCE,
            crate::flora::BOTANICAL,
            flora_maps::CUTS,
            flora_maps::SWATCH,
        ],
        "stone" => procgena_stone::shaders::COMPILED_WGSL
            .iter()
            .map(|(_, source)| *source)
            .chain([crate::SHADER])
            .collect(),
        "deadwood" => procgena_deadwood::gpu::SHADERS.to_vec(),
        "plant" => vec![crate::SHADER, crate::PLANT_GROWTH],
        "mushroom" => vec![crate::SHADER, procgena_mushroom::gpu::GROWTH],
        "fruit" | "flower" => vec![crate::SHADER, procgena_fruit::gpu::GROWTH],
        "produce" => crate::produce::shaders(),
        "vine" => crate::vine::shaders(),
        "texture" => vec![crate::SHADER],
        _ => return Vec::new(),
    };

    // The painter, for kinds whose pictures are painted with textures.
    if matches!(
        kind,
        "flora" | "stone" | "deadwood" | "mushroom" | "texture"
    ) {
        shaders.extend(flora_maps::painter_shaders());
    }
    shaders
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_its_own_shaders_and_painted_kinds_the_painter() {
        let painter = flora_maps::painter_shaders();
        for kind in crate::KINDS {
            let shaders = kind_shaders(kind);
            assert!(!shaders.is_empty(), "{kind}");
            let painted = painter.iter().all(|p| shaders.contains(p));
            assert_eq!(
                painted,
                matches!(
                    kind,
                    "flora" | "stone" | "deadwood" | "mushroom" | "texture"
                ),
                "{kind}"
            );
        }
        // A stone shader is no plant's, and a flora shader no stone's.
        let stone = procgena_stone::shaders::COMPILED_WGSL[0].1;
        assert!(!kind_shaders("plant").contains(&stone));
        assert!(!kind_shaders("stone").contains(&crate::flora::SOURCE));
        assert!(kind_shaders("ecotope").is_empty());
    }
}
