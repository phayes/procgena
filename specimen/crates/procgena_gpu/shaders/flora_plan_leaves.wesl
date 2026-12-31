// Shapes the toothed and lobed leaves of planned plants, with `flora_leaf_halves`. Such a leaf is
// one piece. `begin_leaf` reads it, `half_size` says how large each half is, `begin_half` shapes
// one half, and `half_corner` then gives the corners of its triangles.
import package::flora_common::p;
import package::flora_plan_data::{number, state, rand, Piece};
import package::flora_leaf_halves::{lay_sheet, lobed_half, lobed_halves, lobed_size, sheet, toothed_half, toothed_size,
    Half, Serrate};
import package::flora_lobes::Lobes;

var<private> has_lobes:bool;
var<private> serrate:Serrate;
var<private> lobes:Lobes;
// Half the width of a leaflet, and the way that its foot faces.
var<private> wide:f32;
var<private> outer:f32;
var<private> lobe_rows:u32;
var<private> pleat:f32;
var<private> outline_seed:f32;
// Depth of the grooves at the veins.
var<private> crease:f32;

// Plants seen from further away have no teeth.
fn has_teeth() -> bool {return p.lod==0u;}
fn jitter() -> f32 {return 2.0*rand()-1.0;}

// Returns the number of halves. The table that the piece points to is one of those from `toothed`
// and `lobed` in flora/tools/plan-growth.mjs.
fn begin_leaf(q:Piece) -> u32 {
    let at=q.data;
    state=q.state;
    lay_sheet(q.a.xyz,q.b.xyz,q.c.xyz,q.a.w,q.colour);
    has_lobes=number(at)!=0.0;
    if has_lobes {
        lobe_rows=u32(number(at+1u));
        crease=number(at+2u);
        pleat=number(at+3u);
        lobes=Lobes(number(at+4u),number(at+5u),number(at+6u),number(at+7u),number(at+8u),number(at+9u),
            number(at+10u),number(at+11u),number(at+12u),number(at+13u),number(at+14u));
        sheet.cup=0.1+0.1*jitter();
        outline_seed=3.0*jitter();
    } else {
        wide=number(at+1u);
        serrate=Serrate(u32(number(at+2u)),u32(number(at+3u)),number(at+4u),number(at+5u),number(at+6u),number(at+7u),
            number(at+8u),number(at+9u),number(at+10u),number(at+11u),number(at+12u),number(at+13u));
        crease=serrate.crease;
        outer=q.c.w;
        sheet.fold=0.2+0.1*jitter();
    }
    sheet.droop=tan(0.5*q.b.w)+sheet.cup;
    return select(2u,lobed_halves(lobes),has_lobes);
}

// The size of each half, which is known before any is shaped.
fn half_size() -> Half {
    if has_lobes {return lobed_size(lobes,lobe_rows);}
    return toothed_size(serrate,has_teeth());
}
fn begin_half(h:u32) {
    if has_lobes {
        lobed_half(h,lobes,lobe_rows,pleat,outline_seed);
    } else {
        toothed_half(h,wide,outer,serrate,has_teeth());
    }
}
