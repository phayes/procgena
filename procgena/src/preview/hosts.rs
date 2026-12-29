//! The objects that vines grow on in the preview.
use bevy::math::{Vec2, Vec3, vec2, vec3};
use procgena_flora::vine::VineOptions;
use procgena_gpu::{Generator, GpuMesh, Specimen, Vertex, VineDisc, VineHost, VineInput, VineRoot};
use std::f32::consts::TAU;
use wgpu::{BufferUsages, util::DeviceExt};

/// What a vine grows on in the preview. Its size follows the vine's settings,
/// so that the vine has room to climb and hang.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SampleHost {
    /// A wall with a ledge.
    #[default]
    Wall,
    /// The trunk of a tree, cut off at the top.
    Trunk,
}

/// A host's surface, and where the vine starts on it.
struct Sample {
    corners: Vec<Corner>,
    /// Three corners for each triangle.
    indices: Vec<u32>,
    roots: Vec<VineRoot>,
    area: Vec<VineDisc>,
}

#[derive(Clone, Copy)]
struct Corner {
    position: Vec3,
    normal: Vec3,
    colour: [f32; 3],
}

/// The colours of the hosts, in linear light.
const STONE: [f32; 3] = [0.42, 0.39, 0.35];
const BARK: [f32; 3] = [0.15, 0.11, 0.08];
const WOOD: [f32; 3] = [0.45, 0.33, 0.2];

impl SampleHost {
    /// The host for a vine with these settings.
    fn sample(self, options: &VineOptions) -> Sample {
        let [climbs, hangs] = [options.start.foot, options.start.edges];
        // As high as the vine climbs, and high enough for strands to end above the ground.
        let mut top = 1.0_f32;
        if climbs {
            top = top.max(options.climb_height);
        }
        if hangs {
            top = top.max(1.1 * options.length + 0.4);
        }

        let mut sample = Sample {
            corners: vec![],
            indices: vec![],
            roots: vec![],
            area: vec![],
        };
        match self {
            Self::Wall => sample.wall(options, top),
            Self::Trunk => sample.trunk(options, top),
        }
        sample
    }
}

impl Sample {
    /// A wall whose front is at z = 0, with a ledge at the height `top`.
    fn wall(&mut self, options: &VineOptions, top: f32) {
        let [climbs, hangs] = [options.start.foot, options.start.edges];
        let ledge = vec3(if hangs { 2.0 } else { 1.4 }, 0.15, 0.4);
        let mut width = ledge.x + 1.0;
        if climbs {
            width = width.max(2.5 * options.climb_width + 0.6);
        }
        let height = top + 0.6;
        self.block(
            vec3(width, height, 0.2),
            vec3(0.0, 0.5 * height, -0.1),
            STONE,
        );
        self.block(ledge, vec3(0.0, top - 0.5 * ledge.y, 0.5 * ledge.z), STONE);

        if climbs {
            self.roots.push(VineRoot {
                position: [0.0, 0.02, 0.0],
                normal: [0.0, 0.0, 1.0],
            });
        }
        if hangs {
            // Along the front of the ledge.
            self.area.extend((0..9u8).map(|i| VineDisc {
                position: [0.2 * f32::from(i) - 0.8, top, ledge.z - 0.15],
                normal: [0.0, 1.0, 0.0],
                radius: 0.15,
            }));
        }
    }

    /// A trunk of the height `top` that gets thinner upwards.
    fn trunk(&mut self, options: &VineOptions, top: f32) {
        const SIDES: u32 = 32;
        const ROWS: u32 = 24;
        let height = if options.start.foot { top + 0.3 } else { top };
        let radius = |up: f32| 0.3 + 0.1 * (1.0 - up).powi(2);
        let around = |side: u32| Vec2::from_angle(TAU * side as f32 / SIDES as f32);

        // The bark.
        let first = self.corners.len() as u32;
        for row in 0..=ROWS {
            let up = row as f32 / ROWS as f32;
            for side in 0..SIDES {
                let way = around(side);
                let at = way * radius(up);
                self.corners.push(Corner {
                    position: vec3(at.x, height * up, at.y),
                    normal: vec3(way.x, 0.2 * (1.0 - up) / height, way.y).normalize(),
                    colour: BARK,
                });
                if row < ROWS {
                    let next = (side + 1) % SIDES;
                    let [a, b, c, d] = [side, next, side + SIDES, next + SIDES];
                    let corner = first + row * SIDES;
                    self.indices.extend([a, c, b, b, c, d].map(|i| corner + i));
                }
            }
        }

        // Its ends.
        for (y, normal) in [(0.0, -Vec3::Y), (height, Vec3::Y)] {
            let first = self.corners.len() as u32;
            let size = radius(y / height);
            let mut corner = |at: Vec2| {
                self.corners.push(Corner {
                    position: vec3(at.x, y, at.y),
                    normal,
                    colour: WOOD,
                });
            };
            corner(vec2(0.0, 0.0));
            (0..SIDES).for_each(|side| corner(around(side) * size));
            for side in 0..SIDES {
                let [a, b] = [1 + side, 1 + (side + 1) % SIDES];
                let turned = if normal.y > 0.0 { [0, b, a] } else { [0, a, b] };
                self.indices.extend(turned.map(|i| first + i));
            }
        }

        if options.start.foot {
            self.roots.push(VineRoot {
                position: [0.0, 0.02, radius(0.0)],
                normal: [0.0, 0.0, 1.0],
            });
        }
        if options.start.edges {
            self.area.push(VineDisc {
                position: [0.0, height, 0.0],
                normal: [0.0, 1.0, 0.0],
                radius: radius(1.0),
            });
        }
    }

