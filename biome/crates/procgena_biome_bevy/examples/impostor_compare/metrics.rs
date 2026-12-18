//! Measures how different two pictures of the same object look: one drawn
//! from its mesh, the other from its impostor.

/// The alpha, out of 255, at or above which a pixel counts as inside the
/// object when [`compare`] traces outlines. Every other measure uses alpha
/// as fractional coverage instead.
pub const OUTLINE_ALPHA: u8 = 128;

/// A picture of one object on a clear background, in linear light.
///
/// `rgba` holds `width * height` pixels, row by row, four values each.
///
/// Alpha is how much of the pixel the object covers, from 0 (not at all) to
/// 1 (fully). It is read rounded to steps of 1/255, as an 8-bit picture would hold
/// it, so coverage, overlap and outlines measure the same as they would on
/// an 8-bit picture.
///
/// The colour values are linear light premultiplied by alpha: the object's
/// colour times its coverage. That is what a floating-point render target
/// cleared to transparent black holds after an antialiased draw. They have
/// no upper limit: a brightly lit surface can be well above 1. A picture
/// with straight (unmultiplied) colours must be converted before comparing,
/// or partly covered pixels will read too bright.
#[derive(Clone, Copy, Debug)]
pub struct Picture<'a> {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// The pixels, `width * height * 4` values.
    pub rgba: &'a [f32],
}

/// How a candidate picture differs from a reference picture of the same
/// object. Each field is a ratio or a size, so pictures of different sizes
/// can be compared side by side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Difference {
    /// How well the silhouettes match: the area both cover divided by the
    /// area either covers, from 0 (no shared pixels) to 1 (the same).
    pub overlap: f32,
    /// The candidate's covered area divided by the reference's. Below 1 the
    /// candidate looks thinner, above 1 fuller.
    pub area: f32,
    /// How far apart the outlines are, in pixels: the larger of the 95th
    /// percentile distance from each outline pixel of one picture to the
    /// nearest outline pixel of the other, taken both ways. Outlines are
    /// traced at [`OUTLINE_ALPHA`].
    ///
    /// `None` when either picture has no pixel at or above that alpha.
    pub edge_95: Option<f32>,
    /// The reference's mean linear luminance over its covered area: how
    /// bright it looks, in the picture's own linear units.
    pub reference_brightness: f32,
    /// The same for the candidate.
    pub candidate_brightness: f32,
    /// `candidate_brightness` divided by `reference_brightness`. Below 1 the
    /// candidate looks darker, above 1 brighter.
    ///
    /// `None` when the reference is black.
    pub brightness: Option<f32>,
    /// How different the colours are where both pictures cover the same
    /// pixels: the mean difference between the two linear colours, averaged
    /// over the three channels, as a share of `reference_brightness`. 0
    /// means the same colours; 0.1 means they differ on average by a tenth
    /// of the reference's brightness. It has no upper limit, and stays the
    /// same when every light changes by the same factor.
    ///
    /// `None` when the pictures share no covered pixel, or the reference is
    /// black.
    pub colour: Option<f32>,
}

/// Measures how far `candidate` (the impostor) differs from `reference`
/// (the mesh). See [`Picture`] for the pixel format both must use.
///
/// Returns `None` when either picture covers no pixel at all, since no
/// measure means anything then.
///
/// # Panics
///
/// Panics if the two pictures differ in size, or if either `rgba` is not
/// `width * height * 4` bytes long.
pub fn compare(reference: &Picture, candidate: &Picture) -> Option<Difference> {
    assert_eq!(
        (reference.width, reference.height),
        (candidate.width, candidate.height),
        "the pictures must be the same size"
    );
    reference.check_length();
    candidate.check_length();

    let sums = Sums::add_up(reference, candidate);
    if sums.reference_cover == 0.0 || sums.candidate_cover == 0.0 {
        return None;
    }

    // Luminance per unit of covered area, for each picture.
    let reference_luminance = sums.reference_luminance / sums.reference_cover;
    let candidate_luminance = sums.candidate_luminance / sums.candidate_cover;

    let lit = reference_luminance > 0.0;
    Some(Difference {
        overlap: (sums.shared_cover / sums.either_cover) as f32,
        area: (sums.candidate_cover / sums.reference_cover) as f32,
        edge_95: edge_95(reference, candidate),
        reference_brightness: reference_luminance as f32,
        candidate_brightness: candidate_luminance as f32,
        brightness: lit.then(|| (candidate_luminance / reference_luminance) as f32),
        colour: (lit && sums.shared_cover > 0.0)
            .then(|| (sums.colour_difference / sums.shared_cover / reference_luminance) as f32),
    })
}

