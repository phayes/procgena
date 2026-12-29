// TreeGen maps.js and leaf-design.js. The midrib begins at the petiole.
import package::flora_native_outlines::{native_form,native_width};
import package::flora_paint_common::{p,PI};

fn edge_offset(phase: f32) -> f32 {
    let x = fract(phase);
    switch p.margin {
        case 2u {
            return p.tooth_depth * (x - 0.72);
        }
        case 3u {
            return p.tooth_depth * (0.66 * x + 0.34 * fract(x * 3.0) - 0.66);
        }
        case 4u {
            return p.tooth_depth * (sin(x * PI) - 0.84);
        }
        case 5u {
            let k = abs(2.0 * x - 1.0);
            return p.tooth_depth * (pow(k, 0.62) - 0.64 + pow(k, 14.0) * 0.41);
        }
        case 6u {
            return p.tooth_depth * sin(phase * 2.0 * PI);
        }
        case default {
            return 0.0;
        }
    }
}

// Signed distance to the maple silhouette and its vein intensity.
fn maple(across: f32, f: f32, variant: f32, speck: f32, network: f32) -> vec2f {
    let star = p.shape == 3u;
    let count = max(1.0, select(5.0, p.leaf_lobes, p.leaf_lobes >= 0.0));
    let depth = select(0.52, p.lobe_depth, p.lobe_depth >= 0.0);
    let red = p.palm == 2u;
    let sugar = p.palm == 1u;
    let side = sign(across);
    let dy = select((f - 0.386) * 1.63, (f - 0.309) * 1.47, red || sugar);
    let angle = atan2(across, dy);
    let radial = length(vec2f(across, dy));
    let a = angle * count + 0.081 * sin(3.0 * angle + variant) + p.palm_spread * sin(angle);
    let sector = abs(a / (2.0 * PI) - round(a / (2.0 * PI))) * 2.0;
    let wave = saturate(1.0 - sector);
    let tip = 1.0 - depth + depth * pow(wave, select(1.19, 1.65, star));
    let heel = select(0.81 + 0.148 * cos(angle) - 0.16 * pow(max(0.0, -cos(angle)), 4.0), 0.87 + 0.08 * cos(angle), star);
    let lobule = select((0.119 * cos(3.0 * a) + 0.035 * cos(6.0 * a)) * wave * (1.0 - wave) * 3.65, 0.0, star);
    let tooth = p.tooth * (sin(45.0 * angle + variant) + 0.48 * sin(91.0 * angle + side));
    var rim = (tip + lobule) * heel;
    let line = abs(sin(a * 0.5)) * radial;
    let branch = abs(sin(radial * 26.0 - 6.0 * line));
    var vein = 0.89 * exp(-line * 32.0) + 0.46 * exp(-branch * 11.0) + 0.17 * exp(-network * 8.0);
    if p.palm != 0u {
        let basal = saturate((-cos(angle) - 0.1) * 1.32);
        let web = sin(wave * PI);
        var shoulder = 0.032;
        var bump = 0.123;
        var power = 1.0;
        var cut = 0.28;
        switch p.palm {
            case 1u {
                shoulder = 0.09;
                bump = 0.156;
                cut = 0.39;
            }
            case 2u {
                cut = 0.45;
            }
            case 3u {
                shoulder = 0.105;
                cut = 0.38;
            }
            case 5u {
                shoulder = -0.051;
                bump = 0.037;
                power = 1.13;
            }
            case 6u {
                bump = 0.0;
                power = 1.49;
                cut = 0.15;
            }
            case 7u {
                shoulder = 0.043;
            }
            case default {

            }
        }
        let lobe = pow(wave, power) + web * (shoulder + bump * cos(3.8 * a + side * 0.28));
        let reach = (0.972 - 0.09 * abs(sin(angle))) * (1.0 - basal * cut);
        let sinus = select(depth, depth * 1.23, p.palm == 3u);
        rim = reach * (1.0 - sinus + sinus * lobe) + 0.023 * sin(3.0 * a + variant) * web;
        rim *= 0.994 + 0.033 * sin(3.0 * angle + variant) + 0.028 * sin(8.0 * angle);
        if p.palm == 9u {
            let upper = 0.56 + 0.42 * pow(wave, 1.4) + 0.025 * sin(6.0 * angle + variant);
            rim = mix(upper, 0.604 + 0.21 * cos(angle), saturate((abs(angle) - 1.03) * 3.2));
        }
        if p.palm == 8u {
            rim = (0.67 + 0.29 * cos(angle)) * (1.0 - depth + depth * pow(0.5 + 0.5 * cos(a), 0.82));
        }
        if p.palm == 4u {
            rim = heel * (1.0 - depth + depth * pow(0.5 + 0.5 * cos(a), 0.63)) * (1.0 + 0.057 * sin(3.0 * a + variant));
        }
        let dist = radial * sin(sector * PI / count);
        let fork = (radial - 0.85 * dist) * 7.0 + 0.18 * side + 0.021 * speck;
        vein = 1.18 * exp(-dist * 86.0) + 0.55 * exp(-abs(fork - round(fork)) * 24.0) * saturate(radial * 3.0) + 0.17 * exp(-network * 8.0);
    }
    let teeth = select(12.0, p.leaf_teeth, p.leaf_teeth > 0.0);
    rim += select(edge_offset(angle * teeth / PI), tooth, p.margin == 0u);
    return vec2f(rim - radial, vein);
}

