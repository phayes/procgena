//! Use the original growth streams, including trellising, continuation buds,
//! pruning, cluster slots and leaf orientations. The GPU sweeps the resulting
//! centre lines and expands each leaf into one or two alpha-tested cards.
use super::{Specimen, plan::*};
use glam::Vec3;
use procgena_tree::*;

pub fn budget(o: &TreeOptions) -> Result<(), String> {
    let b = &o.branch;
    let mut n = u64::from(b.stems);
    let mut sections = 0u64;
    for level in 0..=b.levels as usize {
        sections = sections.saturating_add(n.saturating_mul(u64::from(b.sections[level]) + 1));
        if level < b.levels as usize {
            n = n.saturating_mul(
                u64::from(b.children[level]) + u64::from(o.tree_type == TreeType::Deciduous),
            );
        }
    }
    if sections > 1_000_000 || n.saturating_mul(o.leaves.count.into()) > 500_000 {
        return Err("Too many branches or leaves for an interactive preview".into());
    }
    Ok(())
}

pub fn plan(spec: &Specimen, out: &mut Plan) -> Result<(), String> {
    let o = spec.options::<TreePreset>()?;
    budget(&o)?;
    let tree = Skeleton::generate(&o).map_err(|e| e.to_string())?;
    let d = &o.game_level;
    let bark = BarkMaterial::new(&o.bark);
    let leaf = LeafMaterial::new(&o.leaves);
    if bark.textured {
        out.materials.surface = Some(format!(
            "tree/{}",
            bark_texture_path(
                &o.bark.kind,
                TextureSize::Size512,
                BarkMap::Color,
                TextureCompression::Bc7
            )
        ));
    }
    if !tree.leaves.is_empty() {
        out.materials.leaf = Some(format!(
            "tree/{}",
            leaf_texture_path(&o.leaves.kind, LeafMap::Color, TextureCompression::Bc7)
        ));
        out.materials.cutoff = leaf.alpha_cutoff;
    }
    let kept = |b: &SkeletonBranch| b.level == 0 || b.base_radius >= d.min_branch_radius;
    let sides =
        |b: &SkeletonBranch| (b.segment_count as f32 * d.segment_factor).round().max(3.) as u32;
    let mut caps = vec![[d.closed; 2]; tree.branches.len()];
    for (i, b) in tree.branches.iter().enumerate() {
        if let Some(a) = b.parent {
            let p = &tree.branches[a.branch];
            if kept(b)
                && kept(p)
                && a.section + 1 == p.sections.len()
                && a.t == 0.
                && sides(p) == sides(b)
                && b.sections.first() == p.sections.last()
            {
                caps[i][0] = false;
                caps[a.branch][1] = false;
            }
        }
    }
    for (i, b) in tree.branches.iter().enumerate().filter(|(_, b)| kept(b)) {
        let tag = [b.level + 1, i as u32];
        let last = b.sections.len() - 1;
        let stride = d.section_stride.max(1) as usize;
        let rows = last.div_ceil(stride);
        let point = caps[i][1] && b.sections[last].radius == 0.;
        let flags = if point { END } else { 0 } | if bark.flat_shading { FLAT } else { 0 };
        let wraps = (b.base_radius * o.bark.texture_scale.x).round().max(1.);
        let color = rgb(bark.base_color, if bark.textured { 1. } else { 0. });
        let section = |k: usize| {
            let j = (k * stride).min(last);
            let s = b.sections[j];
            let y = match o.bark.uv_mode {
                BarkUvMode::Continuous => j,
                BarkUvMode::Mirrored => k % 2,
            };
            [
                v(s.origin, s.radius),
                s.orientation.to_array(),
                [wraps, y as f32 * bark.uv_scale[1], 0., 0.],
            ]
        };
        out.patch(RING, tag, [sides(b), rows as u32], flags);
        out.data.push(color);
        for k in 0..=rows {
            out.data.extend(section(k));
        }
        for (k, seal, flip) in [
            (0, caps[i][0] && b.sections[0].radius > 0., 0),
            (rows, caps[i][1] && !point, FLIP),
        ] {
            if seal {
                out.patch(CAP, tag, [sides(b), 0], flip | (flags & FLAT));
                out.data.push(color);
                out.data.extend(section(k));
            }
        }
    }
    let n = d.leaf_stride.max(1) as usize;
    let mut order: Vec<_> = (0..tree.leaves.len()).collect();
    if n > 1 {
        let parent = |i: usize| tree.leaves[i].parent;
        let along = |i: usize| parent(i).section as f32 + parent(i).t;
        order.sort_by(|&a, &b| {
            parent(a)
                .branch
                .cmp(&parent(b).branch)
                .then(along(b).total_cmp(&along(a)))
        });
        order = order
            .chunk_by(|&a, &b| parent(a).branch == parent(b).branch)
            .flat_map(|g| g.iter().step_by(n).copied())
            .collect();
        order.sort_unstable();
    }
    let double = d.billboard.unwrap_or(o.leaves.billboard) == Billboard::Double;
    for i in order {
        let l = tree.leaves[i];
        out.patch(CARD, [5, i as u32], [1, if double { 2 } else { 1 }], 0);
        out.data.extend([
            v(l.origin, l.size),
            l.orientation.to_array(),
            rgb(leaf.base_color, d.leaf_scale),
            [f32::from(leaf.rounded_normals), 0., 0., 0.],
        ]);
    }
    for (part, tag) in [(ClusterPart::Fruit, 6), (ClusterPart::Flowers, 7)] {
        let (clusters, slots) = tree.clusters(part);
        for (i, c) in clusters
            .iter()
            .enumerate()
            .step_by(d.cluster_stride.max(1) as usize)
        {
            let f = &slots[c.slot as usize];
            super::fruit::cluster(
                out,
                f,
                if d.lower_clusters {
                    f.lod().lower
                } else {
                    f.lod().game
                },
                Some((
                    [tag, i as u32],
                    c.origin,
                    c.orientation,
                    c.scale * d.cluster_scale,
                )),
            )?;
        }
    }
    if o.trellis.enabled && o.trellis.visible {
        for (i, wire) in o.trellis.wires().iter().enumerate() {
            out.tube(
                [8, i as u32],
                &[wire.start, wire.end],
                o.trellis.cylinder_radius,
                8,
                TrellisMaterial::new(&o.trellis).base_color,
                Vec3::Z,
            );
        }
    }
    Ok(())
}
