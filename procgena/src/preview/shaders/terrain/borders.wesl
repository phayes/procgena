// Region borders drawn on the ground: the centre region's in green, and
// those between its neighbours in a paler, thinner line.

import package::terrain::geometry::outlines;

// Convert the nearest XZ offset to pixels along the stroke normal.
// On tilted faces the two world directions have different pixel scales.
fn border_distance(p: vec2f, dx: vec2f, dy: vec2f, first: u32, end: u32) -> f32 {
    var best = 1e6;
    for (var i=first; i<end; i++) {
        let line = outlines.lines[i];
        let ab = line.zw-line.xy;
        let v = p-line.xy;
        let d = v - ab*clamp(dot(v,ab)/dot(ab,ab),0.,1.);
        let slope = length(vec2f(dot(d,dx),dot(d,dy)));
        let distance = dot(d,d)/max(slope,1e-7);
        best = min(best,distance);
    }
    return best;
}

// Returns `colour` with any border at `p` drawn over it. `p` is in metres
// from the centre of the outlines' index, which reaches `radius` metres each
// way. `dx` and `dy` are the screen derivatives of `p`.
fn draw_borders(colour: vec3f, p: vec2f, radius: f32, dx: vec2f, dy: vec2f) -> vec3f {
    let cell = vec2u(clamp((p/radius+1.)*32.,vec2f(0.),vec2f(63.)));
    let ids = outlines.ranges[cell.x+64u*cell.y];
    let inner = border_distance(p,dx,dy,ids.x,ids.y);
    let outer = border_distance(p,dx,dy,ids.y,ids.z);
    let ink = vec3f(.012,.025,.024);
    var col = mix(colour,ink,.56*(1.-smoothstep(1.,2.4,outer)));
    col = mix(col,vec3f(.87,.94,.85),.76*(1.-smoothstep(.32,1.22,outer)));
    col = mix(col,ink,.85*(1.-smoothstep(2.,3.8,inner)));
    return mix(col,vec3f(.69,.99,.33),1.-smoothstep(1.1,2.1,inner));
}