// Number of lobes on each side of a scalloped leaf. The four pictures differ a little.
fn scallops(variant: f32) -> f32 {
    if (p.traits & 64u) != 0u {
        return select(4.3, p.leaf_lobes, p.leaf_lobes > 0.0);
    }
    return select(4.7, p.leaf_lobes, p.leaf_lobes > 0.0) + variant * 0.295;
}

// Position along the lobes on one edge of a scalloped leaf. Whole numbers mark lobe
// centres, and halfway points mark the deepest part of each gap.
fn scallop_phase(f: f32, x: f32, side: f32, variant: f32) -> f32 {
    if (p.traits & 64u) != 0u {
        return (f - 0.19 * x) * scallops(variant) + (0.43 * side + 0.2 * variant) / (2.0 * PI);
    }
    return (f - 0.115 * x) * scallops(variant) + (0.53 * side + 0.18 * sin(23.0 * f)) / (2.0 * PI);
}

// Distance from the central vein to the edge of a scalloped leaf at fraction `f`, for a
// known position along its lobes.
fn scallop_width(f: f32, phase: f32) -> f32 {
    let arch = max(0.0, sin(PI * f));
    let wave = 2.0 * PI * phase;
    let depth = select(select(0.288, 0.64, (p.traits & 64u) != 0u), p.lobe_depth, p.lobe_depth >= 0.0);
    if (p.traits & 64u) != 0u {
        return (0.58 + 0.5 * depth * pow(0.5 + 0.5 * cos(wave), 1.7) + 0.084 * cos(3.0 * wave)) * pow(arch, 0.44);
    }
    let scallop = cos(wave);
    let outline = (0.75 + depth * 0.5 * scallop - 0.037 * (2.0 * scallop * scallop - 1.0)) * pow(arch, 0.49) * (0.72 + 0.53 * f);
    let waist = 0.82 + 0.27 * f - 0.54 * exp(-(f - 0.49) * (f - 0.49) * 155.0);
    return outline * select(1.0, waist, (p.traits & 2u) != 0u);
}

// Number of gaps cut into each side of a leaf of the lobed form.
fn dip_count() -> f32 {
    return select(2.0, p.leaf_lobes, p.leaf_lobes >= 0.0);
}

// Position along those gaps on one edge. Whole numbers mark the deepest part of each.
fn dip_phase(f: f32, x: f32, side: f32, variant: f32) -> f32 {
    return (f - 0.175 * x - 0.031 * side) * dip_count() + (0.54 + 0.25 * sin(18.0 * f + variant)) / (2.0 * PI);
}

