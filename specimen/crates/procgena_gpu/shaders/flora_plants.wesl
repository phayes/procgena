// Botanical draw entry points. Cover uses its projected atlas for reduced
// levels. Nature always remains geometry at every level.
import package::flora_fern::grow_card;
import package::flora_plants_surfaces::{begin, nature, count, transform};
import package::flora_plants_ferns::ferns;
import package::flora_plants_flowers::flowers;
import package::flora_plants_arid::succulent;
import package::flora_plants_water::water;
import package::flora_plants_ground::{moss,ground};
import package::flora_plants_plan::grow_plan;
import package::flora_plan_surfaces::{draw_piece, measure_piece, fit_plant};
import package::flora_plan_tiers::grow_tiers;
import package::flora_plan_nettles::grow_nettles;
import package::flora_plan_pasture::grow_pasture;
import package::flora_plan_meadow::grow_meadow_grass;
import package::flora_plan_sward::grow_sward;
import package::flora_plan_herbs::grow_herbs;
import package::flora_plan_dated_herbs::{grow_dated_herbs, grow_dated_milkweeds, grow_dated_tufts,
    grow_dated_understories, grow_dated_groves};
import package::flora_plan_paramo::grow_paramo;
import package::flora_plan_wetland::grow_wetland;
import package::flora_plan_tussock::grow_tussock;
import package::flora_plan_spires::grow_spires;
import package::flora_plan_bulbs::grow_bulbs;
import package::flora_plan_orchids::grow_orchids;
import package::flora_plan_glades::grow_glades;
import package::flora_plan_woodland::grow_woodland;
import package::flora_plan_fields::grow_fields;
import package::flora_plan_margins::grow_margins;
import package::flora_plan_ponds::grow_ponds;
import package::flora_plan_lilies::grow_lilies;
import package::flora_plan_alpines::grow_alpines;
import package::flora_plan_fronds::grow_fronds;
import package::flora_plan_flax::grow_flax;
import package::flora_plan_berries::grow_berry_plants;
import package::flora_plan_kitchen::grow_kitchen_herbs;
import package::flora_plan_wayside::grow_wayside;
import package::flora_plan_garden::grow_garden;
import package::flora_plan_plantation::grow_plantation_crops;
import package::flora_plan_moss::grow_mosses;
import package::flora_plan_understory::grow_understory;
import package::flora_plan_thicket::grow_thicket;
import package::flora_plan_succulents::grow_succulents;
import package::flora_plan_jungle::grow_jungle;
import package::flora_plan_warm_orchids::grow_warm_orchids;
import package::flora_plan_epiphytes::grow_epiphytes;
import package::flora_plan_tropics::grow_tropics;
import package::flora_plan_waters::grow_waters;
import package::flora_plan_traps::grow_traps;
import package::flora_plan_wilds::grow_wilds;
import package::flora_plan_outcrops::grow_outcrops;
import package::flora_plan_tree_ferns::grow_tree_ferns;
import package::flora_plan_climbers::grow_climbers;
import package::flora_plan_bamboos::grow_bamboos;
import package::flora_plan_grains::grow_grains;
import package::flora_plan_vegetables::grow_vegetables;
import package::flora_plan_garden_crops::grow_garden_crops;
import package::flora_plan_bush_crops::grow_bush_crops;
import package::flora_plan_strawberry::grow_strawberry;
import package::flora_plan_cacti::grow_cacti;
import package::flora_plan_bells::grow_bells;
import package::flora_plan_umbels::grow_umbels;
import package::flora_plan_parsley::grow_parsley;
import package::flora_plan_mulleins::grow_mulleins;
import package::flora_plan_whorls::grow_whorls;
import package::flora_plan_towers::grow_towers;
import package::flora_plan_composites::grow_composites;
import package::flora_plan_rosettes::grow_rosettes;
import package::flora_plan_legumes::grow_legumes;
import package::flora_plan_vines::grow_vines;
import package::flora_plan_mustards::grow_mustards;
import package::flora_plan_chicories::grow_chicories;
import package::flora_plan_greens::grow_greens;
import package::flora_plan_beds::grow_beds;
import package::flora_plan_hedges::grow_hedges;
import package::flora_plan_mist::grow_mist;
import package::flora_plan_sunny::grow_sunny;
import package::flora_plan_campions::grow_bellflowers;
import package::flora_plan_allotment::grow_allotment;
import package::flora_plan_data::{pieces, stems, word, PLANT_TIERS};
import package::flora_scrub::scrub;
import package::flora_vines::vine;
import package::flora_rock_daisy::rock_daisy;

import package::flora_common::{p, draw, vertices};
import package::flora_order::{begin_piece, end_piece, place_pieces};

// Keeping these as separate entry points lets the driver compile one
// species family on demand. A uniform switch still inlines all families.
//
// Each of them runs twice, with `order_axes` in between, see `flora_order`.
fn start(id:u32) -> bool {
    if id==0u { draw.instances=1u; }
    begin(id);
    begin_piece(id);
    return !nature() || id<count();
}

