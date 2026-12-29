//! Draws hanging and climbing plants on a sample wall.
use super::flora_models::{mesh_of, photograph};
use super::*;
use glam::Vec3;
use procgena_core::library::Library;
use procgena_flora::vine::VineRecipe;
use procgena_gpu::{Vertex, VineDisc, VineHost, VineInput, VineRoot};

/// Boxes that things grow on.
#[derive(Default)]
struct Blocks {
    positions: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl Blocks {
    /// A wall 6 m wide and high whose front is at z = 0, with a ledge 3 m up that is 3 m wide
    /// and comes 0.6 m out.
    fn wall() -> Self {
        let mut wall = Self::default();
        wall.add(Vec3::new(6., 6., 0.2), Vec3::new(0., 3., -0.1));
        wall.add(Vec3::new(3., 0.2, 0.6), Vec3::new(0., 2.9, 0.3));
        wall
    }

    /// Adds a box of this size around `middle`.
    fn add(&mut self, size: Vec3, middle: Vec3) {
        for axis in 0..3 {
            for side in [-1., 1.] {
                // The face's own axes turn from right to up around its normal.
                let normal = side * Vec3::AXES[axis];
                let right = Vec3::AXES[(axis + 1) % 3];
                let up = normal.cross(right);
                let first = self.positions.len() as u32;
                for [x, y] in [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]] {
                    let corner = middle + 0.5 * size * (normal + x * right + y * up);
                    self.positions.push(corner.into());
                }
                self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
            }
        }
    }

    /// The triangles to draw, in one plain colour.
    fn vertices(&self) -> Vec<Vertex> {
        let corners = |t: &[u32]| [t[0], t[1], t[2]].map(|i| self.positions[i as usize]);
        self.indices
            .chunks(3)
            .flat_map(|t| {
                let corners = corners(t);
                let [a, b, c] = corners.map(Vec3::from);
                let normal = (b - a).cross(c - a).normalize().into();
                corners.map(|position| Vertex {
                    position,
                    normal,
                    colour: [0.42, 0.39, 0.35],
                    ..Default::default()
                })
            })
            .collect()
    }
}

/// Vines show on the wall that they grow on. Each recipe gets four pictures: climbing from the foot
/// of the wall, from afar and close up, then hanging from the ledge, in the same way.
///
/// Set `PROCGENA_VINE_GALLERY` to a folder to keep the pictures, named after their recipes.
/// `PROCGENA_VINES` picks the recipes: their keys, separated by commas.
#[test]
#[ignore = "requires a GPU"]
fn vines_grow_on_a_wall() {
    const N: u32 = 900;
    let keys = std::env::var("PROCGENA_VINES").unwrap_or("english_ivy".into());
    let i = Instance::new(InstanceDescriptor::new_without_display_handle());
    let a = block_on(i.request_adapter(&Default::default())).unwrap();
    let (device, q) = block_on(a.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&device);
    let mut library = Library::new();
    library.register::<VineRecipe>();
    library
        .load_assets(&procgena_core::library::assets_dir())
        .unwrap();
    let target = Target::new(&device, [N, N]);
    let output = readable_output(&device, [N, N]);
    let mut stage = Stage::new(&device);

    let wall = Blocks::wall();
    let host = VineHost::new(&wall.positions, &wall.indices).unwrap();
    let foot = [VineRoot {
        position: [0., 0.02, 0.],
        normal: [0., 0., 1.],
    }];
    let ledge: Vec<_> = (0..9u8)
        .map(|i| VineDisc {
            position: [0.2 * f32::from(i) - 0.8, 3., 0.45],
            normal: [0., 1., 0.],
            radius: 0.15,
        })
        .collect();
    let climbs = VineInput {
        host: &host,
        roots: &foot,
        area: &[],
        ground: 0.,
    };
    let hangs = VineInput {
        roots: &[],
        area: &ledge,
        ..climbs
    };

    // What to look at, and how many metres of it.
    let shots = [
        (climbs, [0., 1.4, 0.], 3.6),
        (climbs, [0.1, 1., 0.], 0.8),
        (hangs, [0., 2.7, 0.3], 2.6),
        (hangs, [0.1, 2.75, 0.6], 0.8),
    ];
    for key in keys.split(',') {
        let options = library.resolve::<VineRecipe>(key).unwrap().vine.clone();
        let mut sheet = image::RgbaImage::new(4 * N, N);
        for (column, (input, at, width)) in (0i64..).zip(shots) {
            let mut e = device.create_command_encoder(&Default::default());
            let vine = generator
                .encode_vine(&device, &mut e, &options, &input, false)
                .unwrap();
            q.submit([e.finish()]);
            let mut view = View {
                yaw: 0.45,
                pitch: 0.2,
                zoom: 1.44 * 6. / width,
                grid: false,
                ..Default::default()
            };
            // The wall is 6 m high, and the view turns around its middle.
            view.centre_on((Vec3::from(at) - Vec3::new(0., 3., 0.2)) / 6.);

            // Draw the bare wall, then the vine with it.
            let mut vertices = wall.vertices();
            let mut draw = |vertices: &[Vertex]| {
                let mesh = mesh_of(&device, vertices, vine.materials.clone());
                photograph(&device, &q, &mut stage, &mesh, &target, &output, view)
            };
            let bare = draw(&vertices);
            vertices.extend(vine.read_vertices(&device, &q).unwrap());
            let picture = draw(&vertices);
            let pixels = bare.pixels().zip(picture.pixels());
            let changed = pixels.filter(|(a, b)| a != b).count();
            assert!(changed > 20_000, "{key} shows in {changed} pixels");
            image::imageops::replace(&mut sheet, &picture, column * i64::from(N), 0);
        }
        if let Some(folder) = std::env::var_os("PROCGENA_VINE_GALLERY") {
            let path = std::path::Path::new(&folder).join(format!("{key}.png"));
            sheet.save(path).unwrap();
        }
    }
}
