//! Region borders follow the terrain in map, orbit and wireframe views.
//! A grid lets the shader check only nearby border segments.
use super::land::Outline;
use wgpu::{
    Buffer, BufferUsages, Device,
    util::{BufferInitDescriptor, DeviceExt},
};

const SIDE: usize = 64;

fn index(
    outline: &Outline,
    centre: glam::Vec2,
    half: f32,
    mask: bool,
) -> (Vec<[u32; 4]>, Vec<[f32; 4]>) {
    let mut cells = vec![Vec::new(); SIDE * SIDE];
    let mut ranges = vec![[0; 4]; SIDE * SIDE];
    let cell = |x: f32| ((x / (2. * half) + 0.5) * SIDE as f32).floor() as i32;
    let range =
        |a: f32, b: f32| (cell(a.min(b)) - 1).max(0)..=(cell(a.max(b)) + 1).min(SIDE as i32 - 1);
    // List the centre region's borders first. Only these borders define the mask.
    let others = if mask { &[] } else { outline.others.as_slice() };
    for (lines, central) in [(outline.centre.as_slice(), true), (others, false)] {
        for line in lines {
            for segment in line.windows(2) {
                let (a, b) = (segment[0].as_vec2() - centre, segment[1].as_vec2() - centre);
                // The shader can't measure distance to a line of no length.
                if a == b {
                    continue;
                }
                let line = [a.x, a.y, b.x, b.y];
                // Include adjacent cells so lines don't break at cell boundaries.
                for z in range(a.y, b.y) {
                    // Store the row in column zero so the shader can count
                    // border crossings along a horizontal ray to test the mask.
                    let columns = if mask { 0..=0 } else { range(a.x, b.x) };
                    for x in columns {
                        let id = z as usize * SIDE + x as usize;
                        cells[id].push(line);
                        if central {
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
    // A close-up may contain no borders. The shader still needs a nonempty buffer.
    if lines.is_empty() {
        lines.push([0.; 4]);
    }
    (ranges, lines)
}

pub(super) fn upload(
    d: &Device,
    outline: &Outline,
    centre: glam::Vec2,
    half: f32,
    mask: bool,
) -> Buffer {
    let (ranges, lines) = index(outline, centre, half, mask);
    let mut data = bytemuck::cast_slice(&ranges).to_vec();
    data.extend_from_slice(bytemuck::cast_slice(&lines));
    d.create_buffer_init(&BufferInitDescriptor {
        label: Some("Region borders"),
        contents: &data,
        usage: BufferUsages::STORAGE,
    })
}
