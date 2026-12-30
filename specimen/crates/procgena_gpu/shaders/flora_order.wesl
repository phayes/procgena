// Gives each piece of a field plant a fixed place in the mesh, so that the triangles are in the
// same order every time the plant grows. One invocation draws a piece, or a whole stem or leaf
// of a plant without a plan, and the invocations of a pass finish in any order.
//
// The pass that draws the pieces therefore runs twice. The first time it only counts the
// vertices of each piece. `place_pieces` then adds the counts up in the order of the pieces, and
// the second time each piece writes its vertices from its own place on.
import package::flora_common::{density, draw};

// Field plants have no canopy to shade. `flora_plants_surfaces` keeps bounds in the first six
// numbers of `density`, and these come after them. `STARTS` in `flora.rs` is the same.
const IS_PLACED=6u;
const STARTS=8u;

// Whether this pass only counts vertices. A function that draws a surface must still call `claim`
// then, and take the random numbers that later surfaces depend on, but can leave out the rest.
var<private> counting:bool;
var<private> next:u32;

// Runs before anything of piece `id` is drawn.
fn begin_piece(id:u32) {
    counting=atomicLoad(&density[IS_PLACED])==0u;
    next=atomicLoad(&density[STARTS+id]);
}
// Returns the first of the next `count` vertices of the piece.
fn claim(count:u32) -> u32 {
    let first=next;
    next+=count;
    return first;
}
// Runs after all of piece `id` is drawn.
fn end_piece(id:u32) {
    if counting {atomicStore(&density[STARTS+id],next);}
}

// Turns the counts of the first `count` pieces into their places, and sets the size of the mesh.
fn place_pieces(count:u32) {
    var total=0u;
    for(var i=0u;i<count;i++) {
        let vertices=atomicLoad(&density[STARTS+i]);
        atomicStore(&density[STARTS+i],total);
        total+=vertices;
    }
    atomicStore(&draw.count,total);
    atomicStore(&density[IS_PLACED],1u);
}
