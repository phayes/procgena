//! Draws plants on several days of the year.
use super::flora_models::{is_flower, is_leaf, photograph};
use super::*;
use glam::Vec3;

/// Draws one sheet for each plant: a column for each day, with the whole plant above and its
/// nearest leaves or flowers below. Every day has the same scale, so that growth shows.
///
/// Set `PROCGENA_YEAR_PICTURES` to the folder for the pictures, or the test does nothing.
/// `PROCGENA_PLANT_KEYS` picks the plants: whole recipe keys, separated by commas.
/// `PROCGENA_YEAR_DAYS` lists the days, from 1 to 365, or `0` for a plant without one.
#[test]
#[ignore = "requires a GPU and only draws pictures"]
fn pictures_of_a_year() {
    const N: u32 = 320;
    let Some(folder) = std::env::var_os("PROCGENA_YEAR_PICTURES") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let keys = std::env::var("PROCGENA_PLANT_KEYS").unwrap();
    let days =
        std::env::var("PROCGENA_YEAR_DAYS").unwrap_or("20,100,125,150,190,235,280,320".into());
    let days: Vec<u32> = days.split(',').map(|day| day.parse().unwrap()).collect();
    let i = Instance::new(InstanceDescriptor::new_without_display_handle());
    let a = block_on(i.request_adapter(&Default::default())).unwrap();
    let (device, q) = block_on(a.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&device);
    let library = asset_library();
    let target = Target::new(&device, [N, N]);
    let output = readable_output(&device, [N, N]);
    let mut stage = Stage::new(&device);

    for key in keys.split(',') {
        // Grow the plant on every day, and find its largest size.
        let mut grown = vec![];
        for &day in &days {
            let mut plant = flora(key);
            let options = std::sync::Arc::make_mut(&mut plant.value);
            options["game_level"] = "full".into();
            if day > 0 {
                options["recipe"]["day"] = day.into();
            }
            let mut e = device.create_command_encoder(&Default::default());
            let mesh = super::super::grow(&generator, &device, &mut e, &plant, &library)
                .unwrap_or_else(|error| panic!("{key} on day {day}: {error}"));
            let (tx, rx) = std::sync::mpsc::channel();
            mesh.measure(&device, &mut e, move |size| tx.send(size).unwrap());
            q.submit([e.finish()]);
            let (vertices, sprigs) = match mesh.read_parts(&device, &q) {
                Ok(parts) => parts,
                Err(error) => {
                    eprintln!("{key} on day {day}: {error}");
                    continue;
                }
            };
            let size = rx.recv().unwrap().unwrap();
            let [low, high] = [size.min, size.max].map(Vec3::from);
            let own = vertices.iter().filter(|v| is_leaf(v) || is_flower(v));
            let placed = sprigs.iter().flat_map(|sprig| &sprig.placements);
            let points: Vec<_> = own
                .map(|v| Vec3::from(v.position))
                .chain(placed.map(|p| Vec3::from(p.position)))
                .collect();
            grown.push((mesh, low, high, points));
        }
        let largest = grown
            .iter()
            .map(|(_, low, high, _)| (*high - *low).max_element())
            .fold(0., f32::max);
        let top = grown
            .iter()
            .map(|(_, _, high, _)| high.y)
            .fold(0., f32::max);

        // Draw both rows.
        let mut sheet = image::RgbaImage::new(grown.len() as u32 * N, 2 * N);
        for (column, (mesh, low, high, points)) in grown.iter().enumerate() {
            let extent = (*high - *low).max_element();
            let middle = 0.5 * (*low + *high);
            let base = View {
                grid: false,
                ..Default::default()
            };
            let eye = base.axes()[2];
            let nearest = points
                .iter()
                .copied()
                .max_by(|a, b| a.dot(eye).total_cmp(&b.dot(eye)))
                .unwrap_or(middle);
            let shown = largest.min(0.2 * largest + 0.1);
            let views = [
                (Vec3::Y * (0.5 * top), extent / largest),
                (nearest, 1.44 * extent / shown),
            ];
            for (row, (aim, zoom)) in views.into_iter().enumerate() {
                let mut view = View { zoom, ..base };
                view.centre_on((aim - middle) / extent);
                let picture = photograph(&device, &q, &mut stage, mesh, &target, &output, view);
                let [x, y] = [column, row].map(|at| at as i64 * i64::from(N));
                image::imageops::replace(&mut sheet, &picture, x, y);
            }
        }
        sheet.save(folder.join(format!("{key}.png"))).unwrap();
    }
}
