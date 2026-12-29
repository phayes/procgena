// The flowers of a vine, which grow beside its leaves. After ProcThreeTree 2.31.0,
// hanging/grow.js. See flora/LICENSE-TreeGen.

import package::vine_common::{
    setup, arena, points, shoots, leaves, region, Leaf, Shoot, Plant, plant, unit, flat_on, child,
    random, unpack_way, pack_way, place_of, first_shoot_point, MARKS, OWNERS, CREEPS, FACE, BRACT,
    TUBE, CUP, BRACTS, PETALS, UP, TAU,
};

// As in src/vine.rs.
const MOST_POINTS: u32 = 262144u;
const MOST_LEAVES: u32 = 131072u;

// The parts of the flowers beside the leaves at point `i` of `shoot`: none at most points.
fn flower_parts(shoot: Shoot, kind: Plant, i: u32) -> u32 {
    if kind.flower == 0u { return 0u; }
    // Arching shoots flower towards their tips.
    let t = f32(i) / f32(max(1u, shoot.steps));
    let chance = 0.55 * kind.bloom * setup.flowers * select(1.0, 0.6, (shoot.flags & CREEPS) != 0u)
        * select(1.0, 0.45 + 0.8 * t, kind.droop < 0.5);
    if random(child(shoot.key, 0x60000u + i), 0u).x >= chance { return 0u; }

    // Three flowers of three bracts and a heart, or some faces, which may share a stalk.
    if kind.flower == BRACTS { return 12u; }
    return kind.flower_count + select(0u, 1u, kind.flower == PETALS);
}

// Where `flower_parts` found flowers, lists their parts after the leaves of the same point.
@compute @workgroup_size(64)
fn flourish(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= MOST_POINTS { return; }
    let marks = region(MARKS);
    let start = arena[marks + id.x];
    let end = arena[marks + id.x + 1u];
    if start == end || end > MOST_LEAVES { return; }
    let owner = arena[region(OWNERS) + id.x];
    let shoot = shoots[(owner & 0x7fffffffu) - 1u];
    let kind = plant(shoot.flags & 15u);
    let first = start + select(1u, 2u, kind.pair);
    if first >= end { return; }

    // The flowers turn to the light, on the side away from the leaf.
    let at = first_shoot_point() + id.x;
    let p = place_of(points[at]);
    let out = unpack_way(points[at].w);
    let along = unit(p - place_of(points[at - 1u]), UP);
    let hand = select(1.0, -1.0, (owner & 0x80000000u) != 0u);
    let side = unit(cross(along, out), vec3f(1.0, 0.0, 0.0)) * hand;
    let key = child(shoot.key, 0x60000u + at - shoot.first);
    let r = random(key, 1u);
    let size = kind.flower_size * (0.85 + 0.3 * r.x);
    let aim = unit(out + UP * 0.5 + side * 0.35 + (random(key, 2u) - 0.5) * 0.7, out);
    let head = p + aim * (0.055 + 0.04 * r.z) + UP * 0.02;

    for (var i = first; i < end; i++) {
        let k = i - first;
        let own = child(key, 8u + k);
        let s = random(own, 0u);
        var part = Leaf(p, 0u, p, 0u, pack_way(out), size, at, (shoot.flags & 15u) | FACE, r.y,
            1.08, 1.0, 1u);
        var face = aim;
        var tip = UP;

        if kind.flower == BRACTS {
            // Three papery bracts stand around each tiny flower.
            let flower = child(key, 32u + k / 4u);
            let a = random(flower, 0u);
            let axis = unit(aim + (random(flower, 1u) - 0.5) * 0.9, aim);
            part.at = p + aim * (0.02 + 0.025 * a.x) + side * (0.03 * (a.y - 0.3))
                + along * (0.03 * (f32(k / 4u) - 1.0) * (0.4 + a.z));
            if k % 4u == 3u {
                part.row ^= FACE | TUBE;
                part.foot = part.at;
                part.at += axis * (size * 0.45);
            } else {
                part.row ^= FACE | BRACT;
                let right = unit(flat_on(vec3f(0.3, 0.9, 0.2), axis), vec3f(1.0, 0.0, 0.0));
                let turned = random(flower, 2u).x * 7.0 + f32(k % 4u) * TAU / 3.0;
                let beside = unit(right * cos(turned) + cross(axis, right) * sin(turned), right);
                tip = unit(axis * 0.75 + beside * 0.85, axis);
                face = unit(flat_on(axis * 0.6 - beside * 0.75, tip), axis);
                part.shade *= 0.82 + 0.18 * s.x;
            }
        } else {
            var spin = s.y * 7.0;
            if kind.flower == PETALS {
                // A rounded head of florets on a long stalk.
                part.foot = select(head, p, k == 0u);
                part.at = head;
                if k == 0u {
                    part.row ^= FACE | TUBE;
                } else {
                    let y = 1.0 - 1.25 * (f32(k) - 0.5) / f32(kind.flower_count);
                    let around = f32(k - 1u) * 2.4 + shoot.phase * 9.0;
                    let right = unit(cross(aim, select(UP, vec3f(1.0, 0.0, 0.0), abs(aim.y) > 0.9)), UP);
                    face = unit(aim * y + (right * cos(around) + cross(aim, right) * sin(around))
                        * sqrt(max(0.0, 1.0 - y * y)), aim);
                    part.at = head + face * (size * 0.72);
                    part.size *= 0.95;
                    part.shade *= 0.85 + 0.15 * s.x;
                    spin = around;
                }
            } else {
                let spread = (random(own, 1u) - 0.5) * select(0.0, 1.0, kind.flower_count > 1u);
                let far = select(0.03 + 0.02 * s.x, 0.012, kind.flower == CUP);
                part.at = p + aim * far + spread * (size * 2.1);
                face = unit(aim + spread * 1.1, aim);
            }
            let across = unit(flat_on(vec3f(cos(spin), sin(spin), 0.31), face),
                unit(cross(face, UP), vec3f(1.0, 0.0, 0.0)));
            tip = cross(face, across);
        }
        part.face = pack_way(face);
        part.tip = pack_way(tip);
        leaves[i] = part;
    }
}