// Distance from the central vein to the edge of such a leaf at fraction `f`, for a known
// position along its gaps.
fn dip_width(f: f32, phase: f32) -> f32 {
    let dip = pow(0.5 + 0.5 * cos(2.0 * PI * phase), 2.65);
    let depth = select(0.49, p.lobe_depth, p.lobe_depth >= 0.0);
    return 0.91 * pow(max(0.0, sin(PI * f)), 0.51) * (1.0 - depth * dip);
}

// Width and lateral vein coordinate before compound and palmate cutouts.
fn outline_width(f: f32, v: f32, x: f32, side: f32, variant: f32, bend: f32, speck: f32) -> vec2f {
    let arch = max(0.0, sin(PI * f));
    let serration = 0.016 * sin(163.0 * v + variant) + 0.009 * sin(274.0 * v + side) + 0.014 * (speck - 0.5);
    let teeth = max(p.leaf_teeth, 0.0);
    var outline = 0.87 * pow(arch, 0.74) * (1.28 - 0.56 * f) + serration;
    var lateral = f - (0.29 + 0.037 * variant) * x - 0.092 * x * x + 0.034 * sin(8.0 * f + variant) * x + 0.012 * side;
    let odd = fract(variant * 0.5) > 0.0;
    var form = p.form;
    if form == 20u {
        form = array<u32, 4>(4u, 16u, 17u, 16u)[u32(variant)];
    }
    if form != 0u {
        var tooth = 0.0;
        if teeth > 0.0 && p.margin == 0u {
            tooth = 0.026 * cos(f * PI * 2.0 * teeth + 0.44 * side + variant) + 0.012 * cos(f * PI * 4.0 * teeth + variant);
        }
        let a = pow(arch, 0.64);
        switch form {
            case 1u {
                outline = 0.91 * a * (1.29 - 0.61 * f);
            }
            case 2u, 3u {
                outline = 0.87 * pow(arch, select(0.48, 0.56, form == 3u)) * (0.59 + 0.75 * f);
            }
            case 5u {
                let base = 0.054 * (1.0 + side * select(-1.0, 1.0, odd));
                let t = saturate((f - base) / (1.0 - base));
                outline = select(-0.05, 0.91 * pow(max(0.0, sin(PI * t)), 0.56) * (1.27 - 0.61 * t), t > 0.0);
            }
            case 6u {
                outline = 0.83 * pow(arch, 0.72) * (1.28 - 0.63 * f);
            }
            case 7u {
                outline = 0.8 * pow(arch, 0.24) * (1.16 - 0.43 * f);
            }
            case 8u {
                outline = pow(arch, 0.54) * (1.0 - 0.33 * f) + 0.09 * pow(0.5 + 0.5 * cos(f * teeth * PI * 2.0), 6.0);
            }
            case 9u {
                outline = 0.93 * pow(arch, 0.245) * (1.36 - 1.24 * f);
            }
            case 10u {
                outline = 0.92 * pow(arch, 0.71) * (1.47 - 0.99 * f);
            }
            case 11u {
                outline = 0.91 * a * (1.27 - 0.69 * f);
            }
            case 12u {
                outline = 0.87 * pow(arch, 0.45);
            }
            case 13u {
                let offset = side * select(-1.0, 1.0, odd);
                let base = 0.026 * (1.0 + offset);
                let t = saturate((f - base) / (1.0 - base));
                outline = pow(max(0.0, sin(PI * t)), 0.48) * (1.34 - 1.25 * t - 0.044 * offset);
                tooth *= saturate((t - 0.26) * 6.0) * saturate((1.0 - t) * 10.0);
            }
            case default {
                outline = 0.9 * a;
            }
        }
        outline = min(0.94 - bend * arch, outline + tooth + 0.004 * (speck - 0.5));
        lateral = f - x * (0.22 + 0.075 * variant) - 0.086 * x * x + 0.012 * side;
    }
    if p.shape == 1u && p.oak == 0u {
        outline = scallop_width(f, scallop_phase(f, x, side, variant));
        if (p.traits & 64u) == 0u {
            outline += serration * 0.3;
        }
        lateral = f - 0.147 * x + 0.017 * side;
    }
    if form == 0u && (p.shape == 10u || p.shape == 11u || p.shape == 6u) {
        outline = 0.9 * pow(arch, 0.63) * (0.99 + 0.18 * sin(f * PI * 2.0)) + serration * 0.26;
    }
    if (p.traits & 1u) != 0u {
        let adult = select(0.91, 0.84, odd) * pow(arch, 0.62 + 0.34 * f) * (1.13 - 0.32 * f);
        let juvenile = 0.91 * pow(arch, 0.46) * (1.03 - 0.16 * f);
        outline = mix(adult, juvenile, p.juvenile) + 0.11 * serration;
        lateral = f - 0.24 * x - 0.074 * x * x + 0.017 * side;
    }
    if p.shape == 9u {
        outline = 0.94 * pow(arch, 0.53) * (1.12 - 0.49 * f) + 0.023 * sin(f * select(18.0, teeth, teeth > 0.0) * PI * 2.0 + variant);
        if form == 21u {
            outline = 0.89 * pow(arch, 0.4) * (0.64 + 0.71 * f) + 0.022 * sin(f * teeth * PI * 2.0 + variant);
        }
    }
    switch form {
        case 15u {
            outline = pow(arch, 0.41) * (0.72 + 0.43 * f - 0.37 * exp(-(f - 0.44) * (f - 0.44) * 48.0));
        }
        case 16u {
            outline = pow(arch, 0.57) * (0.64 + 0.14 * f);
            if side == select(1.0, -1.0, variant == 3.0) {
                outline += 0.38 * exp(-(f - 0.45) * (f - 0.45) * 93.0) - 0.27 * exp(-(f - 0.55) * (f - 0.55) * 137.0);
            }
        }
        case 17u {
            outline = dip_width(f, dip_phase(f, x, side, variant));
            if p.form == 20u {
                outline = 0.61 * pow(arch, 0.56) + 0.38 * exp(-(f - 0.46) * (f - 0.46) * 98.0) - 0.22 * exp(-(f - 0.57) * (f - 0.57) * 111.0);
            }
        }
        case 18u {
            outline = 0.92 * pow(arch, 0.33);
        }
        case 19u {
            outline = 0.95 * pow(arch, 0.42) * (0.25 + 1.6 * f * f);
        }
        case 22u {
            let shoulder = 0.255 + 0.038 * side + 0.018 * variant;
            let t = f / shoulder;
            outline = 0.916 * select(pow((1.0 - f) / (1.0 - shoulder), 0.83), pow(max(0.0, t * (2.0 - t)), 0.48), t < 1.0);
        }
        case default {

        }
    }
    if native_form() {
        outline = native_width(f, x, side, variant);
    }
    return vec2f(outline, lateral);
}

