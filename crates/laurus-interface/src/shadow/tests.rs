use crate::{
    drawn::{Cast, Drawn},
    laid::Rect,
    sheet::Sheet,
};

const WHERE_THE_BOX_IS: [f32; 2] = [200.0, 200.0];
const SAMPLES_A_SPREAD: f64 = 50.0;
const WITHIN_OF_255: f32 = 2.0;

struct Box {
    size: [f32; 2],
    round: f32,
    blur: f32,
    at: [f32; 2],
}

fn gaussian(away: f64, sigma: f64) -> f64 {
    (-away * away / (2.0 * sigma * sigma)).exp() / (sigma * std::f64::consts::TAU.sqrt())
}

struct Cumulative {
    sigma: f64,
    table: Vec<f64>,
}

impl Cumulative {
    const STEP: f64 = 0.01;
    const REACH: f64 = 6.0;

    fn of(sigma: f64) -> Self {
        let count = (2.0 * Self::REACH * sigma / Self::STEP) as usize;
        let mut sum = 0.0;

        let table = (0..=count)
            .map(|step| {
                let away = -Self::REACH * sigma + step as f64 * Self::STEP;
                let before = sum;

                sum += gaussian(away, sigma) * Self::STEP;

                (before + sum) / 2.0
            })
            .collect();

        Self { sigma, table }
    }

    fn at(&self, away: f64) -> f64 {
        let step = (away + Self::REACH * self.sigma) / Self::STEP;

        if step <= 0.0 {
            return 0.0;
        }

        let before = step.floor() as usize;

        match self.table.get(before..before + 2) {
            Some([low, high]) => low + (high - low) * step.fract(),
            _ => 1.0,
        }
    }
}

impl Box {
    fn rows(&self, sigma: f64) -> Vec<(f64, f64, f64)> {
        let [wide, high] = self.size.map(f64::from);
        let round = f64::from(
            self.round
                .min(self.size[0] / 2.0)
                .min(self.size[1] / 2.0)
                .floor(),
        );
        let count = (high * (SAMPLES_A_SPREAD / sigma).max(10.0)) as usize;

        let step = high / count as f64;

        (0..count)
            .map(|row| {
                let y = (row as f64 + 0.5) * step;
                let into = (round - y).max(y - (high - round)).max(0.0);
                let cut = round - (round * round - into * into).max(0.0).sqrt();

                (y, cut, wide - cut)
            })
            .collect()
    }

    fn blurred(&self, sigma: f64) -> impl Fn(f64, f64) -> f64 {
        let rows = self.rows(sigma);
        let step = f64::from(self.size[1]) / rows.len() as f64;
        let cumulative = Cumulative::of(sigma);

        move |x, y| {
            let [first, past] = [y - 6.0 * sigma, y + 6.0 * sigma]
                .map(|row| ((row / step).max(0.0) as usize).min(rows.len()));

            rows[first..past]
                .iter()
                .map(|&(row, from, to)| {
                    step * gaussian(y - row, sigma)
                        * (cumulative.at(x - from) - cumulative.at(x - to))
                })
                .sum()
        }
    }
}

fn drawn_over(sheet: &Sheet, drawn: &Drawn, side: usize) -> Vec<f32> {
    let across = sheet.across() as usize;
    let mut covered = vec![0.0; side * side];
    let mut times = vec![0; side * side];

    for quad in drawn.corners.as_chunks::<4>().0 {
        let (from, to) = (&quad[0], &quad[3]);

        for y in from.at[1] as usize..to.at[1] as usize {
            for x in from.at[0] as usize..to.at[0] as usize {
                let [at_x, at_y] = [(x, 0), (y, 1)].map(|(pixel, axis)| {
                    let share =
                        (pixel as f32 + 0.5 - from.at[axis]) / (to.at[axis] - from.at[axis]);
                    let within = from.within[axis] + (to.within[axis] - from.within[axis]) * share;

                    within * across as f32 - 0.5
                });

                let [left, top] = [at_x.floor(), at_y.floor()];

                let [right_share, lower_share] = [at_x - left, at_y - top];

                let pixel =
                    |x: f32, y: f32| f32::from(sheet.pixels()[y as usize * across + x as usize][3]);
                let value = (pixel(left, top) * (1.0 - right_share)
                    + pixel(left + 1.0, top) * right_share)
                    * (1.0 - lower_share)
                    + (pixel(left, top + 1.0) * (1.0 - right_share)
                        + pixel(left + 1.0, top + 1.0) * right_share)
                        * lower_share;

                covered[y * side + x] = value;
                times[y * side + x] += 1;
            }
        }
    }

    assert!(times.iter().all(|times| *times <= 1), "drawn twice over");

    covered
}

