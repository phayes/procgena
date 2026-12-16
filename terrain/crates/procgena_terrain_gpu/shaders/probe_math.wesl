// Exact predicates specialized for the 65 × 65 Procgena probe grid.
// All callers supply XZ in [0,64]², in probe units even at coarse LOD.
// Keep the general Pecania predicates for arbitrary feature coordinates.
import nibe_gpu::math::integer::wide::{
    I64, i64_from_i32, add_i64, sub_i64, mul_wide_i32, mul_i64,
    neg_i64, sign_i64, cmp_i64,
};
import pecania::workgroup::grid::{
    GridFlip, GRID_DEGENERATE, GRID_WINDING, GRID_NONCONVEX,
    GRID_COCIRCULAR, GRID_LEGAL, GRID_ILLEGAL,
};

fn cross2(a:vec2i,b:vec2i) -> i32 { return a.x*b.y-a.y*b.x; }
public fn area2(a:vec2i,b:vec2i,c:vec2i) -> i32 { return cross2(b-a,c-a); }

fn before(a:vec2i,b:vec2i) -> bool { return a.x<b.x || (a.x==b.x && a.y<b.y); }

// Same convexity, invalid input and cocircular tie policy as delaunay_grid.
// Coordinate differences are at most 64. Three products of lifts and
// crosses fit i32 even with the loose bound 3 × 8192 × 8192.
public fn probe_flip(a:vec2i,b:vec2i,c:vec2i,d:vec2i) -> GridFlip {
    let first = sign(area2(a,b,c));
    let second = sign(area2(b,a,d));
    if first==0 || second==0 { return GridFlip(GRID_DEGENERATE,false); }
    if first!=second { return GridFlip(GRID_WINDING,false); }
    if sign(area2(a,d,c))!=first || sign(area2(d,b,c))!=first {
        return GridFlip(GRID_NONCONVEX,false);
    }
    let x=a-d;
    let y=b-d;
    let z=c-d;
    let circle=dot(x,x)*cross2(y,z)+dot(y,y)*cross2(z,x)+dot(z,z)*cross2(x,y);
    if circle==0 {
        let prefer=(before(c,a)&&before(c,b)) || (before(d,a)&&before(d,b));
        return GridFlip(GRID_COCIRCULAR,prefer);
    }
    let wanted=sign(circle)==first;
    return GridFlip(select(GRID_LEGAL,GRID_ILLEGAL,wanted),wanted);
}

// Closed, positive-area triangle. Weights sum to the denominator,
// at most 4096. Form all products before subtracting so opposite
// extreme signed heights never require a 33-bit i32 difference.
public fn residual(weights:vec3i, heights:vec3i, sample:i32, denom:i32) -> I64 {
    let ab=add_i64(mul_wide_i32(weights.x,heights.x),mul_wide_i32(weights.y,heights.y));
    let cp=sub_i64(mul_wide_i32(weights.z,heights.z),mul_wide_i32(denom,sample));
    let value=add_i64(ab,cp);
    if sign_i64(value)<0 { return neg_i64(value); }
    return value;
}

// Numerators are below 2^44. Cross products stay below 2^56 for the
// greedy order and below 2^57 with a doubled denominator for grouping.
public fn compare_errors(a:I64,ad:i32,b:I64,bd:i32) -> i32 {
    if ad==bd { return cmp_i64(a,b); }
    return cmp_i64(mul_i64(a,i64_from_i32(bd)),mul_i64(b,i64_from_i32(ad)));
}