fn vein_pattern(across: f32, f: f32, outline: f32, ribs: f32, speck: f32) -> f32 {
    let x = abs(across);
    let mid = exp(-x * 64.0 / p.vein_width);
    var q = f - 0.27 * x - 0.11 * x * x + 0.009 * speck;
    switch p.venation {
        case 3u {
            q = x * (0.67 + 0.26 * f);
        }
        case 2u {
            q = atan2(across, (f - 0.095) * 1.53) / PI;
        }
        case 4u {
            q = f - 0.64 * x * x - 0.14 * x;
        }
        case 6u {
            let radius = length(vec2f(x, f));
            let angle = atan2(x, f) * ribs;
            let forks = select(select(1.0, 2.0, radius > 0.31), 4.0, radius > 0.66);
            return 0.8 * exp(-abs(sin(angle * forks)) * 9.0 / p.vein_width);
        }
        case default {

        }
    }
    let rib = exp(-abs(q * ribs - round(q * ribs)) * 23.0 / p.vein_width);
    let border = select(0.0, exp(-abs(x - outline * 0.89) * 57.0 / p.vein_width), p.venation == 5u);
    return mid + 0.72 * rib * (1.0 - 0.6 * x) + 0.81 * border + 0.137 * exp(-abs(sin(133.0 * q + 35.0 * x + speck)) * 8.0);
}
