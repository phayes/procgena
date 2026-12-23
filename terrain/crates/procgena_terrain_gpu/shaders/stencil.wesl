// Sampling order matches label::shape_points. The last four probes measure
// slope over a small, fixed metre interval, independent of survey density.
public const PROBES = 13u;
public const EPSILON = 0.03125;
// Maps stored height index i to the probe number used by offset_at. The centre
// is always first. With five heights, indices 1–4 map to slope probes 9–12.
// With all 13, each index is already its probe number.
public fn probe_at(i:u32, kept:u32) -> u32 {
    return select(0u, i+PROBES-kept, i>0u);
}
public fn offset_at(k:u32, spacing:f32) -> vec2f {
    switch k {
        case 1u:{return vec2f(spacing,0.);}
        case 2u:{return vec2f(-spacing,0.);}
        case 3u:{return vec2f(0.,spacing);}
        case 4u:{return vec2f(0.,-spacing);}
        case 5u:{return vec2f(spacing,spacing);}
        case 6u:{return vec2f(spacing,-spacing);}
        case 7u:{return vec2f(-spacing,spacing);}
        case 8u:{return vec2f(-spacing,-spacing);}
        case 9u:{return vec2f(EPSILON,0.);}
        case 10u:{return vec2f(-EPSILON,0.);}
        case 11u:{return vec2f(0.,EPSILON);}
        case 12u:{return vec2f(0.,-EPSILON);}
        default:{return vec2f(0.);}
    }
}
