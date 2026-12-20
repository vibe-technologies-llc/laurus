use std::array::from_fn;

use super::PIXELS;

pub type Lanes = [f32; PIXELS];
pub type Spread<const C: usize, const N: usize> = [[[f32; N]; C]; C];

pub fn summed(lanes: &Lanes) -> f32 {
    let eight: [f32; 8] = from_fn(|lane| lanes[lane] + lanes[lane + 8]);
    let four: [f32; 4] = from_fn(|lane| eight[lane] + eight[lane + 4]);

    (four[0] + four[2]) + (four[1] + four[3])
}

pub fn multiplied(a: &Lanes, b: &Lanes) -> Lanes {
    from_fn(|lane| a[lane] * b[lane])
}

pub fn spread_of<const C: usize>(away: &[Lanes; C]) -> Spread<C, 1> {
    let mut spread = [[[0.0]; C]; C];

    for down in 0..C {
        for across in 0..=down {
            let shared = [summed(&multiplied(&away[down], &away[across]))];

            spread[down][across] = shared;
            spread[across][down] = shared;
        }
    }

    spread
}

pub fn all_of<const C: usize, const N: usize>(spread: &Spread<C, N>) -> [f32; N] {
    let mut all = [0.0; N];

    for (channel, row) in spread.iter().enumerate() {
        for (all, own) in all.iter_mut().zip(&row[channel]) {
            *all += own;
        }
    }

    all
}

pub fn drawn_to_its_axis<const C: usize, const N: usize>(
    spread: &Spread<C, N>,
    squarings: usize,
) -> Spread<C, N> {
    let all = all_of(spread);
    let mut drawn = *spread;

    for lanes in drawn.as_flattened_mut() {
        for lane in 0..N {
            lanes[lane] /= all[lane].max(f32::MIN_POSITIVE);
        }
    }

    for _ in 0..squarings {
        let mut squared = [[[0.0; N]; C]; C];

        for down in 0..C {
            for across in 0..=down {
                let mut lanes = [0.0; N];

                for through in 0..C {
                    for lane in 0..N {
                        lanes[lane] += drawn[down][through][lane] * drawn[through][across][lane];
                    }
                }

                squared[down][across] = lanes;
                squared[across][down] = lanes;
            }
        }

        drawn = squared;
    }

    drawn
}
