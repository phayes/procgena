use super::{TerrainTags as T, *};
use futures_lite::future::block_on;
use wgpu::{
    Device, Queue,
    util::{self, DeviceExt},
};

#[test]
fn filters_require_complete_support() {
    let t = T(T::GULLY | (T::VALLEY << 16));
    assert_eq!(
        t.matches(T::VALLEY, T::GULLY | T::BLUFF, T::CLIFF),
        Some(true)
    );
    assert_eq!(t.matches(T::VALLEY, 0, T::GULLY), Some(false));
    assert_eq!(t.matches(T::BASIN, 0, 0), Some(false));
    assert_eq!(t.matches(0, T::RIDGE, 0), Some(false));
    assert_eq!(T(T::PENDING << 16).matches(0, 0, T::GULLY), None);
}

// Isolate detection from the builder. Provide exact analytic samples in
// the published layout without any triangle approximation or noise.
fn surface(d: &Device, k: ChunkKey, h: impl Fn(f32, f32) -> f32) -> Chunk {
    let mut c = Chunk::new(d, k);
    let mut data = [0u32; 259];
    data[0] = 1;
    for i in 0..256 {
        let x = (i % 16) as f32 * 4. - 32.;
        let z = (i / 16) as f32 * 4. - 32.;
        data[i + 3] = h(x, z).to_bits();
    }
    c.land = d.create_buffer_init(&util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&data),
        usage: U::STORAGE | U::COPY_SRC,
    });
    c
}

fn read(d: &Device, q: &Queue, b: &Buffer) -> Vec<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    util::DownloadBuffer::read_buffer(d, q, &b.slice(..), move |r| tx.send(r).unwrap());
    d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    bytemuck::cast_slice(&rx.recv().unwrap().unwrap()).to_vec()
}