// Draws the crossed cards of a cover plant that is not a mesh.
@compute @workgroup_size(1)
fn grow_cards(@builtin(workgroup_id) group:vec3u) {
    if group.x==0u { draw.instances=1u; }
    grow_card(group.x);
}

@compute @workgroup_size(64)
fn finish_plants(@builtin(global_invocation_id) id:vec3u){
    let live=atomicLoad(&draw.count);
    if live>arrayLength(&vertices) {
        atomicStore(&draw.count,0u);
        return;
    }
    transform(id.x,live);
}

// Gives each stem or leaf of a plant without a plan its place in the mesh.
@compute @workgroup_size(1)
fn order_axes() {place_pieces(p.axis_count);}

// A planned plant takes five passes. The first puts its pieces where they grow. `draw_plan` then
// runs twice, first to count the vertices of each piece and then to draw it, with `order_plan`
// in between. The last removes a plant that doesn't fit its buffers.
@compute @workgroup_size(1)
fn place_plan() {
    draw.instances=1u;
    if word(PLANT_TIERS)!=0u {grow_tiers();} else {grow_plan();}
}

// The first pass for plans with a layout, by its kind.
@compute @workgroup_size(1)
fn place_nettles() {draw.instances=1u; grow_nettles();}
@compute @workgroup_size(1)
fn place_pasture() {draw.instances=1u; grow_pasture();}
@compute @workgroup_size(1)
fn place_meadow() {draw.instances=1u; grow_meadow_grass();}
@compute @workgroup_size(1)
fn place_sward() {draw.instances=1u; grow_sward();}
@compute @workgroup_size(1)
fn place_herbs() {draw.instances=1u; grow_herbs();}
@compute @workgroup_size(1)
fn place_dated_herbs() {draw.instances=1u; grow_dated_herbs();}
@compute @workgroup_size(1)
fn place_dated_milkweeds() {draw.instances=1u; grow_dated_milkweeds();}
@compute @workgroup_size(1)
fn place_dated_tufts() {draw.instances=1u; grow_dated_tufts();}
@compute @workgroup_size(1)
fn place_dated_understories() {draw.instances=1u; grow_dated_understories();}
@compute @workgroup_size(1)
fn place_dated_groves() {draw.instances=1u; grow_dated_groves();}
@compute @workgroup_size(1)
fn place_paramo() {draw.instances=1u; grow_paramo();}
@compute @workgroup_size(1)
fn place_wetland(){draw.instances=1u; grow_wetland();}
@compute @workgroup_size(1)
fn place_tussock() {draw.instances=1u; grow_tussock();}
@compute @workgroup_size(1)
fn place_spires() {draw.instances=1u; grow_spires();}
@compute @workgroup_size(1)
fn place_bulbs() {draw.instances=1u; grow_bulbs();}
@compute @workgroup_size(1)
fn place_orchids() {draw.instances=1u; grow_orchids();}
@compute @workgroup_size(1)
fn place_glades() {draw.instances=1u; grow_glades();}
@compute @workgroup_size(1)
fn place_woodland() {draw.instances=1u; grow_woodland();}
@compute @workgroup_size(1)
fn place_fields() {draw.instances=1u; grow_fields();}
@compute @workgroup_size(1)
fn place_margins() {draw.instances=1u; grow_margins();}
@compute @workgroup_size(1)
fn place_ponds() {draw.instances=1u; grow_ponds();}
@compute @workgroup_size(1)
fn place_lilies() {draw.instances=1u; grow_lilies();}
@compute @workgroup_size(1)
fn place_alpines() {draw.instances=1u; grow_alpines();}
@compute @workgroup_size(1)
fn place_fronds() {draw.instances=1u; grow_fronds();}
@compute @workgroup_size(1)
fn place_flax() {draw.instances=1u; grow_flax();}
@compute @workgroup_size(1)
fn place_bells() {draw.instances=1u; grow_bells();}
@compute @workgroup_size(1)
fn place_umbels() {draw.instances=1u; grow_umbels();}
@compute @workgroup_size(1)
fn place_parsley() {draw.instances=1u; grow_parsley();}
@compute @workgroup_size(1)
fn place_mulleins() {draw.instances=1u; grow_mulleins();}
@compute @workgroup_size(1)
fn place_whorls() {draw.instances=1u; grow_whorls();}
@compute @workgroup_size(1)
fn place_towers() {draw.instances=1u; grow_towers();}
@compute @workgroup_size(1)
fn place_composites() {draw.instances=1u; grow_composites();}
@compute @workgroup_size(1)
fn place_rosettes() {draw.instances=1u; grow_rosettes();}
@compute @workgroup_size(1)
fn place_legumes() {draw.instances=1u; grow_legumes();}
@compute @workgroup_size(1)
fn place_vines() {draw.instances=1u; grow_vines();}
@compute @workgroup_size(1)
fn place_mustards() {draw.instances=1u; grow_mustards();}
@compute @workgroup_size(1)
fn place_chicories() {draw.instances=1u; grow_chicories();}
@compute @workgroup_size(1)
fn place_greens() {draw.instances=1u; grow_greens();}
@compute @workgroup_size(1)
fn place_beds() {draw.instances=1u; grow_beds();}
@compute @workgroup_size(1)
fn place_hedges() {draw.instances=1u; grow_hedges();}
@compute @workgroup_size(1)
fn place_mist() {draw.instances=1u; grow_mist();}
@compute @workgroup_size(1)
fn place_sunny() {draw.instances=1u; grow_sunny();}
@compute @workgroup_size(1)
fn place_campions() {draw.instances=1u; grow_bellflowers();}
@compute @workgroup_size(1)
fn place_allotment() {draw.instances=1u; grow_allotment();}
@compute @workgroup_size(1)
fn place_berries() {draw.instances=1u; grow_berry_plants();}
@compute @workgroup_size(1)
fn place_strawberry() {draw.instances=1u; grow_strawberry();}
@compute @workgroup_size(1)
fn place_kitchen() {draw.instances=1u; grow_kitchen_herbs();}
@compute @workgroup_size(1)
fn place_wayside() {draw.instances=1u; grow_wayside();}
@compute @workgroup_size(1)
fn place_garden() {draw.instances=1u; grow_garden();}
@compute @workgroup_size(1)
fn place_plantation() {draw.instances=1u; grow_plantation_crops();}
@compute @workgroup_size(1)
fn place_moss() {draw.instances=1u; grow_mosses();}
@compute @workgroup_size(1)
fn place_understory() {draw.instances=1u; grow_understory();}
@compute @workgroup_size(1)
fn place_thicket() {draw.instances=1u; grow_thicket();}
@compute @workgroup_size(1)
fn place_succulents() {draw.instances=1u; grow_succulents();}
@compute @workgroup_size(1)
fn place_jungle() {draw.instances=1u; grow_jungle();}
@compute @workgroup_size(1)
fn place_warm_orchids() {draw.instances=1u; grow_warm_orchids();}
@compute @workgroup_size(1)
fn place_epiphytes() {draw.instances=1u; grow_epiphytes();}
@compute @workgroup_size(1)
fn place_tropics() {draw.instances=1u; grow_tropics();}
@compute @workgroup_size(1)
fn place_waters() {draw.instances=1u; grow_waters();}
@compute @workgroup_size(1)
fn place_traps() {draw.instances=1u; grow_traps();}
@compute @workgroup_size(1)
fn place_wilds() {draw.instances=1u; grow_wilds();}
@compute @workgroup_size(1)
fn place_outcrops() {draw.instances=1u; grow_outcrops();}
@compute @workgroup_size(1)
fn place_tree_ferns() {draw.instances=1u; grow_tree_ferns();}
@compute @workgroup_size(1)
fn place_climbers() {draw.instances=1u; grow_climbers();}
@compute @workgroup_size(1)
fn place_bamboos() {draw.instances=1u; grow_bamboos();}
@compute @workgroup_size(1)
fn place_grains() {draw.instances=1u; grow_grains();}
@compute @workgroup_size(1)
fn place_vegetables() {draw.instances=1u; grow_vegetables();}
@compute @workgroup_size(1)
fn place_garden_crops() {draw.instances=1u; grow_garden_crops();}
@compute @workgroup_size(1)
fn place_bush_crops() {draw.instances=1u; grow_bush_crops();}
@compute @workgroup_size(1)
fn place_cacti() {draw.instances=1u; grow_cacti();}

