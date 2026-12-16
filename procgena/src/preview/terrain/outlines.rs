//! Index the region graph's polylines by map cell. The fragment shader
//! measures distance on the rendered surface, so lines follow the mesh
//! in orbit, map view and wire mode without separate height queries.
use procgena_terrain_gpu::Neighbourhood;
use std::collections::BTreeSet;
use wgpu::{
    Buffer, BufferUsages, Device,
    util::{BufferInitDescriptor, DeviceExt},
};

const SIDE: usize = 64;

fn index(
    region: &Neighbourhood,
    centre: glam::Vec2,
    half: f32,
    mask: bool,
) -> (Vec<[u32; 4]>, Vec<[f32; 4]>) {
    let mut cells = vec![Vec::new(); SIDE * SIDE];
    let mut seen = BTreeSet::new();
    let mut ranges = vec![[0; 4]; SIDE * SIDE];
    let cell = |x: f32| ((x / (2. * half) + 0.5) * SIDE as f32).floor() as i32;
    let range =
        |a: f32, b: f32| (cell(a.min(b)) - 1).max(0)..=(cell(a.max(b)) + 1).min(SIDE as i32 - 1);
    for (i, r) in region.regions().iter().enumerate() {
        if mask && i != 0 {
            break;
        }
        for e in &r.edges {
            if !seen.insert(e.id) {
                continue;
            }
            for segment in e.polyline.windows(2) {
                let (a, b) = (segment[0].as_vec2() - centre, segment[1].as_vec2() - centre);
                let line = [a.x, a.y, b.x, b.y];
                // A cell of padding keeps the stroke intact across bins.
                for z in range(a.y, b.y) {
                    // Clipping uses a horizontal ray. Collect the whole
                    // row in column zero for the central polygon.
                    let columns = if mask { 0..=0 } else { range(a.x, b.x) };
                    for x in columns {
                        let id = z as usize * SIDE + x as usize;
                        cells[id].push(line);
                        if i == 0 {
                            ranges[id][1] += 1;
                        }
                    }
                }
            }
        }
    }
    let mut lines = Vec::new();
    for (range, cell) in ranges.iter_mut().zip(cells) {
        range[0] = lines.len() as u32;
        range[1] += range[0];
        lines.extend(cell);
        range[2] = lines.len() as u32;
    }
    // A close-up can lie entirely inside a region. WGSL still requires
    // the storage binding to contain at least one element.
    if lines.is_empty() {
        lines.push([0.; 4]);
    }
    (ranges, lines)
}

pub(super) fn upload(
    d: &Device,
    region: &Neighbourhood,
    centre: glam::Vec2,
    half: f32,
    mask: bool,
) -> Buffer {
    let (ranges, lines) = index(region, centre, half, mask);
    let mut data = bytemuck::cast_slice(&ranges).to_vec();
    data.extend_from_slice(bytemuck::cast_slice(&lines));
    d.create_buffer_init(&BufferInitDescriptor {
        label: Some("Region borders"),
        contents: &data,
        usage: BufferUsages::STORAGE,
    })
}