#[test]
#[ignore = "requires a compute adapter"]
fn analytic_forms_margins_and_negative_ancestry() {
    let adapter = block_on(wgpu::Instance::default().request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let g = Generator::new(&d).unwrap();
    let mut e = d.create_command_encoder(&Default::default());
    let key = ChunkKey::new(-1, -1, 0);
    let p = upload(
        &d,
        "sites",
        &[[34f32, 34.], [0., 0.], [64., 0.], [-0.125, 12.]],
    );
    type Case = (&'static str, fn(f32, f32) -> f32, u32);
    let cases: [Case; 16] = [
        (
            "rotated bluff",
            |x, z| 1.5 * (x + z) - 0.03 * (x - z).powi(2),
            T::RIDGE | T::CLIFF | T::STEEP_CLIFF | T::BLUFF | T::HILLSIDE,
        ),
        ("flat", |_, _| 0., 0),
        ("incline", |x, z| x * 0.5 + z * 0.25, T::HILLSIDE),
        ("ridge", |x, z| -0.04 * (x - z).powi(2), T::RIDGE),
        (
            "valley",
            |x, z| 0.04 * (x + z).powi(2) + 0.005 * (x - z).powi(2),
            T::VALLEY,
        ),
        ("basin", |x, z| 0.05 * (x * x + z * z), T::BASIN),
        ("peak", |x, z| -0.05 * (x * x + z * z), T::PEAK),
        ("saddle", |x, z| x * z * 0.05, T::RIDGE | T::VALLEY),
        (
            "steep",
            |x, _| x * 2.,
            T::HILLSIDE | T::CLIFF | T::STEEP_CLIFF,
        ),
        (
            "sheer",
            |x, _| x * 5.,
            T::HILLSIDE | T::CLIFF | T::SHEER_CLIFF,
        ),
        (
            "rounded wall",
            |x, z| 2. * x - 0.05 * z * z,
            T::RIDGE | T::CLIFF | T::STEEP_CLIFF | T::BLUFF | T::HILLSIDE,
        ),
        (
            "shelf",
            |x, _| if x.abs() <= 4. { 0. } else { 2. * x },
            T::CLIFF | T::LEDGE,
        ),
        (
            "channel",
            |x, _| if x == 0. { -2. } else { 0. },
            T::VALLEY | T::GULLY,
        ),
        (
            "diagonal trench",
            |x, z| if x == z { -2. } else { 0. },
            T::VALLEY | T::GULLY,
        ),
        (
            "diagonal crest",
            |x, z| if x == -z { 2. } else { 0. },
            T::RIDGE,
        ),
        (
            "shallow incision",
            |x, _| if x == 0. { -0.25 } else { 0. },
            0,
        ),
    ];
    let mut outputs = Vec::new();
    for (name, h, expected) in cases {
        let c = surface(&d, key, h);
        let t = g.classify(&mut e, &c, &[], None).unwrap();
        outputs.push((name, g.tag_points(&mut e, &t, &p).unwrap(), expected));
    }
    let flat = |k| surface(&d, k, |_, _| 0.);
    let west = flat(ChunkKey::new(-2, -1, 0));
    let north = flat(ChunkKey::new(-1, -2, 0));
    let diagonal = flat(ChunkKey::new(-2, -2, 0));
    let centre = flat(key);
    let mut margin = |sources: &[&Chunk]| {
        let tags = g.classify(&mut e, &centre, sources, None).unwrap();
        g.tag_points(&mut e, &tags, &p).unwrap()
    };
    let missing = margin(&[&west, &north]);
    let complete = margin(&[&diagonal, &north, &west]);
    assert!(g.classify(&mut e, &centre, &[&west, &west], None).is_err());
    // Quadrant (3,3) at depth two. Local (18,18) visits column
    // and row 13. At x=32 the source enters unsupported column 14.
    let root = surface(&d, key.parent().unwrap().parent().unwrap(), |x, _| {
        0.1 * x * x
    });
    let broad = g.classify(&mut e, &root, &[], None).unwrap();
    assert!(g.classify(&mut e, &centre, &[], Some(&broad)).is_err());
    let intermediate = flat(key.parent().unwrap());
    let mid = g
        .classify(&mut e, &intermediate, &[], Some(&broad))
        .unwrap();
    let child = surface(&d, key, |_, z| -0.08 * z * z);
    let fine = g.classify(&mut e, &child, &[], Some(&mid)).unwrap();
    let replacement = flat(key);
    assert!(g.tag_vertices(&mut e, &replacement, &fine).is_err());
    drop((mid, broad, root, intermediate));
    let sites = upload(
        &d,
        "negative quadrant",
        &[[18f32, 18.], [31.999, 18.], [32., 18.]],
    );
    let inherited = g.tag_points(&mut e, &fine, &sites).unwrap();
    // A steep inner step on a broad flat profile needs coarse cliff
    // context. One such site has support and a second lacks it.
    let wall = surface(&d, key.parent().unwrap(), |x, _| 5. * x);
    let wall_tags = g.classify(&mut e, &wall, &[], None).unwrap();
    let ramp = surface(&d, key, |x, _| if x.abs() == 4. { 2. * x } else { 0. });
    let ramp_tags = g.classify(&mut e, &ramp, &[], Some(&wall_tags)).unwrap();
    let where_ = upload(&d, "cliff support", &[[34f32, 34.], [34., 50.]]);
    let promoted = g.tag_points(&mut e, &ramp_tags, &where_).unwrap();
    let upper = surface(&d, key.parent().unwrap().parent().unwrap(), |x, _| {
        if x == 0. { -8. } else { 0. }
    });
    let upper_tags = g.classify(&mut e, &upper, &[], None).unwrap();
    let coarse = g
        .tag_points(
            &mut e,
            &upper_tags,
            &upload(&d, "coarse", &[[136f32, 136.]]),
        )
        .unwrap();
    q.submit([e.finish()]);
    let cliff = read(&d, &q, &promoted);
    assert_eq!(cliff[0].local(), T::STEEP_CLIFF | T::HILLSIDE);
    assert_eq!(cliff[0].inherited(), T::CLIFF);
    assert_eq!(cliff[1].local(), T::PENDING | T::HILLSIDE);
    assert_eq!(read(&d, &q, &coarse)[0].local(), T::VALLEY);
    for (name, result, expected) in outputs {
        let values = read(&d, &q, &result);
        assert_eq!(values[0], T(expected), "{name}");
        for v in &values[1..] {
            assert_eq!(v.local(), T::PENDING);
        }
    }
    assert_eq!(read(&d, &q, &missing)[1].local(), T::PENDING);
    assert_eq!(read(&d, &q, &complete)[1], T(0));
    let values = read(&d, &q, &inherited);
    assert_eq!(values[0].local() & T::RIDGE, T::RIDGE);
    assert_eq!(values[0].inherited(), T::VALLEY);
    assert_eq!(values[1].inherited(), T::VALLEY);
    assert_eq!(values[2].inherited(), T::PENDING);
}
