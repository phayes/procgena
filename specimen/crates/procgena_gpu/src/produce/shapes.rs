//! The outline and proportions of every kind of fruit and vegetable, in centimetres.
//! After ProcThreeTree 2.31.0, `nature/produce-shape.js`; see `fruit/LICENSE-TreeGen`.

use procgena_fruit::ProduceForm as Form;

/// What a piece looks like before its seed and settings change it.
pub(super) struct Shape {
    /// The outline.
    pub line: Line,
    /// Rows from foot to stalk and columns around, at full detail.
    pub grid: [u32; 2],
    /// The grid that the least detail of lower levels is a share of, if not `grid`.
    pub floor: Option<[u32; 2]>,
    /// How uneven the surface is.
    pub wobble: f64,
    /// Ribs around the piece: how many, how deep their grooves are, and how round their backs.
    pub lobes: Option<[f64; 3]>,
    /// How far an upright piece leans, in radians.
    pub tip: f64,
    /// Curvature towards X, per centimetre.
    pub bend: f64,
    /// Curvature towards Z, per centimetre, of a piece that bends most.
    pub side: f64,
    /// How it rests.
    pub lie: Lie,
    /// Thickness along Z as a share of that along X.
    pub flat: f64,
    /// How much one side swells.
    pub belly: f64,
    /// Shallow edges around the piece: how many and how deep.
    pub flute: Option<[f64; 2]>,
    /// How little the weight flattens the underside.
    pub firm: f64,
    /// Whether it stands as it grew, with no search for its balance.
    pub upright: bool,
    /// Whether the grooves between the ribs sink into the end at the stalk.
    pub crest: bool,
    /// Whether a cut across leaves the end at the stalk.
    pub keeps_top: bool,
    /// The height below which the thin end of a root begins.
    pub tail: Option<f64>,
    /// How many eyes or knobs cover the skin.
    pub eyes: u32,
}

/// How a piece rests.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Lie {
    /// On its foot.
    Foot,
    /// On its side.
    Side,
    /// On its side, with its bend level.
    Level,
}