    /// Adds a box of this size around `middle`.
    fn block(&mut self, size: Vec3, middle: Vec3, colour: [f32; 3]) {
        for axis in 0..3 {
            for side in [-1.0, 1.0] {
                // The face's own axes turn from right to up around its normal.
                let normal = side * Vec3::AXES[axis];
                let right = Vec3::AXES[(axis + 1) % 3];
                let up = normal.cross(right);
                let first = self.corners.len() as u32;
                for [x, y] in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
                    self.corners.push(Corner {
                        position: middle + 0.5 * size * (normal + x * right + y * up),
                        normal,
                        colour,
                    });
                }
                self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
            }
        }
    }

    /// The triangles to draw. Their part is 0, which no part of a vine has.
    fn vertices(&self) -> Vec<Vertex> {
        let corners = self.indices.iter().map(|i| self.corners[*i as usize]);
        corners
            .map(|corner| Vertex {
                position: corner.position.into(),
                normal: corner.normal.into(),
                colour: corner.colour,
                ..Default::default()
            })
            .collect()
    }
}

/// Grows the vine `spec` on `host`.
///
/// This submits its own commands, and blocks until the GPU has counted the
/// vine's triangles.
///
/// # Errors
///
/// When `spec` isn't a vine, when its settings are invalid, and when nothing
/// can grow, with a message to show.
pub fn grow(
    generator: &Generator,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    spec: &Specimen,
    host: SampleHost,
) -> Result<GpuMesh, String> {
    grow_on(generator, device, queue, spec, host).map(|(vine, _)| vine)
}

/// Grows the vine `spec` on `host`, as [`grow`] does, and returns it, then
/// the vine and its host as one mesh to draw.
///
/// # Errors
///
/// As for [`grow`].
pub fn grow_with_host(
    generator: &Generator,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    spec: &Specimen,
    host: SampleHost,
) -> Result<(GpuMesh, GpuMesh), String> {
    let (vine, sample) = grow_on(generator, device, queue, spec, host)?;
    let own = sample.vertices();

    // The vine's triangles, then the host's.
    let vertices = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Vine and its host"),
        size: vine.vertices.size() + size_of_val(&own[..]) as u64,
        usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let staging = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Vine host"),
        contents: bytemuck::cast_slice(&own),
        usage: BufferUsages::COPY_SRC,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    let end = vine.vertices.size();
    encoder.copy_buffer_to_buffer(&vine.vertices, 0, &vertices, 0, end);
    encoder.copy_buffer_to_buffer(&staging, 0, &vertices, end, staging.size());
    queue.submit([encoder.finish()]);

    // Frame the host, with room for leaves around it.
    let points = own.iter().map(|v| Vec3::from(v.position));
    let (low, high) = points.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), p| {
        (low.min(p), high.max(p))
    });
    let room = vec3(0.15, 0.0, 0.15);
    let shown = GpuMesh {
        vertices,
        vertex_count: vine.vertex_count + own.len() as u32,
        indirect: None,
        bounds: bounds(device, low - room, high + room),
        materials: vine.materials.clone(),
        sprigs: None,
    };
    Ok((vine, shown))
}

fn grow_on(
    generator: &Generator,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    spec: &Specimen,
    host: SampleHost,
) -> Result<(GpuMesh, Sample), String> {
    let options = spec.vine()?;
    let sample = host.sample(&options);
    let positions: Vec<_> = sample.corners.iter().map(|c| c.position.into()).collect();
    let surface = VineHost::new(&positions, &sample.indices)?;
    let input = VineInput {
        host: &surface,
        roots: &sample.roots,
        area: &sample.area,
        ground: 0.0,
    };
    let vine = generator.grow_vine(device, queue, &options, &input, false)?;
    Ok((vine, sample))
}

/// The [`bounds`](GpuMesh::bounds) of a mesh from `low` to `high`, in metres,
/// that has no resting plane.
pub fn bounds(device: &wgpu::Device, low: Vec3, high: Vec3) -> wgpu::Buffer {
    // The negated minimum, then the maximum, as integers in the same order as the numbers.
    let ordered = |x: f32| {
        let bits = x.to_bits();
        if bits >> 31 == 0 {
            bits | 1 << 31
        } else {
            !bits
        }
    };
    let mut words = [0u32; 8];
    for (word, x) in words
        .iter_mut()
        .zip((-low).to_array().into_iter().chain(high.to_array()))
    {
        *word = ordered(x);
    }
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Mesh bounds"),
        contents: bytemuck::bytes_of(&words),
        usage: BufferUsages::STORAGE,
    })
}
