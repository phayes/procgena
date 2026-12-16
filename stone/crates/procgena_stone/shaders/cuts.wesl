// One lane per cut. Write the table once per request before the grid and
// gradient passes repeatedly sample it. The completed table is also the
// source for analytic host queries.
import package::generate::Request;
import package::field::normalize_or;
import package::hash::pcg3d_unit;

struct CutRequest {
    rock: Request,
    controls: vec4f,
}

@group(0) @binding(0) var<storage, read_write> cuts: CutRequest;

@compute @workgroup_size(64)
fn build_cuts(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= cuts.rock.steps { return; }
    let seed = cuts.rock.seed;
    let controls = cuts.controls;
    let point = pcg3d_unit(vec3u(i, seed, 0x63617276u));
    var d = normalize_or(point * 2.0 - 1.0, vec3f(0.0, 1.0, 0.0));
    if controls.w > 0.0 {
        let a = abs(d);
        var axis = vec3f(0.0);
        if a.x >= a.y && a.x >= a.z {
            axis.x = sign(d.x);
        } else if a.y >= a.z {
            axis.y = sign(d.y);
        } else {
            axis.z = sign(d.z);
        }
        d = normalize(mix(d, axis, controls.w));
    }
    let jitter = pcg3d_unit(vec3u(i, seed, 0x63617277u)).x;
    let radius = controls.x + controls.y * jitter;
    cuts.rock.spheres[i] = vec4f(-d * radius, controls.z * radius);
}