fn is_as_blurred(of: &Box) {
    const SIDE: usize = 600;

    let mut sheet = Sheet::default();
    let mut drawn = Drawn::default();
    let rect = Rect {
        at: WHERE_THE_BOX_IS,
        size: of.size,
    };
    let cast = Cast {
        blur: of.blur,
        at: of.at,
        round: of.round,
    };

    drawn
        .shadow(&rect, cast, [1.0; 4], &mut sheet)
        .expect("room");

    let covered = drawn_over(&sheet, &drawn, SIDE);
    let sigma = f64::from((of.blur / 2.0 * 4.0).round().max(1.0) / 4.0);
    let exact = of.blurred(sigma);
    let from = [0, 1].map(|axis| WHERE_THE_BOX_IS[axis] + of.at[axis]);
    let reach = (3.0 * sigma).ceil() as f32 + 3.0;
    let mut worst = 0.0f32;

    for y in (from[1] - reach) as usize..(from[1] + of.size[1] + reach) as usize {
        for x in (from[0] - reach) as usize..(from[0] + of.size[0] + reach) as usize {
            let meant = exact(
                x as f64 + 0.5 - f64::from(from[0]),
                y as f64 + 0.5 - f64::from(from[1]),
            ) as f32
                * 255.0;

            worst = worst.max((meant - covered[y * SIDE + x]).abs());
        }
    }

    assert!(
        worst <= WITHIN_OF_255,
        "{:?} round {} blur {} at {:?} is off by {worst}",
        of.size,
        of.round,
        of.blur,
        of.at
    );
}

#[test]
fn a_shadow_is_the_blurred_box_within_two_of_255_whether_its_corners_are_stretched_or_not() {
    let boxes = [
        ([160.0, 100.0], 0.0, 16.0, [0.0, 0.0]),
        ([160.0, 100.0], 12.0, 16.0, [6.0, 9.0]),
        ([120.0, 90.0], 30.0, 4.0, [-7.0, 3.0]),
        ([40.0, 30.0], 8.0, 40.0, [0.0, 4.0]),
        ([200.0, 24.0], 12.0, 12.0, [0.0, 2.0]),
        ([80.0, 80.0], 40.0, 24.0, [2.0, -3.0]),
        ([150.0, 150.0], 50.0, 1.0, [0.0, 0.0]),
    ];

    for (size, round, blur, at) in boxes {
        is_as_blurred(&Box {
            size,
            round,
            blur,
            at,
        });
    }
}

#[test]
fn a_shadow_of_boxes_that_share_a_corner_is_worked_out_on_the_sheet_once() {
    let mut sheet = Sheet::default();
    let mut drawn = Drawn::default();

    let mut shadow = |size| {
        let rect = Rect {
            at: [50.0, 50.0],
            size,
        };
        let cast = Cast {
            blur: 8.0,
            at: [0.0; 2],
            round: 6.0,
        };

        drawn
            .shadow(&rect, cast, [1.0; 4], &mut sheet)
            .expect("room");

        sheet.revision()
    };

    let first = shadow([100.0, 80.0]);
    let another = shadow([300.0, 200.0]);

    assert_eq!(first, another);
}
