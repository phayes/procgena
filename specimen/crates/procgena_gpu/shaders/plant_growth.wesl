// One invocation per crown. The prefix of earlier accent decisions fixes
// output order regardless of the order in which workgroups execute.
import package::layout::crown::{crown_at, crown_seed, crown_unit};
import package::planning::{controls, data, Cursor, append, publish};

fn mid_count(n: u32) -> u32 {
    return min(8u, 2u * (n / 4u) + min(n % 4u, 2u));
}

fn branch(k: u32, n: u32, opposite: bool, reduced: bool) -> u32 {
    if !reduced { return k; }
    let kept = mid_count(n);
    if opposite {
        return 2u * ((2u * (k / 2u) + 1u) * max(1u, n / 2u) / (2u * max(1u, kept / 2u))) + k % 2u;
    }
    return (2u * k + 1u) * n / (2u * kept);
}

fn accent(seed: u32) -> bool {
    return crown_unit(seed ^ 0x2c1b3c6du) < controls[1].y;
}

fn strip(c: ptr<function, Cursor>, part: u32, id: u32, rows: u32) {
    append(c, 10u, vec2u(part, id), vec2u(1u, rows), 6u);
}

@compute @workgroup_size(64)
fn plan_plant(@builtin(global_invocation_id) id: vec3u) {
    let root = id.x;
    let config = controls[0];
    if root >= u32(config.x) { return; }
    let seed = bitcast<u32>(controls[1].x);
    let reduced = controls[1].z != 0.0;
    let crown = crown_at(seed, root, config);
    let flower = accent(crown.seed);
    let src = select(2u, 18u, flower);
    let base = 17u * root;
    for (var i = 0u; i < 16u; i++) { data[base + i] = controls[src + i]; }
    let stems = u32(controls[3].y);
    data[base + 1u].x = bitcast<f32>(crown.seed);
    data[base + 16u] = vec4f(crown.offset, crown.facing, crown_unit(seed ^ 0x5bc0u));
    let counts = vec2u(u32(controls[14].x), u32(controls[16].x));
    let kept = select(counts, vec2u(mid_count(counts.x), mid_count(counts.y)), reduced);
    let main_rows = select(8u, select(4u, 3u, counts.x == 0u), reduced);
    let child_rows = select(select(4u, 2u, counts.y != 0u), 1u, reduced);
    let tip_rows = select(3u, 1u, reduced);
    let accent_rows = select(8u, 3u, reduced);
    if !flower && reduced {
        let ratio = vec2f(counts) / vec2f(max(kept, vec2u(1u)));
        data[base + 13u].y *= min(0.85 * ratio.x, 2.4);
        data[base + 15u].y *= min(0.85 * ratio.x * ratio.y, 2.4);
    }
    var accents = 0u;
    for (var previous = 0u; previous < root; previous++) {
        accents += u32(accent(crown_seed(seed, previous)));
    }
    let strips = 1u + kept.x * (1u + kept.y);
    let tris = 2u * main_rows - 1u + kept.x * (2u * child_rows - 1u + kept.y * (2u * tip_rows - 1u));
    var c = Cursor(stems * (accents + (root - accents) * strips),
        stems * (accents * (2u * accent_rows - 1u) + (root - accents) * tris), base);
    for (var stem = 0u; stem < stems; stem++) {
        let key = (root * stems + stem) * 1024u;
        strip(&c, 1u, key, select(main_rows, accent_rows, flower));
        if flower { continue; }
        for (var a = 0u; a < kept.x; a++) {
            let i = branch(a, counts.x, controls[14].y < 0.5, reduced);
            strip(&c, 2u, key + i, child_rows);
            for (var b = 0u; b < kept.y; b++) {
                let j = branch(b, counts.y, controls[16].y < 0.5, reduced);
                strip(&c, 3u, key + i * 32u + j, tip_rows);
            }
        }
    }
    c.word = base + 17u;
    if root + 1u == u32(config.x) { publish(c); }
}