impl Picture<'_> {
    /// The number of pixels.
    fn pixels(&self) -> usize {
        self.width as usize * self.height as usize
    }

    /// Panics unless `rgba` holds exactly four values per pixel.
    fn check_length(&self) {
        assert_eq!(
            self.rgba.len(),
            self.pixels() * 4,
            "a {} x {} picture needs {} values of RGBA",
            self.width,
            self.height,
            self.pixels() * 4
        );
    }

    /// The alpha of pixel `i`, out of 255.
    fn alpha_255(&self, i: usize) -> u8 {
        alpha_255(self.rgba[i * 4 + 3])
    }
}

/// An alpha from 0 to 1 as a value out of 255, as an 8-bit picture stores it.
pub fn alpha_255(alpha: f32) -> u8 {
    (alpha.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Coverage-weighted totals over every pixel of a pair of pictures.
///
/// Accumulated in `f64`: millions of small `f32` additions drift.
#[derive(Default)]
struct Sums {
    /// Total alpha of the reference, in whole pixels.
    reference_cover: f64,
    /// Total alpha of the candidate, in whole pixels.
    candidate_cover: f64,
    /// Total of the smaller alpha at each pixel.
    shared_cover: f64,
    /// Total of the larger alpha at each pixel.
    either_cover: f64,
    /// Total premultiplied linear luminance of the reference.
    reference_luminance: f64,
    /// Total premultiplied linear luminance of the candidate.
    candidate_luminance: f64,
    /// Total colour difference, each pixel's weighted by `shared_cover`'s
    /// share of it.
    colour_difference: f64,
}

impl Sums {
    /// Adds up both pictures in one pass. They must be the same size.
    fn add_up(reference: &Picture, candidate: &Picture) -> Self {
        let mut sums = Self::default();
        let pairs = reference
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(candidate.rgba.as_chunks::<4>().0);
        for (r, c) in pairs {
            // Coverage, out of 255, as an 8-bit picture holds it.
            let r_alpha = f64::from(alpha_255(r[3])) / 255.0;
            let c_alpha = f64::from(alpha_255(c[3])) / 255.0;
            let shared = r_alpha.min(c_alpha);
            sums.reference_cover += r_alpha;
            sums.candidate_cover += c_alpha;
            sums.shared_cover += shared;
            sums.either_cover += r_alpha.max(c_alpha);

            // Brightness: premultiplied colour already carries the coverage
            // weight.
            let r_linear = [r[0], r[1], r[2]].map(f64::from);
            let c_linear = [c[0], c[1], c[2]].map(f64::from);
            sums.reference_luminance += luminance(r_linear);
            sums.candidate_luminance += luminance(c_linear);

            // Colour: compare straight colours where both cover the pixel,
            // dividing by the exact alpha the colour was multiplied by.
            if shared > 0.0 {
                let mut difference = 0.0;
                for (rv, cv) in r_linear.iter().zip(c_linear) {
                    let r_straight = rv / f64::from(r[3]);
                    let c_straight = cv / f64::from(c[3]);
                    difference += (r_straight - c_straight).abs();
                }
                sums.colour_difference += shared * difference / 3.0;
            }
        }
        sums
    }
}

/// Rec. 709 relative luminance of a linear RGB colour.
fn luminance([r, g, b]: [f64; 3]) -> f64 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// The `edge_95` measure of [`Difference`]; both pictures must be the same
/// size.
fn edge_95(reference: &Picture, candidate: &Picture) -> Option<f32> {
    let reference_outline = outline(reference);
    let candidate_outline = outline(candidate);
    if !reference_outline.contains(&true) || !candidate_outline.contains(&true) {
        return None;
    }

    // Distance to the nearest outline pixel of each picture, everywhere.
    let (width, height) = (reference.width as usize, reference.height as usize);
    let to_reference = squared_distance_transform(&reference_outline, width, height);
    let to_candidate = squared_distance_transform(&candidate_outline, width, height);

    // The 95th percentile of each one-way distance; keep the worse.
    let one_way = |from: &[bool], to: &[f32]| {
        let distances = from
            .iter()
            .zip(to)
            .filter_map(|(&on, &d)| on.then_some(d))
            .collect();
        percentile_95(distances).sqrt()
    };
    let forward = one_way(&reference_outline, &to_candidate);
    let backward = one_way(&candidate_outline, &to_reference);
    Some(forward.max(backward))
}

/// Marks the pixels on the edge of the object: those at or above
/// [`OUTLINE_ALPHA`] with a 4-neighbour below it or off the picture.
fn outline(picture: &Picture) -> Vec<bool> {
    let (width, height) = (picture.width as usize, picture.height as usize);
    let inside = |x: usize, y: usize| picture.alpha_255(y * width + x) >= OUTLINE_ALPHA;

    let mut marks = vec![false; width * height];
    for y in 0..height {
        for x in 0..width {
            if !inside(x, y) {
                continue;
            }
            let on_border = x == 0 || y == 0 || x + 1 == width || y + 1 == height;
            marks[y * width + x] = on_border
                || !inside(x - 1, y)
                || !inside(x + 1, y)
                || !inside(x, y - 1)
                || !inside(x, y + 1);
        }
    }
    marks
}

/// For each pixel, the squared Euclidean distance in pixels to the nearest
/// marked pixel, which must exist. `marks` is `width * height`, row by row.
///
/// Exact, in time linear in the pixel count (Felzenszwalb and Huttenlocher,
/// "Distance Transforms of Sampled Functions", 2012).
fn squared_distance_transform(marks: &[bool], width: usize, height: usize) -> Vec<f32> {
    let mut grid: Vec<f32> = marks
        .iter()
        .map(|&on| if on { 0.0 } else { f32::INFINITY })
        .collect();
    let mut scratch = Parabolas::new(width.max(height));

    // Down each column.
    let mut column = vec![0.0; height];
    for x in 0..width {
        for (y, value) in column.iter_mut().enumerate() {
            *value = grid[y * width + x];
        }
        scratch.lower_envelope(&mut column);
        for (y, value) in column.iter().enumerate() {
            grid[y * width + x] = *value;
        }
    }

    // Along each row, over the column distances.
    for row in grid.chunks_exact_mut(width) {
        scratch.lower_envelope(row);
    }
    grid
}

/// Working space for one line of [`squared_distance_transform`].
struct Parabolas {
    /// Where each parabola of the envelope has its vertex.
    vertex: Vec<usize>,
    /// Where each parabola starts to be the lowest.
    start: Vec<f64>,
    /// How high each parabola's vertex sits.
    height: Vec<f32>,
}

impl Parabolas {
    /// Space for lines up to `length` long.
    fn new(length: usize) -> Self {
        Self {
            vertex: vec![0; length],
            start: vec![0.0; length + 1],
            height: vec![0.0; length],
        }
    }

    /// Replaces each `line[q]` by the smallest `line[p] + (q - p)²` over all
    /// `p`. Infinite entries stay infinite only if every entry is.
    fn lower_envelope(&mut self, line: &mut [f32]) {
        // Build the envelope from the finite entries alone.
        let mut count = 0;
        for q in 0..line.len() {
            let height = f64::from(line[q]);
            if height.is_infinite() {
                continue;
            }
            let qf = q as f64;
            let mut start = f64::NEG_INFINITY;
            while count > 0 {
                let p = self.vertex[count - 1];
                let pf = p as f64;
                start = ((height + qf * qf) - (f64::from(line[p]) + pf * pf)) / (2.0 * (qf - pf));
                if start > self.start[count - 1] {
                    break;
                }
                count -= 1;
                start = f64::NEG_INFINITY;
            }
            self.vertex[count] = q;
            self.start[count] = start;
            count += 1;
        }
        if count == 0 {
            return;
        }

        // Read the lowest parabola at each position. The heights must be
        // saved first: the line is overwritten as it is read.
        for k in 0..count {
            self.height[k] = line[self.vertex[k]];
        }
        let mut k = 0;
        for (q, value) in line.iter_mut().enumerate() {
            let qf = q as f64;
            while k + 1 < count && self.start[k + 1] < qf {
                k += 1;
            }
            let offset = qf - self.vertex[k] as f64;
            *value = (offset * offset) as f32 + self.height[k];
        }
    }
}

/// The 95th percentile of `values` by nearest rank; `values` must not be
/// empty.
fn percentile_95(mut values: Vec<f32>) -> f32 {
    let rank = (values.len() as f64 * 0.95).ceil() as usize;
    *values
        .select_nth_unstable_by(rank.max(1) - 1, f32::total_cmp)
        .1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws a `size` square picture of one flat linear `colour`, covering
    /// each pixel by the fraction `coverage` gives for it.
    fn draw(size: u32, colour: [f64; 3], coverage: impl Fn(u32, u32) -> f64) -> Vec<f32> {
        let mut rgba = Vec::with_capacity((size * size * 4) as usize);
        for y in 0..size {
            for x in 0..size {
                let a = coverage(x, y);
                rgba.extend(colour.map(|c| (c * a) as f32));
                rgba.push(a as f32);
            }
        }
        rgba
    }

    /// The fraction of pixel `(x, y)` inside a disc, sampled 8 x 8 times.
    fn disc(cx: f64, cy: f64, radius: f64) -> impl Fn(u32, u32) -> f64 {
        move |x, y| {
            let mut inside = 0;
            for i in 0..8 {
                for j in 0..8 {
                    let sx = f64::from(x) + (f64::from(i) + 0.5) / 8.0 - cx;
                    let sy = f64::from(y) + (f64::from(j) + 0.5) / 8.0 - cy;
                    if sx * sx + sy * sy <= radius * radius {
                        inside += 1;
                    }
                }
            }
            f64::from(inside) / 64.0
        }
    }

    fn picture(size: u32, rgba: &[f32]) -> Picture<'_> {
        Picture {
            width: size,
            height: size,
            rgba,
        }
    }

    fn assert_near(what: &str, actual: f32, expected: f64, tolerance: f64) {
        assert!(
            (f64::from(actual) - expected).abs() <= tolerance,
            "{what}: {actual}, expected {expected} ± {tolerance}"
        );
    }

    const GREEN: [f64; 3] = [0.2, 0.5, 0.1];

    #[test]
    fn identical_pictures_match_exactly() {
        let rgba = draw(64, GREEN, disc(32.0, 32.0, 20.0));
        let d = compare(&picture(64, &rgba), &picture(64, &rgba)).unwrap();
        assert_eq!(d.reference_brightness, d.candidate_brightness);
        assert_eq!(
            d,
            Difference {
                overlap: 1.0,
                area: 1.0,
                edge_95: Some(0.0),
                reference_brightness: d.reference_brightness,
                candidate_brightness: d.reference_brightness,
                brightness: Some(1.0),
                colour: Some(0.0),
            }
        );
    }

    #[test]
    fn a_surface_brighter_than_one_keeps_its_value() {
        let reference = draw(32, [2.5; 3], |_, _| 1.0);
        let candidate = draw(32, [1.25; 3], |_, _| 1.0);
        let d = compare(&picture(32, &reference), &picture(32, &candidate)).unwrap();

        assert_near("reference brightness", d.reference_brightness, 2.5, 1e-5);
        assert_near("candidate brightness", d.candidate_brightness, 1.25, 1e-5);
        assert_near("brightness", d.brightness.unwrap(), 0.5, 1e-6);
        // Channels differ by 1.25, half the reference's brightness.
        assert_near("colour", d.colour.unwrap(), 0.5, 1e-6);
    }

    #[test]
    fn scaling_every_light_leaves_each_ratio_unchanged() {
        let crown = disc(32.0, 32.0, 20.0);
        let reference = |k: f64| draw(64, [0.6, 0.5, 0.4].map(|c| c * k), &crown);
        let candidate = |k: f64| draw(64, [0.9, 0.4, 0.3].map(|c| c * k), disc(33.0, 32.0, 19.0));
        let (r1, c1) = (reference(1.0), candidate(1.0));
        let (r3, c3) = (reference(3.0), candidate(3.0));
        let once = compare(&picture(64, &r1), &picture(64, &c1)).unwrap();
        let thrice = compare(&picture(64, &r3), &picture(64, &c3)).unwrap();

        let ratio = |a: Option<f32>, b: Option<f32>| (a.unwrap() / b.unwrap() - 1.0).abs();
        assert!(ratio(thrice.brightness, once.brightness) < 1e-5);
        assert!(ratio(thrice.colour, once.colour) < 1e-5);
        assert!(once.colour.unwrap() > 0.01, "the colours must differ");
        assert_eq!(
            (thrice.overlap, thrice.area, thrice.edge_95),
            (once.overlap, once.area, once.edge_95)
        );
        assert_near(
            "reference brightness",
            thrice.reference_brightness / once.reference_brightness,
            3.0,
            1e-5,
        );
    }

    #[test]
    fn shifted_disc_overlaps_by_the_lens_and_edges_move_by_the_shift() {
        let (radius, shift) = (30.0, 5.0);
        let reference = draw(128, GREEN, disc(64.0, 64.0, radius));
        let candidate = draw(128, GREEN, disc(64.0 + shift, 64.0, radius));
        let d = compare(&picture(128, &reference), &picture(128, &candidate)).unwrap();

        // Two equal circles `shift` apart share a lens.
        let lens = 2.0 * radius * radius * (shift / (2.0 * radius)).acos()
            - shift / 2.0 * (4.0 * radius * radius - shift * shift).sqrt();
        let union = 2.0 * std::f64::consts::PI * radius * radius - lens;
        assert_near("overlap", d.overlap, lens / union, 0.005);
        assert_near("area", d.area, 1.0, 0.005);
        assert_near("edge_95", d.edge_95.unwrap(), shift, 1.0);
        assert_near("brightness", d.brightness.unwrap(), 1.0, 0.005);
        assert_near("colour", d.colour.unwrap(), 0.0, 0.01);
    }

    #[test]
    fn grown_disc_has_more_area_and_edges_move_by_the_growth() {
        let (radius, growth) = (20.0, 4.0);
        let reference = draw(64, GREEN, disc(32.0, 32.0, radius));
        let candidate = draw(64, GREEN, disc(32.0, 32.0, radius + growth));
        let d = compare(&picture(64, &reference), &picture(64, &candidate)).unwrap();

        let ratio = ((radius + growth) / radius).powi(2);
        assert_near("overlap", d.overlap, 1.0 / ratio, 0.005);
        assert_near("area", d.area, ratio, 0.01);
        assert_near("edge_95", d.edge_95.unwrap(), growth, 1.0);
        assert_near("brightness", d.brightness.unwrap(), 1.0, 0.005);
    }

    #[test]
    fn half_brightness_shows_in_brightness_and_colour_only() {
        let colour = [0.6, 0.5, 0.4];
        let reference = draw(64, colour, disc(32.0, 32.0, 20.0));
        let candidate = draw(64, colour.map(|c| c / 2.0), disc(32.0, 32.0, 20.0));
        let d = compare(&picture(64, &reference), &picture(64, &candidate)).unwrap();

        assert_eq!(d.overlap, 1.0);
        assert_eq!(d.area, 1.0);
        assert_eq!(d.edge_95, Some(0.0));
        assert_near("brightness", d.brightness.unwrap(), 0.5, 0.01);
        // Each channel differs by half its value: a mean of 0.3, 0.25 and
        // 0.2, which is 0.25, as a share of the reference's luminance.
        let luminance = 0.2126 * 0.6 + 0.7152 * 0.5 + 0.0722 * 0.4;
        assert_near("colour", d.colour.unwrap(), 0.25 / luminance, 0.005);
    }

    #[test]
    fn half_coverage_everywhere_halves_overlap_and_area_but_not_colour() {
        let reference = draw(32, GREEN, |_, _| 1.0);
        let candidate = draw(32, GREEN, |_, _| 0.5);
        let d = compare(&picture(32, &reference), &picture(32, &candidate)).unwrap();

        // 0.5 rounds to alpha 128, which is still inside the outline.
        let half = 128.0 / 255.0;
        assert_near("overlap", d.overlap, half, 1e-6);
        assert_near("area", d.area, half, 1e-6);
        assert_eq!(d.edge_95, Some(0.0));
        assert_near("brightness", d.brightness.unwrap(), 1.0, 0.01);
        assert_near("colour", d.colour.unwrap(), 0.0, 0.01);
    }

    #[test]
    fn coverage_below_the_outline_alpha_has_no_edge_measure() {
        let reference = draw(32, GREEN, |_, _| 1.0);
        let candidate = draw(32, GREEN, |_, _| 0.25);
        let d = compare(&picture(32, &reference), &picture(32, &candidate)).unwrap();

        assert_eq!(d.edge_95, None);
        assert_near("area", d.area, 64.0 / 255.0, 1e-6);
    }

    #[test]
    fn an_empty_picture_gives_no_measure() {
        let full = draw(16, GREEN, |_, _| 1.0);
        let empty = vec![0.0; 16 * 16 * 4];
        assert_eq!(compare(&picture(16, &empty), &picture(16, &full)), None);
        assert_eq!(compare(&picture(16, &full), &picture(16, &empty)), None);
        assert_eq!(compare(&picture(16, &empty), &picture(16, &empty)), None);
    }

    #[test]
    fn disjoint_pictures_have_no_overlap_or_colour() {
        let reference = draw(64, GREEN, disc(16.0, 16.0, 10.0));
        let candidate = draw(64, GREEN, disc(48.0, 48.0, 10.0));
        let d = compare(&picture(64, &reference), &picture(64, &candidate)).unwrap();

        assert_eq!(d.overlap, 0.0);
        assert_eq!(d.colour, None);
        assert_near("area", d.area, 1.0, 1e-6);
        // The closest points of the two circles are 32√2 - 20 apart, and
        // most of each outline is much farther.
        assert!(d.edge_95.unwrap() > 32.0 * 2f32.sqrt() - 20.0);
    }

    #[test]
    fn a_black_reference_has_no_brightness_ratio() {
        let reference = draw(16, [0.0; 3], |_, _| 1.0);
        let candidate = draw(16, GREEN, |_, _| 1.0);
        let d = compare(&picture(16, &reference), &picture(16, &candidate)).unwrap();
        assert_eq!(d.brightness, None);
    }

    /// A leafy crown: a disc cut into 2-pixel stripes. Shifting the stripes
    /// by one pixel keeps the area but halves what each stripe shares, which
    /// only `overlap` notices.
    #[test]
    fn thin_leaves_out_of_place_lower_overlap_but_keep_area() {
        let crown = disc(64.0, 64.0, 40.0);
        let leaves = |phase: u32| {
            let crown = &crown;
            move |x: u32, y: u32| {
                if (x + phase) % 4 < 2 {
                    crown(x, y)
                } else {
                    0.0
                }
            }
        };
        let reference = draw(128, GREEN, leaves(0));
        let candidate = draw(128, GREEN, leaves(1));
        let d = compare(&picture(128, &reference), &picture(128, &candidate)).unwrap();

        // Per 4 columns: 1 shared, 3 covered by either.
        assert_near("overlap", d.overlap, 1.0 / 3.0, 0.02);
        assert_near("area", d.area, 1.0, 0.02);
        // Every outline pixel is within a pixel of the other picture's.
        assert!(d.edge_95.unwrap() <= 1.0);
    }

    #[test]
    #[should_panic(expected = "same size")]
    fn pictures_of_different_sizes_panic() {
        let small = draw(8, GREEN, |_, _| 1.0);
        let large = draw(16, GREEN, |_, _| 1.0);
        compare(&picture(8, &small), &picture(16, &large));
    }

    #[test]
    #[should_panic(expected = "values of RGBA")]
    fn a_short_pixel_buffer_panics() {
        let rgba = vec![1.0; 10];
        compare(&picture(8, &rgba), &picture(8, &rgba));
    }

    #[test]
    fn distance_transform_matches_brute_force() {
        let (width, height) = (23, 17);
        // A scatter of marks from a small linear congruential generator.
        let mut state = 12_345_u32;
        let marks: Vec<bool> = (0..width * height)
            .map(|_| {
                state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (state >> 16) % 13 == 0
            })
            .collect();
        assert!(marks.contains(&true));

        let fast = squared_distance_transform(&marks, width, height);
        for y in 0..height {
            for x in 0..width {
                let slow = (0..width * height)
                    .filter(|&i| marks[i])
                    .map(|i| {
                        let (mx, my) = ((i % width) as f32, (i / width) as f32);
                        (mx - x as f32).powi(2) + (my - y as f32).powi(2)
                    })
                    .fold(f32::INFINITY, f32::min);
                assert_eq!(fast[y * width + x], slow, "at ({x}, {y})");
            }
        }
    }
}
