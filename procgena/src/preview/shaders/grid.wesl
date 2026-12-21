// The ground grid helps you judge size and distance in the specimen, Ecotope
// and Terrain previews. The main lines are one metre apart.

// Returns the grid opacity at ground position `p`, from 0 (clear) to 1 (opaque).
// Pass both `p` and the positive line spacing `spacing` in metres. Grid lines
// cross at (0, 0) and repeat in both directions.
// Set `fade.x` and `fade.y` to the smaller and larger gaps in pixels. In each
// direction, lines fade in as the gap grows from `fade.x` to `fade.y`.
// Call in uniform control flow so neighbouring pixels run this together.
fn grid_lines(p: vec2f, spacing: f32, fade: vec2f) -> f32 {
    let cells = p / spacing;
    let dx = dpdx(cells);
    let dy = dpdy(cells);
    let pixels = inverseSqrt(max(dx*dx + dy*dy, vec2f(1e-12)));
    let distance = abs(fract(cells + .5) - .5) * pixels;
    let opacity = smoothstep(vec2f(fade.x), vec2f(fade.y), pixels);
    let lines = opacity * (1. - smoothstep(vec2f(.05), vec2f(1.3), distance));
    return max(lines.x, lines.y);
}