@compute @workgroup_size(64)
fn draw_plan(@builtin(global_invocation_id) id:vec3u) {
    draw_piece(id.x);
}
@compute @workgroup_size(1)
fn order_plan() {place_pieces(min(stems.pieces,arrayLength(&pieces)));}

// A measured plant takes these two passes before it is drawn. The first finds its bounds, and
// the second works out the scale for it.
@compute @workgroup_size(64)
fn measure_plan(@builtin(global_invocation_id) id:vec3u) {
    measure_piece(id.x);
}
@compute @workgroup_size(1)
fn scale_plan() {fit_plant();}

@compute @workgroup_size(1)
fn finish_plan() {
    let fits=atomicLoad(&draw.count)<=arrayLength(&vertices) && stems.pieces<=arrayLength(&pieces);
    if !fits {atomicStore(&draw.count,0u);}
}

@compute @workgroup_size(1)
fn grow_flowers(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { flowers(group.x); end_piece(group.x); }
}

@compute @workgroup_size(1)
fn grow_ferns(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { ferns(group.x); end_piece(group.x); }
}

@compute @workgroup_size(1)
fn grow_succulent(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { succulent(group.x); end_piece(group.x); }
}

@compute @workgroup_size(1)
fn grow_moss(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { moss(group.x); end_piece(group.x); }
}

@compute @workgroup_size(1)
fn grow_ground(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { ground(group.x); end_piece(group.x); }
}

@compute @workgroup_size(1)
fn grow_water(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { water(group.x); end_piece(group.x); }
}

@compute @workgroup_size(1)
fn grow_scrub(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { scrub(group.x); end_piece(group.x); }
}

@compute @workgroup_size(1)
fn grow_vine(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { vine(group.x); end_piece(group.x); }
}

@compute @workgroup_size(1)
fn grow_rock_daisy(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { rock_daisy(group.x); end_piece(group.x); }
}