/// An outline from the foot to the stalk.
pub(super) enum Line {
    /// Points of a radius and a height.
    Points(&'static [[f64; 2]]),
    /// A round one.
    Ball(Ball),
}

/// A round outline.
pub(super) struct Ball {
    /// Largest radius.
    pub radius: f64,
    /// Height without the dimples.
    pub height: f64,
    /// Depth and width of the dimple at the stalk.
    pub top: [f64; 2],
    /// Depth and width of the dimple at the foot.
    pub foot: [f64; 2],
    /// 1 for an ellipse, less for squarer flanks.
    pub full: f64,
    /// Moves the weight down (above 0) or up.
    pub low: f64,
}

const ROUND: Ball = Ball {
    radius: 1.0,
    height: 1.0,
    top: [0.0, 1.0],
    foot: [0.0, 1.0],
    full: 1.0,
    low: 0.0,
};

const PLAIN: Shape = Shape {
    line: Line::Points(&[]),
    grid: [0; 2],
    floor: None,
    wobble: 0.0,
    lobes: None,
    tip: 0.0,
    bend: 0.0,
    side: 0.0,
    lie: Lie::Foot,
    flat: 1.0,
    belly: 0.0,
    flute: None,
    firm: 1.0,
    upright: false,
    crest: false,
    keeps_top: false,
    tail: None,
    eyes: 0,
};

impl Line {
    /// The outline's points: a radius and a height each.
    pub fn points(&self) -> Vec<[f64; 2]> {
        let ball = match self {
            Self::Points(points) => return points.to_vec(),
            Self::Ball(ball) => ball,
        };
        (0..33)
            .map(|i| {
                let angle = std::f64::consts::PI * (f64::from(i) / 32.0 - 0.5);
                let z = angle.sin();
                let x = ball.radius * angle.cos().max(0.0).powf(ball.full) * (1.0 - ball.low * z);
                let [depth, width] = if z > 0.0 { ball.top } else { ball.foot };
                let pit = depth * (-(x / width).powi(2)).exp();
                let inward = if z > 0.0 { 1.0 } else { -1.0 };
                [x, ball.height / 2.0 * (1.0 + z) - inward * pit]
            })
            .collect()
    }
}

/// The proportions of `form`.
pub(super) fn shape(form: Form) -> Shape {
    match form {
        Form::Apple => Shape {
            line: Line::Ball(Ball {
                radius: 4.05,
                height: 7.4,
                top: [1.75, 1.25],
                foot: [1.15, 1.1],
                full: 0.86,
                low: -0.1,
            }),
            grid: [52, 64],
            floor: Some([44, 48]),
            wobble: 0.05,
            lobes: Some([5.0, 0.035, 1.0]),
            tip: 0.25,
            ..PLAIN
        },
        Form::Pear => Shape {
            line: Line::Points(&[
                [0.0, 0.75],
                [0.7, 0.45],
                [1.7, 0.04],
                [2.8, 0.7],
                [3.6, 2.4],
                [3.62, 4.1],
                [2.95, 6.0],
                [2.05, 7.6],
                [1.55, 8.9],
                [1.1, 9.75],
                [0.5, 10.0],
                [0.0, 9.9],
            ]),
            grid: [48, 44],
            wobble: 0.06,
            lobes: Some([5.0, 0.018, 1.0]),
            bend: 0.013,
            ..PLAIN
        },
        Form::Peach => Shape {
            line: Line::Ball(Ball {
                radius: 3.55,
                height: 6.7,
                top: [1.1, 0.72],
                foot: [0.2, 0.5],
                full: 0.97,
                ..ROUND
            }),
            grid: [50, 64],
            floor: Some([44, 48]),
            wobble: 0.04,
            tip: 0.5,
            ..PLAIN
        },
        Form::Orange => Shape {
            line: Line::Ball(Ball {
                radius: 3.8,
                height: 7.3,
                top: [0.16, 0.55],
                foot: [0.22, 0.5],
                full: 0.98,
                ..ROUND
            }),
            grid: [52, 68],
            floor: Some([36, 44]),
            wobble: 0.035,
            tip: 0.75,
            ..PLAIN
        },
        Form::Lemon => Shape {
            line: Line::Points(&[
                [0.0, 0.0],
                [0.32, 0.05],
                [0.62, 0.34],
                [0.86, 0.78],
                [1.65, 1.35],
                [2.6, 2.45],
                [3.02, 4.0],
                [2.86, 5.6],
                [2.1, 6.95],
                [1.15, 7.75],
                [0.75, 8.1],
                [0.5, 8.32],
                [0.0, 8.25],
            ]),
            grid: [56, 60],
            floor: Some([44, 40]),
            wobble: 0.05,
            lie: Lie::Side,
            ..PLAIN
        },
        Form::Lime => Shape {
            line: Line::Points(&[
                [0.0, 0.0],
                [0.24, 0.04],
                [0.46, 0.26],
                [0.95, 0.62],
                [1.8, 1.4],
                [2.36, 2.8],
                [2.36, 3.9],
                [1.85, 5.15],
                [1.05, 5.85],
                [0.45, 6.02],
                [0.0, 5.95],
            ]),
            grid: [50, 58],
            floor: Some([38, 40]),
            wobble: 0.045,
            lie: Lie::Side,
            ..PLAIN
        },
        Form::BananaHand => Shape {
            line: Line::Points(&[
                [0.0, 0.0],
                [0.42, 0.02],
                [0.55, 0.25],
                [0.62, 0.6],
                [1.05, 1.3],
                [1.5, 2.8],
                [1.72, 5.5],
                [1.76, 8.5],
                [1.66, 11.5],
                [1.35, 13.8],
                [0.85, 15.3],
                [0.62, 16.5],
                [0.6, 18.0],
                [0.62, 19.4],
                [0.0, 19.5],
            ]),
            grid: [30, 20],
            wobble: 0.03,
            flute: Some([5.0, 0.1]),
            firm: 1.6,
            ..PLAIN
        },
        Form::Pineapple => Shape {
            line: Line::Points(&[
                [0.0, 0.3],
                [2.6, 0.05],
                [4.7, 0.6],
                [6.05, 3.0],
                [6.5, 7.0],
                [6.4, 11.0],
                [5.7, 15.0],
                [4.2, 17.7],
                [2.2, 18.5],
                [0.0, 18.6],
            ]),
            grid: [54, 64],
            wobble: 0.025,
            upright: true,
            eyes: 128,
            ..PLAIN
        },
        Form::Mango => Shape {
            line: Line::Points(&[
                [0.0, 0.0],
                [1.1, 0.16],
                [2.4, 1.0],
                [3.55, 2.9],
                [4.05, 5.4],
                [3.85, 7.9],
                [2.95, 10.0],
                [1.7, 11.05],
                [0.75, 11.25],
                [0.3, 11.1],
                [0.0, 11.0],
            ]),
            grid: [46, 44],
            wobble: 0.045,
            lie: Lie::Side,
            flat: 0.86,
            belly: 0.22,
            ..PLAIN
        },
        Form::Avocado => Shape {
            line: Line::Points(&[
                [0.0, 0.0],
                [1.1, 0.12],
                [2.35, 0.95],
                [3.2, 2.7],
                [3.28, 4.5],
                [2.75, 6.5],
                [2.05, 8.2],
                [1.45, 9.5],
                [0.8, 10.1],
                [0.3, 10.15],
                [0.0, 10.05],
            ]),
            grid: [46, 44],
            wobble: 0.05,
            lie: Lie::Side,
            belly: 0.06,
            ..PLAIN
        },
        Form::Coconut => Shape {
            line: Line::Points(&[
                [0.0, 0.0],
                [1.4, 0.18],
                [3.4, 1.35],
                [4.85, 3.6],
                [5.3, 6.0],
                [4.9, 8.5],
                [3.6, 10.6],
                [1.9, 11.7],
                [0.7, 12.05],
                [0.0, 12.05],
            ]),
            grid: [48, 60],
            floor: Some([42, 48]),
            wobble: 0.05,
            lobes: Some([3.0, 0.035, 0.8]),
            lie: Lie::Side,
            ..PLAIN
        },
        Form::Pomegranate => Shape {
            line: Line::Ball(Ball {
                radius: 4.3,
                height: 8.0,
                top: [0.1, 0.8],
                foot: [0.3, 0.8],
                full: 0.86,
                ..ROUND
            }),
            grid: [42, 48],
            wobble: 0.05,
            lobes: Some([6.0, 0.045, 0.9]),
            tip: 0.35,
            ..PLAIN
        },
        Form::Strawberry => Shape {
            line: Line::Points(&[
                [0.0, 0.0],
                [0.28, 0.06],
                [0.72, 0.5],
                [1.22, 1.35],
                [1.58, 2.35],
                [1.58, 3.05],
                [1.2, 3.55],
                [0.55, 3.68],
                [0.0, 3.55],
            ]),
            grid: [38, 40],
            wobble: 0.09,
            lie: Lie::Side,
            ..PLAIN
        },
        Form::Watermelon => Shape {
            line: Line::Ball(Ball {
                radius: 11.8,
                height: 33.0,
                top: [0.3, 1.4],
                foot: [0.35, 1.5],
                full: 0.82,
                ..ROUND
            }),
            grid: [46, 52],
            wobble: 0.03,
            lie: Lie::Side,
            firm: 0.7,
            ..PLAIN
        },
        Form::Pumpkin => Shape {
            line: Line::Ball(Ball {
                radius: 15.6,
                height: 20.5,
                top: [4.4, 4.2],
                foot: [2.2, 4.6],
                full: 0.68,
                ..ROUND
            }),
            grid: [46, 72],
            wobble: 0.035,
            lobes: Some([9.0, 0.115, 0.62]),
            firm: 0.7,
            ..PLAIN
        },
        Form::Butternut => Shape {
            line: Line::Points(&[
                [0.0, 0.55],
                [0.8, 0.32],
                [1.9, 0.02],
                [3.9, 0.75],
                [5.25, 2.9],
                [5.35, 5.2],
                [4.5, 7.9],
                [3.55, 10.4],
                [3.3, 13.5],
                [3.42, 17.0],
                [3.3, 19.6],
                [2.5, 21.2],
                [1.1, 21.5],
                [0.0, 21.2],
            ]),
            grid: [56, 46],
            wobble: 0.04,
            lie: Lie::Side,
            bend: 0.012,
            lobes: Some([10.0, 0.012, 1.0]),
            ..PLAIN
        },
        Form::Tomato => Shape {
            line: Line::Ball(Ball {
                radius: 3.75,
                height: 5.9,
                top: [0.95, 1.05],
                foot: [0.15, 0.7],
                full: 0.8,
                ..ROUND
            }),
            grid: [42, 60],
            wobble: 0.04,
            lobes: Some([5.0, 0.045, 0.75]),
            crest: true,
            ..PLAIN
        },
        Form::Aubergine => Shape {
            line: Line::Points(&[
                [0.0, 0.0],
                [1.5, 0.16],
                [2.95, 1.1],
                [3.85, 3.3],
                [3.95, 5.9],
                [3.45, 9.0],
                [2.75, 12.4],
                [2.2, 15.8],
                [1.85, 18.3],
                [1.3, 19.3],
                [0.0, 19.4],
            ]),
            grid: [54, 44],
            wobble: 0.03,
            lie: Lie::Side,
            bend: 0.016,
            keeps_top: true,
            ..PLAIN
        },
        Form::Pepper => Shape {
            line: Line::Points(&[
                [0.0, 1.15],
                [0.7, 1.0],
                [1.5, 0.35],
                [2.35, 0.02],
                [3.1, 0.6],
                [3.5, 2.5],
                [3.95, 5.2],
                [4.12, 7.3],
                [3.6, 8.9],
                [2.4, 9.3],
                [1.3, 8.55],
                [0.0, 8.1],
            ]),
            grid: [50, 64],
            wobble: 0.05,
            lobes: Some([4.0, 0.2, 0.55]),
            crest: true,
            upright: true,
            ..PLAIN
        },
        Form::Cucumber => Shape {
            line: Line::Points(&[
                [0.0, 0.0],
                [0.7, 0.08],
                [1.45, 0.7],
                [1.95, 2.2],
                [2.15, 5.5],
                [2.2, 11.0],
                [2.15, 16.5],
                [1.85, 20.6],
                [1.3, 22.6],
                [0.75, 23.4],
                [0.42, 23.7],
                [0.0, 23.72],
            ]),
            grid: [56, 36],
            wobble: 0.03,
            lie: Lie::Side,
            side: 0.014,
            flute: Some([3.0, 0.02]),
            ..PLAIN
        },
        Form::Courgette => Shape {
            line: Line::Points(&[
                [0.0, 0.1],
                [0.55, 0.0],
                [1.25, 0.2],
                [1.85, 1.3],
                [2.12, 3.5],
                [2.1, 9.0],
                [1.95, 14.0],
                [1.65, 17.3],
                [1.42, 18.6],
                [0.9, 18.9],
                [0.0, 18.95],
            ]),
            grid: [50, 40],
            wobble: 0.03,
            lie: Lie::Side,
            side: 0.01,
            flute: Some([5.0, 0.03]),
            ..PLAIN
        },
        Form::Maize => Shape {
            line: Line::Points(&[
                [0.0, 0.0],
                [0.45, 0.08],
                [1.05, 0.7],
                [1.65, 2.4],
                [2.1, 5.6],
                [2.35, 10.0],
                [2.45, 14.5],
                [2.25, 17.6],
                [1.5, 18.9],
                [0.0, 19.2],
            ]),
            grid: [56, 64],
            wobble: 0.02,
            lie: Lie::Side,
            ..PLAIN
        },
        Form::Potato => Shape {
            line: Line::Ball(Ball {
                radius: 3.35,
                height: 9.6,
                full: 0.76,
                ..ROUND
            }),
            grid: [44, 44],
            wobble: 0.17,
            lie: Lie::Side,
            flat: 0.86,
            ..PLAIN
        },
        Form::Carrot => Shape {
            line: Line::Points(&[
                [0.0, 0.0],
                [0.12, 0.4],
                [0.2, 1.6],
                [0.42, 3.6],
                [0.85, 6.4],
                [1.25, 10.0],
                [1.56, 14.0],
                [1.8, 16.6],
                [1.86, 17.7],
                [1.68, 18.5],
                [1.2, 18.95],
                [0.72, 18.9],
                [0.5, 18.62],
                [0.0, 18.5],
            ]),
            grid: [86, 36],
            floor: Some([70, 32]),
            wobble: 0.075,
            lie: Lie::Side,
            side: 0.008,
            tail: Some(3.8),
            keeps_top: true,
            ..PLAIN
        },
        Form::Beetroot => Shape {
            line: Line::Points(&[
                [0.0, -4.6],
                [0.09, -4.2],
                [0.16, -2.8],
                [0.32, -1.3],
                [0.85, -0.25],
                [2.3, 0.7],
                [3.6, 2.4],
                [3.85, 4.1],
                [3.25, 5.8],
                [2.0, 6.7],
                [1.1, 6.95],
                [0.0, 7.0],
            ]),
            grid: [56, 46],
            wobble: 0.06,
            lie: Lie::Side,
            tail: Some(-0.3),
            keeps_top: true,
            ..PLAIN
        },
        Form::Onion => Shape {
            line: Line::Points(&[
                [0.0, 0.35],
                [0.75, 0.12],
                [1.5, 0.18],
                [2.9, 1.15],
                [3.85, 3.1],
                [3.7, 5.0],
                [2.6, 6.5],
                [1.35, 7.35],
                [0.72, 8.1],
                [0.55, 9.0],
                [0.62, 9.9],
                [0.35, 10.15],
                [0.0, 9.9],
            ]),
            grid: [54, 46],
            wobble: 0.04,
            tip: 0.2,
            ..PLAIN
        },
        Form::Garlic => Shape {
            line: Line::Points(&[
                [0.0, 0.4],
                [0.8, 0.22],
                [1.55, 0.06],
                [2.55, 0.75],
                [2.95, 1.95],
                [2.6, 3.15],
                [1.6, 4.05],
                [0.85, 4.75],
                [0.58, 5.6],
                [0.52, 6.6],
                [0.5, 7.3],
                [0.0, 7.35],
            ]),
            grid: [52, 70],
            wobble: 0.03,
            lobes: Some([10.0, 0.15, 0.62]),
            ..PLAIN
        },
        Form::BananaFinger => Shape {
            line: Line::Points(&[
                [0.0, 0.0],
                [0.42, 0.02],
                [0.55, 0.25],
                [0.62, 0.6],
                [1.05, 1.3],
                [1.5, 2.8],
                [1.72, 5.5],
                [1.76, 8.5],
                [1.66, 11.5],
                [1.35, 13.8],
                [0.85, 15.3],
                [0.62, 16.5],
                [0.6, 18.0],
                [0.68, 19.2],
                [0.62, 19.45],
                [0.0, 19.5],
            ]),
            grid: [46, 30],
            wobble: 0.03,
            flute: Some([5.0, 0.1]),
            lie: Lie::Level,
            bend: 0.074,
            ..PLAIN
        },
        Form::Kiwi => Shape {
            line: Line::Points(&[
                [0.0, 0.12],
                [0.35, 0.0],
                [1.1, 0.22],
                [2.0, 1.15],
                [2.5, 2.7],
                [2.55, 3.6],
                [2.3, 5.0],
                [1.6, 6.2],
                [0.8, 6.75],
                [0.35, 6.7],
                [0.0, 6.6],
            ]),
            grid: [40, 44],
            wobble: 0.04,
            lie: Lie::Side,
            flat: 0.94,
            ..PLAIN
        },
        Form::DragonFruit => Shape {
            line: Line::Points(&[
                [0.0, 0.3],
                [0.8, 0.02],
                [2.0, 0.55],
                [3.5, 2.3],
                [4.3, 5.0],
                [4.3, 6.9],
                [3.7, 9.3],
                [2.3, 11.1],
                [1.1, 11.6],
                [0.0, 11.3],
            ]),
            grid: [46, 44],
            wobble: 0.06,
            lie: Lie::Side,
            ..PLAIN
        },
        Form::Lychee => Shape {
            line: Line::Ball(Ball {
                radius: 1.75,
                height: 3.7,
                top: [0.22, 0.4],
                full: 0.96,
                low: -0.05,
                ..ROUND
            }),
            grid: [52, 60],
            wobble: 0.04,
            lie: Lie::Side,
            eyes: 300,
            ..PLAIN
        },
        Form::Fig => Shape {
            line: Line::Points(&[
                [0.0, 0.1],
                [0.35, 0.0],
                [1.2, 0.22],
                [2.2, 1.15],
                [2.6, 2.45],
                [2.3, 3.7],
                [1.5, 4.8],
                [0.85, 5.6],
                [0.52, 6.3],
                [0.42, 6.7],
                [0.0, 6.75],
            ]),
            grid: [46, 48],
            wobble: 0.05,
            lobes: Some([11.0, 0.03, 0.8]),
            tip: 0.9,
            ..PLAIN
        },
        Form::Grapes => Shape {
            line: Line::Ball(Ball {
                radius: 0.94,
                height: 2.15,
                full: 0.94,
                ..ROUND
            }),
            grid: [10, 13],
            wobble: 0.03,
            lie: Lie::Side,
            ..PLAIN
        },
        Form::Chilli => Shape {
            line: Line::Points(&[
                [0.0, 0.0],
                [0.1, 0.12],
                [0.2, 0.6],
                [0.42, 1.8],
                [0.66, 3.6],
                [0.84, 5.8],
                [0.95, 7.9],
                [0.98, 9.2],
                [0.8, 9.85],
                [0.4, 9.95],
                [0.0, 9.8],
            ]),
            grid: [60, 30],
            wobble: 0.07,
            lie: Lie::Side,
            bend: 0.05,
            side: 0.02,
            flute: Some([3.0, 0.05]),
            ..PLAIN
        },
        Form::BeanPod => Shape {
            line: Line::Points(&[
                [0.0, 0.0],
                [0.06, 0.25],
                [0.12, 0.6],
                [0.34, 1.2],
                [0.5, 2.0],
                [0.53, 4.0],
                [0.54, 7.0],
                [0.53, 10.0],
                [0.48, 11.6],
                [0.3, 12.4],
                [0.16, 12.8],
                [0.0, 12.85],
            ]),
            grid: [72, 24],
            wobble: 0.05,
            lie: Lie::Side,
            bend: 0.03,
            side: 0.01,
            flat: 0.72,
            ..PLAIN
        },
        Form::Leek => Shape {
            line: Line::Points(&[
                [0.0, 0.5],
                [0.7, 0.25],
                [1.5, 0.05],
                [1.95, 0.6],
                [1.9, 1.6],
                [1.75, 3.4],
                [1.72, 8.0],
                [1.8, 14.0],
                [1.95, 19.0],
                [2.05, 21.5],
                [0.0, 21.8],
            ]),
            grid: [50, 40],
            wobble: 0.02,
            lie: Lie::Level,
            flat: 0.95,
            ..PLAIN
        },
        Form::Mushroom => Shape {
            line: Line::Points(&[
                [0.0, 0.15],
                [0.55, 0.02],
                [1.02, 0.2],
                [1.08, 0.7],
                [0.92, 1.6],
                [0.9, 2.3],
                [1.0, 2.55],
                [1.5, 2.62],
                [2.3, 2.45],
                [2.62, 2.6],
                [2.7, 3.05],
                [2.45, 3.9],
                [1.75, 4.7],
                [0.9, 5.05],
                [0.0, 5.12],
            ]),
            grid: [62, 44],
            wobble: 0.035,
            upright: true,
            ..PLAIN
        },
        Form::Cabbage => Shape {
            line: Line::Ball(Ball {
                radius: 7.4,
                height: 14.0,
                full: 0.95,
                ..ROUND
            }),
            grid: [16, 20],
            wobble: 0.02,
            ..PLAIN
        },
        Form::Broccoli => Shape {
            line: Line::Ball(Ball {
                radius: 3.0,
                height: 3.4,
                full: 0.8,
                ..ROUND
            }),
            grid: [14, 22],
            wobble: 0.05,
            upright: true,
            ..PLAIN
        },
    }
}
