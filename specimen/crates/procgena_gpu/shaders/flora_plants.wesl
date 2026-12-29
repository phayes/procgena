// Botanical draw entry points. Cover uses its projected atlas for reduced
// levels. Nature always remains geometry at every level.
import package::flora_fern::grow_card;
import package::flora_plants_surfaces::{begin, nature, detail, family, count, transform};
import package::flora_plants_ferns::ferns;
import package::flora_plants_crops::crops;
import package::flora_plants_flowers::flowers;
import package::flora_plants_arid::{cactus, succulent};
import package::flora_plants_canopy::{bamboo,tropical,plantation,climber};
import package::flora_plants_water::{carnivore,water,marsh};
import package::flora_plants_edible::berries;
import package::flora_plants_epiphytes::epiphyte;
import package::flora_plants_ground::{moss,ground};
import package::flora_plants_meadow::meadow;
import package::flora_scrub::scrub;
import package::flora_vines::vine;
import package::flora_rock_daisy::rock_daisy;

import package::flora_common::{draw, vertices};

// Keeping these as separate entry points lets the driver compile one
// species family on demand. A uniform switch still inlines all families.
fn start(id:u32) -> bool {
    if id==0u { draw.instances=1u; }
    if !nature() && !detail() { grow_card(id); return false; }
    begin(id);
    return !nature() || family()==5u || id<count();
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

@compute @workgroup_size(1)
fn grow_meadow(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { meadow(group.x); }
}

@compute @workgroup_size(1)
fn grow_flowers(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { flowers(group.x); }
}

@compute @workgroup_size(1)
fn grow_crops(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { crops(group.x); }
}

@compute @workgroup_size(1)
fn grow_ferns(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { ferns(group.x); }
}

@compute @workgroup_size(1)
fn grow_cactus(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { cactus(group.x); }
}

@compute @workgroup_size(1)
fn grow_succulent(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { succulent(group.x); }
}

@compute @workgroup_size(1)
fn grow_bamboo(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { bamboo(group.x); }
}

@compute @workgroup_size(1)
fn grow_tropical(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { tropical(group.x); }
}

@compute @workgroup_size(1)
fn grow_moss(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { moss(group.x); }
}

@compute @workgroup_size(1)
fn grow_ground(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { ground(group.x); }
}

@compute @workgroup_size(1)
fn grow_plantation(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { plantation(group.x); }
}

@compute @workgroup_size(1)
fn grow_carnivore(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { carnivore(group.x); }
}

@compute @workgroup_size(1)
fn grow_water(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { water(group.x); }
}

@compute @workgroup_size(1)
fn grow_climber(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { climber(group.x); }
}

@compute @workgroup_size(1)
fn grow_berries(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { berries(group.x); }
}

@compute @workgroup_size(1)
fn grow_epiphyte(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { epiphyte(group.x); }
}

@compute @workgroup_size(1)
fn grow_marsh(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { marsh(group.x); }
}

@compute @workgroup_size(1)
fn grow_scrub(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { scrub(group.x); }
}

@compute @workgroup_size(1)
fn grow_vine(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { vine(group.x); }
}

@compute @workgroup_size(1)
fn grow_rock_daisy(@builtin(workgroup_id) group:vec3u) {
    if start(group.x) { rock_daisy(group.x); }
}
